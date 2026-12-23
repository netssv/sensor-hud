//! Real-time electrical rail peak/spike tracking and manual/longevity margin evaluation.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum RailSeverity {
    #[default]
    Optimal,
    Elevated,
    Risk,
}

#[derive(Clone, Debug)]
pub struct RailHealth {
    pub id: &'static str,
    pub label: &'static str,
    pub unit: &'static str,
    pub cur: f64,
    #[allow(dead_code)]
    pub min: f64,
    pub peak: f64,
    pub ideal_lo: f64,
    pub ideal_hi: f64,
    pub warn_hi: f64,
    pub per_cell_v: Option<f64>,
    pub range_hint: String,
    pub status: RailSeverity,
    pub spike_count: u32,
}

#[derive(Clone, Debug, Default)]
pub struct VoltageReport {
    pub rails: Vec<RailHealth>,
    pub bat_cells: u8,
    pub bat_charging: bool,
    pub bat_current_a: Option<f64>,
    pub bat_c_rate: Option<f64>,
    pub total_spikes: u32,
    pub worst: RailSeverity,
    pub advice: String,
}

#[derive(Clone, Copy, Debug, Default)]
struct RailHistory {
    min: Option<f64>,
    peak: Option<f64>,
    prev: Option<f64>,
    spikes: u32,
}

impl RailHistory {
    fn update(&mut self, cur: f64, is_spike: bool) -> (f64, f64, u32) {
        let min = self.min.map(|m| m.min(cur)).unwrap_or(cur);
        let peak = self.peak.map(|p| p.max(cur)).unwrap_or(cur);
        if self.prev.is_some() && is_spike {
            self.spikes = self.spikes.saturating_add(1);
        }
        self.min = Some(min);
        self.peak = Some(peak);
        self.prev = Some(cur);
        (min, peak, self.spikes)
    }

    fn reset(&mut self) { self.min = None; self.peak = None; self.prev = None; self.spikes = 0; }
}

#[derive(Default)]
pub struct VoltageTracker {
    bat: RailHistory,
    vddgfx: RailHistory,
    vddnb: RailHistory,
    usbc: RailHistory,
}

impl VoltageTracker {
    pub fn new() -> Self { Self::default() }

    pub fn reset_peaks(&mut self) {
        self.bat.reset(); self.vddgfx.reset(); self.vddnb.reset(); self.usbc.reset();
    }

    #[allow(clippy::too_many_arguments)]
    pub fn evaluate(
        &mut self, bat_v: Option<f64>, bat_w: Option<f64>, bat_status: &str, bat_design_v: f64,
        bat_design_wh: f64, vddgfx_mv: Option<f64>, vddnb_mv: Option<f64>, usbc_v: f64,
    ) -> VoltageReport {
        let cells = (bat_design_v / 3.7).round().clamp(1.0, 6.0) as u8;
        let cf = cells as f64;
        let charging = bat_status == "Charging";
        let hv = (bat_design_v / cf) >= 3.75;
        let (ideal_lo_c, ideal_hi_c, warn_hi_c, risk_lo_c) = if hv {
            (3.50, if charging { 4.30 } else { 4.18 }, 4.40, 3.25)
        } else {
            (3.50, if charging { 4.22 } else { 4.12 }, 4.30, 3.20)
        };
        let mut rails = Vec::with_capacity(4);

        if let Some(v) = bat_v.filter(|&x| x > 1.0) {
            let per_cell = v / cf;
            let status = if per_cell < risk_lo_c || per_cell > warn_hi_c { RailSeverity::Risk }
                else if per_cell < ideal_lo_c || per_cell > ideal_hi_c { RailSeverity::Elevated }
                else { RailSeverity::Optimal };
            let spike = self.bat.prev.map(|p| (v - p).abs() >= 0.45).unwrap_or(false) || status == RailSeverity::Risk;
            let (min, peak, spikes) = self.bat.update(v, spike);
            rails.push(RailHealth {
                id: "bat", label: "Batería BAT0", unit: "V", cur: v, min, peak,
                ideal_lo: ideal_lo_c * cf, ideal_hi: ideal_hi_c * cf, warn_hi: warn_hi_c * cf,
                per_cell_v: Some(per_cell),
                range_hint: format!("{:.1}–{:.1}V ({ideal_lo_c:.2}–{ideal_hi_c:.2}V/c)", ideal_lo_c * cf, ideal_hi_c * cf),
                status, spike_count: spikes,
            });
        }
        if let Some(mv) = vddgfx_mv {
            rails.push(eval_mv_rail(&mut self.vddgfx, "vddgfx", "GPU Core", mv, 550.0, 1150.0, 1250.0, 260.0));
        }
        if let Some(mv) = vddnb_mv {
            rails.push(eval_mv_rail(&mut self.vddnb, "vddnb", "SoC / Northbridge", mv, 550.0, 1050.0, 1150.0, 220.0));
        }
        if usbc_v > 0.5 {
            let nom = [5.0_f64, 9.0, 12.0, 15.0, 20.0].into_iter()
                .min_by(|a, b| (a - usbc_v).abs().total_cmp(&(b - usbc_v).abs())).unwrap_or(20.0);
            let dev = (usbc_v - nom).abs() / nom;
            let status = if usbc_v > 21.0 || dev > 0.08 { RailSeverity::Risk }
                else if dev > 0.05 { RailSeverity::Elevated }
                else { RailSeverity::Optimal };
            let spike = self.usbc.prev.map(|p| (usbc_v - p).abs() >= 1.2).unwrap_or(false) || status == RailSeverity::Risk;
            let (min, peak, spikes) = self.usbc.update(usbc_v, spike);
            rails.push(RailHealth {
                id: "usbc", label: "Cargador USB-C PD", unit: "V", cur: usbc_v, min, peak,
                ideal_lo: nom * 0.95, ideal_hi: nom * 1.05, warn_hi: nom * 1.08, per_cell_v: None,
                range_hint: format!("PD {nom:.0}V ±5% ({:.1}–{:.1}V)", nom * 0.95, nom * 1.05),
                status, spike_count: spikes,
            });
        }

        let bat_current_a = bat_w.zip(bat_v).filter(|&(_, v)| v > 1.0).map(|(w, v)| w / v);
        let cap_wh = if bat_design_wh > 5.0 { bat_design_wh } else { 47.0 };
        let bat_c_rate = bat_w.map(|w| w / cap_wh);
        let total_spikes: u32 = rails.iter().map(|r| r.spike_count).sum();
        let worst = rails.iter().map(|r| r.status).max().unwrap_or(RailSeverity::Optimal);
        let high_cell = rails.first().and_then(|r| r.per_cell_v).map(|c| c > ideal_hi_c).unwrap_or(false);
        let advice = build_advice(worst, total_spikes, bat_c_rate, charging, high_cell);
        VoltageReport { rails, bat_cells: cells, bat_charging: charging, bat_current_a, bat_c_rate, total_spikes, worst, advice }
    }
}

