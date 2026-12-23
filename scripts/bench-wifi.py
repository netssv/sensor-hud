#!/usr/bin/env python3
"""Wi-Fi A/B benchmark across BSSID pinning choices (idle + loaded latency).

Changes only the NetworkManager connection BSSID and restores it afterwards.
Usage: bench-wifi.py --con Masita --out results.json [--bssid LABEL=MAC ...]
"""
import argparse, json, re, statistics, subprocess, time

IFACE = "wlp2s0"
LOAD_URL = "https://speed.cloudflare.com/__down?bytes=200000000"


def sh(cmd, timeout=60):
    return subprocess.run(cmd, shell=True, capture_output=True, text=True, timeout=timeout).stdout


def ping(host, count, interval=0.1):
    out = sh(f"ping -c {count} -i {interval} -q -W 2 {host}", timeout=count * 3 + 10)
    loss = re.search(r"([\d.]+)% packet loss", out)
    m = re.search(r"= ([\d.]+)/([\d.]+)/([\d.]+)/([\d.]+)", out)
    if not m:
        return {"loss_pct": float(loss.group(1)) if loss else 100.0}
    mn, avg, mx, mdev = map(float, m.groups())
    return {"min": mn, "avg": avg, "max": mx, "jitter": mdev, "loss_pct": float(loss.group(1))}


def ping_samples(host, count, interval=0.2):
    out = sh(f"ping -c {count} -i {interval} -W 2 {host}", timeout=count * 3 + 10)
    vals = [float(x) for x in re.findall(r"time=([\d.]+) ms", out)]
    if not vals:
        return {}
    vals.sort()
    return {"avg": statistics.mean(vals), "p95": vals[int(len(vals) * 0.95) - 1],
            "max": vals[-1], "n": len(vals), "sent": count}


def link():
    info = sh(f"iw dev {IFACE} info")
    lk = sh(f"iw dev {IFACE} link")
    st = sh(f"iw dev {IFACE} station dump")
    g = lambda pat, s: (re.search(pat, s).group(1) if re.search(pat, s) else None)
    return {"bssid": g(r"Connected to ([0-9a-f:]+)", lk), "signal_dbm": g(r"signal:\s+(-?\d+)", lk),
            "width": g(r"width: (\d+ MHz)", info), "tx": g(r"tx bitrate: ([^\n]+)", lk),
            "rx": g(r"rx bitrate: ([^\n]+)", lk), "tx_retries": g(r"tx retries:\s+(\d+)", st),
            "tx_packets": g(r"tx packets:\s+(\d+)", st)}


def loaded_ping(seconds=12):
    dl = subprocess.Popen(f"curl -s -o /dev/null --max-time {seconds} '{LOAD_URL}'", shell=True)
    time.sleep(2)
    res = ping_samples("1.1.1.1", int((seconds - 3) / 0.2))
    dl.wait()
    return res


def apply_bssid(con, mac):
    sh(f"nmcli con mod '{con}' 802-11-wireless.bssid '{mac}'")
    sh(f"nmcli con up '{con}'", timeout=40)
    time.sleep(10)


def run_config(label, con, mac):
    apply_bssid(con, mac)
    r = {"label": label, "pinned": mac or "auto", "link": link()}
    r["gateway"] = ping("192.168.68.1", 60)
    r["wan_idle"] = ping("1.1.1.1", 60)
    r["wan_loaded"] = loaded_ping()
    r["link_after"] = link()
    return r


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--con", default="Masita")
    ap.add_argument("--out", required=True)
    ap.add_argument("--bssid", action="append", default=[], help="LABEL=MAC ('auto' = empty)")
    a = ap.parse_args()
    orig = sh(f"nmcli -g 802-11-wireless.bssid con show '{a.con}'").strip().replace("\\:", ":")
    cfgs = [x.split("=", 1) for x in a.bssid] or [("auto", "auto")]
    results = []
    try:
        for label, mac in cfgs:
            results.append(run_config(label, a.con, "" if mac == "auto" else mac))
            print(json.dumps(results[-1]), flush=True)
    finally:
        apply_bssid(a.con, orig)
    json.dump({"reg": sh("iw reg get").splitlines()[1], "results": results}, open(a.out, "w"), indent=2)


if __name__ == "__main__":
    main()
