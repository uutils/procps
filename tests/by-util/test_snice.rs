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
fn test_interactive_with_a_missing_process_does_not_panic() {
    new_ucmd!()
        .args(&["-i", "-p", "4194999"])
        .pipe_in("n\n")
        .succeeds()
        .no_output();
}
