// This file is part of the uutils procps package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

mod mapping;
mod parser;
mod picker;
mod process_selection;
mod sorting;

use clap::crate_version;
use clap::{Arg, ArgAction, ArgMatches, Command};
use mapping::{
    bsd_format_codes, collect_code_mapping, default_codes, default_mapping, default_with_psr_codes,
    extra_full_format_codes, full_format_codes, job_format_codes, long_format_codes,
    long_y_format_codes, register_format_codes, signal_format_codes, user_format_codes,
    vm_format_codes,
};
use parser::{parser, OptionalKeyValue};
use prettytable::{format::consts::FORMAT_CLEAN, Row, Table};
use process_selection::ProcessSelectionSettings;
use std::cell::RefCell;
#[cfg(unix)]
use uucore::entries::{grp2gid, usr2uid};
use uucore::error::{UError, UResult, USimpleError};

#[cfg(not(unix))]
pub fn usr2uid(_name: &str) -> std::io::Result<u32> {
    Err(std::io::Error::new(
        std::io::ErrorKind::InvalidInput,
        "unsupported on this platform",
    ))
}

#[cfg(not(unix))]
pub fn grp2gid(_name: &str) -> std::io::Result<u32> {
    Err(std::io::Error::new(
        std::io::ErrorKind::InvalidInput,
        "unsupported on this platform",
    ))
}

#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    let matches = uu_app().try_get_matches_from(args)?;

    let selection_settings = ProcessSelectionSettings::from_matches(&matches);
    let mut proc_infos = selection_settings.select_processes()?;
    if proc_infos.is_empty() {
        uucore::error::set_exit_code(1);
    }

    sorting::sort(&mut proc_infos, &matches);

    let arg_formats = collect_format(&matches);
    let Ok(arg_formats) = arg_formats else {
        return Err(arg_formats.err().unwrap());
    };

    // a bare `-u` asks for the user format, `-u USER` selects processes
    let user_format = matches.contains_id("u")
        && matches
            .get_many::<Vec<u32>>("u")
            .is_none_or(|mut users| users.next().is_none());

    // `-f` and `-x` are accepted together with `-o`, which then sets the columns
    if !arg_formats.is_empty()
        && (user_format
            || ["F", "j", "l", "P", "s", "v", "X"]
                .iter()
                .any(|flag| matches.get_flag(flag)))
    {
        return Err(USimpleError::new(1, "error: conflicting format options"));
    }

    // Collect codes with order
    let codes = if !arg_formats.is_empty() {
        arg_formats.iter().map(|it| it.key().to_owned()).collect()
    } else if matches.get_flag("f") {
        full_format_codes()
    } else if matches.get_flag("F") {
        extra_full_format_codes()
    } else if matches.get_flag("j") {
        job_format_codes()
    } else if matches.get_flag("l") && matches.get_flag("y") {
        long_y_format_codes()
    } else if matches.get_flag("l") {
        long_format_codes()
    } else if matches.get_flag("P") {
        default_with_psr_codes()
    } else if matches.get_flag("s") {
        signal_format_codes()
    } else if user_format {
        user_format_codes()
    } else if matches.get_flag("v") {
        vm_format_codes()
    } else if matches.get_flag("x") {
        bsd_format_codes()
    } else if matches.get_flag("X") {
        register_format_codes()
    } else {
        default_codes()
    };

    // Collect pickers ordered by codes
    let pickers = picker::collect_pickers(&codes);

    // Constructing table
    let mut rows = Vec::new();
    for proc in proc_infos {
        let picked = pickers
            .iter()
            .map(|picker| picker(RefCell::new(proc.clone())));
        rows.push(Row::from_iter(picked));
    }

    // Apply header mapping
    let code_mapping = if arg_formats.is_empty() {
        let default_mapping = default_mapping();
        default_codes();
        codes
            .into_iter()
            .map(|code| (code.clone(), default_mapping[&code].clone()))
            .collect::<Vec<_>>()
    } else {
        collect_code_mapping(&arg_formats)
    };

    let mut table = Table::new();
    table.set_format(*FORMAT_CLEAN);
    // As in procps-ng, the header line is left out when every header is
    // empty, e.g. `ps -o pid= -o comm=`.
    let all_headers_empty = code_mapping.iter().all(|(_, header)| header.is_empty());
    if !matches.get_flag("no-headers") && !all_headers_empty {
        let header = code_mapping
            .iter()
            .map(|(_, header)| header)
            .map(Into::into)
            .collect::<Vec<String>>();
        table.add_row(Row::from_iter(header));
    }
    table.extend(rows);

    print!("{table}");

    Ok(())
}

