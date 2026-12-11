//! Generic scientific presentation. Physics comes exclusively from observations.
use std::collections::{BTreeMap, VecDeque};

use eframe::egui;
use egui_plot::{Legend, Line, Plot, Points};
use physica_core::{DataProvenance, Dimension};
use physica_runtime::SimulationSnapshot;

const HISTORY_LIMIT: usize = 2000;

#[derive(Default)]
pub struct ScientificView {
    spatial: crate::spatial_view::SpatialView,
    use_spatial: bool,
    model: String,
    generation: Option<u64>,
    revision: Option<u64>,
    histories: BTreeMap<String, Channel>,
    tracks: [VecDeque<[f64; 2]>; 3],
    track_times: [Option<f64>; 3],
    selected: String,
    phase: bool,
    phase_y: bool,
    vectors: bool,
    vector_seconds: f64,
    reference: bool,
    sample_time: Option<f64>,
}

struct Channel {
    label: String,
    unit: String,
    dimension: Dimension,
    points: VecDeque<[f64; 2]>,
}

impl ScientificView {
    pub fn new() -> Self {
        Self {
            vectors: true,
            vector_seconds: 0.15,
            reference: true,
            ..Default::default()
        }
    }

    pub fn ingest(&mut self, snapshot: &SimulationSnapshot) {
        if self.model != snapshot.model_metadata.id || self.generation != Some(snapshot.generation)
        {
            self.use_spatial = matches!(
                snapshot.model_metadata.id.as_str(),
                "classical.euler-top"
                    | "classical.heavy-top"
                    | "classical.rolling-body"
                    | "classical.torsion-pendulum"
            );
            self.histories.clear();
            self.tracks.iter_mut().for_each(VecDeque::clear);
            self.track_times = [None; 3];
            self.sample_time = None;
            self.selected.clear();
            self.revision = None;
            self.model = snapshot.model_metadata.id.clone();
            self.generation = Some(snapshot.generation);
        }
        if self.revision == Some(snapshot.revision) {
            return;
        }
        self.revision = Some(snapshot.revision);
        let Some(sample) = snapshot.latest_sample.as_deref() else {
            return;
        };
        if sample.provenance != DataProvenance::Simulated || !sample.time_s.is_finite() {
            return;
        }
        self.sample_time = Some(sample.time_s);
        for value in &sample.values {
            if !value.value_si.is_finite() {
                continue;
            }
            let channel = self
                .histories
                .entry(value.id.clone())
                .or_insert_with(|| Channel {
                    label: value.label.clone(),
                    unit: value.unit.clone(),
                    dimension: value.dimension,
                    points: VecDeque::new(),
                });
            if channel.dimension != value.dimension || channel.unit != value.unit {
                continue;
            }
            if channel
                .points
                .back()
                .is_some_and(|point| point[0] >= sample.time_s)
            {
                continue;
            }
            channel.points.push_back([sample.time_s, value.value_si]);
            if channel.points.len() > HISTORY_LIMIT {
                channel.points.pop_front();
            }
        }
        for (index, prefix) in ["position", "position2", "position3"].iter().enumerate() {
            if let (Some(x), Some(y)) = (
                self.latest(&format!("{prefix}_x")),
                self.latest(&format!("{prefix}_y")),
            ) {
                self.tracks[index].push_back([x, y]);
                self.track_times[index] = Some(sample.time_s);
                if self.tracks[index].len() > HISTORY_LIMIT {
                    self.tracks[index].pop_front();
                }
            }
        }
        if self.selected.is_empty() {
            self.selected = if matches!(
                self.model.as_str(),
                "classical.coupled-oscillators" | "classical.elastic-contact"
            ) {
                "position_x".into()
            } else if self.histories.contains_key("position_y") {
                "position_y".into()
            } else {
                self.histories.keys().next().cloned().unwrap_or_default()
            };
        }
    }

