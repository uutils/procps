// This file is part of the uutils procps package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use clap::crate_version;
use clap::{Arg, ArgAction, Command};
#[cfg(target_os = "linux")]
use jiff::ZonedDateTime;
#[cfg(target_os = "linux")]
use std::{fs, os::unix::fs::MetadataExt, path::Path, time::SystemTime};
use std::{process, time::Duration};
#[cfg(target_os = "linux")]
use uu_pgrep::process::{walk_process, ProcessInformation};
use uucore::error::UResult;
#[cfg(target_os = "linux")]
use uucore::libc::{sysconf, _SC_CLK_TCK};
use uucore::uptime::{get_formatted_time, get_loadavg, get_nusers, get_uptime, UptimeError};
#[cfg(target_os = "linux")]
use uucore::utmpx::Utmpx;

struct UserInfo {
    user: String,
    terminal: String,
    login_time: String,
    idle_time: Duration, // for better compatibility with old-style outputs
    jcpu: String,
    pcpu: String,
    command: String,
}

#[cfg(target_os = "linux")]
struct TtyProcess {
    pid: i32,
    tty_nr: u64,
    pgrp: u64,
    start_time: u64,
    tpgid: u64,
    cpu_time: f64,
}

#[cfg(target_os = "linux")]
fn read_tty_process(p: &mut ProcessInformation) -> Option<TtyProcess> {
    Some(TtyProcess {
        pid: p.pid as i32,
        tty_nr: p.tty_nr().ok()?,
        pgrp: p.pgid().ok()?,
        start_time: p.start_time().ok()?,
        tpgid: p.tpgid().unwrap_or_default(),
        cpu_time: stat_cpu_time(p.stat()),
    })
}

#[cfg(target_os = "linux")]
fn walk_tty_processes() -> Vec<TtyProcess> {
    walk_process()
        .filter_map(|mut p| read_tty_process(&mut p))
        .collect()
}

#[cfg(target_os = "linux")]
fn get_clock_tick() -> i64 {
    unsafe { sysconf(_SC_CLK_TCK) }
}

#[cfg(target_os = "linux")]
fn stat_cpu_time(stat: &[String]) -> f64 {
    // Parse utime and stime to f64
    let utime: f64 = stat
        .get(13)
        .and_then(|s| s.parse().ok())
        .unwrap_or_default();
    let stime: f64 = stat
        .get(14)
        .and_then(|s| s.parse().ok())
        .unwrap_or_default();
    // Divide by clock tick to get actual time
    (utime + stime) / get_clock_tick() as f64
}

#[cfg(target_os = "linux")]
fn fetch_idle_time(tty: String) -> Result<Duration, std::io::Error> {
    let path = Path::new("/dev/").join(tty);
    let stat = fs::metadata(path)?;
    if let Ok(time) = stat.accessed() {
        Ok(SystemTime::now().duration_since(time).unwrap_or_default())
    } else {
        Ok(Duration::ZERO)
    }
}

fn format_time_elapsed(time: Duration, old_style: bool) -> Result<String, jiff::Error> {
    let secs = time.as_secs();
    let days = secs / 86_400;
    let hours = secs / 3_600;
    let minutes = secs / 60;
    if days >= 2 {
        Ok(format!("{days}days"))
    } else if hours >= 1 {
        Ok(format!(
            "{hours}:{:02}{}",
            minutes % 60,
            if old_style { "" } else { "m" }
        ))
    } else if minutes >= 1 {
        Ok(format!(
            "{}:{:02}{}",
            minutes % 60,
            secs % 60,
            if old_style { "m" } else { "" }
        ))
    } else if old_style {
        Ok(String::new())
    } else {
        let millis_hundredths = (time.as_millis() % 1000) / 10;
        Ok(format!("{}.{:02}s", secs % 60, millis_hundredths))
    }
}

#[cfg(target_os = "linux")]
fn format_time(time: String) -> Result<String, jiff::Error> {
    // If login time day is not current day, format like Sat16, or Fri06
    let current_dt = ZonedDateTime::now();
    let dt = ZonedDateTime::strptime("%Y-%m-%d %H:%M:%S%.f %:z", &time)?;
    if current_dt.day() == dt.day() {
        Ok(dt.strftime("%H:%M").to_string())
    } else {
        Ok(dt.strftime("%a%d").to_string())
    }
}