fn collect_format(
    matches: &ArgMatches,
) -> Result<Vec<OptionalKeyValue>, Box<dyn UError + 'static>> {
    let arg_format = matches.get_many::<OptionalKeyValue>("format");

    let collect = arg_format.unwrap_or_default().cloned().collect::<Vec<_>>();

    let default_mapping = default_mapping();

    // Validate key is exist
    for key in collect.iter().map(OptionalKeyValue::key) {
        if !default_mapping.contains_key(key) {
            return Err(USimpleError::new(
                1,
                format!("error: unknown user-defined format specifier \"{key}\""),
            ));
        }
    }

    Ok(collect)
}

fn split_arg_list(s: &str) -> impl Iterator<Item = &str> {
    s.split(|c: char| c.is_whitespace() || c == ',')
}

fn parse_numeric_list(s: &str) -> Result<Vec<usize>, String> {
    split_arg_list(s)
        .map(|word| {
            word.parse::<usize>()
                .map_err(|_| format!("invalid number: '{}'", word))
        })
        .collect()
}

fn parse_uid_list(s: &str) -> Result<Vec<u32>, String> {
    split_arg_list(s)
        .map(|uid_or_username| {
            uid_or_username
                .parse::<u32>()
                .or_else(|_| usr2uid(uid_or_username))
                .map_err(|_| format!("invalid user name '{}'", uid_or_username))
        })
        .collect()
}

fn parse_gid_list(s: &str) -> Result<Vec<u32>, String> {
    split_arg_list(s)
        .map(|gid_or_group_name| {
            gid_or_group_name
                .parse::<u32>()
                .or_else(|_| grp2gid(gid_or_group_name))
                .map_err(|_| format!("invalid group name '{}'", gid_or_group_name))
        })
        .collect()
}

fn parse_command_list(s: &str) -> Result<Vec<String>, String> {
    Ok(split_arg_list(s).map(|part| part.to_string()).collect())
}

