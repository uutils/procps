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
fn test_stats_unit() {
    let meminfo = std::fs::read_to_string("/proc/meminfo").unwrap();
    let total_kib: u64 = meminfo
        .lines()
        .find_map(|line| line.strip_prefix("MemTotal:"))
        .and_then(|rest| rest.trim().trim_end_matches("kB").trim().parse().ok())
        .unwrap();

    for (unit, bytes) in [("k", 1000), ("K", 1024), ("m", 1_000_000), ("M", 1_048_576)] {
        let expected = total_kib * 1024 / bytes;
        let result = new_ucmd!().args(&["-s", "-S", unit]).succeeds();
        let first = result.stdout_str().lines().next().unwrap();
        let mut words = first.split_whitespace();
        let total: u64 = words.next().unwrap().parse().unwrap();
        // MemTotal does not change while the test runs.
        assert_eq!(total, expected, "-S {unit}");
        assert_eq!(words.next(), Some(unit));
        result.stdout_contains(format!(" {unit} free swap\n"));
        // Only the memory lines change unit.
        result.stdout_contains(" K paged in\n");
    }
}

#[test]
#[cfg(target_os = "linux")]
fn test_invalid_unit_with_stats() {
    for option in ["-s", "-d", "-D"] {
        new_ucmd!()
            .args(&[option, "-S", "x"])
            .fails()
            .code_is(1)
            .stderr_contains("-S requires k, K, m or M");
    }
}
