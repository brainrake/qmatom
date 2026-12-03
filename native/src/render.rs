//! CPU raytracer mirroring the WebGL shader (web-rs/shader/ray.frag).

use qmatom_core::model::{Model, ShaderState, SLICE_NONE};
use qmatom_core::wavefn::{hypser, plgndr};

pub const VIEW_DIST: f64 = 12.0;
pub const ZOOM: f64 = 16.55;
pub const ZOOM_SLICED: f64 = 8.0;

fn phase_color(re: f64, im: f64) -> [f32; 3] {
    let mut h = im.atan2(re) / std::f64::consts::TAU;
    if h < 0.0 {
        h += 1.0;
    }
    let h = h.rem_euclid(1.0);
    let s = h * 6.0;
    let i6 = s.floor();
    let f = s - i6;
    match i6 as i32 {
        0 => [1.0, f as f32, 0.0],
        1 => [(1.0 - f) as f32, 1.0, 0.0],
        2 => [0.0, 1.0, f as f32],
        3 => [0.0, (1.0 - f) as f32, 1.0],
        4 => [f as f32, 0.0, 1.0],
        _ => [1.0, 0.0, (1.0 - f) as f32],
    }
}

fn eval(m: &Model, states: &[ShaderState], p: [f64; 3], rho_scale: f64) -> [f64; 2] {
    let r = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt().max(1e-4);
    let ct = p[2] / r;
    let phi = p[1].atan2(p[0]);
    let mut out = [0.0f64; 2];
    for st in states {
        let n = st.n as i32;
        let l = st.l as i32;
        let mpos = st.m as i32;
        let rho = 2.0 * r * rho_scale / n as f64;
        let rhol = rho.powi(l);
        let rad = hypser((l + 1 - n) as f64, (2 * l + 2) as f64, rho) * rhol * (-rho / 2.0).exp();
        let ang = plgndr(l, mpos, ct);
        let q = rad * ang;
        let cm = (mpos as f64 * phi).cos();
        let sm = (mpos as f64 * phi).sin();
        out[0] += q * (st.f1 as f64 * cm + st.f2 as f64 * sm);
        out[1] += q * (st.f3 as f64 * cm + st.f4 as f64 * sm);
    }
    let _ = m;
    out
}

pub fn render_cpu(m: &Model, rot: &[f64; 9], w: usize, h: usize) -> Vec<u8> {
    let states = m.shader_states();
    let izoom = 1.0 / if m.slice_sel != SLICE_NONE { ZOOM_SLICED } else { ZOOM };
    let cam = [
        VIEW_DIST * rot[2],
        VIEW_DIST * rot[5],
        VIEW_DIST * rot[8],
    ];
    // direction basis vectors (columns of the row-major rotation)
    let d0 = [rot[0], rot[3], rot[6]];
    let d1 = [rot[1], rot[4], rot[7]];
    let d2 = [rot[2], rot[5], rot[8]];
    let radius = m.bound_radius() * 2.0 / m.scale_bar as f64;
    let rho_scale = m.scale_bar as f64 / 2.0;
    let cmult = m.color_mult;
    let samples = m.samples.max(3);
    let mut px = vec![0u8; w * h * 4];

    for j in 0..h {
        for i in 0..w {
            let v0x = (2.0 * (i as f64 + 0.5) / w as f64 - 1.0) * izoom;
            let v0y = -(2.0 * (j as f64 + 0.5) / h as f64 - 1.0) * izoom;
            let dir = [
                v0x * d0[0] + v0y * d1[0] - d2[0],
                v0x * d0[1] + v0y * d1[1] - d2[1],
                v0x * d0[2] + v0y * d1[2] - d2[2],
            ];
            let camnorm = (v0x * v0x + v0y * v0y + 1.0).sqrt();
            let a = dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2];
            let b = 2.0 * (cam[0] * dir[0] + cam[1] * dir[1] + cam[2] * dir[2]);
            let c = cam[0] * cam[0] + cam[1] * cam[1] + cam[2] * cam[2] - radius * radius;
            let disc = b * b - 4.0 * a * c;
            let mut acc = [0.0f64; 3];
            if disc >= 0.0 {
                let sq = disc.sqrt();
                let mint = (-b - sq) / (2.0 * a);
                let maxt = (-b + sq) / (2.0 * a);
                if m.slice_sel != SLICE_NONE {
                    let axis = m.slice_sel - 1;
                    if dir[axis].abs() > 1e-12 {
                        let t = (m.slice_val - cam[axis]) / dir[axis];
                        if t >= mint && t <= maxt {
                            let p = [
                                cam[0] + dir[0] * t,
                                cam[1] + dir[1] * t,
                                cam[2] + dir[2] * t,
                            ];
                            if p[0].abs() <= 1.0 && p[1].abs() <= 1.0 && p[2].abs() <= 1.0 {
                                let psi = eval(m, &states, p, rho_scale);
                                let fv = psi[0] * psi[0] + psi[1] * psi[1];
                                let col = if m.color { phase_color(psi[0], psi[1]) } else { [1.0; 3] };
                                for k in 0..3 {
                                    acc[k] = col[k] as f64 * (fv * 2.0);
                                }
                            }
                        }
                    }
                } else {
                    let maxn = (samples - 1) as f64;
                    let tstep = (maxt - mint) / maxn;
                    let pathlen = (maxt - mint) * camnorm;
                    let mut k = 1usize;
                    while k < samples - 1 {
                        let t = mint + k as f64 * tstep;
                        let p = [
                            cam[0] + dir[0] * t,
                            cam[1] + dir[1] * t,
                            cam[2] + dir[2] * t,
                        ];
                        let psi = eval(m, &states, p, rho_scale);
                        let fv = psi[0] * psi[0] + psi[1] * psi[1];
                        let wgt = if k % 2 == 1 { 4.0 } else { 2.0 };
                        let col = if m.color { phase_color(psi[0], psi[1]) } else { [1.0; 3] };
                        for d in 0..3 {
                            acc[d] += col[d] as f64 * (fv * wgt);
                        }
                        k += 1;
                    }
                    for d in 0..3 {
                        acc[d] *= pathlen / maxn;
                    }
                }
            }
            for d in 0..3 {
                acc[d] *= cmult;
            }
            let fm = acc[0].max(acc[1]).max(acc[2]);
            if fm > 255.0 {
                for d in 0..3 {
                    acc[d] *= 255.0 / fm;
                }
            }
            let o = (j * w + i) * 4;
            // BGRA for gpui
            px[o] = acc[2].min(255.0) as u8;
            px[o + 1] = acc[1].min(255.0) as u8;
            px[o + 2] = acc[0].min(255.0) as u8;
            px[o + 3] = 255;
        }
    }
    px
}

