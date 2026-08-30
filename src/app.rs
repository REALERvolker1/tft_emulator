//! Command-line, transport-thread, and SDL integration for the simulator.

use std::io::{self, Read, Write};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use clap::{Parser, ValueEnum};
use sdl3::event::Event;
use sdl3::keyboard::Keycode;
use sdl3::pixels::PixelFormat;
use sdl3::render::FRect;
use thiserror::Error;
use tracing::{error, warn};

use crate::controller::{self, Controller};
use crate::{ErrorPolicy, FrameSnapshot, ProtocolError, ProtocolReader};

/// Supported TFT command profiles.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, ValueEnum)]
#[value(rename_all = "kebab-case")]
pub enum ControllerKind {
    Ili9341,
    #[default]
    Ili9486,
    Ili9488,
    St7789v,
    St7735s,
    Hx8357d,
}

impl ControllerKind {
    pub const fn spelling(self) -> &'static str {
        match self {
            Self::Ili9341 => "ili9341",
            Self::Ili9486 => "ili9486",
            Self::Ili9488 => "ili9488",
            Self::St7789v => "st7789v",
            Self::St7735s => "st7735s",
            Self::Hx8357d => "hx8357d",
        }
    }
}

/// ST7735S panel geometry. The geometry is a panel property, rather than a
/// transport setting, so it is selected independently from the controller.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, ValueEnum)]
pub enum St7735Geometry {
    #[default]
    #[value(name = "128x160")]
    W128H160,
    #[value(name = "132x162")]
    W132H162,
    #[value(name = "132x132")]
    W132H132,
}

impl St7735Geometry {
    pub const fn dimensions(self) -> (u16, u16) {
        match self {
            Self::W128H160 => (128, 160),
            Self::W132H162 => (132, 162),
            Self::W132H132 => (132, 132),
        }
    }

    pub const fn spelling(self) -> &'static str {
        match self {
            Self::W128H160 => "128x160",
            Self::W132H162 => "132x162",
            Self::W132H132 => "132x132",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, ValueEnum)]
#[value(rename_all = "kebab-case")]
pub enum CliErrorPolicy {
    /// Keep going after malformed controller commands (the default).
    #[default]
    Warn,
    /// Stop at the first malformed controller command.
    Strict,
}

impl From<CliErrorPolicy> for ErrorPolicy {
    fn from(policy: CliErrorPolicy) -> Self {
        match policy {
            CliErrorPolicy::Warn => Self::Warn,
            CliErrorPolicy::Strict => Self::Strict,
        }
    }
}

/// SDL and protocol options. stdout is intentionally not used by this layer:
/// it belongs exclusively to raw bytes returned by protocol Read records.
#[derive(Clone, Debug, Parser)]
#[command(name = "tft-emulator", about = "SDL3 TFT controller simulator")]
pub struct Cli {
    /// Controller profile to emulate.
    #[arg(long, value_enum, default_value_t = ControllerKind::Ili9486)]
    pub controller: ControllerKind,

    /// Controller error handling policy.
    #[arg(long = "error-policy", alias = "policy", value_enum, default_value_t = CliErrorPolicy::Warn)]
    pub error_policy: CliErrorPolicy,

    /// ST7735S panel geometry (ignored for other controllers).
    #[arg(long = "st7735-geometry", alias = "geometry", value_enum, default_value_t = St7735Geometry::W128H160)]
    pub st7735_geometry: St7735Geometry,

    /// Initial window scale; resizing remains unrestricted.
    #[arg(long, default_value_t = 2, value_parser = clap::value_parser!(u32).range(1..=16))]
    pub scale: u32,
}

impl Cli {
    pub const fn dimensions(&self) -> (u16, u16) {
        match self.controller {
            ControllerKind::Ili9341 => (240, 320),
            ControllerKind::Ili9486 | ControllerKind::Ili9488 => (320, 480),
            ControllerKind::St7789v => (240, 320),
            ControllerKind::St7735s => self.st7735_geometry.dimensions(),
            ControllerKind::Hx8357d => (320, 480),
        }
    }
}

