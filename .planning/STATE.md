# Current project state

## Milestone 0.4 accepted locally — 2026-12-11

All ten new models passed native run/pause, 2D/3D, observed plots and declared
reference channels. Camera orbit/pan/zoom, body picking and Fit passed. Heavy-top
10-second save/reopen/full CSV has independent numerical/data acceptance; Kepler
mass edit/Apply/run/save/reopen/resave passed with byte-identical authored file
(SHA-256 dc106f878f7bb74bcee5891052e8b7949e0dd73b4db7c25b9874cc53c57feef2).
All 35 independently reviewed source hashes still match. Final debug/optimized
268 tests, fmt, Clippy and native optimized build are retained unchanged.
Accepted distinct inventory is 19/40 experiments, 0/10 labs. Delivered scattering
is excluded from that count pending mathematical identity review against Kepler.
Next: commit final UI/docs/version, post-integration gates, package exact commit,
publish/download-verify v0.4.0, then shared hooks and model integration for 0.5.
See reports/v04-integration.md; historical checkpoints below are superseded.


## Milestone 0.4 freeze checks — 2026-12-11

Ten models have independently reviewed source and eight independent production
regressions. Debug/optimized workspace tests pass (268), fmt and Clippy pass;
actual shipped spatial project/worker/full CSV workflows pass. Optimized native
heavy-top ten-second CSV independently matches its separate reference. Remaining:
finish other-model 2D/3D/picking/file native acceptance, commit accepted groups,
package/tag/publish/download verify, then 0.5. Inventory remains 10/40 experiments,
0/10 labs until acceptance. See reports/v04-integration.md.


## Milestone 0.4 model integration in progress — 2026-12-11

Reviewed rotation and gravity modules integrated as 873e15f/2e2bd31. Frames,
catalogue and spatial presentation are preserved locally. Root classical tests
pass: 77 unit, eight existing scene and seven independently authored 0.4 tests.
Complete extended project/worker/CSV workflow is running; final workspace/native
acceptance remains. See `.planning/reports/v04-integration.md`. Accepted inventory
remains 10/40 distinct experiments and 0/10 labs; v0.3.0 is published.

## Milestone 0.3 published — 2026-12-11

