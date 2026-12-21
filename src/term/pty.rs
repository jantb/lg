//! A child process on a pseudo terminal.
//!
//! One thread per process pumps its output to the UI thread and reports the
//! exit after the last byte, so a session that ends still shows what it said.
//! The process keeps running — and its output keeps being consumed — while lg
//! shows something else, which is what lets several sessions live at once.

use anyhow::{Context, Result};
use portable_pty::{ChildKiller, CommandBuilder, MasterPty, PtySize, native_pty_system};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread::JoinHandle;

const READ_BUFFER: usize = 8 * 1024;

/// What the process sends back to the UI thread.
#[derive(Debug)]
pub enum PtyMsg {
    Output(Vec<u8>),
    /// The process ended; the string is what to show the user.
    Exited(String),
}

/// What to run on a pseudo terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spawn {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    /// Variables to set for the child.
    pub env: Vec<(String, String)>,
    /// Variables to drop from the inherited environment.
    pub env_remove: Vec<String>,
}

pub struct PtyProcess {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    killer: Box<dyn ChildKiller + Send + Sync>,
    /// The child's pid, which is also its process group id.
    pid: Option<u32>,
    rx: Receiver<PtyMsg>,
    pump: Option<JoinHandle<()>>,
    size: (u16, u16),
}

/// Match image sizing in the child to the outer terminal when it reports
/// pixel dimensions. Use a conventional 2:1 cell otherwise.
pub(super) fn cell_pixels() -> (u16, u16) {
    if let Ok(size) = ratatui::crossterm::terminal::window_size()
        && size.columns > 0
        && size.rows > 0
        && size.width >= size.columns
        && size.height >= size.rows
    {
        return (size.width / size.columns, size.height / size.rows);
    }
    (8, 16)
}

fn pane_size(rows: u16, cols: u16) -> PtySize {
    let (w, h) = cell_pixels();
    PtySize {
        rows,
        cols,
        pixel_width: cols.saturating_mul(w),
        pixel_height: rows.saturating_mul(h),
    }
}

impl PtyProcess {
    /// Start `spawn` on a pty of `rows` x `cols`.
    pub fn start(spawn: &Spawn, (rows, cols): (u16, u16)) -> Result<Self> {
        let size = pane_size(rows.max(1), cols.max(1));
        let pair = native_pty_system()
            .openpty(size)
            .context("open pseudo terminal")?;

        let mut command = CommandBuilder::new(&spawn.program);
        command.args(&spawn.args);
        command.cwd(&spawn.cwd);
        for name in &spawn.env_remove {
            command.env_remove(name);
        }
        for (name, value) in &spawn.env {
            command.env(name, value);
        }

        let child = pair
            .slave
            .spawn_command(command)
            .with_context(|| format!("failed to start {}", spawn.program))?;
        // Drop our copy of the slave side, otherwise the master never reaches
        // end of file and the exit is never noticed.
        drop(pair.slave);

        // Kept for signalling the process group later; setsid() in the child
        // makes its pid the group id too.
        let pid = child.process_id();
        let killer = child.clone_killer();
        let reader = pair.master.try_clone_reader().context("read pty")?;
        let writer = pair.master.take_writer().context("write pty")?;
        let (tx, rx) = channel();
        let pump = std::thread::spawn(move || pump_output(reader, child, tx));

        Ok(Self {
            master: pair.master,
            writer,
            killer,
            pid,
            rx,
            pump: Some(pump),
            size: (size.rows, size.cols),
        })
    }

    /// Send input to the process. A closed pty means the process is gone, which
    /// the pump reports separately, so nothing is raised here.
    pub fn write(&mut self, bytes: &[u8]) {
        let _ = self.writer.write_all(bytes);
        let _ = self.writer.flush();
    }

    /// Tell the process its window changed, which also makes full-screen
    /// programs repaint — how a session that was in the background comes back
    /// looking right.
    pub fn resize(&mut self, (rows, cols): (u16, u16)) {
        let size = (rows.max(1), cols.max(1));
        if size == self.size {
            return;
        }
        if self.master.resize(pane_size(size.0, size.1)).is_ok() {
            self.size = size;
        }
    }

    pub fn size(&self) -> (u16, u16) {
        self.size
    }

    /// Whether something other than the process itself holds the terminal's
    /// foreground: for a shell, that a command is running. Read from the pty
    /// the way tmux names a pane's command, so it is true for a build that
    /// has fallen silent and false at a prompt. `None` when the pty cannot
    /// say, which is the case on a platform without process groups.
    pub fn running_command(&self) -> Option<bool> {
        let leader = self.master.process_group_leader()?;
        let pid = self.pid?;
        Some(u32::try_from(leader).ok() != Some(pid))
    }

    pub fn try_recv(&self) -> std::result::Result<PtyMsg, TryRecvError> {
        self.rx.try_recv()
    }

