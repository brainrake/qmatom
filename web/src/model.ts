// State model, alternate bases, phasors, calibration and view modes.
// Every value here mirrors AtomViewer.java; constants share names/values
// with the original so the port stays auditable.

import {
  root2inv, l1xArray, l1yArray, l2xArray, l2yArray, l3xArray, l3yArray,
  l3CubicArray, spHybridArray, sp2HybridArray, sp3HybridArray,
  spHybridText, sp2HybridText, sp3HybridText,
  l1RealText, l2RealText, l3RealText, l3CubicRealText,
} from "./coeff.ts";
import { brightnessCache, getBoundRadius, getScaleRadius } from "./wavefn.ts";
import { radialNorm, sphericalNorm } from "./wavefn.ts";

export const PI = Math.PI;
const EPSILON = 0.01;
const BASE_ENERGY = 0.55;

export const MODE_ANGLE = 0, MODE_ROTATE_X = 1, MODE_ROTATE_Y = 2,
  MODE_ROTATE_Z = 3, MODE_SLICE = 5;
export const SLICE_NONE = 0, SLICE_X = 1, SLICE_Y = 2, SLICE_Z = 3;
export const VIEW_REAL = 0, VIEW_COMPLEX = 1, VIEW_COMBO_REAL = 2,
  VIEW_COMBO_COMP = 3, VIEW_COMBO_N2L1 = 4, VIEW_COMBO_N3L1 = 5,
  VIEW_COMBO_N3L2 = 6, VIEW_COMBO_N4L1 = 7, VIEW_COMBO_N4L2 = 8,
  VIEW_COMBO_N4L3 = 9, VIEW_COMBO_HYBRID = 10;
export const VIEW_NAMES = [
  "Real Orbitals (chem.)", "Complex Orbitals (phys.)",
  "Real Combinations (n=1-4)", "Complex Combos (n=1-4)",
  "Multiple Bases (n=2,l=1)", "Multiple Bases (n=3,l=1)",
  "Multiple Bases (n=3,l=2)", "Multiple Bases (n=4,l=1)",
  "Multiple Bases (n=4,l=2)", "Multiple Bases (n=4,l=3)",
  "Hybrid Bases",
];

export interface C { re: number; im: number }

export class BasisState implements C {
  n = 0; l = 0; m = 0;
  re = 0; im = 0;
  get mag(): number { return Math.hypot(this.re, this.im); }
    magSquared(): number { return this.re * this.re + this.im * this.im; }
    elevel(): number { return -1 / (2 * this.n * this.n); }
  convertBasisToDerived() {}
  convertDerivedToBasis() {}
  setBasisActive() {}
  set(r: number, i: number = 0) { this.re = r; this.im = i; }
  mult(s: number) { this.re *= s; this.im *= s; }
  rotate(a: number) { // multiply by e^{+ia}
    if (this.re === 0 && this.im === 0) return;
    const mag = this.mag, ph = Math.atan2(this.im, this.re) + a;
    this.re = mag * Math.cos(ph); this.im = mag * Math.sin(ph);
  }
  setMagPhase(m: number, ph: number) {
    this.re = m * Math.cos(ph); this.im = m * Math.sin(ph);
  }
}

export class DerivedState implements C {
  re = 0; im = 0;
  bstates: BasisState[] = [];
  coefs: C[] = [];
  m = 0;
  text = "";
  constructor(public basis: AlternateBasis) {}
  get mag(): number { return Math.hypot(this.re, this.im); }
    magSquared(): number { return this.re * this.re + this.im * this.im; }
  set(r: number, i: number = 0) { this.re = r; this.im = i; }
  mult(s: number) { this.re *= s; this.im *= s; }
  setMagPhase(m: number, ph: number) {
    this.re = m * Math.cos(ph); this.im = m * Math.sin(ph);
  }
  rotate(a: number) {
    if (this.re === 0 && this.im === 0) return;
    const mag = this.mag, ph = Math.atan2(this.im, this.re) + a;
    this.re = mag * Math.cos(ph); this.im = mag * Math.sin(ph);
  }
  convertBasisToDerived() { this.basis.convertBasisToDerived(); }
  convertDerivedToBasis() { this.basis.convertDerivedToBasis(); }
  setBasisActive() { this.basis.active = true; }
}

