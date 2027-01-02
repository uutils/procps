// This file is part of the uutils procps package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use clap::{crate_version, Arg, ArgAction, Command};
use std::env;
use uucore::error::UResult;

#[cfg(target_os = "linux")]
mod linux {
    use std::fs::File;
    use std::io::Read;
    use std::path::{Path, PathBuf};
    use uucore::error::{FromIo, UIoError};
    use walkdir::WalkDir;

    const PROC_SYS_ROOT: &str = "/proc/sys";

    /// Like procps-ng, listings leave out these variables, which have a `_ms`
    /// replacement, unless --deprecated is given.
    const DEPRECATED: [&str; 2] = ["base_reachable_time", "retrans_time"];

    pub fn get_all_sysctl_variables(deprecated: bool) -> Vec<String> {
        get_sysctl_variables(Path::new(PROC_SYS_ROOT), deprecated)
    }

    fn get_sysctl_variables(root: &Path, deprecated: bool) -> Vec<String> {
        let mut ret = vec![];
        for entry in WalkDir::new(root) {
            match entry {
                Ok(e) => {
                    if e.file_type().is_file()
                        && (deprecated || !DEPRECATED.iter().any(|name| e.file_name() == *name))
                    {
                        if let Some(s) = e
                            .path()
                            .strip_prefix(PROC_SYS_ROOT)
                            .ok()
                            .and_then(Path::to_str)
                        {
                            ret.push(s.to_owned());
                        }
                    }
                }
                Err(e) => {
                    uucore::show_error!("{}", e);
                }
            }
        }
        ret
    }

    /// Returns the variables under `var` when it names a directory, like `kernel.random`.
    pub fn directory_variables(var: &str, deprecated: bool) -> Option<Vec<String>> {
        let path = variable_path(var);
        // Operands like /proc/sys/kernel arrive here as ".proc.sys.kernel", which procps-ng
        // fails on.
        if var.starts_with('.') || !path.is_dir() {
            return None;
        }
        Some(get_sysctl_variables(&path, deprecated))
    }

    /// Swaps '.' and '/', which turns a name into its path under /proc/sys and back. A '.'
    /// inside a path component, as in the interface eth0.100, is a '/' in the name.
    fn swap_separators(var: &str) -> String {
        let swapped = var
            .bytes()
            .map(|b| match b {
                b'.' => b'/',
                b'/' => b'.',
                b => b,
            })
            .collect();
        String::from_utf8(swapped).expect("swapping two ASCII bytes keeps UTF-8 valid")
    }

    /// Like procps-ng, an operand whose first separator is '/' is a path, so
    /// net/ipv4/conf/eth0.100/forwarding is the variable net.ipv4.conf.eth0/100.forwarding.
    pub fn normalize_var(var: &str) -> String {
        if var
            .find(['.', '/'])
            .is_some_and(|i| var.as_bytes()[i] == b'/')
        {
            swap_separators(var)
        } else {
            var.to_string()
        }
    }

    pub fn variable_path(var: &str) -> PathBuf {
        // Not Path::join: a name starting with '.', like .etc.hostname, would turn into an
        // absolute path and replace PROC_SYS_ROOT.
        PathBuf::from(format!("{PROC_SYS_ROOT}/{}", swap_separators(var)))
    }

    pub fn get_sysctl(var: &str) -> std::io::Result<String> {
        // Some handlers, like dev.cdrom.info's, only answer a read at offset 0
        let mut file = File::open(variable_path(var))?;
        let mut first = [0; 1024];
        let n = file.read(&mut first)?;
        let mut value = String::new();
        (&first[..n]).chain(file).read_to_string(&mut value)?;
        Ok(value.trim_end().to_string())
    }

    pub fn set_sysctl(var: &str, value: &str) -> std::io::Result<()> {
        std::fs::write(variable_path(var), value)
    }

