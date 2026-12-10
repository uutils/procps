// This file is part of the uutils procps package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use uutests::new_ucmd;

#[test]
fn test_invalid_arg() {
    new_ucmd!().arg("--definitely-invalid").fails().code_is(1);
}

#[test]
fn test_invalid_delay_and_scale() {
    for (args, msg) in [
        (&["-d", "0"][..], "delay must be positive integer"),
        (&["-d", "-1"], "delay must be positive integer"),
        (&["-d", "4294967296"], "too large delay value"),
        (&["-d", "abc"], "failed to parse argument: 'abc'"),
        (&["-d", "1.5"], "failed to parse argument: '1.5'"),
        (
            &["-d", "9223372036854775808"],
            "Numerical result out of range",
        ),
        (&["-s", "-5"], "scale cannot be negative"),
        (&["-s", "-0.5"], "scale cannot be negative"),
        (&["-s", "-1e-3"], "scale cannot be negative"),
        (&["-s", "abc"], "failed to parse argument: 'abc'"),
    ] {
        new_ucmd!()
            .args(args)
            .fails()
            .code_is(1)
            .no_stdout()
            .stderr_contains(msg);
    }
}
