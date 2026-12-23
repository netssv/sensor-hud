//! Read-only Top 3 CPU and Top 3 RAM process scanner via `/proc`.

use crate::sysmon::metrics::parse_proc_stat_cpu;
use std::collections::HashMap;
use std::fs;

#[derive(Clone, Debug, Default)]
pub struct ProcEntry {
    pub name: String,
    pub cpu_pct: f64,
    pub ram_mb: f64,
}

#[derive(Clone, Debug, Default)]
pub struct TopProcs {
    pub by_cpu: Vec<ProcEntry>,
    pub by_ram: Vec<ProcEntry>,
}

pub struct ProcMonitor {
    prev_sys_total: u64,
    prev_pid_ticks: HashMap<u32, u64>,
    page_mb: f64,
}

impl ProcMonitor {
    pub fn new() -> Self {
        let page_bytes = unsafe { libc::sysconf(libc::_SC_PAGESIZE) }.max(4096) as f64;
        Self {
            prev_sys_total: read_total_ticks().unwrap_or(0),
            prev_pid_ticks: HashMap::new(),
            page_mb: page_bytes / (1024.0 * 1024.0),
        }
    }

    pub fn poll(&mut self) -> TopProcs {
        let cur_total = read_total_ticks().unwrap_or(self.prev_sys_total);
        let dt = cur_total.saturating_sub(self.prev_sys_total);
        self.prev_sys_total = cur_total;

        let mut next_ticks = HashMap::new();
        let mut entries = Vec::new();
        let Ok(dir) = fs::read_dir("/proc") else { return TopProcs::default(); };

        for ent in dir.flatten() {
            let Ok(pid) = ent.file_name().to_string_lossy().parse::<u32>() else { continue; };
            let p = ent.path();
            let Ok(stat) = fs::read_to_string(p.join("stat")) else { continue; };
            let Some((comm, proc_ticks)) = parse_proc_stat_line(&stat) else { continue; };
            let name = fs::read_to_string(p.join("comm"))
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or(comm);
            let ram_mb = fs::read_to_string(p.join("statm"))
                .ok()
                .and_then(|s| s.split_whitespace().nth(1).and_then(|r| r.parse::<f64>().ok()))
                .map(|pages| pages * self.page_mb)
                .unwrap_or(0.0);

            let cpu_pct = if dt > 0 {
                let prev = self.prev_pid_ticks.get(&pid).copied().unwrap_or(proc_ticks);
                let dp = proc_ticks.saturating_sub(prev);
                ((dp as f64 / dt as f64) * 100.0).clamp(0.0, 100.0)
            } else {
                0.0
            };
            next_ticks.insert(pid, proc_ticks);
            entries.push(ProcEntry { name, cpu_pct, ram_mb });
        }
        self.prev_pid_ticks = next_ticks;

        let mut by_cpu = entries.clone();
        by_cpu.sort_by(|a, b| b.cpu_pct.total_cmp(&a.cpu_pct));
        by_cpu.truncate(3);

        entries.sort_by(|a, b| b.ram_mb.total_cmp(&a.ram_mb));
        entries.truncate(3);

        TopProcs { by_cpu, by_ram: entries }
    }
}

fn read_total_ticks() -> Option<u64> {
    let raw = fs::read_to_string("/proc/stat").ok()?;
    parse_proc_stat_cpu(&raw).map(|(t, _)| t)
}

pub fn parse_proc_stat_line(raw: &str) -> Option<(String, u64)> {
    let lparen = raw.find('(')?;
    let rparen = raw.rfind(')')?;
    if rparen <= lparen {
        return None;
    }
    let comm = raw[lparen + 1..rparen].to_string();
    let rest: Vec<&str> = raw[rparen + 2..].split_whitespace().collect();
    // After ')': field 0 is state, 11 is utime (14th overall), 12 is stime (15th overall)
    let utime = rest.get(11)?.parse::<u64>().ok()?;
    let stime = rest.get(12)?.parse::<u64>().ok()?;
    Some((comm, utime + stime))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_proc_stat_with_parens_and_spaces() {
        let sample = "4210 (Web Content (1)) S 1 2 3 0 -1 4194304 10 0 0 0 150 45 0 0 20 0 4 0 100";
        let (name, ticks) = parse_proc_stat_line(sample).unwrap();
        assert_eq!(name, "Web Content (1)");
        assert_eq!(ticks, 195);
    }
}
