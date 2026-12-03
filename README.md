# qmatom

**Live:** <https://brainrake.github.io/qmatom/>

A modern rewrite of **Paul Falstad's Hydrogen Atom Orbital Viewer** — a Java
applet that raytraces hydrogenic wavefunctions in 3-D.

This repository contains two independent ports sharing a common Rust physics
core, plus the original applet source for reference.

| track | stack | target |
|---|---|---|
| `web-rs/` | Rust → WebAssembly, Leptos UI, WebGL2 raytracer (GLSL) | browser |
| `native/` | Rust, [gpui](https://gpui.rs) UI, offscreen GLES + CPU fallback | desktop |
| `core/` | Rust: wavefunctions, states, bases, phasor model | shared |
| `web/` | TypeScript reference port (canvas + WebGL2) | browser |
| `original/` | Paul Falstad's original `AtomViewer.java` and page | reference |

![qmatom](docs/screenshot.webp)

## What it does

Hydrogen-like orbitals ψₙₗₘ with the same conventions as the original
(Bransden radial series, Condon–Shortley phase, tesseral real orbitals),
raytraced per pixel: Σ |ψ|²·Simpson-weighted samples along each view ray,
colored by the complex phase. The applet's controls, modes and behaviors are
preserved: real/complex orbitals, n = 1…16, combinations, alternate bases
(Lx/Ly/cubic-f, sp/sp²/sp³ hybrids), phase-color palette, time evolution,
X/Y/Z slicing, mouse rotation and pattern rotation, autoscale and
brightness calibration.

## Renderers

The browser build compiles `shaders/ray.frag` (GLSL ES 3.00) into a WebGL2
program and raytraces per pixel. The native build compiles the *same shader
file* into an offscreen EGL/GLES 3.0 context and reads the frame back
(`glReadPixels`) into gpui's `RenderImage` — gpui exposes no GPU texture
handoff, so one readback per frame is the price of reuse. Where EGL is
unavailable (headless CI, exotic drivers) the app logs it and falls back to a
CPU raytracer in `native/src/render.rs`, which mirrors the shader math.

## Build and run

Everything builds through the flake:

```sh
nix develop
```

**Web (wasm):**

```sh
./web-rs/build.sh            # cargo + wasm-bindgen -> web-rs/pkg
node web-rs/serve.mjs . 8734 # then open http://127.0.0.1:8734/
# or, fully in nix:  nix build .#web
```

**Native (gpui):**

```sh
nix develop -c cargo run -p qmatom-native --release
```

The flake's dev shell carries the Vulkan/Wayland/X11 libraries gpui needs.

**TypeScript reference port:**

```sh
cd web && npx tsc -p .        # -> web/dist
node tools/serve.mjs . 8734
```

Installed as a GitHub Pages site, the wasm build is published from `.github/workflows/pages.yml`
on every push to `main`.

## Credits

The application, its physics conventions, rendering algorithm and all
original source are due to **Paul Falstad** — <https://www.falstad.com/qmatom/>
(© 2002, source included in `original/`). The original applet itself credits
its raytracing approach to *Atom in a Box* by Dean Dauger.

## License

New code in this repository: MIT. `original/` retains Paul Falstad's original
copyright and is included for reference and attribution.
