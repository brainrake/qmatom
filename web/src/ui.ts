// Control panel: menus, checkboxes, sliders -- wiring the HTML controls
// to the model, mirroring the applet's layout semantics.

import { Model, VIEW_REAL, VIEW_COMPLEX, SLICE_NONE, MODE_ANGLE,
  MODE_ROTATE_Z, MODE_SLICE, VIEW_NAMES, DerivedState } from "./model.ts";
import { codeLetter, l1RealText, l2RealText, l3RealText, l3CubicRealText } from "./coeff.ts";
import { PhasorPanel } from "./phasor.ts";
import { drawCharts, CanvasMap, ENERGY_H } from "./charts.ts";

export class UI {
  topbar: HTMLElement;
  bottom: HTMLElement;
  phasorPanel: PhasorPanel;
  chartsHost: HTMLElement;
  phasorWrap: HTMLElement;
  view3d: HTMLElement;

  viewSel: HTMLSelectElement;
  nSel: HTMLSelectElement;
  lSel: HTMLSelectElement;
  mSel: HTMLSelectElement;
  sliceSel: HTMLSelectElement;
  modeSel: HTMLSelectElement;
  samplesSel: HTMLSelectElement;
  speed: HTMLInputElement;
  brightness: HTMLInputElement;
  resolution: HTMLInputElement;
  scale: HTMLInputElement;

  chartCanvases: CanvasMap = { energy: null, lchart: null, l2chart: null, radial: null };
  glCanvas: HTMLCanvasElement;
  ovCanvas: HTMLCanvasElement;

  constructor(private model: Model, private onRepaint: () => void) {
    this.topbar = document.getElementById("topbar") as HTMLElement;
    this.bottom = document.getElementById("bottom") as HTMLElement;
    this.chartsHost = document.getElementById("charts") as HTMLElement;
    this.phasorWrap = document.getElementById("phasorwrap") as HTMLElement;
    this.view3d = document.getElementById("view3d") as HTMLElement;
    this.glCanvas = document.getElementById("gl3d") as HTMLCanvasElement;
    this.ovCanvas = document.getElementById("ov3d") as HTMLCanvasElement;

    this.viewSel = this.addSelect("view", VIEW_NAMES, model.viewIndex);
    this.nSel = this.addSelectN("n");
    this.lSel = this.lSel = this.addSelect("l", [] as string[], 0);
    this.mSel = this.addSelect("m", [] as string[], 0);
    this.sliceSel = this.addSelect("slice", ["No Slicing", "Show X Slice", "Show Y Slice", "Show Z Slice"], 0);
    this.modeSel = this.addSelect("mouse",
      ["Mouse = Adjust View", "Mouse = Rotate X", "Mouse = Rotate Y",
       "Mouse = Rotate Z", "Mouse = Slice"], 0);
    this.samplesSel = this.addSelect("samples",
      ["Samples = 9 (fastest)", "Samples = 15 (default)", "Samples = 25",
       "Samples = 35", "Samples = 45", "Samples = 55 (best)"], 1);

    this.addCheck("Phase as Color", model.color, (c) => { model.color = c; });
    this.addCheck("Stopped", model.stopped, (c) => { model.stopped = c; });
    this.addCheck("Cubic f", model.cubic, (c) => this.setCubic(c));
    this.addCheck("Axes", model.axesView, (c) => { model.axesView = c; });
    this.addCheck("Dimensions", model.dimensions, (c) => { model.dimensions = c; });
    this.addCheck("Auto Scale", model.autoZoom, (c) => { model.autoZoom = c; });
    this.addCheck("Animated Scaling", model.animatedZoom, (c) => { model.animatedZoom = c; });
    this.addCheck("Always Normalize", model.alwaysNorm, (c) => { model.alwaysNorm = c; });
    this.addCheck("Energy", model.showEnergy, (c) => { model.showEnergy = c; this.rebuildCharts(); });
    this.addCheck("Angular Mom.", model.showL, (c) => { model.showL = c; this.rebuildCharts(); });
    this.addCheck("Ang. Mom.^2", model.showL2, (c) => { model.showL2 = c; this.rebuildCharts(); });
    this.addCheck("Radial", model.showRadial, (c) => { model.showRadial = c; this.rebuildCharts(); });

    this.addButton("Clear", () => { model.doClear(); model.selectedState = null; model.rebuildPhasors(); });
    this.addButton("Normalize", () => { model.normalize(); });
    this.addButton("Maximize", () => { model.maximize(); });

    const mkSlider = (label: string, min: number, max: number, value: number,
      onInput: (v: number) => void): HTMLInputElement => {
      const b = document.createElement("div");
      const lab = document.createElement("label");
      lab.textContent = label;
      const inp = document.createElement("input");
      inp.id = label.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "");
      inp.type = "range"; inp.min = String(min); inp.max = String(max);
      inp.value = String(value);
      inp.addEventListener("input", () => onInput(Number(inp.value)));
      b.appendChild(lab); b.appendChild(inp);
      this.bottom.appendChild(b);
      return inp;
    };
    this.speed = mkSlider("Simulation Speed", 1, 180, 40, (v) => { model.speed = v; });
    this.brightness = mkSlider("Brightness", 1, 4000, 240, (v) => {
      if (model.bestBrightness !== 0)
        model.userBrightMult = Math.exp(v / 100) / model.bestBrightness;
    });
    this.resolution = mkSlider("Resolution", 20, 300, 100, (v) => {
      model.resolution = v & ~1;
    });
    this.scale = mkSlider("Scale", 5, 1620, 75, (v) => {
      model.scaleBar = v;
      model.manualScale = true;
      model.scaleDirty = true;
    });

