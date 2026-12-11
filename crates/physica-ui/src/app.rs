use std::{collections::BTreeMap, path::PathBuf, sync::Arc, time::Duration};

use eframe::egui;
use physica_core::{DataProvenance, ModelMetadata, ParameterSet, SolverConfig, SolverMethod};
use physica_project::{PhysicaProject, load_supported, save_atomic, save_observations_csv_compact};
use physica_runtime::{
    RunState, RuntimeCommand, RuntimeEvent, SimulationSnapshot, spawn_runtime_with_solver,
};

use crate::{
    catalog::{self, Experiment},
    education_panel,
    plot_panel::PlotPanel,
    scene_view::SceneView,
    theme,
};

struct PendingConfiguration {
    request_id: u64,
    submitted: PhysicaProject,
    opened_path: Option<PathBuf>,
}

#[derive(Clone, Copy)]
enum FileAction {
    Open,
    Save,
    Csv,
}

impl FileAction {
    fn name(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::Save => "Save",
            Self::Csv => "CSV export",
        }
    }

    fn recovery(self) -> &'static str {
        match self {
            Self::Open => "Choose a valid .physica project and retry OPEN.",
            Self::Save => "Check the destination and permissions, then retry SAVE.",
            Self::Csv => "Check the destination and simulation worker, then retry CSV.",
        }
    }
}

enum FileCompletion {
    Cancelled,
    Opened(PathBuf, Box<PhysicaProject>),
    Saved(PathBuf),
    CsvDestination(PathBuf),
    Exported(PathBuf, usize),
}

type FileResult = Result<FileCompletion, String>;

enum FileOperation {
    Worker {
        action: FileAction,
        receiver: crossbeam_channel::Receiver<FileResult>,
    },
    ReadingObservations {
        request_id: u64,
        path: PathBuf,
        receiver: crossbeam_channel::Receiver<physica_runtime::RecordedRun>,
        acknowledged: bool,
    },
}

pub struct PhysicaApp {
    runtime: Option<physica_runtime::RuntimeHandle>,
    snapshot: Option<SimulationSnapshot>,
    scene: SceneView,
    plot: PlotPanel,
    scientific: crate::scientific_view::ScientificView,
    sandbox: crate::sandbox::SandboxPanel,
    show_sandbox: bool,
    solver: SolverConfig,
    model_metadata: Option<Arc<ModelMetadata>>,
    draft: BTreeMap<String, f64>,
    template: Option<Experiment>,
    dt_s: f64,
    max_steps: Option<u64>,
    parameter_dirty: bool,
    status: String,
    status_is_error: bool,
    project_path: Option<PathBuf>,
    project_id: String,
    project_title: String,
    project_description: String,
    pending_configuration: Option<PendingConfiguration>,
    file_operation: Option<FileOperation>,
    show_notes: bool,
}

