# Changelog

All notable changes to Physica are recorded here.

## Unreleased

## 0.4.0 — Spatial mechanics preview

- Added rolling and torsion experiments, torque-free and heavy rigid-body tops, rotating-platform motion and a bounded linear Foucault model, with SI observations and documented approximation limits.
- Added Newtonian two-body, hyperbolic scattering, planar three-body and restricted rotating three-body experiments, exact/reference channels and singular-configuration guards.
- Added an observation-only CPU perspective view with orbit/pan/zoom/picking, trails, SI vectors, principal axes and world inertia tensors; retained the independent 2D/headless path.
- Added compact full-recording CSV with declared first-row metadata inheritance, dimensional SI validation, bounded solver metadata and rejection of empty observation samples.
- Added independent analytical/high-precision fixtures and full-horizon project/worker/CSV workflow checks. Native/release evidence is recorded in the milestone report.

## 0.3.0 — Planar sandbox preview

- Added bounded points/disks, springs/rods/threads/hinges and constant external forces with explicit SI authoring metadata and strict schema-3 migration.
- Added a worker-owned first-order contact/constraint solver with transactional activation/steps, finite geometry guards and separately labelled impulse/projection diagnostics.
- Added object creation/deletion, SI inspector, drag/multiselect, compound Undo/Redo, rulers/protractors/probes, observed force/velocity/acceleration vectors, trajectories, plots and full state/continuous CSV.
- Fixed stale-run export after scene opening, loaded timestep clamping, and dimensionally inconsistent CSV metadata. Independent reviews and native save/reopen/export evidence cover the documented planar scope.

## 0.2.0 — Classical mechanics preview

- Added eight distinct simulated experiments: uniform-gravity projectile, linear/quadratic drag, sliding incline, Atwood machine, double pendulum, coupled oscillators and finite-compliance elastic contact.
- Added semi-implicit Euler, velocity Verlet, synchronized leapfrog and adaptive Dormand–Prince RK5(4), with explicit model compatibility, SI component tolerances and local step diagnostics.
- Added observed-data world views, trajectories, velocity/acceleration vectors, unit-bearing observable selection, x/y phase portraits and analytical overlays where available.
- Added schema 2 solver persistence and explicit schema 1 migration to RK4. Enabled correctly rounded JSON float parsing after an exact save/reopen regression exposed a one-ULP change.
- Added eight runnable mechanics projects, independent numerical/scientific review and complete worker/project/CSV workflow checks. This preview does not include the later universal sandbox or stable v1 scope.

## 0.1.0 — First preview

- Added harmonic, damped and driven spring oscillators with seven typed SI parameters and twelve observables, independently reviewed analytical references and finite-horizon numerical checks.
- Added experiment selection, transactional model/project switching, observation-driven spring visualization, and separate motion, energy and power plot choices.
- Fixed an acknowledgement/stale-preview race that could replace accepted project inputs before saving.
- Supplied three runnable oscillator projects, full-recording project/worker/CSV integration tests and actual native Linux acceptance evidence.
- Prepared an unsigned Linux ARM64 prerelease package with guides, examples, dependency notices and SHA-256 checksums. Other-platform and stable-release gates remain open.
- Fit long pendulums, refit accepted length changes and adapt fitted views to canvas resizing while preserving manual navigation.
- Added selectable angle/angular-velocity and energy plots with the model-published small-angle analytical comparison.
- Moved native dialogs and project I/O to background workers; preserve drafts across delayed acknowledgements and preserve loaded identity and optional step limits.
- Reject invalid CSV reproducibility metadata and unresolved linear-fit covariance underflow; close the five recovery review findings.
- Created the Rust workspace and initial architecture/scientific quality contracts.
- Added the native pendulum workbench, parameter/timestep editing, run controls, pan/zoom/trail, separate angle and energy plots, model notes and JSON project workflow.
- Added full-recording CSV export with units, dimensions, simulated provenance, solver/model versions and SI parameters.
- Hardened runtime transactions, command acknowledgements, reset generations, recording limits, project replacement and bounded loading.
- Corrected pendulum reference precision near the separatrix, extreme scale handling, small-angle energy evaluation and RK4 stage-time validation.
- Added numerical/reference, file failure/concurrency and UI/headless workflow tests. Independent gate status is tracked in `.planning/tasks.json` and `NIGHTLY_REPORT.md`.
