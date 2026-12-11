# Approved 0.2 solver and observation integration

Integration owner: Agent00. Reviewed by the separate science_review role in
reports/v1-scientific-review.md. This records the recovered 0.2 contract.

Core owns SolverMethod/SolverConfig/SolverDiagnostics and the optional
MechanicalSystem capability. Implementations live in integrators; the runtime
alone selects methods, validates applicability and owns mutable stepping.
Config stores method, positive finite dimensionless relative tolerance <=1,
positive finite absolute tolerance in each component's canonical SI unit, and
optional component tolerances matching state metadata length. The common scalar
is an explicit numeric scale in each component unit, not a new universal unit.

Schema 1 migrates to schema 2 with the original RK4. Schema 2 requires an
explicit solver object; schema 1 rejects an undefined solver field. Typed decode
retains duplicate/unknown-field rejection. Correctly rounded JSON parsing is
required to retain stored f64 parameter and solver values. Projects are authored
initial conditions, not runtime checkpoints. CSV retains solver config JSON.

Fixed output times are initial time plus integer index times output interval.
Adaptive substeps reach that interval endpoint without interpolation and expose
accepted/rejected trials plus a dimensionless local estimate for the last interval.
Mechanical suitability requires declared full [q...,v...] layout; Verlet/leapfrog
also require velocity-independent acceleration. Continuous compliant forces may
be ODE models; impulsive rigid contact requires a separate capability.