#[allow(clippy::cognitive_complexity)]
pub fn uu_app() -> Command {
    Command::new(uucore::util_name())
        .version(crate_version!())
        .about("Report a snapshot of the current processes")
        .override_usage("ps [options]")
        .infer_long_args(true)
        .disable_help_flag(true)
        .arg(Arg::new("help").long("help").action(ArgAction::Help))
        .args([
            Arg::new("A")
                .short('A')
                .help("all processes")
                .action(ArgAction::SetTrue),
            Arg::new("e")
                .short('e')
                .help("Select all processes. Identical to -A")
                .action(ArgAction::SetTrue),
            Arg::new("a")
                .short('a')
                .help("all with tty, except session leaders")
                .action(ArgAction::SetTrue),
            // Arg::new("a_")
            //     .short('a')
            //     .help("all with tty, including other users")
            //     .action(ArgAction::SetTrue)
            //     .allow_hyphen_values(true),
            Arg::new("d")
                .short('d')
                .help("all except session leaders")
                .action(ArgAction::SetTrue),
            Arg::new("deselect")
                .long("deselect")
                .short('N')
                .help("negate selection")
                .action(ArgAction::SetTrue),
            Arg::new("r")
                .short('r')
                .action(ArgAction::SetTrue)
                .help("only running processes"),
            // Arg::new("T")
            //     .short('T')
            //     .action(ArgAction::SetTrue)
            //     .help("all processes on this terminal")
            //     .allow_hyphen_values(true),
            Arg::new("x")
                .short('x')
                .action(ArgAction::SetTrue)
                .help("processes without controlling ttys"),
        ])
        .arg(
            Arg::new("f")
                .short('f')
                .action(ArgAction::SetTrue)
                .help("full format listing"),
        )
        .arg(
            Arg::new("F")
                .short('F')
                .action(ArgAction::SetTrue)
                .help("extra full format listing"),
        )
        .arg(
            Arg::new("j")
                .short('j')
                .action(ArgAction::SetTrue)
                .help("job format"),
        )
        .arg(
            Arg::new("l")
                .short('l')
                .action(ArgAction::SetTrue)
                .help("long format"),
        )
        .arg(
            Arg::new("P")
                .short('P')
                .action(ArgAction::SetTrue)
                .help("add psr column"),
        )
        .arg(
            Arg::new("s")
                .short('s')
                .action(ArgAction::SetTrue)
                .help("signal format"),
        )
        .arg(
            Arg::new("u")
                .short('u')
                .num_args(0..=1)
                .action(ArgAction::Append)
                .value_parser(parse_uid_list)
                .value_name("USER")
                .help("select by effective user ID (EUID) or name, or user format without a value"),
        )
        .arg(
            Arg::new("v")
                .short('v')
                .action(ArgAction::SetTrue)
                .help("virtual memory format"),
        )
        .arg(
            Arg::new("y")
                .short('y')
                .action(ArgAction::SetTrue)
                .help("do not show flags, show rss vs. addr (used with -l)"),
        )
        .arg(
            Arg::new("X")
                .short('X')
                .action(ArgAction::SetTrue)
                .help("register format"),
        )
        .arg(
            Arg::new("format")
                .short('o')
                .long("format")
                .action(ArgAction::Append)
                .value_delimiter(',')
                .value_parser(parser)
                .help("user-defined format"),
        )
        .arg(
            Arg::new("no-headers")
                .long("no-headers")
                .visible_alias("no-heading")
                .action(ArgAction::SetTrue)
                .help("do not print header at all"),
        )
        .arg(
            Arg::new("command")
                .short('C')
                .action(ArgAction::Append)
                .value_parser(parse_command_list)
                .help("select by command name"),
        )
        .arg(
            Arg::new("pid")
                .short('p')
                .long("pid")
                .action(ArgAction::Append)
                .value_parser(parse_numeric_list)
                .help("select by process ID"),
        )
        .arg(
            Arg::new("ppid")
                .long("ppid")
                .action(ArgAction::Append)
                .value_parser(parse_numeric_list)
                .help("select by parent process ID"),
        )
        .arg(
            Arg::new("sid")
                .long("sid")
                .action(ArgAction::Append)
                .value_parser(parse_numeric_list)
                .help("select by session ID"),
        )
        .arg(
            Arg::new("real-group")
                .short('G')
                .long("Group")
                .action(ArgAction::Append)
                .value_parser(parse_gid_list)
                .help("select by real group ID (RGID) or name"),
        )
        .arg(
            Arg::new("effective-group")
                .short('g')
                .long("group")
                .action(ArgAction::Append)
                .value_parser(parse_gid_list)
                .help("select by effective group ID (EGID) or name"),
        )
        .arg(
            Arg::new("real-user")
                .short('U')
                .long("User")
                .action(ArgAction::Append)
                .value_parser(parse_uid_list)
                .help("select by real user ID (RUID) or name"),
        )
        .arg(
            Arg::new("effective-user")
                .long("user")
                .action(ArgAction::Append)
                .value_parser(parse_uid_list)
                .help("select by effective user ID (EUID) or name"),
        )
        .arg(
            Arg::new("quick-pid")
                .short('q')
                .long("quick-pid")
                .action(ArgAction::Append)
                .value_parser(parse_numeric_list)
                .help("quick process selection by PID"),
        )
}
