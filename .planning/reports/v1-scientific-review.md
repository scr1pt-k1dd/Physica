# Independent V1 0.2 scientific and architecture review

Reviewer: `/root/science_review`, a different role from both numerical/model
implementers and the integration owner. Date: 2026-12-11. Scope: the four new
integrators, eight mechanics models, solver/runtime/project contracts and
observation-only generic presentation. This is a scoped source/science review;
native acceptance and full workspace gates belong to the integration report.

## Result and corrected findings

No unresolved scientific blocker was found in the source listed below after
the following corrections and a focused final follow-up. The integration owner
reports that the production double-pendulum reference assertion passes; the
reviewer inspected its inputs, independently supplied constants and 3e-11 budget.
Workspace/native gates must be recorded by the integration owner before overall
milestone acceptance.

- The phase portrait previously hardcoded metre/metre-per-second axes without
  validating channel dimensions/units. It now requires canonical SI channels.
  Its index zip also lost shared times after a missing channel; it now joins
  histories by accepted simulation time. A stale track endpoint is no longer
  used as the origin of current vectors. Source and regression checks reviewed.
- The one-rejection adaptive fixture initially selected tolerances requiring
  two rejected trials. Independent exact-rational evaluation gives, for `y'=y`,
  `h=1`, `y5=2.7183333333333333` and signed embedded error `-0.000525`.
  With `rtol=1e-5, atol=1e-7`, normalized trial/retry errors are 19.2425/1.21722.
  With the corrected fixture `rtol=1e-4, atol=1e-6`, they are 1.92425/0.801262.
  Thus the corrected one-rejection case is mathematically justified; production
  error control was not relaxed. It also asserts an analytical endpoint error.
- The core ODE documentation now correctly distinguishes impulsive contact from
  a continuous finite-compliance force ODE.
- Pendulum/oscillator capabilities are now present and were checked against
  their actual state/equations: the pendulum has `[theta,omega]` with no velocity
  dependence; the oscillator has `[x,v]`, allowing Verlet/leapfrog exactly when
  its damping coefficient is zero. A prescribed cosine drive changes time
  dependence, not velocity dependence. Every nonzero damping value is excluded,
  including the 1e-16 regression case; the driven comparison's cosine particular
  solution and the pendulum's finite-time refinement test are mathematically
  consistent. These capability additions change no force equation.
- The project workflow exposed a one-ULP decimal parsing change on save/reopen.
  The workspace now enables serde_json's `float_roundtrip` feature. I inspected
  the installed serde_json 1.0.157 implementation: this switches its approximate
  integer-significand/division path to its precise lexical conversion, without
  adding a crate dependency or changing unit metadata. Independent Python IEEE
  arithmetic reproduces the example: authored `9.81*1.01` has bits
  `4023d0f27bb2fec6`; the old significand/division path yields `4023d0f27bb2fec5`;
  an accurately rounded parse retains `4023d0f27bb2fec6`. The unchanged exact
  project-equality workflow assertion checks the edited SI parameter rather than
  tolerating drift. Workspace execution remains the integration owner's evidence.
- Phase selection now supports x/vx and y/vy. Source inspection confirms that
  data channel selection and axis labels change together and share the canonical
  dimension/unit guard and time join; no physical calculation entered the UI.

## Independent mathematical checks

`python3 .planning/reports/v1-science-reference.py` uses only the standard
library. It reads the actual Dormand–Prince tableau as exact rational numbers,
enumerates unordered rooted trees, and checks elementary weights against
`1/tree_factorial`. All stage row sums match C; all 17 conditions through order
five pass for B5. The embedded B4 satisfies all eight conditions through order
four and fails all nine fifth-order conditions. This checks the tableau and
its declared orders independently of implementer tests; smoothness and finite
arithmetic still limit any actual trajectory.

Source inspection confirms the advertised maps: Euler updates velocity then
position (first order); velocity Verlet is kick/drift/kick; synchronized leapfrog
is drift/kick/drift. Last two use correct endpoint/midpoint times and need
velocity-independent acceleration. Eligibility never follows from even state
length alone. For a harmonic separable Hamiltonian their maps have determinant
one and bounded modified quadratic energy for `0 < h*omega < 2`; this does not
prove generic symplecticity or exact energy conservation for every opted-in model.

