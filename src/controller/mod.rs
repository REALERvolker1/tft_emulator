//! Shared command engine and the interface implemented by controller models.

pub mod common;
pub mod hx8357d;
pub mod ili9341;
pub mod ili9486;
pub mod ili9488;
pub mod st7735s;
pub mod st7789v;

use std::collections::BTreeMap;

use thiserror::Error;
use tracing::warn;

use crate::model::{
    AddressWindow, FrameSnapshot, Gram, Madctl, PixelFormat, PixelUnpacker, Rgb888,
};
use crate::protocol::BusOp;

pub const MAX_COMMAND_PARAMETERS: usize = 16 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParameterForm {
    Exact(usize),
    Range {
        minimum: usize,
        maximum: usize,
    },
    /// Data is delivered to the handler incrementally. The handler is first
    /// called with an empty slice when the command becomes active.
    Stream,
}

pub type WriteHandler = fn(&mut ControllerState, &[u8]) -> Result<(), ControllerError>;
pub type ReadHandler = fn(&ControllerState) -> Vec<u8>;

/// A descriptor is static so a device can expose a table without per-command
/// allocation. Device commands take precedence over common DCS descriptors.
#[derive(Clone, Copy)]
pub struct CommandDescriptor {
    pub opcode: u8,
    pub name: &'static str,
    pub parameters: ParameterForm,
    pub write: WriteHandler,
    pub read: Option<ReadHandler>,
}

