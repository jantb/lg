//! Proof of who built a release: a signature made with a key only the
//! publisher has, carried inside the binary and checked before an update is
//! installed.
//!
//! The binary is code-signed ad hoc, which says it is intact but not who made
//! it. The release signature sits in a slot of fixed length inside the
//! executable, so nothing between the publisher and the installed copy has to
//! carry a second file. It covers every byte in front of Apple's code
//! signature, with the slot blanked; the code signature itself is left to
//! `codesign`, because it changes when the slot is filled in.

use std::{fs, path::Path, process::Command};

use anyhow::{Context, Result, ensure};

pub const PUBLIC_KEY: &str = include_str!("../release-key.pub.pem");
pub const IDENTIFIER: &str = "rs.melt.lg";

const SLOT_PREFIX: &[u8] = b"melt-lg-signature=";
/// An ECDSA P-256 signature is at most 72 bytes.
const SIGNATURE_HEX: usize = 144;
const BLANK: u8 = b'.';
pub const SLOT_LEN: usize = SLOT_PREFIX.len() + SIGNATURE_HEX;

/// What an unsigned release binary has where its signature goes.
pub const fn empty_slot() -> [u8; SLOT_LEN] {
    let mut slot = [BLANK; SLOT_LEN];
    let mut at = 0;
    while at < SLOT_PREFIX.len() {
        slot[at] = SLOT_PREFIX[at];
        at += 1;
    }
    slot
}

/// Sign the release at `path` in place with the private key in `key`.
pub fn sign(path: &Path, key: &Path) -> Result<()> {
    codesign(path)?;
    let mut binary = fs::read(path)?;
    fill_slot(&mut binary, key)?;
    fs::write(path, &binary)?;
    codesign(path)?;
    verify(path, PUBLIC_KEY)
}

/// Fail unless the binary at `path` was signed by the holder of the private
/// half of `public_key` and has not been changed since.
pub fn verify(path: &Path, public_key: &str) -> Result<()> {
    verify_bytes(&fs::read(path)?, public_key)?;
    let requirement = format!("-R=identifier \"{IDENTIFIER}\"");
    let result = Command::new("/usr/bin/codesign")
        .args(["--verify", "--strict", &requirement])
        .arg(path)
        .output()?;
    ensure!(result.status.success(), "lg code signature check failed");
    Ok(())
}

fn codesign(path: &Path) -> Result<()> {
    let result = Command::new("/usr/bin/codesign")
        .args(["--force", "--sign", "-", "--identifier", IDENTIFIER])
        .arg(path)
        .output()?;
    ensure!(
        result.status.success(),
        "codesign failed: {}",
        String::from_utf8_lossy(&result.stderr).trim()
    );
    Ok(())
}

fn fill_slot(binary: &mut [u8], key: &Path) -> Result<()> {
    let (signed, _) = signed_part(binary)?;
    let dir = tempfile::tempdir()?;
    let content = dir.path().join("content");
    fs::write(&content, signed)?;
    let result = Command::new("/usr/bin/openssl")
        .args(["dgst", "-sha256", "-sign"])
        .arg(key)
        .arg(&content)
        .output()?;
    ensure!(
        result.status.success(),
        "signing failed: {}",
        String::from_utf8_lossy(&result.stderr).trim()
    );
    let hex: String = result.stdout.iter().map(|b| format!("{b:02x}")).collect();
    ensure!(
        !hex.is_empty() && hex.len() <= SIGNATURE_HEX,
        "the release key must be an ECDSA P-256 key"
    );
    let at = slot_start(binary)?;
    let slot = &mut binary[at..at + SIGNATURE_HEX];
    slot.fill(BLANK);
    slot[..hex.len()].copy_from_slice(hex.as_bytes());
    Ok(())
}

fn verify_bytes(binary: &[u8], public_key: &str) -> Result<()> {
    let (signed, signature) = signed_part(binary)?;
    ensure!(!signature.is_empty(), "this lg release is not signed");
    let dir = tempfile::tempdir()?;
    let [content, key, sig] = ["content", "key", "sig"].map(|name| dir.path().join(name));
    fs::write(&content, signed)?;
    fs::write(&key, public_key)?;
    fs::write(&sig, signature)?;
    let result = Command::new("/usr/bin/openssl")
        .args(["dgst", "-sha256", "-verify"])
        .arg(&key)
        .arg("-signature")
        .arg(&sig)
        .arg(&content)
        .output()?;
    ensure!(
        result.status.success(),
        "this lg release was not signed with the release key"
    );
    Ok(())
}

