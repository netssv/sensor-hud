//! Unified telemetry hub aggregating sensors, system metrics, processes, health, and caffeinate guard.

use crate::sensors::{SensorCollector, SensorData};
use crate::sysmon::health::{HealthCollector, HealthSnapshot};
use crate::sysmon::metrics::{SysMetricsCollector, SystemMetrics};
use crate::sysmon::network::{NetworkMonitor, NetworkSnapshot};
use crate::sysmon::procs::{ProcMonitor, TopProcs};
use crate::tuning::desktop_backend::CaffeinateGuard;

#[derive(Clone, Debug, Default)]
pub struct TelemetrySnapshot {
    pub sensors: SensorData,
    pub metrics: SystemMetrics,
    pub procs: TopProcs,
    pub health: HealthSnapshot,
    pub network: NetworkSnapshot,
}

pub struct TelemetryHub {
    pub sensors: SensorCollector,
    sys_metrics: SysMetricsCollector,
    procs: ProcMonitor,
    health: HealthCollector,
    network: NetworkMonitor,
    caffeinate: CaffeinateGuard,
    last_procs: TopProcs,
    last_health: HealthSnapshot,
    last_network: NetworkSnapshot,
}

impl TelemetryHub {
    pub fn new() -> Self {
        Self {
            sensors: SensorCollector::new(),
            sys_metrics: SysMetricsCollector::new(),
            procs: ProcMonitor::new(),
            health: HealthCollector::new(),
            network: NetworkMonitor::new(),
            caffeinate: CaffeinateGuard::new(),
            last_procs: TopProcs::default(),
            last_health: HealthSnapshot::default(),
            last_network: NetworkSnapshot::default(),
        }
    }

    pub fn poll(&mut self, poll_procs: bool, poll_health: bool, poll_network: bool) -> TelemetrySnapshot {
        let sensors = self.sensors.poll();
        let metrics = self.sys_metrics.poll();
        if poll_procs {
            self.last_procs = self.procs.poll();
        }
        if poll_health {
            self.last_health = self.health.poll(false);
        }
        if poll_network {
            self.last_network = self.network.poll(false);
        }
        TelemetrySnapshot {
            sensors,
            metrics,
            procs: self.last_procs.clone(),
            health: self.last_health.clone(),
            network: self.last_network.clone(),
        }
    }

    pub fn rescan_network_now(&mut self) {
        self.last_network = self.network.rescan_now();
    }

    pub fn connect_network_now(&mut self, ssid: &str, bssid: &str) {
        self.last_network = self.network.connect_to(ssid, bssid);
    }

    pub fn refresh_health_now(&mut self) -> HealthSnapshot {
        self.last_health = self.health.poll(true);
        self.last_health.clone()
    }

    pub fn reset_voltage_peaks(&mut self) {
        self.sensors.reset_voltage_peaks();
    }

    pub fn set_caffeinate(&mut self, enabled: bool) -> bool {
        self.caffeinate.set(enabled)
    }

    pub fn is_caffeinate_active(&self) -> bool {
        self.caffeinate.is_active()
    }
}
