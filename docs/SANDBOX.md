# Planar scene sandbox

Choose **SCENE EDITOR** (Ctrl+E), or launch `physica-ui --scene-editor`.
Open scene documents from `examples/scenes/` with **Open scene**. The Experiments
route retains the ten built-in mathematical models and their older project files.
All scene data and measurements are simulated.

## Author initial conditions

Create a material point or a uniform disk. A point has no collision radius or
rotation; a disk has radius in m and moment of inertia m*r²/2. Select an object in
the canvas or object list. Its inspector edits mass (kg), radius/position (m),
velocity (m/s), angle (rad), angular velocity (rad/s) and fixed/dynamic status.
Edit gravity, restitution and friction in the same inspector. **Apply properties**
validates the complete batch; **Revert fields** restores the accepted draft.
The inspector scrolls when its contents exceed the window.

Shift/Ctrl-click adds/removes selection. Drag selected bodies to translate them
as one edit, or drag empty canvas to pan. Escape cancels an active drag. Scroll
zooms; **Fit** restores automatic framing. **Undo/Redo** stores up to 100 complete
edits. Deleting a body also removes its incident links/forces; undo restores them.
Stable IDs are never reused within the editor, including after undo or reopening.

Select two bodies, choose Spring/Rod/Thread/Hinge and **+ Link**, or select one
body for a world anchor. Edit endpoint body IDs and local/world anchors in the
inspector. A spring has rest length m, stiffness N/m and axial damping N*s/m;
a rod fixes anchor distance; a thread only limits its maximum; a hinge joins
anchor positions while allowing rotation. Initial bilateral hard-link positions/velocities
must already satisfy the configured residual tolerances. Unilateral geometry must
be feasible; approaching touching contacts and taut outward-moving threads are
accepted impact initial conditions. **+ Force** creates a
constant world force in N, applied at an editable body-local point.

Two selected bodies show an authored ruler in m. Three show a protractor in rad;
the middle body in object-list order is the vertex. The pointer probe reports
initial geometry coordinates in m. These are geometry measurements of the draft.
They do not infer simulated forces or differentiate a trajectory.

## Activate and observe

**Activate scene** validates the authored geometry and starts a paused run.
Edits stay separate from that run until another successful activation. **Run /
Pause**, **Step** and **Reset run** control the scene worker. Opening another
scene retires the previous run and recording; export first to retain results.
Saving always stores authored initial conditions and settings, not current poses
or a runtime checkpoint. Cancelled/invalid open and failed activation retain the
accepted document/run. File operations run outside the UI thread.

The scene method is `scene-sequential-impulse` version 1: force kick, drift,
nonlinear position projection, then accumulated velocity impulses. It is first
order, with fixed internal substeps. The controls expose macro dt in s, substep
count, iteration budgets, position residual m, velocity residual m/s and a
restitution cutoff m/s. Reduce dt/increase substeps and compare a finite horizon.
Tolerance budgets concern constraint residuals, not global trajectory error.

The simulation canvas displays accepted immutable snapshots, trajectories and
observed vectors: cyan velocity, amber continuous acceleration and violet
continuous force. Vector scales are explicit (s for velocity, s² for acceleration,
m/N for force). Continuous forces include gravity, springs and authored loads;
contact/hard-link impulses are separate. Choose an SI channel beneath the canvas
for its time plot. **Latest constraint/contact impulses** shows the last accepted
macro step in N*s and N*m*s, plus numerical projection corrections in m/rad.
These latest diagnostics are not a retained history and are not in CSV.

**Export full CSV** captures every retained accepted state/continuous observation,
including t=0, independent of coalesced preview frames. Rows carry canonical unit,
seven-base dimension, simulated provenance, actual solver controls, dt, build
version and the authored schema-3 document. Saving and exporting use validated
sibling-temporary replacement. Save/reopen does not preserve run history.

## Supported envelope

This preview supports at most 16 bodies, 16 links and 32 external loads in a
bounded planar scene. Only disks collide. There are no implicit walls or ground,
no arbitrary polygon solids, 3D constraints, continuous collision detection,
stacking guarantee or generic exact energy/momentum conservation claim.
Coincident normals, inconsistent constraints, unsupported mass/geometry scales,
large displacement/projection, unresolved pass-through or exhausted iterations
fail explicitly before accepted state/time/recording changes. Spring stiffness
and damping need step refinement. A fixed support can exchange momentum.

Authoring structural validation is deliberately broader than physical activation:
an incomplete draft can be saved for later repair. Source equations, signs,
references and numerical limits are documented in classical/src/scene.rs,
integrators/src/scene.rs and `.planning/contracts/scene-stepping.md`.
