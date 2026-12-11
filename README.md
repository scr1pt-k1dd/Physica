# Physica

Physica is an interactive desktop environment for physical simulations. Author planar scenes with points, disks, links and forces, or run twenty mathematical experiments, including pendulums, mechanics, rotation, reference frames and gravity, edit SI parameters, inspect motion and plots, save projects, and export complete scientific recordings as CSV. All results are labelled as simulated data.

![Driven oscillator workbench](docs/verification/oscillator-driven-wide.png)

## Planar sandbox preview

Download the [0.4.0 preview release](https://github.com/scr1pt-k1dd/Physica/releases/tag/v0.4.0), including the Linux ARM64 package and SHA-256 checksums.

Version 0.4.0 is a prerelease. The available native package targets **Linux ARM64 (aarch64)** and is tested on the documented Arch Linux/Wayland host. It requires a graphical session and the system graphics libraries; it is not a universal Linux binary. Other platforms can build from source, but their native execution has not been verified here.

Extract the release archive, then launch `./physica-ui` from its directory. Read the included `INSTALL.md` for requirements and [release notes](docs/releases/v0.4.0.md) for verification and limitations. Ready-to-open projects are in [`examples/oscillators/`](examples/oscillators/), [`examples/mechanics/`](examples/mechanics/), [`examples/spatial/`](examples/spatial/) and [`examples/scenes/`](examples/scenes/). Choose **SCENE EDITOR** (Ctrl+E) for scenes; read the [sandbox guide](docs/SANDBOX.md).

## Goals

- Physics and numerical methods run without a GUI or GPU.
- A simulation worker owns mutable run state; the UI sends commands and displays immutable snapshots.
- Models expose explicit parameter, state, observable, unit, and numerical-method metadata.
- Results record the model and solver configuration and are labelled as simulated data.
- Scientific claims are supported by independent verification, analytical references, and documented error budgets.

## Development

Install the stable Rust toolchain listed by `rust-version` in the root `Cargo.toml`. Then run:

```sh
cargo fmt --all -- --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p physica-ui
```

On Linux, the native UI uses eframe/winit; Wayland and X11 development packages and a usable graphics driver are required. Headless tests do not require a display or GPU.

## Project status

The built-in experiments, five ODE methods and dedicated planar scene method have scoped independent scientific/source reviews. See the [0.4 integration evidence](.planning/reports/v04-integration.md) for executed checks and native spatial workflows. The full v1.0 scope (40 distinct experiments, scene sandbox, ten labs and scientific workbench) is defined in [release criteria](docs/V1_RELEASE_CRITERIA.md). Remaining work is tracked in [`.planning/STATE.md`](.planning/STATE.md) and [`NIGHTLY_REPORT.md`](NIGHTLY_REPORT.md). See [`DEVELOPMENT.md`](DEVELOPMENT.md) for contributor guidance.

See the [workbench guide](docs/USER_GUIDE.md) for controls, project semantics and
the difference between graph previews and complete scientific recordings.

## License

Physica is available under either the [MIT license](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE), as declared by the workspace. Dependencies retain their own licenses; binary packages include their notices.