The DP error norm is component-aware and dimensionless. Absolute tolerances
carry their state component's canonical SI unit; relative tolerance is
dimensionless. Accepted internal substeps end at the requested output time,
with no dense interpolation or FSAL claim. Rejections keep caller state intact;
trial/rejection/minimum-step/time-representability limits return errors.
Diagnostics count seven derivative evaluations per attempted trial. The stable
two-term normalization handles finite tolerance sums/ratios without accepting
NaN; an infinite normalized error requests refinement. This is local error
control and supplies no global-error bound or stiffness guarantee.

For all eight models I checked state order, SI dimensions, acceleration signs,
Cartesian projections, force/work/energy expressions, parameter domains and
stated exclusions. In particular:

- Uniform gravity, Atwood and the supported incline reproduce constant
  acceleration. Atwood's first-mass-down coordinate gives
  `a=(m1-m2)g/(m1+m2)` and `U=(m2-m1)gq`, consistently with the display.
- Linear/quadratic drag have energy rates `-b|v|^2`/`-c|v|^3` and correct kg/s /
  kg/m coefficients. Vertical quadratic fall has the stated tanh/log-cosh
  solution. The linear reference's phi/psi exponentials and small-rate series
  have the right coefficients and continuous zero-drag limit. At `|rt|<=1e-3`,
  the first omitted relative series term is below 4e-22; f64 roundoff remains.
- Incline excludes stopping/stiction/reversal and disallows negative downhill
  velocity. Its parameter check and force subtraction use matching arithmetic.
  This deliberately restricted kinetic-sliding ODE is not a static-friction
  solver. Its supported energy rate is `-mu*m*g*cos(alpha)*v <= 0`.
- Coupled spring accelerations follow the positive spring quadratic potential;
  equal-mass symmetric/antisymmetric modes have the documented frequencies.
- Elastic contact has equal/opposite penalty forces, so the continuous equations
  conserve total horizontal momentum. Its potential derivative cancels kinetic
  work while centers remain ordered. Finite timesteps may miss a contact and
  the force has a kink; no arbitrary-step conservation/order claim follows.
- Double-pendulum accelerations solve the independently formed symmetric
  Lagrange mass matrix. Its determinant is strictly positive for positive masses
  and lengths. Cartesian kinetic energy includes the cross term; differentiation
  of T+U cancels with both Lagrange equations. Velocity dependence excludes
  standard Verlet/leapfrog. The check below uses finite time, not long chaotic
  trajectory agreement.

Independent 52-decimal-digit reference: `m1=1.3 kg`, `m2=0.7 kg`, `l1=0.8 m`,
`l2=1.2 m`, `g=9.81 m/s^2`, initial `[theta1,theta2,omega1,omega2]=[1,0.4,0,0]`.
The script forms the symmetric mass matrix and solves it by Gaussian elimination,
rather than using the production closed acceleration formula. At `t=1 s`, its
4000-step decimal RK4 result is

```text
theta1 = -0.3189782371429241370711456710868897993373159793762172 rad
theta2 = -0.7966243273718005124613296284005151600170415505491195 rad
omega1 =  1.515161397085924570839621150543109955392266449417242 rad/s
omega2 = -3.543976914457220063286215156169037918502211578322529 rad/s
```

At 1000/2000/4000 steps the successive infinity-norm difference ratio is
15.7721311196; the finest Richardson error estimate is 7.91e-14 in component SI
values. This is an estimated discretization error, not a rigorous bound or
52-digit trajectory accuracy. The production assertion at `h=0.0005 s` uses
3e-11 per component for this reference case and was reported passing by the
integration owner. All these data are simulated.

## Contract and evidence limits

