# V1 gap analysis — 2026-12-11

Repository: https://github.com/scr1pt-k1dd/Physica. Audit baseline: `14bd7e3`.
This supersedes the reduced stable scope in historical planning. Existing source and its evidence are retained.

## Verified baseline and missing scope

| Requirement | Code/evidence at baseline | Remaining work |
| --- | --- | --- |
| 40 experiments in 11 areas | Two model IDs: nonlinear pendulum and one spring ODE. Four menu templates; oscillator parameter regimes count once. 144 previously passing tests and native reports | 40 additional distinct experiments below, with per-experiment workflow acceptance |
| Numerical methods | `physica-integrators/src/lib.rs`: fixed RK4; runtime hardcodes it | Explicit mechanical capability, four methods, error controls and persisted choice |
| Scene sandbox | `scene_view.rs` reads pendulum/oscillator samples; no scene document/editor | Points/bodies/constraints/contacts, tree/inspector, drag/multiselect/undo, tools, persistence |
| Visualization | 2D schematic/trails and fixed observable plots | General 2D/3D, vectors/fields/heatmaps, phase/FFT, principal inertia axes |
| Analysis | Observation extraction, robust linear least squares, FFT magnitude headlessly | Nonlinear fits/statistics/calculus/uncertainties/parser/user ODE plus actual UI |
| 10 virtual labs | No lab engine or lab workflow | Seeded instruments/noise/resolution/tables/uncertainties and ten complete labs |
| UI | OLED theme, metadata parameter editor, four-template combo, resizable panels | Catalogue, object tree, tabs, palette, bilingual strings/help and coherent layouts |
| Persistence/export | Strict JSON schema 1, atomic writes, CSV with full observations | Solver/scene migrations, autosave/recovery, JSON/SVG/PNG/LaTeX/Markdown; assess reliable PDF |
| Platforms/release | ARM64 Linux native evidence. CI 48816364004 passes Linux x86_64, Windows and WASM | macOS runner was unavailable; execution/artifact smoke and performance/release hardening remain |

## Mathematical experiment inventory

An inventory row is a target, not completion. Variants that only change parameters do not increase the count. Distinct equations/capabilities or a substantially different validated physical measurement must justify each experiment. `gravity-scattering` requires its own unbound-domain/scattering validation; if it is merely a Kepler preset it will not count and another distinct model must replace it.

