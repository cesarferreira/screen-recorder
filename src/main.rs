mod capture;
mod cli;
mod config;
mod encode;
mod wizard;

use clap::Parser;
use console::style;
use crossbeam_channel::bounded;
use indicatif::{ProgressBar, ProgressStyle};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, Instant};

use capture::{
    check_permissions, get_running_apps, get_window_bounds, bring_app_to_front,
    list_targets, select_region_interactive, CaptureSession,
};
use cli::{Cli, Command};
use config::{RecordingConfig, CaptureArea, Region, OutputFormat};
use encode::create_encoder;
use dialoguer::{theme::ColorfulTheme, FuzzySelect};

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Some(Command::Record(args)) => {
            let config = args.into_config()?;
            run_recording(config)?;
        }
        Some(Command::Wizard) | None => {
            check_permissions()?;
            let config = wizard::run_wizard()?;
            run_recording(config)?;
        }
        Some(Command::List) => {
            check_permissions()?;
            list_targets()?;
        }
        Some(Command::Permissions) => {
            check_permissions()?;
        }
        Some(Command::SelectRegion) => {
            select_region_interactive()?;
        }
        Some(Command::RecordWindow(args)) => {
            check_permissions()?;

            // Get app name - either from args or by prompting
            let app_name = if let Some(app) = args.app {
                app
            } else {
                let apps = get_running_apps()?;
                if apps.is_empty() {
                    anyhow::bail!("No applications with windows found");
                }

                let selection = FuzzySelect::with_theme(&ColorfulTheme::default())
                    .with_prompt("Select application to record")
                    .items(&apps)
                    .interact()?;

                apps[selection].clone()
            };

            println!("{}", console::style(format!("Recording window: {}", app_name)).cyan());

            // Bring app to front and get bounds
            bring_app_to_front(&app_name)?;
            let (x, y, width, height) = get_window_bounds(&app_name)?;

            // Apply padding
            let padding = args.padding as i32;
            let x = (x - padding).max(0);
            let y = (y - padding).max(0);
            let width = width + (args.padding * 2);
            let height = height + (args.padding * 2);

            println!(
                "{}",
                console::style(format!("Window bounds: {}x{} at ({}, {})", width, height, x, y)).dim()
            );

            // Build config
            let format: OutputFormat = args.format.into();
            let mut output_path = args.output;
            output_path.set_extension(format.extension());

            let config = RecordingConfig {
                output_path,
                area: CaptureArea::Region(Region {
                    x: x as f64,
                    y: y as f64,
                    width: width as f64,
                    height: height as f64,
                }),
                framerate: args.fps.into(),
                quality: args.quality.into(),
                duration_limit: args.duration,
                format,
                show_cursor: true,
            };

            // Small delay to let user prepare
            println!("{}", console::style("Starting in 2 seconds...").yellow());
            std::thread::sleep(Duration::from_secs(2));

            run_recording(config)?;
        }
    }

    Ok(())
}

fn run_recording(config: RecordingConfig) -> anyhow::Result<()> {
    check_permissions()?;

    // Set up Ctrl+C handler
    let running = Arc::new(AtomicBool::new(true));
    let r = running.clone();

    ctrlc::set_handler(move || {
        r.store(false, Ordering::SeqCst);
    })?;

    // Create frame channel (buffer ~1 second at 60fps)
    let (frame_tx, frame_rx) = bounded(60);

    // Initialize capture session
    let mut session = CaptureSession::new(config.clone());

    // Initialize encoder
    let mut encoder = create_encoder(&config)?;

    // Progress display
    let progress = ProgressBar::new_spinner();
    progress.set_style(
        ProgressStyle::default_spinner()
            .template("{spinner:.green} {msg}")
            .unwrap(),
    );
    progress.set_message("Starting capture...");

    // Start capture
    session.start(frame_tx)?;

    let start_time = Instant::now();
    let mut frame_count = 0u64;
    let mut initialized = false;

    println!(
        "\n{}",
        style("Recording... Press Ctrl+C to stop").cyan().bold()
    );

    // Main recording loop
    while running.load(Ordering::SeqCst) {
        // Check duration limit
        if let Some(limit) = config.duration_limit {
            if start_time.elapsed().as_secs() >= limit {
                break;
            }
        }

        // Process frames
        match frame_rx.recv_timeout(Duration::from_millis(100)) {
            Ok(frame) => {
                if !initialized {
                    encoder.initialize(frame.width, frame.height, config.framerate.as_u32())?;
                    initialized = true;
                }

                encoder.encode_frame(&frame)?;
                frame_count += 1;

                let elapsed = start_time.elapsed().as_secs();
                progress.set_message(format!(
                    "Recording: {} frames | {}:{:02}",
                    frame_count,
                    elapsed / 60,
                    elapsed % 60
                ));
            }
            Err(crossbeam_channel::RecvTimeoutError::Timeout) => continue,
            Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
        }
    }

    // Stop capture and finalize
    progress.set_message("Finalizing...");
    session.stop();

    // Give capture thread time to stop
    std::thread::sleep(Duration::from_millis(100));

    encoder.finalize()?;

    progress.finish_with_message(format!("Saved to {}", config.output_path.display()));

    println!(
        "\n{} Recorded {} frames in {:.1} seconds",
        style("Done!").green().bold(),
        frame_count,
        start_time.elapsed().as_secs_f64()
    );

    Ok(())
}
