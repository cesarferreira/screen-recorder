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

use capture::{check_permissions, list_targets, CaptureSession};
use cli::{Cli, Command};
use config::RecordingConfig;
use encode::create_encoder;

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
