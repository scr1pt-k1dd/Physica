# Physica development report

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


**Run started:** 2026-12-11. **Status:** first GitHub prerelease published; broader product/stable-release development remains in progress.

## Current verified checkpoint

- Account/session recovery: completed device-login output records `scr1pt-k1dd`; CLI reports it active. Current GitHub API requests fail at DNS resolution, so present access/scopes/permissions and new-account publication/CI remain unverified. Restored source checkpoint `3ef63e6` into permanent worktree `/home/convulsive/Documents/Physica-release` on `resume/github-account`. The old temporary worktree/archive are gone; the retained optimized binary and original README edit match their recorded hashes. No remote changes were made. See `.planning/reports/github-account-recovery.md`; this supersedes older local artifact/path availability below.
- GH-RELEASE-01 completed: [Physica 0.1.0 preview](https://github.com/jxzrx/Physica/releases/tag/v0.1.0), tag source `3a347f5`. Optimized Linux ARM64 build, all 144 optimized workspace tests, formatting, Clippy, native smoke and archive extraction/content/license checks pass. Uploaded archive and SHA256SUMS were downloaded again and match local/GitHub SHA-256 digests. Archive requires glibc 2.43; package is in `dist/v0.1.0-final/`. Hosted CI run 48808443435 executed no steps: GitHub reports the account is locked by a billing issue. See `.planning/reports/github-release.md`. Original README edit remains intact; broader stable/cross-platform/performance gates remain open. This supersedes earlier unpublished-release statements.
- OSC-SCENARIO-01 is accepted for the tested Linux/Wayland workflow. Harmonic, damped and driven selection, generic drafts, transactional projects, read-only schematic and unit-correct plots are implemented. Broader Wave 3 editor/mechanics and release gates remain separate.
- Checkpoint `b62e2aa` was fast-forwarded into the original checkout on `integrate/session-recovery`. All 144 workspace tests, formatting, 26-task registry validation, workspace all-target Clippy, native debug build and whitespace checks passed there after the merge. The existing README edit is preserved byte-for-byte. Source/test blobs still match the final independent review; no scenario acceptance work remains pending.
- B1 correction `c832cc7` keeps drafts independent of preview snapshots. Its deterministic regression failed on the original behavior, then passed with parameters/timestep/None/Some/path/identity and actual save/reload preserved. Final independent review `a3d8c9e`, integrated as `73254f6`, closes B1 for the exact production source; historical request-changes report `8001afe` is retained.
- Final rebuilt native process 43324 opened/saved all three documented example projects and exported their completed runs through actual dialogs: 2001/2001/4001 samples and 24012/24012/48012 rows. Every row passed independent finite/SI/schema/parameter/provenance checks. Actual Net selection showed a separate W axis; compact titles fit at 737×926 and 1488×926. Durable captures and hashes: `.planning/reports/oscillator-native-acceptance.md`.
- OSC-MODEL-01 independent Agent12 review integrated as `49ed37f`: separate derivations and a 75-digit matrix-exponential reference pass for the documented headless scope. All 38 classical tests include 22 oscillator cases with unchanged budgets; unforced refinement ratios 15.98–17.36 and resonant 20 s maxima below 1.30e-7 m / 5.26e-7 m/s.
- Supported-model dispatch, all three runnable examples and full-recording worker/file/CSV integration tests are complete. All 25 project tests pass with strict SI/provenance/schema/size checks. Core/integrators/classical WASM compilation passes; no browser runtime is claimed. Keep Cargo builds serialized with `-j 2`.
- Final local Wave 2 checkpoint: 104 workspace tests (103 unit + 1 integration), formatting, workspace clippy and native debug build passed after the camera correction. Independent comparison/source report `7e67159` is integrated as `9a76f2d`.
- User-reported L=100 m camera defect fixed by `6794291`; independent camera report integrated as `a35eba4`. Native 100 m scene fits narrow and wide windows; opening 0.5 m refits automatically. Actual egui regression inputs cover manual drag/zoom, Fit and canvas resizing. Original worktree's README edit is preserved.
- Analytical reference integration `e44d56a` and plot selection `0ddfae0` publish the sixth full-recording observable and use separate bounded histories with matching axes.
- Task registry validation is reproducible with `python3 scripts/check_planning.py`: 26 unique tasks, required ownership/acceptance fields and acyclic dependencies. Manual malformed-registry probes rejected cycles, unknown/duplicate IDs, missing owners and path traversal.
- Final recovery integration: 87 workspace tests (86 unit + 1 integration), formatting, clippy with warnings denied and native debug UI build passed. Core/integrators/classical/analysis also compiled for wasm32-unknown-unknown.
- Independent final review closed REC-01–05 for their named reproductions. See `.planning/reports/recovery-final-review.md`; earlier FAIL reports are historical and superseded only for those rechecked claims.
- Native Wayland project save/reopen and CSV export succeeded through actual dialogs. CSV independently parsed as 1473 samples / 7365 rows over 0–14.72 s. With Open still visible, simulation/plots advanced from 32.58 to 61.05 s. Cancellation returned control; no unresponsive warning occurred in this run.
- Wave 2 and the oscillator scenario are accepted for the documented native Linux workflows. All oscillator handoffs/reviews are integrated; no scenario agent is still running. Cooling remains a separate proposed contract.
- This section supersedes stale next-action/build-status statements in the historical log below. Detailed evidence: `.planning/reports/pendulum-integration-gate.md` and `.planning/reports/oscillator-integration-gate.md`.

## Session recovery / Wave 2 integration

- Recovered the exported session and preserved all unfinished source changes on `integrate/session-recovery`.
- Full workspace `cargo check` and native debug UI build succeeded; 34 tests including 10 rendering/plot tests passed before subsequent additions. Native Wayland window opened and screenshots were actually inspected. The narrow window needed responsive layout changes.
- Fixed pendulum finite-period domain, complementary-modulus precision near pi, representable extreme period scales, small-angle potential cancellation, and RK4 stage-time validation. Added a three-resolution fixed-endpoint convergence check distinct from event interpolation.
- Runtime now validates candidates before committing, correlates command completions, identifies resets by generation, shares immutable state, and exposes retained scientific output independently of coalesced previews. Added transactional/backpressure regression tests.
- Delegated persistence and analysis fixes to isolated worktrees. Imported reports and source from `bb05aba` and `4cadc70`; final Rust checks for this integration are underway. A repeat independent reviewer is checking model/integrator/runtime/UI.
- Added CSV export of full retained observations with time, units/dimensions, provenance, model/solver versions and SI parameters. UI formatting/writes use a background thread. Final interactive export verification is pending.
- Corrected an earlier review claim: current Rust `std::fs::rename` documents replacement of existing files on Windows as well as Unix. Windows execution is still untested; no custom unsafe replacement code was added.

### Verified integrations

- `cbe6886`: native pendulum workbench, hardened persistence/analysis, CSV recording export and CI workflow definitions. All 72 workspace unit tests, workspace clippy with warnings denied, and native debug UI build passed.
- `ecb165c`: repeat review findings REC-01/03 addressed with candidate capacity validation and scaled energy amplitudes; 17 targeted model/runtime tests passed. Scientific workflow integration test passed (100 steps, 101 full observations, 505 CSV data rows, same-build replay). Old reports remain available and are superseded only for explicitly rechecked claims.
- Actual Wayland run/pause interaction and moving pendulum/trail/plots observed near t=20.27 s. Synchronous file picker caused an unresponsive-app warning; this is an open UI defect assigned to an isolated file-workflow agent, not a GPU or build failure. The test app and chooser were stopped cleanly for replacement.
- Registry check: 21 unique task IDs, required fields present, no dependency cycles. CI YAML parsed; each pinned action SHA was successfully fetched from its upstream repository. Hosted CI and other-platform tests have not run.

## Initial environment and repository

- Started from an empty, non-Git project folder; initialized a local `main` Git repository.
- Rust was absent initially. Installed stable Rust 1.100.1 from the official rustup distribution for aarch64 Linux.
- Machine: 6 CPUs, about 5.8 GiB RAM. Wayland/X11, Vulkan and GTK4 libraries are present. Passwordless sudo is unavailable. No GPU rendering test has run.

## Research completed

- Independent metadata review confirmed the published egui group: eframe/egui/egui-wgpu 0.38.0, egui_plot 0.39.0, WGPU 30.x constraint; do not add WGPU 31 directly.
- Rapier 0.36.1 publishes separate f32/f64 and 2D/3D packages and is a rigid-body/contact engine, not a universal scientific integrator.
- Independent numerical review recommended separated model/stepper/observable capabilities, scoped reproducibility, analytical references, and convergence/error budgets.
- Independent runtime/review study recommended a headless core, single authoritative simulation worker, bounded command channel, latest-value immutable UI snapshots, separate project/checkpoint/undo semantics, JSON v1, and GPU/WASM as non-blocking extensions.
- Sources and repository paths: see `docs/TECH_STACK.md`, `docs/PHYSICS_CONVENTIONS.md`, and `.planning/reports/`.

## Delivered / underway

- Created workspace manifests, repository rules, development guide, architecture/product/design/numerical/test/risk documentation, task registry, and 15 self-contained agent role prompts.
- Implemented headless core, fixed-step RK4, nonlinear pendulum with finite-amplitude AGM reference, runtime session/worker, FFT/linear analysis and versioned JSON project crate.
- Next: independent physics/code review in isolated worktrees; then native shell/2D view/plot/education/project controls as a complete vertical slice.

## Tests and builds

- Non-UI foundation tests passed: `CARGO_BUILD_JOBS=2 cargo test -j 2 -p physica-core -p physica-integrators -p physica-classical -p physica-runtime -p physica-analysis -p physica-project` (15 unit tests plus doctests).
- Non-UI clippy passed: `CARGO_BUILD_JOBS=2 cargo clippy -j 2 -p physica-core -p physica-integrators -p physica-classical -p physica-runtime -p physica-analysis -p physica-project --all-targets -- -D warnings`.
- Initial test/build found and fixed a missing core re-export, latest-snapshot queue drain issue, test trait import, and a runtime test state expectation. Clippy findings were fixed, not suppressed.
- Strengthened serialized parameters to include explicit dimension exponents and canonical SI units, with transactional validation. UI snapshots now carry metadata/parameters/latest observation rather than cloning an ever-growing history.
- A first period-refinement test was too strict at adjacent steps because event-time interpolation error is nonmonotone with crossing phase; the test now compares separated step sizes (0.04 s and 0.01 s) against the finite-amplitude AGM reference and passes. This is a regression test, not independent signoff.
- Cargo dependency resolution produced a lockfile; eframe/UI package still requires compile and runtime validation. Rust install succeeded. System package installation and notarized distribution are not attempted.

## Known risks and next actions

1. First Cargo resolution/build is the first actual test of dependency compatibility and may need lockfile adjustment.
2. Keep Cargo builds serialized (`-j 2`) to respect RAM limits.
3. Resolve native Linux dependencies only when a concrete build error identifies a missing requirement; no sudo is available.
4. Independent physical review must remain separate from model implementation.
5. Update this report and `.planning/STATE.md` after each verified integration.

Model/frame integration committed as e8b907a; post-integration classical tests
pass and source is pushed. Compact CSV/SI parser integration now joins that
reviewed boundary; both CSV policies and the 4096/4097 tolerance limit pass.