    pub fn format_variable(var: &str, value: &str, names: bool, values: bool) -> String {
        if names {
            return format!("{var}\n");
        }
        value
            .split('\n')
            .map(|line| {
                if values {
                    format!("{line}\n")
                } else {
                    format!("{var} = {line}\n")
                }
            })
            .collect()
    }

    /// Like procps-ng, a key that cannot be read by its owner, such as
    /// vm.drop_caches, is skipped without a word.
    pub fn is_write_only(var: &str) -> bool {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(variable_path(var))
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o400 == 0)
    }

    pub fn handle_one_arg(
        var_or_assignment: &str,
        quiet: bool,
    ) -> Result<Option<(String, String)>, Box<UIoError>> {
        let mut split = var_or_assignment.splitn(2, '=');
        let var = normalize_var(split.next().expect("Split always returns at least 1 value"));

        if let Some(value_to_set) = split.next() {
            set_sysctl(&var, value_to_set)
                .map_err(|e| e.map_err_context(|| format!("error writing key '{var}'")))?;
            if quiet {
                Ok(None)
            } else {
                Ok(Some((var, value_to_set.to_string())))
            }
        } else {
            if is_write_only(&var) {
                return Ok(None);
            }
            let value = get_sysctl(&var)
                .map_err(|e| e.map_err_context(|| format!("error reading key '{var}'")))?;
            Ok(Some((var, value)))
        }
    }
}
#[cfg(target_os = "linux")]
use linux::*;

/// An error about the command line, followed by a pointer to `--help`.
#[cfg(target_os = "linux")]
fn usage_error(msg: &str) -> Box<dyn uucore::error::UError> {
    uucore::error::USimpleError::new(
        1,
        format!(
            "{msg}\nTry `{} --help' for more information.",
            uucore::util_name()
        ),
    )
}

#[cfg(target_os = "linux")]
#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    let args: Vec<_> = args.collect();
    let matches = uu_app().try_get_matches_from(&args)?;
    let names = matches.get_flag("names");
    let deprecated = matches.get_flag("deprecated");

    let vars = if matches.get_flag("all") {
        get_all_sysctl_variables(deprecated)
    } else if let Some(vars) = matches.get_many::<String>("variables") {
        if names && matches.get_flag("quiet") {
            return Err(usage_error("options -N and -q cannot coexist"));
        }
        vars.cloned().collect()
    } else if args.len() > 1 {
        // Options without any variable, as in procps-ng.
        return Err(usage_error("no variables specified"));
    } else {
        // No arguments at all: the usage goes to stderr and the status is 1.
        eprintln!("{}", uu_app().render_help());
        return Err(uucore::error::ExitCode::new(1));
    };
    let write = matches.get_flag("write");

    for var_or_assignment in vars {
        if !var_or_assignment.contains('=') {
            // With -w every argument must be an assignment. Like procps-ng,
            // one without a value is reported and skipped.
            if write {
                uucore::show!(uucore::error::USimpleError::new(
                    1,
                    "command line(0): invalid syntax, continuing..."
                ));
                continue;
            }
            if !var_or_assignment.is_empty() {
                if let Some(dir_vars) =
                    directory_variables(&normalize_var(&var_or_assignment), deprecated)
                {
                    for var in dir_vars {
                        if names {
                            let var = normalize_var(&var);
                            if !is_write_only(&var) {
                                println!("{var}");
                            }
                        } else {
                            print_one_arg(&var, &matches);
                        }
                    }
                    continue;
                }
            }
        }
        print_one_arg(&var_or_assignment, &matches);
    }

    Ok(())
}

#[cfg(target_os = "linux")]
fn print_one_arg(var_or_assignment: &str, matches: &clap::ArgMatches) {
    match handle_one_arg(var_or_assignment, matches.get_flag("quiet")) {
        Ok(None) => (),
        Ok(Some((var, value))) => {
            let names = matches.get_flag("names");
            let values = matches.get_flag("values");
            print!("{}", format_variable(&var, &value, names, values));
        }
        Err(e) => {
            if !matches.get_flag("ignore") {
                uucore::show!(e);
            }
        }
    }
}