export class AlternateBasis {
  altStates: DerivedState[] = [];
  active = false;
  n = 0; l = 0;
  xAxis = false;

  // Java: states += conj(coef) * derived, then clamp max|mag| to 1.
  convertDerivedToBasis(clear = true) {
    const states = Model.M.states;
    if (clear) for (const s of states) s.set(0);
    for (const ds of this.altStates)
      for (let j = 0; j < ds.bstates.length; j++) {
        const c = ds.coefs[j];
        const bs = ds.bstates[j];
        // conj(c) * ds  =  (c.re - i c.im)(ds.re + i ds.im)
        bs.re += c.re * ds.re + c.im * ds.im;
        bs.im += c.re * ds.im - c.im * ds.re;
      }
    let maxm = 0;
    for (const s of states) if (s.mag > maxm) maxm = s.mag;
    if (maxm > 1) {
      const mult = 1 / maxm;
      for (const s of states) s.mult(mult);
    }
  }

  // Java: derived = sum coef * state  (no conjugation), clamp to 1.
  convertBasisToDerived() {
    let maxm = 0;
    for (const ds of this.altStates) {
      let cre = 0, cim = 0;
      for (let j = 0; j < ds.bstates.length; j++) {
        const c = ds.coefs[j];
        const bs = ds.bstates[j];
        cre += c.re * bs.re - c.im * bs.im;
        cim += c.re * bs.im + c.im * bs.re;
      }
      if (Math.hypot(cre, cim) < EPSILON) ds.set(0);
      else ds.set(cre, cim);
      if (ds.mag > maxm) maxm = ds.mag;
    }
    if (maxm > 1) {
      const mult = 1 / maxm;
      for (const ds of this.altStates) ds.mult(mult);
    }
  }
}

export class Phasor {
  constructor(
    public x: number, public y: number, public w: number, public h: number,
  ) {}
  state: BasisState | DerivedState | null = null;
  basis: AlternateBasis | null = null;
  inside(px: number, py: number) {
    return px >= this.x && px <= this.x + this.w && py >= this.y && py <= this.y + this.h;
  }
}

export class PhasorRow {
  constructor(public y: number, public label: string) {}
}

export class Orbital {
  constructor(public n: number, public l: number, public m: number) {}
  brightnessCache = 0;
}

export class Model {
  static M: Model;
  states: BasisState[] = [];
  getState(n: number, l: number, m: number): BasisState {
    const preN = n - 1;
    const preNAdd = (preN * (preN + 1) * (2 * preN + 1)) / 6;
    return this.states[preNAdd + l * l + l + m];
  }
  basisList: AlternateBasis[] = [];
  realBasis = new AlternateBasis();
  n2l1xBasis = new AlternateBasis(); n2l1yBasis = new AlternateBasis();
  n3l1xBasis = new AlternateBasis(); n3l1yBasis = new AlternateBasis();
  n3l2xBasis = new AlternateBasis(); n3l2yBasis = new AlternateBasis();
  n4l1xBasis = new AlternateBasis(); n4l1yBasis = new AlternateBasis();
  n4l2xBasis = new AlternateBasis(); n4l2yBasis = new AlternateBasis();
  n4l3xBasis = new AlternateBasis(); n4l3yBasis = new AlternateBasis();
  n4l3CubicBasis = new AlternateBasis();
  spHybridBasis = new AlternateBasis();
  sp2HybridBasis = new AlternateBasis();
  sp3HybridBasis = new AlternateBasis();

  phasors: Phasor[] = [];
  phasorRows: PhasorRow[] = [];

  // view choices
  viewIndex = VIEW_REAL;
  nChoice = 4; lChoice = 3; mChoice = 0;
  cubic = false;
  mouseMode = MODE_ANGLE;
  sliceSel = SLICE_NONE;
  sliceVal = 0.44;
  color = true;
  stopped = false;
  alwaysNorm = false;
  axesView = true;
  dimensions = false;
  autoZoom = true;
  animatedZoom = true;
  samples = 15;
  showEnergy = true; showL = false; showL2 = false; showRadial = false;
  speed = 40; brightnessBar = 240; resolution = 100; scaleBar = 75;
  manualScale = false;

