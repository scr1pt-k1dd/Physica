# Active continuation — 2026-12-11

Owner: Agent00 integration (`integrate/v1-road`). Preserve existing source and separate numerics/mechanics worktrees. User authorized autonomous subagents, commits, pushes and milestone prereleases in the original session. Cargo builds remain exclusive, `-j 2`.

1. Verify the existing codex-auto session-fork/recovery implementation against the saved simulation and native-fork checks; report the exact continuation command. Source already present; avoid replacing it.
2. Close V1 0.2: reconcile reviewed-source identities, record the completed native acceptance, run final workspace formatting/tests/Clippy and optimized build using the retained shared target cache. Update task/inventory/state/reports; commit the accepted implementation.
3. Package the committed 0.2 source with the tested ARM64 executable; extract and verify contents/checksums, publish annotated tag and prerelease, download both assets and compare hashes. Update publication evidence and push it.
4. Immediately continue V1 0.3: decide the two retained scene-domain proposals as integration owner, review the isolated 67c41af domain implementation, then integrate typed scene authoring/persistence before dynamics/editor work. Keep independent science review and explicit task ownership.

Steps 1–3 complete: codex-auto checked; 0.2 accepted, published and downloaded assets verified. Core authoring domain integrated as eff47b2. Schema-3, physics, stepper, runtime and editor changes are preserved locally with scoped independent document/physics reviews.

## Current 0.3 acceptance plan

1. Native acceptance COMPLETE: editor creation/drag/undo/multiselect/measurements,
   SI inspector, save/reopen, worker activation/run/pause and full CSV, with
   independent analytical exported-data verification. Optimized impact/impulse
   and malformed/cancelled open smoke COMPLETE.
2. Final independent reviews and targeted/debug/optimized workspace tests COMPLETE:
   232 tests, formatting, Clippy and optimized executable build. Core/persistence
   and physics/runtime integrated as c19f903 and 2fd9450; UI/docs/version ready.
3. **Current next action:** commit UI/docs/version, package exact 0.3.0 commit,
   verify extraction/checksums, publish the authorized 0.3 prerelease, download
   assets and compare local/remote digests. Record publication and push evidence.
4. After V1-GATE-03 closes, begin the approved 0.4 rotation/space decomposition
   and contracts with isolated source owners and independent science review.

Full v1 remains governed by docs/V1_RELEASE_CRITERIA.md. Scene milestone
acceptance does not establish later experiments, labs, 3D or other-platform
native execution. Accepted inventory is 10 distinct models and zero labs.
