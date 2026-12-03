// 2-D chart panels, ported from updateAtomViewer: energy levels with the
// effective potential, L / L^2 m-sublevel distributions, radial density.

import { Model } from "./model.ts";
import { hypser, radialNorm, getScaleRadius } from "./wavefn.ts";
import { canvasCtx } from "./webgl2.ts";

export function drawCharts(model: Model, canvases: CanvasMap) {
  if (model.showEnergy && canvases.energy) drawEnergy(model, canvases.energy);
  if (model.showL && canvases.lchart) drawLchart(model, canvases.lchart, false);
  if (model.showL2 && canvases.l2chart) drawLchart(model, canvases.l2chart, true);
  if (model.showRadial && canvases.radial) drawRadial(model, canvases.radial);
}

export interface CanvasMap {
  energy: HTMLCanvasElement | null;
  lchart: HTMLCanvasElement | null;
  l2chart: HTMLCanvasElement | null;
  radial: HTMLCanvasElement | null;
}

function getScaler(model: Model, vw: number, vh: number, zoom: number): number {
  let scalex = (vw * zoom) / 2;
  let scaley = (vh * zoom) / 2;
  const aratio = vw / vh;
  if (aratio < 1) scaley *= aratio; else scalex /= aratio;
  let xp = 2 * scalex / 12;
  const mult = model.scaleBar / 50;
  xp /= 50 * mult;
  return 1 / xp;
}

export const ENERGY_H = 64;

function drawEnergy(model: Model, cv: HTMLCanvasElement) {
  const ctx = canvasCtx(cv, "2d");
  if (!ctx) return;
  const g = ctx;
  const w = cv.width, h = cv.height;
  g.clearRect(0, 0, w, h);
  const ymult = h * 1.9;
  g.strokeStyle = "#444";
  for (let i = 1; i < 16; i++) {
    const e = -1 / (2 * i * i);
    const y = Math.round(-ymult * e);
    g.beginPath(); g.moveTo(0, y); g.lineTo(w, y); g.stroke();
  }
  const xp = getScaler(model, model.lastViewW, model.lastViewH, 16.55);
  g.strokeStyle = "#aaa";
  let ox = -1, oy = -1;
  const floory = h - 1;
  for (let x = 0; x < w; x++) {
    let xx = (x - w / 2) * xp;
    if (xx < 0) xx = -xx;
    if (xx < 1e-3) xx = 1e-3;
    const dy = -1 / xx;
    const y = Math.round(-ymult * dy);
    if (y > floory) {
      if (ox === -1) continue;
      g.beginPath(); g.moveTo(ox, oy); g.lineTo(ox, floory); g.stroke();
      ox = -1;
      continue;
    }
    if (ox === -1 && x > 0) {
      g.beginPath(); g.moveTo(x, floory); g.lineTo(x, y); g.stroke();
      ox = x; oy = y;
      continue;
    }
    if (ox !== -1) { g.beginPath(); g.moveTo(ox, oy); g.lineTo(x, y); g.stroke(); }
    ox = x; oy = y;
  }

  let norm = 0;
  for (const s of model.states) norm += s.magSquared();
  if (norm !== 0) {
    const normmult2 = 1 / norm;
    let expecte = 0;
    for (const s of model.states) {
      const prob = s.magSquared() * normmult2;
      expecte += prob * s.elevel();
    }
    const y = Math.round(-ymult * expecte);
    g.strokeStyle = "#f00";
    g.beginPath(); g.moveTo(0, y); g.lineTo(w, y); g.stroke();
  }
  const sel = model.selectedState;
  if (sel !== null && "n" in sel) {
    const y = Math.round(-ymult * sel.elevel());
    g.strokeStyle = "#ff0";
    g.beginPath(); g.moveTo(0, y); g.lineTo(w, y); g.stroke();
  }
}

// ---------- L / L^2 distributions ----------
function calcLz(model: Model, count: number, maxm: number, pad: number, square: boolean): number[] {
  const data = new Array<number>(count).fill(0);
  let mid = count / 2;
  if (square) mid = 1;
  for (const bs of model.states) {
    if (Math.abs(bs.l) <= maxm) {
      if (square) data[mid + bs.m * bs.m * pad] += bs.magSquared();
      else data[mid + bs.m * pad] += bs.magSquared();
    }
  }
  return data.map(Math.sqrt);
}

function calcLxy(model: Model, count: number, maxm: number, pad: number, xAxis: boolean, square: boolean): number[] {
  const data = new Array<number>(count).fill(0);
  let mid = count / 2;
  if (square) mid = 1;
  for (const ab of model.basisList) {
    if (ab.n === 0 || ab.xAxis !== xAxis) continue;
    ab.convertBasisToDerived();
    for (const ds of ab.altStates) {
      if (square) data[mid + ds.m * ds.m * pad] += ds.magSquared();
      else data[mid + ds.m * pad] += ds.magSquared();
    }
  }
  for (const bs of model.states) {
    if (bs.l === 0) data[mid] += bs.magSquared();
  }
  return data.map(Math.sqrt);
}

