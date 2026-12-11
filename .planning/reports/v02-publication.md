# V1-GATE-02 publication report

Owner: Agent00, 2026-12-11. **Completed.**

Published [Physica 0.2.0 classical mechanics preview](https://github.com/scr1pt-k1dd/Physica/releases/tag/v0.2.0) as an unsigned
prerelease, not a draft. Annotated tag `v0.2.0` peels to
`a1c73ebb1c7b8ef435547137743636014dd1ecc3` on `integrate/v1-road`.
The source and tag were pushed atomically without history rewriting. User's
original autonomous-release instruction authorizes this publication.

All 185 workspace tests, formatting, all-target Clippy and optimized ARM64 build
pass. Scoped independent scientific reviews and the actual native workflows are
recorded in `v02-integration.md` and `v02-review-followup.md`. Before upload the
archive was extracted into a fresh temporary directory: executable permissions,
AArch64 ELF identity, linked-library resolution, binary hash, exact source commit,
all 72 included source documents/examples/reports and 304 dependency notice records
passed. Example JSON and bundled font notices were checked. Requires glibc 2.43
or newer and the documented graphics/desktop libraries; no other native GUI
platform or universal-Linux compatibility is claimed.

Both uploaded assets were downloaded to a new directory and compared byte for
byte with local files and GitHub SHA-256 metadata:

- Archive: `784bea41730baeb5553ce5a523bbc08e6a5de2f2a0e68fad7e99ae8d57520f95` (13827971 bytes).
- Binary inside archive: `0784ebc61ca3a99f0a1f12fd2c4b5da8db84595d0397d70a9b2368b1c642c977`.
- SHA256SUMS: `9e4b57b76e0171620a0ac3030886142c855b5e7ac501ad07800e242dc910aaab`.

Local package: `dist/v0.2.0-final/`; download copy: `dist/v0.2.0-downloaded/`.
[Hosted CI](https://github.com/scr1pt-k1dd/Physica/actions/runs/48850575278)
was queued at publication; no result from that run is claimed here. The package
contains the exact tagged source documentation; this later publication report
records the post-download result and is deliberately outside its archive.

Milestone 0.2 is complete in its documented scope. The universal scene editor,
remaining experiment areas, ten labs and other stable-v1 criteria remain open.
Next: approve and integrate the retained 0.3 scene-authoring core and schema-3
persistence before dedicated scene dynamics/editor activation.
