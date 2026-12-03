//! Chart strip: energy levels + L distribution + radial density, drawn with
//! the egui painter (one implementation for desktop and web).

use eframe::egui::{Color32, Painter, Pos2, Rect, Stroke};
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
            Stroke::new(1.0, Color32::RED),
        );
    }
}

fn l_data(m: &Model, pad: usize, square: bool) -> Vec<f64> {
    let ct = 7 * pad;
    let mut data = vec![0.0f64; ct];
    let mut mid = ct / 2;
    if square {
        mid = 1;
    }
    for bs in m.states.iter() {
        if bs.l <= 3 {
            let bin = if square {
                (bs.m * bs.m).max(0) as usize
            } else {
                bs.m.max(0) as usize
            };
            data[mid + bin * pad] += bs.mag_squared();
        }
    }
    data.into_iter().map(|v| v.sqrt()).collect()
}

pub fn ldist(painter: &Painter, rect: Rect, m: &Model, square: bool) {
    let pad: usize = if square { 2 } else { 3 };
    let ct = 7 * pad;
    let data = l_data(m, pad, square);
    let vw2 = rect.width() * 0.8;
    let mid_x = rect.left() + rect.width() / 2.0;
    let maxsq = data.iter().map(|v| v * v).fold(0.0f64, f64::max);
    let mult = if maxsq == 0.0 { 0.0 } else { 0.9 * rect.height() as f64 / maxsq.sqrt() };
    let mid_y = rect.center().y + rect.height() * 0.45;
    painter.line_segment(
        [Pos2::new(mid_x, rect.top()), Pos2::new(mid_x, rect.bottom())],
        Stroke::new(1.0, Color32::from_gray(90)),
    );
    let mut prev: Option<Pos2> = None;
    for i in 0..ct {
        let x = rect.left() + (vw2 * i as f32 / (ct - 1) as f32);
        let y = mid_y - (mult * data[i]) as f32;
        if let Some(q) = prev {
            painter.line_segment([q, Pos2::new(x, y)], Stroke::new(1.0, Color32::WHITE));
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
    for i in 0..ct {
        let r = i as f64 * sr / ct as f64 + 1e-8;
        let rho = 2.0 * r / n as f64;
        let dr = hypser((l + 1 - n) as f64, (2 * l + 2) as f64, rho)
            * rho.powi(l)
            * radial_norm(n, l)
            * (-rho / 2.0).exp()
            * radial_norm(n, l);
        data[i] = dr * dr * r * r;
        max = max.max(data[i]);
    }
    let mid_y = rect.center().y + rect.height() * 0.45;
    let mult = if max == 0.0 { 0.0 } else { 0.9 * rect.height() as f64 / max };
    let mut prev: Option<Pos2> = None;
    for i in 0..ct {
        let x = rect.left() + rect.width() * i as f32 / ct as f32;
        let y = mid_y - (mult * data[i]) as f32;
        if let Some(q) = prev {
            painter.line_segment([q, Pos2::new(x, y)], Stroke::new(1.0, Color32::WHITE));
        }
        prev = Some(Pos2::new(x, y));
    }
}
