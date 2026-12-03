// 2-D chart panels: energy levels with the Coulomb curve, L / L^2
// m-sublevel distributions, radial density. Ported from updateAtomViewer.

use qmatom_core::model::Model;
use qmatom_core::wavefn::{hypser, radial_norm, scale_radius};
use wasm_bindgen::JsCast;

const VIEW_DIST: f64 = 12.0;
const ZOOM: f64 = 16.55;

fn canvas(id: &str) -> Option<web_sys::HtmlCanvasElement> {
    web_sys::window()?
        .document()?
        .get_element_by_id(id)?
        .dyn_into::<web_sys::HtmlCanvasElement>()
        .ok()
}

fn ctx(cv: &web_sys::HtmlCanvasElement) -> web_sys::CanvasRenderingContext2d {
    cv.get_context("2d")
        .unwrap()
        .unwrap()
        .dyn_into::<web_sys::CanvasRenderingContext2d>()
        .unwrap()
}

fn get_scaler(model: &Model, vw: f64, vh: f64, zoom: f64) -> f64 {
    let mut scalex = vw * zoom / 2.0;
    let mut scaley = vh * zoom / 2.0;
    let aratio = vw / vh;
    if aratio < 1.0 {
        scaley *= aratio;
    } else {
        scalex /= aratio;
    }
    let _ = scaley;
    let mut xp = 2.0 * scalex / VIEW_DIST;
    let mult = model.scale_bar as f64 / 50.0;
    xp /= 50.0 * mult;
    1.0 / xp
}

pub fn draw_charts(model: &mut Model) {
    if model.show_energy {
        if let Some(cv) = canvas("chart-energy") {
            draw_energy(model, &cv);
        }
    }
    if model.show_l {
        if let Some(cv) = canvas("chart-l") {
            draw_lchart(model, &cv, false);
        }
    }
    if model.show_l2 {
        if let Some(cv) = canvas("chart-l2") {
            draw_lchart(model, &cv, true);
        }
    }
    if model.show_radial {
        if let Some(cv) = canvas("chart-radial") {
            draw_radial(model, &cv);
        }
    }
}

fn draw_energy(model: &Model, cv: &web_sys::HtmlCanvasElement) {
    let g = ctx(cv);
    let w = cv.width() as f64;
    let h = cv.height() as f64;
    g.clear_rect(0.0, 0.0, w, h);
    let ymult = h * 1.9;
    g.set_stroke_style_str("#444");
    for i in 1..16 {
        let e = -1.0 / (2.0 * (i * i) as f64);
        let y = (-ymult * e).round();
        g.begin_path();
        g.move_to(0.0, y);
        g.line_to(w, y);
        g.stroke();
    }
    let xp = get_scaler(model, model.last_view_w, model.last_view_h, ZOOM);
    g.set_stroke_style_str("#aaa");
    let mut ox = f64::NAN;
    let mut oy = 0.0;
    let floory = h - 1.0;
    for x in 0..(w as usize) {
        let mut xx = (x as f64 - w / 2.0) * xp;
        if xx < 0.0 {
            xx = -xx;
        }
        if xx < 1e-3 {
            xx = 1e-3;
        }
        let dy = -1.0 / xx;
        let y = (-ymult * dy).round();
        if y > floory {
            if ox.is_nan() {
                continue;
            }
            g.begin_path();
            g.move_to(ox, oy);
            g.line_to(ox, floory);
            g.stroke();
            ox = f64::NAN;
            continue;
        }
        if ox.is_nan() && x > 0 {
            g.begin_path();
            g.move_to(x as f64, floory);
            g.line_to(x as f64, y);
            g.stroke();
            ox = x as f64;
            oy = y;
            continue;
        }
        if !ox.is_nan() {
            g.begin_path();
            g.move_to(ox, oy);
            g.line_to(x as f64, y);
            g.stroke();
        }
        ox = x as f64;
        oy = y;
    }

    let norm: f64 = model.states.iter().map(|s| s.mag_squared()).sum();
    if norm != 0.0 {
        let normmult2 = 1.0 / norm;
        let mut expecte = 0.0;
        for s in model.states.iter() {
            expecte += s.mag_squared() * normmult2 * s.elevel();
        }
        let y = (-ymult * expecte).round();
        g.set_stroke_style_str("#f00");
        g.begin_path();
        g.move_to(0.0, y);
        g.line_to(w, y);
        g.stroke();
    }
    if let Some(qmatom_core::model::Sel::Basis(idx)) = model.selected_state {
        let st = &model.states[idx];
        let y = (-ymult * st.elevel()).round();
        g.set_stroke_style_str("#ff0");
        g.begin_path();
        g.move_to(0.0, y);
        g.line_to(w, y);
        g.stroke();
    }
}

