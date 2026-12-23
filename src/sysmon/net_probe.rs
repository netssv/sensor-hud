//! Network CLI probes and parsers for nmcli, iw, ip route, and ping jitter/latency.

use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WifiNetwork {
    pub in_use: bool,
    pub ssid: String,
    pub bssid: String,
    pub freq_mhz: u32,
    pub rate_mbps: u32,
    pub signal_pct: u8,
    pub security: String,
}

impl WifiNetwork {
    pub fn band_label(&self) -> &'static str {
        match self.freq_mhz {
            5925..=7125 => "6G",
            4900..=5924 => "5G",
            2400..=2500 => "2.4G",
            _ => "WiFi",
        }
    }

    pub fn approx_dbm(&self) -> i32 {
        -100 + (self.signal_pct as i32) / 2
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PingStats {
    pub latency_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub peak_jitter_ms: Option<f64>,
    pub loss_pct: Option<f64>,
}

fn split_nmcli_escaped(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut cur = String::new();
    let mut esc = false;
    for ch in line.chars() {
        if esc {
            cur.push(ch);
            esc = false;
        } else if ch == '\\' {
            esc = true;
        } else if ch == ':' {
            fields.push(cur);
            cur = String::new();
        } else {
            cur.push(ch);
        }
    }
    fields.push(cur);
    fields
}

pub fn parse_nmcli_wifi_list(raw: &str) -> Vec<WifiNetwork> {
    let mut best: HashMap<(String, &'static str), WifiNetwork> = HashMap::new();
    for line in raw.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let cols = split_nmcli_escaped(line);
        if cols.len() < 7 {
            continue;
        }
        let in_use = cols[0].trim() == "*";
        let ssid = cols[1].trim().to_string();
        if ssid.is_empty() {
            continue;
        }
        let bssid = cols[2].trim().to_string();
        let freq_mhz = cols[3].split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0);
        let rate_mbps = cols[4].split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0);
        let signal_pct = cols[5].trim().parse::<u8>().unwrap_or(0).min(100);
        let security = cols[6].trim().to_string();
        let net = WifiNetwork { in_use, ssid, bssid, freq_mhz, rate_mbps, signal_pct, security };
        let key = (net.ssid.clone(), net.band_label());
        match best.get(&key) {
            Some(prev) if !net.in_use && (prev.in_use || prev.signal_pct >= net.signal_pct) => {}
            _ => {
                best.insert(key, net);
            }
        }
    }
    let mut list: Vec<WifiNetwork> = best.into_values().collect();
    list.sort_by(|a, b| {
        b.in_use
            .cmp(&a.in_use)
            .then_with(|| b.signal_pct.cmp(&a.signal_pct))
            .then_with(|| b.rate_mbps.cmp(&a.rate_mbps))
            .then_with(|| a.ssid.cmp(&b.ssid))
    });
    list.truncate(8);
    list
}

pub fn parse_iw_link(raw: &str) -> (Option<i32>, Option<f64>, Option<u32>, Option<String>) {
    let (mut sig_dbm, mut tx_mbps, mut freq_mhz, mut bssid) = (None, None, None, None);
    for line in raw.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("Connected to ") {
            bssid = rest.split_whitespace().next().map(|s| s.to_ascii_uppercase());
        } else if let Some(rest) = t.strip_prefix("freq:") {
            freq_mhz = rest.split_whitespace().next().and_then(|v| v.parse::<f64>().ok()).map(|f| f.round() as u32);
        } else if let Some(rest) = t.strip_prefix("signal:") {
            sig_dbm = rest.split_whitespace().next().and_then(|v| v.parse::<i32>().ok());
        } else if let Some(rest) = t.strip_prefix("tx bitrate:") {
            tx_mbps = rest.split_whitespace().next().and_then(|v| v.parse::<f64>().ok());
        }
    }
    (sig_dbm, tx_mbps, freq_mhz, bssid)
}

pub fn parse_default_gateway(raw: &str) -> Option<(String, String)> {
    let line = raw.lines().find(|l| l.starts_with("default "))?;
    let tokens: Vec<&str> = line.split_whitespace().collect();
    let gw = tokens.windows(2).find(|w| w[0] == "via").map(|w| w[1].to_string())?;
    let dev = tokens.windows(2).find(|w| w[0] == "dev").map(|w| w[1].to_string())?;
    Some((gw, dev))
}

pub fn parse_ping_stats(raw: &str) -> PingStats {
    let mut stats = PingStats::default();
    for line in raw.lines() {
        if let Some(idx) = line.find("% packet loss") {
            let prefix = &line[..idx];
            if let Some(tok) = prefix.split_whitespace().last() {
                stats.loss_pct = tok.parse::<f64>().ok();
            }
        }
        if let Some(eq_idx) = line.find(" = ") {
            if line.contains("rtt ") || line.contains("round-trip ") {
                let vals_str = line[eq_idx + 3..].split_whitespace().next().unwrap_or("");
                let nums: Vec<f64> = vals_str.split('/').filter_map(|s| s.parse().ok()).collect();
                if nums.len() >= 4 {
                    stats.latency_ms = Some(nums[1]);
                    stats.jitter_ms = Some(nums[3]);
                    stats.peak_jitter_ms = Some((nums[2] - nums[0]).max(0.0));
                }
            }
        }
    }
    stats
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nmcli_iw_gateway_and_ping() {
        let raw = " :Masita:90\\:9A\\:4A\\:89\\:3C\\:8A:2417 MHz:130 Mbit/s:92:WPA2\n\
                   *:Masita:6E\\:F1\\:7E\\:E3\\:F4\\:AD:5200 MHz:1170 Mbit/s:74:WPA2\n\
                    ::96\\:9A\\:4A\\:89\\:3C\\:8B:5200 MHz:1170 Mbit/s:100:WPA2\n";
        let nets = parse_nmcli_wifi_list(raw);
        assert_eq!(nets.len(), 2);
        assert!(nets[0].in_use);
        assert_eq!(nets[0].band_label(), "5G");
        assert_eq!(nets[0].bssid, "6E:F1:7E:E3:F4:AD");
        assert_eq!(nets[1].band_label(), "2.4G");

        let (sig, tx, freq, bssid) = parse_iw_link("Connected to 6e:f1:7e:e3:f4:ad (on wlp2s0)\n\tfreq: 5200.0\n\tsignal: -58 dBm\n\ttx bitrate: 1170.0 MBit/s\n");
        assert_eq!(sig, Some(-58));
        assert_eq!(freq, Some(5200));
        assert_eq!(tx, Some(1170.0));
        assert_eq!(bssid.as_deref(), Some("6E:F1:7E:E3:F4:AD"));

        let gw = parse_default_gateway("default via 192.168.68.1 dev wlp2s0 proto dhcp metric 600\n").unwrap();
        assert_eq!(gw, ("192.168.68.1".into(), "wlp2s0".into()));

        let p = parse_ping_stats("4 packets transmitted, 4 received, 0% packet loss, time 451ms\nrtt min/avg/max/mdev = 64.9/68.1/71.3/2.58 ms\n");
        assert_eq!(p.loss_pct, Some(0.0));
        assert!((p.latency_ms.unwrap() - 68.1).abs() < 0.01);
        assert!((p.jitter_ms.unwrap() - 2.58).abs() < 0.01);
    }
}
