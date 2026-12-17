// This file is part of the uutils procps package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use clap::{crate_version, Arg, Command};
use std::env;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use uucore::error::{set_exit_code, UResult, USimpleError};

#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    let matches = uu_app().try_get_matches_from(args)?;

    let pids = matches.get_many::<String>("pid").unwrap();
    let mut sys = System::new();

    for pid_str in pids {
        // A pid can also be given as /proc/PID, like in procps-ng.
        let number = pid_str.strip_prefix("/proc/").unwrap_or(pid_str);
        // Like strtol(): optional leading blanks and sign, then digits only.
        let trimmed = number.trim_start_matches(|c| matches!(c, ' ' | '\t'..='\r'));
        let digits = trimmed.strip_prefix('+').unwrap_or(trimmed);
        match digits.parse::<i64>() {
            // PIDs start at 1, hence 0 is invalid
            Ok(1..) if digits.bytes().all(|b| b.is_ascii_digit()) => {}
            _ => {
                return Err(USimpleError::new(
                    1,
                    format!("invalid process id: {pid_str}"),
                ))
            }
        }
        // procps-ng reads /proc/<arg>/cwd literally, so only the canonical
        // spelling of an existing pid (no sign, blanks or leading zeros) can
        // match.
        let pid = match number.parse::<u32>() {
            Ok(pid) if pid <= i32::MAX as u32 && pid.to_string() == number => {
                Pid::from(pid as usize)
            }
            _ => {
                set_exit_code(1);
                eprintln!("{pid_str}: No such process");
                continue;
            }
        };

        // Read only this process, and only its working directory.
        sys.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[pid]),
            true,
            ProcessRefreshKind::nothing().with_cwd(UpdateKind::Always),
        );
        match sys.process(pid) {
            Some(process) => match process.cwd() {
                Some(cwd) => println!("{pid_str}: {}", cwd.display()),
                None => {
                    set_exit_code(1);
                    eprintln!("{pid_str}: Permission denied");
                }
            },
            None => {
                set_exit_code(1);
                eprintln!("{pid_str}: No such process");
            }
        }
    }

    Ok(())
}

pub fn uu_app() -> Command {
    Command::new(uucore::util_name())
        .version(crate_version!())
        .about("Report current working directory of a process")
        .override_usage("pwdx [options] pid [...]")
        .infer_long_args(true)
        .arg(
            Arg::new("pid")
                .value_name("PID")
                .help("Process ID")
                .required(true)
                .num_args(1..)
                .index(1),
        )
}
