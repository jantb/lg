use anyhow::{Context, Result, ensure};
use lg::app::Notice;
use std::{
    fs,
    io::Write,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::Path,
    process::{Command, Stdio},
    sync::mpsc::{Receiver, channel},
    time::Duration,
};
use url::Url;

pub const VERSION: &str = env!("LG_RELEASE_VERSION");
const LINK: &str = include_str!(env!("LG_LINK_FILE"));
const PERIOD: Duration = Duration::from_secs(1800);

/// What a check for updates came to.
enum Outcome {
    /// Too soon since the last check, or another lg is on it.
    NotDue,
    UpToDate,
    Installed(String),
}

/// Keep lg up to date in the background, and pass on what the user should
/// know: that a newer one was installed, or that updating does not work.
pub fn start() -> Option<Receiver<Notice>> {
    if LINK.is_empty() {
        return None;
    }
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut reports = Reports::default();
        loop {
            if let Some(notice) = reports.notice(update(false))
                && tx.send(notice).is_err()
            {
                return;
            }
            std::thread::sleep(PERIOD);
        }
    });
    Some(rx)
}

/// Says each thing once: a laptop that is offline all day fails every check
/// for the same reason.
#[derive(Default)]
struct Reports {
    last_failure: Option<String>,
}

impl Reports {
    fn notice(&mut self, outcome: Result<Outcome>) -> Option<Notice> {
        match outcome {
            Ok(Outcome::NotDue) => None,
            Ok(Outcome::UpToDate) => {
                self.last_failure = None;
                None
            }
            Ok(Outcome::Installed(version)) => {
                self.last_failure = None;
                Some(Notice {
                    text: format!("installed lg {version}; restart lg to use it"),
                    is_error: false,
                })
            }
            Err(err) => {
                let failure = format!("lg could not update itself: {err:#}");
                if self.last_failure.as_ref() == Some(&failure) {
                    return None;
                }
                self.last_failure = Some(failure.clone());
                Some(Notice {
                    text: failure,
                    is_error: true,
                })
            }
        }
    }
}

pub fn check(manual: bool) -> Result<()> {
    match update(manual)? {
        Outcome::Installed(version) => {
            println!("Installed lg {version}. New sessions use it immediately.")
        }
        Outcome::UpToDate => println!("lg {VERSION} is up to date."),
        Outcome::NotDue => {}
    }
    Ok(())
}

/// Fetch `url` into `path` with the system's curl. The options go in on
/// standard input: the update link is a secret, and arguments are visible to
/// every process on the machine.
fn download(url: &Url, path: &Path, limit: u64, timeout: Duration) -> Result<()> {
    let config = curl_config(&[
        ("url", url.as_str()),
        ("output", path.to_str().context("Unusable download path")?),
        ("proto", "=https"),
        ("connect-timeout", "10"),
        ("max-time", &timeout.as_secs().to_string()),
        ("max-filesize", &limit.to_string()),
        ("write-out", "%{http_code}"),
    ]);
    let mut curl = Command::new("/usr/bin/curl")
        .args(["--disable", "--silent", "--show-error", "--config", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    curl.stdin
        .take()
        .context("No way to talk to curl")?
        .write_all(config.as_bytes())?;
    let result = curl.wait_with_output()?;
    ensure!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr).trim()
    );
    let status = String::from_utf8_lossy(&result.stdout);
    ensure!(status == "200", "Update service returned {status}");
    Ok(())
}

fn curl_config(options: &[(&str, &str)]) -> String {
    options
        .iter()
        .map(|(name, value)| {
            let value = value.replace('\\', "\\\\").replace('"', "\\\"");
            format!("{name} = \"{value}\"\n")
        })
        .collect()
}

fn offer(text: &str) -> Result<(&str, Url, u64)> {
    ensure!(text.len() <= 16384, "Update offer too large");
    let mut lines = text.lines();
    let version = lines.next().context("Missing version")?;
    let url = Url::parse(lines.next().context("Missing download URL")?)?;
    let size = lines.next().context("Missing length")?.parse::<u64>()?;
    ensure!(
        lines.next().is_none() && url.scheme() == "https" && (1..=256_000_000).contains(&size),
        "Invalid update"
    );
    ensure!(
        version.len() == 17
            && version
                .bytes()
                .enumerate()
                .all(|(i, c)| if matches!(i, 4 | 7 | 10) {
                    c == b'.'
                } else {
                    c.is_ascii_digit()
                }),
        "Invalid release stamp"
    );
    Ok((version, url, size))
}

