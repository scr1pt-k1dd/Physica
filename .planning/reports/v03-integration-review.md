# Independent scene runtime, display and export review

Reviewer/owner: `/root/scene_acceptance_review`, independent from the integration
implementer. Date: 2026-12-11. Owned output: this report only. Production source
was read without changes. No Cargo builds or native execution were performed;
root owns the exclusive Cargo slot and native acceptance. This review supplements
`v03-documents-review.md` and `v03-physics-review.md`, without reopening their
scoped equation/DTO reviews.

## Result

Initial review identified four concrete integration issues, listed below for
traceability. **All four are corrected in the source follow-up described after
the list; no unresolved blocker remains in this reviewed scope.** Executed
checks/native acceptance remain root-owned.

1. **Opened-document / active-run mismatch.** `sandbox.rs::poll_file` accepts a
   new scene, settings, identity and path, but preserves the previous runtime,
   snapshot and `show_run`. Reproduction by data flow: activate/run A, open B
   while Simulation is selected; the successful-open status refers to B while
   the canvas and Export full CSV still use A. Persistence correctly opens
   authored initial conditions rather than a checkpoint, but the product does
   not tell the user that the displayed/exported run is from a different draft.
   On successful open, show the new Initial scene and clearly identify retained
   prior-run data as separate/stale, or clear the old run. Failed opening must
   continue preserving accepted document and run.
2. **Observed force vectors missing from the measurement gate.** V1-MEASURE-03
   explicitly requires force vectors sourced from observations. The runtime view
   currently draws only velocity and continuous acceleration, although physical
   observations expose `continuous_force_x/y` in N. The editor arrow depicts an
   authored constant force and its magnitude, not observed total continuous
   spring/gravity/applied force. Add an observed continuous-force vector with an
   explicit drawing scale/unit and continue labelling contact impulses separately,
   or leave V1-MEASURE-03 and the dependent milestone gate incomplete.
3. **Public scene CSV accepts inconsistent dimension/unit pairs.** The export
   boundary checks finite numerical values, nonempty bounded identities/units,
   unique channels and invariant shape, but no canonical dimensional agreement.
   For example changing `body.2.velocity_x` to `Dimension::LENGTH` while retaining
   `m/s` in every sample passes all current conditions and writes physically
   incompatible metadata. The runtime currently supplies consistent metadata;
   this is a malformed direct public API input issue. Reject incompatible scene
   channel metadata before writing, using an authoritative documented schema or
   canonical dimension/unit mapping without importing the classical model into
   project. Preserve the destination on every rejection.

4. **Valid opened timestep silently clamped by rendering.** Scene documents
   accept every finite positive `dt_s`, but SandboxPanel renders it using egui
   DragValue `.range(1e-6..=1.0)` with the default
   `clamp_existing_to_range(true)`. Opening a valid `dt_s=1e-8` or `2.0` changes
   it to `1e-6` or `1.0` simply by drawing the control; a subsequent save loses
   the authored numerical setting. Existing experiment controls correctly disable
   clamping of preexisting values. Set `.clamp_existing_to_range(false)` on scene
   dt and test opened settings survive a UI frame; numerical activation remains
   free to reject an unsupported actual step.

## Source follow-up after corrections

Re-read the root-owned fixes, without production edits or Cargo execution:

- A successfully opened scene now retires the prior runtime and clears snapshot,
  pending activation, Simulation selection and run-view history. Failed load or
  failed editor replacement does not enter this success block. Old recordings
  cannot be exported under the newly opened document. File actions prevent
  overlapping pending recording/export requests.
- The dt control now sets `clamp_existing_to_range(false)`, preserving valid
  preexisting values outside its convenient editing range. Runtime activation
  still validates the actual numerical value.
- Runtime vectors now include observed `continuous_force_x/y`, requiring N and
  force dimension [1,1,-2,0,0,0,0]. Their independent m/N drawing scale is explicit,
  finite and positive. Multiplying N by m/N produces a metre drawing offset;
  velocity uses seconds and acceleration uses seconds squared. No force model
  or numerical differentiation is introduced into rendering.
- Public CSV now validates the canonical version-1 scene channel schema. Body
  and link IDs must refer to actual authored entities with canonical decimal
  identity spelling. Physical unit/dimension pairs match the current classical
  emission schema for position, velocity, angle/angular speed, continuous
  force/acceleration, energy, momentum and constraint residuals. Unknown IDs,
  incompatible dimensions and noncanonical units reject before filesystem
  replacement. The new implementation regression specifically exercises the
  previously accepted velocity-dimension mismatch, wrong unit, absent body ID
  and angular mismatch while preserving destination bytes. Its actual execution
  is root-owned. The exporter also rejects empty sample value arrays.
