// Phasor panel: amplitude circles for the combination/basis views.
// Ported from createPhasors / drawPhasors / editMag / editMagClick.

import { Model, Phasor } from "./model.ts";
import { canvasCtx } from "./webgl2.ts";

export class PhasorPanel {
  cv: HTMLCanvasElement;
  g: CanvasRenderingContext2D;

  constructor(private model: Model) {
    this.cv = document.getElementById("phasors") as HTMLCanvasElement;
    const ctx = canvasCtx(this.cv, "2d");
    if (!ctx) throw new Error("2d canvas unavailable");
    this.g = ctx;
    this.attachPointer();
  }

  isVisible(): boolean {
    return this.model.viewIndex > 1 && this.model.phasorRows.length > 0;
  }

  // re-layout phasors into the rows recorded by rebuildPhasors
  layout() {
    const m = this.model;
    if (!this.isVisible()) return;
    const nRows = m.phasorRows.length;
    const h = this.cv.height;
    const sz = Math.max(14, Math.min(40, Math.floor(this.cv.width / 7)));
    const rowH = Math.max(sz + 6, (h - 16) / nRows);
    for (const p of m.phasors) {
      const row = Math.min(nRows - 1, Math.max(0, Math.round(p.y / 40)));
      const col = Math.round(p.x / 40);
      p.x = 10 + col * (sz + 4);
      p.y = 4 + Math.round(row * rowH);
      p.w = p.h = sz;
    }
  }

  draw() {
    const m = this.model;
    if (!this.isVisible()) return;
    this.layout();
    // height the canvas for the row count (5-row views need more room)
    const needed = m.phasorRows.length * 48 + 12;
    if (needed > this.cv.height) {
      this.cv.height = Math.min(560, needed);
      this.cv.style.height = this.cv.height + "px";
    }
    const g = this.g;
    g.clearRect(0, 0, this.cv.width, this.cv.height);
    g.fillStyle = "#8ad";
    g.font = "10px ui-monospace, monospace";
    for (const r of m.phasorRows) {
      // label at the right edge of its row (ahead of the phasor circles)
      g.fillText(r.label, 8, r.y + 13);
    }
    for (const p of m.phasors) {
      const st = p.state;
      if (st === null) continue;
      const ss = p.w, ss2 = ss / 2;
      const x = p.x + ss2;
      const y = p.y + ss2;
      const yel = m.selectedPhasor === p;
      g.strokeStyle = yel ? "#ff0" : st.mag === 0 ? "#777" : "#fff";
      g.strokeRect(p.x, p.y, ss, ss);
      const xa = st.re * ss2;
      const ya = -st.im * ss2;
      g.beginPath();
      g.moveTo(x, y);
      g.lineTo(x + xa, y + ya);
      g.stroke();
      g.beginPath();
      g.moveTo(x + xa - 1, y + ya); g.lineTo(x + xa + 1, y + ya);
      g.moveTo(x + xa, y + ya - 1); g.lineTo(x + xa, y + ya + 1);
      g.stroke();
    }
  }

  attachPointer() {
    const cv = this.cv;
    const m = this.model;
    let dragging = false;
    let downX = 0, downY = 0;
    const find = (x: number, y: number): Phasor | null => {
      for (const p of m.phasors) if (p.inside(x, y)) return p;
      return null;
    };
    cv.addEventListener("pointerdown", (e) => {
      m.selectedPhasor = find(e.offsetX, e.offsetY);
      if (m.selectedPhasor === null) return;
      const st = m.selectedPhasor.state;
      if (st !== null) m.selectedState = st;
      dragging = true;
      downX = e.offsetX; downY = e.offsetY;
      m.changingDerivedStates = false;
    });
    cv.addEventListener("pointermove", (e) => {
      if (!dragging || m.selectedPhasor === null) return;
      m.editMag(e.offsetX, e.offsetY);
    });
    cv.addEventListener("pointerup", (e) => {
      if (!dragging) return;
      dragging = false;
      if (Math.hypot(e.offsetX - downX, e.offsetY - downY) < 4)
        m.editMagClick();
      m.changingDerivedStates = false;
    });
    cv.addEventListener("dblclick", (e) => {
      m.selectedPhasor = find(e.offsetX, e.offsetY);
      if (m.selectedPhasor !== null) m.enterSelectedState();
    });
  }
}