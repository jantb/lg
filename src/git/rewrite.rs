//! Changing commits that have not been pushed: folding the staged changes into
//! an earlier one, giving one another message, dropping one, moving one.
//!
//! The new commits are made without checking anything out, each a three-way
//! merge of trees, and the branch is moved to them only once all of them are
//! there. A rewrite that conflicts therefore fails with nothing changed, and
//! what is staged and edited is never set aside and put back.

use std::collections::HashMap;
use std::process::Stdio;

use anyhow::{Context, Result};

use super::commits::rev_list;
use super::{checked_output, git_command, run};

/// Fold what is staged into `sha`, and keep its message.
pub fn fixup_into(sha: &str) -> Result<String> {
    let history = History::from(sha, Reach::Commit)?;
    run(&["hook", "run", "--ignore-missing", "pre-commit"])?;
    let staged = stdout(&["write-tree"])?;
    let head = Commit::read(&history.head)?;
    if staged == head.tree {
        anyhow::bail!("nothing is staged to put into {}", short(sha));
    }
    let staged_commit = Commit {
        parent: Some(history.head.clone()),
        tree: staged.clone(),
        ..head
    }
    .write()?;
    let mut order = history.order.clone();
    order.insert(1, staged_commit.clone());
    let new = Replay {
        order,
        fold: Some(staged_commit),
        ..Replay::of(&history)
    }
    .run()?;
    history.move_branch(&new, &staged, &format!("fixup into {}", short(sha)))?;
    Ok(format!("put the staged changes into {}", short(sha)))
}

/// Give `sha` another message.
pub fn reword_commit(sha: &str, message: &str) -> Result<String> {
    let message = checked_message(message)?;
    let history = History::from(sha, Reach::Commit)?;
    let new = Replay {
        messages: HashMap::from([(history.order[0].clone(), message)]),
        ..Replay::of(&history)
    }
    .run()?;
    let tree = Commit::read(&history.head)?.tree;
    history.move_branch(&new, &tree, &format!("reword {}", short(sha)))?;
    Ok(format!("reworded {}", short(sha)))
}

/// Which way to move a commit past its neighbour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    Older,
    Newer,
}

/// Swap `sha` with the commit before or after it.
pub fn move_commit(sha: &str, way: Move) -> Result<String> {
    let history = History::from(
        sha,
        match way {
            Move::Older => Reach::CommitAndParent,
            Move::Newer => Reach::Commit,
        },
    )?;
    let mut order = history.order.clone();
    if order.len() < 2 {
        anyhow::bail!("{} is already the newest commit", short(sha));
    }
    order.swap(0, 1);
    let new = Replay {
        order,
        ..Replay::of(&history)
    }
    .run()?;
    let tree = Commit::read(&history.head)?.tree;
    history.move_branch(&new, &tree, &format!("move {}", short(sha)))?;
    Ok(match way {
        Move::Older => format!("moved {} one commit back", short(sha)),
        Move::Newer => format!("moved {} one commit forward", short(sha)),
    })
}

/// Take `sha` out of the branch, and its change out of the files.
pub fn drop_commit(sha: &str) -> Result<String> {
    let history = History::from(sha, Reach::Commit)?;
    if run(&["diff", "--cached", "--quiet"]).is_err() {
        anyhow::bail!("commit or unstage what is staged before dropping a commit");
    }
    let base = history
        .base
        .clone()
        .context("the first commit cannot be dropped")?;
    let order = history.order[1..].to_vec();
    let new = if order.is_empty() {
        base
    } else {
        Replay {
            order,
            ..Replay::of(&history)
        }
        .run()?
    };
    super::undo::reset_keeping_edits(&new, &format!("drop {}", short(sha)))?;
    Ok(format!("dropped {}", short(sha)))
}

