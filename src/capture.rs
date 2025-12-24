use console::style;
use crossbeam_channel::Sender;
use scap::{
    capturer::{Capturer, Options, Point, Resolution, Size, Area},
    frame::Frame,
    Target,
};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::thread;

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
    if !scap::is_supported() {
        anyhow::bail!(
            "Screen capture is not supported on this system.\n\
             Requires macOS 12.3+ with ScreenCaptureKit."
        );
    }

    if scap::has_permission() {
        println!("{}", style("Screen recording permission granted").green());
        return Ok(());
    }

    println!(
        "{}",
        style("Screen recording permission required.").yellow()
    );
    println!("A system dialog will appear. Please grant access in:");
    println!("  System Preferences > Privacy & Security > Screen Recording\n");

    scap::request_permission();

    // Give user time to grant permission
    std::thread::sleep(std::time::Duration::from_secs(2));

    if scap::has_permission() {
        println!("{}", style("Permission granted!").green());
        Ok(())
    } else {
        anyhow::bail!(
            "Screen recording permission not granted.\n\
             Please enable it in System Preferences > Privacy & Security > Screen Recording"
        )
    }
}

pub fn get_capture_targets() -> Vec<CaptureTarget> {
    let targets = scap::get_all_targets();
    let mut result = Vec::new();

    for target in targets {
        match target {
            Target::Display(display) => {
                result.push(CaptureTarget {
                    id: display.id,
                    title: display.title.clone(),
                    is_display: true,
                });
            }
            Target::Window(window) => {
                if !window.title.is_empty() {
                    result.push(CaptureTarget {
                        id: window.id,
                        title: window.title.clone(),
                        is_display: false,
                    });
                }
            }
        }
    }

    result
}

pub fn list_targets() -> anyhow::Result<()> {
    let targets = get_capture_targets();

    println!("\n{}", style("Available Capture Targets:").bold().underlined());

    println!("\n{}:", style("Displays").cyan());
    for target in targets.iter().filter(|t| t.is_display) {
        println!("  [{}] {}", target.id, target.title);
    }

    println!("\n{}:", style("Windows").cyan());
    for target in targets.iter().filter(|t| !t.is_display) {
        println!("  [{}] {}", target.id, target.title);
    }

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

    fn build_options(&self) -> Options {
        let mut options = Options {
            fps: self.config.framerate.as_u32(),
            show_cursor: self.config.show_cursor,
            show_highlight: false,
            output_resolution: Resolution::_1080p,
            ..Default::default()
        };

        // Set target based on capture area
        match &self.config.area {
            CaptureArea::FullScreen => {
                // Use primary display (default)
                options.target = None;
            }
            CaptureArea::Window(window_id) => {
                let targets = scap::get_all_targets();
                options.target = targets.into_iter().find(|t| {
                    matches!(t, Target::Window(w) if w.id == *window_id)
                });
            }
            CaptureArea::Region(region) => {
                options.crop_area = Some(Area {
                    origin: Point {
                        x: region.x,
                        y: region.y,
                    },
                    size: Size {
                        width: region.width,
                        height: region.height,
                    },
                });
            }
        }

        options
    }

    pub fn start(&mut self, frame_tx: Sender<RawFrame>) -> anyhow::Result<()> {
        self.is_running.store(true, Ordering::SeqCst);

        let options = self.build_options();
        let mut capturer = Capturer::build(options)?;
        capturer.start_capture();

        let is_running = self.is_running.clone();

        thread::spawn(move || {
            while is_running.load(Ordering::SeqCst) {
                match capturer.get_next_frame() {
                    Ok(Frame::BGRA(frame)) => {
                        let raw_frame = RawFrame {
                            data: frame.data.to_vec(),
                            width: frame.width as u32,
                            height: frame.height as u32,
                        };
                        if frame_tx.send(raw_frame).is_err() {
                            break;
                        }
                    }
                    Ok(Frame::YUVFrame(frame)) => {
                        // Convert YUV to BGRA (simplified - grayscale from Y plane)
                        let size = (frame.width * frame.height * 4) as usize;
                        let mut bgra = vec![0u8; size];

                        for i in 0..(frame.width * frame.height) as usize {
                            let y = frame.luminance_bytes[i];
                            bgra[i * 4] = y;     // B
                            bgra[i * 4 + 1] = y; // G
                            bgra[i * 4 + 2] = y; // R
                            bgra[i * 4 + 3] = 255; // A
                        }

                        let raw_frame = RawFrame {
                            data: bgra,
                            width: frame.width as u32,
                            height: frame.height as u32,
                        };
                        if frame_tx.send(raw_frame).is_err() {
                            break;
                        }
                    }
                    Ok(_) => continue,
                    Err(_) => {
                        std::thread::sleep(std::time::Duration::from_millis(1));
                    }
                }
            }
            capturer.stop_capture();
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