#[cfg(not(target_os = "linux"))]
#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    let _matches: clap::ArgMatches = uu_app().try_get_matches_from(args)?;

    Err(uucore::error::USimpleError::new(
        1,
        "`sysctl` currently only supports Linux.",
    ))
}

pub fn uu_app() -> Command {
    Command::new(uucore::util_name())
        .version(crate_version!())
        .about("Show or modify kernel parameters at runtime")
        .override_usage("sysctl [options] [variable[=value]]...")
        .infer_long_args(true)
        .arg(
            Arg::new("variables")
                .value_name("VARIABLE[=VALUE]")
                .action(ArgAction::Append),
        )
        .arg(
            Arg::new("all")
                .short('a')
                .visible_short_aliases(['A', 'X'])
                .long("all")
                .action(ArgAction::SetTrue)
                .help("Display all variables"),
        )
        .arg(
            Arg::new("deprecated")
                .long("deprecated")
                .action(ArgAction::SetTrue)
                .help("Include deprecated parameters in listings"),
        )
        .arg(
            Arg::new("names")
                .short('N')
                .long("names")
                .action(ArgAction::SetTrue)
                .help("Only print names"),
        )
        .arg(
            Arg::new("values")
                .short('n')
                .long("values")
                .action(ArgAction::SetTrue)
                .help("Only print values"),
        )
        .arg(
            Arg::new("ignore")
                .short('e')
                .long("ignore")
                .action(ArgAction::SetTrue)
                .help("Ignore errors"),
        )
        .arg(
            Arg::new("quiet")
                .short('q')
                .long("quiet")
                .action(ArgAction::SetTrue)
                .help("Do not print when setting variables"),
        )
        .arg(
            Arg::new("write")
                .short('w')
                .long("write")
                .action(ArgAction::SetTrue)
                .help("Enable writing a value to variable"),
        )
        .arg(
            Arg::new("noop_o")
                .short('o')
                .action(ArgAction::SetTrue)
                .help("Does nothing, for BSD compatibility"),
        )
        .arg(
            Arg::new("noop_x")
                .short('x')
                .action(ArgAction::SetTrue)
                .help("Does nothing, for BSD compatibility"),
        )
}

#[cfg(test)]
#[cfg(target_os = "linux")]
mod tests {
    use super::*;

    #[test]
    fn test_format_multiline_value() {
        let value = "line 1\nline 2";
        assert_eq!(format_variable("a.b", value, true, false), "a.b\n");
        assert_eq!(format_variable("a.b", value, true, true), "a.b\n");
        assert_eq!(
            format_variable("a.b", value, false, true),
            "line 1\nline 2\n"
        );
        assert_eq!(
            format_variable("a.b", value, false, false),
            "a.b = line 1\na.b = line 2\n"
        );
    }

    #[test]
    fn test_dot_inside_a_path_component() {
        let path = std::path::Path::new;
        assert_eq!(
            variable_path("net.ipv4.conf.eth0/100.forwarding"),
            path("/proc/sys/net/ipv4/conf/eth0.100/forwarding")
        );
        assert_eq!(
            normalize_var("net/ipv4/conf/eth0.100/forwarding"),
            "net.ipv4.conf.eth0/100.forwarding"
        );
        assert_eq!(
            normalize_var("net.ipv4.conf.eth0/100.forwarding"),
            "net.ipv4.conf.eth0/100.forwarding"
        );
        assert_eq!(normalize_var("kernel/ostype"), "kernel.ostype");
        // A name starting with '.' stays under /proc/sys
        assert_eq!(
            variable_path(".etc.hostname"),
            path("/proc/sys/etc/hostname")
        );
    }
}