- Two added sandbox regression fixtures cover failed-open preservation versus
  accepted-open run retirement, and exact dt bits after rendering values below
  and above the convenient drag range. Their assertions exercise the original
  failure triggers; source inspection does not claim those checks executed.

Impulse retention is **not a separate CSV blocker** in this initial contract:
current state/continuous observations may be exported while discrete diagnostic
impulses remain separate, provided product/docs explicitly say so. The added collapsible
last-accepted-macro summary labels linear/angular impulse in N*s / N*m*s and
position/angular projection correction in m / rad. It reads only snapshot
diagnostics and maps body records by the same compiled ID order; zero-substep t0
explicitly marks impulse values unavailable. The summary states these diagnostics
are excluded from continuous/state CSV. No instantaneous constraint force should be fabricated by dividing
an impulse by dt. Full impulse history/export remains outside current scope.

## Independent accepted reasoning

Scene session activation constructs and validates the whole candidate before
swapping `self`. A tick calculates a pure macro candidate, observes its final
state, checks finite values and retained-output budget, and obtains a checked
revision before committing state/time/recording. Thus an integrator failure,
observation failure, exhausted output budget or revision overflow leaves those
accepted physical fields intact. Integer-index times use n*dt; the interval
passed to integration is the difference of consecutive indexed endpoints.
Positive representable advance and exact-integer precision exhaustion are
checked. No long-time chaotic identity, energy or cross-platform claim follows.

The command queue, event queue and coalesced snapshot channel are bounded.
Shutdown has priority even while an event send waits for space, preventing a
full event queue from deadlocking handle destruction. The solver tick itself
has finite work budgets rather than preemptive cancellation. ReadObservations
clones the complete retained recording at command processing, so later UI edits
or continued stepping cannot change the captured export. Timer-driven failure
changes lifecycle/status while preserving last accepted physical state/time/data.

Scene export repeats canonical authored document and actual timestep/solver
controls on every row, quotes CSV fields and doubles embedded quotes. Values
use round-tripping Rust decimal formatting. Consistent strictly increasing finite
sample times, simulated provenance, unique schema, numeric finiteness and output
size are checked; final filesystem mutation reuses atomic sibling replacement.
The hardcoded version 1 in the UI currently equals the solver's recorded `"1"`;
using the recorded value explicitly would avoid future version drift.

Continuous forces/accelerations are correctly named and exclude hard-constraint
and contact impulses. Integrator diagnostics contain N*s and N*m*s impulse
vectors separately. **Only the latest diagnostics are present in snapshots;
impulses are not retained in RecordedSceneRun or exported to CSV.** Export claims
must stay scoped to the continuous/state channels currently recorded. Dividing
an impulse by dt would be an interval mean, not an instantaneous force.

The runtime view only reads immutable snapshots. It obtains vector components
from observations after checking unit, dimension and current-sample time; no
numerical derivative, force law, integration or model-state update occurs in UI.
Its local/world anchor transform is a graphics projection. Generation/time reset
clears histories; preview queues retain at most 1000 points each. Coalescing and
missing samples are correctly explained as a preview, while full CSV uses the
worker recording. Nonfinite/unsupported screen coordinates hide a glyph rather
than injecting invalid physical values.

Editor changes are authored initial conditions only. Candidate properties and
body drags validate before acceptance. Compound deletion removes dependent links
and forces and forms one undo record. Drag history commits on release and Escape
restores the pre-drag scene. Undo depth is bounded; redo depth cannot grow beyond
the bounded undone history. ID allocation uses checked monotonic watermarks and
never reuses a previously allocated identity after undo/delete/open.

Independent SI geometry checks: the ruler uses hypot(delta_x,delta_y) in metres;
the protractor normalizes its two vectors then computes abs(atan2(cross,dot)) in
radians, avoiding the overflow of raw squared lengths/products. For points
(3,0),(0,0),(0,4), the endpoint ruler is 5 m and the middle-point angle is pi/2.
Coincident rays reject an undefined angle. These tools are explicitly authored
geometry, not runtime instrument measurements. A cursor probe reverses the f64
camera mapping with +y upward. Finite f64-to-screen checks and visibility radii
remain presentation choices and never alter canonical radii/positions.

## Acceptance still owned by integration

The earlier nonblocking background-polling concern is corrected: the root app
now calls `sandbox.poll()` on every UI frame before selecting its presentation
route. Events, coalesced snapshots and file/recording completions remain drained
while Experiments is visible. This changes polling only; physics remains owned
by the scene worker. The default scene plot now chooses a dynamic body position
channel from immutable authored motion metadata before using its old fallback.

