//! Scene document UI. Physical state is owned by a separate runtime worker.
use eframe::egui;
use physica_core::DataProvenance;
use physica_project::{
    CURRENT_DOCUMENT_SCHEMA_VERSION, DocumentRunSettings, PhysicaDocument, ProjectContent,
    SceneRunSettings,
};
use std::{path::PathBuf, thread};

pub struct SandboxPanel {
    editor: crate::editor::SceneEditor,
    settings: SceneRunSettings,
    dt_s: f64,
    max_steps: Option<u64>,
    identity: (String, String, String),
    path: Option<PathBuf>,
    io: Option<crossbeam_channel::Receiver<Result<FileCompletion, String>>>,
    status: String,
    runtime: Option<physica_runtime::SceneRuntimeHandle>,
    snapshot: Option<physica_runtime::SceneSnapshot>,
    pending_activation: Option<u64>,
    show_run: bool,
    run_view: crate::scene_run_view::SceneRunView,
    recording: Option<crossbeam_channel::Receiver<physica_runtime::RecordedSceneRun>>,
}
enum FileCompletion {
    Cancelled,
    Opened(PathBuf, Box<PhysicaDocument>),
    Saved(PathBuf),
    Exported(PathBuf, usize),
}
impl Default for SandboxPanel {
    fn default() -> Self {
        Self {
            editor: Default::default(),
            settings: Default::default(),
            dt_s: 0.01,
            max_steps: Some(10000),
            identity: (
                "scene-project".into(),
                "Planar scene".into(),
                "Simulated authored initial conditions".into(),
            ),
            path: None,
            io: None,
            status: String::new(),
            runtime: None,
            snapshot: None,
            pending_activation: None,
            show_run: false,
            run_view: Default::default(),
            recording: None,
        }
    }
}
impl SandboxPanel {
    fn document(&self) -> PhysicaDocument {
        PhysicaDocument {
            format: "physica".into(),
            schema_version: CURRENT_DOCUMENT_SCHEMA_VERSION,
            project_id: self.identity.0.clone(),
            title: self.identity.1.clone(),
            description: self.identity.2.clone(),
            content: ProjectContent::Scene2d(self.editor.draft().clone()),
            run_settings: DocumentRunSettings::Scene2d(self.settings.clone()),
            dt_s: self.dt_s,
            max_steps: self.max_steps,
            data_provenance: DataProvenance::Simulated,
        }
    }
    fn start_file(&mut self, open: bool) {
        if self.io.is_some() {
            return;
        }
        let doc = self.document();
        let current = self.path.clone();
        let (tx, rx) = crossbeam_channel::bounded(1);
        match thread::Builder::new().name("physica-scene-file".into()).spawn(move||{
            let result=(||->Result<FileCompletion,String>{
                let mut dialog=rfd::FileDialog::new().add_filter("Physica scene",&["physica"]);
                if let Some(path)=&current {if let Some(parent)=path.parent(){dialog=dialog.set_directory(parent);}
if let Some(name)=path.file_name(){dialog=dialog.set_file_name(name.to_string_lossy());}}
                if open{
                    let Some(path)=dialog.pick_file()else{return Ok(FileCompletion::Cancelled)};
                    let document=physica_project::load_document(&path,&[]).map_err(|e|e.to_string())?;
                    if !matches!(document.content,ProjectContent::Scene2d(_)){return Err("Choose a scene document; built-in experiments open in Experiments.".into());}
                    Ok(FileCompletion::Opened(path,Box::new(document)))
                }else{
                    let Some(path)=dialog.set_file_name("scene.physica").save_file()else{return Ok(FileCompletion::Cancelled)};
                    physica_project::save_document_atomic(&path,&doc,&[]).map_err(|e|e.to_string())?;
                    Ok(FileCompletion::Saved(path))
                }
            })();let _=tx.send(result);
        }){Ok(_)=>self.io=Some(rx),Err(e)=>self.status=format!("Cannot start scene file operation: {e}")}
    }
    fn poll_file(&mut self) {
        let Some(rx) = &self.io else {
            return;
        };
        let result = match rx.try_recv() {
            Ok(x) => x,
            Err(crossbeam_channel::TryRecvError::Empty) => return,
            Err(_) => Err("Scene file worker stopped".into()),
        };
        self.io = None;
        match result {
            Ok(FileCompletion::Cancelled) => self.status = "File dialog cancelled".into(),
            Ok(FileCompletion::Exported(path, count)) => {
                self.status = format!("Exported {count} samples to {}", path.display());
            }
            Ok(FileCompletion::Saved(path)) => {
                self.status = format!("Saved {}", path.display());
                self.path = Some(path);
            }
            Ok(FileCompletion::Opened(path, doc)) => {
                let PhysicaDocument {
                    content,
                    run_settings,
                    dt_s,
                    max_steps,
                    project_id,
                    title,
                    description,
                    ..
                } = *doc;
                if let (ProjectContent::Scene2d(scene), DocumentRunSettings::Scene2d(settings)) =
                    (content, run_settings)
                {
                    match self.editor.replace_scene(scene) {
                        Ok(()) => {
                            // An opened document has its own initial conditions. Retire
                            // the old run so its state/recording cannot appear as this file.
                            self.runtime = None;
                            self.snapshot = None;
                            self.pending_activation = None;
                            self.show_run = false;
                            self.run_view = Default::default();
                            self.settings = settings;
                            self.dt_s = dt_s;
                            self.max_steps = max_steps;
                            self.identity = (project_id, title, description);
                            self.path = Some(path);
                            self.status = "Opened authored initial conditions".into();
                        }
                        Err(e) => self.status = e.to_string(),
                    }
                }
            }
            Err(e) => self.status = e,
        }
    }
    fn solver_settings(&self) -> physica_core::SceneSolverSettings2d {
        physica_core::SceneSolverSettings2d {
            substeps: self.settings.substeps,
            velocity_iterations: self.settings.velocity_iterations,
            position_iterations: self.settings.position_iterations,
            position_tolerance_m: self.settings.position_tolerance_m,
            velocity_tolerance_m_s: self.settings.velocity_tolerance_m_s,
            restitution_cutoff_m_s: self.settings.restitution_cutoff_m_s,
        }
    }
    fn command(&mut self, command: physica_runtime::SceneCommand) -> Option<u64> {
        let result = self.runtime.as_ref()?.try_command(command);
        match result {
            Ok(id) => Some(id),
            Err(e) => {
                self.status = format!("Scene worker: {e:?}; retry after pending work");
                None
            }
        }
    }
    fn activate(&mut self) {
        let scene = self.editor.draft().clone();
        let settings = self.solver_settings();
        if self.runtime.is_some() {
            self.pending_activation = self.command(physica_runtime::SceneCommand::Activate {
                scene,
                settings,
                dt_s: self.dt_s,
                max_steps: self.max_steps,
            });
        } else {
            match physica_runtime::spawn_scene_runtime(scene, settings, self.dt_s, self.max_steps) {
                Ok(handle) => {
                    self.runtime = Some(handle);
                    self.show_run = true;
                    self.status = "Activated scene; paused at initial conditions".into();
                }
                Err(e) => self.status = e.to_string(),
            }
        }
    }
    fn poll_runtime(&mut self) {
        if let Some(runtime) = &self.runtime {
            while let Ok(snapshot) = runtime.snapshots().try_recv() {
                self.snapshot = Some(snapshot);
            }
            while let Ok(event) = runtime.events().try_recv() {
                match event {
                    physica_runtime::SceneEvent::CommandFinished { request_id, result } => {
                        if self.pending_activation == Some(request_id) {
                            self.pending_activation = None;
                            if result.is_ok() {
                                self.show_run = true;
                            }
                        }
                        self.status = match result {
                            Ok(()) => "Scene command accepted".into(),
                            Err(e) => e,
                        };
                    }
                    physica_runtime::SceneEvent::Error(e) => self.status = e,
                }
            }
        }
        if let Some(receiver) = &self.recording {
            match receiver.try_recv() {
                Ok(run) => {
                    self.recording = None;
                    let (tx, rx) = crossbeam_channel::bounded(1);
                    match thread::Builder::new()
                        .name("physica-scene-export".into())
                        .spawn(move || {
                            let result = (|| -> Result<FileCompletion, String> {
                                let Some(path) = rfd::FileDialog::new()
                                    .add_filter("Scientific CSV", &["csv"])
                                    .set_file_name("scene.csv")
                                    .save_file()
                                else {
                                    return Ok(FileCompletion::Cancelled);
                                };
                                let settings = SceneRunSettings {
                                    solver_id: run.solver_id,
                                    solver_version: 1,
                                    substeps: run.settings.substeps,
                                    velocity_iterations: run.settings.velocity_iterations,
                                    position_iterations: run.settings.position_iterations,
                                    position_tolerance_m: run.settings.position_tolerance_m,
                                    velocity_tolerance_m_s: run.settings.velocity_tolerance_m_s,
                                    restitution_cutoff_m_s: run.settings.restitution_cutoff_m_s,
                                };
                                physica_project::save_scene_observations_csv(
                                    &path,
                                    &run.scene,
                                    &settings,
                                    run.dt_s,
                                    &run.build_version,
                                    &run.samples,
                                )
                                .map_err(|e| e.to_string())?;
                                Ok(FileCompletion::Exported(path, run.samples.len()))
                            })();
                            let _ = tx.send(result);
                        }) {
                        Ok(_) => self.io = Some(rx),
                        Err(e) => self.status = e.to_string(),
                    }
                }
                Err(crossbeam_channel::TryRecvError::Empty) => {}
                Err(_) => {
                    self.recording = None;
                    self.status = "Scene recording worker stopped".into();
                }
            }
        }
    }
    pub fn poll(&mut self) {
        self.poll_runtime();
        self.poll_file();
    }
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.heading("Planar scene");
            if ui
                .add_enabled(
                    self.io.is_none() && self.recording.is_none(),
                    egui::Button::new("Open scene"),
                )
                .clicked()
            {
                self.start_file(true);
            }
            if ui
                .add_enabled(
                    self.io.is_none() && self.recording.is_none(),
                    egui::Button::new("Save scene"),
                )
                .clicked()
            {
                self.start_file(false);
            }
            ui.label("dt [s]");
            ui.add(
                egui::DragValue::new(&mut self.dt_s)
                    .range(1e-6..=1.0)
                    .clamp_existing_to_range(false)
                    .speed(0.001),
            );
            ui.label("substeps");
            ui.add(egui::DragValue::new(&mut self.settings.substeps).range(1..=1024));
        });
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.pending_activation.is_none(),
                    egui::Button::new("Activate scene"),
                )
                .clicked()
            {
                self.activate();
            }
            if ui
                .add_enabled(self.runtime.is_some(), egui::Button::new("Run / Pause"))
                .clicked()
            {
                let running = self
                    .snapshot
                    .as_ref()
                    .is_some_and(|s| s.run_state == physica_runtime::RunState::Running);
                self.command(if running {
                    physica_runtime::SceneCommand::Pause
                } else {
                    physica_runtime::SceneCommand::Start
                });
            }
            if ui.button("Step").clicked() {
                self.command(physica_runtime::SceneCommand::StepOnce);
            }
            if ui.button("Reset run").clicked() {
                self.command(physica_runtime::SceneCommand::Reset);
            }
            if ui
                .add_enabled(
                    self.runtime.is_some() && self.io.is_none() && self.recording.is_none(),
                    egui::Button::new("Export full CSV"),
                )
                .clicked()
            {
                let (tx, rx) = crossbeam_channel::bounded(1);
                if self
                    .command(physica_runtime::SceneCommand::ReadObservations(tx))
                    .is_some()
                {
                    self.recording = Some(rx);
                }
            }
            ui.selectable_value(&mut self.show_run, false, "Initial scene");
            ui.selectable_value(&mut self.show_run, true, "Simulation");
        });
        egui::CollapsingHeader::new("Contact/constraint solver controls").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("velocity iterations");
                ui.add(egui::DragValue::new(&mut self.settings.velocity_iterations).range(1..=256));
                ui.label("position iterations");
                ui.add(egui::DragValue::new(&mut self.settings.position_iterations).range(1..=256));
                ui.label("position residual [m]");
                ui.add(egui::DragValue::new(&mut self.settings.position_tolerance_m).speed(1e-7));
                ui.label("velocity residual [m/s]");
                ui.add(egui::DragValue::new(&mut self.settings.velocity_tolerance_m_s).speed(1e-7));
                ui.label("restitution cutoff [m/s]");
                ui.add(
                    egui::DragValue::new(&mut self.settings.restitution_cutoff_m_s).speed(0.001),
                );
            });
        });
        ui.label(&self.status);
        ui.label(format!(
            "{} selected · {}",
            self.editor.selected_ids().len(),
            self.editor.status()
        ));
        if self.show_run {
            if let Some(snapshot) = &self.snapshot {
                ui.label(format!(
                    "Simulated t = {:.5} s · {:?} · {} samples · residual {:.3e} m / {:.3e} m/s",
                    snapshot.time_s,
                    snapshot.run_state,
                    snapshot.observation_count,
                    snapshot.diagnostics.maximum_position_residual_m,
                    snapshot.diagnostics.maximum_velocity_residual_m_s
                ));
            } else {
                ui.label("Activate the authored scene to start a run.");
            }
            self.run_view.ui(ui, self.snapshot.as_ref());
        } else {
            self.editor.ui(ui);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepted_open_retires_prior_run_and_failed_open_preserves_it() {
        let mut panel = SandboxPanel::default();
        panel.runtime = Some(
            physica_runtime::spawn_scene_runtime(
                panel.editor.draft().clone(),
                panel.solver_settings(),
                panel.dt_s,
                panel.max_steps,
            )
            .expect("run A"),
        );
        panel.show_run = true;
        let old = panel.editor.draft().clone();
        let mut invalid = panel.document();
        if let ProjectContent::Scene2d(scene) = &mut invalid.content {
            scene.bodies[0].mass_kg = f64::NAN;
        }
        let (tx, rx) = crossbeam_channel::bounded(1);
        tx.send(Ok(FileCompletion::Opened(
            PathBuf::from("invalid.physica"),
            Box::new(invalid),
        )))
        .expect("deliver");
        panel.io = Some(rx);
        panel.poll_file();
        assert_eq!(panel.editor.draft(), &old);
        assert!(panel.runtime.is_some());
        assert!(panel.show_run);
        assert!(panel.path.is_none());
        let mut accepted = panel.document();
        accepted.dt_s = 2.0;
        accepted.title = "Scene B".into();
        if let ProjectContent::Scene2d(scene) = &mut accepted.content {
            scene.bodies[1].position_m[0] = 0.5;
        }
        let (tx, rx) = crossbeam_channel::bounded(1);
        tx.send(Ok(FileCompletion::Opened(
            PathBuf::from("B.physica"),
            Box::new(accepted),
        )))
        .expect("deliver");
        panel.io = Some(rx);
        panel.poll_file();
        assert!(panel.runtime.is_none());
        assert!(panel.snapshot.is_none());
        assert!(panel.pending_activation.is_none());
        assert!(!panel.show_run);
        assert_eq!(panel.identity.1, "Scene B");
        assert_eq!(panel.dt_s, 2.0);
        assert_eq!(panel.editor.draft().bodies[1].position_m[0], 0.5);
        assert_eq!(panel.path, Some(PathBuf::from("B.physica")));
    }

    #[test]
    fn rendering_preserves_valid_loaded_timesteps_outside_drag_range() {
        let ctx = egui::Context::default();
        for dt in [1e-8_f64, 2.0] {
            let mut panel = SandboxPanel {
                dt_s: dt,
                ..Default::default()
            };
            let output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(737.0, 926.0),
                    )),
                    ..Default::default()
                },
                |ui| panel.ui(ui),
            );
            output.drop_without_applying_deltas();
            assert_eq!(panel.document().dt_s.to_bits(), dt.to_bits());
        }
    }
}