impl PhysicaApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::with_context(&cc.egui_ctx)
    }

    fn with_context(ctx: &egui::Context) -> Self {
        theme::apply(ctx);
        let mut app = Self {
            runtime: None,
            snapshot: None,
            scene: SceneView::default(),
            plot: PlotPanel::default(),
            scientific: crate::scientific_view::ScientificView::new(),
            sandbox: crate::sandbox::SandboxPanel::default(),
            show_sandbox: false,
            solver: SolverConfig::default(),
            model_metadata: None,
            draft: BTreeMap::new(),
            template: None,
            dt_s: 0.01,
            max_steps: Some(20_000),
            parameter_dirty: false,
            status: String::new(),
            status_is_error: false,
            project_path: None,
            project_id: "pendulum-workbench".into(),
            project_title: "Nonlinear simple pendulum".into(),
            project_description: "Physica vertical-slice pendulum experiment".into(),
            pending_configuration: None,
            file_operation: None,
            show_notes: false,
        };
        app.select_experiment(Experiment::Pendulum);
        app
    }

    pub fn select_scene_editor(&mut self) {
        self.show_sandbox = true;
    }

    fn command(&mut self, command: RuntimeCommand) -> Option<u64> {
        if let Some(runtime) = &self.runtime {
            match runtime.try_command(command) {
                Ok(id) => return Some(id),
                Err(physica_runtime::CommandError::Busy) => {
                    self.set_error("Simulation command queue is busy; wait and retry.".into());
                }
                Err(physica_runtime::CommandError::Closed) => {
                    self.set_error(
                        "Simulation worker stopped; restart Physica to continue.".into(),
                    );
                }
            }
        } else {
            self.set_error("Simulation worker is unavailable; restart Physica to continue.".into());
        }
        None
    }

    fn set_error(&mut self, message: String) {
        self.status = message;
        self.status_is_error = true;
    }

    fn set_status(&mut self, message: impl Into<String>) {
        self.status = message.into();
        self.status_is_error = false;
    }

    fn drain_runtime(&mut self) {
        let Some(runtime) = &self.runtime else {
            return;
        };
        let mut latest_snapshot = None;
        let mut queued_events = Vec::new();
        while let Ok(snapshot) = runtime.snapshots().try_recv() {
            latest_snapshot = Some(snapshot);
        }
        while let Ok(event) = runtime.events().try_recv() {
            queued_events.push(event);
        }
        if let Some(snapshot) = latest_snapshot {
            self.accept_snapshot(snapshot);
        }
        for event in queued_events {
            self.handle_runtime_event(event);
        }
    }

    fn accept_snapshot(&mut self, snapshot: SimulationSnapshot) {
        // Authoring belongs to the draft and accepted project operations. The
        // worker acknowledges configuration before publishing its new snapshot,
        // so even a clean draft must not be restored from a queued older preview.
        self.snapshot = Some(snapshot);
    }

    fn handle_runtime_event(&mut self, event: RuntimeEvent) {
        match event {
            RuntimeEvent::CommandFinished { request_id, result } => {
                if self
                    .pending_configuration
                    .as_ref()
                    .is_some_and(|pending| pending.request_id == request_id)
                {
                    if let Some(pending) = self.pending_configuration.take() {
                        match result {
                            Ok(()) => {
                                if let Some(path) = pending.opened_path {
                                    self.accept_opened_project(path, pending.submitted);
                                } else {
                                    // Correlate success with the submitted draft, even if a
                                    // future caller changes values while the inspector is locked.
                                    self.parameter_dirty = self.current_parameters().as_ref()
                                        != Some(&pending.submitted.parameters)
                                        || self.dt_s != pending.submitted.dt_s
                                        || self.max_steps != pending.submitted.max_steps
                                        || self.solver != pending.submitted.solver;
                                    self.set_status(if self.parameter_dirty {
                                        "Submitted parameters applied; apply the newer draft to use it."
                                    } else {
                                        "Parameters applied · simulated data"
                                    });
                                }
                            }
                            Err(error) => self.set_error(format!(
                                "Configuration rejected: {error}. Edit parameters or retry OPEN."
                            )),
                        }
                    }
                    return;
                }
                if let Some(FileOperation::ReadingObservations {
                    request_id: pending_id,
                    acknowledged,
                    ..
                }) = self.file_operation.as_mut()
                    && *pending_id == request_id
                {
                    match result {
                        Ok(()) => *acknowledged = true,
                        Err(error) => {
                            self.file_operation = None;
                            self.file_error(FileAction::Csv, error);
                        }
                    }
                    return;
                }
                match result {
                    Ok(()) if !self.operation_pending() => {
                        self.set_status(format!("Command {request_id} applied · simulated data"))
                    }
                    Ok(()) => {}
                    Err(error) => self.set_error(error),
                }
            }
            RuntimeEvent::Error(error) => self.set_error(error),
            RuntimeEvent::Stopped => {
                self.pending_configuration = None;
                if matches!(
                    self.file_operation,
                    Some(FileOperation::ReadingObservations { .. })
                ) {
                    self.file_operation = None;
                }
                self.set_error("Simulation worker stopped; restart Physica to continue.".into());
            }
        }
    }

    fn operation_pending(&self) -> bool {
        self.pending_configuration.is_some() || self.file_operation.is_some()
    }

    fn require_idle(&mut self) -> bool {
        if self.pending_configuration.is_some() {
            self.set_error(
                "Configuration is awaiting the simulation worker; wait and retry.".into(),
            );
            false
        } else if self.file_operation.is_some() {
            self.set_error(
                "A file operation is in progress; finish or cancel its dialog if open, then retry."
                    .into(),
            );
            false
        } else {
            true
        }
    }

    fn current_parameters(&self) -> Option<ParameterSet> {
        ParameterSet::from_metadata(
            self.model_metadata.as_deref()?,
            self.draft.iter().map(|(id, value)| (id.clone(), *value)),
        )
        .ok()
    }

    fn apply_parameters(&mut self) {
        if !self.require_idle() {
            return;
        }
        let Some(submitted) = self.project() else {
            self.set_error(
                "Parameters are invalid or not ready; check the SI values and retry APPLY PARAMETERS."
                    .into(),
            );
            return;
        };
        let queued = self.command(RuntimeCommand::SetSolverConfiguration {
            parameters: submitted.parameters.clone(),
            dt_s: submitted.dt_s,
            max_steps: submitted.max_steps,
            solver: submitted.solver.clone(),
        });
        if let Some(id) = queued {
            self.pending_configuration = Some(PendingConfiguration {
                request_id: id,
                submitted,
                opened_path: None,
            });
            self.set_status("Applying parameters · simulated data");
        }
    }

    fn project(&self) -> Option<PhysicaProject> {
        let metadata = self.model_metadata.as_ref()?;
        let parameters = self.current_parameters()?;
        Some(PhysicaProject {
            format: "physica".into(),
            schema_version: physica_project::CURRENT_SCHEMA_VERSION,
            project_id: self.project_id.clone(),
            title: self.project_title.clone(),
            description: self.project_description.clone(),
            model_id: metadata.id.clone(),
            model_version: metadata.version,
            parameters,
            solver: self.solver.clone(),
            dt_s: self.dt_s,
            max_steps: self.max_steps,
            data_provenance: DataProvenance::Simulated,
        })
    }

    fn save_project(&mut self) {
        if !self.require_idle() {
            return;
        }
        let Some(model_metadata) = self.model_metadata.as_ref().map(Arc::clone) else {
            self.set_error(
                "Model metadata is not ready; wait for the simulation and retry SAVE.".into(),
            );
            return;
        };
        let Some(project) = self.project() else {
            self.set_error(
                "Cannot save these parameters; check the SI values and retry SAVE.".into(),
            );
            return;
        };
        let path = self.project_path.clone();
        let filename = if self.is_mechanics() {
            "mechanics.physica"
        } else if self.is_oscillator() {
            "oscillator.physica"
        } else {
            "pendulum.physica"
        };
        self.start_file_worker(FileAction::Save, "Saving project…", move || {
            let Some(path) = path.or_else(|| {
                rfd::FileDialog::new()
                    .add_filter("Physica project", &["physica"])
                    .set_file_name(filename)
                    .save_file()
            }) else {
                return Ok(FileCompletion::Cancelled);
            };
            save_atomic(&path, &project, &model_metadata).map_err(|error| error.to_string())?;
            Ok(FileCompletion::Saved(path))
        });
    }

    fn open_project(&mut self) {
        if !self.require_idle() {
            return;
        }
        self.start_file_worker(FileAction::Open, "Choose a project to open…", move || {
            let Some(path) = rfd::FileDialog::new()
                .add_filter("Physica project", &["physica"])
                .pick_file()
            else {
                return Ok(FileCompletion::Cancelled);
            };
            let models = catalog::supported_metadata().map_err(|error| error.to_string())?;
            let project = load_supported(&path, &models).map_err(|error| error.to_string())?;
            Ok(FileCompletion::Opened(path, Box::new(project)))
        });
    }

    fn accept_opened_project(&mut self, path: PathBuf, project: PhysicaProject) {
        self.accept_project(project);
        self.template = None;
        self.project_path = Some(path.clone());
        self.set_status(format!("Opened {} · simulated data", path.display()));
    }

    fn accept_project(&mut self, project: PhysicaProject) {
        self.draft = draft_values(&project.parameters);
        self.solver = project.solver;
        self.dt_s = project.dt_s;
        self.max_steps = project.max_steps;
        self.project_id = project.project_id;
        self.project_title = project.title;
        self.project_description = project.description;
        self.parameter_dirty = false;
    }

    fn is_mechanics(&self) -> bool {
        self.model_metadata.as_ref().is_some_and(|model| {
            physica_classical::MechanicsExperiment::ALL
                .iter()
                .any(|kind| kind.id() == model.id)
                || physica_classical::GravityExperiment::ALL
                    .iter()
                    .any(|kind| kind.id() == model.id)
                || physica_classical::RotationExperiment::ALL
                    .iter()
                    .any(|kind| kind.id() == model.id)
                || physica_classical::FrameExperiment::ALL
                    .iter()
                    .any(|kind| kind.id() == model.id)
        })
    }

    fn notes(&self, ui: &mut egui::Ui) {
        if self.is_mechanics() {
            if let Some(metadata) = &self.model_metadata {
                ui.heading(&metadata.title);
                ui.label(&metadata.description);
                for assumption in &metadata.assumptions {
                    ui.label(assumption);
                }
                for reference in &metadata.references {
                    ui.hyperlink(reference);
                }
            }
        } else {
            education_panel::show(ui, self.is_oscillator());
        }
    }

    fn is_oscillator(&self) -> bool {
        self.model_metadata
            .as_ref()
            .is_some_and(|model| model.id == physica_classical::OscillatorModel::ID)
    }

    // spawn_runtime constructs/validates the session and initial observations
    // synchronously. Nothing authored changes unless that candidate succeeds.
    fn replace_runtime(&mut self, project: &PhysicaProject) -> physica_core::Result<()> {
        let model = catalog::model_for(&project.model_id, project.model_version)?;
        project.validate(model.metadata())?;
        let model = model.with_parameters(project.parameters.clone())?;
        let metadata = Arc::new(model.metadata().clone());
        let candidate = spawn_runtime_with_solver(
            model,
            project.dt_s,
            project.max_steps,
            project.solver.clone(),
        )?;
        self.runtime = Some(candidate);
        self.snapshot = None;
        self.model_metadata = Some(metadata);
        self.scientific = crate::scientific_view::ScientificView::new();
        self.scene = SceneView::for_model(&project.model_id);
        self.plot.clear_session(&project.model_id);
        Ok(())
    }

    pub(crate) fn select_experiment(&mut self, experiment: Experiment) {
        if !self.require_idle() {
            return;
        }
        let result = experiment.project().and_then(|project| {
            self.replace_runtime(&project)?;
            Ok(project)
        });
        match result {
            Ok(project) => {
                self.accept_project(project);
                self.template = Some(experiment);
                self.project_path = None;
                self.set_status("Fresh paused experiment · simulated data");
            }
            Err(error) => self.set_error(format!(
                "Cannot create experiment: {error}. Choose a template and retry."
            )),
        }
    }

    fn apply_opened_project(&mut self, path: PathBuf, project: PhysicaProject) {
        let same_model = self.model_metadata.as_ref().is_some_and(|metadata| {
            metadata.id == project.model_id && metadata.version == project.model_version
        });
        if same_model {
            let queued = self.command(RuntimeCommand::SetSolverConfiguration {
                parameters: project.parameters.clone(),
                dt_s: project.dt_s,
                max_steps: project.max_steps,
                solver: project.solver.clone(),
            });
            if let Some(request_id) = queued {
                self.set_status(format!("Applying {} to the simulation…", path.display()));
                self.pending_configuration = Some(PendingConfiguration {
                    request_id,
                    submitted: project,
                    opened_path: Some(path),
                });
            }
        } else {
            match self.replace_runtime(&project) {
                Ok(()) => self.accept_opened_project(path, project),
                Err(error) => self.file_error(FileAction::Open, error.to_string()),
            }
        }
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.heading(
                egui::RichText::new("PHYSICA")
                    .monospace()
                    .color(theme::ACCENT),
            );
            ui.separator();
            if ui.available_width() > 400.0 {
                ui.label(
                    egui::RichText::new(&self.project_title)
                        .monospace()
                        .strong(),
                );
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!self.operation_pending(), egui::Button::new("CSV"))
                .on_hover_text("Full simulated recording; run-wide parameter/solver JSON is stored in the first data row (declared by column names).")
                .clicked()
            {
                self.export_csv();
            }
            if ui
                .add_enabled(!self.operation_pending(), egui::Button::new("OPEN"))
                .clicked()
            {
                self.open_project();
            }
            if ui
                .add_enabled(!self.operation_pending(), egui::Button::new("SAVE"))
                .clicked()
            {
                self.save_project();
            }
            ui.separator();
            let run_state = self.snapshot.as_ref().map(|snapshot| snapshot.run_state);
            if run_state == Some(RunState::Running) {
                if ui.button("PAUSE").clicked() {
                    self.command(RuntimeCommand::Pause);
                }
            } else if ui.button("RUN").clicked() {
                self.command(RuntimeCommand::Start);
            }
            if ui.button("STEP").clicked() {
                self.command(RuntimeCommand::StepOnce);
            }
            if ui.button("RESET").clicked() {
                self.command(RuntimeCommand::Reset);
            }
            if ui.button("NOTES").clicked() {
                self.show_notes = !self.show_notes;
            }
        });
    }

    fn export_csv(&mut self) {
        if !self.require_idle() {
            return;
        }
        self.start_file_worker(FileAction::Csv, "Choose CSV destination…", move || {
            Ok(rfd::FileDialog::new()
                .add_filter("Simulated observations", &["csv"])
                .set_file_name("physica-observations.csv")
                .save_file()
                .map_or(FileCompletion::Cancelled, FileCompletion::CsvDestination))
        });
    }

    fn start_file_worker(
        &mut self,
        action: FileAction,
        status: &str,
        task: impl FnOnce() -> FileResult + Send + 'static,
    ) {
        if !self.require_idle() {
            return;
        }
        let (sender, receiver) = crossbeam_channel::bounded(1);
        // rfd 0.18 supports background dialogs in a windowed application.
        // Neither dialogs nor disk/serialization work may occupy the egui thread.
        match std::thread::Builder::new()
            .name("physica-file".into())
            .spawn(move || {
                let _ = sender.send(task());
            }) {
            Ok(_) => {
                self.file_operation = Some(FileOperation::Worker { action, receiver });
                self.set_status(status);
            }
            Err(error) => self.file_error(action, format!("Cannot start file worker: {error}")),
        }
    }

    fn file_error(&mut self, action: FileAction, error: String) {
        self.set_error(format!(
            "{} failed: {error}. {}",
            action.name(),
            action.recovery()
        ));
    }

    fn poll_file_operation(&mut self) {
        let Some(operation) = self.file_operation.take() else {
            return;
        };
        match operation {
            FileOperation::Worker { action, receiver } => match receiver.try_recv() {
                Ok(Ok(FileCompletion::Cancelled)) => {
                    self.set_status(format!("{} cancelled; ready to retry.", action.name()));
                }
                Ok(Ok(FileCompletion::Saved(path))) => {
                    self.project_path = Some(path.clone());
                    self.set_status(format!("Saved {} · simulated data", path.display()));
                }
                Ok(Ok(FileCompletion::Opened(path, project))) => {
                    self.apply_opened_project(path, *project);
                }
                Ok(Ok(FileCompletion::CsvDestination(path))) => {
                    let (sender, receiver) = crossbeam_channel::bounded(1);
                    if let Some(request_id) = self.command(RuntimeCommand::ReadObservations(sender))
                    {
                        self.file_operation = Some(FileOperation::ReadingObservations {
                            request_id,
                            path,
                            receiver,
                            acknowledged: false,
                        });
                        self.set_status("Reading all retained scientific observations…");
                    }
                }
                Ok(Ok(FileCompletion::Exported(path, count))) => self.set_status(format!(
                    "Exported all {count} retained samples to {} · simulated data",
                    path.display()
                )),
                Ok(Err(error)) => self.file_error(action, error),
                Err(crossbeam_channel::TryRecvError::Empty) => {
                    self.file_operation = Some(FileOperation::Worker { action, receiver });
                }
                Err(crossbeam_channel::TryRecvError::Disconnected) => {
                    self.file_error(action, "File worker stopped without a result".into());
                }
            },
            FileOperation::ReadingObservations {
                request_id,
                path,
                receiver,
                acknowledged,
            } => {
                if !acknowledged {
                    self.file_operation = Some(FileOperation::ReadingObservations {
                        request_id,
                        path,
                        receiver,
                        acknowledged,
                    });
                    return;
                }
                match receiver.try_recv() {
                    Ok(run) => self.start_file_worker(
                        FileAction::Csv,
                        "Writing all retained simulated observations…",
                        move || {
                            save_observations_csv_compact(
                                &path,
                                &run.metadata,
                                &run.parameters,
                                &run.samples,
                            )
                            .map_err(|error| error.to_string())?;
                            Ok(FileCompletion::Exported(path, run.samples.len()))
                        },
                    ),
                    Err(crossbeam_channel::TryRecvError::Empty) => {
                        self.file_operation = Some(FileOperation::ReadingObservations {
                            request_id,
                            path,
                            receiver,
                            acknowledged,
                        });
                    }
                    Err(crossbeam_channel::TryRecvError::Disconnected) => self.file_error(
                        FileAction::Csv,
                        "Scientific observation reply was not delivered".into(),
                    ),
                }
            }
        }
    }

    fn inspector(&mut self, ui: &mut egui::Ui) {
        theme::section_heading(ui, "Experiment library");
        let mut selected = self.template;
        ui.add_enabled_ui(!self.operation_pending(), |ui| {
            egui::ComboBox::from_id_salt("experiment-template")
                .selected_text(self.template.map_or("Opened project", Experiment::title))
                .show_ui(ui, |ui| {
                    for experiment in Experiment::ALL {
                        ui.selectable_value(&mut selected, Some(experiment), experiment.title());
                    }
                });
            if ui
                .add_enabled(selected.is_some(), egui::Button::new("NEW FROM TEMPLATE"))
                .clicked()
                && let Some(experiment) = selected
            {
                self.select_experiment(experiment);
            }
        });
        if selected != self.template
            && let Some(experiment) = selected
        {
            self.select_experiment(experiment);
        }
        theme::section_heading(ui, "Parameters · SI canonical");
        if let Some(metadata) = self.model_metadata.as_ref() {
            ui.label(&metadata.title);
        }
        ui.add_space(4.0);
        ui.add_enabled_ui(!self.operation_pending(), |ui| {
            if let Some(metadata) = self.model_metadata.as_ref() {
                for spec in &metadata.parameters {
                    if let Some(value) = self.draft.get_mut(&spec.id) {
                        self.parameter_dirty |= parameter_control(
                            ui,
                            &spec.label,
                            &spec.unit,
                            value,
                            spec.min_si.unwrap_or(-f64::MAX)..=spec.max_si.unwrap_or(f64::MAX),
                            &spec.description,
                        );
                    }
                }
            }
            theme::section_heading(ui, "Numerical method");
            let model = self.model_metadata.as_ref().and_then(|metadata|
                catalog::model_for(&metadata.id, metadata.version).ok())
                .and_then(|model| self.current_parameters().and_then(|parameters|model.with_parameters(parameters).ok()));
            egui::ComboBox::from_id_salt("solver-method")
                .selected_text(self.solver.method.label()).show_ui(ui, |ui| {
                    for method in SolverMethod::ALL {
                        let supported=model.as_ref().is_some_and(|model|physica_runtime::solver_is_supported(&**model,method));
                        ui.add_enabled_ui(supported, |ui| {
                            self.parameter_dirty |= ui.selectable_value(&mut self.solver.method,method,method.label()).changed();
                        });
                    }
                });
            if self.solver.method == SolverMethod::AdaptiveRk45 {
                for (label,value) in [("Relative tolerance",&mut self.solver.relative_tolerance),
                    ("Absolute tolerance (SI)",&mut self.solver.absolute_tolerance)] {
                    ui.horizontal(|ui|{ ui.label(label); self.parameter_dirty |= ui.add(egui::DragValue::new(value)
                        .range(1e-300..=1.0).clamp_existing_to_range(false).speed(1e-9)
                        .custom_formatter(|value, _| format!("{value:.3e}"))).changed(); });
                }
                ui.weak("Internal error-controlled steps; output interval stays uniform. Absolute tolerances use each component's SI unit.");
                let mut per_component = self.solver.component_tolerances.is_some();
                if ui.checkbox(&mut per_component, "Set tolerance for each state component").changed() {
                    self.solver.component_tolerances = if per_component {
                        self.model_metadata.as_ref().map(|metadata| vec![self.solver.absolute_tolerance; metadata.state.len()])
                    } else {
                        None
                    };
                    self.parameter_dirty = true;
                }
                if let (Some(metadata), Some(tolerances)) = (&self.model_metadata, &mut self.solver.component_tolerances) {
                    for (component, tolerance) in metadata.state.iter().zip(tolerances) {
                        ui.horizontal(|ui| {
                            ui.label(&component.label);
                            self.parameter_dirty |= ui.add(egui::DragValue::new(tolerance)
                                .range(1e-300..=f64::MAX).clamp_existing_to_range(false).speed(1e-9)
                                .custom_formatter(|value, _| format!("{value:.3e}"))).changed();
                            ui.label(&component.unit);
                        });
                    }
                }
            }

            ui.horizontal(|ui| {
                ui.label("Output interval");
                if ui
                    .add(
                        egui::DragValue::new(&mut self.dt_s)
                            .range(0.00001..=1.0)
                            .clamp_existing_to_range(false)
                            .speed(0.001),
                    )
                    .changed()
                {
                    self.parameter_dirty = true;
                }
                ui.label("s");
            });
            let mut limited = self.max_steps.is_some();
            if ui
                .checkbox(&mut limited, "Limit simulation steps")
                .changed()
            {
                // A default is chosen only when the user explicitly enables the limit.
                // Loading, rendering, applying and saving preserve None exactly.
                self.max_steps = limited.then_some(20_000);
                self.parameter_dirty = true;
            }
            if let Some(max_steps) = &mut self.max_steps {
                ui.horizontal(|ui| {
                    ui.label("Maximum steps");
                    self.parameter_dirty |= ui
                        .add(
                            egui::DragValue::new(max_steps)
                                .range(1..=u64::MAX)
                                .clamp_existing_to_range(false),
                        )
                        .changed();
                });
            } else {
                theme::muted(ui, "No step limit; recording memory limits still apply.");
            }
            if self.parameter_dirty && ui.button("APPLY PARAMETERS").clicked() {
                self.apply_parameters();
            }
        });
        if self.operation_pending() {
            ui.spinner();
            theme::muted(ui, "Parameters unlock when the pending operation finishes.");
        }
        theme::section_heading(ui, "Run status");
        let (time, state, count) = self
            .snapshot
            .as_ref()
            .map(|snapshot| {
                (
                    snapshot.time_s,
                    format!("{:?}", snapshot.run_state).to_uppercase(),
                    snapshot.observation_count,
                )
            })
            .unwrap_or((0.0, "STARTING".into(), 0));
        ui.monospace(format!("t = {time:.5} s"));
        ui.monospace(format!("state = {state}"));
        ui.monospace(format!("samples = {count}"));
        if let Some(snapshot) = &self.snapshot {
            let diag = &snapshot.solver_diagnostics;
            ui.monospace(format!(
                "last step: {} accepted / {} rejected",
                diag.accepted_substeps, diag.rejected_substeps
            ));
            if let Some(error) = diag.scaled_local_error {
                ui.monospace(format!("scaled local estimate = {error:.3e}"));
            }
        }
        let status_color = if self.status_is_error {
            theme::ERROR
        } else {
            theme::MUTED
        };
        ui.colored_label(status_color, &self.status);
        theme::muted(
            ui,
            "Space: run/pause · →: step\nCtrl+S: save · Ctrl+O: open\nCtrl+Shift+E: export CSV",
        );
    }
}

