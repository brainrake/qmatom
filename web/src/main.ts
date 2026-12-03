// Entry point: boots model, renderer, UI; drives the frame loop.

import { Model } from "./model.ts";
import { Renderer } from "./renderer.ts";
import { UI } from "./ui.ts";
import { drawCharts } from "./charts.ts";
declare global {
	interface Window {
		__model?: Model;
		__renderer?: Renderer;
	}
}

function main() {
  const model = new Model();
  const renderer = new Renderer(model);
  const ui = new UI(model, () => { /* charts rebuilt -> next frame repaints */ });
  // debug hooks (verification only)
  window.__model = model;
  window.__renderer = renderer;

  const status = document.getElementById("status") as HTMLElement;
  let last = performance.now();
  let frames = 0;
  let fpsT = last;
  let fps = 0;

  const resize = () => {
    const wrap = document.getElementById("view3d") as HTMLElement;
    const w = Math.max(64, wrap.clientWidth);
    const h = Math.max(64, wrap.clientHeight);
    renderer.drawOverlay(w, h);
    model.lastViewW = w;
    model.lastViewH = h;
    renderer.setGrid(model.resolution & ~1, model.resolution & ~1);
  };
  addEventListener("resize", resize);
  const frame = (now: number) => {
    const dt = Math.max(0, now - last);
    last = now;
    model.update(now);
    renderer.stepInertia(model.frameInc);
    model.lastViewW = renderer.glCanvas.width;
    model.lastViewH = renderer.glCanvas.height;
    renderer.render(renderer.glCanvas.width, renderer.glCanvas.height,
      model.resolution & ~1);
    renderer.drawOverlay(renderer.glCanvas.width, renderer.glCanvas.height);
    ui.syncSliders();
    drawCharts(model, ui.chartCanvases);
    if (model.viewIndex > 1) ui.phasorPanel.draw();

    frames++;
    if (now - fpsT > 1000) {
      fps = Math.round(frames * 1000 / (now - fpsT));
      frames = 0;
      fpsT = now;
    }
    status.textContent =
        "n=" + model.nChoice + " l=" + model.lChoice + " m=" + model.mChoice +
        "\n" + fps + " fps  scale=" + model.scaleBar +
        "  bright=" + model.brightnessBar;
    requestAnimationFrame(frame);
  };

  resize();
  requestAnimationFrame(frame);
}

addEventListener("DOMContentLoaded", () => {
  try {
    main();
  } catch (e) {
    const status = document.getElementById("status") as HTMLElement;
    status.textContent = "Error: " + (e as Error).message;
    status.style.color = "#f66";
    console.error(e);
  }
});