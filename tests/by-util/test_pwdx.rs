// This file is part of the uutils procps package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use std::process;

use regex::Regex;

use uutests::new_ucmd;

#[test]
fn test_no_args() {
    new_ucmd!().fails().code_is(1);
}

#[test]
fn test_valid_pid() {
    let pid = process::id();

    new_ucmd!()
        .arg(pid.to_string())
        .succeeds()
        .stdout_matches(&Regex::new(&format!("^{pid}: .+\n$")).unwrap());
}

#[test]
fn test_multiple_valid_pids() {
    let pid = process::id();

    new_ucmd!()
        .arg(pid.to_string())
        .arg(pid.to_string())
        .succeeds()
        // (?m) enables multi-line mode
        .stdout_matches(&Regex::new(&format!("(?m)^{pid}: .+$")).unwrap());
}

#[test]
fn test_non_existing_pid() {
    let non_existing_pid = "999999";

    new_ucmd!()
        .arg(non_existing_pid)
        .fails()
        .code_is(1)
        .no_stdout()
        .stderr_is(format!("{non_existing_pid}: No such process\n"));
}

#[test]
fn test_non_existing_and_existing_pid() {
    let pid = process::id();
    let non_existing_pid = "999999";

    new_ucmd!()
        .arg(non_existing_pid)
        .arg(pid.to_string())
        .fails()
        .code_is(1)
        .stdout_matches(&Regex::new(&format!("^{pid}: .+\n$")).unwrap())
        .stderr_is(format!("{non_existing_pid}: No such process\n"));

    new_ucmd!()
        .arg(pid.to_string())
        .arg(non_existing_pid)
        .fails()
        .code_is(1)
        .stdout_matches(&Regex::new(&format!("^{pid}: .+\n$")).unwrap())
        .stderr_is(format!("{non_existing_pid}: No such process\n"));
}

#[test]
fn test_invalid_pid() {
    for invalid_pid in ["0", "invalid"] {
        new_ucmd!()
            .arg(invalid_pid)
            .fails()
            .code_is(1)
            .no_stdout()
            .stderr_contains(format!("invalid process id: {invalid_pid}"));
    }
}

#[test]
fn test_invalid_and_valid_pid() {
    let pid = process::id();
    let invalid_pid = "invalid";

    new_ucmd!()
        .arg(invalid_pid)
        .arg(pid.to_string())
        .fails()
        .code_is(1)
        .no_stdout()
        .stderr_contains(format!("invalid process id: {invalid_pid}"));

    new_ucmd!()
        .arg(pid.to_string())
        .arg(invalid_pid)
        .fails()
        .code_is(1)
        .stdout_matches(&Regex::new(&format!("^{pid}: .+\n$")).unwrap())
        .stderr_contains(format!("invalid process id: {invalid_pid}"));
}

#[test]
fn test_proc_path_pid() {
    let pid = process::id();

    new_ucmd!()
        .arg(format!("/proc/{pid}"))
        .succeeds()
        .stdout_matches(&Regex::new(&format!("^/proc/{pid}: .+\n$")).unwrap());

    new_ucmd!()
        .arg("/proc/999999")
        .fails()
        .code_is(1)
        .no_stdout()
        .stderr_is("/proc/999999: No such process\n");

    for invalid_pid in ["/proc/0", "/proc/", "/proc/self"] {
        new_ucmd!()
            .arg(invalid_pid)
            .fails()
            .code_is(1)
            .no_stdout()
            .stderr_contains(format!("invalid process id: {invalid_pid}"));
    }
}

#[test]
fn test_invalid_arg() {
    new_ucmd!().arg("--definitely-invalid").fails().code_is(1);
}

#[test]
#[cfg(target_os = "linux")]
fn test_pid_must_be_spelled_canonically() {
    // procps-ng reads /proc/<arg>/cwd literally, so "+1", "01" and a pid that
    // does not fit a pid_t do not name an existing process.
    for arg in ["+1", "01", "4294967297", " 1"] {
        new_ucmd!()
            .arg(arg)
            .fails()
            .code_is(1)
            .no_stdout()
            .stderr_is(format!("{arg}: No such process\n"));
    }
}

#[test]
#[cfg(target_os = "linux")]
fn test_args_after_a_non_canonical_pid_are_processed() {
    let pid = process::id();

    new_ucmd!()
        .args(&["+1", &pid.to_string()])
        .fails()
        .code_is(1)
        .stdout_matches(&Regex::new(&format!("^{pid}: .+\n$")).unwrap())
        .stderr_is("+1: No such process\n");
}

#[test]
fn test_not_a_number_is_an_invalid_pid() {
    // A Unicode space is not skipped like the ASCII blanks are, and the last
    // value overflows.
    for arg in ["\u{3000}1", "++1", "99999999999999999999"] {
        new_ucmd!()
            .arg(arg)
            .fails()
            .code_is(1)
            .no_stdout()
            .stderr_contains(format!("invalid process id: {arg}"));
    }
}