fn update(manual: bool) -> Result<Outcome> {
    let link = LINK.trim();
    ensure!(
        link.starts_with("https://melt.rs/v1/apps/lg/update/"),
        "This lg build has no private update link"
    );
    let exe = std::env::current_exe()?;
    let dir = exe.parent().context("No executable folder")?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(".lg-update.lock"))?;
    if let Err(err) = lock.try_lock() {
        if !manual && matches!(err, fs::TryLockError::WouldBlock) {
            return Ok(Outcome::NotDue);
        }
        return Err(err).context("Another lg is checking for updates");
    }
    if !manual
        && lock.metadata()?.len() > 0
        && lock
            .metadata()?
            .modified()?
            .elapsed()
            .is_ok_and(|age| age < PERIOD)
    {
        return Ok(Outcome::NotDue);
    }
    let original = exe.metadata()?;
    let reply = tempfile::NamedTempFile::new()?;
    download(
        &Url::parse(link)?,
        reply.path(),
        16384,
        Duration::from_secs(20),
    )?;
    let text = fs::read_to_string(reply.path())?;
    let (version, url, size) = offer(&text)?;
    let outcome = if version > VERSION {
        let current = marker(VERSION);
        ensure!(
            fs::read(&exe)?
                .windows(current.len())
                .any(|w| w == current.as_bytes()),
            "Restart lg to use the installed build"
        );
        let file = tempfile::NamedTempFile::new_in(dir)?;
        download(&url, file.path(), size, Duration::from_secs(300))?;
        ensure!(file.path().metadata()?.len() == size, "Incomplete download");
        file.as_file()
            .set_permissions(fs::Permissions::from_mode(0o755))?;
        file.as_file().sync_all()?;
        let staged = file.into_temp_path();
        verify(&staged, version)?;
        ensure!(
            exe.metadata()?.ino() == original.ino(),
            "Installed lg changed during download"
        );
        staged.persist(exe)?;
        Outcome::Installed(version.to_string())
    } else {
        Outcome::UpToDate
    };
    lock.set_len(1)?;
    lock.set_modified(std::time::SystemTime::now())?;
    Ok(outcome)
}

fn marker(version: &str) -> String {
    format!("melt-lg-release={version}")
}

fn verify(path: &Path, version: &str) -> Result<()> {
    let stamp = marker(version);
    ensure!(
        fs::read(path)?
            .windows(stamp.len())
            .any(|w| w == stamp.as_bytes()),
        "Wrong lg version"
    );
    lg::release::verify(path, lg::release::PUBLIC_KEY)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_only_complete_https_offers() {
        let text = "2026.12.13.153000\nhttps://example.com/lg\n1234\n";
        assert_eq!(offer(text).unwrap().2, 1234);
        for bad in [
            text.replace("https", "http"),
            text.replace("1234", "0"),
            text.replace("153000", "1"),
            format!("{text}extra"),
            text.replace("lg", &"a".repeat(16384)),
        ] {
            assert!(offer(&bad).is_err());
        }
    }
    #[test]
    fn a_failure_is_reported_until_it_repeats_itself() {
        let mut reports = Reports::default();
        let offline = || Err(anyhow::anyhow!("offline"));
        assert!(reports.notice(offline()).unwrap().text.contains("offline"));
        assert_eq!(reports.notice(offline()), None);
        assert_eq!(reports.notice(Ok(Outcome::UpToDate)), None);
        assert!(reports.notice(offline()).unwrap().is_error);
    }

    #[test]
    fn a_quote_in_a_link_stays_inside_its_option() {
        let config = curl_config(&[("url", "https://x/?a=\"\\")]);
        assert_eq!(config, "url = \"https://x/?a=\\\"\\\\\"\n");
    }
}