function drawLchart(model: Model, cv: HTMLCanvasElement, square: boolean) {
  const ctx = canvasCtx(cv, "2d");
  if (!ctx) return;
  const g = ctx;
  const w = cv.width, h = cv.height;
  g.clearRect(0, 0, w, h);
  const maxm = 3;
  const pad = square ? 2 : 3;
  const ct = (maxm * 2 + 1) * pad;
  const vw = w / 3;
  const vw2 = vw * 4 / 5;
  const plot = (pos: number, fr: number[], fromZero: boolean) => {
    let expectx = 0, expectx2 = 0;
    let maxsq = 0;
    let tot = 0;
    let midX = fromZero ? vw2 / (ct - 1) : (vw2 * (ct / 2)) / (ct - 1);
    const zero = midX;
    midX += vw * pos;
    for (let i = 0; i < ct; i++) {
      const x = (vw2 * i) / (ct - 1);
      const dr = fr[i];
      const dy = dr * dr;
      if (dy > maxsq) maxsq = dy;
      const dev = x - zero;
      expectx += dy * dev;
      expectx2 += dy * dev * dev;
      tot += dy;
    }
    const midY = h / 2 + Math.round(0.9 * h) / 2;
    expectx = tot === 0 ? 0 : expectx / tot;
    expectx2 = tot === 0 ? 0 : expectx2 / tot;
    let mult = 0.9 * h * (1 / Math.sqrt(maxsq));
    if (maxsq === 0) mult = 0;
    g.strokeStyle = "#888";
    g.beginPath(); g.moveTo(midX, 0); g.lineTo(midX, h); g.stroke();
    g.strokeStyle = "#fff";
    let ox = -1, oy = 0;
    for (let i = 0; i < ct; i++) {
      const x = (vw2 * i) / (ct - 1) + vw * pos;
      const y = midY - Math.round(mult * fr[i]);
      if (i % pad === 1) {
        g.strokeStyle = "#888";
        g.beginPath(); g.moveTo(x, midY); g.lineTo(x, midY + 4); g.stroke();
        g.strokeStyle = "#fff";
      }
      if (ox !== -1) { g.beginPath(); g.moveTo(ox, oy); g.lineTo(x, y); g.stroke(); }
      ox = x; oy = y;
    }
    if (maxsq > 0) {
      const ex = expectx + zero + 0.5;
      g.strokeStyle = "#f00";
      g.beginPath(); g.moveTo(ex, 0); g.lineTo(ex, h); g.stroke();
    }
  };
  if (!hasHigherStates(model)) {
    plot(0, calcLxy(model, ct, maxm, pad, true, square), false);
    plot(1, calcLxy(model, ct, maxm, pad, false, square), false);
  }
  plot(2, calcLz(model, ct, maxm, pad, square), false);
}

function drawRadial(model: Model, cv: HTMLCanvasElement) {
  const ctx = canvasCtx(cv, "2d");
  if (!ctx) return;
  const g = ctx;
  const w = cv.width, h = cv.height;
  g.clearRect(0, 0, w, h);
  if (model.orbitals.length !== 1) return;
  const orb = model.orbitals[0];
  const n = orb.n, l = orb.l;
  const ct = w * 2;
  const data = new Array<number>(ct);
  const sr = getScaleRadius(n, l) * 3;
  let max = -1;
  let bestCt = ct;
  for (let i = 0; i < ct; i++) {
    const r = (i * sr) / ct + 1e-8;
    const rho = (2 * r) / n;
    const rhol = Math.pow(rho, l) * radialNorm(n, l);
    const dr = hypser(l + 1 - n, 2 * l + 2, rho) * rhol * Math.exp(-rho / 2) * radialNorm(n, l);
    data[i] = dr * dr * r * r;
    if (data[i] > max) max = data[i];
    if (data[i] > max * 0.01) bestCt = i;
  }
  const scaleVal = (sr * bestCt) / ct;
  let maxsq = 0;
  for (let i = 0; i < bestCt; i++) if (data[i] > maxsq) maxsq = data[i];
  const mult = maxsq === 0 ? 0 : (0.9 * h) / maxsq;
  const midY = h / 2 + Math.round(0.9 * h) / 2;
  const midi = bestCt / 2;
  g.strokeStyle = "#fff";
  let ox = -1, oy = 0;
  let a0i = 0;
  for (let i = 0; i < bestCt; i++) {
    const x = w / 2 + (w / 2) * (i - midi) / midi;
    const y = midY - Math.round(mult * data[i]);
    const a0 = (scaleVal * i) / bestCt;
    if (a0 >= a0i) {
      g.strokeStyle = "#888";
      g.beginPath(); g.moveTo(x, midY); g.lineTo(x, midY + 4); g.stroke();
      g.strokeStyle = "#fff";
      a0i++;
    }
    if (ox !== -1) { g.beginPath(); g.moveTo(ox, oy); g.lineTo(x, y); g.stroke(); }
    ox = x; oy = y;
  }
}

// helper: does any active state exceed l=3? (Java higherStatesPresent)
// (port used by calcLxy paths; kept simple: any state with l > 3)
export function hasHigherStates(model: Model): boolean {
  for (const s of model.states) if (s.l > 3 && s.mag > 0) return true;
  return false;
}