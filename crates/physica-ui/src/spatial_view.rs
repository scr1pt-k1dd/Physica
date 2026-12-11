//! CPU perspective presentation of immutable SI observations. Camera transforms
//! and glyph lengths are display geometry; no physical state is derived here.
use std::collections::VecDeque;

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, Vec2};
use physica_core::{DataProvenance, Dimension, ObservationSample};
use physica_runtime::SimulationSnapshot;

const TRACK_LIMIT: usize = 2000;
const COLORS: [Color32; 3] = [
    Color32::from_rgb(118, 216, 200),
    Color32::from_rgb(243, 184, 108),
    Color32::from_rgb(155, 160, 242),
];

pub(crate) struct SpatialView {
    model: String,
    generation: Option<u64>,
    revision: Option<u64>,
    tracks: [VecDeque<[f64; 3]>; 3],
    yaw: f64,
    elevation: f64,
    distance: f64,
    target: [f64; 3],
    pan: Vec2,
    selected: Option<usize>,
    follow_fit: bool,
    vectors: bool,
    vector_seconds: f64,
    force_scale: f64,
    axis_length: f64,
}
impl Default for SpatialView {
    fn default() -> Self {
        Self {
            model: String::new(),
            generation: None,
            revision: None,
            tracks: Default::default(),
            yaw: 0.7,
            elevation: 0.55,
            distance: 6.0,
            target: [0.0; 3],
            pan: Vec2::ZERO,
            selected: None,
            follow_fit: true,
            vectors: true,
            vector_seconds: 0.15,
            force_scale: 0.03,
            axis_length: 1.0,
        }
    }
}

