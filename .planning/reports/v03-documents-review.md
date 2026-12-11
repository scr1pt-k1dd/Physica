# Independent scene document and core declaration review

Reviewer/owner: `/root/science_followup`, independent of document/core
implementation. Date: 2026-12-11. Owned output: this report only. Dependencies:
approved authoring/stepping contracts and source manifest below. Acceptance:
inspect strict units/schema migration/duplicates/bounded I/O/atomic preservation
and the numerical declarations without claiming a working scene solver.
No production source changes, Cargo builds or native execution were performed.

## Result

No unresolved source-review blocker found for the scoped schema-3 persistence
and core declaration integration. This result covers source/data-flow and
independent dimension reasoning. The integration owner must record actual
package/workspace tests and later full physical/native acceptance. Passing
structural decoding intentionally does not prove activatable geometry, achieved
constraint accuracy or correctness of the forthcoming numerical implementation.

## Independent checks and reasoning

The schema-3 DTO uses separate internally tagged content and run-settings
variants. Whole-document validation requires Experiment/Ode or Scene2d/Scene2d;
unknown fields, variants and solver ID/version reject. An ambiguous supported
model ID/version match rejects rather than selecting the first. Scene-only
loading needs no built-in model dependency. An empty scene can remain an
authored draft; physical activation must independently require a dynamic body.

Every new scene scalar/vector physical field is encoded with explicit dimension
and canonical unit. Reading requires matching both, plus finite values.
Independent dimension checks: force has (L,M,T) exponents (1,1,-2); stiffness
force/length is (0,1,-2); damping force/velocity is (0,1,-1); angle is SI
dimensionless with unit rad and angular speed has time^-1 with unit rad/s.
Gravity is length/time^2. No unit conversion or implied centimetre/metre
reinterpretation occurs. The two vector components share the declared physical
quantity; structural core validation then checks finite domains, IDs, body/link
counts, point-anchor rules and references. Tolerances are separately typed m
and m/s; restitution cutoff is m/s, while restitution/friction are dimensionless.

`strict_json_value` rejects duplicate decoded object key strings recursively
before `serde_json::Value` or internally tagged enum buffering could discard a
previous value. It calls the normal deserializer, retains its recursion limit,
and explicitly calls `end()` to reject a trailing second JSON value or suffix.
JSON numeric NaN/infinity/overflow cannot become accepted finite SI state.
Schema-3 f64 values pass through `serde_json::Number` as numerical values;
there is no intermediate decimal print/reparse or tolerance-based equality.
The workspace's already-reviewed float_roundtrip parser feature remains relevant.
Integer IDs retain u64 parsing and are not converted through an f64 identity.

Version migration is explicit. Schema 1 rejects an unexpected solver field and
receives the existing default RK4; schema 2 requires its explicit solver.
Wrapping as schema 3 moves original parameters, solver controls, identity,
metadata, timestep, optional horizon and simulated provenance without physical
calculation. The legacy experiment wrappers can unwrap schema-3 Experiment/Ode
and subsequently run their original metadata validation. Scene2d through an
experiment-only wrapper returns an actionable generic-document API error; no
placeholder model or RK4 scene interpretation is introduced. Loading never
writes/migrates the original file in place. Public conversion functions are
representational conversions, with documented validation at encode/use boundaries.

Both in-memory decoding and encoding enforce 8 MiB. File loading uses the shared
reader capped at limit+1 bytes, detecting an oversized stream without relying
on a separate mutable file-length query. Array/domain limits are also checked
before constructing accepted core entities. Metadata/labels retain bounded UTF-8
byte lengths. Future schema versions reject rather than rewriting user files.

`save_document_atomic` evaluates complete validation and serialization before
calling the shared sibling-temp replacement helper. Its create_new boundary
prevents truncating another process's temporary path. Write/sync/close precede
rename, and only a successfully owned temporary is cleaned up on failure.
Validation/encoding failure cannot enter filesystem mutation; write/sync/rename
failure does not first remove the destination. Parent-directory fsync and crash
durability limits remain expressly documented; this source review does not
claim stronger filesystem guarantees or a hosted-platform execution result.

## Core numerical declaration scope

`SceneState2d::validate` checks 1..16 finite body records with nonzero strictly
ascending stable IDs. It is not a physical activation validator. Scene masses,
row Jacobians and optional contact tangent data carry the proposed units: a
linear coefficient is dimensionless, angular coefficient metres, gap metres,
velocity multiplier N*s and angular impulse N*m*s. The unilateral C>=0,
J*u=Cdot convention and body ordering are documented. Settings restrict finite
positive tolerances, nonnegative cutoff and bounded positive integer work
budgets; defaults match persistence settings.

The trait depends only on core; force/geometry evaluation belongs to classical
and updates to integrators. There is no engine/UI/project dependency or model
stepping implementation in these declarations. The forthcoming integrator must
still validate mass/row counts, indices/order, finite/effective mass values,
fixed/point restrictions and all callback outputs. Core public record types are
not proof that an arbitrary external trait implementation obeys those contracts.
Per-body accumulated impulse data avoid reconstructing earlier impulses from a
final-geometry Jacobian. Projection corrections remain separate diagnostics.

## Reviewed tests and evidence limits

Inspected implementer tests cover every body/link/anchor/force round trip,
explicit units, schema1/2/3 experiment migration/wrappers, tag mismatch,
unknown fields, wrong dimensions/units, IDs/references/counts, nonfinite and
solver-control boundaries, nested duplicate fields, file-size rejection and
unchanged destination bytes after invalid saves. They are useful regression
coverage, not independent executed verification. Existing atomic helper tests
remain applicable because the new API reuses that helper without modifying it.

Nonblocking useful additions at the integration owner's discretion: explicit
escaped-equivalent duplicate key, trailing JSON/depth-limit, awkward f64-bit
roundtrip and IDs above 2^53 cases. Current source paths already handle them as
described; this review does not require redundant tests to establish a new
physics method. Numerical stepping and scene observations require a separate
independent science review once implementation is available.

## Source identity

```text
2a7ff49f5bc0da97b3e1bd007a014df3a68e2d5d894985195fe6b179e8aeae73  crates/physica-core/src/scene.rs
425c419df42396b34823501786011d01b072a5bd1a7c254cee691702e3e634b0  crates/physica-core/src/scene_dynamics.rs
96179003420800535384576f54e485b0afd36029be06fa94773e186e5f68e25c  crates/physica-project/src/document.rs
39e2ecefe0abb6ad9fb4165b540315703ca6294c1baaf846c2d4e95cf561d70e  crates/physica-project/src/scene.rs
8113943be712313d3484ff00b2fe474c5ea43eb1d5981ad6e8c8f9d5c345073f  crates/physica-project/src/lib.rs
e798fa9d492ee030e9dc7e8d9a16f00e5156685593fc89dd22801bf6c3036d75  crates/physica-project/tests/scene_document.rs
a804b7c4360352f7fc6b5f80d5651839af2def682b589e43289748535b81fbb3  .planning/contracts/scene-authoring.md
24f6b01a7a8007bb3a870b19d4b3926c465b6a384c44be0852d9f93de82a1e43  .planning/contracts/scene-stepping.md
```