Root must execute its required targeted/workspace checks after corrections,
exercise native editing/save/open/run/export and malformed-file recovery, and
record exact gate scope. Existing implementation-authored tests provide useful
regression coverage but do not replace this independent source/dimension review.
No whole-v1, hosted-platform native, arbitrary-scene convergence or exact
conservation guarantee is made here.

## Freeze follow-up: docs, shipped examples and exported references

Independently inspected `docs/SANDBOX.md`, release notes, both schema-3 scene
examples and `physica-ui/tests/scene_examples.rs`. Workspace/lockfile package
versions agree on 0.3.0. The guide distinguishes authoring, activation, separate
run data, first-order stepping, residual versus trajectory error, continuous
forces versus impulses, preview versus full recording and bounded support.

The spring example has a fixed anchor y=1 m, rest length 1 m, a 2 kg dynamic
disk released from y=vy=0, gravity -9.81 m/s², stiffness 20 N/m and zero damping.
The trajectory stays below the anchor, so extension is -y and
m*y''=-m*9.81-k*y. Independent equilibrium is y_eq=-0.981 m, omega=sqrt(10) s^-1,
and y(t)=-0.981*(1-cos(sqrt(10)*t)); vy(t)=-0.981*sqrt(10)*sin(sqrt(10)*t).
These agree with the shipped finite-horizon test; the bound is not presented as
arbitrary-step or long-horizon accuracy. For impact, independently evaluated
exact Fraction formulas with mA=2 kg, mB=3 kg, incoming (+1,-1) m/s and e=2/5
produce (-17/25,3/25)=(-0.68,0.12) m/s, momentum -1 kg*m/s and outgoing relative
speed 0.8 m/s. The shipped impact test asserts these values. A first test draft
called private `SceneSession::command`; root corrected this to public
`recorded_run()` without widening the production API before freeze.

I independently parsed the actual `/tmp/physica-v03-native.csv` with Python csv,
checked all finite values, simulated provenance, consistent 37-channel schema,
solver ID/version/dt, repeated authored physical document and exact indexed
sample times. It has 132 samples / 4884 rows, t=0..1.31 s, macro dt=0.01 s and
four substeps (h=0.0025 s). Direct analytical comparison over those samples gives
maximum y error 0.0038816048429541894 m and vy error
3.956729061194153e-5 m/s, exactly matching retained native-csv-check.json.
The CSV SHA-256 is b25c16674477826b18849398497bb1f8ea9b0b1a9f73c579c13cca9ea041ec74.
Its embedded scene, solver settings, timestep and provenance match the retained
native-scene.physica. Export uses a fresh recording-wrapper identity and no
future horizon; it is not a byte-identical copy of the saved project wrapper.
The saved scene SHA-256 is ebd0da318160b0c475a09ab6ef486caa8562f7bf34d4c63994393af0730b4243.
Actual dialog actions/screenshots/resave identity are root's native evidence;
this independent follow-up verifies the exported numerical artifact and hashes.

The final classical hinge loop now enumerates the fixed [dx,dy] array rather
than indexing `d[axis]` in 0..2. In both forms row 0 has gap dx with ex Jacobian,
row 1 has gap dy with ey Jacobian; stable row identity/order and physical signs
are unchanged. The final source identity below supersedes the older physics
review hash only for that scoped mechanical loop adjustment. No new physical
method or stronger numerical claim is introduced.

## Historical source identity (before corrections)

```text
3304cc5fea3787bfb65ebe2eb1a47c812a634272823bb6510429ff160b339675  crates/physica-runtime/src/scene.rs
53ae4ec9b59e0aa1cd8aeee777b40f0301bcd9065e29ece5a92b6d1ef97907db  crates/physica-runtime/tests/scene_workflow.rs
2d1206024a5434b57c631a6607802f9caee1a4c1346adfd00fdee9afa55021a3  crates/physica-ui/src/editor.rs
fbbdfd46b15a5cc8924ae1438059d0be7c08a16f9b3be5561de0d904cb69e8b8  crates/physica-ui/src/sandbox.rs
cf2ae951e208a381d52e0416b4cdb04e1e61d0b6354598e515aba619b3116b68  crates/physica-ui/src/scene_run_view.rs
c32d66747034974250cce1921b1cb107dbf21e52e4d051ec0c2e246b5de058a1  crates/physica-project/src/scene_export.rs
```

## Prior document-review source identity reconciliation

Compared retained original files whose hashes exactly match the old document
review, rather than assuming a historical mismatch is benign:

- `Physica-documents/crates/physica-project/src/lib.rs` still hashes to the
  reviewed 8113943be712313d3484ff00b2fe474c5ea43eb1d5981ad6e8c8f9d5c345073f.
  The final lib.rs differs only by `mod scene_export` and public re-exports of
  `scene_observations_csv` / `save_scene_observations_csv`. Strict JSON decoding,
  schema migration, generic document wrappers and atomic file helpers are
  unchanged from that reviewed source. The exported module is covered by this
  independent integration review and its malformed-metadata follow-up above.
