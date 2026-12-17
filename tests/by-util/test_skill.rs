// This file is part of the uutils procps package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use uutests::new_ucmd;

#[test]
fn test_no_args() {
    new_ucmd!().fails().code_is(1);
}

#[cfg(target_os = "linux")]
mod signals {
    use std::os::unix::process::ExitStatusExt;
    use std::process::{Child, Command, Stdio};
    use uutests::new_ucmd;

    fn spawn_sleep() -> Child {
        Command::new("sleep")
            .arg("60")
            .stdin(Stdio::null())
            .spawn()
            .unwrap()
    }

    #[test]
    fn test_signal_written_as_option() {
        for signal in ["-KILL", "-SIGKILL", "-kill", "-9"] {
            let mut child = spawn_sleep();
            new_ucmd!()
                .args(&[signal, "-p", &child.id().to_string()])
                .succeeds();
            assert_eq!(child.wait().unwrap().signal(), Some(9), "{signal}");
        }
    }

    #[test]
    fn test_signal_after_other_options() {
        let mut child = spawn_sleep();
        new_ucmd!()
            .args(&["-p", &child.id().to_string(), "-KILL"])
            .succeeds();
        assert_eq!(child.wait().unwrap().signal(), Some(9));
    }

    #[test]
    fn test_signal_as_name() {
        let mut child = spawn_sleep();
        new_ucmd!()
            .args(&["KILL", "-p", &child.id().to_string()])
            .succeeds();
        assert_eq!(child.wait().unwrap().signal(), Some(9));
    }

    #[test]
    fn test_signal_zero_does_not_kill() {
        let mut child = spawn_sleep();
        new_ucmd!()
            .args(&["-0", "-p", &child.id().to_string()])
            .succeeds();
        assert!(child.try_wait().unwrap().is_none());
        child.kill().unwrap();
        child.wait().unwrap();
    }

    #[test]
    fn test_unknown_signal_name_is_an_error() {
        new_ucmd!()
            .args(&["NOSUCHSIGNAL", "-p", "1", "-n"])
            .fails()
            .code_is(1)
            .stderr_does_not_contain("panicked")
            .stderr_contains("unknown signal name NOSUCHSIGNAL");
    }
}
