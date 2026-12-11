# Physica v1.0 release criteria

This is the mandatory stable-release scope authorized on 2026-12-11. It supersedes earlier P1/P2/P3 reductions in PRODUCT and ROADMAP. Neither an empty ready queue nor passing a small test suite establishes v1.0.

| Gate | Required outcome | Acceptance evidence |
| --- | --- | --- |
| EXP | At least 40 mathematically distinct interactive experiments covering kinematics, dynamics, oscillations, rotation, noninertial frames, gravity, waves, electrodynamics, thermodynamics, optics and chaos | Inventory with equations, units, finite domains, assumptions/references, analytical/numerical tests, independent batch science review and actual end-to-end UI/project/plot/export workflow |
| NUM | RK4, semi-implicit Euler, velocity Verlet, leapfrog and adaptive RK; valid compatibility, step/tolerance/error controls | Analytical/refinement and invalid-combination tests; accepted/rejected adaptive diagnostics; solver/provenance round trip |
| EDIT | Universal scene editor usable without selecting a preset | Point masses/rigid bodies; springs/rods/threads/hinges; external forces/contact; create/delete/inspect/drag/multiselect; undo/redo; save/reopen; measurement tools |
| VIS | Scientific 2D and spatial 3D visualization | Velocity/force/acceleration vectors, trajectories, vector fields, phase portraits, frequency spectra, heatmaps, inertia tensors/principal axes and analytical comparison; unit-bearing legends and native reviewed captures |
| ANALYSIS | Linear/nonlinear least squares, FFT, statistics, differentiation/quadrature, uncertainty propagation, safe expressions and user ODE | Independent numerical fixtures, dimensional/provenance retention, bounded malformed-input handling and functional analysis UI |
| LAB | At least 10 complete virtual labs | Procedures, calibrated simulated instruments, noise and resolution, seeded measurement series, tables/uncertainties/analysis and report export; visibly simulated data throughout |
| UX | Coherent OLED Dark Mono workbench in Russian and English | Catalogue/viewport/tree/inspector/configurable panels/project tabs/palette/shortcuts/help; narrow/wide native and keyboard journeys |
| DATA | Versioned `.physica`, CSV/JSON/SVG/PNG/LaTeX/Markdown; PDF when a reliable generation path exists | Round trips/migrations, output parsing/rendering, escaped reporting content, units/provenance; evaluated PDF mechanism and documented outcome |
| RECOVERY | Autosave and crash recovery | Injected interruption never corrupts original; valid recovery is discoverable; authored documents distinguished from dynamic checkpoints |
| QUALITY | Automated and independent acceptance, no known critical defect | Full workspace fmt/tests/clippy; risk-based science/architecture reviews; hostile-input/lifecycle tests; representative profiling and limits |
| PLATFORMS | Tested artifacts for every platform claimed supported | Actual build/test and native launch/workflow evidence; Linux/macOS/Windows target matrix; unavailable execution is explicitly unverified |
| RELEASE | Stable v1.0.0 only after every mandatory gate passes | Version/changelog/model/lab/user docs, notices, immutable tag/source, tested binary hashes and independent final signoff, downloaded asset verification |

## Counting and evidence rules

A renamed model or initial-condition/parameter preset is not a new experiment. Catalogue entries and model tests alone do not qualify: each accepted experiment needs real math, editable parameters, visualization, observables/plots, discoverable model documentation, automated verification and an exercised workflow. Reports name exact source and verification scope. Reuse valid evidence for unchanged blobs; repeat checks when changes, failures or unresolved concerns justify them.

Do not weaken numerical assertions, hide unsupported solver combinations or silently reduce this scope to close tasks. An unavailable platform, blocked publication or exhausted queue causes alternate independent work and further decomposition, not a success claim. Final acceptance is independent from implementation.
