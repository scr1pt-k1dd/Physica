//! Planar initial-condition authoring; no simulation state is calculated here.
//!
//! All model fields remain canonical SI values. Geometry below only projects
//! authored positions/local anchors to the screen or measures their distances.
//! Runtime activation must separately check physical constraints and scale limits.
//! Authored rulers use Euclidean distance in metres; the protractor uses the
//! absolute atan2(cross, dot) angle in radians after normalizing both vectors.
//! These measurements describe initial geometry, not evolved simulation data.
//! Very small disk glyphs retain a 3-point visibility floor; numerical radius
//! remains in the SI inspector and is never inferred from the displayed glyph.

use std::collections::{BTreeSet, VecDeque};

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use physica_core::{
    Anchor2d, AppliedForce2d, Body2d, BodyKind2d, BodyMotion2d, EntityId, Link2d, LinkKind2d,
    PhysicsError, Result, Scene2d,
};

const HISTORY_LIMIT: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq)]
enum NewLink {
    Spring,
    Rod,
    Thread,
    Hinge,
}

impl NewLink {
    fn label(self) -> &'static str {
        match self {
            Self::Spring => "Spring",
            Self::Rod => "Rod",
            Self::Thread => "Thread",
            Self::Hinge => "Hinge",
        }
    }
}

#[derive(Clone)]
enum Drag {
    Bodies {
        before: Scene2d,
        pointer: Pos2,
        selected: BTreeSet<EntityId>,
    },
    Camera {
        center: [f64; 2],
        pointer: Pos2,
    },
}

/// Bounded scene draft, selection, compound edit history and presentation state.
///
/// Use [`Self::draft`] for authoring persistence. This editor never changes a
/// runtime snapshot or implicitly activates edited initial conditions.
pub struct SceneEditor {
    scene: Scene2d,
    properties: Scene2d,
    selected: BTreeSet<EntityId>,
    next_id: Option<u64>,
    undo: VecDeque<Scene2d>,
    redo: Vec<Scene2d>,
    drag: Option<Drag>,
    center_m: [f64; 2],
    points_per_m: f64,
    fit: bool,
    new_link: NewLink,
    status: String,
    error: bool,
}

impl Default for SceneEditor {
    fn default() -> Self {
        let scene = Scene2d::demo();
        Self {
            properties: scene.clone(),
            next_id: next_identity(&scene),
            scene,
            selected: BTreeSet::new(),
            undo: VecDeque::new(),
            redo: Vec::new(),
            drag: None,
            center_m: [0.0, 0.0],
            points_per_m: 100.0,
            fit: true,
            new_link: NewLink::Spring,
            status: "Edit initial conditions; activate the scene separately to simulate.".into(),
            error: false,
        }
    }
}

impl SceneEditor {
    /// Current structurally valid authored initial conditions, in canonical SI.
    pub fn draft(&self) -> &Scene2d {
        &self.scene
    }

    /// Stable identities currently selected in the object list or scene.
    pub fn selected_ids(&self) -> &BTreeSet<EntityId> {
        &self.selected
    }

    /// Last user-facing action or recoverable validation failure.
    pub fn status(&self) -> &str {
        &self.status
    }

    /// Replace an opened document transactionally and clear its edit history.
    /// Identity allocation never reuses a previously allocated ID in this editor.
    pub fn replace_scene(&mut self, scene: Scene2d) -> Result<()> {
        scene.validate()?;
        self.advance_identity_watermark(&scene);
        self.scene = scene;
        self.properties = self.scene.clone();
        self.selected.clear();
        self.undo.clear();
        self.redo.clear();
        self.drag = None;
        self.fit = true;
        self.message("Opened authored scene. Initial conditions are not a runtime checkpoint.");
        Ok(())
    }

    /// Undo one complete edit, including all dependent entities in a deletion.
    pub fn undo(&mut self) -> bool {
        self.finish_drag();
        let Some(previous) = self.undo.pop_back() else {
            return false;
        };
        self.redo.push(std::mem::replace(&mut self.scene, previous));
        self.after_edit();
        self.message("Undid scene edit.");
        true
    }

    /// Reapply the last undone complete edit.
    pub fn redo(&mut self) -> bool {
        self.finish_drag();
        let Some(next) = self.redo.pop() else {
            return false;
        };
        let previous = std::mem::replace(&mut self.scene, next);
        self.push_undo(previous);
        self.after_edit();
        self.message("Redid scene edit.");
        true
    }

    /// Create a point or uniform disk at the authored camera centre.
    pub fn add_body(&mut self, disk: bool) -> Result<EntityId> {
        let id = self.allocate_id()?;
        let mut candidate = self.scene.clone();
        candidate.bodies.push(Body2d {
            id,
            label: format!("{} {}", if disk { "Disk" } else { "Point" }, id.0),
            kind: if disk {
                BodyKind2d::UniformDisk { radius_m: 0.2 }
            } else {
                BodyKind2d::PointMass
            },
            motion: BodyMotion2d::Dynamic,
            mass_kg: 1.0,
            position_m: self.center_m,
            velocity_m_s: [0.0, 0.0],
            angle_rad: 0.0,
            angular_velocity_rad_s: 0.0,
        });
        self.commit(candidate, "Created body.")?;
        self.selected = BTreeSet::from([id]);
        Ok(id)
    }