fn channel(sample: &ObservationSample, id: &str, dimension: Dimension, unit: &str) -> Option<f64> {
    if sample.provenance != DataProvenance::Simulated || !sample.time_s.is_finite() {
        return None;
    }
    let mut matching = sample.values.iter().filter(|x| x.id == id);
    let x = matching.next()?;
    if matching.next().is_some()
        || x.dimension != dimension
        || x.unit != unit
        || !x.value_si.is_finite()
    {
        return None;
    }
    Some(x.value_si)
}
fn vector(
    sample: &ObservationSample,
    prefix: &str,
    dimension: Dimension,
    unit: &str,
) -> Option<[f64; 3]> {
    Some([
        channel(sample, &format!("{prefix}_x"), dimension, unit)?,
        channel(sample, &format!("{prefix}_y"), dimension, unit)?,
        channel(sample, &format!("{prefix}_z"), dimension, unit)?,
    ])
}
fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}
fn scale(a: [f64; 3], s: f64) -> [f64; 3] {
    a.map(|v| v * s)
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

impl SpatialView {
    fn ingest(&mut self, snapshot: &SimulationSnapshot) {
        if self.model != snapshot.model_metadata.id || self.generation != Some(snapshot.generation)
        {
            *self = Self::default();
            self.model = snapshot.model_metadata.id.clone();
            self.generation = Some(snapshot.generation);
        }
        if self.revision == Some(snapshot.revision) {
            return;
        }
        self.revision = Some(snapshot.revision);
        if let Some(sample) = snapshot.latest_sample.as_deref() {
            for (i, prefix) in ["position", "position2", "position3"].iter().enumerate() {
                if let Some(p) = vector(sample, prefix, Dimension::LENGTH, "m") {
                    if self.tracks[i].len() == TRACK_LIMIT {
                        self.tracks[i].pop_front();
                    }
                    self.tracks[i].push_back(p);
                }
            }
        }
    }
    fn basis(&self) -> ([f64; 3], [f64; 3], [f64; 3]) {
        let (s, c) = self.yaw.sin_cos();
        let (se, ce) = self.elevation.sin_cos();
        ([-s, c, 0.0], [-se * c, -se * s, ce], [ce * c, ce * s, se])
    }
    // Positive depth is in front of the camera. Perspective projection and
    // near-plane rejection use f64; only bounded pixel coordinates become f32.
    fn project(&self, p: [f64; 3], rect: Rect) -> Option<(Pos2, f64)> {
        let (right, up, outward) = self.basis();
        let r = sub(p, self.target);
        let depth = self.distance - dot(r, outward);
        if !depth.is_finite() || depth <= self.distance * 1e-5 {
            return None;
        }
        let focal = rect.height().min(rect.width()) as f64 * 0.9;
        let x = dot(r, right) * focal / depth;
        let y = -dot(r, up) * focal / depth;
        if !x.is_finite() || !y.is_finite() || x.abs() > 1e6 || y.abs() > 1e6 {
            return None;
        }
        Some((
            rect.center() + self.pan + Vec2::new(x as f32, y as f32),
            depth,
        ))
    }
    fn fit(&mut self) {
        let points: Vec<_> = self.tracks.iter().flat_map(|t| t.iter().copied()).collect();
        if points.is_empty() {
            return;
        }
        let min: [f64; 3] =
            std::array::from_fn(|i| points.iter().map(|p| p[i]).fold(f64::INFINITY, f64::min));
        let max: [f64; 3] = std::array::from_fn(|i| {
            points
                .iter()
                .map(|p| p[i])
                .fold(f64::NEG_INFINITY, f64::max)
        });
        self.target = std::array::from_fn(|i| 0.5 * min[i] + 0.5 * max[i]);
        let radius = sub(max, min).iter().fold(0.0_f64, |r, x| r.hypot(*x)) * 0.5;
        self.axis_length = radius.max(0.2).clamp(1e-9, 1e15);
        self.distance = (radius.max(0.2) * 4.0).clamp(1e-8, 1e18);
        self.pan = Vec2::ZERO;
    }
    pub fn show(&mut self, ui: &mut egui::Ui, snapshot: Option<&SimulationSnapshot>) {
        if let Some(s) = snapshot {
            self.ingest(s);
        }
        ui.horizontal_wrapped(|ui| {
            ui.strong("SPATIAL VIEW · m · simulated");
            if ui.button("Fit 3D").clicked() {
                self.follow_fit = true;
            }
            ui.checkbox(&mut self.vectors, "Vectors / principal axes");
            ui.colored_label(COLORS[0], "v (m/s)");
            ui.colored_label(COLORS[1], "a (m/s²)");
            ui.colored_label(COLORS[2], "F (N)");
            ui.label("v × s, a × s²");
            ui.add(
                egui::DragValue::new(&mut self.vector_seconds)
                    .range(0.001..=5.0)
                    .speed(0.01),
            );
            ui.label("Force scale m/N");
            ui.add(
                egui::DragValue::new(&mut self.force_scale)
                    .range(0.0..=1e6)
                    .speed(0.01),
            );
        });
        if let Some(sample) = snapshot.and_then(|s| s.latest_sample.as_deref()) {
            let moments: Vec<_> = (1..=3)
                .filter_map(|i| {
                    channel(
                        sample,
                        &format!("inertia_{i}"),
                        Dimension([2, 1, 0, 0, 0, 0, 0]),
                        "kg*m^2",
                    )
                })
                .collect();
            if moments.len() == 3 {
                ui.label(format!(
                    "Principal moments I₁/I₂/I₃: {:.6e} / {:.6e} / {:.6e} kg·m²",
                    moments[0], moments[1], moments[2]
                ));
            }
            let tensor: Vec<_> = ["xx", "xy", "xz", "yy", "yz", "zz"]
                .iter()
                .filter_map(|ij| {
                    channel(
                        sample,
                        &format!("inertia_{ij}"),
                        Dimension([2, 1, 0, 0, 0, 0, 0]),
                        "kg*m^2",
                    )
                })
                .collect();
            if tensor.len() == 6 {
                ui.label(format!("World inertia tensor (symmetric, kg·m²): [{:.3e}, {:.3e}, {:.3e}; {:.3e}, {:.3e}, {:.3e}; {:.3e}, {:.3e}, {:.3e}]",tensor[0],tensor[1],tensor[2],tensor[1],tensor[3],tensor[4],tensor[2],tensor[4],tensor[5]));
            }
        }
        ui.weak("Drag: orbit · right drag: pan · scroll: zoom · click: select · principal-axis glyph length is a display scale");
        if self.follow_fit {
            self.fit();
        }
        let (response, painter) = ui.allocate_painter(
            ui.available_size().max(Vec2::splat(50.0)),
            Sense::click_and_drag(),
        );
        let rect = response.rect;
        if response.dragged_by(egui::PointerButton::Primary) {
            let d = ui.input(|i| i.pointer.delta());
            self.yaw -= d.x as f64 * 0.008;
            self.elevation = (self.elevation + d.y as f64 * 0.008).clamp(-1.5, 1.5);
            self.follow_fit = false;
        }
        if response.dragged_by(egui::PointerButton::Secondary) {
            self.pan += ui.input(|i| i.pointer.delta());
            self.follow_fit = false;
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                self.distance = (self.distance * (-scroll as f64 * 0.002).exp()).clamp(1e-8, 1e18);
                self.follow_fit = false;
            }
        }
        let sample = snapshot.and_then(|s| s.latest_sample.as_deref());
        let mut bodies: Vec<_> = (0..3)
            .filter_map(|i| {
                let prefix = if i == 0 {
                    "position".into()
                } else {
                    format!("position{}", i + 1)
                };
                let p = vector(sample?, &prefix, Dimension::LENGTH, "m")?;
                let (pixel, depth) = self.project(p, rect)?;
                Some((i, p, pixel, depth))
            })
            .collect();
        bodies.sort_by(|a, b| b.3.total_cmp(&a.3));
        if response.clicked()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            self.selected = bodies
                .iter()
                .filter(|b| b.2.distance(pointer) < 18.0)
                .min_by(|a, b| {
                    a.2.distance(pointer)
                        .total_cmp(&b.2.distance(pointer))
                        .then_with(|| a.3.total_cmp(&b.3))
                })
                .map(|b| b.0);
        }
        let line = |a: [f64; 3], b: [f64; 3], stroke: Stroke| {
            if let (Some((a, _)), Some((b, _))) = (self.project(a, rect), self.project(b, rect)) {
                painter.line_segment([a, b], stroke);
            }
        };
        for (i, label) in ["x", "y", "z"].iter().enumerate() {
            let mut end = self.target;
            end[i] += self.axis_length;
            line(self.target, end, Stroke::new(1.0, COLORS[i]));
            if let Some((p, _)) = self.project(end, rect) {
                painter.text(
                    p,
                    egui::Align2::LEFT_BOTTOM,
                    format!("{label} · {:.3e} m", self.axis_length),
                    egui::FontId::monospace(11.0),
                    COLORS[i],
                );
            }
        }
        for (i, track) in self.tracks.iter().enumerate() {
            let mut previous = None;
            for &point in track {
                if let Some(a) = previous {
                    line(a, point, Stroke::new(1.0, COLORS[i].gamma_multiply(0.5)));
                }
                previous = Some(point);
            }
        }
        for (i, p, pixel, depth) in bodies {
            let radius = (7.0 * self.distance / depth).clamp(3.0, 18.0) as f32;
            painter.circle_filled(pixel, radius, COLORS[i]);
            if self.selected == Some(i) {
                painter.circle_stroke(pixel, radius + 4.0, Stroke::new(1.5, Color32::WHITE));
            }
            painter.text(
                pixel + Vec2::splat(10.0),
                egui::Align2::LEFT_BOTTOM,
                format!("Body {}", i + 1),
                egui::FontId::monospace(11.0),
                COLORS[i],
            );
            if self.vectors
                && let Some(sample) = sample
            {
                let suffix = if i == 0 {
                    String::new()
                } else {
                    (i + 1).to_string()
                };
                for (prefix, dimension, unit, amount, color) in [
                    (
                        "velocity",
                        Dimension::velocity(),
                        "m/s",
                        self.vector_seconds,
                        COLORS[0],
                    ),
                    (
                        "acceleration",
                        Dimension::acceleration(),
                        "m/s^2",
                        self.vector_seconds.powi(2),
                        COLORS[1],
                    ),
                    (
                        "force",
                        Dimension([1, 1, -2, 0, 0, 0, 0]),
                        "N",
                        self.force_scale,
                        COLORS[2],
                    ),
                ] {
                    if let Some(v) = vector(sample, &format!("{prefix}{suffix}"), dimension, unit) {
                        let end = add(p, scale(v, amount));
                        line(p, end, Stroke::new(2.0, color));
                    }
                }
                if i == 0 {
                    for (axis, color) in COLORS.iter().enumerate() {
                        if let Some(v) = vector(
                            sample,
                            &format!("body_axis{}", axis + 1),
                            Dimension::DIMENSIONLESS,
                            "1",
                        ) {
                            let end = add(p, scale(v, self.axis_length));
                            line(p, end, Stroke::new(3.0, *color));
                            if let Some((pixel, _)) = self.project(end, rect) {
                                painter.text(
                                    pixel,
                                    egui::Align2::RIGHT_BOTTOM,
                                    format!("body e{}", axis + 1),
                                    egui::FontId::monospace(12.0),
                                    *color,
                                );
                            }
                        }
                    }
                }
            }
        }
        if let (Some(i), Some(sample)) = (self.selected, sample) {
            let prefix = if i == 0 {
                "position".into()
            } else {
                format!("position{}", i + 1)
            };
            if let Some(p) = vector(sample, &prefix, Dimension::LENGTH, "m") {
                painter.text(
                    rect.left_top() + Vec2::splat(8.0),
                    egui::Align2::LEFT_TOP,
                    format!(
                        "Selected body {}: ({:.6e}, {:.6e}, {:.6e}) m",
                        i + 1,
                        p[0],
                        p[1],
                        p[2]
                    ),
                    egui::FontId::monospace(12.0),
                    Color32::WHITE,
                );
            }
        }
        if self.tracks.iter().all(VecDeque::is_empty) {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Waiting for finite SI spatial observations",
                egui::FontId::monospace(13.0),
                Color32::GRAY,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use physica_core::Observable;
    #[test]
    fn perspective_depth_camera_and_near_plane() {
        let camera = SpatialView {
            yaw: 0.0,
            elevation: 0.0,
            distance: 10.0,
            ..Default::default()
        };
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::splat(600.0));
        let front = camera.project([2.0, 1.0, 0.0], rect).expect("front");
        let back = camera.project([-2.0, 1.0, 0.0], rect).expect("back");
        assert!(front.0.x > back.0.x && front.1 < back.1);
        assert!(camera.project([11.0, 0.0, 0.0], rect).is_none());
        assert!(camera.project([f64::NAN; 3], rect).is_none());
        let turned = SpatialView {
            yaw: std::f64::consts::FRAC_PI_2,
            ..camera
        };
        assert!(
            (turned.project([0.0, 0.0, 0.0], rect).expect("origin").0 - rect.center()).length()
                < 1e-5
        );
    }
    #[test]
    fn spatial_channels_require_exact_units_provenance_and_unique_ids() {
        let value = Observable {
            id: "position_x".into(),
            label: "x".into(),
            value_si: 1.0,
            dimension: Dimension::LENGTH,
            unit: "m".into(),
        };
        let mut sample = ObservationSample {
            time_s: 0.0,
            values: vec![value],
            provenance: DataProvenance::Simulated,
        };
        assert_eq!(
            channel(&sample, "position_x", Dimension::LENGTH, "m"),
            Some(1.0)
        );
        sample.values[0].unit = "s".into();
        assert!(channel(&sample, "position_x", Dimension::LENGTH, "m").is_none());
        sample.values[0].unit = "m".into();
        sample.values.push(sample.values[0].clone());
        assert!(channel(&sample, "position_x", Dimension::LENGTH, "m").is_none());
    }
    #[test]
    fn actual_pointer_orbit_pan_zoom_and_selection_preserve_snapshot_state() {
        use egui::{Event, Modifiers, PointerButton, RawInput};
        let model =
            physica_classical::RotationModel::new(physica_classical::RotationExperiment::EulerTop)
                .expect("model");
        let session = physica_runtime::SimulationSession::new(Box::new(model), 0.002, Some(10))
            .expect("session");
        let snapshot = session.snapshot();
        let state = snapshot.state.to_vec();
        let context = egui::Context::default();
        let mut view = SpatialView::default();
        let render = |view: &mut SpatialView, events: Vec<Event>| {
            let output = context.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 700.0))),
                    events,
                    ..Default::default()
                },
                |ui| view.show(ui, Some(&snapshot)),
            );
            let body = output.shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Circle(c) if c.fill == COLORS[0] => Some(c.center),
                _ => None,
            });
            output.drop_without_applying_deltas();
            body
        };
        let center = render(&mut view, vec![]).expect("body glyph");
        let button = |pos, button, pressed| Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        };
        render(
            &mut view,
            vec![
                Event::PointerMoved(center),
                button(center, PointerButton::Primary, true),
            ],
        );
        render(
            &mut view,
            vec![button(center, PointerButton::Primary, false)],
        );
        assert_eq!(view.selected, Some(0));
        let yaw = view.yaw;
        let end = center + Vec2::new(40.0, 25.0);
        render(
            &mut view,
            vec![button(center, PointerButton::Primary, true)],
        );
        render(&mut view, vec![Event::PointerMoved(end)]);
        render(&mut view, vec![button(end, PointerButton::Primary, false)]);
        assert_ne!(view.yaw, yaw);
        assert!(!view.follow_fit);
        render(&mut view, vec![button(end, PointerButton::Secondary, true)]);
        render(
            &mut view,
            vec![Event::PointerMoved(end + Vec2::new(25.0, 15.0))],
        );
        render(
            &mut view,
            vec![button(
                end + Vec2::new(25.0, 15.0),
                PointerButton::Secondary,
                false,
            )],
        );
        assert!(view.pan.length() > 10.0);
        let distance = view.distance;
        render(
            &mut view,
            vec![Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                delta: Vec2::new(0.0, 100.0),
                modifiers: Modifiers::NONE,
            }],
        );
        assert!(view.distance < distance);
        assert_eq!(snapshot.state.as_ref(), state.as_slice());
        assert_eq!(session.snapshot().revision, snapshot.revision);
    }
}
