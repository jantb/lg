use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, OnceLock};

static TEST_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

pub(crate) fn lock() -> MutexGuard<'static, ()> {
    TEST_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|err| err.into_inner())
}

/// Where tests keep their scratch directories: outside the checkout, so a run
/// neither dirties it nor leaves something behind to be committed. One per
/// process, since many tests use a fixed name under it. Resolved, because
/// macOS reaches its temporary directory through a symlink and the sandbox
/// rules under test are written for real paths.
pub(crate) fn scratch_root() -> PathBuf {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let root = std::env::temp_dir().join(format!("terrarium-tests-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("create the scratch directory");
        root.canonicalize().expect("resolve the scratch directory")
    })
    .clone()
}
