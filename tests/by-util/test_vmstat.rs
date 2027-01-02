// This file is part of the uutils procps package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

#[cfg(target_os = "linux")]
use std::time::Duration;
use uutests::new_ucmd;

#[test]
fn test_simple() {
    new_ucmd!().succeeds();
}

#[test]
fn test_invalid_arg() {
    new_ucmd!().arg("--definitely-invalid").fails().code_is(1);
}

#[test]
fn test_conflict_arg() {
    new_ucmd!().args(&["-s", "-m"]).fails().code_is(1);
}

#[test]
fn test_invalid_number() {
    new_ucmd!().arg("-1").fails().code_is(1);
    // the delay is only validated where vmstat reads /proc
    #[cfg(target_os = "linux")]
    new_ucmd!().arg("0").fails().code_is(1);
}

#[test]
fn test_unit() {
    new_ucmd!().args(&["-S", "M"]).succeeds();
}

#[test]
#[cfg(target_os = "linux")]
fn test_invalid_unit() {
    new_ucmd!().args(&["-S", "x"]).fails().code_is(1);
}

#[test]
#[cfg(target_os = "linux")]
fn test_header() {
    let result = new_ucmd!().succeeds();
    assert!(result.stdout_str().starts_with("procs"));
}

#[test]
#[cfg(target_os = "linux")]
fn test_wide_mode() {
    let result = new_ucmd!().arg("-w").succeeds();
    assert!(result.stdout_str().starts_with("--procs--"));
}

#[test]
#[cfg(target_os = "linux")]
fn test_no_first() {
    let time = std::time::Instant::now();
    new_ucmd!().arg("-y").succeeds();
    assert!(time.elapsed() >= Duration::from_secs(1));
}

#[test]
#[cfg(target_os = "linux")]
fn test_active() {
    let result = new_ucmd!().arg("-a").succeeds();
    assert!(result
        .stdout_str()
        .lines()
        .nth(1)
        .unwrap()
        .contains("active"));
}

#[test]
#[cfg(target_os = "linux")]
fn test_timestamp() {
    let result = new_ucmd!().arg("-t").succeeds();
    assert!(result
        .stdout_str()
        .lines()
        .next()
        .unwrap()
        .contains("timestamp"));
}

#[test]
#[cfg(target_os = "linux")]
fn test_stats() {
    new_ucmd!().arg("-s").succeeds();
}

#[test]
#[cfg(target_os = "linux")]
fn test_disk() {
    new_ucmd!().arg("-d").succeeds();
}

#[test]
#[cfg(target_os = "linux")]
fn test_disk_sum() {
    new_ucmd!()
        .arg("-D")
        .succeeds()
        .stdout_contains("inprogress IO");
}

#[test]
#[cfg(target_os = "linux")]
fn test_forks_wins_over_other_modes() {
    for args in [
        &["-s", "-f"][..],
        &["-f", "-d"],
        &["-m", "-f"],
        &["-D", "-f"],
        &["-p", "sda", "-f"],
    ] {
        // -s prints a forks line too, among others
        let result = new_ucmd!().args(args).succeeds();
        result.stdout_contains("forks");
        assert_eq!(result.stdout_str().lines().count(), 1, "{args:?}");
    }
}

#[test]
#[cfg(target_os = "linux")]
fn test_negative_count_runs_forever() {
    let mut child = new_ucmd!().args(&["1", "--", "-1"]).run_no_wait();
    child.make_assertion_with_delay(2500).is_alive();
    child.kill();
}

#[test]
#[cfg(target_os = "linux")]
fn test_invalid_delay_and_count() {
    for (args, msg) in [
        (&["0"][..], "delay must be positive integer"),
        (&["4294967296", "1"], "too large delay value"),
        (&["abc"], "failed to parse argument: 'abc'"),
        (&["1", "1.5"], "failed to parse argument: '1.5'"),
        (
            &["1", "99999999999999999999"],
            "Numerical result out of range",
        ),
        (&["9223372036854775808"], "Numerical result out of range"),
        (&["0", "x"], "delay must be positive integer"),
        (&["-s", "0"], "delay must be positive integer"),
        (&["-d", "4294967296"], "too large delay value"),
    ] {
        new_ucmd!()
            .args(args)
            .fails()
            .code_is(1)
            .no_stdout()
            .stderr_contains(msg);
    }
}

#[test]
#[cfg(target_os = "linux")]
fn test_delay_with_blank_and_plus() {
    new_ucmd!().args(&[" 1", "+1"]).succeeds();
}
