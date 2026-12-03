# qmatom

**Live:** <https://brainrake.github.io/qmatom/>

![qmatom](docs/screenshot.webp)

A modern rewrite of **Paul Falstad's Hydrogen Atom Orbital Viewer** — a Java
applet that raytraces hydrogenic wavefunctions in 3-D.

One Rust codebase, one UI, two targets:

| | |
|---|---|
| desktop | egui window (`cargo run -p qmatom --release`) |
| browser | same app compiled to WebAssembly (`app/build-web.sh`) |

Both render with the exact same GLSL raytracer (`shaders/ray.frag`): on the
desktop it runs in egui's OpenGL context, in the browser in WebGL2. The
framebuffer is read back once per frame into an egui texture (egui exposes no
direct texture handoff), so both targets look identical.

## What it does

Hydrogen-like orbitals ψₙₗₘ with the original's conventions (Bransden radial
series, Condon–Shortley phase, tesseral real orbitals), raytraced per pixel:
Σ |ψ|²·Simpson-weighted samples along each view ray, colored by the complex
phase. The applet's controls, modes and behaviors are preserved: real and
complex orbitals, n = 1…16, combinations, alternate bases (Lx/Ly/cubic-f,
sp/sp²/sp³ hybrids), phase-color palette, time evolution, X/Y/Z slicing,
mouse orbit/pattern rotation, autoscale and brightness calibration, the energy
/ angular-momentum / radial charts, and the phasor amplitude editor.

## Layout

```
app/        egui application (UI + GL renderer)          <- the only UI
core/       physics and state model (qmatom-core)        <- tested with cargo test
shaders/    ray.vert / ray.frag — shared by both targets
original/   Paul Falstad's original AtomViewer.java (reference)
scripts/    static file server for local development
```

## Build and run

Everything builds through the flake:

```sh
nix develop
```

**Desktop:**

```sh
cargo run -p qmatom --release
```

**Browser (wasm):**

```sh
./app/build-web.sh            # cargo + wasm-bindgen -> app/pkg
node scripts/serve.mjs app 8734   # open http://127.0.0.1:8734/
# or fully in nix:  nix build .#web
```

**Tests:**

```sh
cargo test -p qmatom-core -p qmatom
```

The wasm build is deployed to GitHub Pages by `.github/workflows/pages.yml` on
every push to `main`.

## Credits

The application, its physics conventions, rendering algorithm and original
source are due to **Paul Falstad** — <https://www.falstad.com/qmatom/>
(© 2002, source included in `original/`). The original applet credits its
raytracing approach to *Atom in a Box* by Dean Dauger.

## License

New code in this repository: MIT. `original/` retains Paul Falstad's original
copyright and is included for reference and attribution.
