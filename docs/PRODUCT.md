# Physica product scope

Canonical repository: https://github.com/scr1pt-k1dd/Physica.

Physica is a desktop scientific environment for authoring, running, inspecting and reporting interactive physical simulations. It is educational/research software, with discoverable equations, assumptions, SI units, solver/error controls, provenance and limitations. All synthetic measurements are visibly labelled simulated.

## Mandatory stable v1.0 target

The user-authorized full scope is normative in [V1_RELEASE_CRITERIA.md](V1_RELEASE_CRITERIA.md). Earlier planning limited stable scope to 8–12 scenarios and deferred 3D/user equations; that scope is superseded. Do not remove mandatory features to declare completion.

- At least 40 mathematically distinct interactive experiments across kinematics, dynamics, oscillations, rotation, noninertial frames, gravity, waves, electrodynamics, thermodynamics, optics and nonlinear/chaotic dynamics. Parameter presets count once.
- RK4, semi-implicit Euler, velocity Verlet, leapfrog and adaptive Runge–Kutta with mathematically valid compatibility, configurable steps/tolerances and error diagnostics.
- Universal typed scene sandbox: point masses and rigid bodies, springs/rods/threads/hinges, applied forces, collisions, create/delete/inspect/drag/multiselect, undo/redo, saved scenes and measurement tools.
- Scientific 2D/3D views, force/velocity/acceleration vectors, trajectories, vector fields, phase portraits, FFT spectra, heatmaps, inertia tensors/principal axes and analytical/numerical comparisons.
- Linear/nonlinear least squares, FFT, statistics, differentiation/integration, uncertainty propagation, bounded safe expressions and user differential equations.
- At least ten complete virtual laboratories with instruments, seeded noise, resolution, measurement tables, uncertainty analysis and reporting.
- OLED Dark Mono workbench: catalogue, viewport, object tree, inspector, configurable panels, project tabs, command palette, shortcuts, Russian/English UI and educational help; responsive small/wide layouts.
- Versioned `.physica`, CSV/JSON/SVG/PNG/LaTeX/Markdown, autosave/crash recovery. Add PDF if a reliable generation mechanism is available and document the mechanism assessment.
- Independent risk-based science/architecture review, automated/hostile-input/workflow tests, representative performance validation and tested artifacts for every platform claimed supported.

GPU compute, arbitrary binary plugins, browser deployment and massive-scale hydrodynamics are not needed to preserve these criteria. Physics stays headless/CPU-capable. A saved authored project is not a runtime checkpoint.

## Delivery and accounting

The [gap analysis](../.planning/V1_GAP_ANALYSIS.md), [execution plan](../.planning/V1_EXECUTION_PLAN.md), task registry and inventory track evidence. No ready tasks is a scheduling problem, not release acceptance. Preserve valid evidence for unchanged code; expand functionality rather than repeatedly reviewing the baseline pendulum. Native GUI execution must be distinguished from hosted compile/test results.
