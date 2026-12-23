//! Throttled systemd failed-unit and journalctl error collector.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Default)]
pub struct HealthSnapshot {
    pub failed_system: Vec<String>,
    pub failed_user: Vec<String>,
    pub journal_err_count: usize,
    pub last_error: Option<String>,
    pub recent_errors: Vec<String>,
}

impl HealthSnapshot {
    pub fn total_failed_units(&self) -> usize {
        self.failed_system.len() + self.failed_user.len()
    }
}

pub struct HealthCollector {
    cached: HealthSnapshot,
    last_refresh: Option<Instant>,
}

impl HealthCollector {
    pub fn new() -> Self {
        Self { cached: HealthSnapshot::default(), last_refresh: None }
    }

    pub fn poll(&mut self, force: bool) -> HealthSnapshot {
        let due = force
            || self
                .last_refresh
                .map(|t| t.elapsed() >= Duration::from_secs(10))
                .unwrap_or(true);
        if due {
            self.cached = collect_health_now();
            self.last_refresh = Some(Instant::now());
        }
        self.cached.clone()
    }
}

pub fn collect_health_now() -> HealthSnapshot {
    let failed_system = read_failed_units(&["--failed", "--no-legend", "--no-pager"]);
    let failed_user = read_failed_units(&["--user", "--failed", "--no-legend", "--no-pager"]);

    let j_out = Command::new("journalctl")
        .args(["-p", "err..emerg", "--since", "24 hours ago", "--no-pager", "-o", "short-iso"])
        .stderr(Stdio::null())
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();

    let (journal_err_count, last_error, recent_errors) = parse_journal_errors(&j_out);
    HealthSnapshot {
        failed_system,
        failed_user,
        journal_err_count,
        last_error,
        recent_errors,
    }
}

fn read_failed_units(args: &[&str]) -> Vec<String> {
    let Ok(out) = Command::new("systemctl").args(args).stderr(Stdio::null()).output() else {
        return Vec::new();
    };
    parse_failed_units_output(&String::from_utf8_lossy(&out.stdout))
}

pub fn parse_failed_units_output(raw: &str) -> Vec<String> {
    raw.lines()
        .filter_map(|line| {
            let trimmed = line.trim().trim_start_matches('●').trim();
            trimmed.split_whitespace().next().map(|u| u.to_string())
        })
        .filter(|u| !u.is_empty())
        .collect()
}

pub fn parse_journal_errors(raw: &str) -> (usize, Option<String>, Vec<String>) {
    let lines: Vec<String> = raw
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty() && !l.starts_with("-- "))
        .collect();
    let count = lines.len();
    let recent: Vec<String> = lines.iter().rev().take(25).cloned().collect();
    let last_error = recent.first().map(|l| compact_journal_line(l));
    (count, last_error, recent)
}

fn compact_journal_line(line: &str) -> String {
    // short-iso format: "2026-12-06T14:37:37-0600 hostname unit: message"
    let mut parts = line.splitn(3, ' ');
    let _ts = parts.next();
    let _host = parts.next();
    parts.next().unwrap_or(line).trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_failed_units_and_journal_lines() {
        let units = parse_failed_units_output("● foo.service loaded failed failed Foo\n  bar.service loaded failed failed Bar\n");
        assert_eq!(units, vec!["foo.service", "bar.service"]);

        let j = "2026-12-06T14:37:37-0600 fedora kernel: i2c Failed!\n-- No entries --\n2026-12-06T15:00:00-0600 fedora sudo: auth err\n";
        let (cnt, last, rec) = parse_journal_errors(j);
        assert_eq!(cnt, 2);
        assert_eq!(last.as_deref(), Some("sudo: auth err"));
        assert_eq!(rec.len(), 2);
    }
}
