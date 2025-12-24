<div align="center">

# screen-recorder

**Minimalist CLI screen recorder for macOS with an interactive wizard.**

[![CI](https://img.shields.io/badge/CI-passing-brightgreen)](/)
[![crates.io](https://img.shields.io/badge/crates.io-v0.1.0-orange)](/)
[![platform](https://img.shields.io/badge/platform-macOS-blue)](/)
[![rust](https://img.shields.io/badge/rust-1.70+-red)](/)
[![license](https://img.shields.io/badge/license-MIT-lightgrey)](/)

<br>

<img src="https://github.com/user-attachments/assets/demo.gif" alt="screen-recorder demo" width="600">

</div>

---

## Features

- **Interactive Wizard** - Guided setup walks you through all recording options
- **Multiple Formats** - Export to MP4, GIF, or WebM
- **Quality Presets** - Low, Medium, High, and Lossless options
- **Flexible Capture** - Full screen or custom region
- **Framerate Control** - 15, 24, 30, or 60 fps
- **Duration Limits** - Optional auto-stop after set duration
- **Clean CLI** - Simple flags for scripting and automation

## Installation

### From source

```bash
git clone https://github.com/cesarferreira/screen-recorder
cd screen-recorder
cargo build --release
```

The binary will be at `./target/release/screen-recorder`

### Requirements

- macOS 12.3+ (uses ScreenCaptureKit)
- [FFmpeg](https://ffmpeg.org/) for MP4/WebM encoding (`brew install ffmpeg`)
- Screen Recording permission (System Preferences → Privacy & Security → Screen Recording)

## Usage

### Interactive Wizard (Recommended)

```bash
screen-recorder
```

The wizard guides you through:

```
  Screen Recorder Wizard

? Output filename: recording_20241224_143022
? What would you like to capture? Full screen (primary display)
? Frame rate: 30 fps (standard)
? Quality preset: Medium (balanced)
? Set a maximum duration? No
? Output format: MP4 (H.264, universal)

Recording Settings:
  Output:    recording_20241224_143022.mp4
  Format:    MP4 (H.264, universal)
  Area:      Full screen
  Framerate: 30 fps
  Quality:   Medium

? Start recording? Yes

Recording... Press Ctrl+C to stop
```

### Record a Specific Window

```bash
# Interactive: select from running apps
screen-recorder record-window -o demo.gif

# Direct: specify the app name
screen-recorder record-window -o terminal.gif --app Terminal --fps 15 -d 10

# With padding around the window
screen-recorder record-window -o code.mp4 --app "Visual Studio Code" --padding 20
```

### Direct Recording

```bash
# Record to MP4 at 30fps
screen-recorder record -o video.mp4

# Create a GIF (10 second duration, 15fps)
screen-recorder record -o demo.gif -d 10 --fps 15

# High quality WebM
screen-recorder record -o video.webm -q high --fps 60

# Record a specific region
screen-recorder record -o region.mp4 --region 0,0,1920,1080
```

### Other Commands

```bash
# List available displays
screen-recorder list

# Check/request permissions
screen-recorder permissions

# Show help
screen-recorder --help
```

## CLI Reference

```
screen-recorder [COMMAND]

Commands:
  record         Start recording with specified options
  wizard         Interactive wizard to configure and start recording
  record-window  Record a specific application window
  list           List available capture targets
  select-region  Interactively select a region to get coordinates
  permissions    Check and request screen recording permissions
  help           Print this message or the help of the given subcommand(s)
```

### Record Options

| Flag | Description | Default |
|------|-------------|---------|
| `-o, --output` | Output file path | required |
| `-f, --format` | Output format (mp4, gif, webm) | mp4 |
| `--fps` | Frame rate (15, 24, 30, 60) | 30 |
| `-q, --quality` | Quality preset (low, medium, high, lossless) | medium |
| `-d, --duration` | Maximum duration in seconds | unlimited |
| `--region` | Custom region (x,y,width,height) | full screen |

### Record-Window Options

| Flag | Description | Default |
|------|-------------|---------|
| `-o, --output` | Output file path | required |
| `-a, --app` | Application name (e.g., "Terminal", "iTerm") | interactive |
| `-f, --format` | Output format (mp4, gif, webm) | mp4 |
| `--fps` | Frame rate (15, 24, 30, 60) | 30 |
| `-q, --quality` | Quality preset (low, medium, high, lossless) | medium |
| `-d, --duration` | Maximum duration in seconds | unlimited |
| `--padding` | Padding around window in pixels | 0 |

## Output Formats

| Format | Encoder | Best For |
|--------|---------|----------|
| **MP4** | H.264 via FFmpeg | Universal compatibility, sharing |
| **GIF** | gifski (high quality) | Documentation, READMEs, web |
| **WebM** | VP9 via FFmpeg | Web, open format |

## License

MIT