    /// Stop the process. Its pump thread then sees end of file and finishes.
    pub fn kill(&mut self) {
        // The pty makes the child a session leader, so its process group is its
        // own pid and everything it starts shares that group. portable-pty
        // signals the one process, which for a sandboxed session is terrarium —
        // that would leave claude running underneath it, holding the checkout
        // lg is about to remove.
        #[cfg(unix)]
        if let Some(pid) = self.pid {
            unsafe { libc::killpg(pid as i32, libc::SIGHUP) };
        }
        let _ = self.killer.kill();
    }
}

impl Drop for PtyProcess {
    fn drop(&mut self) {
        self.kill();
        // The pump thread ends on its own once the pty closes; waiting for it
        // here would block quitting on a process that ignores being killed.
        drop(self.pump.take());
    }
}

/// Read until the pty closes, then report how the process ended. Reading to the
/// end first keeps the last output ahead of the exit notice.
fn pump_output(
    mut reader: Box<dyn std::io::Read + Send>,
    mut child: Box<dyn portable_pty::Child + Send + Sync>,
    tx: Sender<PtyMsg>,
) {
    let mut buffer = vec![0u8; READ_BUFFER];
    let mut listening = true;
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => {
                // Nobody reads the output of a closed session, but the process
                // still has to be waited for once it is done writing.
                if listening {
                    listening = tx.send(PtyMsg::Output(buffer[..read].to_vec())).is_ok();
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
            // A closed pty reads as an error on some platforms rather than as
            // end of file; either way there is nothing more to read.
            Err(_) => break,
        }
    }
    let notice = match child.wait() {
        Ok(status) if status.success() => "exited".to_string(),
        Ok(status) => match status.signal() {
            Some(signal) => format!("killed by {signal}"),
            None => format!("exited with status {}", status.exit_code()),
        },
        Err(err) => format!("lost track of the process: {err}"),
    };
    let _ = tx.send(PtyMsg::Exited(notice));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn sh(script: &str) -> Spawn {
        Spawn {
            program: "/bin/sh".to_string(),
            args: vec!["-c".to_string(), script.to_string()],
            cwd: std::env::temp_dir(),
            env: vec![("TERM".to_string(), "xterm-256color".to_string())],
            env_remove: Vec::new(),
        }
    }

    /// The foreground group is the shell at its prompt and something else
    /// while a command runs — the difference between ready and busy for a
    /// session that never says a word about itself.
    #[cfg(unix)]
    #[test]
    fn a_shell_at_its_prompt_is_told_from_one_running_a_command() {
        let mut process = PtyProcess::start(
            &Spawn {
                program: "/bin/sh".to_string(),
                args: vec!["-i".to_string()],
                cwd: std::env::temp_dir(),
                env: vec![
                    ("TERM".to_string(), "xterm-256color".to_string()),
                    ("PS1".to_string(), "$ ".to_string()),
                ],
                env_remove: Vec::new(),
            },
            (24, 80),
        )
        .unwrap();
        let settled = |process: &PtyProcess, want: bool| {
            let deadline = Instant::now() + Duration::from_secs(5);
            while Instant::now() < deadline {
                while process.try_recv().is_ok() {}
                if process.running_command() == Some(want) {
                    return true;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            false
        };
        assert!(settled(&process, false), "a fresh shell sits at its prompt");
        process.write(b"sleep 3\n");
        assert!(
            settled(&process, true),
            "a running command holds the foreground"
        );
        process.kill();
    }

    /// Collect messages until the process reports its exit, or the wait is up.
    fn drain_until_exit(process: &PtyProcess) -> (String, Option<String>) {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut output = Vec::new();
        while Instant::now() < deadline {
            match process.try_recv() {
                Ok(PtyMsg::Output(bytes)) => output.extend_from_slice(&bytes),
                Ok(PtyMsg::Exited(notice)) => {
                    return (String::from_utf8_lossy(&output).into_owned(), Some(notice));
                }
                Err(TryRecvError::Empty) => std::thread::sleep(Duration::from_millis(10)),
                Err(TryRecvError::Disconnected) => break,
            }
        }
        (String::from_utf8_lossy(&output).into_owned(), None)
    }

    /// Whether a process still exists. Signal 0 checks without sending
    /// anything, which is how the test watches a pid it does not own.
    #[cfg(unix)]
    fn alive(pid: i32) -> bool {
        unsafe { libc::kill(pid, 0) == 0 }
    }

    /// A sandboxed session runs claude underneath terrarium. When the process
    /// the pty started exits, the kernel hangs up its foreground process group
    /// and takes the grandchild with it — but only if it exits. An intermediate
    /// that handles SIGHUP itself never does, and signalling it alone would
    /// leave claude running in a checkout lg is about to remove.
    ///
    /// The shell here stands in for such an intermediate: the sleep is started
    /// first so it keeps the default disposition, then the shell takes to
    /// ignoring SIGHUP.
    #[cfg(unix)]
    #[test]
    fn killing_a_session_reaches_past_a_child_that_shrugs_off_sighup() {
        let script = "sleep 30 & printf 'grandchild:%s\\n' \"$!\"; trap '' HUP; wait";
        let mut process = PtyProcess::start(&sh(script), (24, 80)).expect("start");

        let deadline = Instant::now() + Duration::from_secs(10);
        let mut output = Vec::new();
        let grandchild = loop {
            if let Ok(PtyMsg::Output(bytes)) = process.try_recv() {
                output.extend_from_slice(&bytes);
            }
            let text = String::from_utf8_lossy(&output).into_owned();
            if let Some(pid) = text
                .split("grandchild:")
                .nth(1)
                .and_then(|rest| rest.split_whitespace().next())
                .and_then(|digits| digits.parse::<i32>().ok())
            {
                break pid;
            }
            assert!(Instant::now() < deadline, "no pid reported: {text:?}");
            std::thread::sleep(Duration::from_millis(10));
        };
        assert!(
            alive(grandchild),
            "the stand-in for claude should be running"
        );
        let group = unsafe { libc::getpgid(grandchild) };

        process.kill();

        let deadline = Instant::now() + Duration::from_secs(10);
        let outlived = loop {
            if !alive(grandchild) {
                break false;
            }
            if Instant::now() >= deadline {
                break true;
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        // The shell ignores SIGHUP by design here, so it needs clearing up
        // whichever way the assertion goes.
        if group > 0 {
            unsafe { libc::killpg(group, libc::SIGKILL) };
        }
        assert!(
            !outlived,
            "{grandchild} outlived the session it was started from"
        );
    }

    /// A TUI told to hang up usually restores the terminal on its way out, and
    /// those bytes arrive after lg has stopped listening. The process still has
    /// to be reaped, or every closed session leaves a zombie behind.
    #[cfg(unix)]
    #[test]
    fn a_session_that_writes_while_closing_is_still_reaped() {
        let script = "trap 'sleep 0.3; printf restoring; exit 0' HUP; printf ready; \
                      while :; do sleep 1; done";
        let process = PtyProcess::start(&sh(script), (24, 80)).expect("start");
        let pid = process.pid.expect("a pid") as i32;
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut output = String::new();
        while !output.contains("ready") && Instant::now() < deadline {
            if let Ok(PtyMsg::Output(bytes)) = process.try_recv() {
                output.push_str(&String::from_utf8_lossy(&bytes));
            } else {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        assert!(output.contains("ready"), "never started: {output:?}");

        drop(process);

        let deadline = Instant::now() + Duration::from_secs(10);
        while alive(pid) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(
            !alive(pid),
            "{pid} was left unreaped after its session closed"
        );
    }

    #[test]
    fn output_arrives_before_the_exit_notice() {
        let process = PtyProcess::start(&sh("printf 'hello pty'"), (24, 80)).expect("start");
        let (output, exit) = drain_until_exit(&process);
        assert!(output.contains("hello pty"), "got {output:?}");
        assert_eq!(exit.as_deref(), Some("exited"));
    }

    #[test]
    fn a_failing_command_reports_its_status() {
        let process = PtyProcess::start(&sh("exit 3"), (24, 80)).expect("start");
        let (_, exit) = drain_until_exit(&process);
        assert_eq!(exit.as_deref(), Some("exited with status 3"));
    }

    #[test]
    fn input_reaches_the_process() {
        let mut process = PtyProcess::start(&sh("read line; printf 'got:%s' \"$line\""), (24, 80))
            .expect("start");
        process.write(b"ping\r");
        let (output, exit) = drain_until_exit(&process);
        assert!(output.contains("got:ping"), "got {output:?}");
        assert_eq!(exit.as_deref(), Some("exited"));
    }

    #[test]
    fn the_process_sees_the_size_it_was_given_and_a_later_resize() {
        let mut process =
            PtyProcess::start(&sh("stty size; read line; stty size"), (24, 80)).expect("start");
        // Wait for the first report before resizing, so the two are distinct.
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut output = String::new();
        while !output.contains("24 80") && Instant::now() < deadline {
            if let Ok(PtyMsg::Output(bytes)) = process.try_recv() {
                output.push_str(&String::from_utf8_lossy(&bytes));
            } else {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        assert!(output.contains("24 80"), "first size: {output:?}");

        process.resize((30, 100));
        assert_eq!(process.size(), (30, 100));
        process.write(b"\r");
        let (rest, _) = drain_until_exit(&process);
        assert!(rest.contains("30 100"), "resized: {rest:?}");
    }

    #[test]
    fn killing_a_process_ends_the_session() {
        let mut process = PtyProcess::start(&sh("sleep 60"), (24, 80)).expect("start");
        process.kill();
        let (_, exit) = drain_until_exit(&process);
        let exit = exit.expect("the kill is reported");
        assert!(
            exit.contains("killed") || exit.contains("status"),
            "unexpected notice: {exit}"
        );
    }

    #[test]
    fn a_program_that_does_not_exist_fails_to_start() {
        let mut spawn = sh("true");
        spawn.program = "/definitely/not/a/program".to_string();
        assert!(PtyProcess::start(&spawn, (24, 80)).is_err());
    }
}
