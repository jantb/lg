use anyhow::{Context, Result, ensure};
use reqwest::{Url, blocking::Client, redirect::Policy};
use std::{
    fs,
    io::Read,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::Path,
    process::Command,
    time::Duration,
};

pub const VERSION: &str = env!("LG_RELEASE_VERSION");
const LINK: &str = include_str!(env!("LG_LINK_FILE"));
const PERIOD: Duration = Duration::from_secs(1800);

pub fn start() {
    if LINK.is_empty() {
        return;
    }
    std::thread::spawn(|| {
        loop {
            let _ = check(false);
            std::thread::sleep(PERIOD);
        }
    });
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

pub fn check(manual: bool) -> Result<()> {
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
    lock.try_lock()
        .context("Another lg is checking for updates")?;
    if !manual
        && lock.metadata()?.len() > 0
        && lock
            .metadata()?
            .modified()?
            .elapsed()
            .is_ok_and(|age| age < PERIOD)
    {
        return Ok(());
    }
    let original = exe.metadata()?;
    let client = Client::builder()
        .https_only(true)
        .redirect(Policy::none())
        .connect_timeout(Duration::from_secs(10))
        .build()?;
    let mut text = String::new();
    let reply = client
        .get(link)
        .timeout(Duration::from_secs(20))
        .send()
        .map_err(|e| e.without_url())?;
    ensure!(
        reply.status() == 200,
        "Update service returned {}",
        reply.status()
    );
    reply.take(16385).read_to_string(&mut text)?;
    let (version, url, size) = offer(&text)?;
    if version > VERSION {
        let current = marker(VERSION);
        ensure!(
            fs::read(&exe)?
                .windows(current.len())
                .any(|w| w == current.as_bytes()),
            "Restart lg to use the installed build"
        );
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        let response = client
            .get(url)
            .timeout(Duration::from_secs(300))
            .send()
            .map_err(|e| e.without_url())?;
        ensure!(response.status() == 200, "Download failed");
        ensure!(
            std::io::copy(&mut response.take(size + 1), file.as_file_mut())? == size,
            "Incomplete download"
        );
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
        if manual {
            println!("Installed lg {version}. New sessions use it immediately.");
        }
    } else if manual {
        println!("lg {VERSION} is up to date.");
    }
    lock.set_len(1)?;
    lock.set_modified(std::time::SystemTime::now())?;
    Ok(())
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
    let result = Command::new("/usr/bin/codesign")
        .args(["--verify", "--strict", "-R=identifier \"rs.melt.lg\""])
        .arg(path)
        .output()?;
    ensure!(result.status.success(), "lg signature check failed");
    Ok(())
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
}
