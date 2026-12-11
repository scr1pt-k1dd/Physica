# Active continuation — 2026-12-11

Owner: Agent00 integration (`integrate/v1-road`). Preserve existing source and separate numerics/mechanics worktrees. User authorized autonomous subagents, commits, pushes and milestone prereleases in the original session. Cargo builds remain exclusive, `-j 2`.

1. Verify the existing codex-auto session-fork/recovery implementation against the saved simulation and native-fork checks; report the exact continuation command. Source already present; avoid replacing it.
2. Close V1 0.2: reconcile reviewed-source identities, record the completed native acceptance, run final workspace formatting/tests/Clippy and optimized build using the retained shared target cache. Update task/inventory/state/reports; commit the accepted implementation.
3. Package the committed 0.2 source with the tested ARM64 executable; extract and verify contents/checksums, publish annotated tag and prerelease, download both assets and compare hashes. Update publication evidence and push it.
4. Immediately continue V1 0.3: decide the two retained scene-domain proposals as integration owner, review the isolated 67c41af domain implementation, then integrate typed scene authoring/persistence before dynamics/editor work. Keep independent science review and explicit task ownership.

Steps 1–3 complete: codex-auto checked; 0.2 accepted, published and downloaded assets verified. Core authoring domain integrated as eff47b2. Schema-3, physics, stepper, runtime and editor changes are preserved locally with scoped independent document/physics reviews.

## Current 0.3 acceptance plan

1. **In progress / next action:** resume native editor acceptance on the retained debug binary: create/select/drag, undo/redo, save/reopen through system dialogs, activate/run/pause, inspect observations and export full CSV. Retain screenshots and parse exported data independently. Do not repeat completed 0.2 publication or source implementation.
2. Reconcile final source against existing independent reviews; fix concrete defects and review any changed scientific behavior. Run formatting, required targeted checks, workspace tests and Clippy serially (`-j 2`), then optimized tests/build/native smoke.
3. Update STATE/tasks/inventory/NIGHTLY_REPORT and a 0.3 integration report; integrate accepted source in small commits. Prepare version 0.3.0 and package the exact committed source with the tested Linux ARM64 binary.
4. Verify archive/extraction, publish the authorized 0.3 prerelease, download/compare assets, record publication, then proceed to the next ready v1 task.

Full v1 remains governed by docs/V1_RELEASE_CRITERIA.md. Scene milestone acceptance does not establish later experiments, labs, 3D or other-platform native execution.
