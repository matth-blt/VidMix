use std::ffi::OsStr;
use std::process::{ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use crate::i18n::text;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Builds a command that never pops up a console window on Windows.
pub fn command(program: impl AsRef<OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

/// Tracks the queue job currently running so it can be cancelled or killed on exit.
#[derive(Default)]
pub struct Jobs {
    current: Mutex<Option<u32>>,
    cancelled: AtomicBool,
}

impl Jobs {
    fn begin(&self, pid: Option<u32>) {
        self.cancelled.store(false, Ordering::SeqCst);
        *self
            .current
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = pid;
    }

    fn finish(&self) -> bool {
        self.current
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        self.cancelled.swap(false, Ordering::SeqCst)
    }

    /// Stops the running job, if any.
    ///
    /// # Returns
    /// Whether a job was running.
    pub fn cancel(&self) -> bool {
        let pid = *self
            .current
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        match pid {
            Some(pid) => {
                self.cancelled.store(true, Ordering::SeqCst);
                kill(pid);
                true
            }
            None => false,
        }
    }
}

fn kill(pid: u32) {
    #[cfg(unix)]
    let result = std::process::Command::new("kill")
        .arg(pid.to_string())
        .status();

    #[cfg(windows)]
    let result = {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
    };

    if let Err(error) = result {
        eprintln!("[VidMix] Could not stop process {pid}: {error}");
    }
}

/// How a streamed process ended.
pub struct Outcome {
    pub status: ExitStatus,
    pub cancelled: bool,
}

fn take_line(buffer: &mut Vec<u8>) -> String {
    let line = String::from_utf8_lossy(buffer)
        .trim_end_matches(['\r', '\n'])
        .to_string();
    buffer.clear();
    line
}

/// Hands the buffered line of a finished `read_until` to `on_line`.
///
/// A `read_until` interrupted by `select!` keeps its bytes in the buffer, so the call that hits
/// end of stream may return `Ok(0)` while a last unterminated line is still buffered.
///
/// # Returns
/// Whether the stream is still open.
fn deliver(
    read: std::io::Result<usize>,
    buffer: &mut Vec<u8>,
    on_line: &mut impl FnMut(&str),
) -> bool {
    if !buffer.is_empty() {
        on_line(&take_line(buffer));
    }
    matches!(read, Ok(n) if n > 0)
}

/// Runs `cmd` to completion, handing each output line to the callbacks as it arrives.
///
/// Both pipes are drained until they close, so a chatty child can never block on a full pipe,
/// and invalid UTF-8 is replaced rather than ending the stream.
///
/// # Arguments
/// * `jobs` - Registers the child so `Jobs::cancel` can stop it; `None` for untracked helpers.
/// * `on_stdout` / `on_stderr` - Called once per line, without the line terminator.
///
/// # Errors
/// A message when the program cannot be started or waited on.
pub async fn run_streaming(
    jobs: Option<&Jobs>,
    mut cmd: Command,
    mut on_stdout: impl FnMut(&str),
    mut on_stderr: impl FnMut(&str),
) -> Result<Outcome, String> {
    let program = cmd.as_std().get_program().to_string_lossy().into_owned();
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let mut child = cmd.spawn().map_err(|error| {
        text!(
            format!("Impossible de lancer {program} : {error}"),
            format!("Cannot start {program}: {error}")
        )
    })?;
    if let Some(jobs) = jobs {
        jobs.begin(child.id());
    }

    let mut stdout = BufReader::new(child.stdout.take().expect("stdout is piped"));
    let mut stderr = BufReader::new(child.stderr.take().expect("stderr is piped"));
    let (mut out_buffer, mut err_buffer) = (Vec::new(), Vec::new());
    let (mut out_open, mut err_open) = (true, true);

    loop {
        tokio::select! {
            read = stdout.read_until(b'\n', &mut out_buffer), if out_open => {
                out_open = deliver(read, &mut out_buffer, &mut on_stdout);
            }
            read = stderr.read_until(b'\n', &mut err_buffer), if err_open => {
                err_open = deliver(read, &mut err_buffer, &mut on_stderr);
            }
            else => break,
        }
    }

    let status = child.wait().await;
    let cancelled = jobs.is_some_and(Jobs::finish);
    let status = status.map_err(|error| {
        text!(
            format!("{program} ne s'est pas terminé : {error}"),
            format!("{program} did not finish: {error}")
        )
    })?;

    Ok(Outcome { status, cancelled })
}

/// Runs `cmd` and returns its whole standard output.
///
/// # Errors
/// The standard error output (or exit status) when the program fails.
pub async fn capture(mut cmd: Command) -> Result<Vec<u8>, String> {
    let program = cmd.as_std().get_program().to_string_lossy().into_owned();
    let output = cmd.stdin(Stdio::null()).output().await.map_err(|error| {
        text!(
            format!("Impossible de lancer {program} : {error}"),
            format!("Cannot start {program}: {error}")
        )
    })?;

    if output.status.success() {
        Ok(output.stdout)
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(if stderr.is_empty() {
            text!(
                format!("{program} a échoué ({})", output.status),
                format!("{program} failed ({})", output.status)
            )
        } else {
            stderr
        })
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[tokio::test]
    async fn streams_both_pipes_line_by_line() {
        let mut cmd = command("sh");
        cmd.args([
            "-c",
            "printf 'a\\nb\\r\\n'; printf 'oops\\n' >&2; printf '\\377tail'",
        ]);
        let (mut out, mut err) = (Vec::new(), Vec::new());

        let outcome = run_streaming(
            None,
            cmd,
            |l| out.push(l.to_string()),
            |l| err.push(l.to_string()),
        )
        .await
        .unwrap();

        assert!(outcome.status.success());
        assert_eq!(out, ["a", "b", "\u{fffd}tail"]);
        assert_eq!(err, ["oops"]);
    }

    #[tokio::test]
    async fn cancel_kills_the_tracked_child() {
        let jobs = Jobs::default();
        let mut cmd = command("sleep");
        cmd.arg("30");

        let run = run_streaming(Some(&jobs), cmd, |_| {}, |_| {});
        let stop = async {
            for _ in 0..250 {
                if jobs.cancel() {
                    return;
                }
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
            panic!("the child was never registered");
        };
        let (outcome, ()) = tokio::join!(run, stop);

        let outcome = outcome.unwrap();
        assert!(outcome.cancelled);
        assert!(!outcome.status.success());
        assert!(!jobs.cancel());
    }
}
