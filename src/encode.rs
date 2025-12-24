use image::{ImageBuffer, Rgba};
use std::path::PathBuf;
use std::process::Command;
use tempfile::TempDir;

use crate::capture::RawFrame;
use crate::config::{OutputFormat, RecordingConfig};

pub trait Encoder: Send {
    fn initialize(&mut self, width: u32, height: u32, fps: u32) -> anyhow::Result<()>;
    fn encode_frame(&mut self, frame: &RawFrame) -> anyhow::Result<()>;
    fn finalize(&mut self) -> anyhow::Result<()>;
}

pub fn create_encoder(config: &RecordingConfig) -> anyhow::Result<Box<dyn Encoder>> {
    match config.format {
        OutputFormat::Mp4 => Ok(Box::new(FfmpegEncoder::new(
            config.output_path.clone(),
            "libx264",
            config.quality.crf(),
        ))),
        OutputFormat::Gif => Ok(Box::new(GifEncoder::new(config.output_path.clone()))),
        OutputFormat::WebM => Ok(Box::new(FfmpegEncoder::new(
            config.output_path.clone(),
            "libvpx-vp9",
            config.quality.crf(),
        ))),
    }
}

// ============================================================================
// FFmpeg-based Encoder (MP4, WebM) - uses system ffmpeg command
// ============================================================================

pub struct FfmpegEncoder {
    output_path: PathBuf,
    temp_dir: Option<TempDir>,
    frame_count: u64,
    fps: u32,
    width: u32,
    height: u32,
    codec: String,
    crf: u8,
}

impl FfmpegEncoder {
    pub fn new(output_path: PathBuf, codec: &str, crf: u8) -> Self {
        Self {
            output_path,
            temp_dir: None,
            frame_count: 0,
            fps: 30,
            width: 0,
            height: 0,
            codec: codec.to_string(),
            crf,
        }
    }
}

impl Encoder for FfmpegEncoder {
    fn initialize(&mut self, width: u32, height: u32, fps: u32) -> anyhow::Result<()> {
        self.temp_dir = Some(TempDir::new()?);
        self.fps = fps;
        // H.264/VP9 require dimensions divisible by 2
        self.width = width;
        self.height = height;
        Ok(())
    }

    fn encode_frame(&mut self, frame: &RawFrame) -> anyhow::Result<()> {
        let temp_dir = self
            .temp_dir
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Encoder not initialized"))?;

        // Convert BGRA to RGBA
        let mut rgba_data = vec![0u8; frame.data.len()];
        for i in 0..(frame.width * frame.height) as usize {
            let idx = i * 4;
            rgba_data[idx] = frame.data[idx + 2];     // R
            rgba_data[idx + 1] = frame.data[idx + 1]; // G
            rgba_data[idx + 2] = frame.data[idx];     // B
            rgba_data[idx + 3] = frame.data[idx + 3]; // A
        }

        let img: ImageBuffer<Rgba<u8>, _> =
            ImageBuffer::from_raw(frame.width, frame.height, rgba_data)
                .ok_or_else(|| anyhow::anyhow!("Failed to create image buffer"))?;

        let frame_path = temp_dir
            .path()
            .join(format!("frame_{:08}.png", self.frame_count));
        img.save(&frame_path)?;

        self.frame_count += 1;
        Ok(())
    }

    fn finalize(&mut self) -> anyhow::Result<()> {
        let temp_dir = self
            .temp_dir
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Encoder not initialized"))?;

        // Check if ffmpeg is available
        let ffmpeg_check = Command::new("ffmpeg").arg("-version").output();

        if ffmpeg_check.is_err() {
            anyhow::bail!(
                "ffmpeg not found. Please install ffmpeg to encode MP4/WebM videos.\n\
                 On macOS: brew install ffmpeg"
            );
        }

        let input_pattern = temp_dir.path().join("frame_%08d.png");
        let output = &self.output_path;

        let mut cmd = Command::new("ffmpeg");
        cmd.args([
            "-y",
            "-framerate",
            &self.fps.to_string(),
            "-i",
            input_pattern.to_str().unwrap(),
            // Scale to even dimensions (required by H.264/VP9)
            "-vf",
            "scale=trunc(iw/2)*2:trunc(ih/2)*2",
            "-c:v",
            &self.codec,
            "-crf",
            &self.crf.to_string(),
            "-pix_fmt",
            "yuv420p",
        ]);

        // Add codec-specific options
        if self.codec == "libvpx-vp9" {
            cmd.args(["-b:v", "0"]);
        }

        cmd.arg(output.to_str().unwrap());

        let result = cmd.output()?;

        if !result.status.success() {
            let stderr = String::from_utf8_lossy(&result.stderr);
            anyhow::bail!("ffmpeg encoding failed: {}", stderr);
        }

        Ok(())
    }
}

// ============================================================================
// GIF Encoder (using gifski)
// ============================================================================

pub struct GifEncoder {
    output_path: PathBuf,
    collector: Option<gifski::Collector>,
    writer_handle: Option<std::thread::JoinHandle<Result<(), gifski::Error>>>,
    frame_count: u64,
    fps: u32,
}

impl GifEncoder {
    pub fn new(output_path: PathBuf) -> Self {
        Self {
            output_path,
            collector: None,
            writer_handle: None,
            frame_count: 0,
            fps: 30,
        }
    }
}

impl Encoder for GifEncoder {
    fn initialize(&mut self, width: u32, height: u32, fps: u32) -> anyhow::Result<()> {
        let settings = gifski::Settings {
            width: Some(width),
            height: Some(height),
            quality: 90,
            fast: false,
            repeat: gifski::Repeat::Infinite,
        };

        let (collector, writer) = gifski::new(settings)?;

        let output_path = self.output_path.clone();
        self.writer_handle = Some(std::thread::spawn(move || {
            let file = std::fs::File::create(output_path)?;
            writer.write(file, &mut gifski::progress::NoProgress {})
        }));

        self.collector = Some(collector);
        self.fps = fps;

        Ok(())
    }

    fn encode_frame(&mut self, frame: &RawFrame) -> anyhow::Result<()> {
        let collector = self
            .collector
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("Collector not initialized"))?;

        // Convert BGRA to RGBA
        let mut rgba = vec![rgb::RGBA8::default(); (frame.width * frame.height) as usize];
        for i in 0..(frame.width * frame.height) as usize {
            let idx = i * 4;
            rgba[i] = rgb::RGBA8 {
                r: frame.data[idx + 2],
                g: frame.data[idx + 1],
                b: frame.data[idx],
                a: frame.data[idx + 3],
            };
        }

        let img = imgref::Img::new(rgba, frame.width as usize, frame.height as usize);

        let timestamp = self.frame_count as f64 / self.fps as f64;
        collector.add_frame_rgba(self.frame_count as usize, img, timestamp)?;

        self.frame_count += 1;

        Ok(())
    }

    fn finalize(&mut self) -> anyhow::Result<()> {
        // Drop collector to signal writer that no more frames are coming
        drop(self.collector.take());

        // Wait for writer to finish
        if let Some(handle) = self.writer_handle.take() {
            handle
                .join()
                .map_err(|_| anyhow::anyhow!("Writer thread panicked"))??;
        }

        Ok(())
    }
}
