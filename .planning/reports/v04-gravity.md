# V1-GRAV-04 implementation

Owner: gravity implementer, isolated task/v04-gravity worktree, 2026-12-11.
Dependencies: approved `.planning/contracts/spatial-models.md`, existing OdeModel,
SI parameter metadata, immutable observations and mechanical solver capability.
Owned paths: gravity.rs, gravity/tests.rs, docs/experiments/gravity.md and this
report. Temporary isolated lib.rs module/export is used only for compilation;
root owns final integration. No new dependency, runtime, UI or schema edits.

Four version-1 models are implemented: classical.kepler-orbit,
classical.gravity-scattering, classical.three-body-gravity and
classical.restricted-three-body. Equations, signs, units, state order, domain
limits and references are in source and gravity.md. Two-body observations are
barycentric even though the state is relative. Scattering reuses the physical
kernel while enforcing a hyperbolic domain and exposing asymptotic deflection,
impact parameter, speed and a hyperbolic-anomaly trajectory reference. Three-body
forces are reciprocal and every body is observed. CR3BP uses physical masses/G/
separation, rotating-frame geometry and a dimensionful Jacobi diagnostic with
separately labelled effective energy. No hidden softening or unit normalization.

Boundaries reject non-finite/incorrect state and time, wrong derivative shape,
typed parameter violations, unresolved/parabolic/radial orbits, unsafe authored
periapsis and every evaluated singular separation. Inputs are immutable after
failed configuration. A finite-stage guard does not provide CCD or locate a
collision event; coarse steps may skip an encounter. CR3BP does not advertise
velocity-independent acceleration. No exact numerical invariant is claimed.

Nine implementation tests cover defaults and SI geometry; exact circular period
and fourth-order refinement; arbitrary-anomaly clockwise/counterclockwise ellipse;
hyperbolic asymptotic formula and trajectory; rotated incoming/outgoing hyperbola;
unequal-mass force reciprocity and exact equilateral rotation; physical L4;
Coriolis signs/Jacobi refinement; malformed and domain rejection.

Executed, with exclusive Cargo slot, shared target and -j 2:

- `cargo test -j 2 -p physica-classical gravity --locked -- --nocapture`: PASS,
  all nine gravity tests plus one pre-existing pendulum test matching the filter.
- `cargo clippy -j 2 -p physica-classical --all-targets --locked -- -D warnings`:
  PASS, no warning suppression.
- `rustfmt --edition 2024` on both gravity files and `git diff --check`: PASS.

Independent `spatial_science_review` checked equations, observations, signed
elliptic/hyperbolic references, dimensions and domain documentation and reported
no remaining scoped blocker. Its separate actual-production reference tests and
frozen-source manifest remain with root. Integrated worker/project/native
acceptance is still pending. This source does not yet add accepted experiments
to the inventory. No numerical assertion was weakened.

Suggested catalogue dt/horizons (initial comparisons, refine for required error):
Kepler 0.01 s / 80 s; scattering 0.005 s / 30 s; equilateral three-body 0.01 s /
40 s; CR3BP 0.01 s / 60 s. Avoid a default 10 s horizon which misses a full Kepler
orbit. Position/velocity/acceleration x/y/z channels cover up to three bodies.

## Frozen implementation identities

- `crates/physica-classical/src/gravity.rs`: `b2091c76d1e608f513c9a39d3d883d51ed30680020b4cdcbb5818324992c60dd`
- `crates/physica-classical/src/gravity/tests.rs`: `9bc9f8adbfeae22e80c73055e1fbe366aa1cb052e4048b3eaa9c3ca5c13ff67b`
- `docs/experiments/gravity.md`: `6bfe5153fdba2a39d6d83bf4c5f8d072c7982b350987af351ac582f6b778b097`