fn parameter_control(
    ui: &mut egui::Ui,
    label: &str,
    unit: &str,
    value: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    description: &str,
) -> bool {
    ui.horizontal(|ui| {
        ui.label(label).on_hover_text(description);
        let speed = if *value == 0.0 {
            0.01
        } else {
            value.abs() * 0.01
        };
        let changed = ui
            .add(
                egui::DragValue::new(value)
                    .range(range)
                    .clamp_existing_to_range(false)
                    .speed(speed)
                    .custom_formatter(|value, _| {
                        if value != 0.0 && (value.abs() < 1e-3 || value.abs() >= 1e6) {
                            format!("{value:e}")
                        } else {
                            value.to_string()
                        }
                    }),
            )
            .changed();
        ui.colored_label(theme::MUTED, unit);
        changed
    })
    .inner
}

fn draft_values(parameters: &ParameterSet) -> BTreeMap<String, f64> {
    parameters
        .iter()
        .map(|(id, value)| (id.to_owned(), value.value_si))
        .collect()
}

fn consume_exact_key(
    input: &mut egui::InputState,
    modifiers: egui::Modifiers,
    key: egui::Key,
) -> bool {
    let mut consumed = false;
    input.events.retain(|event| {
        let matches = matches!(event, egui::Event::Key {
            key: event_key, modifiers: event_modifiers, pressed: true, ..
        } if *event_key == key && event_modifiers.matches_exact(modifiers));
        consumed |= matches;
        !matches
    });
    consumed
}