#[cfg(target_os = "linux")]
fn fetch_cmdline(pid: i32) -> Result<String, std::io::Error> {
    let cmdline_path = Path::new("/proc").join(pid.to_string()).join("cmdline");
    // See `proc_pid_cmdline(5)` man page for the format of /proc/<pid>/cmdline
    fs::read_to_string(cmdline_path).map(|s| s.trim_end_matches('\0').replace('\0', " "))
}

#[cfg(target_os = "linux")]
fn pick_foreground(procs: &[TtyProcess], tty_nr: u64, login_pid: i32) -> i32 {
    procs
        .iter()
        .find(|p| p.tty_nr != 0 && p.tty_nr == tty_nr)
        .and_then(|leader| {
            procs
                .iter()
                .filter(|p| p.tty_nr == tty_nr && p.pgrp == leader.tpgid)
                .max_by_key(|p| (p.start_time, p.pid))
        })
        .map_or(login_pid, |p| p.pid)
}

#[cfg(target_os = "linux")]
fn terminal_jcpu(procs: &[TtyProcess], tty_nr: u64) -> f64 {
    procs
        .iter()
        .filter(|p| p.tty_nr != 0 && p.tty_nr == tty_nr)
        .map(|p| p.cpu_time)
        .sum()
}

#[cfg(target_os = "linux")]
fn process_cpu_time(procs: &[TtyProcess], pid: i32) -> f64 {
    procs
        .iter()
        .find(|p| p.pid == pid)
        .map_or(0.0, |p| p.cpu_time)
}

#[cfg(target_os = "linux")]
fn fetch_tty_nr(tty: &str) -> u64 {
    fs::metadata(Path::new("/dev").join(tty)).map_or(0, |m| m.rdev())
}

#[cfg(target_os = "linux")]
fn fetch_user_info() -> Result<Vec<UserInfo>, std::io::Error> {
    let procs = walk_tty_processes();

    let mut user_info_list = Vec::new();
    for entry in Utmpx::iter_all_records() {
        if entry.is_user_process() {
            let tty_nr = fetch_tty_nr(&entry.tty_device());
            let jcpu = terminal_jcpu(&procs, tty_nr);
            let pid = pick_foreground(&procs, tty_nr, entry.pid());
            let user_info = UserInfo {
                user: entry.user(),
                terminal: entry.tty_device(),
                login_time: format_time(entry.login_time().to_string()).unwrap_or_default(),
                idle_time: fetch_idle_time(entry.tty_device())?,
                jcpu: format!("{jcpu:.2}"),
                pcpu: process_cpu_time(&procs, pid).to_string(),
                command: fetch_cmdline(pid).unwrap_or_default(),
            };
            user_info_list.push(user_info);
        }
    }

    Ok(user_info_list)
}

#[cfg(target_os = "linux")]
fn get_uptime_container() -> UResult<i64> {
    let proc_file = fs::read_to_string("/proc/1/stat")?;
    let proc_stat: Vec<&str> = proc_file.split_whitespace().collect();
    let start_time_str = proc_stat.get(21).ok_or(UptimeError::SystemUptime)?;
    let start_time: i64 = start_time_str
        .parse()
        .map_err(|_| UptimeError::SystemUptime)?;
    Ok(get_uptime(None)?.as_secs() as i64 + start_time / get_clock_tick())
}

pub fn format_uptime_procps(up_secs: i64) -> UResult<String> {
    if up_secs < 0 {
        Err(UptimeError::SystemUptime)?;
    }
    let up_days = up_secs / 86400;
    let up_hours = (up_secs - (up_days * 86400)) / 3600;
    let up_mins = (up_secs - (up_days * 86400) - (up_hours * 3600)) / 60;
    let day_str = match up_days.cmp(&1) {
        std::cmp::Ordering::Equal => format!("{up_days:1} day, "),
        std::cmp::Ordering::Greater => format!("{up_days:1} days, "),
        _ => String::new(),
    };
    let hour_min_str = if up_hours > 0 {
        format!("{up_hours:2}:{up_mins:02}")
    } else {
        format!("{up_mins} min")
    };
    Ok(format!("{day_str}{hour_min_str}"))
}

#[inline]
pub fn format_nusers(nusers: usize) -> String {
    match nusers {
        0 => "0 user".to_string(),
        1 => "1 user".to_string(),
        _ => format!("{} users", nusers),
    }
}