The mechanical state metadata use `[q...,v...]` with velocity dimensions equal
to coordinate dimensions divided by time, including rad/rad/s for angular
coordinates. Finite state/derivative/observable checks remain at numerical/model
boundaries. Runtime builds complete candidate configurations and observations
before committing; uniform timestamps use initial time plus integer step index.
Adaptive diagnostics are labelled for the last output interval. Schema 1 loads
with its original RK4, schema 2 requires solver settings, and component-tolerance
shape is validated against model state metadata. Project I/O does not calculate
physical state. The UI uses immutable observations and scale factors for drawing;
bounded preview histories are distinguished from full scientific CSV recording.

References in model/source documentation match the reviewed equations. Existing
implementer tests cover analytical endpoints/refinement, malformed dimensions,
documented invariant cases and numerical failure domains; these were inspected
but are not counted as independently authored science evidence here. This
reviewer ran the independent Python checker, not Cargo, to respect serialized
build ownership. Integration/native/platform results must not be inferred from
this source review. No all-input energy/momentum/accuracy, indefinite chaotic
trajectory or cross-platform bitwise claim is made.

## Source identity

SHA-256 manifest below identifies the reviewed snapshot. The integration owner
must request a focused follow-up for material changes; formatting/doc-only
differences can be reconciled without repeating the science derivation.

<!-- SOURCE_HASHES -->

```text
427e2edc88106f1eab47ec572e495587fff5ae5403b072c1b97fdcff7eda8ec1  Cargo.toml
3676775da590d65af4b17c76e53c165e892e88c7738d13f02d3a1633399e15f1  crates/physica-core/src/model.rs
457944f1e48da584715c3fecd5d6dcffcbb9defc90e79dcfe0578d7d51743955  crates/physica-core/src/solver.rs
be793d95b2c049370714b5a3ce19eacc5c0cb40ccb8fc5f3c79b8bc874718e85  crates/physica-core/src/observation.rs
b2846b27226a232801d5f8f48b5309b3de8e25d0691ffc760fe99f90fa378e0b  crates/physica-integrators/src/lib.rs
e150afe3dd6cdf569539e9b8f6328e741172e193a5a44fde1cf402a361b38af3  crates/physica-integrators/src/mechanical.rs
ff4b1949e210954b4af8d6f3a1f329c850292583e297e47aa9c0b4a159da32d3  crates/physica-integrators/src/adaptive.rs
0c7a865ed7db7966736d66ae9e6fee012b8b65524b0fd0894882de60fa7b928a  crates/physica-classical/src/mechanics.rs
477fa768b256a874f3a5557ea6574a839b81a83153089da4c9a21c84a6aeba02  crates/physica-classical/src/pendulum.rs
0ee5dd22f0a7c54bf455a00f6d62ea7f974d0e40a1050c9a37149c9540f8e978  crates/physica-classical/src/oscillator.rs
fda4fc7399c79108f04fe790b212a299db2d055c226f6015be993824b29484b9  crates/physica-runtime/src/session.rs
2c9c3b9c37326431a83ee63b5daea0ea826650c82cff5f4e4a12c564bcc48019  crates/physica-runtime/src/worker.rs
a5be2387d8bc67526a3f4614ae70f90b0be173008f265ec0785e6a7a095a4f04  crates/physica-project/src/lib.rs
3dbdc91996ed4edce5c04dcce28d81239a04aa71a1e6846a298e4da4d274f6a4  crates/physica-project/src/export.rs
299d3b268b6a976f8800332bd776e60b90ccf87078f2ab622c2611cbd945127d  crates/physica-ui/src/scientific_view.rs
0dbbb0996f282946e00c90dabf7b49684c4feb4fa130b5c917e506b791840f7f  crates/physica-runtime/tests/solver_workflow.rs
7ecad30b1d94ca1c1d30ca70179983d16a5560cec2bbab8cf6d4095beb9e9d78  crates/physica-ui/tests/mechanics_workflow.rs
2dcfc34a40ed2d42ef4ad3c5f0d27c34b5c3bf14ed87c699d2aaea473b0e571e  docs/NUMERICAL_METHODS.md
32bde0e1d6db0b70f0eb07e502f62489a89321aa710df6b109f98c3f07118341  docs/experiments/mechanics.md
7778a2d333fb1d5499d71c774597ab35599522690bd0bafbf907976c1848d9b5  .planning/reports/v1-science-reference.py
```