    fn latest(&self, id: &str) -> Option<f64> {
        let channel = self.histories.get(id)?;
        let expected = if id.starts_with("position") {
            (Dimension::LENGTH, "m")
        } else if id.starts_with("velocity") {
            (Dimension::velocity(), "m/s")
        } else if id.starts_with("acceleration") {
            (Dimension::acceleration(), "m/s^2")
        } else {
            return None;
        };
        if (channel.dimension, channel.unit.as_str()) != expected {
            return None;
        }
        let point = channel.points.back()?;
        if Some(point[0]) != self.sample_time {
            return None;
        }
        Some(point[1])
    }

    fn planar_vector(&self, index: usize, prefix: &str) -> Option<[f64; 2]> {
        let suffix = body_suffix(index);
        Some([
            self.latest(&format!("{prefix}{suffix}_x"))?,
            self.latest(&format!("{prefix}{suffix}_y"))?,
        ])
    }

    fn phase_points(&self) -> Option<Vec<[f64; 2]>> {
        let axis = if self.phase_y { "y" } else { "x" };
        let x = self.histories.get(&format!("position_{axis}"))?;
        let v = self.histories.get(&format!("velocity_{axis}"))?;
        if x.dimension != Dimension::LENGTH
            || x.unit != "m"
            || v.dimension != Dimension::velocity()
            || v.unit != "m/s"
        {
            return None;
        }
        // Join ordered histories at shared accepted times, including after a
        // channel is missing or one bounded deque evicts an earlier sample.
        let mut positions = x.points.iter().peekable();
        let mut velocities = v.points.iter().peekable();
        let mut points = Vec::new();
        while let (Some(position), Some(velocity)) = (positions.peek(), velocities.peek()) {
            if position[0] < velocity[0] {
                positions.next();
            } else if velocity[0] < position[0] {
                velocities.next();
            } else {
                points.push([position[1], velocity[1]]);
                positions.next();
                velocities.next();
            }
        }
        Some(points)
    }

