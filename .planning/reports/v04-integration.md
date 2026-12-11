# Milestone 0.4 integration

Owner: Agent00, integrate/v1-road, 2026-12-11. Dependencies: approved
contracts/spatial-models.md. Paths: root frames/classical exports, project CSV,
catalogue/scientific/spatial UI, workflow tests, examples and release/planning
files. Rotation/gravity remain unchanged reviewed owner blobs, integrated as
873e15f/2e2bd31; ten-second refinement integrated as 6c1e447. Independent science
and final source audit are by a separate reviewer; see v04-scientific-review.md
and the independent Python/Decimal fixtures. All old worktrees are preserved.

## Executed checks

- Eight independent scientific production regressions pass; independent Python
  checker passes eleven fixture groups. Separate 40-digit Decimal heavy-top
  reference quantifies its own step refinement.
- Final debug workspace: 268 tests pass. Optimized 0.4.0 workspace: 268 pass.
  Formatting, whitespace and all-target Clippy pass, as does optimized UI build.
- Complete worker recordings for all new models, applicable/incompatible methods,
  edited parameters, exact project save/reopen and compact CSV pass. The workflow
  now starts from all ten actual examples/spatial projects; optimized test passes.
- Shared target cache initially reused a stale isolated classical artifact;
  removing that package's build cache and rebuilding resolved the export mismatch.
  No source or assertion was changed for it; subsequent workspace gates pass.

## Closed review findings

Full planetary-rate domain bound fixes equatorial Foucault admission. Quaternion
geometry/torque normalization is explicit and stepping remains unprojected.
Three-body 2D vectors now use the correct third-body channels; depth ties pick
the near body. CSV accepts complete bounded samples, validates SI unit dimensions
and bounds component tolerances at 4096 before solver JSON allocation. Compact
CSV explicitly declares first-row metadata inheritance, preserving all samples
and the 256 MiB limit. Legacy repeated-metadata API remains available. Heavy-top
output .002 s ×5000 retains the full ten-second horizon within 64 MiB; independent
reference/refinement supports only the declared finite-time budgets.

## Native acceptance completed

Optimized v0.4.0 on Arch Linux ARM64/Hyprland, 1488 logical pixels. Heavy top ran
all 5000 steps to 10 s; orbit, right-pan and zoom change display only. System save
and full CSV export succeeded, reopening returned to initial authored state.
Independent CSV audit: 5001 samples ×44 channels =220044 rows, exact integer-grid
time, finite canonical SI, simulated provenance and first-row metadata matching
saved project. Maximum endpoint position component error 1.4524011202e-7 m,
body-rate error 1.0337640245e-6 rad/s, norm drift 2.6907817086e-9. See
v04-native-heavy-audit.json for hashes and full scope. Raw CSV remains /tmp;
small authored examples and captures are retained under evidence/v04.

All ten models passed native run/pause and observed plots, with 2D and perspective
captures for each applicable model. Final gravity/frame batches were repeated
with explicit window focus after unusable earlier captures; only release-*
captures establish final acceptance. Kepler G is displayed as nonzero scientific
notation after the reviewed formatting fix. Body selection, Fit 3D and camera
navigation passed. Edited Kepler mass m1=1.09e11 kg was applied, run, saved and
reopened through system dialogs; resaving is byte-identical to the pre-open file.
Both hashes: dc106f878f7bb74bcee5891052e8b7949e0dd73b4db7c25b9874cc53c57feef2.
Small native authored files and release captures are retained in evidence/v04;
acceptance.json records exact identities. Earlier heavy-top-*/pre-fix captures
are historical development evidence only. All 35 freeze-review hashes match.

Accepted inventory is 19 distinct experiments, zero labs. Nine new identities
are accepted. The delivered scattering experiment remains review-only for
counting, since its inverse-square ODE overlaps the Kepler model. Native/science
acceptance of that shipped model remains valid. v0.3.0 stays immutable at 25bddfe.
Final UI/version integration and package publication are the remaining 0.4 gate.

Model/frame integration committed as e8b907a; post-integration classical tests
pass and source is pushed. Compact CSV/SI parser integration now joins that
reviewed boundary; both CSV policies and the 4096/4097 tolerance limit pass.
