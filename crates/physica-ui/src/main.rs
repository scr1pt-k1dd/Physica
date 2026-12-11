mod app;
mod catalog;
mod editor;
mod education_panel;
mod plot_panel;
mod sandbox;
mod scene_run_view;
mod scene_view;
mod scientific_view;
mod spatial_view;
mod theme;

fn main() -> eframe::Result<()> {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    if arguments
        .first()
        .is_some_and(|arg| arg == "--export-templates")
    {
        let result = export_templates(arguments.get(1));
        if let Err(error) = result {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return Ok(());
    }
    let experiment = if arguments.first().is_some_and(|arg| arg == "--experiment") {
        let selected = arguments.get(1).and_then(|id| {
            catalog::Experiment::ALL
                .into_iter()
                .find(|entry| entry.id() == id)
        });
        if selected.is_none() {
            eprintln!(
                "Unknown experiment. Available: {}",
                catalog::Experiment::ALL.map(|e| e.id()).join(", ")
            );
            std::process::exit(1);
        }
        selected
    } else {
        None
    };
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Physica · Scientific Workbench")
            .with_inner_size([1420.0, 920.0])
            .with_min_inner_size([980.0, 680.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Physica",
        options,
        Box::new(move |creation_context| {
            let mut app = app::PhysicaApp::new(creation_context);
            if arguments.first().is_some_and(|a| a == "--scene-editor") {
                app.select_scene_editor();
            }
            if let Some(experiment) = experiment {
                app.select_experiment(experiment);
            }
            Ok(Box::new(app))
        }),
    )
}

fn export_templates(directory: Option<&String>) -> Result<(), String> {
    let directory = directory.ok_or("Usage: physica-ui --export-templates DIRECTORY")?;
    std::fs::create_dir_all(directory).map_err(|error| error.to_string())?;
    for entry in catalog::Experiment::ALL {
        let project = entry.project().map_err(|error| error.to_string())?;
        let model = catalog::model_for(&project.model_id, project.model_version)
            .map_err(|error| error.to_string())?;
        let path = std::path::Path::new(directory).join(format!("{}.physica", entry.id()));
        physica_project::save_atomic(&path, &project, model.metadata())
            .map_err(|error| error.to_string())?;
        println!("{}", path.display());
    }
    Ok(())
}
