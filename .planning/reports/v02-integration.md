# Milestone 0.2 integration acceptance

Owner: Agent00, integration branch `integrate/v1-road`, 2026-12-11.
Dependencies: V1-NUM-02, V1-MECH-02 and V1-WORKBENCH-02. Paths: core,
integrators, classical, runtime, project, UI, mechanics examples/docs and release
packaging; the existing isolated implementer commits/worktrees are retained.
Independent review: `v1-scientific-review.md` and `v02-review-followup.md`.

## Delivered and checked

Eight distinct models add projectile, linear/quadratic drag, incline, Atwood,
double pendulum, coupled springs and finite-compliance contact. The original
pendulum/oscillator remain. Five total numerical choices include four new
methods, selected only through explicit compatibility metadata. Schema 2 keeps
solver controls and component SI tolerances; schema 1 loads its original RK4.
`float_roundtrip` preserves authored f64 parameter bits on JSON reopen.

Every mechanics model is exercised by the integration workflows through edit,
worker stepping, compatible/incompatible solvers, file save/reopen and full CSV.
Analytical/reference/convergence assertions cover each model; the double
pendulum additionally uses the independent reviewer's mass-matrix reference.
Generic drawings, trajectories, velocity/acceleration vectors, plot selectors
and x/vx or y/vy phase portraits read typed SI observations only.

Recovered native evidence in `.planning/evidence/v02/` covers all eight actual
model windows, motion, trajectories and plots. The system-dialog save/reopen
and CSV export journey was performed with the projectile on the optimized
0.2.0 executable. Its independently parsed CSV has 95 samples, 1235 rows and
last time 0.188 s; x=4t and y=1+6t-9.81t²/2 agree within 1e-10 m. Solver JSON,
SI values, version 0.2.0 and simulated provenance were checked. The CSV digest
is `06fad40c0697ff24a33f423118ad2b8c731d94534f09311714be0e12a7cf127e`.
Native per-model captures complement the automated per-model file workflows;
we do not infer eight separate native dialog journeys from one export.

## Gates

The preceding session passed targeted core/integrator/classical/runtime/project
checks, the independent exact-rational Dormand–Prince order checker, full
workspace gates and all 185 optimized workspace tests. Recovery verified the
retained source identities and reran final cached gates with stable Rust and
one Cargo process at a time, `-j 2`:

- `cargo fmt --all -- --check`: PASS.
- `cargo test --workspace --locked -j 2`: PASS, 185 tests, zero failures.
- `cargo clippy --workspace --all-targets --locked -j 2 -- -D warnings`: PASS.
- `cargo build -p physica-ui --release --locked -j 2`: PASS.
- Scientific follow-up checks changed presentation/release-version identities;
  original reviewed physics/numerical source files retain their hashes.

The retained optimized native acceptance remains applicable to this unchanged
binary. Archive extraction, final source identity, licenses, checksums and remote
download verification belong to `v02-publication.md`; publication is pending
until that report records actual results.

## Limits

This is an unsigned Linux ARM64 scientific preview, not complete v1.0. Only the
documented native host is accepted. Earlier hosted-platform CI results predate
this milestone and are not claimed for these changed sources. No arbitrary-step
energy/momentum preservation, global adaptive accuracy, long chaotic trajectory
identity or cross-platform bitwise equality is claimed. Projectiles have no
ground event, incline excludes stopping/stiction, and contact is compliant rather
than rigid impact. All observations/reference data are simulated.
