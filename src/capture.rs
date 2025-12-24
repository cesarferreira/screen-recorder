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
        style("Tip: Use 'screen-recorder select-region' to interactively select a window/region.").dim()
    );

    Ok(())
}

/// Get list of running applications with windows
pub fn get_running_apps() -> anyhow::Result<Vec<String>> {
    use std::process::Command;

    let script = r#"
        set appList to {}
        tell application "System Events"
            set allProcesses to (every process whose background only is false)
            repeat with proc in allProcesses
                set end of appList to name of proc
            end repeat
        end tell
        set AppleScript's text item delimiters to linefeed
        return appList as text
    "#;

    let output = Command::new("osascript")
        .args(["-e", script])
        .output()?;

    if !output.status.success() {
        anyhow::bail!("Failed to get running applications");
    }

    let apps: Vec<String> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    Ok(apps)
}

/// Get window bounds for an application
pub fn get_window_bounds(app_name: &str) -> anyhow::Result<(i32, i32, u32, u32)> {
    use std::process::Command;

    let script = format!(
        r#"
        tell application "System Events"
            tell process "{}"
                if (count of windows) > 0 then
                    set w to front window
                    set {{x, y}} to position of w
                    set {{width, height}} to size of w
                    return (x as text) & "," & (y as text) & "," & (width as text) & "," & (height as text)
                else
                    error "No windows found for {}"
                end if
            end tell
        end tell
        "#,
        app_name, app_name
    );

    let output = Command::new("osascript")
        .args(["-e", &script])
        .output()?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("Failed to get window bounds for '{}': {}", app_name, stderr);
    }

    let bounds_str = String::from_utf8_lossy(&output.stdout);
    let parts: Vec<i32> = bounds_str
        .trim()
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect();

    if parts.len() != 4 {
        anyhow::bail!("Invalid bounds format: {}", bounds_str);
    }

    Ok((parts[0], parts[1], parts[2] as u32, parts[3] as u32))
}

/// Bring an application to the front
pub fn bring_app_to_front(app_name: &str) -> anyhow::Result<()> {
    use std::process::Command;

    let script = format!(
        r#"tell application "{}" to activate"#,
        app_name
    );

    Command::new("osascript")
        .args(["-e", &script])
        .output()?;

    // Give it a moment to come to front
    std::thread::sleep(std::time::Duration::from_millis(300));

    Ok(())
}

/// Uses macOS screencapture to interactively select a region and returns coordinates
pub fn select_region_interactive() -> anyhow::Result<(i32, i32, u32, u32)> {
    use std::process::Command;

    println!("{}", style("Click and drag to select a region, or click a window...").cyan());

    let temp_file = "/tmp/screen-recorder-region.png";

    // Use screencapture -i for interactive selection, -o to hide shadow
    let output = Command::new("screencapture")
        .args(["-i", "-o", temp_file])
        .output()?;

    if !output.status.success() {
        anyhow::bail!("Region selection cancelled");
    }

    // Read the captured image to get dimensions
    let img = image::open(temp_file)?;
    let width = img.width();
    let height = img.height();

    // Clean up temp file
    let _ = std::fs::remove_file(temp_file);

    // For now, we can't easily get the exact screen coordinates from screencapture
    // But we can at least show the size and let user position it

    println!(
        "\n{} Selected region size: {}x{}",
        style("✓").green(),
        width,
        height
    );
    println!(
        "{}",
        style("Note: Position the region manually with --region x,y,width,height").dim()
    );
    println!(
        "\nExample: {} record -o video.mp4 --region 0,0,{},{}",
        style("screen-recorder").cyan(),
        width,
        height
    );

    Ok((0, 0, width, height))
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
