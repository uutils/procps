// This file is part of the uutils procps package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use crate::header::Memory;
use std::collections::HashMap;
use std::str::FromStr;

extern "C" {
    pub fn sd_booted() -> uucore::libc::c_int;
    pub fn sd_get_sessions(sessions: *mut *mut *mut uucore::libc::c_char) -> uucore::libc::c_int;
    pub fn sd_session_get_class(
        session: *const uucore::libc::c_char,
        class: *mut *mut uucore::libc::c_char,
    ) -> uucore::libc::c_int;
}

pub fn get_nusers_systemd() -> uucore::error::UResult<usize> {
    use std::ffi::CStr;
    use std::ptr;
    use uucore::error::USimpleError;
    use uucore::libc::*;

    // SAFETY: sd_booted to check if system is booted with systemd.
    unsafe {
        // systemd
        if sd_booted() > 0 {
            let mut sessions_list: *mut *mut c_char = ptr::null_mut();
            let mut num_user = 0;
            let sessions = sd_get_sessions(&mut sessions_list);

            if sessions > 0 {
                for i in 0..sessions {
                    let mut class: *mut c_char = ptr::null_mut();

                    if sd_session_get_class(
                        *sessions_list.add(i as usize) as *const c_char,
                        &mut class,
                    ) < 0
                    {
                        continue;
                    }
                    if CStr::from_ptr(class).to_str().unwrap().starts_with("user") {
                        num_user += 1;
                    }
                    free(class as *mut c_void);
                }
            }

            for i in 0..sessions {
                free(*sessions_list.add(i as usize) as *mut c_void);
            }
            free(sessions_list as *mut c_void);

            return Ok(num_user);
        }
    }
    Err(USimpleError::new(
        1,
        "could not retrieve number of logged users",
    ))
}

pub fn get_cpu_loads() -> Vec<uu_vmstat::CpuLoadRaw> {
    let mut cpu_loads = Vec::new();

    let file = std::fs::File::open(std::path::Path::new("/proc/stat")).unwrap(); // do not use `parse_proc_file` here because only one line is used
    let content = std::io::read_to_string(file).unwrap();

    for line in content.lines() {
        let tag = line.split_whitespace().next().unwrap();
        if tag != "cpu" && tag.starts_with("cpu") {
            let load = uu_vmstat::CpuLoadRaw::from_str(line.strip_prefix(tag).unwrap()).unwrap();
            cpu_loads.push(load);
        }
    }

    cpu_loads
}

pub fn get_memory() -> Memory {
    memory_from_meminfo(&uu_vmstat::Meminfo::current())
}

fn memory_from_meminfo(mem_info: &uu_vmstat::Meminfo) -> Memory {
    let total = mem_info.mem_total.0;
    let mut available = mem_info.mem_available.0;
    if available == 0 || available > total {
        available = mem_info.mem_free.0;
    }

    Memory {
        total,
        free: mem_info.mem_free.0,
        used: total - available,
        buff_cache: mem_info.buffers.0 + mem_info.cached.0 + mem_info.s_reclaimable.0,
        available,
        total_swap: mem_info.swap_total.0,
        free_swap: mem_info.swap_free.0,
        used_swap: mem_info.swap_total.0.saturating_sub(mem_info.swap_free.0),
    }
}

pub fn get_numa_nodes() -> HashMap<usize, Vec<usize>> {
    let mut map = HashMap::new();
    if let Ok(entries) = std::fs::read_dir("/sys/devices/system/node/") {
        for entry in entries.flatten() {
            let file_name = entry.file_name();
            let file_name = file_name.to_string_lossy();
            if file_name.starts_with("node") {
                let node_id = file_name.trim_start_matches("node").parse::<usize>();
                let node_id = match node_id {
                    Ok(id) => id,
                    Err(_) => continue,
                };

                let mut nodes = Vec::new();

                if let Ok(node_entries) = std::fs::read_dir(entry.path()) {
                    for node_entry in node_entries.flatten() {
                        let cpu_file_name = node_entry.file_name();
                        let cpu_file_name = cpu_file_name.to_string_lossy();
                        if cpu_file_name.starts_with("cpu") {
                            let cpu_id = cpu_file_name.trim_start_matches("cpu").parse::<usize>();
                            if let Ok(cpu_id) = cpu_id {
                                nodes.push(cpu_id);
                            }
                        }
                    }
                    nodes.sort();
                    map.insert(node_id, nodes);
                }
            }
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory(mem_available: u64, swap_free: u64) -> Memory {
        let meminfo = [
            ("MemTotal", 16000),
            ("MemFree", 4000),
            ("MemAvailable", mem_available),
            ("Buffers", 1000),
            ("Cached", 3000),
            ("SReclaimable", 2000),
            ("SwapCached", 0),
            ("Active", 0),
            ("Inactive", 0),
            ("SwapTotal", 1000),
            ("SwapFree", swap_free),
        ]
        .map(|(name, kib)| (name.to_string(), format!("{kib} kB")));
        memory_from_meminfo(&uu_vmstat::Meminfo::from_proc_map(&HashMap::from(meminfo)))
    }

    fn used_available_buff_cache(mem_available: u64) -> [u64; 3] {
        let memory = memory(mem_available, 1000);
        [memory.used, memory.available, memory.buff_cache].map(|bytes| bytes / 1024)
    }

    #[test]
    fn test_reclaimable_slab_is_not_used_memory() {
        assert_eq!(used_available_buff_cache(10000), [6000, 10000, 6000]);
        assert_eq!(used_available_buff_cache(9000), [7000, 9000, 6000]);
    }

    #[test]
    fn test_implausible_available_memory() {
        assert_eq!(used_available_buff_cache(17000), [12000, 4000, 6000]);
        assert_eq!(used_available_buff_cache(0), [12000, 4000, 6000]);
    }

    #[test]
    fn test_used_swap() {
        assert_eq!(memory(10000, 400).used_swap, 600 * 1024);
        // Some containers report more free than total swap
        assert_eq!(memory(10000, 1001).used_swap, 0);
    }
}