  t = 0;
  lastTime = 0;
  frameInc = 16;
  bestBrightness = 0;
  userBrightMult = 1;
  colorMult = 1;
  normmult = 1;
  changingDerivedStates = false;
  selectedPhasor: Phasor | null = null;
  selectedState: BasisState | DerivedState | null = null;
  scaleDirty = true;
  orbitals: Orbital[] = [];
  lastViewW = 640;
  lastViewH = 480;

  constructor() {
    Model.M = this;
    this.setupStates();
    this.rebuildPhasors();
  }

  // ---------- state registry and bases ----------
  setupStates() {
    const maxn = 16;
    const count = (maxn * (maxn + 1) * (2 * maxn + 1)) / 6;
    let n = 1, l = 0, m = 0;
    for (let i = 0; i < count; i++) {
      const bs = new BasisState();
      bs.n = n; bs.l = l; bs.m = m;
      this.states.push(bs);
      if (m < l) m++;
      else {
        l++;
        if (l < n) m = -l;
        else { n++; l = m = 0; }
      }
    }
    this.setupRealBasis();
    this.setupLBasis(this.n2l1xBasis, 2, 1, true, l1xArray);
    this.setupLBasis(this.n2l1yBasis, 2, 1, false, l1yArray);
    this.setupLBasis(this.n3l1xBasis, 3, 1, true, l1xArray);
    this.setupLBasis(this.n3l1yBasis, 3, 1, false, l1yArray);
    this.setupLBasis(this.n3l2xBasis, 3, 2, true, l2xArray);
    this.setupLBasis(this.n3l2yBasis, 3, 2, false, l2yArray);
    this.setupLBasis(this.n4l1xBasis, 4, 1, true, l1xArray);
    this.setupLBasis(this.n4l1yBasis, 4, 1, false, l1yArray);
    this.setupLBasis(this.n4l2xBasis, 4, 2, true, l2xArray);
    this.setupLBasis(this.n4l2yBasis, 4, 2, false, l2yArray);
    this.setupLBasis(this.n4l3xBasis, 4, 3, true, l3xArray);
    this.setupLBasis(this.n4l3yBasis, 4, 3, false, l3yArray);
    this.setupLBasis(this.n4l3CubicBasis, 4, 3, false, l3CubicArray);
    this.n4l3CubicBasis.n = 0; // excluded from L-charts and axis rotation
    this.setupHybrid(this.spHybridBasis, spHybridArray, spHybridText);
    this.setupHybrid(this.sp2HybridBasis, sp2HybridArray, sp2HybridText);
    this.setupHybrid(this.sp3HybridBasis, sp3HybridArray, sp3HybridText);
  }

  setupRealBasis() {
    const b = this.realBasis;
    this.basisList.push(b);
    const ct = (4 * 5 * 9) / 6; // n=1..4 states
    let n = 1, l = 0, m = 0;
    for (let i = 0; i < ct; i++) {
      const ds = new DerivedState(b);
      if (m === 0) {
        ds.bstates = [this.getState(n, l, 0)];
        ds.coefs = [{ re: 1, im: 0 }];
      } else {
        const m0 = m - 1;
        const realm = Math.floor(m0 / 2) + 1; // Java int division
        ds.bstates = [this.getState(n, l, realm), this.getState(n, l, -realm)];
        const mphase = Math.pow(-1, realm);
        if ((m0 & 1) === 0)
          ds.coefs = [{ re: mphase * root2inv, im: 0 }, { re: root2inv, im: 0 }];
        else
          ds.coefs = [{ re: 0, im: mphase * root2inv }, { re: 0, im: -root2inv }];
      }
      switch (l) {
        case 0: ds.text = n + "s"; break;
        case 1: ds.text = n + l1RealText[m]; break;
        case 2: ds.text = n + l2RealText[m]; break;
        case 3: ds.text = n + l3RealText[m]; break;
      }
      b.altStates.push(ds);
      if (m < l * 2) m++;
      else { l++; if (l < n) m = 0; else { n++; l = m = 0; } }
    }
  }