fn calc_lz(model: &Model, count: usize, maxm: i32, pad: usize, square: bool) -> Vec<f64> {
    let mut data = vec![0.0; count];
    let mut mid = count / 2;
    if square {
        mid = 1;
    }
    for bs in model.states.iter() {
        if bs.l <= maxm {
            let idx = if square {
                mid + (bs.m * bs.m) as usize * pad
            } else {
                mid + bs.m as usize * pad
            };
            data[idx] += bs.mag_squared();
        }
    }
    data.into_iter().map(|v| v.sqrt()).collect()
}

fn calc_lxy(
    model: &mut Model,
    count: usize,
    maxm: i32,
    pad: usize,
    x_axis: bool,
    square: bool,
) -> Vec<f64> {
    let mut data = vec![0.0; count];
    let mut mid = count / 2;
    if square {
        mid = 1;
    }
    let bases: Vec<usize> = (0..model.bases.len())
        .filter(|&b| model.bases[b].n != 0 && model.bases[b].x_axis == x_axis)
        .collect();
    for b in bases {
        model.convert_basis_to_derived(b);
        for ds in model.bases[b].alt_states.iter() {
            let idx = if square {
                mid + (ds.m * ds.m) as usize * pad
            } else {
                mid + ds.m as usize * pad
            };
            data[idx] += ds.mag() * ds.mag();
        }
    }
    for bs in model.states.iter() {
        if bs.l == 0 {
            data[mid] += bs.mag_squared();
        }
    }
    let _ = maxm;
    data.into_iter().map(|v| v.sqrt()).collect()
}

fn has_higher_states(model: &Model) -> bool {
    model.states.iter().any(|s| s.l > 3 && s.mag() > 0.0)
}

fn draw_lchart(model: &mut Model, cv: &web_sys::HtmlCanvasElement, square: bool) {
    let g = ctx(cv);
    let w = cv.width() as f64;
    let h = cv.height() as f64;
    g.clear_rect(0.0, 0.0, w, h);
    let maxm: i32 = 3;
    let pad: usize = if square { 2 } else { 3 };
    let ct = ((maxm * 2 + 1) as usize) * pad;
    let vw = w / 3.0;
    let vw2 = vw * 4.0 / 5.0;

    let higher = has_higher_states(model);
    let plot = |g: &web_sys::CanvasRenderingContext2d,
                pos: f64,
                fr: &[f64],
                from_zero: bool| {
        let mut expectx = 0.0;
        let mut expectx2 = 0.0;
        let mut maxsq = 0.0;
        let mut tot = 0.0;
        let mut mid_x = if from_zero {
            vw2 / (ct - 1) as f64
        } else {
            vw2 * (ct / 2) as f64 / (ct - 1) as f64
        };
        let zero = mid_x;
        mid_x += vw * pos;
        for i in 0..ct {
            let x = vw2 * i as f64 / (ct - 1) as f64;
            let dr = fr[i];
            let dy = dr * dr;
            if dy > maxsq {
                maxsq = dy;
            }
            let dev = x - zero;
            expectx += dy * dev;
            expectx2 += dy * dev * dev;
            tot += dy;
        }
        let mid_y = h / 2.0 + (0.9 * h).round() / 2.0;
        expectx = if tot == 0.0 { 0.0 } else { expectx / tot };
        expectx2 = if tot == 0.0 { 0.0 } else { expectx2 / tot };
        let mut mult = 0.9 * h * (1.0 / maxsq.sqrt());
        if maxsq == 0.0 {
            mult = 0.0;
        }
        g.set_stroke_style_str("#888");
        g.begin_path();
        g.move_to(mid_x, 0.0);
        g.line_to(mid_x, h);
        g.stroke();
        g.set_stroke_style_str("#fff");
        let mut ox = f64::NAN;
        let mut oy = 0.0;
        for i in 0..ct {
            let x = vw2 * i as f64 / (ct - 1) as f64 + vw * pos;
            let y = mid_y - (mult * fr[i]).round();
            if i % pad == 1 {
                g.set_stroke_style_str("#888");
                g.begin_path();
                g.move_to(x, mid_y);
                g.line_to(x, mid_y + 4.0);
                g.stroke();
                g.set_stroke_style_str("#fff");
            }
            if !ox.is_nan() {
                g.begin_path();
                g.move_to(ox, oy);
                g.line_to(x, y);
                g.stroke();
            }
            ox = x;
            oy = y;
        }
        if maxsq > 0.0 {
            let ex = expectx + zero + 0.5;
            g.set_stroke_style_str("#f00");
            g.begin_path();
            g.move_to(ex, 0.0);
            g.line_to(ex, h);
            g.stroke();
        }
    };

    if !higher {
        let d = calc_lxy(model, ct, maxm, pad, true, square);
        plot(&g, 0.0, &d, false);
        let d = calc_lxy(model, ct, maxm, pad, false, square);
        plot(&g, 1.0, &d, false);
    }
    let d = calc_lz(model, ct, maxm, pad, square);
    plot(&g, 2.0, &d, false);
}

