# qmatom

**Live:** <https://brainrake.github.io/qmatom/>

![qmatom](docs/screenshot.webp)

A rewrite of **Paul Falstad's [Hydrogen Atom Orbital Viewer](https://www.falstad.com/qmatom/)**
— the Java applet that raytraces hydrogenic wavefunctions in 3-D — as a
Rust + egui application that runs natively and in the browser.

Original: [applet](https://www.falstad.com/qmatom/) ·
[AtomViewer.java](https://www.falstad.com/qmatom/AtomViewer.java) (also in
`original/`).

Hydrogen-like orbitals ψₙₗₘ with the original's conventions (Bransden radial
series, Condon–Shortley phase, tesseral real orbitals), raytraced per pixel
into a phase-colored image (OKLCH hue wheel). Real and complex orbitals,
n = 1…16, orbital combinations, alternate bases (Lx/Ly/cubic-f, sp/sp²/sp³
hybrids), time evolution, X/Y/Z slicing, mouse orbit/pattern rotation,
autoscaling, energy / angular-momentum / radial charts, and the phasor
amplitude editor.

## Layout

```
app/        egui application (UI + GL renderer)
core/       physics and state model (qmatom-core)
shaders/    ray.vert / ray.frag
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
./app/build-web.sh                 # cargo + wasm-bindgen -> app/pkg
node scripts/serve.mjs app 8734    # http://127.0.0.1:8734/
# or fully in nix:  nix build .#web
```

**Tests:**

```sh
cargo test -p qmatom-core -p qmatom
```

`.github/workflows/pages.yml` deploys the wasm build to GitHub Pages on every
push to `main`.

## Credits

The application, its physics conventions, rendering algorithm and original
source are due to **Paul Falstad** — <https://www.falstad.com/qmatom/>
(© 2002, source included in `original/`). The original applet credits its
raytracing approach to *Atom in a Box* by Dean Dauger.

## License

New code in this repository: MIT. `original/` retains Paul Falstad's original
copyright and is included for reference and attribution.