  setupLBasis(b: AlternateBasis, n: number, l: number, xAxis: boolean, arr: number[]) {
    this.basisList.push(b);
    b.n = n; b.l = l; b.xAxis = xAxis;
    const sct = l * 2 + 1;
    for (let i = 0; i < sct; i++) {
      const ds = new DerivedState(b);
      ds.m = i - l;
      for (let j = 0; j < sct; j++) {
        ds.bstates.push(this.getState(n, l, j - l));
        ds.coefs.push({ re: 0, im: 0 });
      }
      ds.text = (arr === l3CubicArray)
        ? "4" + l3CubicRealText[i]
        : "n = " + n + ", l = " + l + ", " + (xAxis ? "mx" : "my") + " = " + ds.m;
      b.altStates.push(ds);
    }
    let ap = 0;
    for (let i = 0; i < sct; i++)
      for (let j = 0; j < sct; j++) {
        b.altStates[i].coefs[j] = { re: arr[ap], im: arr[ap + 1] };
        ap += 2;
      }
  }

  setupHybrid(b: AlternateBasis, arr: number[], names: string[]) {
    this.basisList.push(b);
    const sct = 4;
    for (let i = 0; i < sct; i++) {
      const ds = new DerivedState(b);
      ds.text = names[i];
      ds.bstates.push(this.getState(2, 0, 0));
      ds.coefs.push({ re: 0, im: 0 });
      for (let j = 0; j < 3; j++) {
        ds.bstates.push(this.getState(2, 1, j - 1));
        ds.coefs.push({ re: 0, im: 0 });
      }
      b.altStates.push(ds);
    }
    let ap = 0;
    for (let i = 0; i < sct; i++)
      for (let j = 0; j < sct; j++) {
        b.altStates[i].coefs[j] = { re: arr[ap], im: arr[ap + 1] };
        ap += 2;
      }
  }

  // ---------- orbitals & calibration ----------
  // One Orbital per active +m or 0 state (Java createOrbitals).
  computeOrbitals() {
    const out: Orbital[] = [];
    for (const st of this.states) {
      if (st.m === 0) {
        if (st.mag !== 0) out.push(new Orbital(st.n, st.l, 0));
      } else if (st.m > 0) {
        if (st.mag !== 0 || this.getState(st.n, st.l, -st.m).mag !== 0)
          out.push(new Orbital(st.n, st.l, st.m));
      }
    }
    return out;
  }

  get dataSize(): number { return this.resolution * 4; }
  get d(): number { return this.scaleBar / this.dataSize; }

  setBrightness(normmult2: number) {
    const d = this.d, ds = this.dataSize;
    let minavg = 1e30;
    let totn = 0;
    let avg = 0;
    const cache: Record<string, number> = {};
    for (const orb of this.orbitals) {
      const key = orb.n + "," + orb.l;
      if (!(key in cache)) cache[key] = brightnessCache(orb.n, orb.l, d, ds);
      const as = cache[key];
      orb.brightnessCache = as;
      if (as < minavg) minavg = as;
      const st = this.getState(orb.n, orb.l, orb.m);
      let n = st.magSquared() * normmult2;
      if (orb.m !== 0)
        n += this.getState(orb.n, orb.l, -orb.m).magSquared() * normmult2;
      totn += n;
      avg += n * as;
    }
    this.bestBrightness = 113.9 / (Math.sqrt(minavg) * totn);
    const mult = this.bestBrightness * this.userBrightMult;
    const bvalue = Math.floor(Math.log(mult) * 100);
    this.brightnessBar = Math.max(1, Math.min(4000, bvalue));
    this.userBrightMult = mult / this.bestBrightness;
    this.colorMult = Math.exp(this.brightnessBar / 100);
  }

  setScale() {
    if (this.manualScale || !this.autoZoom) return;
    let outer = 0;
    for (const orb of this.orbitals) {
      const r = getScaleRadius(orb.n, orb.l);
      if (r > outer) outer = r;
    }
    const scaleValue = Math.floor(outer * 3.15);
    let diff = scaleValue - this.scaleBar;
    if (diff !== 0) {
      if (diff < -5 || diff > 5) {
        diff = diff / 3;
        if (diff < -50) diff = -50;
        if (diff > 50) diff = 50;
      }
      if (!this.animatedZoom) diff = scaleValue - this.scaleBar;
      let nv = this.scaleBar + Math.trunc(diff);
      if (diff > 0 && nv > scaleValue) nv = scaleValue;
      if (diff < 0 && nv < scaleValue) nv = scaleValue;
      if (nv !== this.scaleBar) {
        this.scaleBar = nv;
        this.scaleDirty = true;
      }
    }
  }