    this.phasorPanel = new PhasorPanel(model);
    this.rebuildCharts();

    this.viewSel.addEventListener("change", () => this.setView(Number(this.viewSel.value)));
    this.nSel.addEventListener("change", () => this.setN(Number(this.nSel.value) + 1));
    this.lSel.addEventListener("change", () => this.setL());
        this.mSel.addEventListener("change", () => {
      this.saveMChoice();
      model.orbitalChanged();
    });
    this.sliceSel.addEventListener("change", () => {
      model.sliceSel = Number(this.sliceSel.value);
      if (model.sliceSel !== SLICE_NONE) model.mouseMode = MODE_SLICE;
    });
    this.modeSel.addEventListener("change", () => {
      model.mouseMode = Number(this.modeSel.value);
    });
    this.samplesSel.addEventListener("change", () => {
      model.samples = [9, 15, 25, 35, 45, 55][Number(this.samplesSel.value)];
    });

    // initial state: n=4, l=3 (4f), mirroring the applet defaults
    this.setView(VIEW_REAL);
    this.setN(4);
    this.setL();
    model.orbitalChanged();
  }

  // ---------- controls wiring ----------
  setCubic(cubic: boolean) {
    this.model.cubic = cubic;
    this.setL();
    this.model.orbitalChanged();
  }

  setView(v: number) {
    const m = this.model;
    m.viewIndex = v;
    const single = v <= VIEW_COMPLEX;
    this.nSel.hidden = !single;
    this.lSel.hidden = !single;
    this.mSel.hidden = !single;
    this.phasorWrap.style.display = single ? "none" : "flex";
    this.modeSel.hidden = single;
    if (single) m.mouseMode = MODE_ANGLE;
    m.rebuildPhasors();
    m.selectedState = null;
    if (single) {
      m.orbitalChanged();
    } else {
      // setInitialOrbital: activate first phasor if nothing is active
      let anyActive = false;
      for (const s of m.states) if (s.mag > 0) { anyActive = true; break; }
      if (!anyActive && m.phasors.length > 0) {
        const st = m.phasors[0].state;
        if (st !== null) {
          st.set(1);
          if (st instanceof DerivedState) st.convertDerivedToBasis();
        }
      }
    }
  }

  setN(n: number) {
    const m = this.model;
    const l = m.lChoice;
    m.nChoice = n;
    this.lSel.innerHTML = "";
    for (let i = 0; i < n; i++) {
      const o = new Option("l = " + i + (i < 6 ? " (" + codeLetter[i] + ")" : ""));
      o.value = String(i);
      this.lSel.add(o);
    }
        if (l < n) this.lSel.selectedIndex = l; // else keep valid selection (Java)
    this.setL();
    m.orbitalChanged();
  }

  setL() {
    const m = this.model;
    m.lChoice = Number(this.lSel.selectedIndex);
    this.mSel.innerHTML = "";
    const addO = (t: string) => {
      const o = new Option(t);
      o.value = String(this.mSel.length);
      this.mSel.add(o);
    };
    if (m.viewIndex === VIEW_REAL) {
      const l = m.lChoice;
      if (l === 0) addO(m.nChoice + "s");
      else if (l === 1) for (const t of l1RealText) addO(m.nChoice + t);
      else if (l === 2) for (const t of l2RealText) addO(m.nChoice + t);
      else if (l === 3 && !m.cubic) for (const t of l3RealText) addO(m.nChoice + t);
      else if (l === 3 && m.cubic) for (const t of l3CubicRealText) addO(m.nChoice + t);
      else {
        addO("m = 0");
        for (let i = 1; i <= l; i++) {
          addO("m = +-" + i + " (+)");
          addO("m = +-" + i + " (-)");
        }
      }
    } else {
      for (let i = -m.lChoice; i <= m.lChoice; i++) addO("m = " + i);
      this.mSel.selectedIndex = m.lChoice;
    }
        if (this.mSel.selectedIndex < 0) this.mSel.selectedIndex = 0;
    this.saveMChoice();
    }

  // mChooser index -> quantum m: complex views list m = -l .. l
  saveMChoice() {
    const m = this.model;
    const idx = Number(this.mSel.selectedIndex);
    m.mChoice = m.viewIndex === VIEW_REAL
      ? idx
      : idx - m.lChoice;
  }

  // ---------- layout helpers ----------
  rebuildCharts() {
    this.chartsHost.innerHTML = "";
    const mk = (w: number, h: number): HTMLCanvasElement => {
      const c = document.createElement("canvas");
      c.width = w; c.height = h; c.style.width = w + "px"; c.style.height = h + "px";
      this.chartsHost.appendChild(c);
      return c;
    };
    const w = Math.max(280, Math.floor(this.view3d.clientWidth * 0.55));
    this.chartCanvases.energy = this.model.showEnergy ? mk(w, ENERGY_H) : null;
    this.chartCanvases.lchart = this.model.showL ? mk(w, 88) : null;
    this.chartCanvases.l2chart = this.model.showL2 ? mk(w, 88) : null;
    this.chartCanvases.radial = this.model.showRadial ? mk(w, 88) : null;
    this.onRepaint();
  }

  syncSliders() {
    const m = this.model;
    this.brightness.value = String(m.brightnessBar);
    this.scale.value = String(m.scaleBar);
  }

  addSelect(name: string, items: string[], sel: number): HTMLSelectElement {
    const s = document.createElement("select");
    s.id = name;
        for (let i = 0; i < items.length; i++) {
      const o = new Option(items[i]);
      o.value = String(i);
      s.add(o);
    }
    s.selectedIndex = sel;
    this.topbar.appendChild(s);
    return s;
  }

  addSelectN(name: string): HTMLSelectElement {
    const s = document.createElement("select");
    s.id = name;
        for (let i = 1; i <= 16; i++) {
      const o = new Option("n = " + i);
      o.value = String(i - 1);
      s.add(o);
    }
    s.selectedIndex = 3; // n = 4
    this.topbar.appendChild(s);
    return s;
  }

  addCheck(labelText: string, initial: boolean, on: (b: boolean) => void) {
    const lab = document.createElement("label");
    const cb = document.createElement("input");
    cb.type = "checkbox";
    cb.checked = initial;
    const span = document.createElement("span");
    span.textContent = labelText;
    lab.appendChild(cb); lab.appendChild(span);
    cb.addEventListener("change", () => on(cb.checked));
    this.topbar.appendChild(lab);
  }

  addButton(text: string, on: () => void) {
    const b = document.createElement("button");
    b.textContent = text;
    b.addEventListener("click", on);
    this.topbar.appendChild(b);
  }
}

// materialize charts
export { drawCharts };