#[derive(Debug, Error)]
pub enum AppError {
    #[error("SDL error: {0}")]
    Sdl(String),
    #[error("simulator worker failed: {0}")]
    Worker(String),
    #[error("simulator worker panicked")]
    WorkerPanic,
    #[error("window dimensions overflow")]
    WindowDimensions,
}

type LatestFrame = Arc<Mutex<Option<FrameSnapshot>>>;
type WorkerResult = Result<(), String>;

/// Start the sole stdin/model/stdout worker. SDL is never touched by this
/// thread, and no other thread reads stdin or writes stdout.
pub fn spawn_worker(
    controller_kind: ControllerKind,
    geometry: St7735Geometry,
    policy: CliErrorPolicy,
) -> (
    JoinHandle<()>,
    LatestFrame,
    Receiver<WorkerResult>,
    Sender<()>,
) {
    let latest_frame = Arc::new(Mutex::new(None));
    let worker_frame = Arc::clone(&latest_frame);
    let (terminal_tx, terminal_rx) = mpsc::channel();
    let (stop_tx, stop_rx) = mpsc::channel();
    let handle = thread::Builder::new()
        .name("tft-protocol".to_owned())
        .spawn(move || {
            worker_main(
                controller_kind,
                geometry,
                policy,
                stop_rx,
                worker_frame,
                terminal_tx,
            );
        })
        .expect("failed to spawn simulator worker");
    (handle, latest_frame, terminal_rx, stop_tx)
}

fn worker_main(
    controller_kind: ControllerKind,
    geometry: St7735Geometry,
    policy: CliErrorPolicy,
    stop_rx: Receiver<()>,
    latest_frame: LatestFrame,
    terminal: Sender<WorkerResult>,
) {
    let device = match controller::build_device(controller_kind.spelling(), geometry.spelling()) {
        Ok(device) => device,
        Err(message) => {
            finish(&terminal, Err(message));
            return;
        }
    };
    let mut controller = Controller::with_policy(device, policy.into());
    publish_frame(
        &latest_frame,
        controller
            .take_snapshot_if_changed()
            .expect("new controller has no published frame"),
    );

    let stdin = InterruptibleStdin::new(stop_rx);
    let mut reader = ProtocolReader::new(stdin);
    let mut stdout = io::BufWriter::new(io::stdout().lock());

    loop {
        let operation = match reader.next_record() {
            Ok(Some(operation)) => operation,
            Ok(None) => {
                finish(&terminal, Ok(()));
                return;
            }
            Err(error)
                if matches!(policy, CliErrorPolicy::Warn) && recoverable_protocol_error(&error) =>
            {
                warn!(%error, "discarded malformed protocol record");
                continue;
            }
            Err(error) => {
                if matches!(policy, CliErrorPolicy::Warn) {
                    warn!(%error, "protocol reader stopped after malformed input");
                    finish(&terminal, Ok(()));
                } else {
                    finish(&terminal, Err(error.to_string()));
                }
                return;
            }
        };

        let read_bytes = match controller.apply(operation) {
            Ok(bytes) => bytes,
            Err(error) if matches!(policy, CliErrorPolicy::Warn) => {
                warn!(%error, "ignored invalid controller operation");
                continue;
            }
            Err(error) => {
                finish(&terminal, Err(error.to_string()));
                return;
            }
        };
        if !read_bytes.is_empty()
            && let Err(error) = stdout.write_all(&read_bytes).and_then(|_| stdout.flush())
        {
            finish(&terminal, Err(format!("stdout write failed: {error}")));
            return;
        }

        if let Some(frame) = controller.take_snapshot_if_changed() {
            publish_frame(&latest_frame, frame);
        }
    }
}

fn publish_frame(latest_frame: &LatestFrame, frame: FrameSnapshot) {
    if let Ok(mut slot) = latest_frame.lock() {
        *slot = Some(frame);
    }
}

