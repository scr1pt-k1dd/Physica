# Physica workbench

Launch with `cargo run -p physica-ui --locked -j 2` or the built `physica-ui`
binary. The current workbench opens a nonlinear simple pendulum released from
rest. The experiment selector also offers harmonic, damped and driven spring
oscillators and eight mechanics experiments. Selecting a template starts a fresh paused experiment; save or export
the current run first if you need its results. All displayed and exported data are simulated.

## Run and inspect

Edit length (m), bob mass (kg), gravity (m/s²), initial angle (rad), or fixed
timestep (s), then apply the configuration. Applying starts a new paused run
and clears the old run's recorded observations. Save or export results first if
you need them. The mass changes energies but cancels out of the ideal pendulum's
angular acceleration.

RUN/PAUSE or Space controls the worker. STEP or Right Arrow advances one
numerical tick. RESET returns to the authored initial conditions. A completed
or failed run must be reset before starting again. Numerical time uses the
chosen timestep; its speed relative to wall-clock time is not an accuracy claim.

Drag the world view to pan; scroll to zoom around the pointer. Fit view centers
the pivot and fits the full swing, including long pendulums such as 100 m. The
fitted view adapts to window and panel resizing. Applying or opening a changed
length fits it automatically; manual pan/zoom otherwise remains in place until
you choose Fit view. The angle and energy graphs use separate axes and units. Their
bounded previews can skip worker samples. Select angle or angular velocity and
total, kinetic or potential energy in the plot controls. The optional small-angle
overlay compares the nonlinear numerical angle with the analytical linearized
approximation for release from rest. Differences include approximation and phase
drift; they are not an estimate of solver error. NOTES explains the equations and
assumptions, including RK4's lack of exact energy conservation. Narrow windows
show notes in a separate window to leave space for the scene.

## Spring oscillators

The three oscillator templates share one model. Harmonic starts with an ideal
unforced spring; Damped adds viscous resistance; Driven adds a cosine force that
starts positive at time zero. Edit mass (kg), spring constant (N/m), damping
(N*s/m), drive amplitude (N), drive angular frequency (rad/s), initial position
(m) and initial velocity (m/s), then apply to start a new paused run. Frequency
is angular frequency in rad/s. Setting it to zero gives a constant force; zero
drive amplitude disables the force.

Displacement is positive right from the unforced equilibrium. The spring and
rail are schematic: their drawing adds no collisions, stops or spring rest length
to the model. Pan, zoom and Fit view change framing. Select displacement, velocity
or acceleration for the motion plot, and energies in J or powers in W for the
separate diagnostic plot. Dissipated power is nonnegative; drive and net power
can have either sign. Mechanical energy excludes heat and the external actuator.

With mass 1 kg and spring constant 16 N/m, damping 8 N*s/m is critical and
10 N*s/m is overdamped. A nonzero initial velocity can still produce an initial
motion away from equilibrium or a crossing. The notes and
[oscillator experiment guide](experiments/oscillator.md) explain the assumptions,
drive transient and energy balance. Powers are instantaneous; cumulative work
analysis is not currently offered.

The supplied oscillator runs use a 0.005 s step over 10 s (harmonic/damped) or
20 s (driven). Ready-to-open project files are in
[`examples/oscillators/`](../examples/oscillators/). For new parameters, reduce the step and compare results over your
chosen horizon. Strong damping and rapid forcing need a smaller step. RK4 does
not preserve mechanical energy exactly.

## Projects and results

SAVE/Ctrl+S stores a versioned `.physica` JSON project. OPEN/Ctrl+O validates a
project before applying it. Projects store authored parameters and solver
configuration; they do not resume the instantaneous physical state or preserve
the run history. Opening resolves the saved model and version, including a switch
between pendulum and oscillator. An unsupported or invalid project leaves the
current run, authoring values and path intact. Template names are starting points;
the saved model and full parameter values determine the reopened experiment.

CSV exports every currently retained sample from the worker, including the
initial sample, regardless of how many points the preview displayed. Exporting
while running captures the recorded prefix at the time the worker processes
the request. CSV rows contain time, variable ID, canonical SI value, unit,
seven-base dimension exponents, simulated provenance, model/solver versions,
timestep, build version and parameter JSON. Quoted fields follow standard CSV
escaping. Import numerical columns as numbers in a spreadsheet or analysis tool.