[Physica v0.3.0](https://github.com/scr1pt-k1dd/Physica/releases/tag/v0.3.0)
is published as a prerelease from 25bddfe. Both fresh downloads match local and
GitHub digests. V1-GATE-03 is complete; retained 232-test, review and native gates
are unchanged. Publication evidence: `.planning/reports/v03-publication.md`.
Next: approve 0.4 model/observation ownership and implement rotation, rotating
frames, gravity and spatial presentation. Full v1 remains incomplete (10/40
accepted experiments, 0/10 labs). Historical next-action statements below are
superseded by this checkpoint.

## 0.3 sandbox accepted locally; release gates in progress — 2026-12-11

Scene schema-3, bounded planar physics/stepping, worker lifecycle, editor and
measurements are integrated in this isolated worktree. Independent document,
physics and final integration reviews found no remaining scoped blocker after
four boundary/UI fixes. All 231 existing workspace tests, all-target Clippy,
formatting and a shipped-scenes reference/export test pass (232 tests total).
Native create/drag/Undo/Redo/multiselect/ruler/protractor/inspector/save/reopen,
activation/run/pause and full CSV are accepted at 737 and 1488 logical widths.
The 132-sample/4884-row export matches the vertical spring reference over 1.31 s;
native resave is byte-identical. See `.planning/reports/v03-integration.md`.

Optimized workspace tests (232), Clippy, build and native unequal-disk impact
smoke pass. Persistence/core integration committed as c19f903 and dynamics/runtime as
2fd9450; post-integration 232 debug workspace tests pass. Scene/editor/measurement
tasks are accepted. Final UI/docs/version integration is ready; next package
exact 0.3.0 source, publish and verify assets.
V1-GATE-03 remains in progress. v0.2.0 is still the latest published milestone;
10/40 distinct experiments and 0/10 labs remain the accepted inventory.

## 0.3 authored domain integrated — 2026-12-11

Approved `.planning/contracts/scene-authoring.md` after independent review.
Imported the unchanged isolated core scene implementation from `67c41af`:
points/disks, four link kinds, forces, stable IDs and finite/count/reference
validation. Ten core tests and all-target core Clippy pass after integration.
V1-SCENE-03 remains in progress: strict schema-3 persistence is being implemented
in `Physica-documents`, while the independent reviewer specifies the separate
scene-stepping contract. No scene dynamics/editor completion is claimed.


## Milestone 0.2 published — 2026-12-11

[Physica v0.2.0](https://github.com/scr1pt-k1dd/Physica/releases/tag/v0.2.0) is published as a prerelease. Tag source `a1c73eb`; both downloaded assets match local and GitHub hashes. Package needs Linux ARM64/glibc 2.43 and graphical libraries. See `.planning/reports/v02-publication.md`. V1-GATE-02 is complete; current next action is 0.3 scene authoring/persistence under the integration-owner-approved contract.


## Recovered Milestone 0.2 acceptance — 2026-12-11

Eight mechanics experiments and four new numerical methods are integrated locally;
10 distinct experiments now have accepted scoped evidence, with 0/10 labs.
Final cached formatting, 185 workspace tests, all-target Clippy and optimized
native build pass. Existing per-model native captures and projectile system-dialog
save/reopen/CSV evidence are retained, with exact scope in
`.planning/reports/v02-integration.md`. Independent scientific follow-up reconciles
the final presentation and release-version changes. The original implementer
worktrees and all existing changes are preserved.

Next concrete step: commit the accepted 0.2 source/docs, package that exact commit
with the tested ARM64 binary, extract/check, publish v0.2.0 prerelease and verify
fresh downloads. Then immediately approve/reconcile the retained 0.3 scene
contracts and integrate authoring/persistence. Full v1 remains incomplete.
`codex-auto` session-fork/recovery passes 15 simulated checks and two native forks;
all invocations retain the explicitly authorized bypass flag and saved cwd.


## Autonomous v1 continuation — 2026-12-11

Canonical repository is https://github.com/scr1pt-k1dd/Physica; `origin` points there, `old-origin` retains the former account. `integrate/v1-road` tracks `origin/integrate/v1-road`. `gh` API identity and ADMIN access are confirmed inside Codex. Preview v0.1.0 is published in the new repository with the original archive and checksum assets; freshly downloaded files match recorded digests. No production code/tag was changed for that copy.

The full user-authorized v1 scope supersedes historical reduced stable targets. Criteria, gap analysis, execution plan, 42 candidate experiment identities and ten lab identities are recorded; 79 tasks validate with acyclic dependencies. Only two distinct experiments currently have accepted evidence, and no lab does. A read-only architecture/science reviewer checked scope coverage. Two coding agents implement V1-NUM-02 and V1-MECH-02 in isolated numerics/mechanics worktrees; root owns workbench integration. Cargo is serialized with `-j 2`.

CI 48816364004 completed Linux x86_64 and Windows x86_64 workspace test/Clippy/build plus WASM kernel compilation. The macOS job did not acquire a hosted ARM64 runner (capacity annotation), with no source failure. Failed job rerun was requested; native GUI execution on those hosted platforms is not established. Infrastructure does not block kernel work.

Next: integrate four new solvers with explicit mechanical suitability, eight real mechanics models, solver persistence/migration and generic observed-data views/plots. Review numerical/model changes in batches, complete focused checks then workspace gates/native smoke. Commit/push each verified group. At completed milestones update version/CHANGELOG/tag/prerelease with only tested binary assets. Continue immediately until all v1 criteria or a recorded technical session limit; an empty ready queue is never completion.


**Updated:** 2026-12-11. **Phase:** Wave 2 and the Wave 3 oscillator scenario accepted on the tested Linux host; broader Wave 3 remains planned. **Git:** oscillator checkpoint `b62e2aa` fast-forwarded into the original `/home/convulsive/Documents/Default Project` checkout on `integrate/session-recovery`; its README edit is preserved byte-for-byte. Integration worktree/branch retained. **Build:** Rust 1.100.1; post-merge 144 workspace tests (141 unit + three integration), formatting, registry validation, workspace all-target Clippy and native debug build all pass in the original checkout. Independent scientific/final source reviews and actual three-preset desktop exports pass.

**GitHub preview:** GH-RELEASE-01 completed: https://github.com/jxzrx/Physica/releases/tag/v0.1.0. Public repository default branch is `main`; annotated release tag peels to `3a347f5`. The unsigned Linux ARM64 archive and SHA256SUMS were uploaded, downloaded again and verified against local hashes. Optimized native build, all 144 optimized tests, formatting, Clippy, native open/run/render smoke and archive gates pass. Production code is unchanged. GitHub hosted CI could not execute any step because the account is locked by a billing issue; other-platform execution remains unverified. Release worktree: `/tmp/opencode/physica-release-0.1.0`, branch `release/0.1.0`; final package: `dist/v0.1.0-final/`. Publication report: `.planning/reports/github-release.md`. Original README edit remains intact. This supersedes earlier statements about an unpublished release.

## Environment

**Latest account/session recovery (2026-12-11):** the completed device-login log records `scr1pt-k1dd`, which the CLI reports as active. Current GitHub API requests fail at DNS resolution, so access/scopes/permissions cannot be verified and no remote changes were made. The old temporary release worktree and package archive are absent. Source checkpoint `3ef63e6` is restored at `/home/convulsive/Documents/Physica-release` on `resume/github-account`; the retained optimized binary matches its recorded SHA-256. The original README edit is unchanged. This supersedes the temporary paths and local package availability above. See [account recovery](reports/github-account-recovery.md).

- Linux aarch64, 6 CPUs, 5.8 GiB RAM, about 45 GiB free at session start; Wayland + X11. Vulkan and GTK4 pkg-config entries exist.
- No passwordless sudo; do not expect to install host packages through pacman in an unattended run.
- `/home/convulsive/Documents/Default Project` started empty, with no pre-existing user source to preserve.

## Verified research

- Published egui manifests: eframe 0.38 requires egui 0.38; egui_plot 0.39 requires egui 0.38; egui-wgpu 0.38 expects WGPU 30.x. Workspace compilation and native Linux execution have passed.
- Rapier 0.36.1 has distinct dimension/precision crates and uses nalgebra 0.35; only rigid body/contact role in product.
- Independent scientists recommend separate capabilities for ODE/PDE/contact/stochastic, scoped reproducibility and analytical/convergence tests.
- Independent architecture review recommends one owner worker, bounded channels, no UI blocking, separate checkpoint/project/undo, JSON v1 and optional GPU/WASM.

## Current implementation

- `physica-core`: typed parameter/model metadata, each parameter carries SI value + canonical unit + seven-base-dimension exponents, ODE/observable/provenance contracts and finite/domain validation.
- `physica-integrators`: fixed-step RK4, typed diagnostics, exponential analytic refinement test.
- `physica-classical`: nonlinear simple pendulum with energy observables and AGM finite-amplitude period reference; recovered spring oscillator `eeb6750` implements harmonic/damped/driven equations, seven SI parameters and twelve observables. Its 22 tests pass; independent Agent12 science/source review is integrated as `49ed37f`, with no blocker in the documented headless scope.
- PEND-COMP-01 integrated as `e44d56a`: sixth `small_angle_reference` observable is computed in the model. Plot selectors/overlay integrated as `0ddfae0`. Independent scoped science/source review `7e67159` recovered and integrated as `9a76f2d`; no blocker found in its tested scope.
- `physica-runtime`: transactional configuration and observations, shared immutable state/samples, bounded queues, request/completion IDs, reset generations, 64 MiB retained-output budget and a full-recording request separate from previews.
- `physica-analysis`: common observation extraction, linear least-squares and RustFFT amplitude spectrum tests.
- `physica-project`: strict versioned JSON DTO, 8 MiB input cap, model validation, sibling-temp save, round-trip/unknown-field tests.
- Supported-model project dispatch and three hand-authored oscillator example files are integrated. Both full-horizon oscillator workflow tests pass (2001/2001/4001 samples, 12 channels each), including file round trips, worker recording/replay and CSV; core/integrators/classical also pass the WASM compile check. Native open/save/full-recording CSV for all three documented examples passed on the final binary.
- `physica-ui`: native workbench with parameter/timestep editing, worker controls, pan/zoom/grid/trajectory, separate angle/energy plots, model notes, JSON open/save and full-recording CSV. Dialogs and disk work run off the UI thread; open commits identity/path only after worker acknowledgement. Optional step limits and loaded project identity survive save/reopen.
- Oscillator catalog, metadata-driven drafts, observation-only spring schematic and unit-separated motion/energy/power selectors are integrated. B1 fixed in `c832cc7`: previews cannot overwrite authored configuration after acknowledgement. Final independent review `a3d8c9e` integrated as `73254f6`; no remaining source blocker in its scope. Native compact titles and Net/W selection fit at 737×926 and 1488×926. Evidence: `.planning/reports/oscillator-native-acceptance.md` and committed captures.
- VIEW-FIT-01 integrated as `6794291`: finite f64 camera scaling without the old 8 points/m floor, automatic fitting on accepted length changes and fitted resizing, manual navigation retained otherwise. Independent source/arithmetic review integrated as `a35eba4`; no blocker found. Regression frames exercise 1 → 100 → 0.5 m and actual drag/scroll/Fit inputs.

## Current contracts / ownership

See `docs/ARCHITECTURE.md`, `docs/PHYSICS_CONVENTIONS.md`, `docs/NUMERICAL_METHODS.md`, `.planning/tasks.json`. Root workspace/lockfile/API contract integration owner: Agent 00. Model: Agent 03. Integrators/core: Agent 02. Runtime: Agent 05. Project schema: Agent 10. UI: Agent 07/06 only through data contract. Physics review: Agent 12 independent from model author.

## Immediate next steps

1. OSC-MODEL-01 is verified; OSC-SCENARIO-01 is completed and merged, with all post-merge checks passing. No agent task, review or scenario acceptance check remains pending. Detailed evidence is in `.planning/reports/oscillator-integration-gate.md` and `oscillator-native-acceptance.md`.
2. The next scenario needs its own accepted contract/task before implementation. Remaining mechanics/editor work is still planned; do not infer completion of Wave 3 from oscillator acceptance. Keep Cargo builds serialized.
3. GH-RELEASE-01 is complete for `jxzrx/Physica`. New-account continuation is blocked by current GitHub network/DNS access; verify `scr1pt-k1dd` through the API when reachable. Signing in does not change repository ownership or its owner's recorded billing lock. GitHub CI run 48808443435 executed no steps. Other native platforms and broader stable-release gates remain unverified.
4. Cooling is a separate proposed contract; avoid starting multiple unfinished scenarios.

## Recovery checkpoint

- Latest integrated reports: `30b41db` final independent review; `544b572` follow-up. UI fix integrated as `f281521`; oscillator research as `27cd30c`.
- REC-01–05 are closed for their concrete reproductions. Source hashes, independent reasoning and limitations are in `.planning/reports/recovery-final-review.md`.
- Actual Wayland save, reopen, CSV success and dialog cancellation passed. The UI and plots continued updating with Open visible (32.58 → 61.05 simulated seconds). Export parsed independently: 1473 samples, 7365 rows, 0–14.72 s, correct SI parameter JSON and simulated labels.
- Detailed acceptance: `.planning/reports/pendulum-integration-gate.md`. A later maximized capture showed another terminal and is not accepted as Physica visual evidence. The app exited successfully during server restart.
- Final local Wave 2 checkpoint: 103 unit tests + 1 scientific workflow integration test pass, as do formatting, workspace clippy and native build. Live angle/reference and angular-velocity histories were displayed. The corrected native 100 m scene fits at 717×926 and 1478×926 window sizes; opening 0.5 m refits. Independent comparison and camera reports are integrated.
- SLICE-04 and OSC-SCENARIO-01 are accepted for the documented native Linux workflows. Oscillator independent science/source gates and full-preset desktop file/CSV journeys are complete. This is not a stable release or verification of other platforms.

## Known blockers / claims

- System package installation is blocked by sudo authentication. Avoid asserting a UI dependency failure until Cargo says what is missing.
- Non-UI command passed after explicit-dimension DTO and pendulum-period convergence changes: `CARGO_BUILD_JOBS=2 cargo test -j 2 -p physica-core -p physica-integrators -p physica-classical -p physica-runtime -p physica-analysis -p physica-project` (15 unit tests plus doctests).
- Non-UI clippy passed: `CARGO_BUILD_JOBS=2 cargo clippy -j 2 -p physica-core -p physica-integrators -p physica-classical -p physica-runtime -p physica-analysis -p physica-project --all-targets -- -D warnings`.
- Native debug UI and the tested Wayland file workflow pass. Plot selection, analytical comparison and 100 m camera fitting are integrated and accepted in their documented scope. The optimized executable build/test/native-smoke and local archive gates pass; the 0.1.0 prerelease and both remote assets are verified. Hosted CI cannot start due to the account billing lock. Other-OS execution and signing remain unverified.
- Worktree parallelism should be limited to at most 2 active code agents, no concurrent Cargo compilation. Leave wide review/research tasks independent.

Model/frame integration committed as e8b907a; post-integration classical tests
pass and source is pushed. Compact CSV/SI parser integration now joins that
reviewed boundary; both CSV policies and the 4096/4097 tolerance limit pass.
