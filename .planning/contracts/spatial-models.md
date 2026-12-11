# Milestone 0.4 model and spatial observations — approved

Integration owner Agent00, 2026-12-11. Additive approved contract; existing
OdeModel/Observable/MechanicalSystem and persisted schema remain unchanged.
Each new model has stable ID/version 1, bounded canonical SI parameter metadata,
finite state/time/derivative/observation checks and transactional with_parameters.
Expected domain failures return Result. No numerical evolution in UI.

## Ownership and dependencies

- Rotation implementer: isolated Physica-rotation worktree, rotation.rs and
  rotation/ submodules, docs/experiments/rotation.md, report v04-rotation.md.
  Four models via RotationExperiment::{RollingBody,TorsionPendulum,EulerTop,HeavyTop},
  ALL, id(), title(); RotationModel::new(kind). Root integrates lib.rs exports.
- Gravity implementer: isolated Physica-gravity worktree, gravity.rs and gravity/
  submodules, docs/experiments/gravity.md, report v04-gravity.md. Four models via
  GravityExperiment::{Kepler,ThreeBody,Scattering,RestrictedThreeBody}, ALL, id(),
  title(); GravityModel::new(kind). Root integrates lib.rs exports.
- Agent00: frames.rs (Coriolis/Foucault), lib.rs exports, catalogue and all shared
  integration paths, UI spatial view and existing generic view reconciliation.
- Independent science reviewer: report v04-scientific-review.md and separate
  checker/reference files only. Review equations, signs, units, singularities,
  reference and convergence/invariant evidence; not implementation author.

Root approves shared API additions before dependent work. No manifest/lockfile
changes or new dependencies requested. Implementers may temporarily export their
module in isolated lib.rs for checks; root owns final integration. Cargo slot is
exclusive: request before any Cargo execution, use shared target and -j 2.

## Observations and persistence

All values simulated, finite, unit/dimension correct. Cartesian coordinates are
right-handed, +z up unless an explicitly documented rotating/local frame states
otherwise. Single body: position_x/y/z, velocity_x/y/z, acceleration_x/y/z;
subsequent bodies use position2_*, position3_* (same convention for velocity etc).
Units m, m/s, m/s^2. Net force optional force_x/y/z in N. Continuous energy in J;
angular momentum kg*m^2/s, inertia kg*m^2, angular rate rad/s, angles rad.

Rolling and torsion models expose observed spatial glyph/axis geometry so UI
never computes physical coordinates from state or parameters. 3D tops publish
body_axis1_x/y/z through body_axis3_* as dimensionless normalized body principal
axes expressed in the world frame, together with position_x/y/z. These are
orientation glyphs, with explicit display-only length in the viewport; inertia
channels are inertia_1/2/3. Quaternion state is scalar-first body-to-world active
Hamilton rotation; qdot=0.5*q*(0,omega_body). Euler equations use body angular
velocity and body torque. Document how norm drift is treated; generic RK4/adaptive
are not norm-preserving methods and no exact norm guarantee may be claimed.
No mechanical capability for quaternion state. Coordinate/velocity mechanical
models explicitly declare velocity independence honestly.

Gravity models use physical SI masses and G (or mu with m^3/s^2 metadata), no
silently normalized units. Singularities stop at a documented positive minimum
separation, with no hidden softening. Kepler is relative planar motion, scattering
must report an unbound-orbit observable/reference (not just a renamed Kepler
initial condition); CR3BP uses physical angular speed in SI synodic coordinates
and a dimensionful Jacobi channel. Three-body uses pairwise reciprocal forces.
Any domain restriction or method limitation is discoverable in metadata/docs.
All initial conditions are authored parameters, not runtime checkpoints.

## Acceptance

Each method/model has meaningful analytical or separate reference tests plus
finite/domain/solver-capability checks. Check finite-time convergence, frame
transforms, no-slip friction domain, Euler/pivot torque signs, tensor positivity
and triangle bounds, Kepler period, reciprocal force/barycenter, scattering
energy/eccentricity/asymptotic angle, CR3BP equilibria/Jacobi and Foucault signed
latitude precession. Chaotic long-horizon agreement is not required.

Root integrates reviewed modules in small commits, then every experiment through
editable catalogue -> worker -> spatial/2D views and unit plots -> schema save/
reopen -> full CSV. Spatial renderer consumes immutable observations, supports
perspective/depth, orbit/pan/zoom, selection, trajectories and labelled vectors/
principal axes. Headless physics and 2D presentation remain independent. Accepted
inventory advances only after actual end-to-end and independent review evidence.

## Integration-owner CSV decision

Full-horizon 0.4 recordings exposed the legacy repeated-JSON CSV exceeding its
existing 256 MiB cap. Approved additive project API observations_csv_compact and
save_observations_csv_compact: same long-form SI data and per-row identity, with
parameters_json_first_row/solver_config_json_first_row columns carrying run-wide
JSON on the first data row, inherited by subsequent empty cells. Header names
make this policy explicit. Legacy APIs/schema remain unchanged. UI experiment
CSV uses compact format; scene CSV retains its schema-3 document format. Preserve
all accepted samples and limits. Test full built-in horizons, exact per-value
identity and JSON retention; document import/inheritance in user guide.