  boundRadius() {
    let outer = 0;
    const d = this.d, ds = this.dataSize;
    for (const orb of this.orbitals)
      outer = Math.max(outer, getBoundRadius(orb.n, orb.l, d, ds, this.colorMult));
    return outer;
  }

  // Per-frame render state for the GPU raycaster, mirroring setupFrame +
  // PairedOrbital/SOrbital/MZeroOrbital: (n, l, mpos, f1..f4) with norms
  // and the (-1)^m Condon-Shortley sign folded in.
  shaderStates(): { n: number; l: number; m: number; f1: number; f2: number; f3: number; f4: number }[] {
    const out: { n: number; l: number; m: number; f1: number; f2: number; f3: number; f4: number }[] = [];
    const mult = this.normmult;
    for (const st of this.states) {
      if (st.m === 0) {
        if (st.mag === 0) continue;
        const norm = radialNorm(st.n, st.l) * sphericalNorm(st.l, 0);
        out.push({ n: st.n, l: st.l, m: 0, f1: st.re * mult * norm, f2: 0, f3: st.im * mult * norm, f4: 0 });
      } else if (st.m > 0) {
        const neg = this.getState(st.n, st.l, -st.m);
        if (st.mag === 0 && neg.mag === 0) continue;
        const m = st.m;
        const mphase = (m % 2 === 1) ? -1 : 1; // (-1)^m
        const lgcorr = mphase; // CS sign on angular part
        const a = st.re * mult * mphase;
        const b = st.im * mult * mphase;
        const c = neg.re * mult;
        const d0 = neg.im * mult;
        const norm = radialNorm(st.n, st.l) * sphericalNorm(st.l, m);
        out.push({
          n: st.n, l: st.l, m,
          f1: (a + c) * lgcorr * norm,
          f2: (d0 - b) * lgcorr * norm,
          f3: (b + d0) * lgcorr * norm,
          f4: (a - c) * lgcorr * norm,
        });
      }
    }
    return out;
  }

  // ---------- per-frame update (mirrors updateAtomViewer) ----------
  update(frameMs: number) {
    if (this.stopped) { this.lastTime = 0; }
    let tadd = 0;
    if (!this.stopped) {
      if (this.lastTime !== 0) {
        this.frameInc = Math.max(1, frameMs - this.lastTime);
        tadd = Math.exp(this.speed * 0.04 - 9) * this.frameInc;
      }
      this.lastTime = frameMs;
    }

    if (this.alwaysNorm) this.normalize();

    let norm = 0;
    for (const st of this.states) {
      if (st.mag < EPSILON) st.set(0);
      if (tadd !== 0) st.rotate(-(st.elevel() + BASE_ENERGY) * tadd);
      norm += st.magSquared();
    }
    const normmult2 = norm === 0 ? 0 : 1 / norm;
    this.normmult = Math.sqrt(normmult2);

    const skipBasis = this.changingDerivedStates && this.selectedPhasor?.basis
      ? this.selectedPhasor.basis
      : null;
    for (const b of this.basisList)
      if (b !== skipBasis && b.active) b.convertBasisToDerived();

    this.setScale();
    this.orbitals = this.computeOrbitals();
    this.setBrightness(normmult2);
    this.t += tadd;
  }

  // ---------- state manipulation ----------
  normalize() {
    let norm = 0;
    for (const s of this.states) norm += s.magSquared();
    if (norm === 0) return;
    const n = 1 / Math.sqrt(norm);
    for (const s of this.states) s.mult(n);
  }

  maximize() {
    let maxm = 0;
    for (const s of this.states) if (s.mag > maxm) maxm = s.mag;
    if (maxm === 0) return;
    for (const s of this.states) s.mult(1 / maxm);
  }

  doClear() {
    for (const s of this.states) s.set(0);
  }

