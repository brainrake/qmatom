// WebGL renderer: pass 1 raytraces the orbital at grid resolution into an
// offscreen texture; pass 2 upscales it to the canvas.  A 2D overlay canvas
// draws the axes / cube / labels / dimension readout via the ported map3d.

import { Model, VIEW_NAMES, MODE_ANGLE, MODE_ROTATE_X, MODE_ROTATE_Y,
  MODE_ROTATE_Z, MODE_SLICE, SLICE_X, SLICE_Y, SLICE_Z, SLICE_NONE } from "./model.ts";
import { RAY_VERT, RAY_FRAG, COPY_VERT, COPY_FRAG } from "./shader.ts";
import { webgl2, canvasCtx, WebGL2RenderingContext, WebGLProgram,
  WebGLFramebuffer, WebGLTexture, WebGLBuffer, WebGLUniformLocation } from "./webgl2.ts";

const VIEW_DIST = 12;
const ZOOM = 16.55;
const ZOOM_SLICED = 8;

export class Renderer {
  gl: WebGL2RenderingContext;
  ctx: CanvasRenderingContext2D;
  glCanvas: HTMLCanvasElement;
  ovCanvas: HTMLCanvasElement;
  rayProg: WebGLProgram;
  copyProg: WebGLProgram;
  fbo: WebGLFramebuffer;
  tex: WebGLTexture;
  quad: WebGLBuffer;
  texW = 0; texH = 0;

  rot: Float32Array = new Float32Array([1, 0, 0, 0, 1, 0, 0, 0, 1]);

  // inertia
  lastXRot = 0; lastYRot = 0;
  dragging = false;

  uniformLoc: Record<string, WebGLUniformLocation | null> = {};
  copyLoc: Record<string, WebGLUniformLocation | null> = {};

  constructor(private model: Model) {
    this.glCanvas = document.getElementById("gl3d") as HTMLCanvasElement;
    this.ovCanvas = document.getElementById("ov3d") as HTMLCanvasElement;
    const gl = webgl2(this.glCanvas);
    if (!gl) throw new Error("WebGL2 unavailable");
    this.gl = gl;
    const ctx = canvasCtx(this.ovCanvas, "2d");
    if (!ctx) throw new Error("2d canvas unavailable");
    this.ctx = ctx;

    this.rayProg = this.makeProgram(RAY_VERT, RAY_FRAG);
    this.copyProg = this.makeProgram(COPY_VERT, COPY_FRAG);
    const names = ["uRes", "uCam", "uDirX", "uDirY", "uDirZ", "uRadius",
      "uRhoScale", "uArayX", "uArayY", "uColorMult", "uSamples", "uColor",
      "uSliced", "uSliceAxis", "uSliceVal", "uStateCount", "uStateA", "uStateB"];
    for (const n of names) this.uniformLoc[n] = gl.getUniformLocation(this.rayProg, n);
    for (const n of ["uTex"]) this.copyLoc[n] = gl.getUniformLocation(this.copyProg, n);

    this.quad = gl.createBuffer()!;
    gl.bindBuffer(gl.ARRAY_BUFFER, this.quad);
    const quadData = new Float32Array([-1, -1, 3, -1, -1, 3]);
    gl.bufferData(gl.ARRAY_BUFFER, quadData.buffer, gl.STATIC_DRAW);
    void quadData;

    this.fbo = gl.createFramebuffer()!;
    this.tex = gl.createTexture()!;

    // initial view: identity then rotate(0, -pi/2) like the applet
    this.rot[0] = this.rot[4] = this.rot[8] = 1;
    this.rotate(0, -Math.PI / 2);

    this.attachPointer();
  }

