//! Immutable scene snapshots and observed SI channels rendered as a bounded preview.
//!
//! Link anchor transforms below project current poses only; no force, acceleration
//! or integration is calculated here. Coalesced snapshot trails are visual guides,
//! not a complete scientific recording or solver-supplied interpolation. Body
//! glyphs have a visibility floor; authored shape dimensions remain authoritative.
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke};
use egui_plot::{Line, Plot};
use physica_core::{Anchor2d, BodyKind2d, DataProvenance, Dimension, EntityId, SceneState2d};
use physica_runtime::SceneSnapshot;
use std::collections::{BTreeMap, VecDeque};

const PREVIEW_LIMIT: usize = 1000;

struct Channel {
    label: String,
    dimension: Dimension,
    unit: String,
    points: VecDeque<[f64; 2]>,
}
/// Finite snapshot rendering, SI observation selection and bounded visual history.
pub struct SceneRunView {
    generation: Option<u64>,
    sample_time: Option<f64>,
    histories: BTreeMap<String, Channel>,
    tracks: BTreeMap<EntityId, VecDeque<[f64; 2]>>,
    selected: String,
    center_m: [f64; 2],
    points_per_m: f64,
    fit: bool,
    vectors: bool,
    vector_seconds: f64,
    force_metres_per_newton: f64,
}
impl Default for SceneRunView {
    fn default() -> Self {
        Self {
            generation: None,
            sample_time: None,
            histories: BTreeMap::new(),
            tracks: BTreeMap::new(),
            selected: String::new(),
            center_m: [0.0, 0.0],
            points_per_m: 100.0,
            fit: true,
            vectors: true,
            vector_seconds: 0.2,
            force_metres_per_newton: 0.05,
        }
    }
}