#[cfg(test)]
mod tests {
    use super::*;
    use qmatom_core::model::Model;

    fn identity_rot() -> [f64; 9] {
        let mut r = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        super::tests_rot(&mut r, 0.0, -std::f64::consts::FRAC_PI_2);
        r
    }

    fn stats(px: &[u8]) -> (usize, u8, usize) {
        let mut non = 0;
        let mut max = 0u8;
        let mut colors = std::collections::HashSet::new();
        for c in px.chunks(4) {
            let v = c[0].max(c[1]).max(c[2]);
            if v > 8 {
                non += 1;
                colors.insert((c[0], c[1], c[2]));
            }
            max = max.max(v);
        }
        (non, max, colors.len())
    }

    /// Steps the model like the frame loop until calibration settles.
    fn settled(mut m: Model) -> Model {
        for i in 0..90 {
            m.update(i as f64 * 16.0);
        }
        m
    }

    #[test]
    fn render_1s_is_a_centered_blob() {
        let mut m = Model::new();
        m.n_choice = 1;
        m.l_choice = 0;
        m.m_choice = 0;
        m.orbital_changed();
        let m = settled(m);
        let px = render_cpu(&m, &identity_rot(), 128, 128);
        let (non, max, colors) = stats(&px);
        assert!(non > 128 * 128 / 20, "blob too small: {non}");
        assert!(max > 120, "too dim: {max}");
        assert!(colors > 4, "image has no shading: {colors}");
        // 1s on the default view: red-dominant core
        let c = &px[((64 * 128 + 64) * 4) as usize..][..4];
        assert!(c[2] > 100 && c[2] > c[0] + 40, "expected red core, got {c:?}");
    }

    #[test]
    fn rotation_changes_the_image() {
        let mut m = Model::new();
        m.n_choice = 4;
        m.orbital_changed();
        let m = settled(m);
        let a = render_cpu(&m, &identity_rot(), 96, 96);
        let mut rot = identity_rot();
        super::tests_rot(&mut rot, 0.0, 0.7); // tilt: leaves the z-axis symmetry
        let b = render_cpu(&m, &rot, 96, 96);
        let diff = a
            .iter()
            .zip(b.iter())
            .filter(|(x, y)| x != y)
            .count();
        assert!(diff > a.len() / 50, "rotation did not change the render");
    }
}

#[cfg(test)]
fn tests_rot(rot: &mut [f64; 9], a1: f64, a2: f64) {
    let (r1c, r1s) = (a1.cos(), a1.sin());
    let (r2c, r2s) = (a2.cos(), a2.sin());
    let m2 = [
        r1c,
        -r1s * r2s,
        r2c * r1s,
        0.0,
        r2c,
        r2s,
        -r1s,
        -r1c * r2s,
        r1c * r2c,
    ];
    let m1 = *rot;
    let mut r = [0.0f64; 9];
    for j in 0..3 {
        for i in 0..3 {
            let mut v = 0.0;
            for k in 0..3 {
                v += m1[k + j * 3] * m2[i + k * 3];
            }
            r[i + j * 3] = v;
        }
    }
    *rot = r;
}
