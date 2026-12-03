#![allow(clippy::excessive_precision, clippy::approx_constant)] // sRGB transfer constants

//! Chart strip: energy levels + L distribution + radial density, drawn with
//! the egui painter (one implementation for desktop and web).

use eframe::egui::{Align2, Color32, Painter, Pos2, Rect, Stroke};
/// OKLCH (L in 0..1, C chroma, h in radians) -> sRGB Color32, clamped to sRGB.
fn oklch(l: f32, c: f32, h: f32) -> Color32 {
    let (a, b) = (c * h.cos(), c * h.sin());
    let lms = [
        l + 0.3963377774 * a + 0.2158037573 * b,
        l - 0.1055613458 * a - 0.0638541728 * b,
        l - 0.0894841775 * a - 1.2914855480 * b,
    ];
    let lms = lms.map(|v| v * v * v);
    let lin = [
        4.0767416621 * lms[0] - 3.3077115913 * lms[1] + 0.2309699292 * lms[2],
        -1.2684380046 * lms[0] + 2.6097574011 * lms[1] - 0.3413193965 * lms[2],
        -0.0041960863 * lms[0] - 0.7034186147 * lms[1] + 1.7076147010 * lms[2],
    ];
    let ch = lin.map(|v| {
        let v = v.clamp(0.0, 1.0);
        let enc = if v <= 0.0031308 {
            v * 12.92
        } else {
            1.055 * v.powf(1.0 / 2.4) - 0.055
        };
        (enc * 255.0).round() as u8
    });
    Color32::from_rgb(ch[0], ch[1], ch[2])
}

const ACCENT: Color32 = Color32::from_rgb(255, 255, 255);

use qmatom_core::model::Model;
use qmatom_core::wavefn::{hypser, radial_norm, scale_radius};

fn scaler(m: &Model) -> f64 {
    let vw = m.last_view_w.max(1.0);
    let vh = m.last_view_h.max(1.0);
    let zoom = 16.55;
    let aratio = vw / vh;
    let mut scalex = vw * zoom / 2.0;
    if aratio >= 1.0 {
        scalex /= aratio;
    }
    let mut xp = 2.0 * scalex / 12.0;
    let mult = m.scale_bar as f64 / 50.0;
    xp /= 50.0 * mult;
    1.0 / xp
}

pub fn energy(painter: &Painter, rect: Rect, m: &Model) {
    let w = rect.width() as f64;
    let h = rect.height() as f64;
    let ymult = h * 1.9;
    for i in 1..16 {
        let e = -1.0 / (2.0 * (i * i) as f64);
        let y = rect.top() + (-ymult * e) as f32;
        painter.line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
            Stroke::new(1.0, Color32::from_gray(70)),
        );
    }
    let xp = scaler(m);
    let mut prev: Option<Pos2> = None;
    let floory = rect.bottom() - 1.0;
    let steps = w as usize;
    for x in 0..steps {
        let mut xx = (x as f64 - w / 2.0) * xp;
        if xx < 0.0 {
            xx = -xx;
        }
        xx = xx.max(1e-3);
        let y = rect.top() + (-ymult * (-1.0 / xx)) as f32;
        let p = Pos2::new(rect.left() + x as f32, y.min(floory));
        if let Some(q) = prev {
            painter.line_segment([q, p], Stroke::new(1.0, Color32::from_gray(170)));
        }
        prev = Some(p);
    }
    let norm: f64 = m.states.iter().map(|s| s.mag_squared()).sum();
    if norm > 0.0 {
        let expecte: f64 = m
            .states
            .iter()
            .map(|s| s.mag_squared() / norm * s.elevel())
            .sum();
        let y = rect.top() + (-ymult * expecte) as f32;
        painter.line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
            Stroke::new(1.0, oklch(0.70, 0.18, 25.0f32.to_radians())),
        );
    }
}

fn l_data(m: &Model, maxm: i32, pad: usize, square: bool) -> Vec<f64> {
    if square {
        // four bins for m² = 0, 1, 4, 9
        let mut data = vec![0.0f64; 4];
        for bs in m.states.iter() {
            if bs.l <= maxm && bs.m.abs() <= maxm {
                let bin = match bs.m.abs() {
                    0 => 0,
                    1 => 1,
                    2 => 2,
                    _ => 3,
                };
                data[bin] += bs.mag_squared();
            }
        }
        return data.into_iter().map(|v| v.sqrt()).collect();
    }
    let max_bin = maxm as usize;
    let ct = 2 * max_bin * pad + 1;
    let mid = max_bin * pad;
    let mut data = vec![0.0f64; ct];
    for bs in m.states.iter() {
        if bs.l <= maxm && bs.m.abs() <= maxm {
            data[mid + bs.m.max(0) as usize * pad] += bs.mag_squared();
        }
    }
    data.into_iter().map(|v| v.sqrt()).collect()
}

