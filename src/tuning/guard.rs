//! Hysteresis thermal guard that protects against exceeding max_temp_c.

use crate::tuning::state::{PowerProfile, TuningState};

const HYSTERESIS_C: f64 = 4.0;

/// Evaluates whether thermal protection should switch power profile.
/// Returns `Some(target_profile)` when a D-Bus profile change must be dispatched.
pub fn evaluate_thermal_guard(
    state: &mut TuningState,
    peak_temp_c: Option<f64>,
    max_temp_c: u32,
    enabled: bool,
) -> Option<PowerProfile> {
    if !enabled {
        state.thermal_throttling = false;
        state.saved_profile_before_throttle = None;
        return None;
    }
    let temp = peak_temp_c?;
    let limit = max_temp_c as f64;

    if !state.thermal_throttling && temp >= limit {
        state.thermal_throttling = true;
        if state.power_profile != PowerProfile::PowerSaver {
            state.saved_profile_before_throttle = Some(state.power_profile);
            state.power_profile = PowerProfile::PowerSaver;
            return Some(PowerProfile::PowerSaver);
        }
    } else if state.thermal_throttling && temp <= (limit - HYSTERESIS_C) {
        state.thermal_throttling = false;
        if let Some(prev) = state.saved_profile_before_throttle.take() {
            if prev != PowerProfile::PowerSaver {
                state.power_profile = prev;
                return Some(prev);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thermal_guard_triggers_holds_and_restores_with_hysteresis() {
        let mut st = TuningState::default();
        st.power_profile = PowerProfile::Performance;

        assert_eq!(evaluate_thermal_guard(&mut st, Some(79.5), 80, true), None);
        assert!(!st.thermal_throttling);

        assert_eq!(evaluate_thermal_guard(&mut st, Some(80.0), 80, true), Some(PowerProfile::PowerSaver));
        assert!(st.thermal_throttling);
        assert_eq!(st.saved_profile_before_throttle, Some(PowerProfile::Performance));

        // Inside hysteresis band (77°C > 76°C): stay throttled
        assert_eq!(evaluate_thermal_guard(&mut st, Some(77.0), 80, true), None);
        assert!(st.thermal_throttling);

        // Below 80 - 4 = 76°C: restore previous profile
        assert_eq!(evaluate_thermal_guard(&mut st, Some(75.8), 80, true), Some(PowerProfile::Performance));
        assert!(!st.thermal_throttling);
        assert_eq!(st.power_profile, PowerProfile::Performance);

        // Disabling guard clears state cleanly
        st.thermal_throttling = true;
        st.saved_profile_before_throttle = Some(PowerProfile::Balanced);
        assert_eq!(evaluate_thermal_guard(&mut st, Some(85.0), 80, false), None);
        assert!(!st.thermal_throttling);
        assert_eq!(st.saved_profile_before_throttle, None);
    }
}