    /// Delete selected entities and incident links/forces as one undoable edit.
    pub fn delete_selected(&mut self) -> Result<()> {
        let selected = self.selected.clone();
        let deleted_bodies: BTreeSet<_> = self
            .scene
            .bodies
            .iter()
            .filter(|body| selected.contains(&body.id))
            .map(|body| body.id)
            .collect();
        let mut candidate = self.scene.clone();
        candidate.bodies.retain(|body| !selected.contains(&body.id));
        candidate.links.retain(|link| {
            !selected.contains(&link.id)
                && !anchor_references(&link.a, &deleted_bodies)
                && !anchor_references(&link.b, &deleted_bodies)
        });
        candidate.forces.retain(|force| {
            !selected.contains(&force.id) && !deleted_bodies.contains(&force.target)
        });
        self.commit(
            candidate,
            "Deleted selection and its incident links/forces.",
        )?;
        self.selected.clear();
        Ok(())
    }

    /// Draw controls, SI property inspector, object selection and authored canvas.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.heading("Scene editor");
            ui.weak("Initial conditions · SI · simulated");
            if ui
                .add_enabled(!self.undo.is_empty(), egui::Button::new("Undo"))
                .clicked()
            {
                self.undo();
            }
            if ui
                .add_enabled(!self.redo.is_empty(), egui::Button::new("Redo"))
                .clicked()
            {
                self.redo();
            }
            if ui.button("Fit").clicked() {
                self.fit = true;
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button("+ Point").clicked() {
                let result = self.add_body(false);
                self.feedback(result);
            }
            if ui.button("+ Disk").clicked() {
                let result = self.add_body(true);
                self.feedback(result);
            }
            egui::ComboBox::from_id_salt("scene-new-link-kind")
                .selected_text(self.new_link.label())
                .show_ui(ui, |ui| {
                    for kind in [
                        NewLink::Spring,
                        NewLink::Rod,
                        NewLink::Thread,
                        NewLink::Hinge,
                    ] {
                        ui.selectable_value(&mut self.new_link, kind, kind.label());
                    }
                });
            if ui
                .button("+ Link")
                .on_hover_text("Select two bodies, or one body for a world anchor")
                .clicked()
            {
                let result = self.add_link();
                self.feedback(result);
            }
            if ui
                .button("+ Force")
                .on_hover_text("Select exactly one body")
                .clicked()
            {
                let result = self.add_force();
                self.feedback(result);
            }
            if ui
                .add_enabled(!self.selected.is_empty(), egui::Button::new("Delete"))
                .clicked()
            {
                let result = self.delete_selected();
                self.feedback(result);
            }
        });
        if self.error {
            ui.colored_label(ui.visuals().error_fg_color, &self.status);
        } else {
            ui.weak(&self.status);
        }
        ui.weak("Select: click · multiple: Shift/Ctrl-click · drag bodies · drag empty space to pan · scroll to zoom");
        if ui.available_width() >= 850.0 {
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(260.0, ui.available_height()),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("scene-inspector-scroll")
                            .show(ui, |ui| {
                                self.object_list(ui);
                                self.inspector(ui);
                            });
                    },
                );
                self.canvas(ui);
            });
        } else {
            egui::CollapsingHeader::new("Objects and SI properties")
                .default_open(false)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(300.0)
                        .id_salt("scene-inspector-small")
                        .show(ui, |ui| {
                            self.object_list(ui);
                            self.inspector(ui);
                        });
                });
            self.canvas(ui);
        }
    }

    fn object_list(&mut self, ui: &mut egui::Ui) {
        ui.strong(format!("Objects ({}/16 bodies)", self.scene.bodies.len()));
        let entries: Vec<_> = self
            .scene
            .bodies
            .iter()
            .map(|body| (body.id, format!("{} · #{}", body.label, body.id.0)))
            .chain(
                self.scene
                    .links
                    .iter()
                    .map(|link| (link.id, format!("{} · #{}", link.label, link.id.0))),
            )
            .chain(
                self.scene
                    .forces
                    .iter()
                    .map(|force| (force.id, format!("{} · #{}", force.label, force.id.0))),
            )
            .collect();
        for (id, label) in entries {
            if ui
                .selectable_label(self.selected.contains(&id), label)
                .clicked()
            {
                let multiple = ui.input(|input| {
                    input.modifiers.shift || input.modifiers.command || input.modifiers.ctrl
                });
                self.select(id, multiple);
            }
        }
        if entries_empty(&self.scene) {
            ui.weak("Add a point or disk to begin.");
        }
        ui.separator();
    }

    fn inspector(&mut self, ui: &mut egui::Ui) {
        ui.strong("SI properties");
        ui.weak("Changes apply together with Apply properties.");
        if self.selected.len() == 1 {
            let id = self.selected.iter().next().copied();
            if let Some(body) = self
                .properties
                .bodies
                .iter_mut()
                .find(|body| Some(body.id) == id)
            {
                ui.text_edit_singleline(&mut body.label);
                ui.label(format!("Stable ID {}", body.id.0));
                let mut fixed = body.motion == BodyMotion2d::Fixed;
                if ui.checkbox(&mut fixed, "Fixed body").changed() {
                    body.motion = if fixed {
                        BodyMotion2d::Fixed
                    } else {
                        BodyMotion2d::Dynamic
                    };
                    if fixed {
                        body.velocity_m_s = [0.0, 0.0];
                        body.angular_velocity_rad_s = 0.0;
                    }
                }
                scalar(ui, "Mass (kg)", &mut body.mass_kg);
                vector(ui, "Position (m)", &mut body.position_m);
                if !fixed {
                    vector(ui, "Velocity (m/s)", &mut body.velocity_m_s);
                }
                if let BodyKind2d::UniformDisk { radius_m } = &mut body.kind {
                    scalar(ui, "Radius (m)", radius_m);
                    scalar(ui, "Angle (rad)", &mut body.angle_rad);
                    if !fixed {
                        scalar(
                            ui,
                            "Angular velocity (rad/s)",
                            &mut body.angular_velocity_rad_s,
                        );
                    }
                }
            } else if let Some(link) = self
                .properties
                .links
                .iter_mut()
                .find(|link| Some(link.id) == id)
            {
                ui.text_edit_singleline(&mut link.label);
                anchor_fields(ui, "Anchor A", &mut link.a);
                anchor_fields(ui, "Anchor B", &mut link.b);
                match &mut link.kind {
                    LinkKind2d::Spring {
                        rest_length_m,
                        stiffness_n_m,
                        damping_n_s_m,
                    } => {
                        scalar(ui, "Rest length (m)", rest_length_m);
                        scalar(ui, "Stiffness (N/m)", stiffness_n_m);
                        scalar(ui, "Damping (N·s/m)", damping_n_s_m);
                    }
                    LinkKind2d::Rod { length_m } => scalar(ui, "Length (m)", length_m),
                    LinkKind2d::Thread { maximum_length_m } => {
                        scalar(ui, "Maximum length (m)", maximum_length_m)
                    }
                    LinkKind2d::Hinge => {
                        ui.weak("Coincident anchors, free relative rotation.");
                    }
                }
            } else if let Some(force) = self
                .properties
                .forces
                .iter_mut()
                .find(|force| Some(force.id) == id)
            {
                ui.text_edit_singleline(&mut force.label);
                ui.horizontal(|ui| {
                    ui.label("Target body ID");
                    ui.add(egui::DragValue::new(&mut force.target.0));
                });
                vector(ui, "World force (N)", &mut force.force_n);
                vector(
                    ui,
                    "Local application (m)",
                    &mut force.local_application_point_m,
                );
            }
        } else {
            ui.weak(if self.selected.is_empty() {
                "Select an object to inspect it."
            } else {
                "Multiple objects selected. Drag to translate them together."
            });
        }
        ui.separator();
        vector(ui, "Gravity (m/s²)", &mut self.properties.gravity_m_s2);
        ui.checkbox(
            &mut self.properties.contact.enabled,
            "Disk contacts enabled",
        );
        scalar(
            ui,
            "Restitution (1)",
            &mut self.properties.contact.restitution,
        );
        scalar(ui, "Friction (1)", &mut self.properties.contact.friction);
        ui.horizontal_wrapped(|ui| {
            if ui.button("Apply properties").clicked() {
                let result = self.commit(self.properties.clone(), "Applied properties.");
                self.feedback(result);
            }
            if ui.button("Revert fields").clicked() {
                self.properties = self.scene.clone();
                self.message("Reverted uncommitted property fields.");
            }
        });
    }

    fn add_link(&mut self) -> Result<()> {
        let bodies: Vec<_> = self
            .scene
            .bodies
            .iter()
            .filter(|body| self.selected.contains(&body.id))
            .collect();
        if bodies.is_empty() || bodies.len() > 2 {
            return Err(editor_error(
                "select one body for a world anchor or two bodies for a link",
            ));
        }
        let first = bodies[0];
        let (a, b, distance) = if bodies.len() == 2 {
            let second = bodies[1];
            (
                Anchor2d::Body {
                    body: first.id,
                    local_position_m: [0.0, 0.0],
                },
                Anchor2d::Body {
                    body: second.id,
                    local_position_m: [0.0, 0.0],
                },
                (first.position_m[0] - second.position_m[0])
                    .hypot(first.position_m[1] - second.position_m[1]),
            )
        } else {
            let position_m = if self.new_link == NewLink::Hinge {
                first.position_m
            } else {
                [first.position_m[0], first.position_m[1] + 1.0]
            };
            (
                Anchor2d::World { position_m },
                Anchor2d::Body {
                    body: first.id,
                    local_position_m: [0.0, 0.0],
                },
                1.0,
            )
        };
        if !distance.is_finite() {
            return Err(editor_error(
                "selected body separation is not representable in metres",
            ));
        }
        let distance = if distance > 0.0 { distance } else { 1.0 };
        let kind = match self.new_link {
            NewLink::Spring => LinkKind2d::Spring {
                rest_length_m: distance,
                stiffness_n_m: 20.0,
                damping_n_s_m: 0.0,
            },
            NewLink::Rod => LinkKind2d::Rod { length_m: distance },
            NewLink::Thread => LinkKind2d::Thread {
                maximum_length_m: distance,
            },
            NewLink::Hinge => LinkKind2d::Hinge,
        };
        let id = self.allocate_id()?;
        let mut candidate = self.scene.clone();
        candidate.links.push(Link2d {
            id,
            label: format!("{} {}", self.new_link.label(), id.0),
            a,
            b,
            kind,
        });
        self.commit(
            candidate,
            "Created link. Inspect its anchors before activation.",
        )?;
        self.selected = BTreeSet::from([id]);
        Ok(())
    }

    fn add_force(&mut self) -> Result<()> {
        let targets: Vec<_> = self
            .scene
            .bodies
            .iter()
            .filter(|body| self.selected.contains(&body.id))
            .map(|body| body.id)
            .collect();
        if targets.len() != 1 {
            return Err(editor_error("select exactly one body for an applied force"));
        }
        let id = self.allocate_id()?;
        let mut candidate = self.scene.clone();
        candidate.forces.push(AppliedForce2d {
            id,
            label: format!("Force {}", id.0),
            target: targets[0],
            local_application_point_m: [0.0, 0.0],
            force_n: [1.0, 0.0],
        });
        self.commit(candidate, "Created constant world force.")?;
        self.selected = BTreeSet::from([id]);
        Ok(())
    }

    fn canvas(&mut self, ui: &mut egui::Ui) {
        let size = egui::vec2(
            ui.available_width().max(1.0),
            ui.available_height().max(120.0),
        );
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        if self.fit {
            self.fit_camera(rect);
        }
        if response.hovered() {
            let zoom = f64::from(ui.input(|input| input.zoom_delta()));
            let scroll = f64::from(ui.input(|input| input.smooth_scroll_delta.y));
            let factor = if zoom != 1.0 {
                zoom
            } else {
                (scroll * 0.002).exp()
            };
            let scale = self.points_per_m * factor;
            if scale.is_finite() && scale > 1e-250 && factor != 1.0 {
                self.points_per_m = scale.min(2000.0);
                self.fit = false;
            }
        }
        let multiple = ui.input(|input| {
            input.modifiers.shift || input.modifiers.ctrl || input.modifiers.command
        });
        if response.clicked()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            if let Some(id) = self.hit_body(rect, pointer) {
                self.select(id, multiple);
            } else if !multiple {
                self.selected.clear();
            }
        }
        if response.drag_started()
            && let Some(pointer) = ui.input(|input| input.pointer.press_origin())
        {
            self.begin_drag(rect, pointer, multiple);
        }
        if response.dragged()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            self.continue_drag(pointer);
        }
        if response.drag_stopped() {
            self.finish_drag();
        }
        if ui.input(|input| input.key_pressed(egui::Key::Escape)) && self.drag.is_some() {
            self.cancel_drag();
        }
        let painter = ui.painter_at(rect);
        let accent = ui.visuals().selection.stroke.color;
        let muted = ui.visuals().weak_text_color();
        painter.rect_filled(rect, 2.0, ui.visuals().extreme_bg_color);
        if let (Some(x), Some(y)) = (
            self.screen(rect, [self.center_m[0], 0.0]),
            self.screen(rect, [0.0, self.center_m[1]]),
        ) {
            painter.line_segment(
                [Pos2::new(rect.left(), x.y), Pos2::new(rect.right(), x.y)],
                Stroke::new(1.0, muted.gamma_multiply(0.25)),
            );
            painter.line_segment(
                [Pos2::new(y.x, rect.top()), Pos2::new(y.x, rect.bottom())],
                Stroke::new(1.0, muted.gamma_multiply(0.25)),
            );
        }
        for link in &self.scene.links {
            let Some(a) =
                anchor_position(&self.scene, &link.a).and_then(|point| self.screen(rect, point))
            else {
                continue;
            };
            let Some(b) =
                anchor_position(&self.scene, &link.b).and_then(|point| self.screen(rect, point))
            else {
                continue;
            };
            let color = if self.selected.contains(&link.id) {
                accent
            } else {
                muted
            };
            painter.line_segment([a, b], Stroke::new(2.0, color));
            painter.circle_filled(a, 3.0, color);
            painter.circle_filled(b, 3.0, color);
            painter.text(
                a.lerp(b, 0.5),
                Align2::CENTER_BOTTOM,
                format!("#{}", link.id.0),
                FontId::monospace(11.0),
                color,
            );
        }
        for body in &self.scene.bodies {
            let Some(point) = self.screen(rect, body.position_m) else {
                continue;
            };
            let radius = self.radius_points(body);
            let color = if self.selected.contains(&body.id) {
                accent
            } else {
                Color32::from_rgb(180, 192, 204)
            };
            painter.circle_filled(point, radius, color.gamma_multiply(0.18));
            painter.circle_stroke(point, radius, Stroke::new(2.0, color));
            if matches!(body.kind, BodyKind2d::UniformDisk { .. }) {
                let direction =
                    Vec2::new(body.angle_rad.cos() as f32, -body.angle_rad.sin() as f32);
                painter.line_segment([point, point + direction * radius], Stroke::new(1.0, color));
            }
            if body.motion == BodyMotion2d::Fixed {
                painter.line_segment(
                    [point - Vec2::splat(4.0), point + Vec2::splat(4.0)],
                    Stroke::new(2.0, color),
                );
                painter.line_segment(
                    [point + egui::vec2(-4.0, 4.0), point + egui::vec2(4.0, -4.0)],
                    Stroke::new(2.0, color),
                );
            }
            painter.text(
                point + egui::vec2(radius + 5.0, -radius),
                Align2::LEFT_BOTTOM,
                format!("{} #{}", body.label, body.id.0),
                FontId::proportional(12.0),
                color,
            );
        }
        for force in &self.scene.forces {
            let anchor = Anchor2d::Body {
                body: force.target,
                local_position_m: force.local_application_point_m,
            };
            let Some(point) =
                anchor_position(&self.scene, &anchor).and_then(|point| self.screen(rect, point))
            else {
                continue;
            };
            let magnitude = force.force_n[0].hypot(force.force_n[1]);
            if magnitude.is_finite() && magnitude > 0.0 {
                let direction = egui::vec2(
                    (force.force_n[0] / magnitude) as f32,
                    -(force.force_n[1] / magnitude) as f32,
                );
                painter.arrow(
                    point,
                    direction * 38.0,
                    Stroke::new(2.0, Color32::from_rgb(242, 185, 91)),
                );
                painter.text(
                    point + direction * 44.0,
                    Align2::LEFT_CENTER,
                    format!("{magnitude:.3} N #{}", force.id.0),
                    FontId::monospace(11.0),
                    muted,
                );
            }
        }
        let mut annotation = format!("+x → · +y ↑ · {:.3} points/m", self.points_per_m);
        if let Some(pointer) = response.hover_pos() {
            let p = self.world(rect, pointer);
            if p.iter().all(|value| value.is_finite()) {
                annotation.push_str(&format!(" · probe ({:.4}, {:.4}) m", p[0], p[1]));
            }
        }
        if let Some(measurement) = self.measurement() {
            annotation.push_str(&format!("\n{measurement}"));
        }
        painter.text(
            rect.left_bottom() + egui::vec2(10.0, -10.0),
            Align2::LEFT_BOTTOM,
            annotation,
            FontId::monospace(11.0),
            muted,
        );
    }

    fn select(&mut self, id: EntityId, multiple: bool) {
        if multiple {
            if !self.selected.remove(&id) {
                self.selected.insert(id);
            }
        } else {
            self.selected = BTreeSet::from([id]);
        }
        self.properties = self.scene.clone();
    }

    fn begin_drag(&mut self, rect: Rect, pointer: Pos2, multiple: bool) {
        self.fit = false;
        if let Some(id) = self.hit_body(rect, pointer) {
            if !self.selected.contains(&id) {
                self.select(id, multiple);
            }
            self.drag = Some(Drag::Bodies {
                before: self.scene.clone(),
                pointer,
                selected: self.selected.clone(),
            });
        } else {
            self.drag = Some(Drag::Camera {
                center: self.center_m,
                pointer,
            });
        }
    }

    fn continue_drag(&mut self, pointer: Pos2) {
        let Some(drag) = self.drag.as_ref() else {
            return;
        };
        match drag {
            Drag::Camera {
                center,
                pointer: start,
            } => {
                let delta = pointer - *start;
                let candidate = [
                    center[0] - f64::from(delta.x) / self.points_per_m,
                    center[1] + f64::from(delta.y) / self.points_per_m,
                ];
                if candidate.iter().all(|value| value.is_finite()) {
                    self.center_m = candidate;
                }
            }
            Drag::Bodies {
                before,
                pointer: start,
                selected,
            } => {
                let delta = pointer - *start;
                let mut candidate = before.clone();
                for body in &mut candidate.bodies {
                    if selected.contains(&body.id) {
                        body.position_m[0] += f64::from(delta.x) / self.points_per_m;
                        body.position_m[1] -= f64::from(delta.y) / self.points_per_m;
                    }
                }
                match candidate.validate() {
                    Ok(()) => {
                        self.scene = candidate;
                        self.properties = self.scene.clone();
                    }
                    Err(error) => self.feedback::<()>(Err(error)),
                }
            }
        }
    }

    fn finish_drag(&mut self) {
        if let Some(Drag::Bodies { before, .. }) = self.drag.take()
            && before != self.scene
        {
            self.push_undo(before);
            self.redo.clear();
            self.message("Moved authored selection. Undo restores the whole drag.");
        }
    }

    fn cancel_drag(&mut self) {
        match self.drag.take() {
            Some(Drag::Bodies { before, .. }) => {
                self.scene = before;
                self.properties = self.scene.clone();
            }
            Some(Drag::Camera { center, .. }) => self.center_m = center,
            None => {}
        }
        self.message("Cancelled drag.");
    }

    fn measurement(&self) -> Option<String> {
        let points: Vec<_> = self
            .scene
            .bodies
            .iter()
            .filter(|body| self.selected.contains(&body.id))
            .map(|body| body.position_m)
            .collect();
        if points.len() == 2 {
            let distance = (points[0][0] - points[1][0]).hypot(points[0][1] - points[1][1]);
            return distance
                .is_finite()
                .then(|| format!("Authored ruler: {distance:.6} m"));
        }
        if points.len() == 3 {
            let a = [points[0][0] - points[1][0], points[0][1] - points[1][1]];
            let b = [points[2][0] - points[1][0], points[2][1] - points[1][1]];
            let na = a[0].hypot(a[1]);
            let nb = b[0].hypot(b[1]);
            if !na.is_finite() || !nb.is_finite() || na == 0.0 || nb == 0.0 {
                return None;
            }
            let a = [a[0] / na, a[1] / na];
            let b = [b[0] / nb, b[1] / nb];
            let angle = (a[0] * b[1] - a[1] * b[0])
                .atan2(a[0] * b[0] + a[1] * b[1])
                .abs();
            return angle
                .is_finite()
                .then(|| format!("Authored protractor: {angle:.6} rad (middle body is vertex)"));
        }
        None
    }

    fn fit_camera(&mut self, rect: Rect) {
        if self.scene.bodies.is_empty() {
            self.center_m = [0.0, 0.0];
            self.points_per_m = 100.0;
            self.fit = false;
            return;
        }
        let mut minimum = [f64::INFINITY; 2];
        let mut maximum = [f64::NEG_INFINITY; 2];
        for body in &self.scene.bodies {
            for axis in 0..2 {
                minimum[axis] = minimum[axis].min(body.position_m[axis]);
                maximum[axis] = maximum[axis].max(body.position_m[axis]);
            }
        }
        let center = [
            minimum[0] * 0.5 + maximum[0] * 0.5,
            minimum[1] * 0.5 + maximum[1] * 0.5,
        ];
        let mut radius: f64 = 1.0;
        for body in &self.scene.bodies {
            let glyph = match body.kind {
                BodyKind2d::PointMass => 0.0,
                BodyKind2d::UniformDisk { radius_m } => radius_m,
            };
            radius = radius
                .max((body.position_m[0] - center[0]).abs() + glyph)
                .max((body.position_m[1] - center[1]).abs() + glyph);
        }
        let scale = f64::from(rect.width().min(rect.height()).max(1.0)) * 0.35 / radius;
        if center.iter().all(|value| value.is_finite()) && scale.is_finite() && scale > 0.0 {
            self.center_m = center;
            self.points_per_m = scale.min(2000.0);
        }
    }

    fn screen(&self, rect: Rect, point: [f64; 2]) -> Option<Pos2> {
        let x = f64::from(rect.center().x) + (point[0] - self.center_m[0]) * self.points_per_m;
        let y = f64::from(rect.center().y) - (point[1] - self.center_m[1]) * self.points_per_m;
        (x.is_finite() && y.is_finite() && x.abs() <= 1e7 && y.abs() <= 1e7)
            .then(|| Pos2::new(x as f32, y as f32))
    }

    fn world(&self, rect: Rect, point: Pos2) -> [f64; 2] {
        [
            self.center_m[0] + f64::from(point.x - rect.center().x) / self.points_per_m,
            self.center_m[1] - f64::from(point.y - rect.center().y) / self.points_per_m,
        ]
    }

    fn radius_points(&self, body: &Body2d) -> f32 {
        match body.kind {
            BodyKind2d::PointMass => 7.0,
            BodyKind2d::UniformDisk { radius_m } => {
                (radius_m * self.points_per_m).clamp(3.0, 1e6) as f32
            }
        }
    }

    fn hit_body(&self, rect: Rect, point: Pos2) -> Option<EntityId> {
        self.scene
            .bodies
            .iter()
            .rev()
            .find(|body| {
                self.screen(rect, body.position_m).is_some_and(|center| {
                    center.distance(point) <= self.radius_points(body).max(10.0)
                })
            })
            .map(|body| body.id)
    }

    fn allocate_id(&mut self) -> Result<EntityId> {
        let value = self.next_id.ok_or_else(|| {
            editor_error(
                "entity ID space exhausted; restart the scene editor before creating more entities",
            )
        })?;
        self.next_id = value.checked_add(1);
        Ok(EntityId(value))
    }

    fn advance_identity_watermark(&mut self, scene: &Scene2d) {
        self.next_id = match (self.next_id, next_identity(scene)) {
            (Some(a), Some(b)) => Some(a.max(b)),
            _ => None,
        };
    }

    fn commit(&mut self, candidate: Scene2d, message: &str) -> Result<()> {
        candidate.validate()?;
        self.finish_drag();
        if candidate != self.scene {
            self.advance_identity_watermark(&candidate);
            let previous = std::mem::replace(&mut self.scene, candidate);
            self.push_undo(previous);
            self.redo.clear();
            self.after_edit();
        }
        self.message(message);
        Ok(())
    }

    fn after_edit(&mut self) {
        self.properties = self.scene.clone();
        let available: BTreeSet<_> = all_ids(&self.scene).collect();
        self.selected.retain(|id| available.contains(id));
        self.drag = None;
    }

    fn push_undo(&mut self, scene: Scene2d) {
        if self.undo.len() == HISTORY_LIMIT {
            self.undo.pop_front();
        }
        self.undo.push_back(scene);
    }

    fn message(&mut self, message: &str) {
        self.status = message.into();
        self.error = false;
    }

    fn feedback<T>(&mut self, result: Result<T>) {
        if let Err(error) = result {
            self.status = error.to_string();
            self.error = true;
        }
    }
}

