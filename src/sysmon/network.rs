//! Off-thread network quality, jitter, signal strength, and Wi-Fi selector state.

use crate::sysmon::net_probe::{
    parse_default_gateway, parse_iw_link, parse_nmcli_wifi_list, parse_ping_stats, PingStats,
    WifiNetwork,
};
use crate::tuning::sysfs::detect_wifi_iface;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Default)]
pub struct NetworkSnapshot {
    pub iface: Option<String>,
    pub active_ssid: Option<String>,
    pub active_bssid: Option<String>,
    pub signal_dbm: Option<i32>,
    pub signal_pct: Option<u8>,
    pub freq_mhz: Option<u32>,
    pub tx_mbps: Option<f64>,
    pub gateway_ip: Option<String>,
    pub latency_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub peak_jitter_ms: Option<f64>,
    pub loss_pct: Option<f64>,
    pub networks: Vec<WifiNetwork>,
    pub status_msg: Option<String>,
}

pub struct NetworkMonitor {
    last: NetworkSnapshot,
    last_ping: Option<Instant>,
    last_scan: Option<Instant>,
}

impl NetworkMonitor {
    pub fn new() -> Self {
        Self { last: NetworkSnapshot::default(), last_ping: None, last_scan: None }
    }

    pub fn poll(&mut self, force_scan: bool) -> NetworkSnapshot {
        let now = Instant::now();
        let (gw, dev) = read_default_route();
        let iface = dev.or_else(detect_wifi_iface);
        self.last.gateway_ip = gw.clone();
        self.last.iface = iface.clone();

        if let Some(ref ifname) = iface {
            let (sig_dbm, tx_mbps, freq_mhz, bssid) = read_iw_link(ifname);
            self.last.signal_dbm = sig_dbm;
            self.last.tx_mbps = tx_mbps;
            self.last.freq_mhz = freq_mhz;
            self.last.active_bssid = bssid;
        }

        let need_scan = force_scan
            || self.last_scan.map(|t| now.duration_since(t) >= Duration::from_secs(10)).unwrap_or(true);
        if need_scan {
            let nets = scan_wifi_networks(force_scan);
            if !nets.is_empty() || force_scan {
                self.last.networks = nets;
            }
            self.last_scan = Some(now);
        }

        if let Some(act) = self.last.networks.iter().find(|n| n.in_use) {
            self.last.active_ssid = Some(act.ssid.clone());
            self.last.signal_pct = Some(act.signal_pct);
            if self.last.freq_mhz.is_none() && act.freq_mhz > 0 {
                self.last.freq_mhz = Some(act.freq_mhz);
            }
            if self.last.tx_mbps.is_none() && act.rate_mbps > 0 {
                self.last.tx_mbps = Some(act.rate_mbps as f64);
            }
        } else {
            self.last.active_ssid = None;
            self.last.signal_pct = self.last.signal_dbm.map(dbm_to_pct);
        }

        let need_ping = force_scan
            || self.last_ping.map(|t| now.duration_since(t) >= Duration::from_secs(8)).unwrap_or(true);
        if need_ping {
            if let Some(target) = gw.as_deref() {
                let p = run_ping_probe(target);
                self.last.latency_ms = p.latency_ms;
                self.last.jitter_ms = p.jitter_ms;
                self.last.peak_jitter_ms = p.peak_jitter_ms;
                self.last.loss_pct = p.loss_pct;
            } else {
                self.last.latency_ms = None;
                self.last.jitter_ms = None;
                self.last.peak_jitter_ms = None;
                self.last.loss_pct = None;
            }
            self.last_ping = Some(now);
        }

        self.last.clone()
    }

    pub fn rescan_now(&mut self) -> NetworkSnapshot {
        self.last.status_msg = None;
        self.poll(true)
    }

    pub fn connect_to(&mut self, ssid: &str, bssid: &str) -> NetworkSnapshot {
        match connect_wifi_network(ssid, bssid) {
            Ok(name) => self.last.status_msg = Some(format!("Conectado a {name}")),
            Err(err) => self.last.status_msg = Some(err),
        }
        self.last_ping = None;
        self.poll(true)
    }
}

fn dbm_to_pct(dbm: i32) -> u8 {
    ((dbm + 100) * 2).clamp(0, 100) as u8
}

fn read_default_route() -> (Option<String>, Option<String>) {
    let Ok(out) = Command::new("ip").args(["route", "show", "default"]).stderr(Stdio::null()).output() else {
        return (None, None);
    };
    match parse_default_gateway(&String::from_utf8_lossy(&out.stdout)) {
        Some((gw, dev)) => (Some(gw), Some(dev)),
        None => (None, None),
    }
}

fn read_iw_link(iface: &str) -> (Option<i32>, Option<f64>, Option<u32>, Option<String>) {
    let Ok(out) = Command::new("iw").args(["dev", iface, "link"]).stderr(Stdio::null()).output() else {
        return (None, None, None, None);
    };
    parse_iw_link(&String::from_utf8_lossy(&out.stdout))
}

fn run_ping_probe(target: &str) -> PingStats {
    let Ok(out) = Command::new("ping").args(["-n", "-c", "4", "-i", "0.15", "-W", "1", target]).stderr(Stdio::null()).output() else {
        return PingStats::default();
    };
    parse_ping_stats(&String::from_utf8_lossy(&out.stdout))
}

fn scan_wifi_networks(rescan: bool) -> Vec<WifiNetwork> {
    let flag = if rescan { "yes" } else { "no" };
    let Ok(out) = Command::new("nmcli")
        .args(["-t", "-f", "IN-USE,SSID,BSSID,FREQ,RATE,SIGNAL,SECURITY", "dev", "wifi", "list", "--rescan", flag])
        .stderr(Stdio::null())
        .output()
    else { return Vec::new(); };
    if !out.status.success() { return Vec::new(); }
    parse_nmcli_wifi_list(&String::from_utf8_lossy(&out.stdout))
}

fn connect_wifi_network(ssid: &str, bssid: &str) -> Result<String, String> {
    let mut args = vec!["dev", "wifi", "connect", ssid];
    if !bssid.is_empty() { args.push("bssid"); args.push(bssid); }
    let out = Command::new("nmcli").args(&args).output().map_err(|e| e.to_string())?;
    if out.status.success() { return Ok(ssid.to_string()); }
    let up = Command::new("nmcli").args(["connection", "up", ssid]).output().map_err(|e| e.to_string())?;
    if up.status.success() { return Ok(ssid.to_string()); }
    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
    Err(if err.is_empty() { "No se pudo conectar".into() } else { err.chars().take(48).collect() })
}
