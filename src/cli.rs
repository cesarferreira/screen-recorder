use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

use crate::config::{CaptureArea, Framerate, OutputFormat, Quality, RecordingConfig, Region};

#[derive(Parser, Debug)]
#[command(name = "screen-recorder")]
#[command(author, version, about = "Minimalist screen recorder for macOS")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Start recording with specified options
    Record(RecordArgs),

    /// Interactive wizard to configure and start recording
    Wizard,

    /// Record a specific application window
    RecordWindow(RecordWindowArgs),

    /// List available capture targets (displays and windows)
    List,

    /// Check and request screen recording permissions
    Permissions,

    /// Interactively select a window or region to get its coordinates
    SelectRegion,
}

#[derive(Parser, Debug)]
pub struct RecordWindowArgs {
    /// Output file path
    #[arg(short, long)]
    pub output: PathBuf,

    /// Application name (e.g., "Terminal", "iTerm", "Code")
    #[arg(short, long)]
    pub app: Option<String>,

    /// Output format
    #[arg(short, long, value_enum, default_value = "mp4")]
    pub format: FormatArg,

    /// Frame rate
    #[arg(long, value_enum, default_value = "30")]
    pub fps: FpsArg,

    /// Quality preset
    #[arg(short, long, value_enum, default_value = "medium")]
    pub quality: QualityArg,

    /// Maximum duration in seconds
    #[arg(short, long)]
    pub duration: Option<u64>,

    /// Padding around the window in pixels
    #[arg(long, default_value = "0")]
    pub padding: u32,
}

#[derive(Parser, Debug)]
pub struct RecordArgs {
    /// Output file path
    #[arg(short, long)]
    pub output: PathBuf,

    /// Output format
    #[arg(short, long, value_enum, default_value = "mp4")]
    pub format: FormatArg,

    /// Capture target window ID
    #[arg(short, long)]
    pub window: Option<u32>,

    /// Custom region: x,y,width,height
    #[arg(long)]
    pub region: Option<String>,

    /// Frame rate
    #[arg(long, value_enum, default_value = "30")]
    pub fps: FpsArg,

    /// Quality preset
    #[arg(short, long, value_enum, default_value = "medium")]
    pub quality: QualityArg,

    /// Maximum duration in seconds
    #[arg(short, long)]
    pub duration: Option<u64>,

    /// Show cursor in recording
    #[arg(long, default_value = "true")]
    pub cursor: bool,
}

#[derive(ValueEnum, Clone, Debug)]
pub enum FormatArg {
    Mp4,
    Gif,
    WebM,
}

impl From<FormatArg> for OutputFormat {
    fn from(arg: FormatArg) -> Self {
        match arg {
            FormatArg::Mp4 => OutputFormat::Mp4,
            FormatArg::Gif => OutputFormat::Gif,
            FormatArg::WebM => OutputFormat::WebM,
        }
    }
}

#[derive(ValueEnum, Clone, Debug)]
pub enum FpsArg {
    #[value(name = "15")]
    Fps15,
    #[value(name = "24")]
    Fps24,
    #[value(name = "30")]
    Fps30,
    #[value(name = "60")]
    Fps60,
}

impl From<FpsArg> for Framerate {
    fn from(arg: FpsArg) -> Self {
        match arg {
            FpsArg::Fps15 => Framerate::Fps15,
            FpsArg::Fps24 => Framerate::Fps24,
            FpsArg::Fps30 => Framerate::Fps30,
            FpsArg::Fps60 => Framerate::Fps60,
        }
    }
}

#[derive(ValueEnum, Clone, Debug)]
pub enum QualityArg {
    Low,
    Medium,
    High,
    Lossless,
}

impl From<QualityArg> for Quality {
    fn from(arg: QualityArg) -> Self {
        match arg {
            QualityArg::Low => Quality::Low,
            QualityArg::Medium => Quality::Medium,
            QualityArg::High => Quality::High,
            QualityArg::Lossless => Quality::Lossless,
        }
    }
}

impl RecordArgs {
    pub fn into_config(self) -> anyhow::Result<RecordingConfig> {
        let area = if let Some(window_id) = self.window {
            CaptureArea::Window(window_id)
        } else if let Some(region_str) = &self.region {
            let parts: Vec<f64> = region_str
                .split(',')
                .map(|s| s.trim().parse())
                .collect::<Result<Vec<_>, _>>()?;

            if parts.len() != 4 {
                anyhow::bail!("Region must be in format: x,y,width,height");
            }

            CaptureArea::Region(Region {
                x: parts[0],
                y: parts[1],
                width: parts[2],
                height: parts[3],
            })
        } else {
            CaptureArea::FullScreen
        };

        let mut output_path = self.output;
        let format: OutputFormat = self.format.into();
        output_path.set_extension(format.extension());

        Ok(RecordingConfig {
            output_path,
            area,
            framerate: self.fps.into(),
            quality: self.quality.into(),
            duration_limit: self.duration,
            format,
            show_cursor: self.cursor,
        })
    }
}