impl SceneRunView {
    /// Draw current accepted geometry and observations, without changing the run.
    pub fn ui(&mut self, ui: &mut egui::Ui, snapshot: Option<&SceneSnapshot>) {
        let Some(snapshot) = snapshot else {
            ui.weak("Activate authored initial conditions to inspect the simulated scene.");
            return;
        };
        if snapshot.state.validate().is_err()
            || snapshot.scene.validate().is_err()
            || snapshot.sample.provenance != DataProvenance::Simulated
            || !snapshot.sample.time_s.is_finite()
            || snapshot.sample.time_s != snapshot.time_s
        {
            ui.colored_label(
                ui.visuals().error_fg_color,
                "Invalid scene snapshot; preview unavailable.",
            );
            return;
        }
        self.ingest(snapshot);
        ui.horizontal_wrapped(|ui| {
            if ui.button("Fit run view").clicked() {
                self.fit = true;
            }
            ui.checkbox(
                &mut self.vectors,
                "Velocity / continuous acceleration / force",
            );
            ui.add(
                egui::DragValue::new(&mut self.vector_seconds)
                    .range(0.001..=10.0)
                    .speed(0.01)
                    .suffix(" s vector scale"),
            );
            ui.add(
                egui::DragValue::new(&mut self.force_metres_per_newton)
                    .range(0.000001..=1000.0)
                    .speed(0.001)
                    .suffix(" m/N force scale"),
            );
            ui.weak(format!("t = {:.4} s · simulated", snapshot.time_s));
        });
        ui.weak("Vectors exclude constraint/contact impulses. Trails and plots preview received snapshots; CSV retains all accepted samples.");
        egui::CollapsingHeader::new("Latest constraint/contact impulses").show(ui, |ui| {
            ui.weak(
                "Last accepted macro step only · N s / N m s · excluded from continuous/state CSV.",
            );
            ui.label(format!(
                "Numerical projection: max {:.3e} m · cumulative {:.3e} m · max angle {:.3e} rad",
                snapshot.diagnostics.maximum_position_correction_m,
                snapshot.diagnostics.cumulative_position_correction_m,
                snapshot.diagnostics.maximum_angular_correction_rad
            ));
            if snapshot.diagnostics.substeps == 0 {
                ui.weak("No accepted step: impulse diagnostics unavailable.");
            }
            for (index, body) in snapshot.state.bodies.iter().enumerate() {
                if let (Some(linear), Some(angular)) = (
                    snapshot.diagnostics.body_impulses_n_s.get(index),
                    snapshot.diagnostics.body_angular_impulses_n_m_s.get(index),
                ) {
                    ui.label(format!(
                        "Body #{}: J = ({:.4e}, {:.4e}) N s · angular J = {:.4e} N m s",
                        body.id.0, linear[0], linear[1], angular
                    ));
                }
            }
        });
        let available = ui.available_height().max(220.0);
        self.canvas(ui, snapshot, (available * 0.55).clamp(130.0, 600.0));
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("scene-observation-choice")
                .selected_text(
                    self.histories
                        .get(&self.selected)
                        .map_or("Observed channel", |channel| channel.label.as_str()),
                )
                .show_ui(ui, |ui| {
                    for (id, channel) in &self.histories {
                        ui.selectable_value(
                            &mut self.selected,
                            id.clone(),
                            format!("{} ({})", channel.label, channel.unit),
                        );
                    }
                });
        });
        if let Some(channel) = self.histories.get(&self.selected) {
            Plot::new(("scene-observed-history", &self.selected, self.generation))
                .height(ui.available_height().max(110.0))
                .x_axis_label("Simulation time (s)")
                .y_axis_label(format!("{} ({})", channel.label, channel.unit))
                .show(ui, |plot| {
                    plot.line(Line::new(
                        format!("{} · simulated", channel.label),
                        channel.points.iter().copied().collect::<Vec<_>>(),
                    ));
                });
        }
    }
    fn ingest(&mut self, snapshot: &SceneSnapshot) {
        let time = snapshot.sample.time_s;
        if self.generation != Some(snapshot.generation)
            || self.sample_time.is_some_and(|previous| time < previous)
        {
            self.histories.clear();
            self.tracks.clear();
            self.selected.clear();
            self.sample_time = None;
            self.fit = true;
            self.generation = Some(snapshot.generation);
        }
        if self.sample_time == Some(time) {
            return;
        }
        self.sample_time = Some(time);
        for value in &snapshot.sample.values {
            if !value.value_si.is_finite() {
                continue;
            }
            let channel = self
                .histories
                .entry(value.id.clone())
                .or_insert_with(|| Channel {
                    label: value.label.clone(),
                    dimension: value.dimension,
                    unit: value.unit.clone(),
                    points: VecDeque::new(),
                });
            if (channel.dimension, channel.unit.as_str()) != (value.dimension, value.unit.as_str())
            {
                continue;
            }
            bounded_push(&mut channel.points, [time, value.value_si]);
        }
        for body in &snapshot.state.bodies {
            let prefix = format!("body.{}", body.id.0);
            if let Some(point) = self.observed_pair(&prefix, "position", Dimension::LENGTH, "m") {
                bounded_push(self.tracks.entry(body.id).or_default(), point);
            }
        }
        if self.selected.is_empty() {
            self.selected = snapshot
                .scene
                .bodies
                .iter()
                .find(|body| body.motion == physica_core::BodyMotion2d::Dynamic)
                .map(|body| format!("body.{}.position_y", body.id.0))
                .filter(|id| self.histories.contains_key(id))
                .or_else(|| {
                    self.histories
                        .keys()
                        .find(|id| id.ends_with(".position_y"))
                        .cloned()
                })
                .or_else(|| self.histories.keys().next().cloned())
                .unwrap_or_default();
        }
    }
    fn observed_pair(
        &self,
        prefix: &str,
        quantity: &str,
        dimension: Dimension,
        unit: &str,
    ) -> Option<[f64; 2]> {
        let mut pair = [0.0; 2];
        for (index, axis) in ["x", "y"].into_iter().enumerate() {
            let channel = self.histories.get(&format!("{prefix}.{quantity}_{axis}"))?;
            let point = channel.points.back()?;
            if channel.dimension != dimension
                || channel.unit != unit
                || Some(point[0]) != self.sample_time
            {
                return None;
            }
            pair[index] = point[1];
        }
        Some(pair)
    }
    fn canvas(&mut self, ui: &mut egui::Ui, snapshot: &SceneSnapshot, height: f32) {
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(ui.available_width().max(1.0), height),
            Sense::drag(),
        );
        if self.fit {
            self.fit_camera(snapshot, rect);
        }
        if response.dragged() {
            let delta = ui.input(|input| input.pointer.delta());
            let center = [
                self.center_m[0] - f64::from(delta.x) / self.points_per_m,
                self.center_m[1] + f64::from(delta.y) / self.points_per_m,
            ];
            if center.iter().all(|value| value.is_finite()) {
                self.center_m = center;
                self.fit = false;
            }
        }
        if response.hovered() {
            let delta = f64::from(ui.input(|input| input.smooth_scroll_delta.y));
            let next = self.points_per_m * (delta * 0.002).exp();
            if delta != 0.0 && next.is_finite() && next > 0.0 {
                self.points_per_m = next.min(2000.0);
                self.fit = false;
            }
        }
        let painter = ui.painter_at(rect);
        let accent = ui.visuals().selection.stroke.color;
        let muted = ui.visuals().weak_text_color();
        painter.rect_filled(rect, 2.0, ui.visuals().extreme_bg_color);
        for track in self.tracks.values() {
            let points: Vec<_> = track
                .iter()
                .filter_map(|point| self.screen(rect, *point))
                .collect();
            if points.len() > 1 {
                painter.add(egui::Shape::line(
                    points,
                    Stroke::new(1.0, accent.gamma_multiply(0.35)),
                ));
            }
        }
        for link in &snapshot.scene.links {
            if let (Some(a), Some(b)) = (
                anchor(&snapshot.state, &link.a).and_then(|p| self.screen(rect, p)),
                anchor(&snapshot.state, &link.b).and_then(|p| self.screen(rect, p)),
            ) {
                painter.line_segment([a, b], Stroke::new(2.0, muted));
                painter.circle_filled(a, 3.0, muted);
                painter.circle_filled(b, 3.0, muted);
            }
        }
        for body in &snapshot.state.bodies {
            let Some(authored) = snapshot.scene.bodies.iter().find(|item| item.id == body.id)
            else {
                continue;
            };
            let Some(point) = self.screen(rect, body.position_m) else {
                continue;
            };
            let radius = match authored.kind {
                BodyKind2d::PointMass => 6.0,
                BodyKind2d::UniformDisk { radius_m } => {
                    (radius_m * self.points_per_m).clamp(2.0, 1e6) as f32
                }
            };
            painter.circle_filled(point, radius, accent.gamma_multiply(0.15));
            painter.circle_stroke(point, radius, Stroke::new(2.0, accent));
            if matches!(authored.kind, BodyKind2d::UniformDisk { .. }) {
                painter.line_segment(
                    [
                        point,
                        point
                            + egui::vec2(body.angle_rad.cos() as f32, -body.angle_rad.sin() as f32)
                                * radius,
                    ],
                    Stroke::new(1.0, accent),
                );
            }
            painter.text(
                point + egui::vec2(radius + 4.0, -radius),
                Align2::LEFT_BOTTOM,
                &authored.label,
                FontId::proportional(11.0),
                muted,
            );
            if self.vectors && self.vector_seconds.is_finite() && self.vector_seconds > 0.0 {
                let prefix = format!("body.{}", body.id.0);
                for (quantity, dimension, unit, scale, color) in [
                    (
                        "velocity",
                        Dimension::velocity(),
                        "m/s",
                        self.vector_seconds,
                        Color32::from_rgb(114, 217, 245),
                    ),
                    (
                        "continuous_acceleration",
                        Dimension::acceleration(),
                        "m/s^2",
                        self.vector_seconds * self.vector_seconds,
                        Color32::from_rgb(242, 185, 91),
                    ),
                    (
                        "continuous_force",
                        Dimension([1, 1, -2, 0, 0, 0, 0]),
                        "N",
                        self.force_metres_per_newton,
                        Color32::from_rgb(205, 156, 245),
                    ),
                ] {
                    if !scale.is_finite() || scale <= 0.0 {
                        continue;
                    }
                    if let Some(vector) = self.observed_pair(&prefix, quantity, dimension, unit) {
                        let tip = [
                            body.position_m[0] + vector[0] * scale,
                            body.position_m[1] + vector[1] * scale,
                        ];
                        if let Some(tip) = self.screen(rect, tip) {
                            painter.arrow(point, tip - point, Stroke::new(1.5, color));
                        }
                    }
                }
            }
        }
        painter.text(
            rect.left_bottom() + egui::vec2(8.0, -8.0),
            Align2::LEFT_BOTTOM,
            "+x → · +y ↑ · cyan velocity · amber acceleration · violet force",
            FontId::monospace(10.0),
            muted,
        );
    }
    fn fit_camera(&mut self, snapshot: &SceneSnapshot, rect: Rect) {
        let mut minimum = [f64::INFINITY; 2];
        let mut maximum = [f64::NEG_INFINITY; 2];
        for body in &snapshot.state.bodies {
            for axis in 0..2 {
                minimum[axis] = minimum[axis].min(body.position_m[axis]);
                maximum[axis] = maximum[axis].max(body.position_m[axis]);
            }
        }
        let center = [
            minimum[0] * 0.5 + maximum[0] * 0.5,
            minimum[1] * 0.5 + maximum[1] * 0.5,
        ];
        let mut extent: f64 = 1.0;
        for body in &snapshot.state.bodies {
            let radius = snapshot
                .scene
                .bodies
                .iter()
                .find(|authored| authored.id == body.id)
                .map_or(0.0, |authored| match authored.kind {
                    BodyKind2d::PointMass => 0.0,
                    BodyKind2d::UniformDisk { radius_m } => radius_m,
                });
            extent = extent
                .max((body.position_m[0] - center[0]).abs() + radius)
                .max((body.position_m[1] - center[1]).abs() + radius);
        }
        let scale = f64::from(rect.width().min(rect.height())) * 0.36 / extent;
        if center.iter().all(|value| value.is_finite()) && scale.is_finite() && scale > 0.0 {
            self.center_m = center;
            self.points_per_m = scale.min(2000.0);
        }
    }

    fn screen(&self, rect: Rect, point: [f64; 2]) -> Option<Pos2> {
        let x = f64::from(rect.center().x) + (point[0] - self.center_m[0]) * self.points_per_m;
        let y = f64::from(rect.center().y) - (point[1] - self.center_m[1]) * self.points_per_m;
        (x.is_finite() && y.is_finite() && x.abs() < 1e7 && y.abs() < 1e7)
            .then(|| Pos2::new(x as f32, y as f32))
    }
}

