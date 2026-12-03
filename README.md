# qmatom

**Live:** <https://brainrake.github.io/qmatom/>

![qmatom](docs/screenshot.webp)

A rewrite of **Paul Falstad's [Hydrogen Atom Orbital Viewer](https://www.falstad.com/qmatom/)**
— the Java applet that raytraces hydrogenic wavefunctions in 3-D — as a
Rust + egui application that runs natively and in the browser.

Original: [applet](https://www.falstad.com/qmatom/) ·
[source archive](https://web.archive.org/web/20160423080242/http://www.falstad.com/qmatom/qmatom.zip)
(archived copy; the original files are not redistributed here).

Hydrogen-like orbitals ψₙₗₘ with the original's conventions (Bransden radial
series, Condon–Shortley phase, tesseral real orbitals), raytraced per pixel
into a phase-colored image (OKLCH hue wheel).

- real and complex orbitals, n = 1…16
- orbital combinations
- alternate bases: Lx / Ly / cubic-f, sp / sp² / sp³ hybrids
- time evolution
- X / Y / Z slicing
- mouse orbit and pattern rotation
- autoscaling
- energy, angular-momentum and radial charts
- phasor amplitude editor

## Run

```sh
nix run github:brainrake/qmatom
```

## Develop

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
python3 scripts/serve.py app 8734   # http://127.0.0.1:8734/
```

**Tests:**

```sh
cargo test -p qmatom-core -p qmatom
```

**Lint and format:**

```sh
cargo fmt --all
cargo clippy -p qmatom-core -p qmatom --all-targets
```

`.github/workflows/pages.yml` deploys the wasm build to GitHub Pages on every
push to `main`.

## Credits

The application, its physics conventions, rendering algorithm and original
source are due to **Paul Falstad** — <https://www.falstad.com/qmatom/>
(© 2002). The original applet credits its raytracing approach to *Atom in a
Box* by Dean Dauger. The original applet and its source are not redistributed
here; see the link above.

Assisted-by: deepseek/deepseek-v4.1-flash-1017 (omp coding agent).

## License

MIT — see [LICENSE](LICENSE).