  // Single-orbital amp setup from n/l/m choosers (Java orbitalChanged).
  orbitalChanged() {
    if (this.viewIndex > VIEW_COMPLEX) return;
    this.doClear();
    if (this.viewIndex === VIEW_REAL) {
      const m = this.mChoice;
      if (m === 0) {
        this.getState(this.nChoice, this.lChoice, 0).set(1);
      } else if (this.lChoice === 3 && this.cubic) {
        for (let i = 0; i < 7; i++) {
          const ar = m * 14 + i * 2;
          this.getState(this.nChoice, 3, i - 3)
            .set(l3CubicArray[ar], l3CubicArray[ar + 1]);
        }
      } else {
        const m0 = m - 1;
        const realm = Math.floor(m0 / 2) + 1; // Java int division
        const mphase = Math.pow(-1, realm);
        if ((m0 & 1) === 0) {
          this.getState(this.nChoice, this.lChoice, realm).set(mphase * root2inv);
          this.getState(this.nChoice, this.lChoice, -realm).set(root2inv);
        } else {
          this.getState(this.nChoice, this.lChoice, realm).set(0, -mphase * root2inv);
          this.getState(this.nChoice, this.lChoice, -realm).set(0, root2inv);
        }
      }
    } else {
      this.getState(this.nChoice, this.lChoice, this.mChoice).set(1);
    }
    this.manualScale = false;
    this.selectedState = null;
    this.selectedPhasor = null;
  }

  // ---------- pattern rotation (mouse = rotate X/Y/Z) ----------
  rotatePatternXY(ang: number, xAxis: boolean) {
    for (const b of this.basisList) {
      if (b.n === 0 || b.xAxis !== xAxis) continue;
      b.convertBasisToDerived();
      for (const ds of b.altStates) ds.rotate(ang * ds.m);
    }
    for (const s of this.states) if (s.l > 0) s.set(0);
    for (const b of this.basisList) {
      if (b.n === 0 || b.xAxis !== xAxis) continue;
      b.convertDerivedToBasis();
    }
  }

  rotatePatternZ(ang: number) {
    for (const s of this.states) s.rotate(ang * s.m);
  }

  // ---------- phasor editing ----------
  editMag(x: number, y: number) {
    const ph = this.selectedPhasor;
    if (ph === null || ph.state === null) return;
    const ss2 = ph.w / 2;
    const x0 = ph.x + ss2;
    const y0 = ph.y + ss2;
    x -= x0; y -= y0;
    const mag = Math.hypot(x, y) / ss2;
    const pha = Math.atan2(-y, x);
    if (mag > 10) ph.state.set(0);
    else ph.state.setMagPhase(Math.min(1, mag), pha);
    if (ph.state instanceof DerivedState) {
      ph.state.convertDerivedToBasis();
      this.changingDerivedStates = true;
    }
  }

  editMagClick() {
    const ph = this.selectedPhasor;
    if (ph === null || ph.state === null) return;
    if (ph.state.mag < 0.5) ph.state.set(1);
    else ph.state.set(0);
    if (ph.state instanceof DerivedState) ph.state.convertDerivedToBasis();
  }

  enterSelectedState() {
    const ph = this.selectedPhasor;
    if (ph === null || ph.state === null) return;
    for (const s of this.states) s.set(0);
    ph.state.convertBasisToDerived();
    ph.state.set(1);
    ph.state.convertDerivedToBasis();
  }