#[inline]
pub fn get_formatted_nusers() -> String {
    #[cfg(not(target_os = "openbsd"))]
    return format_nusers(get_nusers());

    #[cfg(target_os = "openbsd")]
    format_nusers(get_nusers("/var/run/utmp"))
}

#[inline]
pub fn get_formatted_loadavg() -> UResult<String> {
    let loadavg = get_loadavg()?;
    Ok(format!(
        "load average: {:.2}, {:.2}, {:.2}",
        loadavg.0, loadavg.1, loadavg.2
    ))
}

#[inline]
pub fn get_formatted_uptime_procps() -> UResult<String> {
    let time_str = format_uptime_procps(get_uptime(None)?.as_secs() as i64)?;
    Ok(format!("up {time_str}"))
}

#[cfg(target_os = "linux")]
#[inline]
fn get_formatted_uptime_container_procps() -> UResult<String> {
    let time_str = format_uptime_procps(get_uptime_container()?)?;
    Ok(format!("up {time_str}"))
}

#[allow(unused_variables)]
fn print_uptime(from_container: bool) {
    print!(" {} ", get_formatted_time());
    #[cfg(target_os = "linux")]
    let uptime = if from_container {
        get_formatted_uptime_container_procps()
    } else {
        get_formatted_uptime_procps()
    };
    #[cfg(not(target_os = "linux"))]
    let uptime = get_formatted_uptime_procps();
    if let Ok(uptime) = uptime {
        print!("{uptime}, ");
    } else {
        print!("up ???? days ??:??, ");
    }

    print!(" {}", get_formatted_nusers());
    if let Ok(loadavg) = get_formatted_loadavg() {
        print!(",  {loadavg}");
    }
    println!();
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn fetch_user_info() -> Result<Vec<UserInfo>, std::io::Error> {
    Ok(Vec::new())
}

/// Keeps the sessions of `wanted`, or all of them when there is none.
fn only_user(user_info: Vec<UserInfo>, wanted: Option<&str>) -> Vec<UserInfo> {
    user_info
        .into_iter()
        .filter(|info| wanted.is_none_or(|name| info.user == name))
        .collect()
}

fn truncate_username(user: &str) -> String {
    user.chars().take(8).collect::<String>()
}

#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    let matches = uu_app().try_get_matches_from(args)?;

    let no_header = matches.get_flag("no-header");
    let short = matches.get_flag("short");
    let old_style = matches.get_flag("old-style");
    let container = matches.get_flag("container");

    match fetch_user_info() {
        Ok(user_info) => {
            if !no_header {
                print_uptime(container);
                if short {
                    println!("{:<9}{:<9}{:<7}{:<}", "USER", "TTY", "IDLE", "WHAT");
                } else {
                    println!(
                        "{:<9}{:<10}{:<9}{:<6} {:<7}{:<6}{:<}",
                        "USER", "TTY", "LOGIN@", "IDLE", "JCPU", "PCPU", "WHAT"
                    );
                }
            }
            let wanted = matches.get_one::<String>("user");
            for user in only_user(user_info, wanted.map(String::as_str)) {
                if short {
                    println!(
                        "{:<9}{:<9}{:<7}{:<}",
                        truncate_username(&user.user),
                        user.terminal,
                        format_time_elapsed(user.idle_time, old_style).unwrap_or_default(),
                        user.command
                    );
                } else {
                    println!(
                        "{:<9}{:<10}{:<9}{:<6} {:<7}{:<6}{:<}",
                        truncate_username(&user.user),
                        user.terminal,
                        user.login_time,
                        format_time_elapsed(user.idle_time, old_style).unwrap_or_default(),
                        user.jcpu,
                        user.pcpu,
                        user.command
                    );
                }
            }
        }
        Err(e) => {
            eprintln!("w: failed to fetch user info: {e}");
            process::exit(1);
        }
    }

    Ok(())
}

