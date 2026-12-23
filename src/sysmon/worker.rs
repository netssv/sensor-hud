//! Off-main-thread telemetry and hardware tuning polling worker.

use crate::sysmon::hub::{TelemetryHub, TelemetrySnapshot};
use crate::tuning::state::TuningState;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PollRequest {
    pub poll_procs: bool,
    pub poll_health: bool,
    pub poll_network: bool,
    pub skip_sliders: bool,
    pub check_night_light: bool,
    pub check_mic: bool,
    pub caffeinate_active: bool,
}

pub struct PollResponse {
    pub snap: TelemetrySnapshot,
    pub tuning: TuningState,
    pub skipped_sliders: bool,
}

enum WorkerCmd {
    Poll(PollRequest),
    ResetPeaks(PollRequest),
    RescanNetwork(PollRequest),
    ConnectNetwork { req: PollRequest, ssid: String, bssid: String },
    Shutdown,
}

pub struct TelemetryWorker {
    tx: Sender<WorkerCmd>,
    rx: Receiver<PollResponse>,
}

impl TelemetryWorker {
    pub fn spawn(mut hub: TelemetryHub, mut tuning_probe: TuningState) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<WorkerCmd>();
        let (res_tx, res_rx) = mpsc::channel::<PollResponse>();
        let _ = thread::Builder::new().name("sensor-hud-poll".into()).spawn(move || {
            while let Ok(cmd) = cmd_rx.recv() {
                let (mut req, mut reset, mut rescan_net, mut connect_net) = match cmd {
                    WorkerCmd::Poll(r) => (r, false, false, None),
                    WorkerCmd::ResetPeaks(r) => (r, true, false, None),
                    WorkerCmd::RescanNetwork(r) => (r, false, true, None),
                    WorkerCmd::ConnectNetwork { req, ssid, bssid } => (req, false, false, Some((ssid, bssid))),
                    WorkerCmd::Shutdown => break,
                };
                let mut shutdown = false;
                loop {
                    match cmd_rx.try_recv() {
                        Ok(WorkerCmd::Poll(r)) => req = r,
                        Ok(WorkerCmd::ResetPeaks(r)) => {
                            req = r;
                            reset = true;
                        }
                        Ok(WorkerCmd::RescanNetwork(r)) => {
                            req = r;
                            rescan_net = true;
                        }
                        Ok(WorkerCmd::ConnectNetwork { req: r, ssid, bssid }) => {
                            req = r;
                            connect_net = Some((ssid, bssid));
                        }
                        Ok(WorkerCmd::Shutdown) | Err(TryRecvError::Disconnected) => {
                            shutdown = true;
                            break;
                        }
                        Err(TryRecvError::Empty) => break,
                    }
                }
                if shutdown {
                    break;
                }
                if reset {
                    hub.reset_voltage_peaks();
                }
                if let Some((ssid, bssid)) = connect_net {
                    hub.connect_network_now(&ssid, &bssid);
                } else if rescan_net {
                    hub.rescan_network_now();
                }
                let snap = hub.poll(req.poll_procs, req.poll_health, req.poll_network);
                tuning_probe.refresh_from_sysfs(req.skip_sliders, req.skip_sliders);
                tuning_probe.extra.detect_and_refresh_selective(
                    req.caffeinate_active,
                    req.check_night_light,
                    req.check_mic,
                );
                if res_tx
                    .send(PollResponse {
                        snap,
                        tuning: tuning_probe.clone(),
                        skipped_sliders: req.skip_sliders,
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        Self { tx: cmd_tx, rx: res_rx }
    }

    pub fn request_poll(&self, req: PollRequest) {
        let _ = self.tx.send(WorkerCmd::Poll(req));
    }

    pub fn request_reset_peaks(&self, req: PollRequest) {
        let _ = self.tx.send(WorkerCmd::ResetPeaks(req));
    }

    pub fn request_rescan_network(&self, req: PollRequest) {
        let _ = self.tx.send(WorkerCmd::RescanNetwork(req));
    }

    pub fn request_connect_network(&self, req: PollRequest, ssid: String, bssid: String) {
        let _ = self.tx.send(WorkerCmd::ConnectNetwork { req, ssid, bssid });
    }

    pub fn try_recv_latest(&self) -> Option<PollResponse> {
        let mut latest = None;
        while let Ok(resp) = self.rx.try_recv() {
            latest = Some(resp);
        }
        latest
    }
}

impl Drop for TelemetryWorker {
    fn drop(&mut self) {
        let _ = self.tx.send(WorkerCmd::Shutdown);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn try_recv_latest_drains_to_newest_response() {
        let (tx, rx) = mpsc::channel();
        let (cmd_tx, _cmd_rx) = mpsc::channel();
        let worker = TelemetryWorker { tx: cmd_tx, rx };
        let mut s1 = TelemetrySnapshot::default();
        s1.sensors.bat_cap = Some(41);
        let mut s2 = TelemetrySnapshot::default();
        s2.sensors.bat_cap = Some(88);
        tx.send(PollResponse { snap: s1, tuning: TuningState::default(), skipped_sliders: false }).unwrap();
        tx.send(PollResponse { snap: s2, tuning: TuningState::default(), skipped_sliders: true }).unwrap();
        let latest = worker.try_recv_latest().unwrap();
        assert_eq!(latest.snap.sensors.bat_cap, Some(88));
        assert!(latest.skipped_sliders);
        assert!(worker.try_recv_latest().is_none());
    }
}
