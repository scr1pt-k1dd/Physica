# V1-NUM-02 implementation handoff

Owner: Agent02 / `numerics`. Worktree: `Physica-numerics`, branch
`task/v1-integrators`. Integration owner: Agent00. Scope: optional mechanical
capability in core, integrator implementations/tests, numerical documentation.
Runtime solver selection and persisted configuration belong to integration.

## Delivered behavior

- Explicit `[q...,v...]`, `q'=v` mechanical capability; no inference from length.
  Mechanical steppers reject malformed partitions and mismatched SI dimensions.
- First-order kick/drift semi-implicit Euler, second-order synchronized
  kick/drift/kick velocity Verlet and drift/kick/drift leapfrog. The latter two
  require declared velocity-independent acceleration. State contains no hidden
  staggered velocity.
- Dormand–Prince 5(4) with component-aware normalized local error, bounded
  accepted/rejected trials, finite stage checks and integrated output endpoints.
  Short final remainders may be below the minimum internal step but must meet
  the same tolerance. No interpolation, stiffness/event handling or global error
  guarantee is claimed.
- Source equations/assumptions, tableau reference, method applicability and
  diagnostics are documented in source and `docs/NUMERICAL_METHODS.md`.

## Executed checks (2026-12-11)

Cargo used the shared target directory and an exclusive build slot from root,
with `-j 2`:

- `cargo test --locked -j 2 -p physica-core -p physica-integrators`: **PASS**, 18
  tests (three core, two existing RK4, thirteen new method integration tests).
- `cargo clippy --locked -j 2 -p physica-core -p physica-integrators --all-targets -- -D warnings`:
  **PASS**.
- Direct `rustfmt --edition 2024` on owned Rust files and `git diff --check`:
  **PASS**.

Coverage includes harmonic convergence at fixed endpoints, constant/time-varying
acceleration references, finite-time bounded oscillator energy error without an
exact conservation claim, exponential adaptive references and tolerance
refinement, capability/dimension/domain failures, local-error budgets, tiny final
intervals and accepted/rejected/evaluation counts.

The recovered single-rejection test used an incorrect fixture: relative
tolerance `1e-5` needs two rejected trials for `y'=y`, `h=1`. The fixture now uses
`rtol=1e-4`, `atol=1e-6`: the initial scaled estimate is approximately 1.924 and
the first retry's is approximately 0.801. It still requires exactly one rejected
trial, and additionally checks endpoint error below `5e-5` against `exp(1)`
(observed about `3.12e-5`). Production controller/acceptance criteria were not
relaxed to satisfy the fixture.

## Acceptance limits

These are implementation-authored tests, not independent scientific signoff.
Independent batch review and root's integrated workspace gates remain required.
No long-horizon accuracy, exact energy conservation or cross-platform bitwise
replay claim is made. Arbitrary false model capability declarations remain a
model correctness error; dimensional and partition inconsistencies are rejected
by the methods at the boundary.