fn bounded_push(points: &mut VecDeque<[f64; 2]>, point: [f64; 2]) {
    if points.len() == PREVIEW_LIMIT {
        points.pop_front();
    }
    points.push_back(point);
}
fn anchor(state: &SceneState2d, anchor: &Anchor2d) -> Option<[f64; 2]> {
    match anchor {
        Anchor2d::World { position_m } => position_m
            .iter()
            .all(|value| value.is_finite())
            .then_some(*position_m),
        Anchor2d::Body {
            body,
            local_position_m,
        } => {
            let body = state.bodies.iter().find(|value| value.id == *body)?;
            let (sin, cos) = body.angle_rad.sin_cos();
            let point = [
                body.position_m[0] + cos * local_position_m[0] - sin * local_position_m[1],
                body.position_m[1] + sin * local_position_m[0] + cos * local_position_m[1],
            ];
            point.iter().all(|value| value.is_finite()).then_some(point)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use physica_core::{Observable, ObservationSample, Scene2d, SceneBodyState2d};
    use std::sync::Arc;

    fn snapshot() -> SceneSnapshot {
        let scene = Scene2d::demo();
        let bodies = scene
            .bodies
            .iter()
            .map(|body| SceneBodyState2d {
                id: body.id,
                position_m: body.position_m,
                angle_rad: body.angle_rad,
                velocity_m_s: body.velocity_m_s,
                angular_velocity_rad_s: body.angular_velocity_rad_s,
            })
            .collect();
        let values = scene
            .bodies
            .iter()
            .flat_map(|body| {
                [
                    Observable {
                        id: format!("body.{}.position_x", body.id.0),
                        label: "x".into(),
                        value_si: body.position_m[0],
                        dimension: Dimension::LENGTH,
                        unit: "m".into(),
                    },
                    Observable {
                        id: format!("body.{}.position_y", body.id.0),
                        label: "y".into(),
                        value_si: body.position_m[1],
                        dimension: Dimension::LENGTH,
                        unit: "m".into(),
                    },
                ]
            })
            .collect();
        SceneSnapshot {
            generation: 0,
            revision: 0,
            time_s: 0.0,
            state: Arc::new(SceneState2d { bodies }),
            scene: Arc::new(scene),
            sample: Arc::new(ObservationSample {
                time_s: 0.0,
                values,
                provenance: DataProvenance::Simulated,
            }),
            run_state: physica_runtime::RunState::Paused,
            diagnostics: Default::default(),
            observation_count: 1,
            status: None,
        }
    }
    #[test]
    fn rendered_widths_preserve_runtime_state_and_reset_bounded_history() {
        let ctx = egui::Context::default();
        let mut view = SceneRunView::default();
        let mut snapshot = snapshot();
        let initial = snapshot.state.as_ref().clone();
        for size in [egui::vec2(420.0, 650.0), egui::vec2(1400.0, 900.0)] {
            let output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    ..Default::default()
                },
                |ui| view.ui(ui, Some(&snapshot)),
            );
            assert!(!output.shapes.is_empty());
            output.drop_without_applying_deltas();
            assert_eq!(snapshot.state.as_ref(), &initial);
        }
        for n in 1..=1100 {
            let sample = Arc::make_mut(&mut snapshot.sample);
            sample.time_s = n as f64;
            snapshot.time_s = sample.time_s;
            view.ingest(&snapshot);
        }
        assert_eq!(
            view.histories["body.2.position_y"].points.len(),
            PREVIEW_LIMIT
        );
        assert_eq!(view.tracks[&EntityId(2)].len(), PREVIEW_LIMIT);
        snapshot.generation += 1;
        view.ingest(&snapshot);
        assert_eq!(view.tracks[&EntityId(2)].len(), 1);
    }
    #[test]
    fn mismatched_dimensions_missing_current_samples_and_huge_coordinates_hide_vectors() {
        let mut view = SceneRunView::default();
        let mut snapshot = snapshot();
        view.ingest(&snapshot);
        assert!(
            view.observed_pair("body.2", "position", Dimension::LENGTH, "m")
                .is_some()
        );
        Arc::make_mut(&mut snapshot.sample).values[3].unit = "cm".into();
        snapshot.time_s = 1.0;
        Arc::make_mut(&mut snapshot.sample).time_s = 1.0;
        view.ingest(&snapshot);
        assert!(
            view.observed_pair("body.2", "position", Dimension::LENGTH, "m")
                .is_none()
        );
        Arc::make_mut(&mut snapshot.state).bodies[0].position_m = [1e250, 1e250];
        Arc::make_mut(&mut snapshot.state).bodies[1].position_m = [-1e250, -1e250];
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(300.0, 300.0));
        view.fit_camera(&snapshot, rect);
        assert!(view.points_per_m.is_finite() && view.points_per_m > 0.0);
        assert!(view.screen(rect, [f64::NAN, 0.0]).is_none());
        assert!(
            view.screen(rect, snapshot.state.bodies[0].position_m)
                .is_some()
        );
    }
}