pub fn ldist(painter: &Painter, rect: Rect, m: &Model, square: bool) {
    let pad: usize = if square { 2 } else { 3 };
    let data = l_data(m, 3, pad, square);
    let ct = data.len();
    if square {
        // one bar per m² bin (0, 1, 4, 9)
        let maxsq = data.iter().map(|v| v * v).fold(0.0f64, f64::max);
        let mult = if maxsq == 0.0 {
            0.0
        } else {
            0.9 * rect.height() as f64 / maxsq.sqrt()
        };
        let slot = rect.width() / ct as f32;
        for (i, v) in data.iter().enumerate() {
            let h = (mult * v) as f32;
            let x = rect.left() + slot * (i as f32 + 0.15);
            let bar = Rect::from_min_size(
                Pos2::new(x, rect.bottom() - h),
                eframe::egui::vec2(slot * 0.7, h),
            );
            painter.rect_filled(bar, 0, ACCENT);
            painter.text(
                Pos2::new(x + slot * 0.35, rect.bottom() - 10.0),
                Align2::CENTER_CENTER,
                ["0", "1", "4", "9"][i],
                eframe::egui::FontId::monospace(9.0),
                Color32::from_gray(110),
            );
        }
        return;
    }
    let vw2 = rect.width() * 0.8;
    let mid_x = rect.left() + rect.width() / 2.0;
    let maxsq = data.iter().map(|v| v * v).fold(0.0f64, f64::max);
    let mult = if maxsq == 0.0 {
        0.0
    } else {
        0.9 * rect.height() as f64 / maxsq.sqrt()
    };
    let mid_y = rect.center().y + rect.height() * 0.45;
    painter.line_segment(
        [
            Pos2::new(mid_x, rect.top()),
            Pos2::new(mid_x, rect.bottom()),
        ],
        Stroke::new(1.0, Color32::from_gray(90)),
    );
    let mut prev: Option<Pos2> = None;
    for (i, v) in data.iter().enumerate() {
        let x = rect.left() + (vw2 * i as f32 / (ct - 1) as f32);
        let y = mid_y - (mult * v) as f32;
        if let Some(q) = prev {
            painter.line_segment([q, Pos2::new(x, y)], Stroke::new(1.0, ACCENT));
        }
        prev = Some(Pos2::new(x, y));
    }
}

pub fn radial(painter: &Painter, rect: Rect, m: &Model) {
    if m.orbitals.len() != 1 {
        return;
    }
    let orb = m.orbitals[0];
    let (n, l) = (orb.n, orb.l);
    let ct = 400usize;
    let sr = scale_radius(n, l) * 3.0;
    let mut max = 0.0f64;
    let mut data = vec![0.0f64; ct];
    for (i, slot) in data.iter_mut().enumerate() {
        let r = i as f64 * sr / ct as f64 + 1e-8;
        let rho = 2.0 * r / n as f64;
        let dr = hypser((l + 1 - n) as f64, (2 * l + 2) as f64, rho)
            * rho.powi(l)
            * radial_norm(n, l)
            * (-rho / 2.0).exp()
            * radial_norm(n, l);
        *slot = dr * dr * r * r;
        max = max.max(*slot);
    }
    let mid_y = rect.center().y + rect.height() * 0.45;
    let mult = if max == 0.0 {
        0.0
    } else {
        0.9 * rect.height() as f64 / max
    };
    let mut prev: Option<Pos2> = None;
    for (i, v) in data.iter().enumerate() {
        let x = rect.left() + rect.width() * i as f32 / ct as f32;
        let y = mid_y - (mult * v) as f32;
        if let Some(q) = prev {
            painter.line_segment([q, Pos2::new(x, y)], Stroke::new(1.0, ACCENT));
        }
        prev = Some(Pos2::new(x, y));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l_bins_never_overflow() {
        let mut m = Model::new();
        for s in m.states.iter_mut() {
            if s.n == 4 && s.l == 3 && s.m == 3 {
                s.set(1.0, 0.0);
            }
        }
        // both layouts must absorb an m=3 state without panicking
        let lin = l_data(&m, 3, 3, false);
        let sq = l_data(&m, 3, 2, true);
        assert!(lin.iter().sum::<f64>() > 0.0);
        assert!(sq.iter().sum::<f64>() > 0.0);
    }
}