The runtime stops before silently discarding scientific samples: one run is
limited to 100000 observations and a 64 MiB accounted observation payload.
Export has a separate 256 MiB encoding limit. These are data limits, not a bound
on total process memory. Export and reset before beginning another long run.

The available scientific checks cover named cases and finite horizons. Compare
results at successively smaller timesteps for a new parameter regime. Values
that produce a numerical range error require rescaling or a different method;
there is no claim of arbitrary-precision calculation or universal solver accuracy.

## Classical mechanics and numerical methods (0.2)

Choose projectile, drag, sliding incline, Atwood, double pendulum, coupled
oscillators or elastic contact in the experiment library. Ready-to-open files
are in `examples/mechanics/`. `physica-ui --experiment MODEL_ID` opens a template;
`physica-ui --export-templates DIRECTORY` writes all built-in authored projects.
Model IDs are listed by an invalid `--experiment` invocation.

The generic world view reads Cartesian positions from simulated observations.
Drag/scroll navigates the plot. Glyph radii are schematic. Velocity vectors
multiply by the chosen scale in seconds; acceleration vectors multiply by its
square. Select any observable to see its own SI axis, or choose an x/vx or y/vy
phase portrait. Analytical overlays appear only for channels whose model
publishes a compatible reference. Preview histories contain at most 2000
received snapshots; full scientific samples remain available through CSV.

Select a numerical method in the inspector and apply to start a fresh run.
Verlet/leapfrog require explicitly declared velocity-independent acceleration;
they are unavailable for drag, double pendulum and damped oscillators.
Semi-implicit Euler has first-order accuracy; the Verlet/leapfrog maps are
second order. Stability and accuracy depend on the parameters and step size.
Adaptive RK5(4) controls a dimensionless local error estimate and reports
accepted/rejected internal substeps for the last output interval. Output times
remain on the authored uniform grid; no interpolation is used. Set relative
and absolute tolerances, or a separate absolute SI tolerance for every state
component. These controls do not promise a global error bound or solve stiffness.

The projectile has no ground collision. The incline supports downhill kinetic
sliding without stopping or stiction. Atwood has no travel stops. Contact is a
finite-duration compliant Hooke force, without friction or an instantaneous
rigid impact solver. NOTES and `docs/experiments/mechanics.md` document equations,
units, sources and validity limits. These eight templates are distinct models;
harmonic/damped/driven presets still count as one oscillator model.

New saves use project schema 2 and retain the method/tolerances. Schema 1 files
load with their original RK4 settings. CSV adds `solver_config_json` alongside
solver ID/version. Saving remains an authored project, not a runtime checkpoint.

## Planar scene editor

Choose SCENE EDITOR / Ctrl+E, then Open scene for `examples/scenes/*.physica`.
See [the sandbox guide](SANDBOX.md) for authoring, separate activation, SI
measurements, numerical limits and state/continuous CSV semantics.

## Spatial experiments and recording CSV

Rotation, rotating-frame and gravity experiments are available from the catalogue.
Model notes state equations, frame, units and limits. Use the 2D/3D perspective
selector above the view. 3D needs explicit x/y/z observation channels; older
planar-only models retain their 2D view. Drag to orbit, right-drag to pan, scroll
to zoom and Fit 3D to fit received tracks. Click a body to inspect its observed
position. Principal body axes e1/e2/e3 and world x/y/z are distinct; glyph lengths
are display scales. Principal moments and the symmetric world inertia tensor
come from the model in kg·m². Camera changes never modify simulation state.
Velocity, acceleration and force arrows use the displayed s, s² and m/N scales.
All values and tracks are simulated; trails show bounded received previews.

Experiment CSV exports every accepted recording sample. The compact long-form
header uses `parameters_json_first_row` and `solver_config_json_first_row`: these
run-wide JSON values are present on the first data row and inherited by all
subsequent rows with empty cells. Import them once before analysing other rows.
Time, variable, value, unit, dimension, provenance and model/solver identity stay
on every data row. The legacy repeated-JSON `observations_csv` API remains for
clients requiring independently copied rows, within its original size limit.
The scene editor's CSV remains its separately documented authored-scene format.
