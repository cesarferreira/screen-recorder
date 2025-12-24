use console::style;
use crossbeam_channel::Sender;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::thread;
use std::time::Duration;
use xcap::Monitor;

use crate::config::{CaptureArea, RecordingConfig};

#[derive(Debug, Clone)]
pub struct CaptureTarget {
    pub id: u32,
    pub title: String,
    pub is_display: bool,
}

pub struct RawFrame {
    pub data: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

pub fn check_permissions() -> anyhow::Result<()> {
    // xcap handles permissions internally, but we can test by trying to get monitors
    match Monitor::all() {
        Ok(monitors) if !monitors.is_empty() => {
            println!("{}", style("Screen recording permission granted").green());
            Ok(())
        }
        Ok(_) => {
            anyhow::bail!("No monitors found. Please check screen recording permissions.");
        }
        Err(e) => {
            println!(
                "{}",
                style("Screen recording permission may be required.").yellow()
            );
            println!("Please grant access in:");
            println!("  System Preferences > Privacy & Security > Screen Recording\n");
            anyhow::bail!("Failed to access screen: {}", e);
        }
    }
}

pub fn get_capture_targets() -> Vec<CaptureTarget> {
    let mut result = Vec::new();

    if let Ok(monitors) = Monitor::all() {
        for (i, monitor) in monitors.iter().enumerate() {
            result.push(CaptureTarget {
                id: i as u32,
                title: monitor.name().unwrap_or_else(|_| format!("Display {}", i + 1)),
                is_display: true,
            });
        }
    }

    // Note: xcap doesn't support window capture directly, only monitors
    result
}

pub fn list_targets() -> anyhow::Result<()> {
    let targets = get_capture_targets();

    println!(
        "\n{}",
        style("Available Capture Targets:").bold().underlined()
    );

    println!("\n{}:", style("Displays").cyan());
    for target in targets.iter().filter(|t| t.is_display) {
        println!("  [{}] {}", target.id, target.title);
    }

    println!(
        "\n{}",
        style("Note: Window capture is not supported in this version.").dim()
    );

    Ok(())
}

pub struct CaptureSession {
    config: RecordingConfig,
    is_running: Arc<AtomicBool>,
}

impl CaptureSession {
    pub fn new(config: RecordingConfig) -> Self {
        Self {
            config,
            is_running: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn start(&mut self, frame_tx: Sender<RawFrame>) -> anyhow::Result<()> {
        self.is_running.store(true, Ordering::SeqCst);

        let monitors = Monitor::all()?;
        let monitor_idx = match &self.config.area {
            CaptureArea::FullScreen => 0,
            CaptureArea::Window(_) => {
                println!(
                    "{}",
                    style("Window capture not supported, using primary display").yellow()
                );
                0
            }
            CaptureArea::Region(_) => 0, // Will crop later if needed
        };

        let monitor = monitors
            .into_iter()
            .nth(monitor_idx)
            .ok_or_else(|| anyhow::anyhow!("No monitor found at index {}", monitor_idx))?;

        let is_running = self.is_running.clone();
        let fps = self.config.framerate.as_u32();
        let frame_duration = Duration::from_secs_f64(1.0 / fps as f64);
        let area = self.config.area.clone();

        thread::spawn(move || {
            while is_running.load(Ordering::SeqCst) {
                let frame_start = std::time::Instant::now();

                match monitor.capture_image() {
                    Ok(image) => {
                        let width = image.width();
                        let height = image.height();

                        // Handle region cropping if specified
                        let (final_data, final_width, final_height): (Vec<u8>, u32, u32) = match &area {
                            CaptureArea::Region(region) => {
                                let x = region.x as u32;
                                let y = region.y as u32;
                                let w = (region.width as u32).min(width.saturating_sub(x));
                                let h = (region.height as u32).min(height.saturating_sub(y));

                                let mut cropped = Vec::with_capacity((w * h * 4) as usize);
                                for py in y..(y + h) {
                                    for px in x..(x + w) {
                                        let pixel = image.get_pixel(px, py);
                                        cropped.extend_from_slice(&pixel.0);
                                    }
                                }
                                (cropped, w, h)
                            }
                            _ => (image.into_raw(), width, height),
                        };

                        // Convert RGBA to BGRA for consistency
                        let mut bgra: Vec<u8> = final_data;
                        for chunk in bgra.chunks_exact_mut(4) {
                            chunk.swap(0, 2); // Swap R and B
                        }

                        let raw_frame = RawFrame {
                            data: bgra,
                            width: final_width,
                            height: final_height,
                        };

                        if frame_tx.send(raw_frame).is_err() {
                            break;
                        }
                    }
                    Err(e) => {
                        eprintln!("Capture error: {}", e);
                    }
                }

                // Maintain target framerate
                let elapsed = frame_start.elapsed();
                if elapsed < frame_duration {
                    thread::sleep(frame_duration - elapsed);
                }
            }
        });

        Ok(())
    }

    pub fn stop(&mut self) {
        self.is_running.store(false, Ordering::SeqCst);
    }

    #[allow(dead_code)]
    pub fn is_running(&self) -> bool {
        self.is_running.load(Ordering::SeqCst)
    }
}