impl PhysicaApp {
    fn show(&mut self, ui: &mut egui::Ui) {
        self.drain_runtime();
        self.poll_file_operation();
        self.sandbox.poll();
        if ui.input_mut(|input| consume_exact_key(input, egui::Modifiers::COMMAND, egui::Key::E)) {
            self.show_sandbox = !self.show_sandbox;
        }
        if self.show_sandbox {
            ui.ctx().request_repaint_after(Duration::from_millis(16));
            egui::CentralPanel::default().show(ui, |ui| {
                if ui.button("← Experiments").clicked() {
                    self.show_sandbox = false;
                }
                self.sandbox.ui(ui);
            });
            return;
        }
        if !ui.ctx().egui_wants_keyboard_input() {
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Space)) {
                let running = self
                    .snapshot
                    .as_ref()
                    .is_some_and(|s| s.run_state == RunState::Running);
                self.command(if running {
                    RuntimeCommand::Pause
                } else {
                    RuntimeCommand::Start
                });
            }
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight)) {
                self.command(RuntimeCommand::StepOnce);
            }
        }
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) {
            self.save_project();
        }
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::O)) {
            self.open_project();
        }
        if ui.input_mut(|input| {
            consume_exact_key(
                input,
                egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                egui::Key::E,
            )
        }) {
            self.export_csv();
        }
        ui.ctx().request_repaint_after(Duration::from_millis(16));
        egui::Panel::top("top-bar")
            .frame(egui::Frame::NONE.fill(theme::SURFACE).inner_margin(10.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("SCENE EDITOR").clicked() {
                        self.show_sandbox = true;
                    }
                    ui.label("Ctrl+E");
                });
                self.top_bar(ui);
            });
        egui::Panel::bottom("analysis")
            .resizable(true)
            .default_size(330.0)
            .show(ui, |ui| {
                if self.is_mechanics() {
                    self.scientific.plot(ui, self.snapshot.as_ref());
                } else {
                    self.plot.ui(ui, self.snapshot.as_ref());
                }
            });
        egui::Panel::left("inspector")
            .resizable(true)
            .default_size(275.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.inspector(ui));
            });
        if ui.available_width() >= 900.0 {
            egui::Panel::right("education")
                .resizable(true)
                .default_size(285.0)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| self.notes(ui));
                });
        }
        if self.show_notes {
            let mut notes_open = self.show_notes;
            egui::Window::new("Model notes")
                .open(&mut notes_open)
                .default_width(320.0)
                .show(ui.ctx(), |ui| self.notes(ui));
            self.show_notes = notes_open;
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(theme::BG).inner_margin(8.0))
            .show(ui, |ui| {
                if self.is_mechanics() {
                    self.scientific.scene(ui, self.snapshot.as_ref());
                } else {
                    self.scene.ui(ui, self.snapshot.as_ref());
                }
            });
    }
}