  // ---------- phasor grid ----------
  rebuildPhasors() {
    this.phasors = [];
    this.phasorRows = [];
    for (const b of this.basisList) b.active = false;
    if (this.viewIndex <= VIEW_COMPLEX) return;
    const ph: Phasor[] = [];
    const rows: PhasorRow[] = [];
    const sz = 40;
    let x = 0, y = 0;
    const put = (
      px: number, py: number,
      s: BasisState | DerivedState, b: AlternateBasis | null,
    ): number => {
      const p = new Phasor(px, py, sz, sz);
      p.state = s; p.basis = b;
      ph.push(p);
      if (s instanceof DerivedState) s.setBasisActive();
      return px + sz;
    };
    const rowBasis = (count: number, offset: number, b: AlternateBasis, label: string) => {
      let cx = x;
      for (let i = 0; i < count; i++) cx = put(cx, y, b.altStates[offset + i], b);
      rows.push(new PhasorRow(y, label));
      y += sz;
    };
    const rowLz = (n: number, l: number, label: string) => {
      let cx = x;
      for (let m = -l; m <= l; m++) cx = put(cx, y, this.getState(n, l, m), null);
      rows.push(new PhasorRow(y, label));
      y += sz;
    };
    switch (this.viewIndex) {
      case VIEW_COMBO_REAL: {
        const b = this.realBasis;
        let n = 1, l = 0, m = 0;
        for (let i = 0; i < 30 && i < b.altStates.length; i++) {
          if (rows.length === 0 || rows[rows.length - 1].y !== y)
            rows.push(new PhasorRow(y, "n = " + n));
          x = put(x, y, b.altStates[i], b);
          if (++m > l) {
            x += sz; l++; m = -l;
            if (l >= n) { x = 0; y += sz; n++; l = m = 0; }
          }
        }
        break;
      }
      case VIEW_COMBO_COMP: {
        let n = 1, l = 0, m = 0;
        for (let i = 0; i < 30; i++) {
          if (rows.length === 0 || rows[rows.length - 1].y !== y)
            rows.push(new PhasorRow(y, "n = " + n));
          x = put(x, y, this.states[i], null);
          if (++m > l) {
            x += sz; l++; m = -l;
            if (l >= n) { x = 0; y += sz; n++; l = m = 0; }
          }
        }
        break;
      }
      case VIEW_COMBO_N2L1: case VIEW_COMBO_N3L1: case VIEW_COMBO_N4L1: {
        const n = this.viewIndex === VIEW_COMBO_N2L1 ? 2
          : this.viewIndex === VIEW_COMBO_N3L1 ? 3 : 4;
        const bx = this.viewIndex === VIEW_COMBO_N2L1 ? this.n2l1xBasis
          : this.viewIndex === VIEW_COMBO_N3L1 ? this.n3l1xBasis : this.n4l1xBasis;
        const by = this.viewIndex === VIEW_COMBO_N2L1 ? this.n2l1yBasis
          : this.viewIndex === VIEW_COMBO_N3L1 ? this.n3l1yBasis : this.n4l1yBasis;
        rowLz(n, 1, "Lz");
        rowBasis(3, 0, bx, "Lx");
        rowBasis(3, 0, by, "Ly");
        rowBasis(3, n === 2 ? 2 : 6, this.realBasis, "Real (pz,px,py)");
        break;
      }
      case VIEW_COMBO_N3L2: case VIEW_COMBO_N4L2: {
        const n = this.viewIndex === VIEW_COMBO_N3L2 ? 3 : 4;
        const bx = this.viewIndex === VIEW_COMBO_N3L2 ? this.n3l2xBasis : this.n4l2xBasis;
        const by = this.viewIndex === VIEW_COMBO_N3L2 ? this.n3l2yBasis : this.n4l2yBasis;
        rowLz(n, 2, "Lz");
        rowBasis(5, 0, bx, "Lx");
        rowBasis(5, 0, by, "Ly");
        rowBasis(5, n === 3 ? 9 : 18, this.realBasis, "Real");
        break;
      }
      case VIEW_COMBO_N4L3: {
        rowLz(4, 3, "Lz");
        rowBasis(7, 0, this.n4l3xBasis, "Lx");
        rowBasis(7, 0, this.n4l3yBasis, "Ly");
        rowBasis(7, 23, this.realBasis, "Real (General)");
        rowBasis(7, 0, this.n4l3CubicBasis, "Real (Cubic)");
        break;
      }
      case VIEW_COMBO_HYBRID: {
        rowBasis(4, 0, this.spHybridBasis, "sp");
        rowBasis(4, 0, this.sp2HybridBasis, "sp2");
        rowBasis(4, 0, this.sp3HybridBasis, "sp3");
        let cx = x;
        cx = put(cx, y, this.getState(2, 0, 0), null);
        for (let m = -1; m <= 1; m++) cx = put(cx, y, this.getState(2, 1, m), null);
        rows.push(new PhasorRow(y, "Lz"));
        y += sz;
        rowBasis(4, 1, this.realBasis, "Real (s,pz,px,py)");
        break;
      }
    }
    this.phasors = ph;
    this.phasorRows = rows;
  }
}