fn editor_error(reason: &str) -> PhysicsError {
    PhysicsError::Model(format!("scene editor: {reason}"))
}

fn all_ids(scene: &Scene2d) -> impl Iterator<Item = EntityId> + '_ {
    scene
        .bodies
        .iter()
        .map(|value| value.id)
        .chain(scene.links.iter().map(|value| value.id))
        .chain(scene.forces.iter().map(|value| value.id))
}

fn next_identity(scene: &Scene2d) -> Option<u64> {
    all_ids(scene)
        .map(|id| id.0)
        .max()
        .unwrap_or(0)
        .checked_add(1)
}

fn anchor_references(anchor: &Anchor2d, ids: &BTreeSet<EntityId>) -> bool {
    matches!(anchor, Anchor2d::Body { body, .. } if ids.contains(body))
}

fn entries_empty(scene: &Scene2d) -> bool {
    scene.bodies.is_empty() && scene.links.is_empty() && scene.forces.is_empty()
}

fn anchor_position(scene: &Scene2d, anchor: &Anchor2d) -> Option<[f64; 2]> {
    match anchor {
        Anchor2d::World { position_m } => Some(*position_m),
        Anchor2d::Body {
            body,
            local_position_m,
        } => {
            let body = scene
                .bodies
                .iter()
                .find(|candidate| candidate.id == *body)?;
            let (sin, cos) = body.angle_rad.sin_cos();
            let result = [
                body.position_m[0] + cos * local_position_m[0] - sin * local_position_m[1],
                body.position_m[1] + sin * local_position_m[0] + cos * local_position_m[1],
            ];
            result
                .iter()
                .all(|value| value.is_finite())
                .then_some(result)
        }
    }
}

