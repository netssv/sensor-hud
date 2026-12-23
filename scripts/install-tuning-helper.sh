#!/usr/bin/env bash
set -euo pipefail

# Optional password-free sysfs tuning helper for Sensor HUD.
# Run with: sudo bash scripts/install-tuning-helper.sh

HELPER="/usr/local/libexec/sensor-hud-tune"
RULE="/etc/polkit-1/rules.d/49-sensor-hud-tune.rules"

install -d -m 0755 /usr/local/libexec
cat <<'EOF' > "${HELPER}"
#!/usr/bin/env bash
set -euo pipefail

set_wpa_scan_interval() {
  local iface="$1" interval="$2"
  command -v gdbus >/dev/null 2>&1 || return 0
  local obj
  obj="$(gdbus call --system --dest fi.w1.wpa_supplicant1 \
    --object-path /fi/w1/wpa_supplicant1 \
    --method fi.w1.wpa_supplicant1.GetInterface "${iface}" 2>/dev/null \
    | sed -n "s/.*'\([^']*\)'.*/\1/p" | head -n1)" || true
  [[ -n "${obj}" ]] || return 0
  gdbus call --system --dest fi.w1.wpa_supplicant1 \
    --object-path "${obj}" \
    --method org.freedesktop.DBus.Properties.Set \
    fi.w1.wpa_supplicant1.Interface ScanInterval "<uint32 ${interval}>" >/dev/null 2>&1 || true
}

