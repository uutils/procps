// This file is part of the uutils procps package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use uutests::new_ucmd;

#[test]
fn test_invalid_arg() {
    new_ucmd!().arg("--definitely-invalid").fails().code_is(1);
}

#[cfg(target_os = "linux")]
mod linux {

    use uutests::new_ucmd;

    #[test]
    fn test_get_simple() {
        new_ucmd!()
            .arg("kernel.ostype")
            .arg("fs.overflowuid")
            .succeeds()
            .stdout_is("kernel.ostype = Linux\nfs.overflowuid = 65534\n");
    }

    #[test]
    fn test_get_value_only() {
        new_ucmd!()
            .arg("-n")
            .arg("kernel.ostype")
            .arg("fs.overflowuid")
            .succeeds()
            .stdout_is("Linux\n65534\n");
    }

    #[test]
    fn test_get_value_answered_only_at_offset_0() {
        // The handler behind dev.cdrom.info answers only a read at offset 0, so the
        // value has to come in one read. Not every machine has the cdrom module.
        if !std::path::Path::new("/proc/sys/dev/cdrom/info").exists() {
            println!("Test skipped; /proc/sys/dev/cdrom/info does not exist");
            return;
        }
        new_ucmd!()
            .arg("-n")
            .arg("dev.cdrom.info")
            .succeeds()
            .stdout_contains("drive name:");
    }

    #[test]
    fn test_get_key_only() {
        new_ucmd!()
            .arg("-N")
            .arg("kernel.ostype")
            .arg("fs.overflowuid")
            .succeeds()
            .stdout_is("kernel.ostype\nfs.overflowuid\n");
    }

    #[test]
    fn test_continues_on_error() {
        new_ucmd!()
            .arg("nonexisting")
            .arg("kernel.ostype")
            .fails()
            .stdout_is("kernel.ostype = Linux\n")
            .stderr_is("sysctl: error reading key 'nonexisting': No such file or directory\n");
    }

    #[test]
    fn test_name_starting_with_a_dot_stays_under_proc_sys() {
        // .proc.version is /proc/sys//proc/version, which does not exist, not /proc/version
        new_ucmd!()
            .arg(".proc.version")
            .fails()
            .code_is(1)
            .no_stdout()
            .stderr_is("sysctl: error reading key '.proc.version': No such file or directory\n");
    }

    #[test]
    fn test_slash_in_a_name() {
        // A '/' in a name stands for a '.' inside a path component, so this is
        // net/ipv4/conf/lo.forwarding, which does not exist
        new_ucmd!()
            .arg("net.ipv4.conf.lo/forwarding")
            .fails()
            .code_is(1)
            .no_stdout()
            .stderr_is(
                "sysctl: error reading key 'net.ipv4.conf.lo/forwarding': No such file or directory\n",
            );
        // An operand whose first separator is '/' is a path
        let forwarding = std::fs::read_to_string("/proc/sys/net/ipv4/conf/lo/forwarding").unwrap();
        new_ucmd!()
            .arg("net/ipv4/conf/lo/forwarding")
            .succeeds()
            .stdout_is(format!(
                "net.ipv4.conf.lo.forwarding = {}\n",
                forwarding.trim_end()
            ));
    }

    #[test]
    fn test_names_with_quiet() {
        new_ucmd!()
            .args(&["-N", "-q", "kernel.ostype"])
            .fails()
            .code_is(1)
            .no_stdout()
            .stderr_is("sysctl: options -N and -q cannot coexist\nTry `sysctl --help' for more information.\n");
        // With -a, -N and -q together still list every name, as procps-ng does.
        new_ucmd!()
            .args(&["-a", "-N", "-q"])
            .run()
            .stdout_contains_line("kernel.ostype")
            .stderr_does_not_contain("cannot coexist");
    }

    #[test]
    fn test_ignoring_errors() {
        new_ucmd!()
            .arg("-e")
            .arg("nonexisting")
            .arg("nonexisting2=foo")
            .arg("kernel.ostype")
            .succeeds()
            .stdout_is("kernel.ostype = Linux\n")
            .stderr_is("");
    }

    #[test]
    fn test_get_directory() {
        let poolsize = std::fs::read_to_string("/proc/sys/kernel/random/poolsize").unwrap();
        let poolsize = poolsize.trim_end();
        new_ucmd!()
            .arg("kernel.random")
            .succeeds()
            .stdout_contains_line(format!("kernel.random.poolsize = {poolsize}"))
            .stdout_contains("kernel.random.boot_id = ")
            .no_stderr();
        new_ucmd!()
            .args(&["-n", "kernel/random"])
            .succeeds()
            .stdout_contains_line(poolsize)
            .stdout_does_not_contain("kernel.random")
            .no_stderr();
    }

