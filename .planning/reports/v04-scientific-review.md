# Independent milestone 0.4 model science review

Owner: `/root/spatial_science_review`, separate from rotation, gravity and frame
implementers, 2026-12-11. Owned paths: this report, `v04-science-reference.py`,
`v04-science-fixtures.json` and the explicitly authorized independent production
regression `crates/physica-classical/tests/v04_independent.rs`. No production
source edits or Cargo execution by reviewer. Dependencies: approved
`.planning/contracts/spatial-models.md` and exact source identities below.

## Scoped result

No unresolved scientific source blocker found in the reviewed ten models after
one Foucault validity finding and one quaternion-method documentation ambiguity
were corrected. Independent Python arithmetic passes eleven simulated SI fixture
groups. Eight independently authored production regression tests **passed in root's
serialized independent gate**. Root additionally reports 268 passing debug
and optimized workspace tests, formatting and all-target Clippy for v0.4.0.
Reviewer did not launch Cargo; these execution results were reported by root. Model source review does
not establish native workflows, numerical accuracy outside tested horizons,
spatial renderer acceptance, complete experiment inventory or stable v1 readiness.

Rotation is frozen at `74983da`; gravity is frozen at `6cc2d44` in isolated
worktrees, ready for integration without source changes. Frame source is reviewed
in the integration worktree. Integrated rotation/gravity source hashes match the frozen isolated blobs.
Final source reconciliation on 2026-12-11 by `/root/v04_freeze_review` confirmed the model/document blobs still match the original frozen sources. The added rotation regression is the committed ten-second test only; the separate heavy-reference script/test additions were reviewed below. A final current-source manifest is recorded at the end.

## Findings and follow-up

1. Foucault originally bounded only `|Omega_planet sin(latitude)|/omega0`.
   At latitude zero this admitted arbitrarily fast horizontal planetary rotation
   relative to the pendulum frequency while neglecting horizontal and centrifugal
   effects. Root changed the domain to **full** `Omega_planet<=0.1 sqrt(g/L)`
   and added the equatorial invalid-domain regression, with metadata/docs updated.
   Default Earth values remain admissible. Source follow-up confirms the full
   rate is now checked; no numerical state or guarantee was inferred from it.
2. Quaternion documentation initially mentioned normalized geometry observations
   while normalized attitude also enters heavy-top torque evaluation. Implementer
   clarified source, metadata and guide: evolution stores the unprojected
   quaternion; geometry and gravity torque use a normalized copy only while
   `|norm(q)-1|<=1e-3`, otherwise reject. This is neither norm-preserving stepping
   nor an accuracy estimate. The Euler/quaternion RHS for unit attitude is correct.

## Independent equations, frames and dimensions

**Rolling.** Eliminating static friction f between `m a=m g sin(alpha)-f`
 and `f r=I a/r` yields `a=g sin(alpha)/(1+beta)` and
