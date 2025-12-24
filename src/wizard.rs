use console::style;
use dialoguer::{theme::ColorfulTheme, Confirm, FuzzySelect, Input, Select};
use std::path::PathBuf;

use crate::capture::get_capture_targets;
use crate::config::{CaptureArea, Framerate, OutputFormat, Quality, RecordingConfig, Region};

pub fn run_wizard() -> anyhow::Result<RecordingConfig> {
    println!("\n  {}\n", style("Screen Recorder Wizard").bold().cyan());

    // Step 1: Output path
    let output_path = prompt_output_path()?;

    // Step 2: Capture area
    let area = prompt_capture_area()?;

    // Step 3: Framerate
    let framerate = prompt_framerate()?;

    // Step 4: Quality
    let quality = prompt_quality()?;

    // Step 5: Duration limit
    let duration_limit = prompt_duration()?;

    // Step 6: Output format
    let format = prompt_format()?;

    // Adjust output path extension based on format
    let mut final_path = output_path;
    final_path.set_extension(format.extension());

    let config = RecordingConfig {
        output_path: final_path,
        area,
        framerate,
        quality,
        duration_limit,
        format,
        show_cursor: true,
    };

    // Confirm and return
    if confirm_settings(&config)? {
        Ok(config)
    } else {
        anyhow::bail!("Recording cancelled by user")
    }
}

fn prompt_output_path() -> anyhow::Result<PathBuf> {
    let default_name = format!(
        "recording_{}",
        chrono::Local::now().format("%Y%m%d_%H%M%S")
    );

    let path: String = Input::with_theme(&ColorfulTheme::default())
        .with_prompt("Output filename")
        .default(default_name)
        .interact_text()?;

    Ok(PathBuf::from(path))
}

fn prompt_capture_area() -> anyhow::Result<CaptureArea> {
    let options = vec![
        "Full screen (primary display)",
        "Select a window",
        "Custom region",
    ];

    let selection = Select::with_theme(&ColorfulTheme::default())
        .with_prompt("What would you like to capture?")
        .items(&options)
        .default(0)
        .interact()?;

    match selection {
        0 => Ok(CaptureArea::FullScreen),
        1 => {
            let targets = get_capture_targets();
            let windows: Vec<_> = targets.iter().filter(|t| !t.is_display).collect();

            if windows.is_empty() {
                println!(
                    "{}",
                    style("No windows available, using full screen").yellow()
                );
                return Ok(CaptureArea::FullScreen);
            }

            let window_names: Vec<&str> = windows.iter().map(|w| w.title.as_str()).collect();

            let idx = FuzzySelect::with_theme(&ColorfulTheme::default())
                .with_prompt("Select window")
                .items(&window_names)
                .interact()?;

            Ok(CaptureArea::Window(windows[idx].id))
        }
        2 => {
            println!("{}", style("Enter region coordinates:").dim());

            let x: f64 = Input::with_theme(&ColorfulTheme::default())
                .with_prompt("X position")
                .default(0.0)
                .interact_text()?;

            let y: f64 = Input::with_theme(&ColorfulTheme::default())
                .with_prompt("Y position")
                .default(0.0)
                .interact_text()?;

            let width: f64 = Input::with_theme(&ColorfulTheme::default())
                .with_prompt("Width")
                .default(1920.0)
                .interact_text()?;

            let height: f64 = Input::with_theme(&ColorfulTheme::default())
                .with_prompt("Height")
                .default(1080.0)
                .interact_text()?;

            Ok(CaptureArea::Region(Region {
                x,
                y,
                width,
                height,
            }))
        }
        _ => unreachable!(),
    }
}

fn prompt_framerate() -> anyhow::Result<Framerate> {
    let options: Vec<String> = Framerate::all().iter().map(|f| f.to_string()).collect();

    let default_idx = Framerate::all()
        .iter()
        .position(|f| *f == Framerate::default())
        .unwrap_or(2);

    let selection = Select::with_theme(&ColorfulTheme::default())
        .with_prompt("Frame rate")
        .items(&options)
        .default(default_idx)
        .interact()?;

    Ok(Framerate::all()[selection])
}

fn prompt_quality() -> anyhow::Result<Quality> {
    let options: Vec<String> = Quality::all().iter().map(|q| q.to_string()).collect();

    let default_idx = Quality::all()
        .iter()
        .position(|q| *q == Quality::default())
        .unwrap_or(1);

    let selection = Select::with_theme(&ColorfulTheme::default())
        .with_prompt("Quality preset")
        .items(&options)
        .default(default_idx)
        .interact()?;

    Ok(Quality::all()[selection])
}

fn prompt_duration() -> anyhow::Result<Option<u64>> {
    let has_limit = Confirm::with_theme(&ColorfulTheme::default())
        .with_prompt("Set a maximum duration?")
        .default(false)
        .interact()?;

    if has_limit {
        let seconds: u64 = Input::with_theme(&ColorfulTheme::default())
            .with_prompt("Duration (seconds)")
            .default(60)
            .interact_text()?;
        Ok(Some(seconds))
    } else {
        Ok(None)
    }
}

fn prompt_format() -> anyhow::Result<OutputFormat> {
    let options: Vec<String> = OutputFormat::all().iter().map(|f| f.to_string()).collect();

    let default_idx = OutputFormat::all()
        .iter()
        .position(|f| *f == OutputFormat::default())
        .unwrap_or(0);

    let selection = Select::with_theme(&ColorfulTheme::default())
        .with_prompt("Output format")
        .items(&options)
        .default(default_idx)
        .interact()?;

    Ok(OutputFormat::all()[selection])
}

fn confirm_settings(config: &RecordingConfig) -> anyhow::Result<bool> {
    println!("\n{}", style("Recording Settings:").bold().underlined());
    println!("  {}:    {}", style("Output").dim(), config.output_path.display());
    println!("  {}:    {}", style("Format").dim(), config.format);
    println!("  {}:      {}", style("Area").dim(), config.area);
    println!("  {}: {} fps", style("Framerate").dim(), config.framerate.as_u32());
    println!("  {}:   {:?}", style("Quality").dim(), config.quality);
    if let Some(dur) = config.duration_limit {
        println!("  {}:  {} seconds", style("Duration").dim(), dur);
    } else {
        println!("  {}:  unlimited (Ctrl+C to stop)", style("Duration").dim());
    }
    println!();

    Confirm::with_theme(&ColorfulTheme::default())
        .with_prompt("Start recording?")
        .default(true)
        .interact()
        .map_err(Into::into)
}
