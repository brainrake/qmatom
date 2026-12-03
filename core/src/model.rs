// State model, alternate bases, phasors, calibration and view modes.
// Every value mirrors AtomViewer.java / the verified TypeScript port.

use crate::coeff::*;
use crate::wavefn::*;

const EPSILON: f64 = 0.01;
const BASE_ENERGY: f64 = 0.55;

pub const MODE_ANGLE: usize = 0;
pub const MODE_ROTATE_X: usize = 1;
pub const MODE_ROTATE_Y: usize = 2;
pub const MODE_ROTATE_Z: usize = 3;
pub const MODE_SLICE: usize = 5;

pub const SLICE_NONE: usize = 0;
pub const SLICE_X: usize = 1;
pub const SLICE_Y: usize = 2;
pub const SLICE_Z: usize = 3;

pub const VIEW_REAL: usize = 0;
pub const VIEW_COMPLEX: usize = 1;
pub const VIEW_COMBO_REAL: usize = 2;
pub const VIEW_COMBO_COMP: usize = 3;
pub const VIEW_COMBO_N2L1: usize = 4;
pub const VIEW_COMBO_N3L1: usize = 5;
pub const VIEW_COMBO_N3L2: usize = 6;
pub const VIEW_COMBO_N4L1: usize = 7;
pub const VIEW_COMBO_N4L2: usize = 8;
pub const VIEW_COMBO_N4L3: usize = 9;
pub const VIEW_COMBO_HYBRID: usize = 10;

pub const VIEW_NAMES: [&str; 11] = [
    "Real Orbitals (chem.)",
    "Complex Orbitals (phys.)",
    "Real Combinations (n=1-4)",
    "Complex Combos (n=1-4)",
    "Multiple Bases (n=2,l=1)",
    "Multiple Bases (n=3,l=1)",
    "Multiple Bases (n=3,l=2)",
    "Multiple Bases (n=4,l=1)",
    "Multiple Bases (n=4,l=2)",
    "Multiple Bases (n=4,l=3)",
    "Hybrid Bases",
];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct C {
    pub re: f64,
    pub im: f64,
}

impl C {
    pub fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }
    pub fn mag(&self) -> f64 {
        (self.re * self.re + self.im * self.im).sqrt()
    }
    pub fn set(&mut self, re: f64, im: f64) {
        self.re = re;
        self.im = im;
    }
    pub fn mult(&mut self, s: f64) {
        self.re *= s;
        self.im *= s;
    }
    pub fn set_mag_phase(&mut self, mag: f64, ph: f64) {
        self.re = mag * ph.cos();
        self.im = mag * ph.sin();
    }
    /// multiply by e^{+ia} (Complex.rotate in Java)
    pub fn rotate(&mut self, a: f64) {
        if self.re == 0.0 && self.im == 0.0 {
            return;
        }
        let mag = self.mag();
        let ph = self.im.atan2(self.re) + a;
        self.re = mag * ph.cos();
        self.im = mag * ph.sin();
    }
}

#[derive(Clone, Debug, Default)]
pub struct BasisState {
    pub n: i32,
    pub l: i32,
    pub m: i32,
    pub re: f64,
    pub im: f64,
}

impl BasisState {
    pub fn c(&self) -> C {
        C::new(self.re, self.im)
    }
    pub fn mag(&self) -> f64 {
        (self.re * self.re + self.im * self.im).sqrt()
    }
    pub fn mag_squared(&self) -> f64 {
        self.re * self.re + self.im * self.im
    }
    pub fn elevel(&self) -> f64 {
        -1.0 / (2.0 * (self.n * self.n) as f64)
    }
    pub fn set(&mut self, re: f64, im: f64) {
        self.re = re;
        self.im = im;
    }
    pub fn mult(&mut self, s: f64) {
        self.re *= s;
        self.im *= s;
    }
    pub fn rotate(&mut self, a: f64) {
        if self.re == 0.0 && self.im == 0.0 {
            return;
        }
        let mag = self.mag();
        let ph = self.im.atan2(self.re) + a;
        self.re = mag * ph.cos();
        self.im = mag * ph.sin();
    }
    pub fn set_mag_phase(&mut self, mag: f64, ph: f64) {
        self.re = mag * ph.cos();
        self.im = mag * ph.sin();
    }
}

#[derive(Clone, Debug, Default)]
pub struct DerivedState {
    pub re: f64,
    pub im: f64,
    pub bstates: Vec<usize>,
    pub coefs: Vec<C>,
    pub m: i32,
    pub text: String,
}

impl DerivedState {
    pub fn mag(&self) -> f64 {
        (self.re * self.re + self.im * self.im).sqrt()
    }
    pub fn set(&mut self, re: f64, im: f64) {
        self.re = re;
        self.im = im;
    }
    pub fn mult(&mut self, s: f64) {
        self.re *= s;
        self.im *= s;
    }
    pub fn rotate(&mut self, a: f64) {
        if self.re == 0.0 && self.im == 0.0 {
            return;
        }
        let mag = self.mag();
        let ph = self.im.atan2(self.re) + a;
        self.re = mag * ph.cos();
        self.im = mag * ph.sin();
    }
    pub fn set_mag_phase(&mut self, mag: f64, ph: f64) {
        self.re = mag * ph.cos();
        self.im = mag * ph.sin();
    }
}

