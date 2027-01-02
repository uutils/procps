// This file is part of the uutils procps package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

/// Returns `None` unless `pid` names a single process. `kill` and `setpriority`
/// treat 0 and negative values as the caller, a process group or every process.
#[cfg(unix)]
pub(crate) fn single_pid(pid: u32) -> Option<i32> {
    i32::try_from(pid).ok().filter(|pid| *pid > 0)
}

#[cfg(target_os = "linux")]
pub(crate) fn renice(pid: u32, nice_value: i32) -> uucore::error::UResult<()> {
    use rustix::process::{setpriority_process, Pid};
    use uucore::error::USimpleError;

    let pid = single_pid(pid).ok_or_else(|| USimpleError::new(0, "Invalid PID"))?;
    setpriority_process(Pid::from_raw(pid), nice_value)
        .map_err(|_| USimpleError::new(0, "Permission Denied"))
}

#[cfg(unix)]
pub(crate) fn kill_process(pid: u32, sig: usize) -> uucore::error::UResult<()> {
    use uucore::error::USimpleError;
    use uucore::libc;

    let pid = single_pid(pid).ok_or_else(|| USimpleError::new(0, "Invalid PID"))?;
    // The `Signal` types of nix and rustix have no real-time signals.
    // SAFETY: `kill` has no memory safety preconditions.
    if unsafe { libc::kill(pid, sig as libc::c_int) } == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error().into())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::{kill_process, single_pid};

    #[test]
    fn test_single_pid() {
        assert_eq!(single_pid(1), Some(1));
        assert_eq!(single_pid(i32::MAX as u32), Some(i32::MAX));
        for pid in [0, i32::MAX as u32 + 1, u32::MAX - 1, u32::MAX] {
            assert_eq!(single_pid(pid), None, "{pid}");
        }
    }

    #[test]
    fn test_kill_process() {
        use std::os::unix::process::ExitStatusExt;
        use std::process::Command;
        use uucore::signals::signal_by_name_or_value;

        for name in ["INT", "RTMIN", "RTMAX"] {
            // not every system has real-time signals
            let Some(signal) = signal_by_name_or_value(name) else {
                continue;
            };
            let mut child = Command::new("sleep").arg("10").spawn().unwrap();
            let result = kill_process(child.id(), signal);
            let status = child.wait().unwrap();
            assert!(result.is_ok(), "{name}: {result:?}");
            assert_eq!(status.signal(), Some(signal as i32), "{name}");
        }
    }
}