- `Physica-stepper/.planning/contracts/scene-stepping.md` still hashes to the
  old reviewed 24f6b01a7a8007bb3a870b19d4b3926c465b6a384c44be0852d9f93de82a1e43.
  The final contract adds only the closing runtime-integration paragraph:
  runtime owns concrete classical-adapter compile/swap and may depend on
  classical. The support envelope, numerical map, impulse records and signs
  were already present in that exact reviewed copy and do not change here.
  Actual manifests match the decision: runtime depends on core, integrators
  and classical; classical production depends on core, integrators on core,
  project on core. Classical has no runtime/project/UI/renderer production
  dependency, so the new edge does not introduce a crate cycle or move
  numerical integration into classical or UI.

These scoped source comparisons find no blocker. The two final hashes below
explicitly supersede those older document-review identities. They do not make
historical checks retroactively executed on later source.

For the optimized native impact summary, independent exact body impulse is
mA*(vA-uA)=-84/25=-3.36 N*s and mB*(vB-uB)=84/25=+3.36 N*s. This agrees with
the root-reported latest-macro display. The reviewer did not perform the native
action/capture and does not independently claim the screenshot's execution.

## Final reviewed source identity

All four original findings are corrected in this source identity. Latest
impulse/projection display, background polling, dynamic default plot, version,
shipped examples/docs, regression-source, prior-document source reconciliation
and exported-artifact follow-ups are included. The guide explicitly preserves
the bilateral/unilateral activation distinction. `git diff --check` passes.
No unresolved scoped source/science blocker remains. Cargo/native action results
belong to root integration; independent exported CSV/reference checks are above.

```text
3e16e5019add7d5b00566150429e2109b456216c32c87e0396cc2d0fb9dca232  Cargo.toml
bed77daa68fab1652fe5217a9fc7cbc6edea33e8054ce4ca643ba544380048d2  Cargo.lock
105bdd78c05a20970c2a3659d8258a0674ccb43408dc0825f17c88317c4e94e8  crates/physica-classical/src/scene.rs
3304cc5fea3787bfb65ebe2eb1a47c812a634272823bb6510429ff160b339675  crates/physica-runtime/src/scene.rs
53ae4ec9b59e0aa1cd8aeee777b40f0301bcd9065e29ece5a92b6d1ef97907db  crates/physica-runtime/tests/scene_workflow.rs
b686341e61bf902ce64aa9275966298d2d012a7fd03e28c649e44d47f509344c  crates/physica-ui/src/app.rs
2d1206024a5434b57c631a6607802f9caee1a4c1346adfd00fdee9afa55021a3  crates/physica-ui/src/editor.rs
b30acd1a45bac30e2c015e575920da83f8e0fd390b9c952f721797aa2c3b3ec6  crates/physica-ui/src/sandbox.rs
7e81aa1f37028d2c9cbfc38f6442ce53b9d784b6902702e3e7dc981e9aa6593f  crates/physica-ui/src/scene_run_view.rs
aeabc72d30c4c207d5c39ed9b5ce805da6213da4ac00b4bed4fc839d127f0cbd  crates/physica-ui/tests/scene_examples.rs
279dd603a0e00ce5705cb66603472b8a48eb842829866a6918c44bf4641cbfe5  crates/physica-project/src/scene_export.rs
6e4a0bff5426bda7d70c9e384636faab3613d005733e163c7ea5a6d11a3b2b05  docs/SANDBOX.md
9a83beec0def52b679cf60fd97cc2429344c1b702d491c54e09d8a330acba23f  docs/releases/v0.3.0.md
24b118142213ebdc0f8a4812223bcfb27695d04c1aba6d8ca6faeed48e2e51b8  examples/scenes/spring.physica
d9b017e909ee0e0cb18e33b7df8804edab0cdf9bccc4d8ea51935fcc424a5e38  examples/scenes/impact.physica
8460b1b897106317e59615687579ff1ef0436e7b36c869743135e1d83c8fdcf5  .planning/evidence/v03/native-csv-check.json
ebd0da318160b0c475a09ab6ef486caa8562f7bf34d4c63994393af0730b4243  .planning/evidence/v03/native-scene.physica
fa73a4b78cfe194248c9cd9ecbf198b72ce6bef4615fc811ee171fc100dd9adc  crates/physica-project/src/lib.rs
90567385e65ba8a7c78744907b727ae48961054dee3b7e31ccfaaf74548bef20  .planning/contracts/scene-stepping.md
```