    pub fn plot(&mut self, ui: &mut egui::Ui, snapshot: Option<&SimulationSnapshot>) {
        if let Some(snapshot) = snapshot {
            self.ingest(snapshot);
        }
        ui.horizontal_wrapped(|ui| {
            ui.strong("SIMULATED OBSERVATIONS");
            egui::ComboBox::from_id_salt("generic-observable")
                .selected_text(
                    self.histories
                        .get(&self.selected)
                        .map(|s| format!("{} ({})", s.label, s.unit))
                        .unwrap_or_default(),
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
            ui.checkbox(&mut self.phase, "Phase portrait");
            if self.phase {
                ui.selectable_value(&mut self.phase_y, false, "x / vx");
                ui.selectable_value(&mut self.phase_y, true, "y / vy");
            }
            ui.checkbox(&mut self.reference, "Analytical reference");
        });
        ui.weak("Bounded preview; intermediate worker samples may be skipped. CSV retains the full recording.");
        if self.phase {
            if let Some(points) = self.phase_points() {
                Plot::new("mechanics-phase")
                    .height(ui.available_height().max(100.0))
                    .x_axis_label(if self.phase_y { "y (m)" } else { "x (m)" })
                    .y_axis_label(if self.phase_y { "vy (m/s)" } else { "vx (m/s)" })
                    .show(ui, |plot| {
                        plot.line(Line::new("phase · simulated", points));
                    });
            } else {
                ui.label("Phase portrait requires position in m and velocity in m/s.");
            }
            return;
        }
        let Some(series) = self.histories.get(&self.selected) else {
            return;
        };
        Plot::new(("mechanics-observation", &self.selected, self.generation))
            .height(ui.available_height().max(100.0))
            .legend(Legend::default())
            .x_axis_label("Simulation time (s)")
            .y_axis_label(format!("{} ({})", series.label, series.unit))
            .show(ui, |plot| {
                plot.line(Line::new(
                    format!("{} · simulated", series.label),
                    series.points.iter().copied().collect::<Vec<_>>(),
                ));
                if self.reference
                    && let Some(reference) =
                        self.histories.get(&format!("reference_{}", self.selected))
                    && reference.dimension == series.dimension
                    && reference.unit == series.unit
                {
                    plot.line(
                        Line::new(
                            "Analytical reference",
                            reference.points.iter().copied().collect::<Vec<_>>(),
                        )
                        .color(crate::theme::WARNING),
                    );
                }
            });
    }

    pub fn scene(&mut self, ui: &mut egui::Ui, snapshot: Option<&SimulationSnapshot>) {
        if let Some(snapshot) = snapshot {
            self.ingest(snapshot);
        }
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.use_spatial, false, "2D");
            let spatial_available = snapshot
                .and_then(|s| s.latest_sample.as_deref())
                .is_some_and(|sample| {
                    sample.values.iter().any(|v| {
                        v.id == "position_z"
                            && v.dimension == Dimension::LENGTH
                            && v.unit == "m"
                            && v.value_si.is_finite()
                    })
                });
            ui.add_enabled_ui(spatial_available, |ui| {
                ui.selectable_value(&mut self.use_spatial, true, "3D perspective");
            });
        });
        if self.use_spatial {
            self.spatial.show(ui, snapshot);
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.strong("WORLD · m");
            ui.checkbox(&mut self.vectors, "Velocity / acceleration vectors");
            ui.label("Vector scale");
            ui.add(
                egui::DragValue::new(&mut self.vector_seconds)
                    .range(0.001..=5.0)
                    .speed(0.01),
            );
            ui.weak("v × s; a × s² · drag/scroll to navigate");
        });
        Plot::new(("mechanics-world", &self.model, self.generation))
            .data_aspect(1.0)
            .height(ui.available_height().max(100.0))
            .legend(Legend::default())
            .x_axis_label("x (m)")
            .y_axis_label("y (m)")
            .show(ui, |plot| {
                for (index, track) in self.tracks.iter().enumerate() {
                    plot.line(Line::new(
                        format!("Body {} trail", index + 1),
                        track.iter().copied().collect::<Vec<_>>(),
                    ));
                    if let Some(position) = track.back() {
                        plot.points(
                            Points::new(format!("Body {} · simulated", index + 1), vec![*position])
                                .radius(7.0),
                        );
                        if self.vectors && self.track_times[index] == self.sample_time {
                            for (prefix, scale, color) in [
                                ("velocity", self.vector_seconds, crate::theme::ACCENT),
                                (
                                    "acceleration",
                                    self.vector_seconds.powi(2),
                                    crate::theme::WARNING,
                                ),
                            ] {
                                if let Some([x, y]) = self.planar_vector(index, prefix) {
                                    let end = [position[0] + scale * x, position[1] + scale * y];
                                    if end.iter().all(|x| x.is_finite()) {
                                        plot.line(
                                            Line::new(
                                                format!("{prefix} {} (scaled)", index + 1),
                                                vec![*position, end],
                                            )
                                            .color(color),
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
                if self.model == "classical.double-pendulum" {
                    let mut rods = vec![[0.0, 0.0]];
                    for track in &self.tracks {
                        if let Some(point) = track.back() {
                            rods.push(*point);
                        }
                    }
                    plot.line(Line::new("Massless rods", rods).width(2.0));
                } else if self.model == "classical.coupled-oscillators"
                    || self.model == "classical.elastic-contact"
                {
                    let ends: Vec<_> = self
                        .tracks
                        .iter()
                        .filter_map(|track| track.back().copied())
                        .collect();
                    plot.line(Line::new("Interaction schematic", ends));
                }
            });
        ui.weak("Schematic glyph sizes are not physical radii. Trails show received snapshots.");
    }
}

fn body_suffix(index: usize) -> String {
    if index == 0 {
        String::new()
    } else {
        (index + 1).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use physica_classical::{MechanicsExperiment, MechanicsModel};
    use physica_runtime::SimulationSession;
    use std::sync::Arc;

    #[test]
    fn third_body_vectors_use_the_third_observation_channels() {
        let model =
            physica_classical::GravityModel::new(physica_classical::GravityExperiment::ThreeBody)
                .expect("model");
        let session = SimulationSession::new(Box::new(model), 0.01, Some(1)).expect("session");
        let snapshot = session.snapshot();
        let mut view = ScientificView::new();
        view.ingest(&snapshot);
        let sample = snapshot.latest_sample.as_deref().expect("sample");
        let observed = |id: &str| {
            sample
                .values
                .iter()
                .find(|o| o.id == id)
                .expect("channel")
                .value_si
        };
        let velocity = view.planar_vector(2, "velocity").expect("body3 vector");
        assert_eq!(velocity, [observed("velocity3_x"), observed("velocity3_y")]);
        assert_ne!(
            velocity,
            view.planar_vector(1, "velocity").expect("body2 vector")
        );
        assert_eq!(
            view.tracks[2].back().copied(),
            Some([observed("position3_x"), observed("position3_y")])
        );
    }

    #[test]
    fn phase_pairs_only_shared_times_with_canonical_dimensions_and_units() {
        let model = MechanicsModel::new(MechanicsExperiment::Projectile).expect("model");
        let mut session = SimulationSession::new(Box::new(model), 0.01, None).expect("session");
        let mut view = ScientificView::new();
        view.ingest(&session.snapshot());
        session.step_once().expect("step");
        let mut missing = session.snapshot();
        Arc::make_mut(missing.latest_sample.as_mut().expect("sample"))
            .values
            .retain(|value| value.id != "velocity_x");
        view.ingest(&missing);
        session.step_once().expect("step");
        view.ingest(&session.snapshot());
        let points = view.phase_points().expect("canonical channels");
        assert_eq!(
            points.len(),
            2,
            "both shared times survive a missing channel"
        );
        assert_eq!(points[1][0], session.snapshot().state[0]);
        view.histories.get_mut("velocity_x").expect("velocity").unit = "cm/s".into();
        assert!(view.phase_points().is_none());
        let velocity = view.histories.get_mut("velocity_x").expect("velocity");
        velocity.unit = "m/s".into();
        velocity.dimension = Dimension::LENGTH;
        assert!(view.phase_points().is_none());
    }

    #[test]
    fn world_tracks_require_current_si_coordinates_and_clear_on_reset() {
        let model = MechanicsModel::new(MechanicsExperiment::Projectile).expect("model");
        let mut session = SimulationSession::new(Box::new(model), 0.01, None).expect("session");
        let mut view = ScientificView::new();
        view.ingest(&session.snapshot());
        assert_eq!(view.tracks[0].len(), 1);
        session.step_once().expect("step");
        let mut missing = session.snapshot();
        let sample = Arc::make_mut(missing.latest_sample.as_mut().expect("sample"));
        sample.values.retain(|value| value.id != "position_y");
        view.ingest(&missing);
        assert_eq!(
            view.tracks[0].len(),
            1,
            "missing y must not reuse stale coordinate"
        );
        session.step_once().expect("step");
        let mut wrong_unit = session.snapshot();
        let sample = Arc::make_mut(wrong_unit.latest_sample.as_mut().expect("sample"));
        for value in &mut sample.values {
            if value.id == "position_y" {
                value.unit = "cm".into();
            }
        }
        view.ingest(&wrong_unit);
        assert_eq!(
            view.tracks[0].len(),
            1,
            "wrong units must not enter world track"
        );
        session.reset().expect("reset");
        view.ingest(&session.snapshot());
        assert_eq!(view.tracks[0].len(), 1);
    }
}
