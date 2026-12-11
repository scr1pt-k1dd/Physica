# Autonomous v1 execution plan

Integration owner: Agent 00. Canonical remote: `origin` -> `scr1pt-k1dd/Physica`; historical remote: `old-origin`. Main integration branch: `integrate/v1-road`. Preserve the original Default Project checkout and its README edit.

## Current checkpoint — 2026-12-11

0.3 published; 0.4 local science/workspace/native acceptance complete. Distinct
inventory 19/40, labs 0/10, scattering count remains under review. Immediate step:
commit final 0.4 UI/docs/version, run post-integration gates, package exact commit,
publish and verify fresh downloads. Next implement approved shared 0.5 hooks and
integrate preserved wave/field sources with separate reviewer. See CONTINUATION_PLAN.md.

## Execution order and owners

| Milestone | Deliverables and task groups | Gate |
| --- | --- | --- |
| 0.2 | Agent02 numerical capabilities/methods; Agent03 eight mechanics models; Agent00 runtime/persistence/catalogue/general view integration; Agent12 independent scientific review | V1-GATE-02 |
| 0.3 | Agent00 scene document; Agent03 constraints/contact; Agent07 editor; Agent06 measurement tools | V1-GATE-03 |
| 0.4 | Agent03 rotation/frames/gravity; Agent06 spatial renderer | V1-GATE-04 |
| 0.5 | Agent03 waves/optics/EM; Agent06 fields and heatmaps | V1-GATE-05 |
| 0.6 | Agent03 thermal/molecular/nonlinear models | V1-GATE-06 |
| 0.7 | Agent08 analysis/parser; Agent02 user ODE; Agent09 instruments and ten labs; Agent10 export | V1-GATE-07 |
| 0.8 | Agent07 localization/tabs/palette/shortcuts/OLED UX; Agent10 autosave/migration/recovery | V1-GATE-08 |
| 0.9 | Agent13 profiling/platform artifacts; Agent11 malformed-input and complete workflow validation | V1-GATE-09 |
| 1.0 | Agent14 complete documentation; independent Agent12 final requirements acceptance | V1-FINAL-10 |

Full task details, owned paths, dependency graph and executable/functional acceptance commands are in `tasks.json`. The 42 candidate experiments and ten labs have individual identity/equation/owner records in `v1_inventory.json`; only accepted evidence contributes to readiness.

## Scheduling

Use two coding agents initially; allow a third read-only science reviewer when resources permit. Every agent has an isolated branch/worktree and explicit files. Only integration owner changes shared contracts/manifests/CI, unless expressly delegated. One local Cargo command at a time, default `-j 2`, shared target directory `/home/convulsive/Documents/Default Project/target` with serialized ownership. No unattended concurrent Cargo recompiles.

Implementer unit/reference tests accompany numerical work. An independent reviewer batches related methods/models. UI changes use focused functional/native visual checks. Full workspace fmt/tests/clippy before major milestone integration; retain existing unchanged evidence rather than repeatedly revalidating one pendulum. Integrate small commits and push each verified group; update state/registry/report after meaningful integration. At milestone completion update package version, CHANGELOG, tag and prerelease 0.x; attach only successfully built/tested artifacts and SHA256SUMS, download and verify. Stable v1 only after all criteria. No force push or history rewrite.

## Mandatory continuation loop

Read actual state -> choose unmet criteria -> decompose missing tasks -> assign -> implement -> targeted checks/review -> fix -> integrate/commit/push -> update evidence/state -> immediately select next work. If ready list is empty, inspect mandatory criteria and create the next queue. If a task/network/runner is blocked, record evidence and work on an independent branch. Session/context limits require a committed exact recovery checkpoint and continuation commands; they never change the definition of v1.0.

## First API decisions

Existing OdeModel and Stepper remain backwards compatible. A default optional MechanicalSystem capability explicitly declares position/velocity partition and velocity-independent acceleration eligibility. Adaptive RK integrates bounded substeps to each uniform output macro timestamp; no interpolation claim. Solver choice/config is persisted via a versioned migration with prior v1 documents loading the original RK4 default. Runtime remains the only mutable physics owner.