fn scalar(ui: &mut egui::Ui, label: &str, value: &mut f64) {
    ui.horizontal_wrapped(|ui| {
        ui.label(label);
        ui.add(egui::DragValue::new(value).speed(0.01).max_decimals(8));
    });
}

fn vector(ui: &mut egui::Ui, label: &str, value: &mut [f64; 2]) {
    ui.label(label);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().interact_size.x = 70.0;
        ui.label("x");
        ui.add(
            egui::DragValue::new(&mut value[0])
                .speed(0.01)
                .max_decimals(8),
        );
        ui.label("y");
        ui.add(
            egui::DragValue::new(&mut value[1])
                .speed(0.01)
                .max_decimals(8),
        );
    });
}

fn anchor_fields(ui: &mut egui::Ui, label: &str, anchor: &mut Anchor2d) {
    ui.strong(label);
    let mut world = matches!(anchor, Anchor2d::World { .. });
    if ui.checkbox(&mut world, "World anchor").changed() {
        *anchor = if world {
            Anchor2d::World {
                position_m: [0.0, 0.0],
            }
        } else {
            Anchor2d::Body {
                body: EntityId(1),
                local_position_m: [0.0, 0.0],
            }
        };
    }
    match anchor {
        Anchor2d::World { position_m } => vector(ui, "World position (m)", position_m),
        Anchor2d::Body {
            body,
            local_position_m,
        } => {
            ui.horizontal(|ui| {
                ui.label("Body ID");
                ui.add(egui::DragValue::new(&mut body.0));
            });
            vector(ui, "Local position (m)", local_position_m);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compound_delete_and_undo_preserve_references_and_whole_edits() {
        let mut editor = SceneEditor::default();
        let before = editor.draft().clone();
        editor.selected.insert(EntityId(2));
        editor.add_force().expect("force");
        editor.selected = BTreeSet::from([EntityId(2)]);
        let with_force = editor.draft().clone();
        editor.delete_selected().expect("delete");
        assert_eq!(editor.draft().bodies.len(), 1);
        assert!(editor.draft().links.is_empty());
        assert!(editor.draft().forces.is_empty());
        assert!(editor.undo());
        assert_eq!(editor.draft(), &with_force);
        assert!(editor.undo());
        assert_eq!(editor.draft(), &before);
        assert!(editor.redo());
        assert_eq!(editor.draft(), &with_force);
        editor.draft().validate().expect("valid references");
    }

    #[test]
    fn identity_watermark_survives_undo_delete_replace_and_overflow() {
        let mut editor = SceneEditor::default();
        let first = editor.add_body(false).expect("first");
        assert!(editor.undo());
        let second = editor.add_body(false).expect("second");
        assert!(second > first);
        editor.selected = BTreeSet::from([second]);
        editor.delete_selected().expect("delete");
        editor.replace_scene(Scene2d::default()).expect("replace");
        let third = editor.add_body(true).expect("third");
        assert!(third > second);
        let mut exhausted = editor.draft().clone();
        exhausted.bodies[0].id = EntityId(u64::MAX);
        editor
            .replace_scene(exhausted)
            .expect("max identity is valid");
        let before = editor.draft().clone();
        assert!(editor.add_body(false).is_err());
        assert_eq!(editor.draft(), &before);
    }

    #[test]
    fn rejected_property_batch_preserves_scene_history_and_repairable_fields() {
        let mut editor = SceneEditor::default();
        let before = editor.draft().clone();
        editor.properties.bodies[1].mass_kg = f64::NAN;
        let history = editor.undo.len();
        assert!(editor.commit(editor.properties.clone(), "invalid").is_err());
        assert_eq!(editor.draft(), &before);
        assert_eq!(editor.undo.len(), history);
        editor.properties.bodies[1].mass_kg = 2.0;
        editor.properties.bodies[1].position_m = [2.0, -3.0];
        editor
            .commit(editor.properties.clone(), "repair")
            .expect("repair");
        assert!(editor.undo());
        assert_eq!(editor.draft(), &before);
        let mut invalid = before.clone();
        invalid.links[0].a = Anchor2d::Body {
            body: EntityId(99),
            local_position_m: [0.0, 0.0],
        };
        assert!(editor.replace_scene(invalid).is_err());
        assert_eq!(editor.draft(), &before);
    }

    #[test]
    fn multibody_drag_is_one_transaction_and_cancel_does_not_enter_history() {
        let mut editor = SceneEditor {
            fit: false,
            points_per_m: 100.0,
            selected: BTreeSet::from([EntityId(1), EntityId(2)]),
            ..Default::default()
        };
        let before = editor.draft().clone();
        editor.drag = Some(Drag::Bodies {
            before: before.clone(),
            pointer: Pos2::ZERO,
            selected: editor.selected.clone(),
        });
        editor.continue_drag(Pos2::new(10.0, -20.0));
        editor.continue_drag(Pos2::new(30.0, -40.0));
        assert!(editor.undo.is_empty());
        editor.finish_drag();
        assert_eq!(editor.undo.len(), 1);
        for (current, prior) in editor.draft().bodies.iter().zip(&before.bodies) {
            assert_eq!(
                current.position_m,
                [prior.position_m[0] + 0.3, prior.position_m[1] + 0.4]
            );
        }
        assert!(editor.undo());
        assert_eq!(editor.draft(), &before);
        editor.drag = Some(Drag::Bodies {
            before: before.clone(),
            pointer: Pos2::ZERO,
            selected: editor.selected.clone(),
        });
        editor.continue_drag(Pos2::new(50.0, -50.0));
        editor.cancel_drag();
        assert_eq!(editor.draft(), &before);
        assert!(editor.undo.is_empty());
        assert_eq!(editor.redo.len(), 1);
    }

    #[test]
    fn all_link_kinds_and_force_creation_keep_valid_stable_references() {
        let mut editor = SceneEditor::default();
        for kind in [
            NewLink::Spring,
            NewLink::Rod,
            NewLink::Thread,
            NewLink::Hinge,
        ] {
            editor.selected = BTreeSet::from([EntityId(1), EntityId(2)]);
            editor.new_link = kind;
            editor.add_link().expect("new link");
        }
        editor.selected = BTreeSet::from([EntityId(2)]);
        editor.add_force().expect("new force");
        editor.draft().validate().expect("all links");
        let ids: BTreeSet<_> = all_ids(editor.draft()).collect();
        assert_eq!(
            ids.len(),
            editor.scene.bodies.len() + editor.scene.links.len() + editor.scene.forces.len()
        );
        let mut invalid = editor.scene.clone();
        invalid.bodies[1].kind = BodyKind2d::PointMass;
        invalid.forces[0].local_application_point_m = [1.0, 0.0];
        assert!(editor.commit(invalid, "invalid force").is_err());
    }

    #[test]
    fn narrow_wide_frames_and_extreme_authored_coordinates_remain_finite() {
        let ctx = egui::Context::default();
        let mut editor = SceneEditor::default();
        for size in [egui::vec2(420.0, 680.0), egui::vec2(1420.0, 920.0)] {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                ..Default::default()
            };
            let output = ctx.run_ui(input, |ui| editor.ui(ui));
            assert!(!output.shapes.is_empty());
            output.drop_without_applying_deltas();
        }
        let mut large = editor.draft().clone();
        large.bodies[0].position_m = [1e250, -1e250];
        large.bodies[1].position_m = [-1e250, 1e250];
        editor.replace_scene(large).expect("finite authored values");
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 400.0));
        editor.fit_camera(rect);
        assert!(editor.points_per_m.is_finite() && editor.points_per_m > 0.0);
        for body in &editor.scene.bodies {
            assert!(editor.screen(rect, body.position_m).is_some());
        }
    }
    #[test]
    fn measurements_use_authored_si_geometry_without_overflowing_angle_products() {
        let mut editor = SceneEditor::default();
        let third = editor.add_body(false).expect("third point");
        let mut candidate = editor.scene.clone();
        candidate.bodies[0].position_m = [3.0, 0.0];
        candidate.bodies[1].position_m = [0.0, 0.0];
        candidate.bodies[2].position_m = [0.0, 4.0];
        editor.commit(candidate, "fixture").expect("geometry");
        editor.selected = BTreeSet::from([EntityId(1), third]);
        assert_eq!(
            editor.measurement().as_deref(),
            Some("Authored ruler: 5.000000 m")
        );
        editor.selected.insert(EntityId(2));
        assert!(
            editor
                .measurement()
                .expect("angle")
                .contains("1.570796 rad")
        );
        editor.scene.bodies[0].position_m = [1e250, 0.0];
        editor.scene.bodies[2].position_m = [0.0, 1e250];
        assert!(
            editor
                .measurement()
                .expect("large angle")
                .contains("1.570796 rad")
        );
        editor.scene.bodies[0].position_m = [1e-250, 0.0];
        editor.scene.bodies[2].position_m = [0.0, 1e-250];
        assert!(
            editor
                .measurement()
                .expect("tiny angle")
                .contains("1.570796 rad")
        );
        editor.scene.bodies[0].position_m = [0.0, 0.0];
        assert!(editor.measurement().is_none());
    }
}
