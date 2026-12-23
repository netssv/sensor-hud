#!/usr/bin/env bash
set -euo pipefail

# One-time system setup for Sensor HUD password-free tuning and Amazon Luna VA-API decode.
# Run with: pkexec bash scripts/setup-gaming-luna.sh (or sudo bash scripts/setup-gaming-luna.sh)

if [[ "${EUID}" -ne 0 ]]; then
  echo "Error: this script must be run as root (use pkexec or sudo)." >&2
  exit 1
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
FEDORA_VER="$(rpm -E %fedora)"

echo "[1/3] Installing password-free Sensor HUD tuning helper & Polkit rule..."
bash "${SCRIPT_DIR}/install-tuning-helper.sh"

echo "[2/3] Ensuring RPM Fusion Free repository is enabled..."
if ! rpm -q rpmfusion-free-release >/dev/null 2>&1; then
  dnf install -y \
    "https://mirrors.rpmfusion.org/free/fedora/rpmfusion-free-release-${FEDORA_VER}.noarch.rpm"
else
  echo "rpmfusion-free-release already installed."
fi

echo "[3/3] Ensuring mesa-va-drivers-freeworld (H.264/HEVC VA-API) is installed..."
if ! rpm -q mesa-va-drivers-freeworld >/dev/null 2>&1; then
  dnf install -y --allowerasing mesa-va-drivers-freeworld
else
  echo "mesa-va-drivers-freeworld already installed."
fi

echo "Setup complete: sensor-hud-tune helper, Polkit rule, and VA-API freeworld drivers ready."
