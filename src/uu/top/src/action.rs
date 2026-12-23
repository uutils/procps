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
    use nix::sys::signal;
    use nix::sys::signal::Signal;
    use nix::unistd::Pid;
    use uucore::error::USimpleError;

    let pid = single_pid(pid).ok_or_else(|| USimpleError::new(0, "Invalid PID"))?;
    signal::kill(Pid::from_raw(pid), Signal::try_from(sig as i32)?)
        .map_err(|_| USimpleError::new(0, "Permission Denied"))
}

#[cfg(all(test, unix))]
mod tests {
    use super::single_pid;

    #[test]
    fn test_single_pid() {
        assert_eq!(single_pid(1), Some(1));
        assert_eq!(single_pid(i32::MAX as u32), Some(i32::MAX));
        for pid in [0, i32::MAX as u32 + 1, u32::MAX - 1, u32::MAX] {
            assert_eq!(single_pid(pid), None, "{pid}");
        }
    }
}