impl eframe::App for PhysicaApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaptive_tolerances_survive_an_inspector_frame() {
        let (ctx, mut app) = ready_app();
        app.solver = SolverConfig {
            method: SolverMethod::AdaptiveRk45,
            relative_tolerance: 0.7,
            absolute_tolerance: 1e-15,
            component_tolerances: None,
        };
        let expected = app.solver.clone();
        ctx.run_ui(egui::RawInput::default(), |ui| app.inspector(ui))
            .drop_without_applying_deltas();
        assert_eq!(
            app.solver, expected,
            "painting must not clamp saved solver controls"
        );
    }

    fn ready_app() -> (egui::Context, PhysicaApp) {
        let ctx = egui::Context::default();
        let mut app = PhysicaApp::with_context(&ctx);
        app.snapshot = Some(
            app.runtime
                .as_ref()
                .expect("runtime")
                .snapshots()
                .recv_timeout(Duration::from_secs(2))
                .expect("initial snapshot"),
        );
        (ctx, app)
    }

    fn receive_initial(app: &mut PhysicaApp) {
        app.snapshot = Some(
            app.runtime
                .as_ref()
                .expect("runtime")
                .snapshots()
                .recv_timeout(Duration::from_secs(2))
                .expect("new session snapshot"),
        );
    }

    fn recording(app: &PhysicaApp) -> physica_runtime::RecordedRun {
        let (sender, receiver) = crossbeam_channel::bounded(1);
        app.runtime
            .as_ref()
            .expect("worker")
            .try_command(RuntimeCommand::ReadObservations(sender))
            .expect("read queued");
        let run = receiver
            .recv_timeout(Duration::from_secs(2))
            .expect("full recording");
        assert!(matches!(
            receive_ack(app),
            RuntimeEvent::CommandFinished { result: Ok(()), .. }
        ));
        run
    }

    fn receive_ack(app: &PhysicaApp) -> RuntimeEvent {
        app.runtime
            .as_ref()
            .expect("runtime")
            .events()
            .recv_timeout(Duration::from_secs(2))
            .expect("runtime acknowledgement")
    }

    fn finish_file_worker(app: &mut PhysicaApp) {
        assert!(matches!(
            app.file_operation,
            Some(FileOperation::Worker { .. })
        ));
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        loop {
            {
                let Some(FileOperation::Worker { receiver, .. }) = &app.file_operation else {
                    return;
                };
                // Readiness can be spurious; poll consumes the result under one deadline.
                let mut select = crossbeam_channel::Select::new();
                select.recv(receiver);
                select
                    .ready_deadline(deadline)
                    .expect("file completion ready");
            }
            app.poll_file_operation();
        }
    }

    fn deliver_file_result(app: &mut PhysicaApp, action: FileAction, result: FileResult) {
        assert!(!app.operation_pending());
        let (sender, receiver) = crossbeam_channel::bounded(1);
        assert!(sender.send(result).is_ok());
        app.file_operation = Some(FileOperation::Worker { action, receiver });
        app.poll_file_operation();
    }

    fn load_without_dialog(app: &mut PhysicaApp, path: PathBuf) {
        app.start_file_worker(FileAction::Open, "Loading test project…", move || {
            let models = catalog::supported_metadata().map_err(|error| error.to_string())?;
            let project = load_supported(&path, &models).map_err(|error| error.to_string())?;
            Ok(FileCompletion::Opened(path, Box::new(project)))
        });
        finish_file_worker(app);
    }

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            static SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            loop {
                let index = SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let path = std::env::temp_dir()
                    .join(format!("physica-ui-files-{}-{index}", std::process::id()));
                match std::fs::create_dir(&path) {
                    Ok(()) => return Self(path),
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    Err(error) => panic!("cannot create test directory: {error}"),
                }
            }
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            if let Ok(entries) = std::fs::read_dir(&self.0) {
                for entry in entries.flatten() {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
            let _ = std::fs::remove_dir(&self.0);
        }
    }

    #[test]
    fn workbench_renders_narrow_and_wide_and_configuration_reaches_worker() {
        let (ctx, mut app) = ready_app();
        for width in [717.0, 1488.0] {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 926.0),
                )),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| app.show(ui));
            assert!(!output.shapes.is_empty());
            output.textures_delta.clear();
        }
        app.draft.insert("length".into(), 2.0);
        app.dt_s = 0.005;
        app.parameter_dirty = true;
        app.apply_parameters();
        let runtime = app.runtime.as_ref().expect("runtime");
        let event = runtime
            .events()
            .recv_timeout(Duration::from_secs(2))
            .expect("ack");
        assert!(matches!(
            event,
            RuntimeEvent::CommandFinished { result: Ok(()), .. }
        ));
        // A read command is ordered after the configuration by the worker.
        let (tx, rx) = crossbeam_channel::bounded(1);
        runtime
            .try_command(RuntimeCommand::ReadObservations(tx))
            .expect("read");
        let run = rx
            .recv_timeout(Duration::from_secs(2))
            .expect("recorded run");
        assert_eq!(run.parameters.get("length"), Some(2.0));
        assert_eq!(run.metadata.dt_s, 0.005);
        assert_eq!(run.samples.len(), 1);
        app.handle_runtime_event(event);
        assert!(!app.parameter_dirty);
        assert!(!app.operation_pending());
    }

    #[test]
    fn delayed_configuration_ack_preserves_newer_draft_and_blocks_other_operations() {
        let (_, mut app) = ready_app();
        app.draft.insert("length".into(), 2.0);
        app.parameter_dirty = true;
        app.apply_parameters();
        let request_id = app
            .pending_configuration
            .as_ref()
            .expect("pending")
            .request_id;
        let delayed_ack = receive_ack(&app);
        assert!(app.parameter_dirty, "enqueue is not success");

        // None of these entry points may enqueue another operation or open a dialog.
        app.apply_parameters();
        app.open_project();
        app.save_project();
        app.export_csv();
        app.select_experiment(Experiment::Driven);
        assert_eq!(
            app.pending_configuration
                .as_ref()
                .expect("pending")
                .request_id,
            request_id
        );
        assert!(app.file_operation.is_none());

        // The inspector is disabled, but future programmatic edits must also be safe.
        app.draft.insert("length".into(), 3.0);
        app.dt_s = 0.003;
        app.max_steps = None;
        app.handle_runtime_event(RuntimeEvent::CommandFinished {
            request_id: request_id + 100,
            result: Ok(()),
        });
        assert!(app.pending_configuration.is_some());
        app.handle_runtime_event(delayed_ack);
        app.drain_runtime();
        assert!(app.pending_configuration.is_none());
        assert!(app.parameter_dirty);
        assert_eq!(app.draft.get("length"), Some(&3.0));
        assert_eq!(app.dt_s, 0.003);
        assert_eq!(app.max_steps, None);
        assert!(app.status.contains("newer draft"));

        app.apply_parameters();
        app.handle_runtime_event(receive_ack(&app));
        assert!(!app.parameter_dirty);
        assert!(!app.operation_pending());
    }

    #[test]
    fn rejected_configuration_keeps_draft_available_for_correction() {
        let (_, mut app) = ready_app();
        app.draft.insert("length".into(), 2.0);
        app.dt_s = -0.01;
        app.parameter_dirty = true;
        app.apply_parameters();
        let event = receive_ack(&app);
        assert!(matches!(
            event,
            RuntimeEvent::CommandFinished { result: Err(_), .. }
        ));
        app.handle_runtime_event(event);
        app.drain_runtime();
        assert!(!app.operation_pending());
        assert!(app.parameter_dirty);
        assert_eq!(app.draft.get("length"), Some(&2.0));
        assert_eq!(app.dt_s, -0.01);
        assert!(app.status_is_error);
        assert!(app.status.contains("Edit parameters"));
    }

    #[test]
    fn pending_file_worker_allows_frames_and_only_one_operation() {
        let (ctx, mut app) = ready_app();
        let ui_thread = std::thread::current().id();
        let (started_sender, started_receiver) = crossbeam_channel::bounded(1);
        let (release_sender, release_receiver) = crossbeam_channel::bounded(1);
        app.start_file_worker(
            FileAction::Save,
            "Waiting for test file operation…",
            move || {
                let _ = started_sender.send(std::thread::current().id());
                release_receiver
                    .recv_timeout(Duration::from_secs(10))
                    .map_err(|error| error.to_string())?;
                Ok(FileCompletion::Cancelled)
            },
        );
        assert_ne!(
            started_receiver
                .recv_timeout(Duration::from_secs(2))
                .expect("file thread started"),
            ui_thread
        );
        let draft = app.project().expect("draft");
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| app.show(ui));
        assert!(!output.shapes.is_empty());
        output.textures_delta.clear();
        assert!(app.file_operation.is_some());
        assert_eq!(app.project().expect("unchanged draft"), draft);

        app.open_project();
        app.save_project();
        app.export_csv();
        app.apply_parameters();
        app.select_experiment(Experiment::Driven);
        let (unexpected_sender, unexpected_receiver) = crossbeam_channel::bounded(1);
        app.start_file_worker(FileAction::Open, "Must not start", move || {
            let _ = unexpected_sender.send(());
            Ok(FileCompletion::Cancelled)
        });
        assert!(matches!(
            app.file_operation,
            Some(FileOperation::Worker {
                action: FileAction::Save,
                ..
            })
        ));
        assert!(unexpected_receiver.try_recv().is_err());
        assert!(app.pending_configuration.is_none());
        release_sender.send(()).expect("release file thread");
        finish_file_worker(&mut app);
        assert!(!app.operation_pending());
        assert!(!app.status_is_error);
        assert!(app.status.contains("cancelled"));
    }

    #[test]
    fn file_poll_handles_empty_error_cancel_and_disconnection_without_losing_project() {
        let (_, mut app) = ready_app();
        app.project_path = Some(PathBuf::from("original.physica"));
        app.draft.insert("length".into(), 2.5);
        app.parameter_dirty = true;
        let draft = app.project().expect("draft");
        let (sender, receiver) = crossbeam_channel::bounded(1);
        app.file_operation = Some(FileOperation::Worker {
            action: FileAction::Save,
            receiver,
        });
        app.poll_file_operation();
        assert!(app.operation_pending());
        assert!(sender.send(Err("disk full".into())).is_ok());
        app.poll_file_operation();
        assert!(!app.operation_pending());
        assert!(app.status_is_error);
        assert!(app.status.contains("disk full"));
        assert!(app.status.contains("retry SAVE"));

        for action in [FileAction::Open, FileAction::Save, FileAction::Csv] {
            deliver_file_result(&mut app, action, Ok(FileCompletion::Cancelled));
            assert!(!app.operation_pending());
            assert!(!app.status_is_error);
            assert!(app.status.contains("cancelled"));
        }
        let (sender, receiver) = crossbeam_channel::bounded(1);
        drop(sender);
        app.file_operation = Some(FileOperation::Worker {
            action: FileAction::Open,
            receiver,
        });
        app.poll_file_operation();
        assert!(!app.operation_pending());
        assert!(app.status_is_error);
        assert!(app.status.contains("retry OPEN"));
        assert_eq!(app.project_path, Some(PathBuf::from("original.physica")));
        assert_eq!(app.project().expect("preserved draft"), draft);
        assert!(app.parameter_dirty);
    }

    #[test]
    fn open_ack_and_save_known_path_preserve_identity_and_optional_step_limit() {
        let directory = TestDirectory::new();
        let (ctx, mut app) = ready_app();
        for (index, max_steps) in [None, Some(37), Some(u64::MAX - 1)].into_iter().enumerate() {
            let previous_path = app.project_path.clone();
            let previous_draft = app.project().expect("previous draft");
            let path = directory.0.join(format!("project-{index}.physica"));
            let mut project = previous_draft.clone();
            project.project_id = format!("external-{index}");
            project.title = format!("Simulated маятник {index}");
            project.description = "Imported description\nPreserve on save.".into();
            project.max_steps = max_steps;
            project.dt_s = 0.005;
            project
                .parameters
                .set_from_metadata(
                    &app.snapshot.as_ref().expect("snapshot").model_metadata,
                    "length",
                    500.0 + index as f64,
                )
                .expect("valid length outside the inspector's drag range");
            let metadata = Arc::clone(&app.snapshot.as_ref().expect("snapshot").model_metadata);
            save_atomic(&path, &project, &metadata).expect("external project");
            load_without_dialog(&mut app, path.clone());
            assert!(app.pending_configuration.is_some());
            assert_eq!(app.project_path, previous_path);
            assert_eq!(app.project().expect("not yet applied"), previous_draft);
            assert!(!app.status.starts_with("Opened"));
            app.handle_runtime_event(receive_ack(&app));
            assert_eq!(app.project_path, Some(path.clone()));
            assert_eq!(app.project().expect("opened project"), project);
            assert!(!app.parameter_dirty);
            assert!(app.status.starts_with("Opened"));

            // Rendering must not clamp loaded values or replace None with a default.
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| app.inspector(ui));
            output.textures_delta.clear();
            assert_eq!(app.project().expect("rendered project"), project);
            app.save_project();
            assert!(app.file_operation.is_some());
            assert!(!app.status.starts_with("Saved"));
            finish_file_worker(&mut app);
            assert!(!app.operation_pending());
            assert!(!app.status_is_error, "{}", app.status);
            assert!(app.status.starts_with("Saved"));
            assert_eq!(
                physica_project::load(&path, &metadata).expect("saved project"),
                project
            );
        }
    }

    #[test]
    fn failed_open_configuration_and_unavailable_worker_preserve_path_and_draft() {
        let directory = TestDirectory::new();
        let (_, mut app) = ready_app();
        app.project_path = Some(PathBuf::from("original.physica"));
        app.draft.insert("length".into(), 3.0);
        app.parameter_dirty = true;
        let original = app.project().expect("original draft");
        let mut project = original.clone();
        let metadata = Arc::clone(&app.snapshot.as_ref().expect("snapshot").model_metadata);
        project
            .parameters
            .set_from_metadata(&metadata, "bob_mass", f64::MAX)
            .expect("finite mass");
        project
            .parameters
            .set_from_metadata(&metadata, "length", 1000.0)
            .expect("finite length");
        let path = directory.0.join("overflow-energy.physica");
        // The project DTO is valid; constructing its initial observation fails.
        save_atomic(&path, &project, &metadata).expect("valid project document");
        load_without_dialog(&mut app, path.clone());
        let event = receive_ack(&app);
        assert!(matches!(
            event,
            RuntimeEvent::CommandFinished { result: Err(_), .. }
        ));
        app.handle_runtime_event(event);
        assert!(!app.operation_pending());
        assert!(app.status_is_error);
        assert_eq!(app.project_path, Some(PathBuf::from("original.physica")));
        assert_eq!(app.project().expect("preserved draft"), original);
        assert!(app.parameter_dirty);

        drop(app.runtime.take());
        deliver_file_result(
            &mut app,
            FileAction::Open,
            Ok(FileCompletion::Opened(path, Box::new(project))),
        );
        assert!(!app.operation_pending());
        assert!(app.status_is_error);
        assert!(app.status.contains("restart Physica"));
        assert_eq!(app.project_path, Some(PathBuf::from("original.physica")));
        assert_eq!(app.project().expect("preserved draft"), original);
    }

    #[test]
    fn failed_save_known_path_can_retry_without_dialog_or_draft_loss() {
        let directory = TestDirectory::new();
        let (_, mut app) = ready_app();
        app.max_steps = None;
        app.parameter_dirty = true;
        let draft = app.project().expect("draft");
        let missing_parent = directory.0.join("missing").join("project.physica");
        app.project_path = Some(missing_parent.clone());
        app.save_project();
        finish_file_worker(&mut app);
        assert!(!app.operation_pending());
        assert!(app.status_is_error);
        assert!(app.status.contains("retry SAVE"));
        assert_eq!(app.project_path, Some(missing_parent));
        assert_eq!(app.project().expect("preserved draft"), draft);

        let path = directory.0.join("retry.physica");
        app.project_path = Some(path.clone());
        app.save_project();
        finish_file_worker(&mut app);
        assert!(!app.operation_pending());
        assert!(!app.status_is_error, "{}", app.status);
        assert!(app.status.starts_with("Saved"));
        assert!(app.parameter_dirty, "saving does not apply a runtime draft");
        let metadata = &app.snapshot.as_ref().expect("snapshot").model_metadata;
        assert_eq!(
            physica_project::load(&path, metadata).expect("retried save"),
            draft
        );
    }

    #[test]
    fn csv_waits_for_read_ack_and_exports_full_recording_instead_of_stale_ui_snapshot() {
        let directory = TestDirectory::new();
        let (_, mut app) = ready_app();
        for _ in 0..12 {
            app.command(RuntimeCommand::StepOnce).expect("step queued");
            assert!(matches!(
                receive_ack(&app),
                RuntimeEvent::CommandFinished { result: Ok(()), .. }
            ));
        }
        assert_eq!(
            app.snapshot
                .as_ref()
                .expect("stale snapshot")
                .observation_count,
            1
        );
        let path = directory.0.join("observations.csv");
        deliver_file_result(
            &mut app,
            FileAction::Csv,
            Ok(FileCompletion::CsvDestination(path.clone())),
        );
        let event = receive_ack(&app);
        app.poll_file_operation();
        assert!(matches!(
            app.file_operation,
            Some(FileOperation::ReadingObservations {
                acknowledged: false,
                ..
            })
        ));
        assert!(!path.exists(), "no write before runtime acknowledgement");
        assert!(!app.status.starts_with("Exported"));
        app.handle_runtime_event(event);
        app.poll_file_operation();
        assert!(matches!(
            app.file_operation,
            Some(FileOperation::Worker { .. })
        ));
        assert!(!app.status.starts_with("Exported"));
        finish_file_worker(&mut app);
        assert!(!app.operation_pending());
        assert!(!app.status_is_error, "{}", app.status);
        assert!(app.status.contains("all 13 retained samples"));
        assert!(app.status.contains("simulated data"));
        let csv = std::fs::read_to_string(&path).expect("CSV output");
        assert_eq!(
            csv.lines()
                .filter(|line| line.contains(",\"angle\","))
                .count(),
            13
        );
        assert!(csv.contains("\"0.12\",\"angle\""));
        assert!(csv.contains("\"simulated\""));
    }

    #[test]
    fn csv_read_failure_releases_operation_for_retry() {
        let (_, mut app) = ready_app();
        let (sender, receiver) = crossbeam_channel::bounded(1);
        app.file_operation = Some(FileOperation::ReadingObservations {
            request_id: 77,
            path: PathBuf::from("unused.csv"),
            receiver,
            acknowledged: false,
        });
        app.handle_runtime_event(RuntimeEvent::CommandFinished {
            request_id: 78,
            result: Ok(()),
        });
        assert!(matches!(
            app.file_operation,
            Some(FileOperation::ReadingObservations {
                acknowledged: false,
                ..
            })
        ));
        app.handle_runtime_event(RuntimeEvent::CommandFinished {
            request_id: 77,
            result: Err("observation request rejected".into()),
        });
        assert!(!app.operation_pending());
        assert!(app.status_is_error);
        assert!(app.status.contains("retry CSV"));

        drop(sender);
        let (sender, receiver) = crossbeam_channel::bounded(1);
        drop(sender);
        app.file_operation = Some(FileOperation::ReadingObservations {
            request_id: 79,
            path: PathBuf::from("unused.csv"),
            receiver,
            acknowledged: true,
        });
        app.poll_file_operation();
        assert!(!app.operation_pending());
        assert!(app.status_is_error);
        assert!(app.status.contains("not delivered"));
    }

    #[test]
    fn every_template_creates_a_paused_real_worker_and_renders_narrow_and_wide() {
        let (ctx, mut app) = ready_app();
        for experiment in Experiment::ALL {
            app.project_path = Some(PathBuf::from("previous.physica"));
            app.select_experiment(experiment);
            assert!(!app.status_is_error, "{}", app.status);
            assert!(app.project_path.is_none());
            assert_eq!(app.template, Some(experiment));
            let expected = experiment.project().expect("template");
            assert_eq!(app.project().expect("authoring draft"), expected);
            receive_initial(&mut app);
            let snapshot = app.snapshot.as_ref().expect("snapshot");
            assert_eq!(snapshot.run_state, RunState::Paused);
            assert_eq!(snapshot.time_s, 0.0);
            assert_eq!(snapshot.observation_count, 1);
            assert_eq!(snapshot.metadata.model_id, expected.model_id);
            for width in [717.0, 1488.0] {
                ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width, 926.0),
                        )),
                        ..Default::default()
                    },
                    |ui| app.show(ui),
                )
                .drop_without_applying_deltas();
                assert_eq!(app.project().expect("render preserves inputs"), expected);
            }
            app.command(RuntimeCommand::StepOnce).expect("step");
            assert!(matches!(
                receive_ack(&app),
                RuntimeEvent::CommandFinished { result: Ok(()), .. }
            ));
            let run = recording(&app);
            assert_eq!(run.parameters, expected.parameters);
            assert_eq!(run.metadata.dt_s, expected.dt_s);
            assert_eq!(run.samples.len(), 2);
            assert_eq!(run.samples[1].time_s, expected.dt_s);
            assert!(
                run.samples
                    .iter()
                    .all(|sample| sample.provenance == DataProvenance::Simulated)
            );
        }
    }

    #[test]
    fn oscillator_draft_configuration_reaches_worker_and_rejected_apply_preserves_it() {
        let (_, mut app) = ready_app();
        app.select_experiment(Experiment::Driven);
        receive_initial(&mut app);
        app.draft.insert("initial_position".into(), -0.7);
        app.draft.insert("initial_velocity".into(), 0.3);
        app.draft.insert("mass".into(), 2.0);
        app.max_steps = None;
        app.dt_s = 0.002;
        app.parameter_dirty = true;
        app.apply_parameters();
        let ack = receive_ack(&app);
        let run = recording(&app);
        assert_eq!(run.parameters.get("mass"), Some(2.0));
        assert_eq!(run.parameters.get("initial_position"), Some(-0.7));
        assert_eq!(run.parameters.get("initial_velocity"), Some(0.3));
        assert_eq!(run.metadata.dt_s, 0.002);
        assert_eq!(run.samples.len(), 1);
        let first = &run.samples[0];
        assert_eq!(
            first
                .values
                .iter()
                .find(|value| value.id == "position_x")
                .expect("position")
                .value_si,
            -0.7
        );
        assert_eq!(
            first
                .values
                .iter()
                .find(|value| value.id == "velocity_x")
                .expect("velocity")
                .value_si,
            0.3
        );
        app.handle_runtime_event(ack);
        assert!(!app.parameter_dirty);
        app.draft.insert("initial_position".into(), 0.4);
        app.dt_s = -0.1;
        app.parameter_dirty = true;
        app.apply_parameters();
        app.handle_runtime_event(receive_ack(&app));
        app.drain_runtime();
        assert!(app.status_is_error);
        assert!(app.parameter_dirty);
        assert_eq!(app.draft.get("initial_position"), Some(&0.4));
        assert_eq!(app.dt_s, -0.1);
        assert_eq!(app.max_steps, None);
        assert_eq!(recording(&app).parameters, run.parameters);

        app.draft.insert("mass".into(), f64::NAN);
        app.apply_parameters();
        assert!(!app.operation_pending());
        app.drain_runtime();
        assert!(app.draft.get("mass").expect("draft").is_nan());
    }

    #[test]
    fn old_snapshot_after_open_or_apply_ack_cannot_replace_authored_values_or_saved_project() {
        let directory = TestDirectory::new();
        let (_, mut app) = ready_app();
        for (index, limit) in [None, Some(37)].into_iter().enumerate() {
            app.select_experiment(Experiment::Harmonic);
            receive_initial(&mut app);
            let old_snapshot = app.snapshot.clone().expect("pre-command snapshot");
            let mut opened = app.project().expect("authored project");
            opened.project_id = format!("acknowledged-open-{index}");
            opened.title = "Accepted oscillator".into();
            opened.description = "Keep accepted authoring across stale previews".into();
            opened.dt_s = 0.002;
            opened.max_steps = limit;
            opened
                .parameters
                .set_from_metadata(&old_snapshot.model_metadata, "initial_position", -0.7)
                .expect("position");
            let path = directory.0.join(format!("acknowledged-{index}.physica"));
            app.apply_opened_project(path.clone(), opened.clone());
            assert!(app.pending_configuration.is_some());
            app.handle_runtime_event(receive_ack(&app));
            assert_eq!(app.project().expect("accepted"), opened);
            // Force the consumer order from B1: acknowledgement is handled,
            // then an old queued snapshot reaches the same path used by drain.
            // The real worker's new snapshot is deliberately not consumed yet.
            app.accept_snapshot(old_snapshot.clone());
            assert_eq!(app.project().expect("after stale snapshot"), opened);
            assert_eq!(app.project_path, Some(path.clone()));
            assert!(!app.parameter_dirty);
            app.save_project();
            finish_file_worker(&mut app);
            assert!(!app.status_is_error, "{}", app.status);
            assert_eq!(
                load_supported(&path, &catalog::supported_metadata().expect("schemas"))
                    .expect("saved accepted inputs"),
                opened
            );

            // Clean APPLY acknowledgements have the same producer ordering.
            app.draft.insert("initial_position".into(), 0.4);
            app.dt_s = 0.003;
            app.max_steps = if limit.is_none() { Some(19) } else { None };
            app.parameter_dirty = true;
            let applied = app.project().expect("submitted draft");
            app.apply_parameters();
            app.handle_runtime_event(receive_ack(&app));
            assert!(!app.parameter_dirty);
            app.accept_snapshot(old_snapshot);
            assert_eq!(app.project().expect("after apply/stale snapshot"), applied);
            app.drain_runtime();
            assert_eq!(app.project().expect("after fresh worker preview"), applied);
        }
    }

    #[test]
    fn cross_model_open_commits_identity_only_after_candidate_creation_and_retains_limits() {
        let directory = TestDirectory::new();
        let (_, mut app) = ready_app();
        for experiment in [Experiment::Driven, Experiment::Pendulum, Experiment::Damped] {
            let mut project = experiment.project().expect("project");
            project.project_id = "external-project".into();
            project.title = "Imported experiment".into();
            project.description = "Authored description".into();
            project.max_steps = None;
            let metadata = catalog::model_for(&project.model_id, project.model_version)
                .expect("model")
                .metadata()
                .clone();
            let path = directory.0.join(format!("{}.physica", project.model_id));
            save_atomic(&path, &project, &metadata).expect("project saved");
            load_without_dialog(&mut app, path.clone());
            assert!(
                app.pending_configuration.is_none(),
                "cross-model uses a candidate session"
            );
            assert!(!app.status_is_error, "{}", app.status);
            assert_eq!(app.project_path, Some(path));
            assert_eq!(app.project().expect("opened"), project);
            assert_eq!(app.template, None);
            receive_initial(&mut app);
            let snapshot = app.snapshot.as_ref().expect("snapshot");
            assert_eq!(snapshot.max_steps, None);
            assert_eq!(snapshot.run_state, RunState::Paused);
            assert_eq!(snapshot.parameters.as_ref(), &project.parameters);
        }
    }

    #[test]
    fn rejected_cross_model_documents_and_numerical_candidates_preserve_draft_path_and_worker() {
        let directory = TestDirectory::new();
        let (_, mut app) = ready_app();
        app.select_experiment(Experiment::Harmonic);
        receive_initial(&mut app);
        app.project_path = Some(PathBuf::from("original.physica"));
        app.draft.insert("initial_position".into(), -0.6);
        app.max_steps = None;
        app.parameter_dirty = true;
        let draft = app.project().expect("draft");
        let original_snapshot = app.snapshot.clone().expect("snapshot");
        let mut pendulum = Experiment::Pendulum.project().expect("pendulum");
        let metadata = catalog::model_for(&pendulum.model_id, 1)
            .expect("model")
            .metadata()
            .clone();
        pendulum
            .parameters
            .set_from_metadata(&metadata, "bob_mass", f64::MAX)
            .expect("valid finite input");
        pendulum
            .parameters
            .set_from_metadata(&metadata, "length", 1000.0)
            .expect("length");
        let path = directory.0.join("initial-energy-overflow.physica");
        save_atomic(&path, &pendulum, &metadata).expect("valid DTO");
        load_without_dialog(&mut app, path);
        assert!(app.status_is_error);
        assert!(!app.operation_pending());
        assert_eq!(app.project().expect("preserved"), draft);
        assert_eq!(app.project_path, Some(PathBuf::from("original.physica")));
        assert!(app.parameter_dirty);
        assert!(Arc::ptr_eq(
            &app.snapshot.as_ref().expect("old snapshot").model_metadata,
            &original_snapshot.model_metadata
        ));

        let valid = Experiment::Pendulum.project().expect("project");
        let json = String::from_utf8(physica_project::to_json(&valid, &metadata).expect("JSON"))
            .expect("UTF-8");
        for (name, contents) in [
            (
                "unsupported",
                json.replace("classical.simple-pendulum", "classical.unknown"),
            ),
            (
                "version",
                json.replace("\"model_version\": 1", "\"model_version\": 99"),
            ),
            ("units", json.replace("\"unit\": \"m\"", "\"unit\": \"cm\"")),
            ("malformed", "{ invalid JSON".into()),
        ] {
            let path = directory.0.join(format!("{name}.physica"));
            std::fs::write(&path, contents).expect("invalid fixture");
            load_without_dialog(&mut app, path);
            assert!(app.status_is_error, "{name}");
            assert_eq!(app.project().expect("preserved draft"), draft, "{name}");
            assert_eq!(app.project_path, Some(PathBuf::from("original.physica")));
            assert!(app.parameter_dirty);
        }
        // The old worker remains usable and has the last applied inputs.
        app.command(RuntimeCommand::StepOnce)
            .expect("old worker step");
        assert!(matches!(
            receive_ack(&app),
            RuntimeEvent::CommandFinished { result: Ok(()), .. }
        ));
        let run = recording(&app);
        assert_eq!(run.metadata.model_id, draft.model_id);
        assert_eq!(run.parameters.get("initial_position"), Some(0.25));
    }

    fn inspector_frame(
        ctx: &egui::Context,
        app: &mut PhysicaApp,
        events: Vec<egui::Event>,
    ) -> Vec<(String, egui::Pos2)> {
        let output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(900.0, 1100.0),
                )),
                events,
                ..Default::default()
            },
            |ui| app.inspector(ui),
        );
        let text = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => Some((
                    text.galley.text().to_owned(),
                    text.pos + text.galley.size() * 0.5,
                )),
                _ => None,
            })
            .collect();
        output.drop_without_applying_deltas();
        text
    }

    fn click_inspector(
        ctx: &egui::Context,
        app: &mut PhysicaApp,
        position: egui::Pos2,
    ) -> Vec<(String, egui::Pos2)> {
        inspector_frame(
            ctx,
            app,
            vec![
                egui::Event::PointerMoved(position),
                egui::Event::PointerButton {
                    pos: position,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        inspector_frame(
            ctx,
            app,
            vec![egui::Event::PointerButton {
                pos: position,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        )
    }

    #[test]
    fn actual_egui_experiment_selector_creates_the_selected_worker_and_metadata_controls() {
        let (ctx, mut app) = ready_app();
        let frame = inspector_frame(&ctx, &mut app, vec![]);
        let combo = frame
            .iter()
            .find(|(text, _)| text == Experiment::Pendulum.title())
            .expect("combo")
            .1;
        click_inspector(&ctx, &mut app, combo);
        let menu = inspector_frame(&ctx, &mut app, vec![]);
        let driven = menu
            .iter()
            .find(|(text, _)| text == Experiment::Driven.title())
            .expect("driven menu item")
            .1;
        click_inspector(&ctx, &mut app, driven);
        assert_eq!(app.template, Some(Experiment::Driven));
        assert!(app.is_oscillator());
        receive_initial(&mut app);
        let frame = inspector_frame(&ctx, &mut app, vec![]);
        for spec in &app.model_metadata.as_ref().expect("metadata").parameters {
            assert!(
                frame.iter().any(|(text, _)| text == &spec.label),
                "metadata control {}",
                spec.id
            );
            assert!(app.draft.contains_key(&spec.id));
        }
        assert_eq!(recording(&app).parameters.get("drive_amplitude"), Some(0.8));
    }

    #[test]
    fn csv_export_shortcut_requires_exact_command_shift_e() {
        for (modifiers, expected) in [
            (egui::Modifiers::NONE, false),
            (egui::Modifiers::COMMAND, false),
            (egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, true),
            (
                egui::Modifiers::COMMAND | egui::Modifiers::SHIFT | egui::Modifiers::ALT,
                false,
            ),
            (
                egui::Modifiers::CTRL | egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                true,
            ),
        ] {
            let mut input = egui::InputState::default();
            input.events.push(egui::Event::Key {
                key: egui::Key::E,
                physical_key: Some(egui::Key::E),
                pressed: true,
                repeat: false,
                modifiers,
            });
            assert_eq!(
                consume_exact_key(
                    &mut input,
                    egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                    egui::Key::E,
                ),
                expected
            );
            assert_eq!(input.events.is_empty(), expected);
        }
    }
}
