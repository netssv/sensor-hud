//! System telemetry collectors (CPU, RAM, PSI, Top processes, systemd/journalctl health).

pub mod health;
pub mod hub;
pub mod metrics;
pub mod net_probe;
pub mod network;
pub mod procs;
pub mod worker;
