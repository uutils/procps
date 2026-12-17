// This file is part of the uutils procps package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use clap::{crate_version, Arg, Command};
#[cfg(unix)]
use nix::{sys::signal, sys::signal::Signal, unistd::Pid};
use std::ffi::OsString;
use uu_snice::{
    collect_pids, construct_verbose_result, print_signals, process_matcher, ActionResult,
};
use uucore::error::{UResult, USimpleError};
#[cfg(unix)]
use uucore::signals::signal_by_name_or_value;

#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    #[allow(unused_mut)]
    let mut args: Vec<OsString> = args.collect();
    #[cfg(unix)]
    let hyphenated_signal = take_hyphenated_signal(&mut args);
    let matches = uu_app().try_get_matches_from(args)?;
    let settings = process_matcher::Settings::try_new(&matches)?;

    // Case0: Print SIGNALS
    if let Some(display) = &settings.display {
        print_signals(display);
        return Ok(());
    }

    // Case1: Send signal
    let take_action = !settings.no_action;
    if let Some(targets) = settings.expressions {
        let pids = collect_pids(&targets);

        #[cfg(unix)]
        let signal_str = hyphenated_signal.or_else(|| matches.get_one::<String>("signal").cloned());

        // `None` is signal 0: only check that the processes can be signalled
        #[cfg(unix)]
        let signal = match signal_str {
            Some(sig) => match signal_by_name_or_value(&sig) {
                Some(0) => None,
                Some(value) => Some(Signal::try_from(value as i32)?),
                None => return Err(USimpleError::new(1, format!("unknown signal name {sig}"))),
            },
            None => Some(Signal::SIGTERM),
        };

        #[cfg(unix)]
        let results = perform_action(&pids, signal, take_action, settings.interactive);
        #[cfg(not(unix))]
        let results: Vec<Option<ActionResult>> = Vec::new();

        if results.iter().all(|it| it.is_none()) || results.is_empty() {
            return Err(USimpleError::new(1, "no process selection criteria"));
        }

        let error_only = settings.warnings || !settings.verbose;
        if settings.verbose || settings.warnings {
            let output = construct_verbose_result(&pids, &results, error_only, take_action)
                .trim()
                .to_owned();
            println!("{output}");
        } else if !take_action {
            pids.iter().for_each(|pid| println!("{pid}"));
        }
    }

    Ok(())
}

/// Removes a signal written like an option (`-9`, `-KILL`, `-SIGKILL`) from the
/// arguments and returns it without its hyphen.
#[cfg(unix)]
fn take_hyphenated_signal(args: &mut Vec<OsString>) -> Option<String> {
    let pos = args.iter().skip(1).position(|arg| {
        arg.to_str()
            .and_then(|arg| arg.strip_prefix('-'))
            .is_some_and(|name| {
                !name.starts_with('-')
                    && !name.is_empty()
                    && (name.bytes().all(|b| b.is_ascii_digit())
                        || (name.bytes().all(|b| b.is_ascii_alphanumeric())
                            && signal_by_name_or_value(name).is_some()))
            })
    })? + 1;
    args.remove(pos)
        .into_string()
        .ok()
        .map(|arg| arg[1..].to_owned())
}

#[cfg(unix)]
fn perform_action(
    pids: &[u32],
    signal: Option<Signal>,
    take_action: bool,
    ask: bool,
) -> Vec<Option<ActionResult>> {
    let sig = if take_action { signal } else { None };
    pids.iter()
        .map(|pid| {
            if !ask || uu_snice::ask_user(*pid) {
                Some(match signal::kill(Pid::from_raw(*pid as i32), sig) {
                    Ok(_) => ActionResult::Success,
                    Err(_) => ActionResult::PermissionDenied,
                })
            } else {
                // won't be used, but we need to return (not None)
                Some(ActionResult::Success)
            }
        })
        .collect()
}

#[allow(clippy::cognitive_complexity)]
pub fn uu_app() -> Command {
    Command::new(uucore::util_name())
        .version(crate_version!())
        .about("Report processes matching an expression and send a signal to them")
        .override_usage("skill [signal] [options] <expression>")
        .infer_long_args(true)
        .arg_required_else_help(true)
        .arg(Arg::new("signal"))
        .args(uu_snice::clap_args())
}