    #[test]
    fn test_get_directory_names() {
        for options in [vec!["-N"], vec!["--names"], vec!["-n", "-N"]] {
            new_ucmd!()
                .args(&options)
                .arg("kernel")
                .succeeds()
                .stdout_contains_line("kernel.ostype")
                .stdout_contains_line("kernel.random.boot_id")
                .stdout_does_not_contain(" = ")
                .no_stderr();
        }
        new_ucmd!()
            .args(&["-N", "/proc/sys/kernel"])
            .fails()
            .code_is(1)
            .no_stdout();
    }

    #[test]
    fn test_deprecated_variables_are_left_out_of_listings() {
        if !std::path::Path::new("/proc/sys/net/ipv4/neigh/lo/retrans_time").exists() {
            println!("Test skipped; /proc/sys/net/ipv4/neigh/lo/retrans_time does not exist");
            return;
        }
        for args in [&["-a"][..], &["net.ipv4.neigh.lo"]] {
            new_ucmd!()
                .args(args)
                .run()
                .stdout_contains("net.ipv4.neigh.lo.retrans_time_ms = ")
                .stdout_does_not_contain("net.ipv4.neigh.lo.retrans_time = ")
                .stdout_does_not_contain("net.ipv4.neigh.lo.base_reachable_time = ");
            new_ucmd!()
                .arg("--deprecated")
                .args(args)
                .run()
                .stdout_contains("net.ipv4.neigh.lo.retrans_time = ")
                .stdout_contains("net.ipv4.neigh.lo.base_reachable_time = ");
        }
        // A deprecated variable given by name is still shown.
        new_ucmd!()
            .args(&["-N", "net.ipv4.neigh.lo.retrans_time"])
            .succeeds()
            .stdout_is("net.ipv4.neigh.lo.retrans_time\n");
    }

    #[test]
    fn test_write_flag() {
        // -w is accepted for assignments; the write itself fails here as it
        // does without -w, and -e hides that error
        for flag in ["-w", "--write"] {
            new_ucmd!()
                .args(&["-e", flag, "nonexisting=foo"])
                .succeeds()
                .no_output();
        }
        new_ucmd!()
            .args(&["-w", "kernel.ostype"])
            .fails()
            .code_is(1)
            .no_stdout()
            .stderr_is("sysctl: command line(0): invalid syntax, continuing...\n");
        new_ucmd!()
            .arg("-w")
            .fails()
            .code_is(1)
            .no_stdout()
            .stderr_is(
                "sysctl: no variables specified\nTry `sysctl --help' for more information.\n",
            );
    }

    #[test]
    fn test_write_only_key_is_skipped() {
        // vm.drop_caches is --w------- on every kernel that has it
        if std::path::Path::new("/proc/sys/vm/drop_caches").exists() {
            new_ucmd!().arg("vm.drop_caches").succeeds().no_output();
            new_ucmd!()
                .args(&["-N", "vm.drop_caches"])
                .succeeds()
                .no_output();
            // Listings of a directory leave it out too
            for args in [&["vm"][..], &["-N", "vm"]] {
                new_ucmd!()
                    .args(args)
                    .run()
                    .stdout_contains("vm.swappiness")
                    .stdout_does_not_contain("vm.drop_caches");
            }
        }
    }

    #[test]
    fn test_options_without_variables() {
        for flag in ["-n", "-N", "-q", "-e"] {
            new_ucmd!()
                .arg(flag)
                .fails()
                .code_is(1)
                .no_stdout()
                .stderr_is(
                    "sysctl: no variables specified\nTry `sysctl --help' for more information.\n",
                );
        }
    }

    #[test]
    fn test_no_arguments_prints_usage_and_fails() {
        new_ucmd!()
            .fails()
            .code_is(1)
            .no_stdout()
            .stderr_contains("Usage:");
    }

    // procps-ng treats -o and -x as no-op flags (BSD compatibility), not options
    // that take a value. Without SetTrue, clap would consume the next operand.
    #[test]
    fn test_noop_flags_do_not_take_a_value() {
        new_ucmd!()
            .args(&["-o", "kernel.ostype"])
            .succeeds()
            .stdout_is("kernel.ostype = Linux\n");
        new_ucmd!()
            .args(&["-x", "kernel.ostype"])
            .succeeds()
            .stdout_is("kernel.ostype = Linux\n");
        new_ucmd!()
            .args(&["-o", "-n", "kernel.ostype"])
            .succeeds()
            .stdout_is("Linux\n");
        new_ucmd!()
            .args(&["-ox", "kernel.ostype"])
            .succeeds()
            .stdout_is("kernel.ostype = Linux\n");
    }
}

#[cfg(not(target_os = "linux"))]
mod non_linux {

    use uutests::new_ucmd;

    #[test]
    fn test_fails_on_unsupported_platforms() {
        new_ucmd!()
            .arg("-a")
            .fails()
            .code_is(1)
            .stderr_is("sysctl: `sysctl` currently only supports Linux.\n");
    }
}
