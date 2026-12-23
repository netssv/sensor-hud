//! CPU, memory, swap, load average, and kernel PSI pressure collectors.

use std::fs;
use std::path::Path;

#[derive(Clone, Debug, Default)]
pub struct SystemMetrics {
    pub cpu_pct: f64,
    pub cpu_avg_ghz: Option<f64>,
    pub load_1m: f64,
    pub ram_used_gb: f64,
    pub ram_total_gb: f64,
    pub ram_pct: f64,
    pub swap_used_gb: f64,
    pub swap_total_gb: f64,
    pub psi_cpu: f64,
    pub psi_mem: f64,
    pub psi_io: f64,
}

pub struct SysMetricsCollector {
    prev_total: u64,
    prev_idle: u64,
}

impl SysMetricsCollector {
    pub fn new() -> Self {
        let (prev_total, prev_idle) = fs::read_to_string("/proc/stat")
            .ok()
            .and_then(|s| parse_proc_stat_cpu(&s))
            .unwrap_or((0, 0));
        Self { prev_total, prev_idle }
    }

    pub fn poll(&mut self) -> SystemMetrics {
        let mut m = SystemMetrics::default();
        if let Ok(stat) = fs::read_to_string("/proc/stat") {
            if let Some((tot, idle)) = parse_proc_stat_cpu(&stat) {
                let dt = tot.saturating_sub(self.prev_total);
                let di = idle.saturating_sub(self.prev_idle);
                if dt > 0 {
                    m.cpu_pct = (((dt - di) as f64 / dt as f64) * 100.0).clamp(0.0, 100.0);
                }
                self.prev_total = tot;
                self.prev_idle = idle;
            }
        }
        m.cpu_avg_ghz = read_avg_cpu_ghz();
        if let Ok(la) = fs::read_to_string("/proc/loadavg") {
            m.load_1m = la.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0.0);
        }
        if let Ok(mem) = fs::read_to_string("/proc/meminfo") {
            let (ru, rt, su, st) = parse_meminfo_gb(&mem);
            m.ram_used_gb = ru;
            m.ram_total_gb = rt;
            m.ram_pct = if rt > 0.0 { (ru / rt * 100.0).clamp(0.0, 100.0) } else { 0.0 };
            m.swap_used_gb = su;
            m.swap_total_gb = st;
        }
        m.psi_cpu = read_psi_avg10("/proc/pressure/cpu");
        m.psi_mem = read_psi_avg10("/proc/pressure/memory");
        m.psi_io = read_psi_avg10("/proc/pressure/io");
        m
    }
}

pub fn parse_proc_stat_cpu(raw: &str) -> Option<(u64, u64)> {
    let line = raw.lines().find(|l| l.starts_with("cpu "))?;
    let nums: Vec<u64> = line.split_whitespace().skip(1).filter_map(|s| s.parse().ok()).collect();
    if nums.len() < 4 {
        return None;
    }
    let total: u64 = nums.iter().sum();
    let idle = nums[3] + nums.get(4).copied().unwrap_or(0);
    Some((total, idle))
}

pub fn parse_meminfo_gb(raw: &str) -> (f64, f64, f64, f64) {
    let (mut total_kb, mut avail_kb, mut sw_tot_kb, mut sw_free_kb) = (0.0, 0.0, 0.0, 0.0);
    for line in raw.lines() {
        let mut parts = line.split_whitespace();
        let key = parts.next().unwrap_or("");
        let val = parts.next().and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
        match key {
            "MemTotal:" => total_kb = val,
            "MemAvailable:" => avail_kb = val,
            "SwapTotal:" => sw_tot_kb = val,
            "SwapFree:" => sw_free_kb = val,
            _ => {}
        }
    }
    let gib = 1024.0 * 1024.0;
    let ram_tot = total_kb / gib;
    let ram_used = (total_kb - avail_kb).max(0.0) / gib;
    let sw_tot = sw_tot_kb / gib;
    let sw_used = (sw_tot_kb - sw_free_kb).max(0.0) / gib;
    (ram_used, ram_tot, sw_used, sw_tot)
}

pub fn parse_psi_some_avg10(raw: &str) -> f64 {
    let Some(line) = raw.lines().find(|l| l.starts_with("some ")) else { return 0.0; };
    for tok in line.split_whitespace() {
        if let Some(rest) = tok.strip_prefix("avg10=") {
            if let Ok(v) = rest.parse::<f64>() {
                return v.max(0.0);
            }
        }
    }
    0.0
}

fn read_psi_avg10(path: &str) -> f64 {
    fs::read_to_string(path).map(|s| parse_psi_some_avg10(&s)).unwrap_or(0.0)
}

fn read_avg_cpu_ghz() -> Option<f64> {
    let base = Path::new("/sys/devices/system/cpu/cpufreq");
    let entries = fs::read_dir(base).ok()?;
    let (mut sum_khz, mut count) = (0.0, 0usize);
    for ent in entries.flatten() {
        let name = ent.file_name().to_string_lossy().into_owned();
        if name.starts_with("policy") {
            if let Ok(raw) = fs::read_to_string(ent.path().join("scaling_cur_freq")) {
                if let Ok(khz) = raw.trim().parse::<f64>() {
                    sum_khz += khz;
                    count += 1;
                }
            }
        }
    }
    if count > 0 { Some(sum_khz / count as f64 / 1_000_000.0) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_stat_meminfo_and_psi() {
        let (tot, idle) = parse_proc_stat_cpu("cpu  100 0 50 800 50 0 0 0\n").unwrap();
        assert_eq!(tot, 1000);
        assert_eq!(idle, 850);

        let (ru, rt, su, st) = parse_meminfo_gb("MemTotal: 16777216 kB\nMemAvailable: 8388608 kB\nSwapTotal: 4194304 kB\nSwapFree: 3145728 kB\n");
        assert!((rt - 16.0).abs() < 0.01 && (ru - 8.0).abs() < 0.01);
        assert!((st - 4.0).abs() < 0.01 && (su - 1.0).abs() < 0.01);

        assert!((parse_psi_some_avg10("some avg10=1.45 avg60=0.20 avg300=0.05 total=10\n") - 1.45).abs() < 1e-4);
    }
}