#[derive(Clone, Debug, Default)]
pub struct AlternateBasis {
    pub alt_states: Vec<DerivedState>,
    pub active: bool,
    pub n: i32,
    pub l: i32,
    pub x_axis: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhasorState {
    Basis(usize),
    Derived { basis: usize, idx: usize },
}

#[derive(Clone, Debug)]
pub struct Phasor {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub state: PhasorState,
    pub label: Option<String>,
}

impl Phasor {
    pub fn inside(&self, px: f64, py: f64) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Orbital {
    pub n: i32,
    pub l: i32,
    pub m: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct ShaderState {
    pub n: f32,
    pub l: f32,
    pub m: f32,
    pub f1: f32,
    pub f2: f32,
    pub f3: f32,
    pub f4: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sel {
    Basis(usize),
    Derived { basis: usize, idx: usize },
}

pub struct Model {
    pub states: Vec<BasisState>,
    pub bases: Vec<AlternateBasis>,
    // named basis indices
    pub real_basis: usize,
    pub n2l1x: usize,
    pub n2l1y: usize,
    pub n3l1x: usize,
    pub n3l1y: usize,
    pub n3l2x: usize,
    pub n3l2y: usize,
    pub n4l1x: usize,
    pub n4l1y: usize,
    pub n4l2x: usize,
    pub n4l2y: usize,
    pub n4l3x: usize,
    pub n4l3y: usize,
    pub n4l3_cubic: usize,
    pub sp_hybrid: usize,
    pub sp2_hybrid: usize,
    pub sp3_hybrid: usize,

    pub phasors: Vec<Phasor>,
    pub phasor_rows: Vec<(f64, String)>,

    pub view_index: usize,
    pub n_choice: i32,
    pub l_choice: i32,
    pub m_choice: i32,
    pub cubic: bool,
    pub mouse_mode: usize,
    pub slice_sel: usize,
    pub slice_val: f64,
    pub color: bool,
    pub stopped: bool,
    pub always_norm: bool,
    pub axes_view: bool,
    pub dimensions: bool,
    pub auto_zoom: bool,
    pub animated_zoom: bool,
    pub samples: usize,
    pub show_energy: bool,
    pub show_l: bool,
    pub show_l2: bool,
    pub show_radial: bool,
    pub show_components: bool,
    pub positive_energy: bool,
    pub zoom_mult: f64,
    pub speed: f64,
    pub brightness_bar: i32,
    pub resolution: i32,
    pub scale_bar: i32,
    pub manual_scale: bool,

    pub t: f64,
    pub last_time: f64,
    pub frame_inc: f64,
    pub best_brightness: f64,
    pub user_bright_mult: f64,
    pub color_mult: f64,
    pub normmult: f64,
    pub changing_derived_states: bool,
    pub selected_phasor: Option<usize>,
    pub selected_state: Option<Sel>,
    pub scale_dirty: bool,
    pub orbitals: Vec<Orbital>,
    pub last_view_w: f64,
    pub last_view_h: f64,
}

impl Default for Model {
    fn default() -> Self {
        Self::new()
    }
}

impl Model {
    pub fn new() -> Self {
        let mut m = Model {
            states: Vec::new(),
            bases: Vec::new(),
            real_basis: 0,
            n2l1x: 0,
            n2l1y: 0,
            n3l1x: 0,
            n3l1y: 0,
            n3l2x: 0,
            n3l2y: 0,
            n4l1x: 0,
            n4l1y: 0,
            n4l2x: 0,
            n4l2y: 0,
            n4l3x: 0,
            n4l3y: 0,
            n4l3_cubic: 0,
            sp_hybrid: 0,
            sp2_hybrid: 0,
            sp3_hybrid: 0,
            phasors: Vec::new(),
            phasor_rows: Vec::new(),
            view_index: VIEW_REAL,
            n_choice: 4,
            l_choice: 3,
            m_choice: 0,
            cubic: false,
            mouse_mode: MODE_ANGLE,
            slice_sel: SLICE_NONE,
            slice_val: 0.44,
            color: true,
            stopped: false,
            always_norm: false,
            axes_view: true,
            dimensions: false,
            auto_zoom: true,
            animated_zoom: true,
            samples: 15,
            show_energy: true,
            show_l: false,
            show_l2: false,
            show_radial: false,
            show_components: true,
            positive_energy: true,
            zoom_mult: 1.0,
            speed: 40.0,
            brightness_bar: 240,
            resolution: 300,
            scale_bar: 75,
            manual_scale: false,
            t: 0.0,
            last_time: 0.0,
            frame_inc: 16.0,
            best_brightness: 0.0,
            user_bright_mult: 1.0,
            color_mult: 1.0,
            normmult: 1.0,
            changing_derived_states: false,
            selected_phasor: None,
            selected_state: None,
            scale_dirty: true,
            orbitals: Vec::new(),
            last_view_w: 640.0,
            last_view_h: 480.0,
        };
        m.setup_states();
        m.rebuild_phasors();
        m
    }

    // ---------- state registry and bases ----------
    pub fn setup_states(&mut self) {
        let maxn = 16i32;
        let count = (maxn * (maxn + 1) * (2 * maxn + 1) / 6) as usize;
        let (mut n, mut l, mut m) = (1, 0, 0);
        for _ in 0..count {
            self.states.push(BasisState {
                n,
                l,
                m,
                re: 0.0,
                im: 0.0,
            });
            if m < l {
                m += 1;
            } else {
                l += 1;
                if l < n {
                    m = -l;
                } else {
                    n += 1;
                    l = 0;
                    m = 0;
                }
            }
        }
        self.real_basis = self.setup_real_basis();
        self.n2l1x = self.setup_lbasis(2, 1, true, &L1X_ARRAY);
        self.n2l1y = self.setup_lbasis(2, 1, false, &L1Y_ARRAY);
        self.n3l1x = self.setup_lbasis(3, 1, true, &L1X_ARRAY);
        self.n3l1y = self.setup_lbasis(3, 1, false, &L1Y_ARRAY);
        self.n3l2x = self.setup_lbasis(3, 2, true, &L2X_ARRAY);
        self.n3l2y = self.setup_lbasis(3, 2, false, &L2Y_ARRAY);
        self.n4l1x = self.setup_lbasis(4, 1, true, &L1X_ARRAY);
        self.n4l1y = self.setup_lbasis(4, 1, false, &L1Y_ARRAY);
        self.n4l2x = self.setup_lbasis(4, 2, true, &L2X_ARRAY);
        self.n4l2y = self.setup_lbasis(4, 2, false, &L2Y_ARRAY);
        self.n4l3x = self.setup_lbasis(4, 3, true, &L3X_ARRAY);
        self.n4l3y = self.setup_lbasis(4, 3, false, &L3Y_ARRAY);
        self.n4l3_cubic = self.setup_lbasis(4, 3, false, &L3_CUBIC_ARRAY);
        self.bases[self.n4l3_cubic].n = 0; // excluded from L-charts and axis rotation
        self.sp_hybrid = self.setup_hybrid(&SP_HYBRID_ARRAY, &SP_HYBRID_TEXT);
        self.sp2_hybrid = self.setup_hybrid(&SP2_HYBRID_ARRAY, &SP2_HYBRID_TEXT);
        self.sp3_hybrid = self.setup_hybrid(&SP3_HYBRID_ARRAY, &SP3_HYBRID_TEXT);
    }

    fn setup_real_basis(&mut self) -> usize {
        let ct = (4 * 5 * 9) / 6; // n=1..4
        let mut basis = AlternateBasis {
            active: false,
            n: 0,
            l: 0,
            x_axis: false,
            ..Default::default()
        };
        let (mut n, mut l, mut m) = (1, 0, 0);
        for _ in 0..ct {
            let mut ds = DerivedState::default();
            if m == 0 {
                ds.bstates = vec![self.get_state_index(n, l, 0).expect("state exists")];
                ds.coefs = vec![C::new(1.0, 0.0)];
            } else {
                let m0 = m - 1;
                let realm = m0 / 2 + 1; // Java int division
                ds.bstates = vec![
                    self.get_state_index(n, l, realm).expect("state exists"),
                    self.get_state_index(n, l, -realm).expect("state exists"),
                ];
                let mphase = if realm % 2 == 0 { 1.0 } else { -1.0 };
                if m0 % 2 == 0 {
                    ds.coefs = vec![C::new(mphase * ROOT2INV, 0.0), C::new(ROOT2INV, 0.0)];
                } else {
                    ds.coefs = vec![C::new(0.0, mphase * ROOT2INV), C::new(0.0, -ROOT2INV)];
                }
            }
            let mi = (m.min(7)) as usize;
            ds.text = match l {
                0 => format!("{}s", n),
                1 => format!("{}{}", n, L1_REAL_TEXT[mi]),
                2 => format!("{}{}", n, L2_REAL_TEXT[mi]),
                3 => format!("{}{}", n, L3_REAL_TEXT[mi]),
                _ => String::new(),
            };
            basis.alt_states.push(ds);
            if m < l * 2 {
                m += 1;
            } else {
                l += 1;
                if l < n {
                    m = 0;
                } else {
                    n += 1;
                    l = 0;
                    m = 0;
                }
            }
        }
        self.bases.push(basis);
        self.bases.len() - 1
    }

    #[allow(clippy::needless_range_loop)] // index doubles as the m quantum number
    fn setup_lbasis(&mut self, n: i32, l: i32, x_axis: bool, arr: &[f64]) -> usize {
        let sct = (l * 2 + 1) as usize;
        let mut basis = AlternateBasis {
            alt_states: Vec::new(),
            active: false,
            n,
            l,
            x_axis,
        };
        for i in 0..sct {
            let mut ds = DerivedState {
                m: i as i32 - l,
                ..Default::default()
            };
            for j in 0..sct {
                ds.bstates.push(
                    self.get_state_index(n, l, j as i32 - l)
                        .expect("state exists"),
                );
                ds.coefs.push(C::new(0.0, 0.0));
            }
            ds.text = if arr.len() == 98 {
                format!("4{}", L3_CUBIC_REAL_TEXT[i])
            } else {
                format!(
                    "n = {}, l = {}, {} = {}",
                    n,
                    l,
                    if x_axis { "mx" } else { "my" },
                    ds.m
                )
            };
            basis.alt_states.push(ds);
        }
        let mut ap = 0;
        for i in 0..sct {
            for j in 0..sct {
                basis.alt_states[i].coefs[j] = C::new(arr[ap], arr[ap + 1]);
                ap += 2;
            }
        }
        self.bases.push(basis);
        self.bases.len() - 1
    }

    #[allow(clippy::needless_range_loop)] // index doubles as the state label
    fn setup_hybrid(&mut self, arr: &[f64], names: &[&str]) -> usize {
        let sct = 4usize;
        let mut basis = AlternateBasis::default();
        for i in 0..sct {
            let mut ds = DerivedState {
                text: names[i].to_string(),
                ..Default::default()
            };
            ds.bstates
                .push(self.get_state_index(2, 0, 0).expect("state exists"));
            ds.coefs.push(C::new(0.0, 0.0));
            for j in 0..3 {
                ds.bstates
                    .push(self.get_state_index(2, 1, j - 1).expect("state exists"));
                ds.coefs.push(C::new(0.0, 0.0));
            }
            basis.alt_states.push(ds);
        }
        let mut ap = 0;
        for i in 0..sct {
            for j in 0..sct {
                basis.alt_states[i].coefs[j] = C::new(arr[ap], arr[ap + 1]);
                ap += 2;
            }
        }
        self.bases.push(basis);
        self.bases.len() - 1
    }

    pub fn get_state_index(&self, n: i32, l: i32, m: i32) -> Option<usize> {
        if n < 1 || l < 0 || l >= n || m < -l || m > l {
            return None;
        }
        let pre_n = n - 1;
        let pre_n_add = pre_n * (pre_n + 1) * (2 * pre_n + 1) / 6;
        Some((pre_n_add + l * l + l + m) as usize)
    }

    pub fn state(&self, n: i32, l: i32, m: i32) -> &BasisState {
        &self.states[self.get_state_index(n, l, m).expect("valid state")]
    }

    pub fn state_mut(&mut self, n: i32, l: i32, m: i32) -> &mut BasisState {
        let idx = self.get_state_index(n, l, m).expect("valid state");
        &mut self.states[idx]
    }

    // ---------- basis conversions ----------
    pub fn convert_derived_to_basis(&mut self, basis: usize, clear: bool) {
        if clear {
            for s in self.states.iter_mut() {
                s.set(0.0, 0.0);
            }
        }
        let alt = &self.bases[basis].alt_states;
        for ds in alt {
            for j in 0..ds.bstates.len() {
                let c = ds.coefs[j];
                let bs = &mut self.states[ds.bstates[j]];
                // conj(c) * ds
                bs.re += c.re * ds.re + c.im * ds.im;
                bs.im += c.re * ds.im - c.im * ds.re;
            }
        }
        let mut maxm: f64 = 0.0;
        for s in self.states.iter() {
            if s.mag() > maxm {
                maxm = s.mag();
            }
        }
        if maxm > 1.0 {
            let mult = 1.0 / maxm;
            for s in self.states.iter_mut() {
                s.mult(mult);
            }
        }
    }

    pub fn convert_basis_to_derived(&mut self, basis: usize) {
        let alt = &mut self.bases[basis].alt_states;
        let mut maxm: f64 = 0.0;
        for ds in alt.iter_mut() {
            let mut cre = 0.0;
            let mut cim = 0.0;
            for j in 0..ds.bstates.len() {
                let c = ds.coefs[j];
                let bs = &self.states[ds.bstates[j]];
                cre += c.re * bs.re - c.im * bs.im;
                cim += c.re * bs.im + c.im * bs.re;
            }
            if (cre * cre + cim * cim).sqrt() < EPSILON {
                ds.set(0.0, 0.0);
            } else {
                ds.set(cre, cim);
            }
            if ds.mag() > maxm {
                maxm = ds.mag();
            }
        }
        if maxm > 1.0 {
            let mult = 1.0 / maxm;
            for ds in alt.iter_mut() {
                ds.mult(mult);
            }
        }
    }

    // ---------- orbitals and calibration ----------
    pub fn compute_orbitals(&mut self) {
        let mut out = Vec::new();
        for st in self.states.iter() {
            if st.m == 0 {
                if st.mag() != 0.0 {
                    out.push(Orbital {
                        n: st.n,
                        l: st.l,
                        m: 0,
                    });
                }
            } else if st.m > 0 {
                let neg = self.state(st.n, st.l, -st.m);
                if st.mag() != 0.0 || neg.mag() != 0.0 {
                    out.push(Orbital {
                        n: st.n,
                        l: st.l,
                        m: st.m,
                    });
                }
            }
        }
        self.orbitals = out;
    }

    pub fn data_size(&self) -> usize {
        (self.resolution * 4) as usize
    }

    pub fn d(&self) -> f64 {
        self.scale_bar as f64 / self.data_size() as f64
    }

    pub fn set_brightness(&mut self, normmult2: f64) {
        // nothing active: keep the last calibration (avoids 0/0 poisoning)
        if self.orbitals.is_empty() {
            return;
        }
        if !self.user_bright_mult.is_finite() {
            self.user_bright_mult = 1.0;
        }
        let (d, ds) = (self.d(), self.data_size());
        let mut minavg = 1e30f64;
        let mut totn = 0.0;
        // cache per (n, l) like the Java brightnessCache
        let mut cache: Vec<((i32, i32), f64)> = Vec::new();
        let orbitals = self.orbitals.clone();
        for orb in orbitals.iter() {
            let key = (orb.n, orb.l);
            let as_ = if let Some((_, v)) = cache.iter().find(|(k, _)| *k == key) {
                *v
            } else {
                let v = brightness_cache(orb.n, orb.l, d, ds);
                cache.push((key, v));
                v
            };
            if as_ < minavg {
                minavg = as_;
            }
            let st = self.state(orb.n, orb.l, orb.m);
            let mut n = st.mag_squared() * normmult2;
            if orb.m != 0 {
                n += self.state(orb.n, orb.l, -orb.m).mag_squared() * normmult2;
            }
            totn += n;
        }
        self.best_brightness = 113.9 / (minavg.sqrt() * totn);
        if !self.best_brightness.is_finite() || !totn.is_finite() || totn == 0.0 {
            return;
        }
        let mult = self.best_brightness * self.user_bright_mult;
        if !mult.is_finite() || mult <= 0.0 {
            return;
        }
        let bvalue = (mult.ln() * 100.0).floor();
        let bvalue = if bvalue.is_finite() {
            bvalue as i32
        } else {
            self.brightness_bar
        };
        self.brightness_bar = bvalue.clamp(1, 4000);
        self.user_bright_mult = mult / self.best_brightness;
        self.color_mult = (self.brightness_bar as f64 / 100.0).exp();
    }

    pub fn set_scale(&mut self) {
        if self.manual_scale || !self.auto_zoom {
            return;
        }
        let mut outer = 0.0f64;
        for orb in self.orbitals.iter() {
            let r = scale_radius(orb.n, orb.l);
            if r > outer {
                outer = r;
            }
        }
        let scale_value = (outer * 3.15).floor() as i32;
        let mut diff = scale_value - self.scale_bar;
        if diff != 0 {
            if !(-5..=5).contains(&diff) {
                diff = (diff / 3).clamp(-50, 50);
            }
            if !self.animated_zoom {
                diff = scale_value - self.scale_bar;
            }
            let mut nv = self.scale_bar + diff;
            if diff > 0 && nv > scale_value {
                nv = scale_value;
            }
            if diff < 0 && nv < scale_value {
                nv = scale_value;
            }
            if nv != self.scale_bar {
                self.scale_bar = nv;
                self.scale_dirty = true;
            }
        }
    }

    pub fn bound_radius(&self) -> f64 {
        let (d, ds) = (self.d(), self.data_size());
        let mut outer = 0.0f64;
        for orb in self.orbitals.iter() {
            outer = outer.max(bound_radius(orb.n, orb.l, d, ds, self.color_mult));
        }
        outer
    }

    /// Per-frame render state for the GPU raycaster (setupFrame + PairedOrbital).
    pub fn shader_states(&self) -> Vec<ShaderState> {
        let mut out = Vec::new();
        let mult = self.normmult;
        for st in self.states.iter() {
            if st.m == 0 {
                if st.mag() == 0.0 {
                    continue;
                }
                let norm = radial_norm(st.n, st.l) * spherical_norm(st.l, 0);
                out.push(ShaderState {
                    n: st.n as f32,
                    l: st.l as f32,
                    m: 0.0,
                    f1: (st.re * mult * norm) as f32,
                    f2: 0.0,
                    f3: (st.im * mult * norm) as f32,
                    f4: 0.0,
                });
            } else if st.m > 0 {
                let neg = self.state(st.n, st.l, -st.m);
                if st.mag() == 0.0 && neg.mag() == 0.0 {
                    continue;
                }
                let m = st.m;
                let mphase = if m % 2 == 1 { -1.0 } else { 1.0 };
                let lgcorr = mphase;
                let a = st.re * mult * mphase;
                let b = st.im * mult * mphase;
                let c = neg.re * mult;
                let d = neg.im * mult;
                let norm = radial_norm(st.n, st.l) * spherical_norm(st.l, m);
                out.push(ShaderState {
                    n: st.n as f32,
                    l: st.l as f32,
                    m: m as f32,
                    f1: ((a + c) * lgcorr * norm) as f32,
                    f2: ((d - b) * lgcorr * norm) as f32,
                    f3: ((b + d) * lgcorr * norm) as f32,
                    f4: ((a - c) * lgcorr * norm) as f32,
                });
            }
        }
        out
    }

    /// Per-component shader states for the "show components" view: one entry
    /// per independent wavefunction component (mirrors drawComponentAtoms).
    pub fn component_states(&self) -> Vec<Vec<ShaderState>> {
        let mult = self.normmult;
        // reference: complex components for real single orbitals and
        // combinations of complex orbitals
        let complex = matches!(self.view_index, VIEW_REAL | VIEW_COMPLEX | VIEW_COMBO_COMP);
        let mut out: Vec<Vec<ShaderState>> = Vec::new();
        let mut seen: Vec<(i32, i32, i32)> = Vec::new();
        for st in self.states.iter() {
            if st.m == 0 {
                if st.mag() == 0.0 {
                    continue;
                }
                let norm = radial_norm(st.n, st.l) * spherical_norm(st.l, 0);
                out.push(vec![ShaderState {
                    n: st.n as f32,
                    l: st.l as f32,
                    m: 0.0,
                    f1: (st.re * mult * norm) as f32,
                    f2: 0.0,
                    f3: (st.im * mult * norm) as f32,
                    f4: 0.0,
                }]);
            } else {
                let m = st.m.abs();
                if seen.contains(&(st.n, st.l, m)) {
                    continue;
                }
                seen.push((st.n, st.l, m));
                let st = self.state(st.n, st.l, m);
                let neg = self.state(st.n, st.l, -m);
                let mphase = if m % 2 == 1 { -1.0 } else { 1.0 };
                let lgcorr = mphase;
                let norm = radial_norm(st.n, st.l) * spherical_norm(st.l, m);
                let a = st.re * mult * mphase;
                let b = st.im * mult * mphase;
                let c = neg.re * mult;
                let d = neg.im * mult;
                if complex {
                    if st.mag() > 0.0 {
                        out.push(vec![ShaderState {
                            n: st.n as f32,
                            l: st.l as f32,
                            m: m as f32,
                            f1: (a * lgcorr * norm) as f32,
                            f2: (-b * lgcorr * norm) as f32,
                            f3: (b * lgcorr * norm) as f32,
                            f4: (a * lgcorr * norm) as f32,
                        }]);
                    }
                    if neg.mag() > 0.0 {
                        out.push(vec![ShaderState {
                            n: st.n as f32,
                            l: st.l as f32,
                            m: m as f32,
                            f1: (c * norm) as f32,
                            f2: (d * norm) as f32,
                            f3: (d * norm) as f32,
                            f4: (-c * norm) as f32,
                        }]);
                    }
                } else {
                    let ca = st.re * mphase + neg.re;
                    let cb = st.im * mphase + neg.im;
                    if ca.abs() > 1e-8 || cb.abs() > 1e-8 {
                        out.push(vec![ShaderState {
                            n: st.n as f32,
                            l: st.l as f32,
                            m: m as f32,
                            f1: (ca * mult * norm) as f32,
                            f2: (cb * mult * norm) as f32,
                            f3: 0.0,
                            f4: 0.0,
                        }]);
                    }
                    let sa = -st.im * mphase + neg.im;
                    let sb = st.re * mphase - neg.re;
                    if sa.abs() > 1e-8 || sb.abs() > 1e-8 {
                        out.push(vec![ShaderState {
                            n: st.n as f32,
                            l: st.l as f32,
                            m: m as f32,
                            f1: 0.0,
                            f2: 0.0,
                            f3: (sa * mult * norm) as f32,
                            f4: (sb * mult * norm) as f32,
                        }]);
                    }
                }
            }
        }
        out
    }

    // ---------- per-frame update (mirrors updateAtomViewer) ----------
    pub fn update(&mut self, frame_ms: f64) {
        if self.stopped {
            self.last_time = 0.0;
        }
        let mut tadd = 0.0;
        if !self.stopped {
            if self.last_time != 0.0 {
                self.frame_inc = (frame_ms - self.last_time).max(1.0);
                tadd = 2.0 * (self.speed * 0.04 - 9.0).exp() * self.frame_inc;
            }
            self.last_time = frame_ms;
        }

        if self.always_norm {
            self.normalize();
        }

        // reference: positive mode adds the base energy to every state
        let base = if self.positive_energy {
            BASE_ENERGY
        } else {
            0.0
        };
        let mut norm = 0.0;
        for st in self.states.iter_mut() {
            if st.mag() < EPSILON {
                st.set(0.0, 0.0);
            }
            if tadd != 0.0 {
                st.rotate(-(st.elevel() + base) * tadd);
            }
            norm += st.mag_squared();
        }
        let normmult2 = if norm == 0.0 { 0.0 } else { 1.0 / norm };
        self.normmult = normmult2.sqrt();

        let skip_basis = if self.changing_derived_states {
            self.selected_phasor
                .and_then(|p| match self.phasors[p].state {
                    PhasorState::Derived { basis, .. } => Some(basis),
                    PhasorState::Basis(_) => None,
                })
        } else {
            None
        };
        for b in 0..self.bases.len() {
            if Some(b) != skip_basis && self.bases[b].active {
                self.convert_basis_to_derived(b);
            }
        }

        self.set_scale();
        self.compute_orbitals();
        self.set_brightness(normmult2);
        self.t += tadd;
    }

    // ---------- state manipulation ----------
    pub fn normalize(&mut self) {
        let norm: f64 = self.states.iter().map(|s| s.mag_squared()).sum();
        if norm == 0.0 {
            return;
        }
        let n = 1.0 / norm.sqrt();
        for s in self.states.iter_mut() {
            s.mult(n);
        }
    }

    pub fn maximize(&mut self) {
        let maxm = self.states.iter().map(|s| s.mag()).fold(0.0f64, f64::max);
        if maxm == 0.0 {
            return;
        }
        for s in self.states.iter_mut() {
            s.mult(1.0 / maxm);
        }
    }

    pub fn do_clear(&mut self) {
        for s in self.states.iter_mut() {
            s.set(0.0, 0.0);
        }
    }

    /// Force the n/l/m choosers into a valid state for the current view.
    /// Real orbitals take m = 0..2l (m selects a tesseral combination),
    /// complex orbitals take m = -l..l.
    pub fn clamp_choices(&mut self) {
        self.n_choice = self.n_choice.clamp(1, 16);
        self.l_choice = self.l_choice.clamp(0, self.n_choice - 1);
        let l = self.l_choice;
        self.m_choice = if self.view_index == VIEW_COMPLEX {
            self.m_choice.clamp(-l, l)
        } else {
            self.m_choice.clamp(0, 2 * l)
        };
    }

    /// Single-orbital amplitude setup from n/l/m choosers (orbitalChanged).
    pub fn orbital_changed(&mut self) {
        if self.view_index > VIEW_COMPLEX {
            return;
        }
        self.clamp_choices();
        self.do_clear();
        if self.view_index == VIEW_REAL {
            let m = self.m_choice;
            if m == 0 {
                self.state_mut(self.n_choice, self.l_choice, 0)
                    .set(1.0, 0.0);
            } else if self.l_choice == 3 && self.cubic {
                for i in 0..7 {
                    let ar = (m * 14 + i * 2) as usize;
                    self.state_mut(self.n_choice, 3, i - 3)
                        .set(L3_CUBIC_ARRAY[ar], L3_CUBIC_ARRAY[ar + 1]);
                }
            } else {
                let m0 = m - 1;
                let realm = m0 / 2 + 1; // Java int division
                let mphase = if realm % 2 == 0 { 1.0 } else { -1.0 };
                if m0 % 2 == 0 {
                    self.state_mut(self.n_choice, self.l_choice, realm)
                        .set(mphase * ROOT2INV, 0.0);
                    self.state_mut(self.n_choice, self.l_choice, -realm)
                        .set(ROOT2INV, 0.0);
                } else {
                    self.state_mut(self.n_choice, self.l_choice, realm)
                        .set(0.0, -mphase * ROOT2INV);
                    self.state_mut(self.n_choice, self.l_choice, -realm)
                        .set(0.0, ROOT2INV);
                }
            }
        } else {
            self.state_mut(self.n_choice, self.l_choice, self.m_choice)
                .set(1.0, 0.0);
        }
        self.manual_scale = false;
        self.selected_state = None;
        self.selected_phasor = None;
    }

    // ---------- pattern rotation ----------
    pub fn rotate_pattern_xy(&mut self, ang: f64, x_axis: bool) {
        let targets: Vec<usize> = (0..self.bases.len())
            .filter(|&b| self.bases[b].n != 0 && self.bases[b].x_axis == x_axis)
            .collect();
        for &b in targets.iter() {
            self.convert_basis_to_derived(b);
            for ds in self.bases[b].alt_states.iter_mut() {
                ds.rotate(ang * ds.m as f64);
            }
        }
        for s in self.states.iter_mut() {
            if s.l > 0 {
                s.set(0.0, 0.0);
            }
        }
        for &b in targets.iter() {
            self.convert_derived_to_basis(b, false);
        }
    }

    pub fn rotate_pattern_z(&mut self, ang: f64) {
        for s in self.states.iter_mut() {
            s.rotate(ang * s.m as f64);
        }
    }

    // ---------- phasor editing ----------
    pub fn phasor_state_mut(&mut self, pi: usize) -> Option<PhasorMut<'_>> {
        match self.phasors[pi].state {
            PhasorState::Basis(idx) => Some(PhasorMut::Basis(&mut self.states[idx])),
            PhasorState::Derived { basis, idx } => {
                Some(PhasorMut::Derived(&mut self.bases[basis].alt_states[idx]))
            }
        }
    }

    pub fn edit_mag(&mut self, x: f64, y: f64) {
        let Some(pi) = self.selected_phasor else {
            return;
        };
        let ph = self.phasors[pi].clone();
        let ss2 = ph.w / 2.0;
        let x0 = ph.x + ss2;
        let y0 = ph.y + ss2;
        let (x, y) = (x - x0, y - y0);
        let mag = (x * x + y * y).sqrt() / ss2;
        let pha = (-y).atan2(x);
        let (m, p) = if mag > 10.0 {
            (0.0, 0.0)
        } else {
            (mag.min(1.0), pha)
        };
        let derived = match self.phasors[pi].state {
            PhasorState::Derived { basis, .. } => Some(basis),
            PhasorState::Basis(_) => None,
        };
        match self.phasor_state_mut(pi) {
            Some(PhasorMut::Basis(s)) => s.set_mag_phase(m, p),
            Some(PhasorMut::Derived(s)) => s.set_mag_phase(m, p),
            None => return,
        }
        if let Some(basis) = derived {
            self.convert_derived_to_basis(basis, true);
            self.changing_derived_states = true;
        }
    }

    pub fn edit_mag_click(&mut self) {
        let Some(pi) = self.selected_phasor else {
            return;
        };
        let mag = match self.phasors[pi].state {
            PhasorState::Basis(idx) => self.states[idx].mag(),
            PhasorState::Derived { basis, idx } => self.bases[basis].alt_states[idx].mag(),
        };
        let derived = match self.phasors[pi].state {
            PhasorState::Derived { basis, .. } => Some(basis),
            PhasorState::Basis(_) => None,
        };
        let (re, im) = if mag < 0.5 { (1.0, 0.0) } else { (0.0, 0.0) };
        match self.phasor_state_mut(pi) {
            Some(PhasorMut::Basis(s)) => s.set(re, im),
            Some(PhasorMut::Derived(s)) => s.set(re, im),
            None => return,
        }
        if let Some(basis) = derived {
            self.convert_derived_to_basis(basis, true);
        }
    }

    pub fn enter_selected_state(&mut self) {
        let Some(pi) = self.selected_phasor else {
            return;
        };
        for s in self.states.iter_mut() {
            s.set(0.0, 0.0);
        }
        match self.phasors[pi].state {
            PhasorState::Basis(idx) => {
                self.states[idx].set(1.0, 0.0);
            }
            PhasorState::Derived { basis, idx } => {
                self.convert_basis_to_derived(basis);
                self.bases[basis].alt_states[idx].set(1.0, 0.0);
                self.convert_derived_to_basis(basis, true);
            }
        }
    }

    // ---------- phasor grid ----------
    pub fn rebuild_phasors(&mut self) {
        self.phasors.clear();
        self.phasor_rows.clear();
        for b in self.bases.iter_mut() {
            b.active = false;
        }
        if self.view_index <= VIEW_COMPLEX {
            return;
        }
        let sz = 40.0;
        let mut x = 0.0;
        let mut y = 0.0;
        let mut rows: Vec<(f64, String)> = Vec::new();

        macro_rules! put {
            ($px:expr, $py:expr, $state:expr) => {{
                let p = Phasor {
                    x: $px,
                    y: $py,
                    w: sz,
                    h: sz,
                    state: $state,
                    label: None,
                };
                self.phasors.push(p);
                if let PhasorState::Derived { basis, idx } = $state {
                    self.bases[basis].active = true;
                    let _ = idx;
                }
                $px + sz
            }};
        }

        match self.view_index {
            VIEW_COMBO_REAL => {
                let b = self.real_basis;
                let (mut n, mut l, mut m) = (1i32, 0i32, 0i32);
                for i in 0..30usize.min(self.bases[b].alt_states.len()) {
                    if rows.last().map(|r| r.0 != y).unwrap_or(true) {
                        rows.push((y, format!("n = {}", n)));
                    }
                    x = put!(x, y, PhasorState::Derived { basis: b, idx: i });
                    m += 1;
                    if m > l {
                        x += sz;
                        l += 1;
                        m = -l;
                        if l >= n {
                            x = 0.0;
                            y += sz;
                            n += 1;
                            l = 0;
                            m = 0;
                        }
                    }
                }
            }
            VIEW_COMBO_COMP => {
                let (mut n, mut l, mut m) = (1i32, 0i32, 0i32);
                for i in 0..30usize.min(self.states.len()) {
                    if rows.last().map(|r| r.0 != y).unwrap_or(true) {
                        rows.push((y, format!("n = {}", n)));
                    }
                    x = put!(x, y, PhasorState::Basis(i));
                    m += 1;
                    if m > l {
                        x += sz;
                        l += 1;
                        m = -l;
                        if l >= n {
                            x = 0.0;
                            y += sz;
                            n += 1;
                            l = 0;
                            m = 0;
                        }
                    }
                }
            }
            VIEW_COMBO_N2L1 | VIEW_COMBO_N3L1 | VIEW_COMBO_N4L1 => {
                let n = if self.view_index == VIEW_COMBO_N2L1 {
                    2
                } else if self.view_index == VIEW_COMBO_N3L1 {
                    3
                } else {
                    4
                };
                let (bx, by) = if self.view_index == VIEW_COMBO_N2L1 {
                    (self.n2l1x, self.n2l1y)
                } else if self.view_index == VIEW_COMBO_N3L1 {
                    (self.n3l1x, self.n3l1y)
                } else {
                    (self.n4l1x, self.n4l1y)
                };
                // Lz row
                let mut cx = x;
                for m in -1..=1 {
                    let idx = self.get_state_index(n, 1, m).unwrap();
                    cx = put!(cx, y, PhasorState::Basis(idx));
                }
                rows.push((y, "Lz".into()));
                y += sz;
                for (label, basis, offset) in [
                    ("Lx", bx, 0usize),
                    ("Ly", by, 0usize),
                    (
                        "Real (pz,px,py)",
                        self.real_basis,
                        if n == 2 { 2 } else { 6 },
                    ),
                ] {
                    let mut cx = x;
                    for i in 0..3usize {
                        cx = put!(
                            cx,
                            y,
                            PhasorState::Derived {
                                basis,
                                idx: offset + i
                            }
                        );
                    }
                    rows.push((y, label.into()));
                    y += sz;
                }
            }
            VIEW_COMBO_N3L2 | VIEW_COMBO_N4L2 => {
                let n = if self.view_index == VIEW_COMBO_N3L2 {
                    3
                } else {
                    4
                };
                let (bx, by) = if self.view_index == VIEW_COMBO_N3L2 {
                    (self.n3l2x, self.n3l2y)
                } else {
                    (self.n4l2x, self.n4l2y)
                };
                let mut cx = x;
                for m in -2..=2 {
                    let idx = self.get_state_index(n, 2, m).unwrap();
                    cx = put!(cx, y, PhasorState::Basis(idx));
                }
                rows.push((y, "Lz".into()));
                y += sz;
                for (label, basis, offset) in [
                    ("Lx", bx, 0usize),
                    ("Ly", by, 0usize),
                    ("Real", self.real_basis, if n == 3 { 9 } else { 18 }),
                ] {
                    let mut cx = x;
                    for i in 0..5usize {
                        cx = put!(
                            cx,
                            y,
                            PhasorState::Derived {
                                basis,
                                idx: offset + i
                            }
                        );
                    }
                    rows.push((y, label.into()));
                    y += sz;
                }
            }
            VIEW_COMBO_N4L3 => {
                let mut cx = x;
                for m in -3..=3 {
                    let idx = self.get_state_index(4, 3, m).unwrap();
                    cx = put!(cx, y, PhasorState::Basis(idx));
                }
                rows.push((y, "Lz".into()));
                y += sz;
                for (label, basis, offset) in [
                    ("Lx", self.n4l3x, 0usize),
                    ("Ly", self.n4l3y, 0usize),
                    ("Real (General)", self.real_basis, 23),
                    ("Real (Cubic)", self.n4l3_cubic, 0),
                ] {
                    let mut cx = x;
                    for i in 0..7usize {
                        cx = put!(
                            cx,
                            y,
                            PhasorState::Derived {
                                basis,
                                idx: offset + i
                            }
                        );
                    }
                    rows.push((y, label.into()));
                    y += sz;
                }
            }
            VIEW_COMBO_HYBRID => {
                for (basis, label) in [
                    (self.sp_hybrid, "sp"),
                    (self.sp2_hybrid, "sp2"),
                    (self.sp3_hybrid, "sp3"),
                ] {
                    let mut cx = x;
                    for i in 0..4usize {
                        cx = put!(cx, y, PhasorState::Derived { basis, idx: i });
                    }
                    rows.push((y, label.into()));
                    y += sz;
                }
                let mut cx = x;
                let idx = self.get_state_index(2, 0, 0).unwrap();
                cx = put!(cx, y, PhasorState::Basis(idx));
                for m in -1..=1 {
                    let idx = self.get_state_index(2, 1, m).unwrap();
                    cx = put!(cx, y, PhasorState::Basis(idx));
                }
                rows.push((y, "Lz".into()));
                y += sz;
                let mut cx = x;
                for i in 0..4usize {
                    cx = put!(
                        cx,
                        y,
                        PhasorState::Derived {
                            basis: self.real_basis,
                            idx: 1 + i
                        }
                    );
                }
                rows.push((y, "Real (s,pz,px,py)".into()));
            }
            _ => {}
        }
        self.phasor_rows = rows;
    }
}

pub enum PhasorMut<'a> {
    Basis(&'a mut BasisState),
    Derived(&'a mut DerivedState),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orbital_choices_are_clamped() {
        let mut m = Model::new();
        m.n_choice = 2;
        m.l_choice = 5;
        m.m_choice = 9;
        m.orbital_changed();
        assert_eq!((m.n_choice, m.l_choice, m.m_choice), (2, 1, 2));

        m.view_index = VIEW_COMPLEX;
        m.l_choice = 1;
        m.m_choice = -9;
        m.orbital_changed();
        assert_eq!((-1, 1), (m.m_choice, m.l_choice));

        m.n_choice = 0;
        m.orbital_changed();
        assert_eq!((m.n_choice, m.l_choice), (1, 0));
    }
}

#[cfg(test)]
mod probe_tests {
    use super::*;

    #[test]
    fn complex_m_negative_has_shader_states() {
        let mut m = Model::new();
        m.view_index = VIEW_COMPLEX;
        m.n_choice = 4;
        m.l_choice = 3;
        m.m_choice = -3;
        m.orbital_changed();
        println!(
            "shader={} comps={}",
            m.shader_states().len(),
            m.component_states().len()
        );
        assert!(
            !m.shader_states().is_empty(),
            "negative-m complex orbital renders nothing"
        );
    }
}

#[cfg(test)]
mod phasor_click_tests {
    use super::*;

    #[test]
    fn click_clears_a_set_vector() {
        let mut m = Model::new();
        m.view_index = VIEW_COMBO_REAL;
        m.rebuild_phasors();
        m.selected_phasor = Some(0);
        let p = m.phasors[0].clone();
        // place the pointer near the rim to set a magnitude
        m.edit_mag(p.x + p.w * 0.9, p.y + p.h * 0.5);
        let set = match m.phasors[0].state {
            PhasorState::Basis(i) => m.states[i].mag(),
            PhasorState::Derived { basis, idx } => m.bases[basis].alt_states[idx].mag(),
        };
        assert!(set > 0.5, "drag should set a vector");
        m.edit_mag_click();
        let after = match m.phasors[0].state {
            PhasorState::Basis(i) => m.states[i].mag(),
            PhasorState::Derived { basis, idx } => m.bases[basis].alt_states[idx].mag(),
        };
        assert!(after < 1e-6, "plain click should clear it");
    }
}

#[cfg(test)]
mod component_tests {
    use super::*;

    /// A single complex component must be an eigenstate of Lz: |psi|^2 is
    /// independent of the azimuthal angle (no stripes).
    #[test]
    fn complex_component_has_no_azimuthal_modulation() {
        let mut m = Model::new();
        m.view_index = VIEW_COMPLEX;
        m.n_choice = 4;
        m.l_choice = 3;
        m.m_choice = -3;
        m.orbital_changed();
        let comps = m.component_states();
        assert_eq!(comps.len(), 1, "a single eigenstate is one component");
        let s = &comps[0][0];
        let (m_abs, f1, f2, f3, f4) = (s.m, s.f1, s.f2, s.f3, s.f4);
        let mut mags = Vec::new();
        for i in 0..16 {
            let ph = i as f32 * std::f32::consts::TAU / 16.0;
            let (c, sn) = (ph.cos(), ph.sin());
            let re = f1 * (m_abs * ph).cos() + f2 * (m_abs * ph).sin();
            let im = f3 * (m_abs * ph).cos() + f4 * (m_abs * ph).sin();
            let _ = (c, sn);
            mags.push(re * re + im * im);
        }
        let max = mags.iter().cloned().fold(0.0f32, f32::max);
        let min = mags.iter().cloned().fold(f32::MAX, f32::min);
        assert!(
            max - min < 1e-6 * max.max(1e-12),
            "|psi|^2 must not depend on phi: {mags:?}"
        );
    }
}