fn checked_message(message: &str) -> Result<String> {
    if message.trim().is_empty() {
        anyhow::bail!("commit message must not be empty");
    }
    let file = tempfile::NamedTempFile::new()?;
    std::fs::write(file.path(), format!("{}\n", message.trim()))?;
    let path = file.path().to_string_lossy();
    run(&["hook", "run", "--ignore-missing", "commit-msg", "--", &path])?;
    Ok(std::fs::read_to_string(file.path())?)
}

fn short(sha: &str) -> &str {
    sha.get(..7).unwrap_or(sha)
}

fn stdout(args: &[&str]) -> Result<String> {
    let out = run(args)?;
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// How far back a rewrite has to go.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reach {
    Commit,
    CommitAndParent,
}

/// The commits a rewrite makes anew, once it is known to be allowed.
struct History {
    head: String,
    /// The commit they sit on; `None` when they start the history.
    base: Option<String>,
    /// Oldest first, by full name.
    order: Vec<String>,
}

impl History {
    fn from(sha: &str, reach: Reach) -> Result<Self> {
        super::flow::ensure_no_conflict_in_progress()?;
        let head = super::full_sha("HEAD")?;
        let mut first = super::full_sha(sha)?;
        if run(&["merge-base", "--is-ancestor", &first, &head]).is_err() {
            anyhow::bail!("{} is not on the checked-out branch", short(sha));
        }
        if reach == Reach::CommitAndParent {
            first = Commit::read(&first)?
                .parent
                .with_context(|| format!("{} is the first commit", short(sha)))?;
        }
        let base = Commit::read(&first)?.parent;
        let range = match &base {
            Some(base) => format!("{base}..{head}"),
            None => head.clone(),
        };
        if !rev_list(&["--min-parents=2", &range])?.is_empty() {
            anyhow::bail!("there is a merge after {}; it is left as it is", short(sha));
        }
        if let Some(remote) = published_on(&first)? {
            anyhow::bail!(
                "{} is already on {remote}; only commits that are not pushed can be changed",
                short(&first)
            );
        }
        Ok(Self {
            order: rev_list(&["--reverse", "--topo-order", &range])?,
            head,
            base,
        })
    }

    /// Point the branch at `new`, whose files have to be `tree`: nothing in
    /// the index or the working tree is touched.
    fn move_branch(&self, new: &str, tree: &str, what: &str) -> Result<()> {
        if Commit::read(new)?.tree != tree {
            anyhow::bail!("that would change more than the history; nothing was changed");
        }
        let log = format!("lg: {what}");
        run(&["update-ref", "-m", &log, "HEAD", new, &self.head])?;
        Ok(())
    }
}

/// A remote branch that has `sha`, when one does.
fn published_on(sha: &str) -> Result<Option<String>> {
    let out = stdout(&[
        "for-each-ref",
        "--count=1",
        "--contains",
        sha,
        "--format=%(refname:short)",
        "refs/remotes",
    ])?;
    Ok((!out.is_empty()).then_some(out))
}

/// Making commits anew on top of `base`, in `order`.
struct Replay {
    base: Option<String>,
    order: Vec<String>,
    /// A commit whose change goes into the one before it.
    fold: Option<String>,
    messages: HashMap<String, String>,
}

impl Replay {
    fn of(history: &History) -> Self {
        Self {
            base: history.base.clone(),
            order: history.order.clone(),
            fold: None,
            messages: HashMap::new(),
        }
    }

    /// The name of the last commit made.
    fn run(self) -> Result<String> {
        let mut tip = self.base;
        for sha in &self.order {
            let original = Commit::read(sha)?;
            let message = self.messages.get(sha);
            if original.parent == tip && message.is_none() && self.fold.as_ref() != Some(sha) {
                tip = Some(sha.clone());
                continue;
            }
            let tree = original.tree_on(sha, tip.as_deref())?;
            let made = if self.fold.as_ref() == Some(sha) {
                let into = tip.context("no commit to fold into")?;
                Commit {
                    tree,
                    ..Commit::read(&into)?
                }
            } else {
                Commit {
                    tree,
                    parent: tip,
                    message: message.cloned().unwrap_or(original.message),
                    author: original.author,
                }
            };
            tip = Some(made.write()?);
        }
        tip.context("nothing left of the history")
    }
}