pub fn uu_app() -> Command {
    Command::new(uucore::util_name())
        .version(crate_version!())
        .about("Show who is logged on and what they are doing")
        .override_usage("w [options] [user]")
        .infer_long_args(true)
        .disable_help_flag(true)
        .arg(
            Arg::new("help")
                .long("help")
                .help("Print help information")
                .action(ArgAction::Help),
        )
        .arg(
            Arg::new("container")
                .short('c')
                .long("container")
                .help("show the container uptime instead of system uptime in the header")
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new("no-header")
                .short('h')
                .long("no-header")
                .help("do not print header")
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new("no-current")
                .short('u')
                .long("no-current")
                .help("ignore current process username")
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new("short")
                .short('s')
                .long("short")
                .help("short format")
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new("from")
                .short('f')
                .long("from")
                .help("show remote hostname field")
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new("old-style")
                .short('o')
                .long("old-style")
                .help("old style output")
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new("ip-addr")
                .short('i')
                .long("ip-addr")
                .help("display IP address instead of hostname (if possible)")
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new("user")
                .value_name("user")
                .help("show only the sessions of this user"),
        )
        .arg(
            Arg::new("pids")
                .short('p')
                .long("pids")
                .help("show the PID(s) of processes in WHAT")
                .action(ArgAction::SetTrue),
        )
}

#[cfg(test)]
#[cfg(target_os = "linux")]
mod tests {
    use crate::{
        fetch_cmdline, fetch_tty_nr, format_time, format_time_elapsed, format_uptime_procps,
        get_clock_tick, only_user, pick_foreground, process_cpu_time, read_tty_process,
        terminal_jcpu, TtyProcess, UserInfo,
    };
    use jiff::{SignedDuration, ZonedDateTime};
    use std::{fs, os::unix::fs::MetadataExt, process, time::Duration};
    use uu_pgrep::process::ProcessInformation;

    fn session(user: &str, terminal: &str) -> UserInfo {
        UserInfo {
            user: user.to_string(),
            terminal: terminal.to_string(),
            login_time: String::new(),
            idle_time: Duration::ZERO,
            jcpu: String::new(),
            pcpu: String::new(),
            command: String::new(),
        }
    }

    #[test]
    fn test_only_user() {
        let sessions = || {
            vec![
                session("alice", "pts/0"),
                session("bob", "pts/1"),
                session("alice", "pts/2"),
            ]
        };

        let terminals = |wanted| {
            only_user(sessions(), wanted)
                .into_iter()
                .map(|info| info.terminal)
                .collect::<Vec<_>>()
        };

        assert_eq!(terminals(None), ["pts/0", "pts/1", "pts/2"]);
        assert_eq!(terminals(Some("alice")), ["pts/0", "pts/2"]);
        assert_eq!(terminals(Some("bob")), ["pts/1"]);
        assert!(terminals(Some("carol")).is_empty());
    }

    #[test]
    fn test_format_time() {
        let unix_epoc = ZonedDateTime::now()
            .strftime("%Y-%m-%d %H:%M:%S%.6f %::z")
            .to_string();
        let unix_formatted = format_time(unix_epoc).unwrap();
        assert!(unix_formatted.contains(':') && unix_formatted.chars().count() == 5);
        // Test a date that is 5 days ago
        let td = ZonedDateTime::now() - SignedDuration::from_secs(60 * 60 * 24 * 5);
        // Pre-format time, so it's similar to how utmpx returns it
        let pre_formatted = format!("{}", td.strftime("%Y-%m-%d %H:%M:%S%.6f %::z"));

        assert_eq!(
            format_time(pre_formatted).unwrap(),
            td.strftime("%a%d").to_string()
        );
    }

    #[test]
    fn test_format_time_elapsed() {
        let td = Duration::new(60 * 60 * 18 + 60 * 18, 0);
        assert_eq!(
            format_time_elapsed(td, false).unwrap(),
            String::from("18:18m")
        );
        assert_eq!(
            format_time_elapsed(td, true).unwrap(),
            String::from("18:18")
        );
    }

    #[test]
    // Get PID of current process and use that for cmdline testing
    fn test_fetch_cmdline() {
        // uucore's utmpx returns an i32, so we cast to that to mimic it.
        let pid = process::id() as i32;
        let cmdline = std::env::args().collect::<Vec<String>>().join(" ");
        assert_eq!(cmdline, fetch_cmdline(pid).unwrap());
    }