impl CommandDescriptor {
    pub const fn new(
        opcode: u8,
        name: &'static str,
        parameters: ParameterForm,
        write: WriteHandler,
        read: Option<ReadHandler>,
    ) -> Self {
        Self {
            opcode,
            name,
            parameters,
            write,
            read,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResetKind {
    Hardware,
    Software,
}

/// Interface supplied by each per-device module.
///
/// A model only needs dimensions and its device-specific descriptor lookup.
/// `reset` can establish power-on register values after the shared reset.
pub trait DeviceModel: Send + Sync {
    fn name(&self) -> &'static str;
    fn dimensions(&self) -> (u16, u16);
    fn command(&self, opcode: u8) -> Option<&'static CommandDescriptor>;
    fn reset(&self, _state: &mut ControllerState, _kind: ResetKind) {}
}

/// Construct a profile from its command-line spelling.
pub fn build_device(name: &str, geometry: &str) -> Result<Box<dyn DeviceModel>, String> {
    match name {
        "ili9341" => Ok(Box::new(ili9341::Ili9341::new())),
        "ili9486" => Ok(Box::new(ili9486::Ili9486::new())),
        "ili9488" => Ok(Box::new(ili9488::Ili9488)),
        "st7789v" => Ok(Box::new(st7789v::St7789v)),
        "st7735s" => {
            let geometry = match geometry {
                "132x162" => st7735s::St7735sGeometry::Rgb132x162,
                "132x132" => st7735s::St7735sGeometry::Rgb132x132,
                "128x160" => st7735s::St7735sGeometry::Rgb128x160,
                other => return Err(format!("unsupported ST7735S geometry {other:?}")),
            };
            Ok(Box::new(st7735s::St7735s::new(geometry)))
        }
        "hx8357d" => Ok(Box::new(hx8357d::Hx8357d::new())),
        other => Err(format!("unknown controller profile {other:?}")),
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ErrorPolicy {
    #[default]
    Warn,
    Strict,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ScrollState {
    pub top_fixed: u16,
    pub scrolling_rows: u16,
    pub bottom_fixed: u16,
    pub start: u16,
}

impl ScrollState {
    pub const fn new(height: u16) -> Self {
        Self {
            top_fixed: 0,
            scrolling_rows: height,
            bottom_fixed: 0,
            start: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RefreshMode {
    Normal,
    Idle,
    Partial,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RefreshRates {
    pub normal_millihz: u32,
    pub idle_millihz: u32,
    pub partial_millihz: u32,
}

impl Default for RefreshRates {
    fn default() -> Self {
        Self {
            normal_millihz: 60_000,
            idle_millihz: 60_000,
            partial_millihz: 60_000,
        }
    }
}

/// Mutable state intentionally exposed to descriptor handlers. Handlers should
/// prefer the methods where an invariant is involved and use `registers` for
/// controller-specific register state/readback.
pub struct ControllerState {
    pub gram: Gram,
    pub address_window: AddressWindow,
    pub madctl: Madctl,
    pub pixel_format: PixelFormat,
    pub display_on: bool,
    pub sleeping: bool,
    pub idle: bool,
    pub partial: bool,
    pub inversion: bool,
    pub all_pixels_on: bool,
    pub all_pixels_off: bool,
    pub partial_area: Option<(u16, u16)>,
    pub scroll: ScrollState,
    pub tearing_effect: bool,
    pub tearing_scanline_mode: bool,
    pub tearing_scanline: u16,
    pub brightness: u8,
    pub display_control: u8,
    pub adaptive_brightness: u8,
    pub minimum_brightness: u8,
    pub refresh_rates: RefreshRates,
    pub registers: BTreeMap<u8, Vec<u8>>,
    cursor_column: u16,
    cursor_row: u16,
    unpacker: PixelUnpacker,
}

impl ControllerState {
    pub fn new(width: u16, height: u16) -> Self {
        let gram = Gram::new(width, height);
        let mut state = Self {
            gram,
            address_window: AddressWindow::full(width, height),
            madctl: Madctl(0),
            pixel_format: PixelFormat::Bits18,
            display_on: false,
            sleeping: true,
            idle: false,
            partial: false,
            inversion: false,
            all_pixels_on: false,
            all_pixels_off: false,
            partial_area: Some((0, height.saturating_sub(1))),
            scroll: ScrollState::new(height),
            tearing_effect: false,
            tearing_scanline_mode: false,
            tearing_scanline: 0,
            brightness: 0xff,
            display_control: 0,
            adaptive_brightness: 0,
            minimum_brightness: 0,
            refresh_rates: RefreshRates::default(),
            registers: BTreeMap::new(),
            cursor_column: 0,
            cursor_row: 0,
            unpacker: PixelUnpacker::new(PixelFormat::Bits18),
        };
        state.seed_common_registers();
        state
    }

    /// Hardware reset preserves GRAM on the modeled controllers. Real power-on
    /// RAM is unspecified, so construction starts from deterministic black.
    pub fn hardware_reset(&mut self) {
        self.reset_register_state();
    }

    /// DCS software reset leaves GRAM untouched; this makes unspecified silicon
    /// retention deterministic while matching the documented command state reset.
    pub fn software_reset(&mut self) {
        self.reset_register_state();
    }

    fn reset_register_state(&mut self) {
        let width = self.gram.width();
        let height = self.gram.height();
        self.address_window = AddressWindow::full(width, height);
        self.madctl = Madctl(0);
        self.pixel_format = PixelFormat::Bits18;
        self.display_on = false;
        self.sleeping = true;
        self.idle = false;
        self.partial = false;
        self.inversion = false;
        self.all_pixels_on = false;
        self.all_pixels_off = false;
        self.partial_area = Some((0, height.saturating_sub(1)));
        self.scroll = ScrollState::new(height);
        self.tearing_effect = false;
        self.tearing_scanline_mode = false;
        self.tearing_scanline = 0;
        self.brightness = 0xff;
        self.display_control = 0;
        self.adaptive_brightness = 0;
        self.minimum_brightness = 0;
        self.refresh_rates = RefreshRates::default();
        self.cursor_column = 0;
        self.cursor_row = 0;
        self.unpacker.set_format(self.pixel_format);
        self.registers.clear();
        self.seed_common_registers();
    }

    fn seed_common_registers(&mut self) {
        self.registers.insert(0x36, vec![self.madctl.0]);
        self.registers
            .insert(0x3a, vec![self.pixel_format.dcs_value()]);
        self.registers.insert(0x51, vec![self.brightness]);
        self.registers.insert(0x53, vec![self.display_control]);
        self.registers.insert(0x55, vec![self.adaptive_brightness]);
        self.registers.insert(0x5e, vec![self.minimum_brightness]);
    }

    pub fn set_register(&mut self, opcode: u8, value: &[u8]) {
        self.registers.insert(opcode, value.to_vec());
    }

    pub fn register(&self, opcode: u8) -> Option<&[u8]> {
        self.registers.get(&opcode).map(Vec::as_slice)
    }

    pub fn set_pixel_format(&mut self, format: PixelFormat) {
        self.pixel_format = format;
        self.unpacker.set_format(format);
    }

    pub fn set_refresh_rate(&mut self, mode: RefreshMode, millihz: u32) {
        // Invalid/reserved timing values are handled by the command. Keep SDL
        // pacing finite even if a datasheet formula rounds to zero.
        let millihz = millihz.max(1);
        match mode {
            RefreshMode::Normal => self.refresh_rates.normal_millihz = millihz,
            RefreshMode::Idle => self.refresh_rates.idle_millihz = millihz,
            RefreshMode::Partial => self.refresh_rates.partial_millihz = millihz,
        }
    }

    pub const fn active_refresh_rate_millihz(&self) -> u32 {
        if self.idle {
            self.refresh_rates.idle_millihz
        } else if self.partial {
            self.refresh_rates.partial_millihz
        } else {
            self.refresh_rates.normal_millihz
        }
    }

    pub fn begin_memory_write(&mut self) {
        self.cursor_column = self.address_window.column_start;
        self.cursor_row = self.address_window.row_start;
        self.unpacker.reset_alignment();
    }

    pub fn write_memory(&mut self, bytes: &[u8]) {
        let pixels = self.unpacker.push(bytes);
        for mut pixel in pixels {
            if self.madctl.bgr() {
                pixel = pixel.swap_red_blue();
            }
            if let Some((x, y)) = self.madctl.map(
                self.cursor_column,
                self.cursor_row,
                self.gram.width(),
                self.gram.height(),
            ) {
                self.gram.set(x, y, pixel);
            }
            self.advance_cursor();
        }
    }

    fn advance_cursor(&mut self) {
        // Invalid/reversed windows are documented as undefined by the devices.
        // We choose a stable no-op cursor instead of emulating random silicon.
        if self.address_window.column_start > self.address_window.column_end
            || self.address_window.row_start > self.address_window.row_end
        {
            return;
        }
        if self.madctl.row_column_exchanged() {
            if self.cursor_row < self.address_window.row_end {
                self.cursor_row += 1;
            } else {
                self.cursor_row = self.address_window.row_start;
                if self.cursor_column < self.address_window.column_end {
                    self.cursor_column += 1;
                } else {
                    self.cursor_column = self.address_window.column_start;
                }
            }
        } else if self.cursor_column < self.address_window.column_end {
            self.cursor_column += 1;
        } else {
            self.cursor_column = self.address_window.column_start;
            if self.cursor_row < self.address_window.row_end {
                self.cursor_row += 1;
            } else {
                self.cursor_row = self.address_window.row_start;
            }
        }
    }

    pub fn snapshot(&self) -> FrameSnapshot {
        let width = self.gram.width();
        let height = self.gram.height();
        let mut pixels = vec![Rgb888::BLACK; usize::from(width) * usize::from(height)];
        if self.display_on && !self.sleeping {
            for y in 0..height {
                let source_y = self.scrolled_row(y);
                for x in 0..width {
                    let visible = !self.partial
                        || self
                            .partial_area
                            .is_some_and(|(start, end)| y >= start && y <= end);
                    let mut pixel = if !visible || self.all_pixels_off {
                        Rgb888::BLACK
                    } else if self.all_pixels_on {
                        Rgb888::new(255, 255, 255)
                    } else {
                        self.gram.get(x, source_y).unwrap_or(Rgb888::BLACK)
                    };
                    if self.idle {
                        pixel = pixel.idle_quantized();
                    }
                    if self.inversion {
                        pixel = pixel.inverted();
                    }
                    pixels[usize::from(y) * usize::from(width) + usize::from(x)] = pixel;
                }
            }
        }
        FrameSnapshot {
            width,
            height,
            pixels,
            generation: self.gram.generation(),
            refresh_rate_millihz: self.active_refresh_rate_millihz(),
        }
    }

    fn scrolled_row(&self, output_row: u16) -> u16 {
        let top = self.scroll.top_fixed;
        let area = self.scroll.scrolling_rows;
        let height = self.gram.height();
        if area == 0
            || top.saturating_add(area) > height
            || output_row < top
            || output_row >= top + area
        {
            return output_row;
        }
        let offset = self.scroll.start.saturating_sub(top) % area;
        top + (output_row - top + offset) % area
    }
}

#[derive(Debug, Error)]
pub enum ControllerError {
    #[error("bus operation while chip select is released")]
    ChipNotSelected,
    #[error("bus operation while hardware reset is asserted")]
    HeldInReset,
    #[error("unsupported command 0x{0:02x}")]
    UnknownCommand(u8),
    #[error("command 0x{opcode:02x} expected {expected} parameter bytes, got {actual}")]
    ParameterCount {
        opcode: u8,
        expected: String,
        actual: usize,
    },
    #[error("command parameter buffer exceeds {MAX_COMMAND_PARAMETERS} bytes")]
    ParametersTooLarge,
    #[error("command 0x{opcode:02x} rejected its parameters: {message}")]
    InvalidParameter { opcode: u8, message: String },
}

struct PendingCommand {
    opcode: u8,
    descriptor: Option<&'static CommandDescriptor>,
    parameters: Vec<u8>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct FrameKey {
    gram_generation: u64,
    display_on: bool,
    sleeping: bool,
    idle: bool,
    partial: bool,
    inversion: bool,
    all_pixels_on: bool,
    all_pixels_off: bool,
    partial_area: Option<(u16, u16)>,
    scroll: ScrollState,
    refresh_rate_millihz: u32,
}

impl FrameKey {
    // Keep this key in sync with ControllerState::snapshot. Register and bus
    // state that cannot affect the rendered frame intentionally stays out.
    fn from_state(state: &ControllerState) -> Self {
        Self {
            gram_generation: state.gram.generation(),
            display_on: state.display_on,
            sleeping: state.sleeping,
            idle: state.idle,
            partial: state.partial,
            inversion: state.inversion,
            all_pixels_on: state.all_pixels_on,
            all_pixels_off: state.all_pixels_off,
            partial_area: state.partial_area,
            scroll: state.scroll,
            refresh_rate_millihz: state.active_refresh_rate_millihz(),
        }
    }
}

pub struct Controller {
    device: Box<dyn DeviceModel>,
    state: ControllerState,
    policy: ErrorPolicy,
    chip_selected: bool,
    reset_asserted: bool,
    pending: Option<PendingCommand>,
    current_command: Option<u8>,
    last_snapshot_key: Option<FrameKey>,
}

impl Controller {
    /// Construct a controller with the default warn-and-continue policy.
    pub fn new(device: Box<dyn DeviceModel>) -> Self {
        Self::with_policy(device, ErrorPolicy::Warn)
    }

    pub fn with_policy(device: Box<dyn DeviceModel>, policy: ErrorPolicy) -> Self {
        let (width, height) = device.dimensions();
        let mut state = ControllerState::new(width, height);
        device.reset(&mut state, ResetKind::Hardware);
        Self {
            device,
            state,
            policy,
            chip_selected: false,
            reset_asserted: false,
            pending: None,
            current_command: None,
            last_snapshot_key: None,
        }
    }

    pub fn set_error_policy(&mut self, policy: ErrorPolicy) {
        self.policy = policy;
    }

    pub fn state(&self) -> &ControllerState {
        &self.state
    }
    pub fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }
    pub fn device_name(&self) -> &'static str {
        self.device.name()
    }
    pub fn snapshot(&self) -> FrameSnapshot {
        self.state.snapshot()
    }

    /// Build a frame only when state that affects presentation has changed.
    pub fn take_snapshot_if_changed(&mut self) -> Option<FrameSnapshot> {
        let key = FrameKey::from_state(&self.state);
        if self.last_snapshot_key == Some(key) {
            return None;
        }
        self.last_snapshot_key = Some(key);
        Some(self.state.snapshot())
    }

    /// Apply one transport record. Only Read returns bytes; callers must write
    /// those bytes directly to stdout without logging or framing.
    pub fn apply(&mut self, operation: BusOp) -> Result<Vec<u8>, ControllerError> {
        match operation {
            BusOp::ResetAssert => {
                self.reset_asserted = true;
                self.pending = None;
                self.current_command = None;
                self.state.hardware_reset();
                self.device.reset(&mut self.state, ResetKind::Hardware);
                Ok(Vec::new())
            }
            BusOp::ResetRelease => {
                self.reset_asserted = false;
                Ok(Vec::new())
            }
            BusOp::CsAssert => {
                self.chip_selected = true;
                Ok(Vec::new())
            }
            BusOp::CsRelease => {
                let result = self.finalize_pending();
                self.chip_selected = false;
                result.map(|()| Vec::new())
            }
            BusOp::Command(commands) => {
                if !self.bus_ready()? {
                    return Ok(Vec::new());
                }
                for opcode in commands {
                    self.activate_command(opcode)?;
                }
                Ok(Vec::new())
            }
            BusOp::Data(data) => {
                if !self.bus_ready()? {
                    return Ok(Vec::new());
                }
                self.accept_data(&data)?;
                Ok(Vec::new())
            }
            BusOp::Read { clocks } => {
                if !self.bus_ready()? {
                    return Ok(Vec::new());
                }
                self.finalize_pending()?;
                Ok(self.read_current(clocks))
            }
        }
    }

    fn bus_ready(&self) -> Result<bool, ControllerError> {
        if self.reset_asserted {
            return self.violation(ControllerError::HeldInReset);
        }
        if !self.chip_selected {
            return self.violation(ControllerError::ChipNotSelected);
        }
        Ok(true)
    }

    fn violation(&self, error: ControllerError) -> Result<bool, ControllerError> {
        match self.policy {
            ErrorPolicy::Strict => Err(error),
            ErrorPolicy::Warn => {
                warn!(%error, "ignored invalid controller bus operation");
                Ok(false)
            }
        }
    }

    fn descriptor(&self, opcode: u8) -> Option<&'static CommandDescriptor> {
        self.device
            .command(opcode)
            .or_else(|| common::descriptor(opcode))
    }

    fn activate_command(&mut self, opcode: u8) -> Result<(), ControllerError> {
        self.finalize_pending()?;
        self.current_command = Some(opcode);
        let descriptor = self.descriptor(opcode);
        if descriptor.is_none() {
            match self.policy {
                ErrorPolicy::Strict => return Err(ControllerError::UnknownCommand(opcode)),
                ErrorPolicy::Warn => {
                    warn!(opcode, "unsupported command retained as raw register state")
                }
            }
        }
        let pending = PendingCommand {
            opcode,
            descriptor,
            parameters: Vec::new(),
        };
        if let Some(descriptor) = descriptor {
            match descriptor.parameters {
                ParameterForm::Exact(0) => {
                    let retained_interface = (
                        self.state.madctl,
                        self.state.pixel_format,
                        self.state
                            .register(0x36)
                            .and_then(|value| value.first())
                            .copied(),
                        self.state
                            .register(0x3a)
                            .and_then(|value| value.first())
                            .copied(),
                    );
                    self.execute(opcode, descriptor, &[])?;
                    if opcode == 0x01 {
                        self.device.reset(&mut self.state, ResetKind::Software);
                        // These interface registers are documented as unchanged
                        // by DCS software reset on every supported profile.
                        self.state.madctl = retained_interface.0;
                        self.state.set_pixel_format(retained_interface.1);
                        self.state.set_register(
                            0x36,
                            &[retained_interface.2.unwrap_or(retained_interface.0.0)],
                        );
                        self.state.set_register(
                            0x3a,
                            &[retained_interface
                                .3
                                .unwrap_or_else(|| retained_interface.1.dcs_value())],
                        );
                    }
                    return Ok(());
                }
                ParameterForm::Stream => {
                    let result = (descriptor.write)(&mut self.state, &[]);
                    self.handle_handler_result(result)?;
                }
                _ => {}
            }
        }
        // Unknown commands collect Data until the next boundary. This is the
        // deterministic warn-mode treatment of otherwise undefined hardware input.
        self.pending = Some(pending);
        Ok(())
    }

    fn accept_data(&mut self, data: &[u8]) -> Result<(), ControllerError> {
        let Some(mut pending) = self.pending.take() else {
            return self.handle_count_error(0, "an active command".into(), data.len());
        };
        let Some(descriptor) = pending.descriptor else {
            extend_parameters(&mut pending.parameters, data)?;
            self.pending = Some(pending);
            return Ok(());
        };
        match descriptor.parameters {
            ParameterForm::Stream => {
                let result = (descriptor.write)(&mut self.state, data);
                self.handle_handler_result(result)?;
                self.pending = Some(pending);
            }
            ParameterForm::Exact(expected) => {
                extend_parameters(&mut pending.parameters, data)?;
                if pending.parameters.len() > expected {
                    return self.handle_count_error(
                        pending.opcode,
                        expected.to_string(),
                        pending.parameters.len(),
                    );
                }
                if pending.parameters.len() == expected {
                    self.execute(pending.opcode, descriptor, &pending.parameters)?;
                } else {
                    self.pending = Some(pending);
                }
            }
            ParameterForm::Range { maximum, .. } => {
                extend_parameters(&mut pending.parameters, data)?;
                if pending.parameters.len() > maximum {
                    return self.handle_count_error(
                        pending.opcode,
                        format!("at most {maximum}"),
                        pending.parameters.len(),
                    );
                }
                self.pending = Some(pending);
            }
        }
        Ok(())
    }

    fn finalize_pending(&mut self) -> Result<(), ControllerError> {
        let Some(pending) = self.pending.take() else {
            return Ok(());
        };
        let Some(descriptor) = pending.descriptor else {
            self.state.set_register(pending.opcode, &pending.parameters);
            return Ok(());
        };
        match descriptor.parameters {
            ParameterForm::Stream => Ok(()),
            ParameterForm::Exact(expected) => self.handle_count_error(
                pending.opcode,
                expected.to_string(),
                pending.parameters.len(),
            ),
            ParameterForm::Range { minimum, maximum } if pending.parameters.len() < minimum => self
                .handle_count_error(
                    pending.opcode,
                    format!("{minimum}..={maximum}"),
                    pending.parameters.len(),
                ),
            ParameterForm::Range { .. } => {
                self.execute(pending.opcode, descriptor, &pending.parameters)
            }
        }
    }

    fn execute(
        &mut self,
        opcode: u8,
        descriptor: &'static CommandDescriptor,
        parameters: &[u8],
    ) -> Result<(), ControllerError> {
        let old_register = (!matches!(descriptor.parameters, ParameterForm::Stream)
            && !parameters.is_empty())
        .then(|| self.state.registers.insert(opcode, parameters.to_vec()));
        let result = (descriptor.write)(&mut self.state, parameters);
        if result.is_err()
            && let Some(old_register) = old_register
        {
            if let Some(old_register) = old_register {
                self.state.registers.insert(opcode, old_register);
            } else {
                self.state.registers.remove(&opcode);
            }
        }
        self.handle_handler_result(result)
    }

    fn handle_handler_result(
        &self,
        result: Result<(), ControllerError>,
    ) -> Result<(), ControllerError> {
        match (self.policy, result) {
            (_, Ok(())) => Ok(()),
            (ErrorPolicy::Strict, Err(error)) => Err(error),
            (ErrorPolicy::Warn, Err(error)) => {
                warn!(%error, "ignored invalid command parameters");
                Ok(())
            }
        }
    }

    fn handle_count_error(
        &self,
        opcode: u8,
        expected: String,
        actual: usize,
    ) -> Result<(), ControllerError> {
        let error = ControllerError::ParameterCount {
            opcode,
            expected,
            actual,
        };
        match self.policy {
            ErrorPolicy::Strict => Err(error),
            ErrorPolicy::Warn => {
                warn!(%error, "discarded malformed command parameters");
                Ok(())
            }
        }
    }

    fn read_current(&self, clocks: u32) -> Vec<u8> {
        let source = self.current_command.map_or_else(Vec::new, |opcode| {
            self.descriptor(opcode)
                .and_then(|descriptor| descriptor.read)
                .map_or_else(
                    || self.state.register(opcode).unwrap_or(&[]).to_vec(),
                    |read| read(&self.state),
                )
        });
        fit_to_clocks(source, clocks)
    }
}

fn extend_parameters(destination: &mut Vec<u8>, bytes: &[u8]) -> Result<(), ControllerError> {
    if destination.len().saturating_add(bytes.len()) > MAX_COMMAND_PARAMETERS {
        return Err(ControllerError::ParametersTooLarge);
    }
    destination.extend_from_slice(bytes);
    Ok(())
}

/// Convert a register's bytes to exactly the number of requested serial clocks.
/// Missing source bits are zero and unused low bits in the final byte are zero.
fn fit_to_clocks(mut output: Vec<u8>, clocks: u32) -> Vec<u8> {
    let byte_count = usize::try_from(clocks.div_ceil(8)).unwrap_or(usize::MAX);
    // The protocol payload is bounded, so cap pathological clock requests too.
    let byte_count = byte_count.min(MAX_COMMAND_PARAMETERS);
    output.resize(byte_count, 0);
    match (clocks % 8, output.last_mut()) {
        (0, _) | (_, None) => {}
        (remainder, Some(last)) => *last &= 0xff << (8 - remainder),
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TinyDevice;

    impl DeviceModel for TinyDevice {
        fn name(&self) -> &'static str {
            "tiny"
        }

        fn dimensions(&self) -> (u16, u16) {
            (2, 1)
        }

        fn command(&self, _opcode: u8) -> Option<&'static CommandDescriptor> {
            None
        }
    }

    fn strict_controller() -> Controller {
        Controller::with_policy(Box::new(TinyDevice), ErrorPolicy::Strict)
    }

    #[test]
    fn cs_gates_commands_and_memory_writes_render() {
        let mut controller = strict_controller();
        assert!(matches!(
            controller.apply(BusOp::Command(vec![0x11])),
            Err(ControllerError::ChipNotSelected)
        ));
        controller.apply(BusOp::CsAssert).unwrap();
        controller.apply(BusOp::Command(vec![0x11])).unwrap();
        controller.apply(BusOp::Command(vec![0x29])).unwrap();
        controller.apply(BusOp::Command(vec![0x3a])).unwrap();
        controller.apply(BusOp::Data(vec![0x05])).unwrap();
        controller.apply(BusOp::Command(vec![0x2c])).unwrap();
        controller
            .apply(BusOp::Data(vec![0xf8, 0x00, 0x07, 0xe0]))
            .unwrap();

        assert_eq!(
            controller.snapshot().pixels,
            vec![Rgb888::new(255, 0, 0), Rgb888::new(0, 255, 0)]
        );
    }

    #[test]
    fn reads_are_raw_clock_sized_bytes() {
        let mut controller = strict_controller();
        controller.apply(BusOp::CsAssert).unwrap();
        controller.apply(BusOp::Command(vec![0x36])).unwrap();
        controller.apply(BusOp::Data(vec![0xa5])).unwrap();
        assert_eq!(
            controller.apply(BusOp::Read { clocks: 5 }).unwrap(),
            vec![0xa0]
        );
    }

    #[test]
    fn hardware_and_software_reset_preserve_gram() {
        let mut state = ControllerState::new(1, 1);
        state.gram.set(0, 0, Rgb888::new(1, 2, 3));
        state.software_reset();
        assert_eq!(state.gram.get(0, 0), Some(Rgb888::new(1, 2, 3)));
        state.hardware_reset();
        assert_eq!(state.gram.get(0, 0), Some(Rgb888::new(1, 2, 3)));
    }

    #[test]
    fn mv_changes_the_memory_write_increment_axis() {
        let mut state = ControllerState::new(2, 3);
        state.madctl = Madctl(Madctl::MV);
        state.address_window = AddressWindow {
            column_start: 0,
            column_end: 2,
            row_start: 0,
            row_end: 1,
        };
        state.set_pixel_format(PixelFormat::Bits24);
        state.begin_memory_write();
        state.write_memory(&[1, 0, 0, 2, 0, 0, 3, 0, 0, 4, 0, 0, 5, 0, 0, 6, 0, 0]);

        assert_eq!(state.gram.get(0, 0), Some(Rgb888::new(1, 0, 0)));
        assert_eq!(state.gram.get(1, 0), Some(Rgb888::new(2, 0, 0)));
        assert_eq!(state.gram.get(0, 1), Some(Rgb888::new(3, 0, 0)));
        assert_eq!(state.gram.get(1, 2), Some(Rgb888::new(6, 0, 0)));
    }

    #[test]
    fn snapshots_are_built_only_for_presentation_changes() {
        let mut controller = strict_controller();
        assert!(controller.take_snapshot_if_changed().is_some());
        assert!(controller.take_snapshot_if_changed().is_none());

        controller.state_mut().set_register(0xaa, &[1]);
        assert!(controller.take_snapshot_if_changed().is_none());

        controller.state_mut().display_on = true;
        assert!(controller.take_snapshot_if_changed().is_some());
        controller
            .state_mut()
            .set_refresh_rate(RefreshMode::Normal, 50_000);
        assert!(controller.take_snapshot_if_changed().is_some());
    }

    #[test]
    fn memory_read_clips_untrusted_windows_to_gram() {
        let mut state = ControllerState::new(2, 1);
        state.address_window = AddressWindow {
            column_start: 0,
            column_end: u16::MAX,
            row_start: 0,
            row_end: u16::MAX,
        };

        assert_eq!(common::memory_read(&state), vec![0; 6]);
    }

    #[test]
    fn software_reset_retains_interface_registers_and_full_partial_area() {
        let mut controller = strict_controller();
        controller.apply(BusOp::CsAssert).unwrap();
        controller.apply(BusOp::Command(vec![0x36])).unwrap();
        controller.apply(BusOp::Data(vec![0xa0])).unwrap();
        controller.apply(BusOp::Command(vec![0x3a])).unwrap();
        controller.apply(BusOp::Data(vec![0x05])).unwrap();
        controller.apply(BusOp::Command(vec![0x01])).unwrap();

        assert_eq!(controller.state().madctl, Madctl(0xa0));
        assert_eq!(controller.state().pixel_format, PixelFormat::Bits16);
        assert_eq!(controller.state().partial_area, Some((0, 0)));
    }
}
