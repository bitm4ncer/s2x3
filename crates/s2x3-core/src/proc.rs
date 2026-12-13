//! Background jobs the launcher starts (engine build, texture read, upscale,
//! plugin jobs): one registry, so every job can be cancelled and none
//! outlives the launcher as an orphan.
//!
//! A job is a child process and whatever it starts (cargo, python,
//! Real-ESRGAN). [`prepare`] puts the child at the head of its own process
//! group; [`cancel`] and [`kill_all`] end the whole group. The game itself is
//! never registered here: it keeps running when the launcher closes.

use std::collections::BTreeMap;
use std::process::Command;
use std::sync::Mutex;

/// Job kind → pid of the process at the head of the job's tree.
static JOBS: Mutex<BTreeMap<String, u32>> = Mutex::new(BTreeMap::new());

/// Kinds a cancel was asked for, until the job's owner collects the flag
/// with [`take_cancelled`] (to report "cancelled" instead of a failure).
static CANCELLED: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn jobs() -> std::sync::MutexGuard<'static, BTreeMap<String, u32>> {
    JOBS.lock().unwrap_or_else(|p| p.into_inner())
}

/// Make `cmd` the head of its own process group, so the job's whole tree can
/// be ended at once. Call before `spawn`.
pub fn prepare(cmd: &mut Command) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: no console flashes up next to the GUI.
        cmd.creation_flags(0x0800_0000);
    }
}

/// Record the running job of `kind`. A newer job of the same kind replaces
/// the entry.
pub fn register(kind: &str, pid: u32) {
    CANCELLED
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .retain(|k| k != kind);
    jobs().insert(kind.to_string(), pid);
}

/// Forget the job of `kind` once it has exited; `pid` guards against
/// removing a newer job that reused the kind.
pub fn unregister(kind: &str, pid: u32) {
    let mut jobs = jobs();
    if jobs.get(kind) == Some(&pid) {
        jobs.remove(kind);
    }
}

pub fn running(kind: &str) -> bool {
    jobs().contains_key(kind)
}

/// End the job of `kind` and everything it started. Returns whether there
/// was one.
pub fn cancel(kind: &str) -> bool {
    let pid = jobs().get(kind).copied();
    match pid {
        Some(pid) => {
            CANCELLED
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .push(kind.to_string());
            kill_tree(pid);
            true
        }
        None => false,
    }
}

/// Was the job of `kind` cancelled by the user? Reading clears the flag.
pub fn take_cancelled(kind: &str) -> bool {
    let mut flags = CANCELLED.lock().unwrap_or_else(|p| p.into_inner());
    let was = flags.iter().any(|k| k == kind);
    flags.retain(|k| k != kind);
    was
}

/// End every registered job. Called when the launcher exits.
pub fn kill_all() {
    let pids: Vec<u32> = jobs().values().copied().collect();
    for pid in pids {
        kill_tree(pid);
    }
}

/// End the process `pid` and its descendants.
pub fn kill_tree(pid: u32) {
    #[cfg(unix)]
    {
        // The job leads its own group (see `prepare`), so the negative pid
        // addresses the whole tree. `--` keeps `kill` from reading it as a
        // signal name.
        let group = format!("-{pid}");
        let _ = Command::new("kill")
            .args(["-TERM", "--", &group])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .creation_flags(0x0800_0000)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn cancel_ends_the_job_and_its_children() {
        // A shell that starts a grandchild and waits: both must go.
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "sleep 30 & wait"]);
        prepare(&mut cmd);
        let mut child = cmd.spawn().unwrap();
        register("test-cancel", child.id());
        assert!(running("test-cancel"));

        assert!(cancel("test-cancel"));
        let status = child.wait().unwrap();
        assert!(!status.success());
        unregister("test-cancel", child.id());
        assert!(!running("test-cancel"));
        assert!(take_cancelled("test-cancel"));
        assert!(!take_cancelled("test-cancel"), "the flag is read once");
        assert!(!cancel("test-cancel"), "nothing left to cancel");
    }

    #[test]
    fn unregister_keeps_a_newer_job_of_the_same_kind() {
        register("test-kind", 11);
        register("test-kind", 22);
        unregister("test-kind", 11);
        assert!(running("test-kind"));
        unregister("test-kind", 22);
        assert!(!running("test-kind"));
    }
}
