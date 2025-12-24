use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct RecordingConfig {
    pub output_path: PathBuf,
    pub area: CaptureArea,
    pub framerate: Framerate,
    pub quality: Quality,
    pub duration_limit: Option<u64>,
    pub format: OutputFormat,
    pub show_cursor: bool,
}

impl Default for RecordingConfig {
    fn default() -> Self {
        Self {
            output_path: PathBuf::from("recording.mp4"),
            area: CaptureArea::default(),
            framerate: Framerate::default(),
            quality: Quality::default(),
            duration_limit: None,
            format: OutputFormat::default(),
            show_cursor: true,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub enum CaptureArea {
    #[default]
    FullScreen,
    Window(u32),
    Region(Region),
}

impl std::fmt::Display for CaptureArea {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CaptureArea::FullScreen => write!(f, "Full screen"),
            CaptureArea::Window(id) => write!(f, "Window (id: {})", id),
            CaptureArea::Region(r) => write!(f, "Region ({}x{} at {}, {})", r.width, r.height, r.x, r.y),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Region {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Framerate {
    Fps15,
    Fps24,
    #[default]
    Fps30,
    Fps60,
}

impl Framerate {
    pub fn as_u32(&self) -> u32 {
        match self {
            Framerate::Fps15 => 15,
            Framerate::Fps24 => 24,
            Framerate::Fps30 => 30,
            Framerate::Fps60 => 60,
        }
    }

    pub fn all() -> &'static [Framerate] {
        &[Framerate::Fps15, Framerate::Fps24, Framerate::Fps30, Framerate::Fps60]
    }
}

impl std::fmt::Display for Framerate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Framerate::Fps15 => write!(f, "15 fps (smaller file, tutorials)"),
            Framerate::Fps24 => write!(f, "24 fps (cinematic)"),
            Framerate::Fps30 => write!(f, "30 fps (standard)"),
            Framerate::Fps60 => write!(f, "60 fps (smooth, larger file)"),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Quality {
    Low,
    #[default]
    Medium,
    High,
    Lossless,
}

impl Quality {
    pub fn crf(&self) -> u8 {
        match self {
            Quality::Low => 35,
            Quality::Medium => 23,
            Quality::High => 18,
            Quality::Lossless => 0,
        }
    }

    pub fn all() -> &'static [Quality] {
        &[Quality::Low, Quality::Medium, Quality::High, Quality::Lossless]
    }
}

impl std::fmt::Display for Quality {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Quality::Low => write!(f, "Low (smallest file)"),
            Quality::Medium => write!(f, "Medium (balanced)"),
            Quality::High => write!(f, "High (great quality)"),
            Quality::Lossless => write!(f, "Lossless (largest file)"),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum OutputFormat {
    #[default]
    Mp4,
    Gif,
    WebM,
}

impl OutputFormat {
    pub fn extension(&self) -> &'static str {
        match self {
            OutputFormat::Mp4 => "mp4",
            OutputFormat::Gif => "gif",
            OutputFormat::WebM => "webm",
        }
    }

    pub fn all() -> &'static [OutputFormat] {
        &[OutputFormat::Mp4, OutputFormat::Gif, OutputFormat::WebM]
    }
}

impl std::fmt::Display for OutputFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OutputFormat::Mp4 => write!(f, "MP4 (H.264, universal)"),
            OutputFormat::Gif => write!(f, "GIF (animated, web-friendly)"),
            OutputFormat::WebM => write!(f, "WebM (VP9, open format)"),
        }
    }
}