struct Commit {
    tree: String,
    /// The only parent: merges are never rewritten.
    parent: Option<String>,
    author: Author,
    message: String,
}

#[derive(Clone)]
struct Author {
    name: String,
    email: String,
    /// Seconds and offset, as git stores them.
    date: String,
}

impl Commit {
    fn read(sha: &str) -> Result<Self> {
        let out = run(&["cat-file", "commit", sha])?;
        let text = String::from_utf8(out.stdout)
            .map_err(|_| anyhow::anyhow!("{} is not written in UTF-8", short(sha)))?;
        let (header, message) = text.split_once("\n\n").unwrap_or((&text, ""));
        let field = |name: &str| {
            header
                .lines()
                .find_map(|line| line.strip_prefix(name)?.strip_prefix(' '))
        };
        let author = field("author").context("commit without an author")?;
        let (name, rest) = author.split_once('<').context("malformed author")?;
        let (email, date) = rest.split_once('>').context("malformed author")?;
        Ok(Self {
            tree: field("tree").context("commit without a tree")?.to_string(),
            parent: field("parent").map(str::to_string),
            author: Author {
                name: name.trim().to_string(),
                email: email.to_string(),
                date: date.trim().to_string(),
            },
            message: message.to_string(),
        })
    }

    /// The files this commit, `sha`, comes to when its change is made to
    /// `parent` rather than to its own.
    fn tree_on(&self, sha: &str, parent: Option<&str>) -> Result<String> {
        let (Some(own), Some(parent)) = (self.parent.as_deref(), parent) else {
            if self.parent.as_deref() == parent {
                return Ok(self.tree.clone());
            }
            anyhow::bail!("the first commit has to stay first");
        };
        if own == parent || Commit::read(own)?.tree == Commit::read(parent)?.tree {
            return Ok(self.tree.clone());
        }
        let base = format!("--merge-base={own}");
        let args = [
            "merge-tree",
            "--write-tree",
            "--name-only",
            "--no-messages",
            &base,
            parent,
            sha,
        ];
        let out = git_command(&args)
            .output()
            .context("failed to spawn git merge-tree")?;
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        let mut lines = text.lines();
        let tree = lines.next().unwrap_or_default().to_string();
        if out.status.code() == Some(1) {
            let files: Vec<&str> = lines.filter(|line| !line.is_empty()).collect();
            anyhow::bail!(
                "{} conflicts in {}; nothing was changed",
                self.message.lines().next().unwrap_or(short(sha)),
                files.join(", ")
            );
        }
        checked_output(out, "git merge-tree")?;
        Ok(tree)
    }

    fn write(&self) -> Result<String> {
        let mut args = vec!["commit-tree", &self.tree];
        if let Some(parent) = &self.parent {
            args.extend(["-p", parent]);
        }
        if signs_commits() {
            args.push("-S");
        }
        let mut child = git_command(&args)
            .env("GIT_AUTHOR_NAME", &self.author.name)
            .env("GIT_AUTHOR_EMAIL", &self.author.email)
            .env("GIT_AUTHOR_DATE", format!("@{}", self.author.date))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("failed to spawn git commit-tree")?;
        if let Some(mut stdin) = child.stdin.take() {
            use std::io::Write;
            stdin.write_all(self.message.as_bytes())?;
        }
        let out = checked_output(child.wait_with_output()?, "git commit-tree")?;
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    }
}

fn signs_commits() -> bool {
    stdout(&["config", "--type=bool", "--default=false", "commit.gpgSign"])
        .is_ok_and(|value| value == "true")
}
