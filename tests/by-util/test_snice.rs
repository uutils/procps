// This file is part of the uutils procps package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use uutests::new_ucmd;

#[test]
fn test_no_args() {
    new_ucmd!().fails().code_is(1);
}

#[test]
fn test_no_process_selected() {
    new_ucmd!().arg("-u=invalid_user").fails().code_is(1);
}

#[test]
fn test_interactive_conflict_args() {
    new_ucmd!().args(&["-i", "-v"]).fails().code_is(1);
    new_ucmd!().args(&["-i", "-n"]).fails().code_is(1);
}

#[test]
fn test_criteria_matching_no_process_succeed() {
    new_ucmd!()
        .args(&["-c", "definitely-no-such-command"])
        .succeeds()
        .no_output();
    new_ucmd!()
        .args(&["-v", "-p", "4194999"])
        .succeeds()
        .no_output();
}

#[test]
fn test_unknown_user_selects_nothing() {
    new_ucmd!()
        .args(&["-u", "definitely_no_such_user"])
        .fails()
        .code_is(1)
        .stderr_contains("no process selection criteria");
}

#[test]
fn test_numeric_uid_or_missing_tty_selects_nothing() {
    // "pts" exists under /dev but is a directory, not a terminal.
    for args in [["-u", "0"], ["-t", "no/such/tty"], ["-t", "pts"]] {
        new_ucmd!()
            .args(&args)
            .fails()
            .code_is(1)
            .stderr_contains("no process selection criteria");
    }
}