fn finish(terminal: &Sender<WorkerResult>, result: WorkerResult) {
    let _ = terminal.send(result);
}

fn recoverable_protocol_error(error: &ProtocolError) -> bool {
    matches!(
        error,
        ProtocolError::UnknownKind(_)
            | ProtocolError::PinPayload { .. }
            | ProtocolError::ReadPayload(_)
    )
}

/// Run SDL on the calling thread and leave all bus I/O to the worker.
pub fn run(cli: Cli) -> Result<(), AppError> {
    let (width, height) = cli.dimensions();
    let (worker, latest_frame, terminal, stop) =
        spawn_worker(cli.controller, cli.st7735_geometry, cli.error_policy);

    let initial_width = u32::from(width).checked_mul(cli.scale);
    let initial_height = u32::from(height).checked_mul(cli.scale);
    let (initial_width, initial_height) = match (initial_width, initial_height) {
        (Some(width), Some(height)) => (width, height),
        _ => {
            let _ = stop.send(());
            let _ = worker.join();
            return Err(AppError::WindowDimensions);
        }
    };

    let result = run_sdl(
        width,
        height,
        initial_width,
        initial_height,
        latest_frame,
        terminal,
        stop.clone(),
    );
    let _ = stop.send(());

    // stdout can legally block if its consumer stops reading. Do not let that
    // make window close hang forever. A finished worker is still joined so a
    // panic is reported.
    let deadline = Instant::now() + Duration::from_secs(1);
    while !worker.is_finished() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(10));
    }
    if worker.is_finished() {
        if worker.join().is_err() {
            return Err(AppError::WorkerPanic);
        }
    } else {
        warn!("simulator worker did not stop within one second; detaching it");
    }
    result
}

fn run_sdl(
    width: u16,
    height: u16,
    initial_width: u32,
    initial_height: u32,
    latest_frame: LatestFrame,
    worker_result: Receiver<WorkerResult>,
    stop: Sender<()>,
) -> Result<(), AppError> {
    let sdl = sdl3::init().map_err(|error| AppError::Sdl(error.to_string()))?;
    let video = sdl
        .video()
        .map_err(|error| AppError::Sdl(error.to_string()))?;
    let window = video
        .window("TFT emulator", initial_width, initial_height)
        .position_centered()
        .resizable()
        .build()
        .map_err(|error| AppError::Sdl(error.to_string()))?;
    let mut canvas = window.into_canvas();
    let texture_creator = canvas.texture_creator();
    let mut texture = texture_creator
        .create_texture_streaming(PixelFormat::RGB24, u32::from(width), u32::from(height))
        .map_err(|error| AppError::Sdl(error.to_string()))?;
    let mut bytes = vec![0; usize::from(width) * usize::from(height) * 3];
    texture
        .update(None, &bytes, usize::from(width) * 3)
        .map_err(|error| AppError::Sdl(error.to_string()))?;
    let mut event_pump = sdl
        .event_pump()
        .map_err(|error| AppError::Sdl(error.to_string()))?;
    let mut terminal = None;
    let mut refresh_rate_millihz = 60_000;
    let mut frame_period = refresh_period(refresh_rate_millihz);
    let mut next_present = Instant::now();

    'running: loop {
        for event in event_pump.poll_iter() {
            if matches!(
                event,
                Event::Quit { .. }
                    | Event::KeyDown {
                        keycode: Some(Keycode::Escape),
                        ..
                    }
            ) {
                let _ = stop.send(());
                break 'running;
            }
        }

        if let Some(frame) = latest_frame
            .lock()
            .map_err(|_| AppError::Worker("frame slot lock was poisoned".to_owned()))?
            .take()
        {
            update_frame(&mut texture, &mut bytes, &frame)?;
            if frame.refresh_rate_millihz != refresh_rate_millihz {
                refresh_rate_millihz = frame.refresh_rate_millihz;
                frame_period = refresh_period(refresh_rate_millihz);
                next_present = Instant::now();
            }
        }
        match worker_result.try_recv() {
            Ok(result) => terminal = Some(result),
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                terminal = Some(Err("simulator worker disconnected".to_owned()));
            }
        }
        if terminal.is_some() {
            break;
        }

        let now = Instant::now();
        if now >= next_present {
            let (output_width, output_height) = canvas
                .output_size()
                .map_err(|error| AppError::Sdl(error.to_string()))?;
            canvas.clear();
            canvas
                .copy(
                    &texture,
                    None,
                    Some(FRect::new(
                        0.0,
                        0.0,
                        output_width as f32,
                        output_height as f32,
                    )),
                )
                .map_err(|error| AppError::Sdl(error.to_string()))?;
            canvas.present();
            next_present += frame_period;
            if next_present <= now {
                next_present = now + frame_period;
            }
        }
        thread::sleep(
            next_present
                .saturating_duration_since(Instant::now())
                .min(Duration::from_millis(4)),
        );
    }

    match terminal {
        Some(Ok(())) | None => Ok(()),
        Some(Err(error)) => {
            error!(%error, "simulator terminated with an error");
            Err(AppError::Worker(error))
        }
    }
}

