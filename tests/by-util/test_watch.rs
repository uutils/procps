// This file is part of the uutils procps package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use uutests::new_ucmd;

// runddl32.exe has no console window, no side effects,
// and no arguments are required.
// The full path must be provided since tests are ran with clear_env
#[cfg(windows)]
const TRUE_CMD: &str = "%SYSTEMROOT%\\System32\\rundll32.exe";

#[cfg(not(windows))]
const TRUE_CMD: &str = "true";

#[cfg(windows)]
const ECHO_HELLO_CMD: &str = "echo | set /p dummyName=hello";

#[cfg(not(windows))]
const ECHO_HELLO_CMD: &str = "printf hello";

#[test]
fn test_invalid_arg() {
    new_ucmd!().arg("--definitely-invalid").fails().code_is(1);
}

#[test]
fn test_invalid_interval() {
    let args = vec!["-n", "definitely-not-valid", TRUE_CMD];
    new_ucmd!()
        .args(&args)
        .fails()
        .stderr_contains("Invalid argument");
}

#[test]
fn test_no_interval() {
    let mut p = new_ucmd!().arg(TRUE_CMD).run_no_wait();
    p.make_assertion_with_delay(500).is_alive();
    p.kill()
        .make_assertion()
        .with_all_output()
        .no_stderr()
        .no_stdout();
}

#[test]
fn test_valid_interval() {
    let args = vec!["-n", "1.5", TRUE_CMD];
    let mut p = new_ucmd!().args(&args).run_no_wait();
    p.make_assertion_with_delay(500).is_alive();
    p.kill()
        .make_assertion()
        .with_all_output()
        .no_stderr()
        .no_stdout();
}

#[test]
fn test_negative_interval_is_accepted() {
    let args = vec!["-n", "-1", TRUE_CMD];
    let mut p = new_ucmd!().args(&args).run_no_wait();
    p.make_assertion_with_delay(500).is_alive();
    p.kill()
        .make_assertion()
        .with_all_output()
        .no_stderr()
        .no_stdout();
}

#[test]
fn test_invalid_negative_interval() {
    for interval in ["-x", "--1", "-+1"] {
        new_ucmd!()
            .args(&["-n", interval, TRUE_CMD])
            .fails()
            .stderr_contains("Invalid argument");
    }
}

#[test]
fn test_valid_interval_comma() {
    let args = vec!["-n", "1,5", TRUE_CMD];
    let mut p = new_ucmd!().args(&args).run_no_wait();
    p.make_assertion_with_delay(1000).is_alive();
    p.kill()
        .make_assertion()
        .with_all_output()
        .no_stderr()
        .no_stdout();
}

#[test]
fn test_interval_environment_variable() {
    let mut p = new_ucmd!()
        .arg(ECHO_HELLO_CMD)
        .env("WATCH_INTERVAL", "0.3")
        .run_no_wait();
    // With 0.5 seconds runtime, the watched command is called twice if
    // `WATCH_INTERVAL` (0.3 seconds) is taken into account, but only once if the default
    // interval (2 seconds) is used.
    p.make_assertion_with_delay(500).is_alive();
    p.kill()
        .make_assertion()
        .with_all_output()
        .no_stderr()
        .stdout_is_bytes(b"hellohello");
}

// Runs watch with `args` long enough for the command to run twice, then
// returns what it printed.
#[cfg(not(windows))]
fn watch_stdout(args: &[&str]) -> String {
    let mut p = new_ucmd!().args(args).run_no_wait();
    p.make_assertion_with_delay(500).is_alive();
    let output = p.kill().make_assertion().with_all_output();
    output.no_stderr();
    output.stdout_str().to_string()
}

// The words of the command are joined with spaces and run with `sh -c`, so
// the command can be given as several arguments.
#[cfg(not(windows))]
#[test]
fn test_command_with_arguments() {
    let stdout = watch_stdout(&["-n", "0.3", "printf", "%s-", "a", "b"]);
    assert!(stdout.starts_with("a-b-"));
}

// Arguments of the command that look like options go to the command.
#[cfg(not(windows))]
#[test]
fn test_command_with_hyphen_arguments() {
    let stdout = watch_stdout(&["-n", "0.3", "ls", "-d", "/"]);
    assert!(stdout.starts_with("/\n/\n"));
}

// With --exec the arguments are passed as they are, without the shell
// splitting `a b` into two words.
#[cfg(not(windows))]
#[test]
fn test_exec_passes_arguments_unchanged() {
    let stdout = watch_stdout(&["-x", "-n", "0.3", "printf", "%s-", "a b"]);
    assert!(stdout.starts_with("a b-"));
}

// --differences takes its optional value only with `=`, so the word after
// it is the command.
#[cfg(not(windows))]
#[test]
fn test_differences_with_and_without_value() {
    for flag in ["-d", "--differences", "--differences=permanent"] {
        let stdout = watch_stdout(&[flag, "-n", "0.3", "printf", "%s-", "a"]);
        assert!(stdout.starts_with("a-a-"), "{flag}: {stdout:?}");
    }
}

#[test]
fn test_unknown_option_before_command_fails() {
    new_ucmd!()
        .args(&["--definitely-invalid", TRUE_CMD])
        .fails()
        .code_is(1);
}

#[test]
fn test_flags_take_no_value() {
    for flag in ["-b", "-c", "-C", "-d", "-e", "-g", "-p", "-r", "-t", "-w"] {
        let mut p = new_ucmd!().args(&[flag, TRUE_CMD]).run_no_wait();
        p.make_assertion_with_delay(300).is_alive();
        p.kill()
            .make_assertion()
            .with_all_output()
            .no_stderr()
            .no_stdout();
    }
}