fn draw_radial(model: &Model, cv: &web_sys::HtmlCanvasElement) {
    let g = ctx(cv);
    let w = cv.width() as f64;
    let h = cv.height() as f64;
    g.clear_rect(0.0, 0.0, w, h);
    if model.orbitals.len() != 1 {
        return;
    }
    let orb = model.orbitals[0];
    let (n, l) = (orb.n, orb.l);
    let ct = (w * 2.0) as usize;
    let mut data = vec![0.0f64; ct];
    let sr = scale_radius(n, l) * 3.0;
    let mut max = -1.0;
    let mut best_ct = ct;
    for i in 0..ct {
        let r = i as f64 * sr / ct as f64 + 1e-8;
        let rho = 2.0 * r / n as f64;
        let rhol = rho.powi(l) * radial_norm(n, l);
        let dr = hypser((l + 1 - n) as f64, (2 * l + 2) as f64, rho)
            * rhol
            * (-rho / 2.0).exp()
            * radial_norm(n, l);
        data[i] = dr * dr * r * r;
        if data[i] > max {
            max = data[i];
        }
        if data[i] > max * 0.01 {
            best_ct = i;
        }
    }
    let scale_val = sr * best_ct as f64 / ct as f64;
    let mut maxsq = 0.0;
    for i in 0..best_ct {
        if data[i] > maxsq {
            maxsq = data[i];
        }
    }
    let mult = if maxsq == 0.0 { 0.0 } else { 0.9 * h / maxsq };
    let mid_y = h / 2.0 + (0.9 * h).round() / 2.0;
    let midi = best_ct as f64 / 2.0;
    g.set_stroke_style_str("#fff");
    let mut ox = f64::NAN;
    let mut oy = 0.0;
    let mut a0i = 0i32;
    for i in 0..best_ct {
        let x = w / 2.0 + (w / 2.0) * (i as f64 - midi) / midi;
        let y = mid_y - (mult * data[i]).round();
        let a0 = scale_val * i as f64 / best_ct as f64;
        if a0 >= a0i as f64 {
            g.set_stroke_style_str("#888");
            g.begin_path();
            g.move_to(x, mid_y);
            g.line_to(x, mid_y + 4.0);
            g.stroke();
            g.set_stroke_style_str("#fff");
            a0i += 1;
        }
        if !ox.is_nan() {
            g.begin_path();
            g.move_to(ox, oy);
            g.line_to(x, y);
            g.stroke();
        }
        ox = x;
        oy = y;
    }
}