fn refresh_period(millihz: u32) -> Duration {
    let millihz = u64::from(millihz.clamp(1, 1_000_000_000));
    Duration::from_nanos(1_000_000_000_000 / millihz)
}

fn update_frame(
    texture: &mut sdl3::render::Texture<'_>,
    bytes: &mut Vec<u8>,
    frame: &FrameSnapshot,
) -> Result<(), AppError> {
    frame.write_rgb_bytes(bytes);
    texture
        .update(None, bytes, usize::from(frame.width) * 3)
        .map_err(|error| AppError::Sdl(error.to_string()))
}

/// A Read implementation that periodically checks a stop channel. SDL must
/// remain responsive even when its stdin is an interactive pipe with no data.
struct InterruptibleStdin {
    input: io::Stdin,
    stop: Receiver<()>,
    #[cfg(unix)]
    fd: std::os::fd::RawFd,
}

impl InterruptibleStdin {
    fn new(stop: Receiver<()>) -> Self {
        let input = io::stdin();
        Self {
            #[cfg(unix)]
            fd: std::os::fd::AsRawFd::as_raw_fd(&input),
            input,
            stop,
        }
    }
}

#[cfg(unix)]
#[repr(C)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}

#[cfg(unix)]
unsafe extern "C" {
    fn poll(fds: *mut PollFd, count: usize, timeout: i32) -> i32;
}

impl Read for InterruptibleStdin {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if buffer.is_empty() {
            return Ok(0);
        }
        #[cfg(unix)]
        {
            loop {
                match self.stop.try_recv() {
                    Ok(()) | Err(TryRecvError::Disconnected) => return Ok(0),
                    Err(TryRecvError::Empty) => {}
                }
                let mut poll_fd = PollFd {
                    fd: self.fd,
                    events: 0x0001,
                    revents: 0,
                };
                // A short timeout lets the stop channel wake the parser
                // without a second stdin-reading thread.
                let ready = unsafe { poll(&mut poll_fd, 1, 50) };
                if ready < 0 {
                    let error = io::Error::last_os_error();
                    if error.kind() == io::ErrorKind::Interrupted {
                        continue;
                    }
                    return Err(error);
                }
                if ready == 0 {
                    continue;
                }
                return self.input.read(buffer);
            }
        }
        #[cfg(not(unix))]
        {
            match self.stop.try_recv() {
                Ok(()) | Err(TryRecvError::Disconnected) => Ok(0),
                Err(TryRecvError::Empty) => self.input.read(buffer),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::refresh_period;
    use std::time::Duration;

    #[test]
    fn presentation_period_tracks_millihertz() {
        assert_eq!(refresh_period(50_000), Duration::from_millis(20));
        assert_eq!(refresh_period(60_000), Duration::from_nanos(16_666_666));
    }
}