| ID | Experiment | Domain | Milestone | Owner task | Audit status |
| --- | --- | --- | --- | --- | --- |
| simple-pendulum | Nonlinear simple pendulum | oscillations | 0.1 | FOUND-03 | accepted |
| spring-oscillator | Hooke oscillator with damping and drive | oscillations | 0.1 | OSC-SCENARIO-01 | accepted |
| projectile | Uniform-gravity projectile | kinematics | 0.2 | V1-MECH-02 | planned |
| linear-drag | Linear-drag projectile | dynamics | 0.2 | V1-MECH-02 | planned |
| quadratic-drag | Quadratic-drag projectile | dynamics | 0.2 | V1-MECH-02 | planned |
| inclined-plane | Sliding friction on an incline | dynamics | 0.2 | V1-MECH-02 | planned |
| atwood | Atwood machine | dynamics | 0.2 | V1-MECH-02 | planned |
| double-pendulum | Double pendulum | chaos | 0.2 | V1-MECH-02 | planned |
| coupled-oscillators | Coupled spring masses | oscillations | 0.2 | V1-MECH-02 | planned |
| elastic-collision | Finite-duration elastic contact | dynamics | 0.2 | V1-MECH-02 | planned |
| rolling-body | Rolling rigid body down incline | rotation | 0.4 | V1-ROT-04 | planned |
| torsion-pendulum | Torsion pendulum | rotation | 0.4 | V1-ROT-04 | planned |
| euler-top | Torque-free asymmetric top | rotation | 0.4 | V1-ROT-04 | planned |
| heavy-top | Heavy gyroscope | rotation | 0.4 | V1-ROT-04 | planned |
| coriolis | Motion on a rotating platform | noninertial | 0.4 | V1-FRAME-04 | planned |
| foucault | Foucault pendulum | noninertial | 0.4 | V1-FRAME-04 | planned |
| kepler | Two-body Kepler orbit | gravity | 0.4 | V1-GRAV-04 | planned |
| three-body | Newtonian three-body gravity | gravity | 0.4 | V1-GRAV-04 | planned |
| gravity-scattering | Hyperbolic gravitational scattering | gravity | 0.4 | V1-GRAV-04 | planned |
| restricted-three-body | Circular restricted three-body | gravity | 0.4 | V1-GRAV-04 | planned |
| string-wave | Vibrating string modes | waves | 0.5 | V1-WAVE-05 | planned |
| dispersive-chain | Dispersive mass-spring wave chain | waves | 0.5 | V1-WAVE-05 | planned |
| wave-interference | Two-source wave interference | waves | 0.5 | V1-WAVE-05 | planned |
| single-slit | Single-slit Fraunhofer diffraction | optics | 0.5 | V1-OPTICS-05 | planned |
| double-slit | Young double-slit experiment | optics | 0.5 | V1-OPTICS-05 | planned |
| ray-interface | Ray reflection and refraction | optics | 0.5 | V1-OPTICS-05 | planned |
| thin-lens | Thin-lens imaging | optics | 0.5 | V1-OPTICS-05 | planned |
| electrostatic-charges | Electrostatic charge field | electrodynamics | 0.5 | V1-EM-05 | planned |
| electric-dipole | Dipole in an electric field | electrodynamics | 0.5 | V1-EM-05 | planned |
| cyclotron | Charged particle in magnetic field | electrodynamics | 0.5 | V1-EM-05 | planned |
| crossed-fields | Crossed electric and magnetic fields | electrodynamics | 0.5 | V1-EM-05 | planned |
| rlc | Driven RLC circuit | electrodynamics | 0.5 | V1-EM-05 | planned |
| newton-cooling | Newton cooling | thermodynamics | 0.6 | V1-THERMO-06 | planned |
| thermal-exchange | Coupled thermal reservoirs | thermodynamics | 0.6 | V1-THERMO-06 | planned |
| heat-diffusion | One-dimensional heat diffusion | thermodynamics | 0.6 | V1-THERMO-06 | planned |
| ideal-gas-cycle | Ideal gas piston and cycle | thermodynamics | 0.6 | V1-THERMO-06 | planned |
| molecular-gas | Molecular gas dynamics | thermodynamics | 0.6 | V1-MD-06 | planned |
| van-der-waals | Van der Waals isotherms | thermodynamics | 0.6 | V1-THERMO-06 | planned |
| duffing | Duffing nonlinear oscillator | chaos | 0.6 | V1-CHAOS-06 | planned |
| lorenz | Lorenz convection system | chaos | 0.6 | V1-CHAOS-06 | planned |
| van-der-pol | Van der Pol limit cycle | chaos | 0.6 | V1-CHAOS-06 | planned |
| logistic-map | Logistic map bifurcations | chaos | 0.6 | V1-CHAOS-06 | planned |

Machine-readable inventory: `v1_inventory.json`. Acceptance additionally requires model source, automated reference, runtime/project/CSV journey, interactive viewport/plots/parameters/notes and review evidence. The current accepted count is 2/40, not 42/40.

## Risk-driven gaps

Verlet/leapfrog require declared `[q...,v...]` mechanical structure and velocity-independent acceleration; never infer applicability from state length. Double pendulum/drag/Lorentz velocity coupling require appropriate general solvers. PDE/contact/map models require explicit stepping capabilities, not fake ODE dispatch. Full scientific recordings remain independent of UI preview coalescing. Keep existing atomic file/transactional worker guarantees.