#[allow(clippy::too_many_arguments)]
fn eval_mv_rail(
    hist: &mut RailHistory, id: &'static str, label: &'static str, mv: f64,
    ideal_lo: f64, ideal_hi: f64, warn_hi: f64, jump_mv: f64,
) -> RailHealth {
    let status = if mv > warn_hi { RailSeverity::Risk }
        else if mv > ideal_hi { RailSeverity::Elevated }
        else { RailSeverity::Optimal };
    let spike = hist.prev.map(|p| mv > ideal_hi && (mv - p) >= jump_mv).unwrap_or(false) || status == RailSeverity::Risk;
    let (min, peak, spikes) = hist.update(mv, spike);
    RailHealth {
        id, label, unit: "mV", cur: mv, min, peak, ideal_lo, ideal_hi, warn_hi,
        per_cell_v: None, range_hint: format!("Manual: {ideal_lo:.0}–{ideal_hi:.0} mV"),
        status, spike_count: spikes,
    }
}

fn build_advice(worst: RailSeverity, spikes: u32, c_rate: Option<f64>, charging: bool, high_cell: bool) -> String {
    if worst == RailSeverity::Risk { return "Tensión fuera de margen seguro: revisa cargador o limita carga.".into(); }
    if spikes > 0 { return format!("{spikes} pico(s) de voltaje registrados en esta sesión."); }
    if charging && c_rate.map(|c| c > 0.90).unwrap_or(false) {
        return "Carga rápida (>0.9C): normal en AC; Cuidado 80% alarga vida útil.".into();
    }
    if !charging && c_rate.map(|c| c > 0.75).unwrap_or(false) {
        return "Descarga rápida (>0.75C): reduce brillo o perfil para cuidar batería.".into();
    }
    if high_cell { return "Celda alta: activa Cuidado Batería (80%) para mayor vida útil.".into(); }
    "Voltajes y tasas dentro de márgenes saludables de manual.".into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_3s_hv_cells_spikes_and_reset() {
        let mut tr = VoltageTracker::new();
        let rep = tr.evaluate(Some(12.73), Some(36.8), "Charging", 11.31, 47.0, Some(662.0), Some(656.0), 0.0);
        assert_eq!(rep.bat_cells, 3);
        assert!(rep.bat_charging);
        assert_eq!(rep.worst, RailSeverity::Optimal);
        assert_eq!(rep.total_spikes, 0);

        let rep2 = tr.evaluate(Some(13.30), Some(5.8), "Charging", 11.31, 47.0, Some(1280.0), Some(656.0), 20.1);
        assert_eq!(rep2.worst, RailSeverity::Risk);
        assert!(rep2.total_spikes >= 2);

        tr.reset_peaks();
        let rep3 = tr.evaluate(Some(11.82), Some(5.8), "Discharging", 11.31, 47.0, Some(720.0), Some(656.0), 0.0);
        assert_eq!(rep3.total_spikes, 0);
        assert!((rep3.rails[1].peak - 720.0).abs() < 1e-3);
    }
}
