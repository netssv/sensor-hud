//! Minimal ICC v2 display-profile writer carrying a `vcgt` gamma ramp (software LUT, panel untouched).

const SRGB_R: [f64; 3] = [0.4361, 0.2225, 0.0139];
const SRGB_G: [f64; 3] = [0.3851, 0.7169, 0.0971];
const SRGB_B: [f64; 3] = [0.1431, 0.0606, 0.7141];
const D50: [f64; 3] = [0.9642, 1.0, 0.8249];

/// Per-channel (gamma, gain) tuned for a washed-out TN panel: deeper mids, slightly cooler-tint cut.
const CHANNELS: [(f64, f64); 3] = [(1.07, 1.0), (1.08, 0.985), (1.10, 0.94)];
const S_CURVE_MIX: f64 = 0.18;

pub fn luna_ramp(channel: usize, i: usize) -> u16 {
    let x = i as f64 / 255.0;
    let (gamma, gain) = CHANNELS[channel];
    let s = x * x * (3.0 - 2.0 * x);
    let y = (x.powf(gamma) * (1.0 - S_CURVE_MIX) + s * S_CURVE_MIX) * gain;
    (y.clamp(0.0, 1.0) * 65535.0).round() as u16
}

fn s15(v: f64) -> [u8; 4] {
    ((v * 65536.0).round() as i32).to_be_bytes()
}

fn xyz_tag(v: [f64; 3]) -> Vec<u8> {
    let mut d = b"XYZ \0\0\0\0".to_vec();
    v.iter().for_each(|c| d.extend_from_slice(&s15(*c)));
    d
}

fn text_tag(sig: &[u8; 4], s: &str) -> Vec<u8> {
    let mut d = Vec::new();
    if sig == b"desc" {
        d.extend_from_slice(b"desc\0\0\0\0");
        d.extend_from_slice(&((s.len() + 1) as u32).to_be_bytes());
        d.extend_from_slice(s.as_bytes());
        d.push(0);
        d.extend_from_slice(&[0u8; 4 + 4 + 2 + 1 + 67]);
    } else {
        d.extend_from_slice(b"text\0\0\0\0");
        d.extend_from_slice(s.as_bytes());
        d.push(0);
    }
    d
}

fn gamma_tag(g: f64) -> Vec<u8> {
    let mut d = b"curv\0\0\0\0".to_vec();
    d.extend_from_slice(&1u32.to_be_bytes());
    d.extend_from_slice(&((g * 256.0).round() as u16).to_be_bytes());
    d
}

fn vcgt_tag() -> Vec<u8> {
    let mut d = b"vcgt\0\0\0\0".to_vec();
    d.extend_from_slice(&0u32.to_be_bytes());
    d.extend_from_slice(&3u16.to_be_bytes());
    d.extend_from_slice(&256u16.to_be_bytes());
    d.extend_from_slice(&2u16.to_be_bytes());
    for ch in 0..3 {
        for i in 0..256 {
            d.extend_from_slice(&luna_ramp(ch, i).to_be_bytes());
        }
    }
    d
}

pub fn build_luna_icc() -> Vec<u8> {
    let tags: Vec<(&[u8; 4], Vec<u8>)> = vec![
        (b"desc", text_tag(b"desc", "Sensor HUD Luna (TN)")),
        (b"cprt", text_tag(b"cprt", "Public domain")),
        (b"wtpt", xyz_tag(D50)),
        (b"rXYZ", xyz_tag(SRGB_R)),
        (b"gXYZ", xyz_tag(SRGB_G)),
        (b"bXYZ", xyz_tag(SRGB_B)),
        (b"rTRC", gamma_tag(2.2)),
        (b"gTRC", gamma_tag(2.2)),
        (b"bTRC", gamma_tag(2.2)),
        (b"vcgt", vcgt_tag()),
    ];
    let mut off = 128 + 4 + tags.len() * 12;
    let (mut table, mut body) = (Vec::new(), Vec::new());
    for (sig, data) in &tags {
        table.extend_from_slice(*sig);
        table.extend_from_slice(&(off as u32).to_be_bytes());
        table.extend_from_slice(&(data.len() as u32).to_be_bytes());
        body.extend_from_slice(data);
        let pad = (4 - data.len() % 4) % 4;
        body.extend(std::iter::repeat(0u8).take(pad));
        off += data.len() + pad;
    }
    let mut h = vec![0u8; 128];
    h[4..8].copy_from_slice(b"lcms");
    h[8..12].copy_from_slice(&0x0240_0000u32.to_be_bytes());
    h[12..24].copy_from_slice(b"mntrRGB XYZ ");
    h[24..26].copy_from_slice(&2026u16.to_be_bytes());
    h[26..28].copy_from_slice(&1u16.to_be_bytes());
    h[28..30].copy_from_slice(&1u16.to_be_bytes());
    h[36..40].copy_from_slice(b"acsp");
    for (i, v) in D50.iter().enumerate() {
        h[68 + i * 4..72 + i * 4].copy_from_slice(&s15(*v));
    }
    let mut out = h;
    out.extend_from_slice(&(tags.len() as u32).to_be_bytes());
    out.extend(table);
    out.extend(body);
    let size = out.len() as u32;
    out[0..4].copy_from_slice(&size.to_be_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icc_is_well_formed_and_ramp_monotonic() {
        let icc = build_luna_icc();
        assert_eq!(u32::from_be_bytes(icc[0..4].try_into().unwrap()) as usize, icc.len());
        assert_eq!(&icc[36..40], b"acsp");
        assert_eq!(luna_ramp(0, 0), 0);
        for ch in 0..3 {
            assert!((1..256).all(|i| luna_ramp(ch, i) >= luna_ramp(ch, i - 1)));
        }
        assert!(luna_ramp(2, 255) < luna_ramp(0, 255));
    }
}