`f=m g sin(alpha) beta/(1+beta)`, beta=I/(m r²). Thus no-slip requires
`mu_s>=beta tan(alpha)/(1+beta)` at a nonvertical incline. With tangent
`(cos(alpha),0,-sin(alpha))`, normal `(sin(alpha),0,cos(alpha))`, center
`s tangent+r normal` and omega=(s'/r) ey, center velocity plus omega cross
contact offset is exactly zero. Positive omega is about +y, consistent with
this downhill convention. Static friction does no work at the stationary
contact; translational+rotational kinetic energy and m g z are dimensionally
J. Reported angular momentum is spin about the CM, as the guide states, not
angular momentum about the world origin. The adopted thin lamina inertias
(I/2,I,I/2) are realizable and its principal tensor has positive eigenvalues.

**Torsion.** `I theta''=-kappa theta` with kappa in N*m/rad (dimension J)
produces `omega0=sqrt(kappa/I)` in s^-1 and energy
`I theta'^2/2+kappa theta²/2` in J. The observed orbit is a rotor marker, not
translating CM. Its velocity omega cross r and acceleration alpha cross r plus
omega cross (omega cross r) match source. Linear torsion/unwrapped angles and
lack of damping/plasticity/stops are explicitly limited.

**Top rotation.** Scalar-first Hamilton q actively maps body vectors to world;
`q'=q*(0,omega_body)/2`. Source rotation columns are the three body axes in world.
Euler equations `I omega'=tau-omega cross(I omega)` have correct cross signs.
For the heavy fixed-pivot top, COM offset is +l e3, world gravity is -m g ez;
body torque is `(l e3) cross R^T(-m g ez)`. At a positive pitch from upright,
zero spin produces a positive pitch torque and destabilizes upright. Potential
is m g l (R e3)_z; kinetic energy uses **pivot**, not CM, moments. Subtracting
m l² from I1,I2 before checking nonnegative CM moments/triangle inequalities is
correct. Torque-free moments satisfy the triangle inequalities directly.
All public pivot/CM conventions are disclosed. Unit-norm quaternion is the
continuous invariant; generic numerical stepping need not preserve it.

An independent exact torque-free symmetric-top fixture uses
`q(t)=Rot_L(|L|t/Iperp) Rot_e3((1-I3/Iperp) omega3 t)` with q0=identity.
World angular momentum is checked independently. Exact heavy steady precession
uses `q(t)=Rz(Omega t) Ry(theta) Rz(psi_dot t)`,
`omega3=(m g l+Iperp Omega² cos(theta))/(I3 Omega)` and
`psi_dot=omega3-Omega cos(theta)`. The Python checker differentiates its body
omega and checks Euler torque; it does not reuse production helpers. Its values
were supplied before the implementer added production comparison tests, so the
fixture arithmetic is independent even though those tests are implementer-authored.

**Spatial tensors.** World inertia is `R diag(I1,I2,I3) R^T`, with six symmetric
channels in kg*m², referenced to CM or fixed pivot as appropriate. Source sums
`I_k axis_k[a] axis_k[b]` correctly. A separate direct Euler matrix at
roll=.4,pitch=-.3,yaw=.7 and I=(2,3,4) produces the nontrivial tensor recorded in
the fixture JSON. Reviewer production regression checks all six values, positive
right-handed orthonormal axes, and dimensions without using quaternion helpers.
Display glyph lengths are presentation choices; inertia/attitude cannot be
inferred from glyph size.

**Newtonian gravity.** Pair accelerations `G m_j (r_j-r_i)/distance³` match
reciprocal forces when multiplied by m_i. Positive stopping separation rejects
all singular evaluated configurations, with no hidden softening. The documented
limitation is discrete derivative/observation evaluation, not exact encounter
location or CCD. Coarse steps may skip close approaches. SI G dimension is
L³ M^-1 T^-2, and physical masses/time/distance are retained.

Two-body state is relative, with mu=G(m1+m2); source transforms body coordinates
with mass fractions (-m2/M,+m1/M). Sum of physical kinetic energies is reduced
mass times relative speed²/2, pair potential -Gm1m2/r, and total momentum at the
chosen stationary barycenter vanishes. Orbital epsilon=v²/2-mu/r has m²/s²,
h=r cross v has m²/s, eccentricity vector `((v²-mu/r)r-(r.v)v)/mu` is
unitless. Authored bound and hyperbolic branches exclude unresolved parabolic/
radial orbits and periapsis at the stopping radius. Reference perifocal axes use
signed h, so clockwise, rotated and general-anomaly states have consistent signs.
Elliptic and hyperbolic Kepler equations and differentiated velocities match
source; sources evaluate a reference from authored initial conditions, never
from a changed numerical state. Reference overflow rejects.

Scattering is explicitly a distinct **measurement experiment** under the same
inverse-square interaction: epsilon>0, e>1; v_infinity=sqrt(2 epsilon), impact
parameter |h|/v_infinity and deflection magnitude 2 asin(1/e). This is an
asymptotic angle, not finite-endpoint velocity difference. The separate Python
reference solves a hyperbolic ephemeris with 50-digit Decimal/Newton arithmetic;
production uses f64 bisection. Planar three-body tests include an unequal-mass
equilateral central configuration with n²=G sum(m_i)/side³ and mass-weighted net
force zero. This unstable exact solution substantiates only finite-time checks.

**Restricted gravity.** SI synodic rate n²=G(m1+m2)/a³ and primaries at
(-eta*a,0),((1-eta)*a,0) yield Coriolis signs (+2n vy,-2n vx) and centrifugal
+n²r. Test-particle backreaction is intentionally absent. Jacobi
`C=n²r²+2 sum(G mi/ri)-v²` has m²/s²; effective energy -m_test C/2 is J and is
not inertial three-body energy. Primary observed velocities are zero only in
the rotating frame. L4/L5 coordinates and dimensional Jacobi reference are
correct; equilibrium does not imply mass-ratio stability. The default eta=.1
is explicitly outside the stable L4/L5 regime.

**Rotating platform.** Coriolis -2 Omega cross v and centrifugal
-Omega cross(Omega cross r) give `(2Omega vy+Omega²x,-2Omega vx+Omega²y)`.
Exact `r_rot=R(-Omega t)[r0+(v0+Omega cross r0)t]` and its derivative reproduce
production reference and inertial coordinates. Rotating energy
`m(v²-Omega²r²)/2` differs from the inertial kinetic energy, and source labels
both. Apparent force is explicitly rotating-frame force; there is no physical
force on the free particle.

**Foucault.** For w=Omega_planet sin(latitude), omega0²=g/L, the local linear
model is `z''+2i w z'+omega0² z=0`. Independent substitution yields
`z=exp(-iwt)[z0 cos(nu t)+(z'0+i w z0)sin(nu t)/nu]`,
nu=sqrt(omega0²+w²). North clockwise precession -w, south opposite and equator
zero follow. Exact energy `m(v²+omega0²r²)/2` bounds the authored ideal linear
motion; small-angle energy amplitude <=.1L and full planet-rate bound are now
explicitly enforced. Reference channels compare this approximate linear system,
not a full spherical Earth pendulum. No numerical energy guarantee is claimed.
Both rotating models correctly deny velocity-independent mechanical capability.
Quaternion models deny mechanical coordinate/velocity layout entirely.

## UI integration source audit (findings closed)

Root requested an additional read-only audit of catalogue/app, spatial_view.rs
and scientific_view.rs. Model construction stays outside rendering. The catalogue
only authors metadata-backed inputs, and runtime replacement validates a complete
candidate before accepting it; failed open/configuration retains the prior
application identity/draft/runtime. Per-model scientific caches clear on accepted
runtime replacement. Spatial vectors require unique canonical SI channels with
simulated provenance. Camera arithmetic, perspective/depth, pan/zoom and glyph
lengths affect display only. Body coordinates/axes/tensors come from immutable
observations rather than recomputation from physical parameters or state indices.

Two concrete display defects were reported to root: (1) extending 2D tracks to
three bodies left a hardcoded body-2 suffix for every nonzero index, so body-3
arrows used body-2 velocity/acceleration; (2) painter bodies sort far-to-near but
exactly overlapping picking candidates tied on pixel distance and selected the
far body first. Root corrected both and added an actual-observation body-3 arrow regression;
source follow-up confirms correct suffixes and near-depth tie handling. Root
also added principal-axis e1/e2/e3 labels and disabled 3D for legacy planar
models lacking canonical position_z. These display findings are closed at the
source level. Native interaction/render acceptance remains with root.

## Compact CSV boundary follow-up

The larger full recordings exposed a 256 MiB export failure because legacy CSV
repeats parameter/solver JSON once per observable. Root added separate compact
APIs while preserving the original API: columns explicitly named
parameters_json_first_row/solver_config_json_first_row contain run-wide JSON on
the first data row, with later empty cells inheriting it. All numeric samples,
row identities, units/dimensions/provenance and the 256 MiB size limit remain.
UI advertises the policy and still writes full retained observations off-thread
through atomic save. Quoted CSV field escaping and round-trip decimal formatting
are unchanged. This is a declared new representation, not silent metadata loss.

Reviewer reported two boundary concerns and root corrected both. Empty
observation vectors could make accepted samples disappear, including header-only
output losing compact run metadata; both APIs now reject empty or >256-channel
samples. Inherited generic CSV validation accepted repeated dimension/unit
mismatches; both APIs now check parameter and observation units with the private
bounded SI grammar in si_unit.rs. No original malformed data is legitimized by
the new compact metadata policy.

The independent parser audit verified all seven SI base axes and the supported
derived atom dimensions (Hz/N/J/W/Pa/C/V/T/H/F/Ohm), including electrical-current
powers. Products/quotients use checked exponent addition/subtraction; powers use
checked multiplication. Parsing is limited to 128 input bytes, eight nested
parentheses and integer power magnitude twelve, with complete consumption. The established superscript ²/³ spellings map to ^2/^3
before parsing without changing persisted metadata or expanding byte count.
Unknown atoms, non-SI prefixes, implicit multiplication, numeric scale factors,
fractional powers, trailing junk and executable text reject. Atom kg remains
canonical SI mass; rad is dimensionless with its explicit angle spelling. This
is dimensional compatibility, not conversion or model-specific parameter-schema
validation. The public API documents the bounded accepted spelling policy.
Reviewer then identified a final allocation-bound gap: solver component
tolerances were validated against their own vector length and serialized before
the CSV size check, so a huge public-API vector could allocate large JSON first.
Runtime supports at most 4096 state variables; root was asked to enforce that
same tolerance-count bound before JSON allocation. Freeze reviewer follow-up confirms `tolerance_count > 4096` rejects before solver JSON serialization through the shared legacy/compact helper, with explicit 4096-accepted/4097-rejected coverage. The allocation finding is closed at the source level.
This does not change the reviewed SI grammar or current runtime-backed exports.

## Independent default heavy-top ten-second reference

The original .001 s / 10,000-step default hit the existing 64 MiB retained-output
budget at step 9271; this was a storage limit, not a force/attitude defect. Root
selected .002 s / 5000 steps to retain the same ten-second demonstration within
the cap, without truncating accepted samples or increasing the memory budget.
The rotation implementer added a finite-time refinement/invariant regression;
that test remains implementer-authored.

Reviewer independently generated `v04-heavy-reference.json` with
`python3 .planning/reports/v04-science-reference.py --heavy-default`. A separate
40-digit Decimal RK4 implementation transforms gravity by quaternion products,
using analytic initial sin/cos Taylor series rather than production axes or
solver helpers. At ten seconds, h=.0005 and .00025 reference runs differ by
1.6882438717e-9 at worst; fine quaternion norm drift is 8.44e-14. This quantifies
reference refinement, not an exact solution or certified global error bound.
Fine endpoint state is approximately
`[-.6239351116503009,.015093621078130742,.2390054746772392,-.7438773703553665,
-.46644244894034084,-.8763641302023441,20]` in scalar-first quaternion/body-rate
ordering. The JSON retains forty digits and declared SI parameters. An eighth reviewer-authored production test now compares the .002 s / 5000-step
endpoint against that separate numerical reference with quaternion-component
budget 8e-7 and angular-rate budget 3e-6 rad/s, plus quaternion norm error <=5e-9.
These finite-time truncation budgets exceed the reference self-refinement
difference by orders of magnitude. Root reports this eighth production test
passed in the serialized independent gate; the separate reference run alone was
not treated as a production pass.

## Independent execution and remaining acceptance

`python3 .planning/reports/v04-science-reference.py` passes eleven analytical
fixture groups with finite-difference checks of rotating-frame exact velocity
derivatives and independent torque/energy/frame identities. JSON data is visibly
simulated. The reviewer test file now has eight production tests: exact platform;
hemisphere-reflected Foucault; circular/hyperbolic gravity; unequal equilateral
three-body; dimensional L4/Coriolis; spatial tensor/axes; rolling contact speed; and the separate ten-second default heavy-top reference.
Root reported all eight production tests passed in the serialized independent
gate and all 268 workspace tests passed in both debug and optimized profiles,
with formatting and all-target Clippy passing for v0.4.0. The extended optimized
worker workflow now loads all ten shipped spatial files, checks catalogue
equality, edits parameters, saves/reopens, accepts each configured step and
exports every observation. The workflow source change was reviewed and its hash
updated below. Native project/catalogue/plot/export/spatial interaction execution
remains integration-owned; the saved native CSV was independently checked below.
Conservation/accuracy/determinism are scoped to specific finite fixtures and
methods, never generalized to all user parameters, chaos or platforms.

## Freeze follow-up on 2026-12-11

Owner `/root/v04_freeze_review`, separate from implementation. No production
source edits or Cargo execution. Re-read model/API/UI/document boundaries;
no additional scoped scientific blocker found. Re-ran the standard-library
analytical checker: all eleven simulated SI fixture groups passed. Gravity and
rotation model/doc blobs match the original frozen commits byte-for-byte; frames
match their earlier reviewed manifest. The only rotation-test change is the
committed ten-second refinement regression. Separate heavy-top Decimal reference
uses quaternion products to transform gravity and derives initial attitude with
40-digit Taylor sin/cos. Its finite-step error is documented, never called exact.

The two Clippy decimal spelling changes in the independent heavy-top test preserve
exact IEEE-754 f64 values: `-0.46644244894034084` and
`-0.466_442_448_940_340_8` both encode `-0x1.dda316dea8df2p-2`;
`-0.8763641302023441` and `-0.876_364_130_202_344` both encode
`-0x1.c0b2cc9d368e3p-1`. Quaternion/rate/norm assertions retain their original
budgets. CSV count bound closes the outstanding source finding as described above.
Workspace execution and actual native interaction acceptance remain integration-owned;
reported execution and independent native-data checks are distinguished below.

## Independent native heavy-top recording audit

Input files supplied after root's optimized v0.4.0 native run:
`/tmp/physica-v04-heavy-native.physica` and
`/tmp/physica-v04-heavy-native.csv`. Freeze reviewer independently parsed them
with Python's standard-library CSV/JSON readers, never the production exporter.
Exact input hashes and numeric results are preserved in
`v04-native-heavy-audit.json`.

The CSV contains **220,044 data rows = 5001 samples × 44 unique channels**.
Every sample has the same complete schema at exactly `integer_index * .002 s`,
from zero through ten seconds. All times and values are finite. Every row names
`classical.heavy-top` v1, `rk4-fixed` v1, dt .002, build 0.4.0 and `simulated`.
Every observation and all twelve parameters have physically matching canonical
SI dimension/unit metadata, checked independently against their SI definitions.
Only the first data row contains run-wide parameter/solver JSON, exactly equal
to the saved project's values. Later inherited metadata cells are empty as the
column names declare. The project is schema v2, dt .002 and max_steps 5000,
with simulated provenance; it stores authored parameters, not a checkpoint.

The endpoint COM position was compared with an independently formed active
quaternion rotation third column using the normalized 40-digit reference
attitude. Maximum absolute component error is **1.4524011202055043e-7 m**;
maximum endpoint body-angular-rate component error is
**1.033764024493955e-6 rad/s**. Maximum quaternion norm error over all retained
samples is **2.6907817085586316e-9**. Maximum recorded total-energy change is
**7.407270530279675e-8 J** and vertical-angular-momentum change is
**2.4334473325282602e-8 kg*m²/s**. These measurements concern this particular
finite ten-second RK4 fixture only; they establish no exact conservation,
parameter-wide accuracy or platform guarantee. Independent data acceptance
passes with no missing samples or metadata mismatch. UI actions, camera
interactions and actual native readback remain root's executed acceptance.

## Final parameter-presentation follow-up

Root found during native gravity acceptance that the generic fixed-decimal
parameter control displayed the nonzero gravitational constant as `0.00`.
The follow-up changes only display formatting and drag scale in
`parameter_control`: nonzero |value|<1e-3 or >=1e6 uses Rust's shortest
round-tripping exponential spelling; other values use shortest ordinary spelling.
The prior no-paint-clamping setting remains. Independent source audit, including
the installed egui DragValue passive-render path, confirms painting does not
rewrite the parameter value. Relative drag speed is .01*|value|, with the prior
.01 zero fallback; actual edits still use existing model validation. This closes
the scientific display finding at source level. The app hash below is refreshed;
root is repeating required final execution/native checks for the updated binary.

## Source identities

Current freeze-review SHA-256 snapshot. This manifest identifies exact reviewed
source; later changes require reconciliation. It does not itself assert executed
workspace/native acceptance.

```text
6a145f9964fed86dc556da04b50cbec2f9d81ca6b994da1962e2b4f3f054ecc6  crates/physica-classical/src/rotation.rs
c79fa4e361929ee8dceb3aaa73db29a2a5f38c9846dfa201adbba9863b9b0566  crates/physica-classical/src/rotation/tests.rs
8935aad658f8e33c1dc6a77040de210e3a8c0a6bd5dfa14e9a6154d814590ae5  docs/experiments/rotation.md
b2091c76d1e608f513c9a39d3d883d51ed30680020b4cdcbb5818324992c60dd  crates/physica-classical/src/gravity.rs
9bc9f8adbfeae22e80c73055e1fbe366aa1cb052e4048b3eaa9c3ca5c13ff67b  crates/physica-classical/src/gravity/tests.rs
6bfe5153fdba2a39d6d83bf4c5f8d072c7982b350987af351ac582f6b778b097  docs/experiments/gravity.md
638a8f6fc8ef262c38e123a7b902c454deba7f6d05909b1e6bf2cab77ba873d1  crates/physica-classical/src/frames.rs
470ded20d471f314859715339ae74b5094c251ee545f0a1ef05fa03893608441  docs/experiments/frames.md
d6cc923901de4917ef69180fa6e077ef4da1454dfd79cc0640cb2f58382df721  crates/physica-classical/src/lib.rs
47abd205a87c0f44947b43154d9e774aba4fe03a62d55aefd7db839e0738046c  crates/physica-classical/tests/v04_independent.rs
3c33c1f3b2f010e1965d8991231f46312221a35ba655bcdfba403d4a9df176e8  crates/physica-project/src/export.rs
01c5aa1af1577a481717297981e7b53c3dc7fc77d9a3d3e6f443c3ba44c44df6  crates/physica-project/src/si_unit.rs
4e25e4ec5b32665851478fcb48b36ec129ced4b59451503fb212a503e911fe19  crates/physica-project/src/lib.rs
cc784c5a3295469abd8d49ac7a26fc3ff7bab152d9289239d3a0d2f6b91c2890  crates/physica-ui/src/app.rs
b1863b08a9641d4fcc774a602ff45d80454ed5ba86e8107d397ad569cccb5776  crates/physica-ui/src/catalog.rs
011b1e772fba3c0b2c166d7afbcbec468bfee832f0b8c2d31c05cad457c8dd26  crates/physica-ui/src/main.rs
9ed1727e0aab20c87292d0e23aedc24b4e8380b920b6c201c920e29f8e83f117  crates/physica-ui/src/scientific_view.rs
60085f7ad81b342b23509c601743283db0c17b526f7178850e72b43ccd863944  crates/physica-ui/src/spatial_view.rs
42cd8460f9489f30fd967118c32a7a8165cdc3267073dd3a14734a9eaef126c2  crates/physica-ui/tests/mechanics_workflow.rs
93a215e2b39c6f844e48c7acdf399f40cd2e3007390cf3b8ee379614d44cf6ba  docs/USER_GUIDE.md
1f8e0eb166892f8251b095d6b38c734cbad33c7cabdb864f0f456ca99d390519  .planning/contracts/spatial-models.md
dd184ad112e0ce4b21306ecdbdaa11b5c8985cf142b1157d2dc2f89a8ade1b2d  .planning/reports/v04-science-reference.py
d1359479288d982b4ef1430413ebda03d65b13617e7d07a11e878a0e886326f9  .planning/reports/v04-science-fixtures.json
eb7380470f0386869229a019bd498ff5d3dc97f83fa26eac399052f887130164  .planning/reports/v04-heavy-reference.json
dad9fe8a06a2ea24be4202078fb3b1b24f91470491b780c4930d15e3b781306a  examples/spatial/classical.coriolis.physica
26353df689fa1438eb52186c12886b313343dda81b94ebda8403ccef698d951d  examples/spatial/classical.euler-top.physica
d994b261779b998679ea98f8b92c61f161a406203c3da2fdabbaaf025500c9c1  examples/spatial/classical.foucault.physica
321c8fad4f112a6024c95d87d0a2c9d15a5d3003b28349a81ebbe51f9668e915  examples/spatial/classical.gravity-scattering.physica
5794b01858a55b88d1efaba6f3ffd158a0943c711ba67c99a85ca9b92b7150fc  examples/spatial/classical.heavy-top.physica
cb7807e07ac854dcbc4fae34f647f37958972b4277c34dacc02c0c2065638646  examples/spatial/classical.kepler-orbit.physica
37581e6017864dbe9166898e1e9425bfde7fd79a6b75424d77340a77b02dd5e5  examples/spatial/classical.restricted-three-body.physica
70909a627f1c3a051d7e19f9e58d3742435a56ff9a14566dfe78bedf19249f09  examples/spatial/classical.rolling-body.physica
a7fb87ba00ed091723f98db56546b02c351c36d6dcb4b2868a74968f438f677b  examples/spatial/classical.three-body-gravity.physica
74b89a837bff3b4c951baea5d2d7e53b7c344cb426739c67ab8a7f68b430f6c0  examples/spatial/classical.torsion-pendulum.physica
abc3972b2d78cba191629af6e6445a71a04d27c861d5860beeb47e034aeba1a0  .planning/reports/v04-native-heavy-audit.json
```
