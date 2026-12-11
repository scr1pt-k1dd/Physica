# Delivery roadmap to v1.0

The normative release gates are [V1_RELEASE_CRITERIA.md](V1_RELEASE_CRITERIA.md). The autonomous [execution plan](../.planning/V1_EXECUTION_PLAN.md) and registry supersede the earlier wave scope below.

| Milestone | Scope |
| --- | --- |
| 0.2 Classical Mechanics | Numerical methods, kinematics/dynamics, double pendulum, coupled oscillators/contact and conservation references |
| 0.3 Sandbox | Typed scenes, points/bodies/constraints/forces/contact, editing/multiselect/undo, measurements and scene files |
| 0.4 Rotation & Space | Inertia/gyroscopes/rotating frames/Foucault/gravity/N-body and spatial 3D |
| 0.5 Fields & Waves | Wave equations/interference/diffraction, EM fields/dynamics, geometric optics and field rendering |
| 0.6 Advanced Physics | Thermal/statistical/molecular physics, nonlinear oscillations and chaos |
| 0.7 Scientific Workbench | Fits/FFT/statistics/calculus/uncertainties, expressions/user ODE, ten labs and report exports |
| 0.8 Product Completeness | RU/EN, tabs/palette/shortcuts, autosave/recovery/migrations, responsive coherent OLED UI/help |
| 0.9 Release Candidate | Full user journeys, hostile inputs, profiling/optimization and platform artifacts |
| 1.0 Stable | All mandatory gates/evidence, 40 distinct accepted experiments, ten labs, independent acceptance and tested published artifacts |

Completed verified groups are committed and pushed. At completed milestones update version/CHANGELOG and publish tested 0.x prereleases. Only a full v1 acceptance permits a stable tag. Never stop because the task queue is empty: audit criteria and decompose the next work.

## Historical wave plan and evidence


## Wave 0 — Discovery (native baseline completed)

Verified current host/toolchain, researched exact egui and physics dependency metadata, documented platform limitations, and independently reviewed numerical/runtime architecture. Exit: lockfile resolves, native minimal-window build and core test both succeed; unsupported target facts and toolchain floor recorded.

## Wave 1 — Foundation (locally verified)

Workspace; core quantity/schema contracts; integrator interface and RK4; typed nonlinear pendulum; worker API; project v1; test gates; OLED design system. Exit: headless model+integrator analytic and convergence tests, runtime queue/stop tests, round-trip persistence tests pass; independent reviewer signs off equation and API contract.

## Wave 2 — Vertical slice (accepted for the tested Linux workflow)

End-to-end pendulum: load experiment, edit values, run/pause/step, see motion and graph, compare analytical small-angle reference, save/open project, export visibly simulated results. Exit: scripted UI user path and independent Physics/Architecture/UX/Integration gates pass on actual available display host.

Evidence and limitations: `.planning/reports/pendulum-integration-gate.md`. The final camera correction includes 104 passing workspace tests and actual long/short-length native rendering. Other platforms and stable release gates remain separate.

## Wave 3 — Mechanics & editor

Oscillators, rigid collision adapter, rotation, 2D typed scene editor; focused 3D viewport only after scenario need and physics contract. Exit: each accepted model has independent analytical/contact references and editor acceptance.

The harmonic/damped/driven oscillator workbench is accepted locally: independent scientific/source reviews, 144 workspace tests and actual native project/full-recording CSV journeys pass. Evidence: `.planning/reports/oscillator-integration-gate.md`. This completes the oscillator scenario; the remaining mechanics/editor scope is still planned.

## Wave 4 — Physics expansion

N-body, wave and geometric optics as independently scoped modules. Thermodynamics. Each subproject produces one finished experiment before the next begins. GPU optional. Exit per model: physics gate and end-to-end UI scenario.

## Wave 5 — Scientific environment

Analysis, fit/FFT, uncertainty, instruments/noise, simulated lab data, CSV and SVG/PNG reports. Exit: analysis runs headlessly on observation schema, unit/provenance preserved, export fixtures reviewed.

## Wave 6 — Hardening

Independent broad scientific review, fuzz hostile project input, integration/recovery, performance/energy profiling, accessibility and UX remediation. Exit: no open critical defect, scientific assumptions documented and benchmarks have representative baseline.

## Wave 7 — Release

Build/release assets for Linux/macOS/Windows, docs, licenses, smoke tests, optional signed/notarized binaries when secrets/platform access exist. Exit: install/run tested artifacts and complete release gate.

Every wave exit is evidence-based; future work does not become `completed` because a stub exists.