  makeProgram(vs: string, fs: string): WebGLProgram {
    const gl = this.gl;
    const compile = (type: number, src: string) => {
      const sh = gl.createShader(type)!;
      gl.shaderSource(sh, src);
      gl.compileShader(sh);
      if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
        throw new Error("Shader compile error: " + gl.getShaderInfoLog(sh));
      }
      return sh;
    };
    const prog = gl.createProgram()!;
    gl.attachShader(prog, compile(gl.VERTEX_SHADER, vs));
    gl.attachShader(prog, compile(gl.FRAGMENT_SHADER, fs));
    gl.linkProgram(prog);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS))
      throw new Error("Link error: " + gl.getProgramInfoLog(prog));
    return prog;
  }

  // port of Java rotate(angle1, angle2): angle1 about y, angle2 about x
  rotate(angle1: number, angle2: number) {
    const r1c = Math.cos(angle1), r1s = Math.sin(angle1);
    const r2c = Math.cos(angle2), r2s = Math.sin(angle2);
    const m2 = new Float32Array(9);
    m2[0] = r1c; m2[1] = -r1s * r2s; m2[2] = r2c * r1s;
    m2[3] = 0;    m2[4] = r2c;       m2[5] = r2s;
    m2[6] = -r1s; m2[7] = -r1c * r2s; m2[8] = r1c * r2c;
    const m1 = this.rot;
    const r = new Float32Array(9);
    for (let j = 0; j < 3; j++)
      for (let i = 0; i < 3; i++) {
        let v = 0;
        for (let k = 0; k < 3; k++) v += m1[k + j * 3] * m2[i + k * 3];
        r[i + j * 3] = v;
      }
    this.rot = r;
  }

  setGrid(w: number, h: number) {
    const gl = this.gl;
    if (w === this.texW && h === this.texH) return;
    this.texW = w; this.texH = h;
    gl.bindTexture(gl.TEXTURE_2D, this.tex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.fbo);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, this.tex, 0);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
  }

  render(canvasW: number, canvasH: number, gridSize: number) {
    const m = this.model;
    const gl = this.gl;
    const grid = Math.max(2, gridSize);
    this.setGrid(grid, grid);

    // camera & direction scale in view units
    const zoom = m.sliceSel !== SLICE_NONE ? ZOOM_SLICED : ZOOM;
    const izoom = 1 / zoom;
    let aratiox = izoom, aratioy = izoom;
    const aratio = canvasW / canvasH;
    if (aratio < 1) aratioy /= aratio; else aratiox *= aratio;

    const camx = VIEW_DIST * this.rot[2];
    const camy = VIEW_DIST * this.rot[5];
    const camz = VIEW_DIST * this.rot[8];

    const boundView = m.boundRadius() * (2 / m.scaleBar); // atomic -> view
    const states = m.shaderStates();

    gl.bindFramebuffer(gl.FRAMEBUFFER, this.fbo);
    gl.viewport(0, 0, grid, grid);
    gl.useProgram(this.rayProg);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.quad);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
    gl.disable(gl.BLEND);

    gl.uniform2f(this.uniformLoc.uRes, grid, grid);
    gl.uniform3f(this.uniformLoc.uCam, camx, camy, camz);
    // rotation as basis vectors (uniformMatrix3fv proved flaky in this GL dialect).
    // Java dir = vx*col0 + vy*col1 - col2 (rot is row-major: rot[i+3j]).
    gl.uniform3f(this.uniformLoc.uDirX, this.rot[0], this.rot[3], this.rot[6]);
    gl.uniform3f(this.uniformLoc.uDirY, this.rot[1], this.rot[4], this.rot[7]);
    gl.uniform3f(this.uniformLoc.uDirZ, this.rot[2], this.rot[5], this.rot[8]);
    gl.uniform1f(this.uniformLoc.uRadius, boundView);
    gl.uniform1f(this.uniformLoc.uRhoScale, m.scaleBar / 2);
    gl.uniform1f(this.uniformLoc.uArayX, aratiox);
    gl.uniform1f(this.uniformLoc.uArayY, aratioy);
    gl.uniform1f(this.uniformLoc.uColorMult, m.colorMult);
    gl.uniform1f(this.uniformLoc.uSamples, m.samples);
    gl.uniform1i(this.uniformLoc.uColor, m.color ? 1 : 0);
    gl.uniform1i(this.uniformLoc.uSliced, m.sliceSel !== SLICE_NONE ? 1 : 0);
    gl.uniform1i(this.uniformLoc.uSliceAxis, m.sliceSel - 1);
    gl.uniform1f(this.uniformLoc.uSliceVal, m.sliceVal);
    gl.uniform1i(this.uniformLoc.uStateCount, Math.min(48, states.length));

    const a = new Float32Array(48 * 4);
    const b = new Float32Array(48 * 4);
    for (let i = 0; i < states.length && i < 48; i++) {
      const s = states[i];
      a[i * 4 + 0] = s.n; a[i * 4 + 1] = s.l; a[i * 4 + 2] = s.m; a[i * 4 + 3] = s.f1;
      b[i * 4 + 0] = s.f2; b[i * 4 + 1] = s.f3; b[i * 4 + 2] = s.f4;
    }
    gl.uniform4fv(this.uniformLoc.uStateA, a);
    gl.uniform4fv(this.uniformLoc.uStateB, b);
    gl.drawArrays(gl.TRIANGLES, 0, 3);

    // pass 2: upscale to screen
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, canvasW, canvasH);
    gl.useProgram(this.copyProg);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.quad);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.tex);
    gl.uniform1i(this.copyLoc.uTex, 0);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }

  // ---------- overlay (axes, cube, labels) ----------
  drawOverlay(canvasW: number, canvasH: number) {
    const m = this.model;
    this.glCanvas.width = canvasW; this.glCanvas.height = canvasH;
    this.ovCanvas.width = canvasW; this.ovCanvas.height = canvasH;
    const g = this.ctx;
    g.clearRect(0, 0, canvasW, canvasH);
    const zoom = m.sliceSel !== SLICE_NONE ? ZOOM_SLICED : ZOOM;
    if (m.sliceSel !== SLICE_NONE) this.drawCube(g, canvasW, canvasH, zoom, false);
    if (m.axesView) this.drawAxes(g, canvasW, canvasH, zoom);
    g.fillStyle = "#ff0";
    g.font = "12px ui-monospace, monospace";
    const label = this.currentStateLabel();
    if (label) {
      const w = g.measureText(label).width;
      g.fillText(label, (canvasW - w) / 2, canvasH - 6);
    } else if (m.dimensions) {
      const xp = this.getScaler(canvasW, canvasH, zoom);
      const pm = Math.round(canvasW * xp * 52.9463);
      const s = "Screen width = " + pm + " pm";
      const w = g.measureText(s).width;
      g.fillText(s, (canvasW - w) / 2, canvasH - 6);
    }
  }

  currentStateLabel(): string {
    const m = this.model;
    const st = m.selectedState;
    if (st !== null && "n" in st) return "n = " + st.n + ", l = " + st.l + ", m = " + st.m;
    return "";
  }

  map3d(x: number, y: number, z: number, vw: number, vh: number, zoom: number): [number, number] {
    const rot = this.rot;
    const realx = x * rot[0] + y * rot[3] + z * rot[6];
    const realy = x * rot[1] + y * rot[4] + z * rot[7];
    const realz = VIEW_DIST - (x * rot[2] + y * rot[5] + z * rot[8]);
    let scalex = (vw * zoom) / 2;
    let scaley = (vh * zoom) / 2;
    const aratio = vw / vh;
    if (aratio < 1) scaley *= aratio; else scalex /= aratio;
    return [vw / 2 + (scalex * realx) / realz, vh / 2 - (scaley * realy) / realz];
  }

  getScaler(vw: number, vh: number, zoom: number): number {
    let scalex = (vw * zoom) / 2;
    let scaley = (vh * zoom) / 2;
    const aratio = vw / vh;
    if (aratio < 1) scaley *= aratio; else scalex /= aratio;
    let xp = (2 * scalex) / VIEW_DIST;
    const mult = this.model.scaleBar / 50;
    xp /= 50 * mult;
    return 1 / xp;
  }

  arrow(g: CanvasRenderingContext2D, text: string, x1: number, y1: number, x2: number, y2: number) {
    const l = Math.hypot(x2 - x1, y2 - y1);
    const as = 8;
    if (l > as / 2) {
      const hatx = (x2 - x1) / l;
      const haty = (y2 - y1) / l;
      g.beginPath();
      g.moveTo(x2, y2);
      g.lineTo(haty * as - hatx * as + x2, -hatx * as - haty * as + y2);
      g.moveTo(x2, y2);
      g.lineTo(-haty * as - hatx * as + x2, hatx * as - haty * as + y2);
      g.stroke();
      if (text) {
        g.font = "11px ui-monospace, monospace";
        g.fillText(text, x2 + hatx * 10, y2 + haty * 10);
      }
    }
  }

  drawAxes(g: CanvasRenderingContext2D, vw: number, vh: number, zoom: number) {
    g.strokeStyle = "#fff";
    g.fillStyle = "#fff";
    const [x0, y0] = this.map3d(0, 0, 0, vw, vh, zoom);
    for (const ax of [0, 1, 2]) {
      const p = [0, 0, 0];
      p[ax] = 0.5;
      const [x1, y1] = this.map3d(p[0], p[1], p[2], vw, vh, zoom);
      this.arrow(g, "xyz"[ax], x0, y0, x1, y1);
    }
  }

  visibleFace(nx: number, ny: number, nz: number): boolean {
    const vx = VIEW_DIST * this.rot[2];
    const vy = VIEW_DIST * this.rot[5];
    const vz = VIEW_DIST * this.rot[8];
    return (nx - vx) * nx + (ny - vy) * ny + (nz - vz) * nz < 0;
  }

  computeFace(b: number, n: number, pts: number[]) {
    const a = b >> 1;
    pts[a] = (b & 1) === 0 ? -1 : 1;
    for (let i = 0; i < 3; i++) {
      if (i === a) continue;
      pts[i] = (((n >> 1) ^ (n & 1)) === 0) ? -1 : 1;
      n >>= 1;
    }
  }

  drawCube(g: CanvasRenderingContext2D, vw: number, vh: number, zoom: number, drawAll: boolean) {
    const m = this.model;
    for (let i = 0; i < 6; i++) {
      const nx = i === 0 ? -1 : i === 1 ? 1 : 0;
      const ny = i === 2 ? -1 : i === 3 ? 1 : 0;
      const nz = i === 4 ? -1 : i === 5 ? 1 : 0;
      if (!drawAll && !this.visibleFace(nx, ny, nz)) continue;
      const pts: number[] = [0, 0, 0];
      g.strokeStyle = "#888";
      g.beginPath();
      for (let n = 0; n < 4; n++) {
        this.computeFace(i, n, pts);
        const [sx, sy] = this.map3d(pts[0], pts[1], pts[2], vw, vh, zoom);
        if (n === 0) g.moveTo(sx, sy); else g.lineTo(sx, sy);
      }
      g.closePath();
      g.stroke();
      if (m.sliceSel !== SLICE_NONE && i / 2 !== m.sliceSel - SLICE_X) {
        g.strokeStyle = "#ff0";
        const c1 = m.sliceSel === SLICE_X ? 1 : 0;
        const c2 = m.sliceSel === SLICE_Z ? 1 : 2;
        this.computeFace(i, 0, pts);
        pts[m.sliceSel - 1] = m.sliceVal;
        const [sx0, sy0] = this.map3d(pts[0], pts[1], pts[2], vw, vh, zoom);
        this.computeFace(i, 2, pts);
        pts[m.sliceSel - 1] = m.sliceVal;
        const [sx1, sy1] = this.map3d(pts[0], pts[1], pts[2], vw, vh, zoom);
        g.beginPath();
        g.moveTo(sx0, sy0); g.lineTo(sx1, sy1);
        g.stroke();
      }
    }
  }

  // ---------- interaction ----------
  attachPointer() {
    const cv = this.glCanvas.parentElement as HTMLElement;
    const m = this.model;
    let dragX = 0, dragY = 0;

    cv.addEventListener("pointerdown", (e) => {
      this.dragging = true;
      this.lastXRot = this.lastYRot = 0;
      dragX = this.ptrX(e); dragY = this.ptrY(e);
      m.changingDerivedStates = false;
    });
    cv.addEventListener("pointermove", (e) => {
      if (!this.dragging) return;
      const x = this.ptrX(e), y = this.ptrY(e);
      const xo = dragX - x, yo = dragY - y;
      const mode = m.mouseMode;
      if (mode === MODE_ANGLE) {
        this.rotate((this.lastXRot = xo / 40), (this.lastYRot = -yo / 40));
        const lr = Math.hypot(this.lastXRot, this.lastYRot);
        if (lr > 0.06) { this.lastXRot /= lr / 0.06; this.lastYRot /= lr / 0.06; }
      } else if (mode === MODE_ROTATE_X) {
        m.rotatePatternXY((xo + yo) / 40, true);
      } else if (mode === MODE_ROTATE_Y) {
        m.rotatePatternXY((xo + yo) / 40, false);
      } else if (mode === MODE_ROTATE_Z) {
        m.rotatePatternZ((xo + yo) / 40);
      } else if (mode === MODE_SLICE) {
        this.moveSlice(x, y);
      }
      dragX = x; dragY = y;
    });
    cv.addEventListener("pointerup", () => {
      this.dragging = false;
      m.changingDerivedStates = false;
    });
  }

  // pointer coordinates relative to the gl canvas (the overlay/container is
  // the interaction surface, but ray geometry uses the canvas).
  private ptrX(e: PointerEvent): number {
    const r = this.glCanvas.getBoundingClientRect();
    return e.clientX - r.x;
  }
  ptrY(e: PointerEvent): number {
    const r = this.glCanvas.getBoundingClientRect();
    return e.clientY - r.y;
  }
  moveSlice(x: number, y: number) {
    const m = this.model;
    const vw = this.glCanvas.width, vh = this.glCanvas.height;
    const zoom = m.sliceSel !== SLICE_NONE ? ZOOM_SLICED : ZOOM;
    // unmap3d: intersect ray with the slice plane
    let scalex = (vw * zoom) / 2;
    let scaley = (vh * zoom) / 2;
    const aratio = vw / vh;
    if (aratio < 1) scaley *= aratio; else scalex /= aratio;
    const vx0 = (x - vw / 2) / scalex;
    const vy0 = -(y - vh / 2) / scaley;
    const rot = this.rot;
    const mx = VIEW_DIST * rot[2], my = VIEW_DIST * rot[5], mz = VIEW_DIST * rot[8];
    const mvx = vx0 * rot[0] + vy0 * rot[1] - rot[2];
    const mvy = vx0 * rot[3] + vy0 * rot[4] - rot[5];
    const mvz = vx0 * rot[6] + vy0 * rot[7] - rot[8];
    const axis = m.sliceSel - 1;
    const n = [0, 0, 0]; n[axis] = 1;
    const pp = [0, 0, 0]; pp[axis] = m.sliceVal;
    const t = ((pp[0] - mx) * n[0] + (pp[1] - my) * n[1] + (pp[2] - mz) * n[2]) /
      (n[0] * mvx + n[1] * mvy + n[2] * mvz);
    m.sliceVal = mx + mvx * t;
    if (m.sliceVal < -0.99) m.sliceVal = -0.99;
    if (m.sliceVal > 0.99) m.sliceVal = 0.99;
  }

  // per-frame inertia rotation (Java updateAtomViewer tail)
  stepInertia(frameInc: number) {
    if (this.dragging) { this.lastXRot = this.lastYRot = 0; }
    else if (this.lastXRot !== 0 || this.lastYRot !== 0) {
      const ts = frameInc / 20;
      this.rotate(this.lastXRot * ts, this.lastYRot * ts);
    }
  }

}