case "${1:-}" in
  cpu-max-khz)
    val="${2:-}"
    [[ "${val}" =~ ^[0-9]+$ ]] || exit 2
    for f in /sys/devices/system/cpu/cpufreq/policy*/scaling_max_freq; do
      [[ -w "${f}" ]] && echo "${val}" > "${f}"
    done
    ;;
  cpu-boost)
    val="${2:-}"
    [[ "${val}" == "0" || "${val}" == "1" ]] || exit 2
    echo "${val}" > /sys/devices/system/cpu/cpufreq/boost
    ;;
  gpu-mode)
    val="${2:-}"
    [[ "${val}" == "low" || "${val}" == "auto" || "${val}" == "high" ]] || exit 2
    for f in /sys/class/drm/card*/device/power_dpm_force_performance_level; do
      [[ -w "${f}" ]] && echo "${val}" > "${f}"
    done
    ;;
  fn-lock|usb-charging|camera-power)
    val="${2:-}"
    [[ "${val}" == "0" || "${val}" == "1" ]] || exit 2
    attr="${1//-/_}"
    for f in /sys/bus/platform/drivers/ideapad_acpi/*/"${attr}"; do
      [[ -w "${f}" ]] && echo "${val}" > "${f}"
    done
    ;;
  wifi-powersave)
    iface="${2:-}"
    state="${3:-}"
    [[ "${iface}" =~ ^[a-zA-Z0-9_.-]+$ ]] || exit 2
    [[ -d "/sys/class/net/${iface}/wireless" ]] || exit 2
    [[ "${state}" == "on" || "${state}" == "off" ]] || exit 2
    iw dev "${iface}" set power_save "${state}"
    ;;
  luna-mode)
    state="${2:-}"
    iface="${3:-}"
    [[ "${state}" == "on" || "${state}" == "off" ]] || exit 2
    if [[ "${state}" == "on" ]]; then
      [[ -w /sys/devices/system/cpu/cpufreq/boost ]] && echo 1 > /sys/devices/system/cpu/cpufreq/boost
      for p in /sys/devices/system/cpu/cpufreq/policy*; do
        [[ -d "${p}" ]] || continue
        max_f=""
        if [[ -r "${p}/amd_pstate_max_freq" ]]; then
          max_f="$(cat "${p}/amd_pstate_max_freq")"
        elif [[ -r "${p}/cpuinfo_max_freq" ]]; then
          max_f="$(cat "${p}/cpuinfo_max_freq")"
        fi
        [[ -n "${max_f}" && -w "${p}/scaling_max_freq" ]] && echo "${max_f}" > "${p}/scaling_max_freq"
      done
      for f in /sys/class/drm/card*/device/power_dpm_force_performance_level; do
        [[ -w "${f}" ]] && echo high > "${f}"
      done
      if [[ -n "${iface}" && "${iface}" =~ ^[a-zA-Z0-9_.-]+$ && -d "/sys/class/net/${iface}/wireless" ]]; then
        iw dev "${iface}" set power_save off
        set_wpa_scan_interval "${iface}" 3600
      fi
      systemctl mask --runtime geoclue.service >/dev/null 2>&1 || true
      systemctl stop geoclue.service >/dev/null 2>&1 || true
    else
      for f in /sys/class/drm/card*/device/power_dpm_force_performance_level; do
        [[ -w "${f}" ]] && echo auto > "${f}"
      done
      if [[ -n "${iface}" && "${iface}" =~ ^[a-zA-Z0-9_.-]+$ && -d "/sys/class/net/${iface}/wireless" ]]; then
        iw dev "${iface}" set power_save on
        set_wpa_scan_interval "${iface}" 5
      fi
      systemctl unmask --runtime geoclue.service >/dev/null 2>&1 || true
    fi
    ;;
  powersave-mode)
    state="${2:-}"
    iface="${3:-}"
    [[ "${state}" == "on" || "${state}" == "off" ]] || exit 2
    if [[ "${state}" == "on" ]]; then
      [[ -w /sys/devices/system/cpu/cpufreq/boost ]] && echo 0 > /sys/devices/system/cpu/cpufreq/boost
      for f in /sys/class/drm/card*/device/power_dpm_force_performance_level; do
        [[ -w "${f}" ]] && echo low > "${f}"
      done
      if [[ -w /sys/module/pcie_aspm/parameters/policy ]]; then
        echo powersupersave > /sys/module/pcie_aspm/parameters/policy 2>/dev/null \
          || echo powersave > /sys/module/pcie_aspm/parameters/policy 2>/dev/null || true
      fi
      for attr in usb_charging camera_power; do
        for f in /sys/bus/platform/drivers/ideapad_acpi/*/"${attr}"; do
          [[ -w "${f}" ]] && echo 0 > "${f}"
        done
      done
      if [[ -n "${iface}" && "${iface}" != "none" && "${iface}" =~ ^[a-zA-Z0-9_.-]+$ && -d "/sys/class/net/${iface}/wireless" ]]; then
        iw dev "${iface}" set power_save on
        set_wpa_scan_interval "${iface}" 180
      fi
    else
      boost="${4:-1}"; gpu="${5:-auto}"; usb="${6:-1}"; cam="${7:-1}"
      [[ "${boost}" == "0" || "${boost}" == "1" ]] || boost="1"
      [[ "${gpu}" == "low" || "${gpu}" == "auto" || "${gpu}" == "high" ]] || gpu="auto"
      [[ "${usb}" == "0" || "${usb}" == "1" ]] || usb="1"
      [[ "${cam}" == "0" || "${cam}" == "1" ]] || cam="1"
      [[ -w /sys/devices/system/cpu/cpufreq/boost ]] && echo "${boost}" > /sys/devices/system/cpu/cpufreq/boost
      for f in /sys/class/drm/card*/device/power_dpm_force_performance_level; do
        [[ -w "${f}" ]] && echo "${gpu}" > "${f}"
      done
      if [[ -w /sys/module/pcie_aspm/parameters/policy ]]; then
        echo default > /sys/module/pcie_aspm/parameters/policy 2>/dev/null || true
      fi
      for f in /sys/bus/platform/drivers/ideapad_acpi/*/usb_charging; do
        [[ -w "${f}" ]] && echo "${usb}" > "${f}"
      done
      for f in /sys/bus/platform/drivers/ideapad_acpi/*/camera_power; do
        [[ -w "${f}" ]] && echo "${cam}" > "${f}"
      done
      if [[ -n "${iface}" && "${iface}" != "none" && "${iface}" =~ ^[a-zA-Z0-9_.-]+$ && -d "/sys/class/net/${iface}/wireless" ]]; then
        set_wpa_scan_interval "${iface}" 5
      fi
    fi
    ;;
  *)
    exit 2
    ;;
esac
EOF
chmod 0755 "${HELPER}"

install -d -m 0755 /etc/polkit-1/rules.d
cat <<'EOF' > "${RULE}"
polkit.addRule(function(action, subject) {
    if (action.id == "org.freedesktop.policykit.exec" &&
        action.lookup("program") == "/usr/local/libexec/sensor-hud-tune" &&
        subject.local && subject.active && subject.isInGroup("wheel")) {
        return polkit.Result.YES;
    }
});
EOF
chmod 0644 "${RULE}"

echo "Installed ${HELPER} and ${RULE}."