    #[test]
    fn test_read_tty_process_name_with_space() {
        let dir = tempfile::tempdir().unwrap();
        let proc_dir = dir.path().join("4242");
        fs::create_dir(&proc_dir).unwrap();
        fs::write(proc_dir.join("cmdline"), "tmux\0").unwrap();
        fs::write(proc_dir.join("status"), "Name:\ttmux: client\n").unwrap();
        fs::write(
            proc_dir.join("stat"),
            "4242 (tmux: client) S 1 4242 4242 34816 -1 4194304 0 0 0 0 250 150 0 0 20 0 1 0 1000",
        )
        .unwrap();
        let mut info = ProcessInformation::try_new(proc_dir).unwrap();
        let p = read_tty_process(&mut info).unwrap();
        assert_eq!(p.pid, 4242);
        assert_eq!(p.tty_nr, 34816);
        assert_eq!(p.pgrp, 4242);
        assert_eq!(p.tpgid, 0);
        assert_eq!(p.start_time, 1000);
        assert_eq!(p.cpu_time, 400.0 / get_clock_tick() as f64);
    }

    #[test]
    fn test_read_tty_process_current() {
        let mut info = ProcessInformation::current_process_info().unwrap();
        let p = read_tty_process(&mut info).unwrap();
        assert_eq!(p.pid, process::id() as i32);
    }

    #[test]
    fn test_fetch_tty_nr() {
        let rdev = fs::metadata("/dev/null").unwrap().rdev();
        assert_eq!(fetch_tty_nr("null"), rdev);
        assert_eq!(fetch_tty_nr("no-such-tty"), 0);
    }

    fn tty_process(pid: i32, tty_nr: u64, pgrp: u64, start_time: u64, tpgid: u64) -> TtyProcess {
        TtyProcess {
            pid,
            tty_nr,
            pgrp,
            start_time,
            tpgid,
            cpu_time: 0.0,
        }
    }

    #[test]
    fn test_terminal_jcpu() {
        let procs = [
            TtyProcess {
                cpu_time: 1.5,
                ..tty_process(50, 0, 50, 5, 0)
            },
            TtyProcess {
                cpu_time: 2.0,
                ..tty_process(100, 34816, 100, 10, 100)
            },
            TtyProcess {
                cpu_time: 0.5,
                ..tty_process(101, 34816, 100, 11, 100)
            },
            TtyProcess {
                cpu_time: 4.0,
                ..tty_process(200, 34817, 200, 20, 200)
            },
        ];
        assert_eq!(terminal_jcpu(&procs, 34816), 2.5);
        assert_eq!(terminal_jcpu(&procs, 34817), 4.0);
        assert_eq!(terminal_jcpu(&procs, 0), 0.0);
        assert_eq!(terminal_jcpu(&procs, 34818), 0.0);
        assert_eq!(process_cpu_time(&procs, 101), 0.5);
        assert_eq!(process_cpu_time(&procs, 999), 0.0);
    }

    #[test]
    fn test_pick_foreground() {
        let procs = [
            tty_process(100, 34816, 100, 10, 200),
            tty_process(200, 34816, 200, 20, 200),
            tty_process(201, 34816, 200, 30, 200),
            tty_process(301, 34817, 300, 40, 300),
            tty_process(300, 34817, 300, 40, 300),
        ];
        assert_eq!(pick_foreground(&procs, 34816, 100), 201);
        assert_eq!(pick_foreground(&procs, 34817, 300), 301);
    }

    #[test]
    fn test_pick_foreground_login_without_tty() {
        let procs = [
            tty_process(50, 0, 50, 5, 0),
            tty_process(100, 34816, 100, 10, 200),
            tty_process(200, 34816, 200, 20, 200),
        ];
        assert_eq!(pick_foreground(&procs, 34816, 50), 200);
    }

    #[test]
    fn test_pick_foreground_fallback() {
        let procs = [
            tty_process(50, 0, 50, 5, 0),
            tty_process(100, 34816, 100, 10, 100),
        ];
        assert_eq!(pick_foreground(&procs, 34817, 50), 50);
        assert_eq!(pick_foreground(&procs, 0, 50), 50);
        assert_eq!(pick_foreground(&[], 34816, 50), 50);
    }

    #[test]
    fn test_format_uptime() {
        let test_times = [
            (1, "0 min"),
            (10, "0 min"),
            (60, "1 min"),
            (100, "1 min"),
            (200, "3 min"),
            (3600, " 1:00"),
            (5000, " 1:23"),
            (3600 * 24, "1 day, 0 min"),
            (3600 * 24 + 60, "1 day, 1 min"),
            (3600 * 24 + 3600, "1 day,  1:00"),
        ];

        test_times.iter().for_each(|up_secs| {
            let result = format_uptime_procps(up_secs.0).unwrap();

            assert_eq!(result, up_secs.1);
        });
    }
}
