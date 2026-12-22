# lg

`lg` is a terminal UI for git. It covers the everyday loop of staging,
committing, branching and pushing, and adds Claude for commit messages
and conflicts, embedded coding-agent sessions, and a sandbox for running those
agents safely.

## Features

- **Staging and committing.** Browse the working tree, stage and unstage files
  or hunks, and commit with a message suggested by Claude. Message
  language, subject length and prompt are configurable.
- **Hunks.** A file's diff shows what is staged above what is not. In the diff
  pane `]`/`[` move between hunks (the current one is highlighted and named in
  the title), `space` stages an unstaged hunk or unstages a staged one, and `d`
  discards an unstaged hunk from the working tree after asking. A hunk whose
  file changed since it was shown is refused rather than applied. `Enter` goes
  inside the hunk to pick single lines: `x` marks them, and `space` and `d` act
  on the marked ones.
- **File history and blame.** `t` in Files or the diff pane lists the commits
  that touched a file, through renames, and `b` shows which commit each line is
  from. `Enter` opens the commit under the cursor and `Backspace` goes back.
- **Amend.** `Ctrl+T` in the commit modal, or `A` in Commits, puts the last
  commit's message in the editor; `Ctrl+S` then replaces that commit with the
  message and whatever is staged. It always asks first, and says so when the
  commit is already pushed and a force push will be needed.
- **Rewriting.** In Commits, `x` puts the staged changes into the selected
  commit, `r` rewords it, `d` drops it, and `J`/`K` move it back or forward.
  Only commits that are on no remote can be changed. A rewrite that would
  conflict is refused with nothing changed, and your uncommitted work is left
  alone.
- **Undo.** `z` lists where the branch has been: before the last commit, amend,
  merge, pull, reset or rewrite. `Enter` goes back there with the files, `s`
  goes back and leaves the files as they are with the difference staged.
- **Stash.** `s` in Files stashes every change, untracked files included, under
  an optional message; `S` lists the stash to apply (`space`), pop (`g`) or
  drop (`d`, after asking). Stashes lg took itself before a pull or a flow that
  did not finish are marked, so leftover work is easy to find.
- **Branches, commits and worktrees.** List, switch, create, rename, merge and
  delete branches; browse history; work in several checkouts at once. The
  Commits list reads further back as you scroll, and `/` searches all of the
  history by subject, author or SHA. In Commits, `y` copies a commit's SHA (`y` in Branches copies the branch's) and
  `t` reverts a commit. A branch's log in the diff pane (select it in Branches,
  then `0`) has a commit cursor too, and `C` cherry-picks that commit onto the
  checked-out branch. Both ask first, and a conflict opens the conflict editor
  as a merge does.
- **Push and release flow.** Push with remote tracking, and run a guarded
  release flow that refuses to act on protected branches. When a branch has
  diverged from its remote, the push modal offers to merge upstream, or `f` to
  force-push with `--force-with-lease` after naming the remote branch and the
  commits it would overwrite. lg never offers a plain `--force`, nor any force
  push of a protected or deploy branch.
- **Environments as a pipeline.** Map branches to deploy environments and see
  how far each one is behind, with explicit promotions drawn as the route a
  change travels.
- **GitHub.** Through the GitHub CLI (`gh`): list the checkout's pull requests
  with their checks and reviews, check one out in place or in a new worktree,
  approve, request changes, comment, go through its review conversations,
  merge (method, branch cleanup, auto-merge), close or reopen, and open a new pull request for the current
  branch, prefilled from its commits.
  A second tab lists your repositories, or those of any organization you
  belong to, to clone into the workspace. Needs `gh auth login` once.
- **Conflict assistance.** An in-app conflict editor with model-suggested
  resolutions.
- **Embedded sessions.** Run a coding agent (claude, codex or pi) or your own
  shell inside `lg`: one agent of each kind per checkout, and as many shells as
  you like. Sessions keep running while you look at something else, and `lg`
  shows what the agent is doing. All sessions display inline Kitty graphics
  sent directly as PNG, RGB or RGBA. Kitty and Ghostty get native images.
  Other terminals get a color block preview. In a shell session, try
  `kitten icat --transfer-mode=stream image.png`. File and shared-memory
  transfers are disabled. Click a terminal hyperlink to open a web page,
  local image, PDF or text document. Programs that request mouse input
  also receive plain clicks, so Codex can open its own file preview.
  Drag across a label to copy text.
- **Sandboxing.** Agents and dev tools can run inside a macOS Seatbelt profile
  with a filtering network proxy, via `lg sandbox ...`.
- **Scoped configuration.** Settings live at user, repository or worktree scope
  and are editable from a Settings screen or with `lg config`.
- **Some fun.** While the model is thinking, the commit panel draws an animated
  scene cut from your diff, which has an ending for when the message arrives.
  Dropping a commit and undoing are shown happening, for under a second.
  Animations can be turned off.

## Usage

```
lg              Start the interactive TUI in the current repository
lg config ...   Show, edit, export or import scoped configuration
lg sandbox ...  Run the bundled Terrarium sandbox tools
lg --help       Show this message
lg --version    Show the version
```

Press `?` inside the TUI for the full key reference. `1`–`4` switch panes,
`0` focuses the diff, `c` commits, `p`/`P` pull and push, `E` opens the
environments pipeline, `H` opens GitHub, `w` opens
worktrees and `,` opens settings. In the diff pane `]`/`[`, `space` and `d`
work on hunks; in Files `s`/`S` stash; in Commits `y`, `t` and `A` copy,
revert and amend. `/` filters Files, Branches and Commits as you type (`Esc`
clears it). `:` searches every documented action by what it does and runs it
where it can, and `/` inside `?` filters the key reference. When the status
bar cuts an error short it says `! details`: `!` shows the whole of the last
error, scrollable and copyable with `y`.

## LLM setup

Commit messages and conflict resolutions are requested from Claude.
Every request runs through the `claude` CLI with its tools, MCP servers and
settings files turned off, using your Claude Code login. `models.claude_model`
(Settings → models, `L`, or `LG_LLM_MODEL` for one run) picks `sonnet`, `opus`,
`haiku` or a full model id; empty uses the CLI's default. If the CLI cannot be
started, lg says so once and stops asking on its own for the rest of the
session; `Ctrl+R` in the commit modal still asks. `models.enabled = false`
turns model requests off altogether.

`o` opens the selected file at its line, or the project, in Olive through
the `olive` command (Olive → Install Terminal Tool). Set `tools.editor` to use another editor instead.

## Installing

```
just install    # builds and installs into $PREFIX/bin (default ~/.cargo/bin)
```

