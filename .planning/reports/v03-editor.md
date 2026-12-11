# V1-EDITOR-03 authoring editor implementation

Owner: `/root/editor`. Worktree: `Physica-editor`, branch `task/v03-editor`.
Delegated paths: `crates/physica-ui/src/editor.rs` and this report only.
Dependencies: approved `scene-authoring.md`, core Scene2d domain, egui 0.38.
Root owns application/document/runtime integration. This report does not claim
that authoring alone completes the sandbox milestone.

## Delivered behavior

`SceneEditor::default()` provides the documented simulated spring example.
`draft()` returns canonical initial conditions for root's persistence/activation
flow; `replace_scene()` validates transactionally, clears history and selection,
and fits the document. `ui(&mut egui::Ui)` draws controls, object list, batched
SI inspector and the authored canvas; `status()` and `selected_ids()` support
host presentation. Undo/redo are public semantic actions.

Creation covers material points, uniform disks, spring/rod/thread/hinge links
and constant forces. Select two bodies for a body/body link, or one for a world
anchor; every endpoint/force target can be edited by stable ID in the inspector.
World/body anchors retain explicit metre values, and disk-local coordinates
rotate only for drawing. Points have no hidden physical collision radius.
Applying property fields validates the entire candidate before replacing the
accepted draft; rejected fields remain available for correction/revert. Mass,
radius, initial velocity, angular values, contact coefficients and gravity have
SI labels. The editor never advances physical state or modifies a snapshot.

Object-list and canvas selection support Shift/Ctrl multiselection. Canvas drag
translates selected authored body positions as one undo record, rather than
one record per frame. Escape restores the pre-drag draft. Delete removes selected
bodies and their incident links/forces in one transaction; undo restores every
reference. History is bounded to 100 edits. IDs use a checked monotonic watermark
shared across all entity kinds; undo/delete/reopen cannot reuse allocated IDs,
and exhausting u64 returns a contextual error without changing the scene.

Fit/pan/zoom use finite f64 world coordinates with checked f32 projection.
Disk glyphs have a documented three-point visibility minimum; authored radius
is authoritative. Ruler (two selected bodies), protractor (three selected bodies,
second in the object-list order is vertex) and pointer probe label initial
geometry in metres/radians. Angle calculation normalizes vectors to avoid
product overflow/underflow. These are authored measurements, not simulated
runtime observations or numerical differentiation of snapshots.

Wide frames place a scrollable inspector beside the canvas; compact frames
place it in a bounded collapsible section above the canvas. Wrapping controls
retain access to entity creation and inspector actions.

## Verification and integration status

Seven targeted tests exercise compound references/deletion/undo/redo, monotonic
ID allocation and u64 exhaustion, transactional invalid property edits/reopen,
whole-selection drag/cancel, all four links/force creation, narrow/wide egui
frames, huge finite geometry and stable tiny/huge SI angle measurements.

Executed with root-granted exclusive Cargo ownership and shared target cache,
`-j 2`:

- `cargo test -p physica-ui --locked -j 2 editor::tests`: PASS, seven tests.
- `cargo clippy -p physica-ui --all-targets --locked -j 2 -- -D warnings`: PASS.
- `rustfmt --edition 2024` on editor source and `git diff --check`: PASS.

The isolated host temporarily registered the module with a dead-code allowance
because application wiring is root-owned; that main-file change was removed,
and the delivered editor module has no blanket lint allowance. Initial egui
fixture disposal was fixed to explicitly discard unapplied texture deltas;
assertions remain strict. Application wiring, native input/render acceptance,
independent scientific/measurement review and full workspace integration remain
root-owned. Cargo slot is released.

No external dependency, shared contract, manifest or runtime path was changed.
