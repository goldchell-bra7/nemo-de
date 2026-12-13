use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

pub const PREVIEW_SECONDS: u32 = 15;

#[derive(Clone, Debug, Deserialize)]
pub struct Output {
    pub name: String,
    pub description: String,
    pub enabled: bool,
    pub scale: Option<f64>,
    pub modes: Vec<Mode>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Mode {
    pub width: u32,
    pub height: u32,
    pub refresh: f64,
    pub current: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DisplaySettings {
    pub output: String,
    pub description: String,
    pub width: u32,
    pub height: u32,
    pub refresh: f64,
    pub scale: f64,
}

impl DisplaySettings {
    pub fn new(output: &Output, mode: Mode, scale: f64) -> Self {
        Self {
            output: output.name.clone(),
            description: output.description.clone(),
            width: mode.width,
            height: mode.height,
            refresh: mode.refresh,
            scale,
        }
    }

    fn matches(&self, output: &Output) -> bool {
        self.output == output.name && self.description == output.description && output.enabled
    }

    fn available_on(&self, output: &Output) -> bool {
        self.matches(output)
            && self.scale.is_finite()
            && self.scale > 0.0
            && output.modes.iter().any(|mode| {
                mode.width == self.width
                    && mode.height == self.height
                    && (mode.refresh - self.refresh).abs() < 0.0005
            })
    }
}

pub fn outputs() -> io::Result<Vec<Output>> {
    serde_json::from_slice(&randr(&["--json"])?).map_err(io::Error::other)
}

fn randr(args: &[&str]) -> io::Result<Vec<u8>> {
    let result = Command::new("wlr-randr")
        .args(args)
        .output()
        .map_err(|error| {
            if error.kind() == io::ErrorKind::NotFound {
                io::Error::other("Install wlr-randr to configure displays.")
            } else {
                error
            }
        })?;
    if result.status.success() {
        Ok(result.stdout)
    } else {
        let message = String::from_utf8_lossy(&result.stderr);
        Err(io::Error::other(format!("wlr-randr: {}", message.trim())))
    }
}

fn apply(settings: &DisplaySettings) -> io::Result<()> {
    let mode = format!(
        "{}x{}@{:.3}Hz",
        settings.width, settings.height, settings.refresh
    );
    randr(&[
        "--output",
        &settings.output,
        "--mode",
        &mode,
        "--scale",
        &settings.scale.to_string(),
    ])?;
    Ok(())
}

fn profile() -> io::Result<PathBuf> {
    Ok(super::config_path().with_file_name("displays.json"))
}

fn saved() -> io::Result<Vec<DisplaySettings>> {
    match std::fs::read(profile()?) {
        Ok(data) => serde_json::from_slice(&data).map_err(io::Error::other),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

fn remember(settings: DisplaySettings) -> io::Result<()> {
    let mut displays = saved()?;
    displays.retain(|existing| existing.output != settings.output);
    displays.push(settings);
    let data = serde_json::to_vec_pretty(&displays).map_err(io::Error::other)?;
    super::atomic_write(&profile()?, &data)
}

pub fn restore() -> io::Result<()> {
    let displays = saved()?;
    if displays.is_empty() {
        return Ok(());
    }
    let connected = outputs()?;
    for settings in displays {
        if connected.iter().any(|output| settings.available_on(output)) {
            if let Err(error) = apply(&settings) {
                eprintln!(
                    "nemo-de: could not restore display {}: {error}",
                    settings.output
                );
            }
        }
    }
    Ok(())
}

pub fn preview(request: &str) -> io::Result<()> {
    let settings: DisplaySettings = serde_json::from_str(request).map_err(io::Error::other)?;
    let output = outputs()?
        .into_iter()
        .find(|output| settings.available_on(output))
        .ok_or_else(|| io::Error::other("The requested display mode is no longer available."))?;
    let current = output
        .modes
        .iter()
        .find(|mode| mode.current)
        .ok_or_else(|| io::Error::other("The display has no active mode to restore."))?;
    let scale = output
        .scale
        .ok_or_else(|| io::Error::other("The display has no active scale."))?;
    let previous = DisplaySettings::new(&output, *current, scale);
    apply(&settings)?;

    // The preview lives outside GTK. Closing or losing the settings window
    // closes the pipe, which restores the original mode.
    let result = (|| {
        writeln!(io::stdout().lock(), "ready")?;
        let (send, recv) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut answer = [0];
            let keep = io::stdin().read_exact(&mut answer).is_ok() && answer == *b"K";
            let _ = send.send(keep);
        });
        if recv.recv_timeout(Duration::from_secs(PREVIEW_SECONDS.into())) == Ok(true) {
            remember(settings)?;
            return Ok(true);
        }
        Ok(false)
    })();
    match result {
        Ok(true) => Ok(()),
        Ok(false) => apply(&previous),
        Err(error) => {
            apply(&previous)?;
            Err(error)
        }
    }
}