/// What the signature covers, and the signature in the slot.
fn signed_part(binary: &[u8]) -> Result<(Vec<u8>, Vec<u8>)> {
    let end = code_signature_start(binary)?;
    let at = slot_start(binary)?;
    ensure!(at + SIGNATURE_HEX <= end, "misplaced release signature");
    let hex: Vec<u8> = binary[at..at + SIGNATURE_HEX]
        .iter()
        .copied()
        .take_while(|&byte| byte != BLANK)
        .collect();
    let signature = hex
        .chunks(2)
        .map(|pair| {
            let digits = std::str::from_utf8(pair)?;
            u8::from_str_radix(digits, 16).context("malformed release signature")
        })
        .collect::<Result<Vec<u8>>>()?;
    let mut signed = binary[..end].to_vec();
    signed[at..at + SIGNATURE_HEX].fill(BLANK);
    Ok((signed, signature))
}

/// Where the signature's hex digits start. The prefix alone also appears in
/// the code that looks for it, so a slot is one followed by nothing but digits
/// and blanks.
fn slot_start(binary: &[u8]) -> Result<usize> {
    let mut slots = binary
        .windows(SLOT_LEN)
        .enumerate()
        .filter(|(_, window)| {
            window.starts_with(SLOT_PREFIX)
                && window[SLOT_PREFIX.len()..]
                    .iter()
                    .all(|byte| *byte == BLANK || byte.is_ascii_hexdigit())
        })
        .map(|(at, _)| at + SLOT_PREFIX.len());
    let at = slots.next().context("this lg release is not signed")?;
    ensure!(
        slots.next().is_none(),
        "more than one release signature slot"
    );
    Ok(at)
}

/// Where Apple's code signature starts in a 64-bit Mach-O file. It has to run
/// to the end of the file: anything behind it would be covered by neither
/// signature.
fn code_signature_start(binary: &[u8]) -> Result<usize> {
    const MACH_O_64: usize = 0xfeed_facf;
    const HEADER: usize = 32;
    const LC_CODE_SIGNATURE: usize = 0x1d;
    let word = |at: usize| -> Result<usize> {
        let bytes = binary.get(at..at + 4).context("truncated executable")?;
        Ok(u32::from_le_bytes(bytes.try_into()?) as usize)
    };
    ensure!(word(0)? == MACH_O_64, "not a macOS executable");
    let mut at = HEADER;
    for _ in 0..word(16)? {
        let size = word(at + 4)?;
        ensure!(size >= 8, "malformed executable");
        if word(at)? == LC_CODE_SIGNATURE {
            let start = word(at + 8)?;
            ensure!(
                start + word(at + 12)? == binary.len(),
                "data after the code signature"
            );
            return Ok(start);
        }
        at += size;
    }
    anyhow::bail!("the executable has no code signature")
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use std::path::PathBuf;

    struct Key {
        _dir: tempfile::TempDir,
        private: PathBuf,
        public: String,
    }

    fn new_key() -> Key {
        let dir = tempfile::tempdir().unwrap();
        let private = dir.path().join("key.pem");
        let openssl = |args: &[&str]| {
            let out = Command::new("/usr/bin/openssl")
                .args(args)
                .arg(&private)
                .output()
                .unwrap();
            assert!(out.status.success());
            String::from_utf8(out.stdout).unwrap()
        };
        openssl(&[
            "ecparam",
            "-name",
            "prime256v1",
            "-genkey",
            "-noout",
            "-out",
        ]);
        let public = openssl(&["ec", "-pubout", "-in"]);
        Key {
            _dir: dir,
            private,
            public,
        }
    }

    /// The parts of an executable a release signature depends on: a load
    /// command naming the code signature, the slot, and the code signature.
    fn executable() -> Vec<u8> {
        let mut binary = vec![0; 32];
        binary[..4].copy_from_slice(&0xfeed_facf_u32.to_le_bytes());
        binary[16..20].copy_from_slice(&1_u32.to_le_bytes());
        let code = b"some code";
        let start = (32 + 16 + code.len() + SLOT_LEN) as u32;
        for word in [0x1d, 16, start, 4] {
            binary.extend(u32::to_le_bytes(word));
        }
        binary.extend(code);
        binary.extend(empty_slot());
        binary.extend(b"sig!");
        binary
    }

    #[test]
    fn only_the_release_key_makes_a_release() {
        let (ours, theirs) = (new_key(), new_key());
        let mut binary = executable();
        assert!(verify_bytes(&binary, &ours.public).is_err());

        fill_slot(&mut binary, &ours.private).unwrap();
        verify_bytes(&binary, &ours.public).unwrap();
        assert!(verify_bytes(&binary, &theirs.public).is_err());
    }

    #[test]
    fn a_changed_release_is_refused() {
        let key = new_key();
        let mut binary = executable();
        fill_slot(&mut binary, &key.private).unwrap();

        let mut patched = binary.clone();
        patched[50] ^= 1;
        assert!(verify_bytes(&patched, &key.public).is_err());

        binary.extend(b"appended");
        assert!(verify_bytes(&binary, &key.public).is_err());
    }

    #[test]
    fn a_real_executable_can_be_read() {
        let binary = fs::read(std::env::current_exe().unwrap()).unwrap();
        let start = code_signature_start(&binary).unwrap();
        assert!(start < binary.len());
    }
}
