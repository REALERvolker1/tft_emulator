//! Sitronix ST7735S command/register profile.
//!
//! The part has one controller core but three documented memory bases.  This
//! module keeps those bases explicit: panel offsets are not guessed from the
//! host window size.  Registers which control analog voltages, gate timing,
//! gamma ladders, OTP, or parallel interfaces are retained as bytes only;
//! there is no deterministic RGB/panel-circuit effect to simulate for them.

use super::common;
use super::{
    CommandDescriptor, ControllerError, ControllerState, DeviceModel, ParameterForm, RefreshMode,
    ResetKind,
};

/// Memory base selected by the ST7735S GM pins.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum St7735sGeometry {
    /// GM=00, 132 RGB columns by 162 rows.
    Rgb132x162,
    /// GM=01, 132 RGB columns by 132 rows.
    Rgb132x132,
    /// GM=11, 128 RGB columns by 160 rows.
    Rgb128x160,
}

impl St7735sGeometry {
    pub const fn dimensions(self) -> (u16, u16) {
        match self {
            Self::Rgb132x162 => (132, 162),
            Self::Rgb132x132 => (132, 132),
            Self::Rgb128x160 => (128, 160),
        }
    }

    const fn partial_end(self) -> u16 {
        match self {
            // The reset table specifies A2 for the 132x162 partial end,
            // although the active memory ends at A1.  Preserve that register
            // default rather than silently normalising documented state.
            Self::Rgb132x162 => 0x00a2,
            Self::Rgb132x132 => 0x0083,
            Self::Rgb128x160 => 0x009f,
        }
    }
}

/// Alias useful to callers that describe this as a display profile.
pub type GeometryProfile = St7735sGeometry;

/// ST7735S device model.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct St7735s {
    pub geometry: St7735sGeometry,
}

/// Upper-case part-number alias.
pub type ST7735S = St7735s;

impl St7735s {
    pub const fn new(geometry: St7735sGeometry) -> Self {
        Self { geometry }
    }
    pub const fn rgb132x162() -> Self {
        Self::new(St7735sGeometry::Rgb132x162)
    }
    pub const fn rgb132x132() -> Self {
        Self::new(St7735sGeometry::Rgb132x132)
    }
    pub const fn rgb128x160() -> Self {
        Self::new(St7735sGeometry::Rgb128x160)
    }
}

impl Default for St7735s {
    fn default() -> Self {
        Self::rgb132x162()
    }
}

impl DeviceModel for St7735s {
    fn name(&self) -> &'static str {
        "ST7735S"
    }
    fn dimensions(&self) -> (u16, u16) {
        self.geometry.dimensions()
    }

    fn command(&self, opcode: u8) -> Option<&'static CommandDescriptor> {
        Some(match opcode {
            0x00 => &NOP,
            0x01 => &SWRESET,
            0x04 => &RDDID,
            0x09 => &RDDST,
            0x0a => &RDDPM,
            0x0b => &RDDMADCTL,
            0x0c => &RDDCOLMOD,
            0x0d => &RDDIM,
            0x0e => &RDDSM,
            0x0f => &RDDSDR,
            0x10 => &SLPIN,
            0x11 => &SLPOUT,
            0x12 => &PTLON,
            0x13 => &NORON,
            0x20 => &INVOFF,
            0x21 => &INVON,
            0x26 => &GAMSET,
            0x28 => &DISPOFF,
            0x29 => &DISPON,
            0x2a => &CASET,
            0x2b => &RASET,
            0x2c => &RAMWR,
            0x2d => &RGBSET,
            0x2e => &RAMRD,
            0x30 => &PTLAR,
            0x33 => &SCRLAR,
            0x34 => &TEOFF,
            0x35 => &TEON,
            0x36 => &MADCTL,
            0x37 => &VSCSAD,
            0x38 => &IDMOFF,
            0x39 => &IDMON,
            0x3a => &COLMOD,
            0xda => &RDID1,
            0xdb => &RDID2,
            0xdc => &RDID3,
            0xb1 => &FRMCTR1,
            0xb2 => &FRMCTR2,
            0xb3 => &FRMCTR3,
            0xb4 => &INVCTR,
            0xc0 => &PWCTR1,
            0xc1 => &PWCTR2,
            0xc2 => &PWCTR3,
            0xc3 => &PWCTR4,
            0xc4 => &PWCTR5,
            0xc5 => &VMCTR1,
            0xc7 => &VMOFCTR,
            0xd1 => &WRID2,
            0xd2 => &WRID3,
            0xd9 => &NVFCTR1,
            0xde => &NVFCTR2,
            0xdf => &NVFCTR3,
            0xe0 => &GAMCTRP1,
            0xe1 => &GAMCTRN1,
            0xfc => &GCV,
            _ => return None,
        })
    }

    fn reset(&self, state: &mut ControllerState, kind: ResetKind) {
        // Controller::apply performs the common hardware reset before this
        // hook.  ST7735S software reset is handled by the command function:
        // unlike the generic DCS helper it preserves GRAM, MADCTL and COLMOD.
        if matches!(kind, ResetKind::Hardware) {
            seed_defaults(state, self.geometry);
        }
    }
}

const fn command(
    opcode: u8,
    name: &'static str,
    parameters: ParameterForm,
    write: super::WriteHandler,
    read: Option<super::ReadHandler>,
) -> CommandDescriptor {
    CommandDescriptor::new(opcode, name, parameters, write, read)
}

// Keep one named, instrumented handler for every command.  These controls are
// documented but have no ideal-RGB effect; Controller::execute retains their
// exact bytes in the register map before calling us.
macro_rules! noop_handlers {
    ($(($name:ident, $label:literal)),+ $(,)?) => {$ (
        #[tracing::instrument(level = "debug", skip(state, parameters))]
        fn $name(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
            let _ = (state, parameters);
            Ok(())
        }
    )+ };
}

noop_handlers!(
    (nop, "NOP"),
    (gamma_set, "GAMSET"),
    (rgb_set, "RGBSET"),
    (read_display_id_command, "RDDID"),
    (read_display_status_command, "RDDST"),
    (read_power_mode_command, "RDDPM"),
    (read_madctl_command, "RDDMADCTL"),
    (read_colmod_command, "RDDCOLMOD"),
    (read_image_mode_command, "RDDIM"),
    (read_signal_mode_command, "RDDSM"),
    (read_self_diagnostic_command, "RDDSDR"),
    (read_id1_command, "RDID1"),
    (read_id2_command, "RDID2"),
    (read_id3_command, "RDID3"),
    (power_control_1, "PWCTR1"),
    (power_control_2, "PWCTR2"),
    (power_control_3, "PWCTR3"),
    (power_control_4, "PWCTR4"),
    (power_control_5, "PWCTR5"),
    (vcom_control, "VMCTR1"),
    (vcom_offset_control, "VMOFCTR"),
    (write_id2, "WRID2"),
    (write_id3, "WRID3"),
    (nvm_control_1, "NVFCTR1"),
    (nvm_read_command, "NVFCTR2"),
    (nvm_write_command, "NVFCTR3"),
    (gamma_positive, "GAMCTRP1"),
    (gamma_negative, "GAMCTRN1"),
    (gate_clock_variable, "GCV"),
);

/// The data sheet gives a nominal 850 kHz internal oscillator.  Its actual
/// electrical frequency varies by device, but using the documented nominal is
/// the only deterministic pacing model available to the simulator.
const ST7735S_FOSC_HZ: u64 = 850_000;

fn frame_rate_millihz(geometry: St7735sGeometry, rtn: u8, front: u8, back: u8) -> u32 {
    let line = u64::from(geometry.dimensions().1);
    let line_period = (u64::from(rtn & 0x0f) * 2 + 40)
        * (line + u64::from(front & 0x3f) + u64::from(back & 0x3f) + 2);
    ((ST7735S_FOSC_HZ * 1_000) / line_period).max(1) as u32
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
fn frame_rate_normal(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    state.set_refresh_rate(
        RefreshMode::Normal,
        frame_rate_millihz(
            state_geometry(state),
            parameters[0],
            parameters[1],
            parameters[2],
        ),
    );
    Ok(())
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
fn frame_rate_idle(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
    state.set_refresh_rate(
        RefreshMode::Idle,
        frame_rate_millihz(
            state_geometry(state),
            parameters[0],
            parameters[1],
            parameters[2],
        ),
    );
    Ok(())
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
fn frame_rate_partial(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    let offset = if register_byte(state, 0xb4, 0).unwrap_or(7) & 1 != 0 {
        3
    } else {
        0
    };
    state.set_refresh_rate(
        RefreshMode::Partial,
        frame_rate_millihz(
            state_geometry(state),
            parameters[offset],
            parameters[offset + 1],
            parameters[offset + 2],
        ),
    );
    Ok(())
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
fn inversion_control(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    let _ = parameters;
    // B4 NLC selects whether FRMCTR3's dot or column-inversion triplet is
    // active. Re-evaluate partial pacing when that selection changes.
    if let Some(frame_rate) = state.register(0xb3)
        && frame_rate.len() == 6
    {
        let offset = if parameters[0] & 1 != 0 { 3 } else { 0 };
        state.set_refresh_rate(
            RefreshMode::Partial,
            frame_rate_millihz(
                state_geometry(state),
                frame_rate[offset],
                frame_rate[offset + 1],
                frame_rate[offset + 2],
            ),
        );
    }
    Ok(())
}

fn register_byte(state: &ControllerState, opcode: u8, index: usize) -> Option<u8> {
    state
        .register(opcode)
        .and_then(|bytes| bytes.get(index))
        .copied()
}

fn state_geometry(state: &ControllerState) -> St7735sGeometry {
    match (state.gram.width(), state.gram.height()) {
        (132, 162) => St7735sGeometry::Rgb132x162,
        (132, 132) => St7735sGeometry::Rgb132x132,
        _ => St7735sGeometry::Rgb128x160,
    }
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
fn software_reset_command(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    let _ = parameters;
    // Software reset leaves frame memory, MADCTL and COLMOD unchanged (the
    // reset tables explicitly call out those three retention rules).
    let madctl = state.madctl;
    let pixel_format = state.pixel_format;
    let geometry = state_geometry(state);
    let (width, height) = geometry.dimensions();
    state.address_window.column_start = 0;
    state.address_window.row_start = 0;
    if madctl.row_column_exchanged() {
        state.address_window.column_end = height.saturating_sub(1);
        state.address_window.row_end = width.saturating_sub(1);
    } else {
        state.address_window.column_end = width.saturating_sub(1);
        state.address_window.row_end = height.saturating_sub(1);
    }
    state.display_on = false;
    state.sleeping = true;
    state.idle = false;
    state.partial = false;
    state.inversion = false;
    state.all_pixels_on = false;
    state.all_pixels_off = false;
    state.partial_area = Some((
        0,
        match height {
            162 => 0x00a2,
            _ => height.saturating_sub(1),
        },
    ));
    state.scroll.top_fixed = 0;
    state.scroll.scrolling_rows = height;
    state.scroll.bottom_fixed = 0;
    state.scroll.start = 0;
    state.tearing_effect = false;
    state.tearing_scanline_mode = false;
    state.tearing_scanline = 0;
    state.brightness = 0xff;
    state.display_control = 0;
    state.adaptive_brightness = 0;
    state.minimum_brightness = 0;
    state.registers.clear();
    state.set_pixel_format(pixel_format);
    seed_defaults(state, geometry);
    state.set_register(0x36, &[madctl.0]);
    state.set_register(0x3a, &[pixel_format.dcs_value()]);
    if madctl.row_column_exchanged() {
        state.set_register(0x2a, &[0, 0, (height >> 8) as u8, height as u8 - 1]);
        state.set_register(0x2b, &[0, 0, (width >> 8) as u8, width as u8 - 1]);
    }
    Ok(())
}

macro_rules! delegate_handlers {
    ($(($name:ident, $target:ident)),+ $(,)?) => {$ (
        #[tracing::instrument(level = "debug", skip(state, parameters))]
        fn $name(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
            common::$target(state, parameters)
        }
    )+ };
}

delegate_handlers!(
    (sleep_in, sleep_in),
    (sleep_out, sleep_out),
    (partial_mode_on, partial_mode_on),
    (normal_mode_on, normal_mode_on),
    (inversion_off, inversion_off),
    (inversion_on, inversion_on),
    (display_off, display_off),
    (display_on, display_on),
    (column_address_set, column_address_set),
    (row_address_set, page_address_set),
    (memory_read_command, memory_read_command),
    (partial_area, partial_area),
    (scroll_area, vertical_scroll_definition),
    (tearing_effect_off, tearing_effect_off),
    (tearing_effect_on, tearing_effect_on),
    (memory_access_control, memory_access_control),
    (vertical_scroll_start, vertical_scroll_start),
    (idle_mode_off, idle_mode_off),
    (idle_mode_on, idle_mode_on),
);

#[tracing::instrument(level = "debug", skip(state, parameters))]
fn interface_pixel_format(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    if !matches!(parameters[0], 0x03 | 0x05 | 0x06) {
        return Err(ControllerError::InvalidParameter {
            opcode: 0x3a,
            message: format!("unsupported ST7735S pixel format 0x{:02x}", parameters[0]),
        });
    }
    common::interface_pixel_format(state, parameters)
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
fn memory_write(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
    common::memory_write(state, parameters)
}

#[tracing::instrument(level = "debug", skip(state))]
fn read_display_id(state: &ControllerState) -> Vec<u8> {
    let _ = state;
    vec![0x7c, 0x00, 0x00]
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_display_status(state: &ControllerState) -> Vec<u8> {
    // The first byte is BSTON (booster is on after SLPOUT), followed by the
    // documented MADCTL/status fields.  Undefined diagnostic bits are zero.
    let b0 = u8::from(!state.sleeping) << 7 | state.madctl.0 & 0x7c;
    let gamma = state
        .register(0x26)
        .and_then(|v| v.first())
        .copied()
        .unwrap_or(1)
        & 7;
    let b1 = (state.pixel_format.dcs_value() & 7) << 4
        | (u8::from(state.idle) << 3)
        | (u8::from(state.partial) << 2)
        | (u8::from(!state.sleeping) << 1)
        | u8::from(!state.partial && !state.idle);
    let b2 = (u8::from(state.inversion) << 5)
        | (u8::from(state.display_on) << 2)
        | (u8::from(state.tearing_effect) << 1)
        | (gamma >> 2);
    let b3 = (gamma & 3) << 6 | u8::from(state.tearing_scanline_mode) << 5;
    vec![b0, b1, b2, b3]
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_power_mode(state: &ControllerState) -> Vec<u8> {
    // BSTON, IDMON, PTLON, SLPOUT, NORON, DISON, D1, D0.
    vec![
        u8::from(!state.sleeping) << 7
            | u8::from(state.idle) << 6
            | u8::from(state.partial) << 5
            | u8::from(!state.sleeping) << 4
            | u8::from(!state.partial) << 3
            | u8::from(state.display_on) << 2,
    ]
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_madctl(state: &ControllerState) -> Vec<u8> {
    vec![state.madctl.0 & 0xfc]
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_colmod(state: &ControllerState) -> Vec<u8> {
    vec![state.pixel_format.dcs_value()]
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_image_mode(state: &ControllerState) -> Vec<u8> {
    let gamma = state
        .register(0x26)
        .and_then(|v| v.first())
        .copied()
        .unwrap_or(1)
        & 7;
    vec![(u8::from(state.inversion) << 5) | gamma]
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_signal_mode(state: &ControllerState) -> Vec<u8> {
    vec![u8::from(state.tearing_effect) << 7 | u8::from(state.tearing_scanline_mode) << 6]
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_self_diagnostic(state: &ControllerState) -> Vec<u8> {
    let _ = state;
    vec![0]
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_memory(state: &ControllerState) -> Vec<u8> {
    common::memory_read(state)
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_id1(state: &ControllerState) -> Vec<u8> {
    let _ = state;
    vec![0x7c]
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_id2(state: &ControllerState) -> Vec<u8> {
    vec![
        state
            .register(0xdb)
            .and_then(|v| v.first())
            .copied()
            .unwrap_or(0),
    ]
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_id3(state: &ControllerState) -> Vec<u8> {
    vec![
        state
            .register(0xdc)
            .and_then(|v| v.first())
            .copied()
            .unwrap_or(0),
    ]
}

macro_rules! descriptors {
    ($(static $name:ident = ($opcode:expr, $label:literal, $len:expr, $write:ident);)+) => {$ (
        static $name: CommandDescriptor = command($opcode, $label, ParameterForm::Exact($len), $write, None);
    )+ };
}

static NOP: CommandDescriptor = command(0x00, "NOP", ParameterForm::Exact(0), nop, None);
static SWRESET: CommandDescriptor = command(
    0x01,
    "SWRESET",
    ParameterForm::Exact(0),
    software_reset_command,
    None,
);
static RDDID: CommandDescriptor = command(
    0x04,
    "RDDID",
    ParameterForm::Exact(0),
    read_display_id_command,
    Some(read_display_id),
);
static RDDST: CommandDescriptor = command(
    0x09,
    "RDDST",
    ParameterForm::Exact(0),
    read_display_status_command,
    Some(read_display_status),
);
static RDDPM: CommandDescriptor = command(
    0x0a,
    "RDDPM",
    ParameterForm::Exact(0),
    read_power_mode_command,
    Some(read_power_mode),
);
static RDDMADCTL: CommandDescriptor = command(
    0x0b,
    "RDDMADCTL",
    ParameterForm::Exact(0),
    read_madctl_command,
    Some(read_madctl),
);
static RDDCOLMOD: CommandDescriptor = command(
    0x0c,
    "RDDCOLMOD",
    ParameterForm::Exact(0),
    read_colmod_command,
    Some(read_colmod),
);
static RDDIM: CommandDescriptor = command(
    0x0d,
    "RDDIM",
    ParameterForm::Exact(0),
    read_image_mode_command,
    Some(read_image_mode),
);
static RDDSM: CommandDescriptor = command(
    0x0e,
    "RDDSM",
    ParameterForm::Exact(0),
    read_signal_mode_command,
    Some(read_signal_mode),
);
static RDDSDR: CommandDescriptor = command(
    0x0f,
    "RDDSDR",
    ParameterForm::Exact(0),
    read_self_diagnostic_command,
    Some(read_self_diagnostic),
);
descriptors! {
 static SLPIN=(0x10,"SLPIN",0,sleep_in); static SLPOUT=(0x11,"SLPOUT",0,sleep_out);
 static PTLON=(0x12,"PTLON",0,partial_mode_on); static NORON=(0x13,"NORON",0,normal_mode_on);
 static INVOFF=(0x20,"INVOFF",0,inversion_off); static INVON=(0x21,"INVON",0,inversion_on);
 static GAMSET=(0x26,"GAMSET",1,gamma_set); static DISPOFF=(0x28,"DISPOFF",0,display_off);
 static DISPON=(0x29,"DISPON",0,display_on); static CASET=(0x2a,"CASET",4,column_address_set);
 static RASET=(0x2b,"RASET",4,row_address_set);
}
static RAMWR: CommandDescriptor = command(0x2c, "RAMWR", ParameterForm::Stream, memory_write, None);
static RGBSET: CommandDescriptor =
    command(0x2d, "RGBSET", ParameterForm::Exact(128), rgb_set, None);
static RAMRD: CommandDescriptor = command(
    0x2e,
    "RAMRD",
    ParameterForm::Exact(0),
    memory_read_command,
    Some(read_memory),
);
descriptors! {
 static PTLAR=(0x30,"PTLAR",4,partial_area); static SCRLAR=(0x33,"SCRLAR",6,scroll_area);
 static TEOFF=(0x34,"TEOFF",0,tearing_effect_off); static TEON=(0x35,"TEON",1,tearing_effect_on);
 static MADCTL=(0x36,"MADCTL",1,memory_access_control); static VSCSAD=(0x37,"VSCSAD",2,vertical_scroll_start);
 static IDMOFF=(0x38,"IDMOFF",0,idle_mode_off); static IDMON=(0x39,"IDMON",0,idle_mode_on);
 static COLMOD=(0x3a,"COLMOD",1,interface_pixel_format);
}
static RDID1: CommandDescriptor = command(
    0xda,
    "RDID1",
    ParameterForm::Exact(0),
    read_id1_command,
    Some(read_id1),
);
static RDID2: CommandDescriptor = command(
    0xdb,
    "RDID2",
    ParameterForm::Exact(0),
    read_id2_command,
    Some(read_id2),
);
static RDID3: CommandDescriptor = command(
    0xdc,
    "RDID3",
    ParameterForm::Exact(0),
    read_id3_command,
    Some(read_id3),
);
descriptors! {
 static FRMCTR1=(0xb1,"FRMCTR1",3,frame_rate_normal); static FRMCTR2=(0xb2,"FRMCTR2",3,frame_rate_idle);
 static FRMCTR3=(0xb3,"FRMCTR3",6,frame_rate_partial); static INVCTR=(0xb4,"INVCTR",1,inversion_control);
 static PWCTR1=(0xc0,"PWCTR1",3,power_control_1); static PWCTR2=(0xc1,"PWCTR2",1,power_control_2);
 static PWCTR3=(0xc2,"PWCTR3",2,power_control_3); static PWCTR4=(0xc3,"PWCTR4",2,power_control_4);
 static PWCTR5=(0xc4,"PWCTR5",2,power_control_5); static VMCTR1=(0xc5,"VMCTR1",1,vcom_control);
 static VMOFCTR=(0xc7,"VMOFCTR",1,vcom_offset_control); static WRID2=(0xd1,"WRID2",1,write_id2);
 static WRID3=(0xd2,"WRID3",1,write_id3); static NVFCTR1=(0xd9,"NVFCTR1",1,nvm_control_1);
 static NVFCTR2=(0xde,"NVFCTR2",2,nvm_read_command); static NVFCTR3=(0xdf,"NVFCTR3",2,nvm_write_command);
 static GAMCTRP1=(0xe0,"GAMCTRP1",16,gamma_positive); static GAMCTRN1=(0xe1,"GAMCTRN1",16,gamma_negative);
 static GCV=(0xfc,"GCV",1,gate_clock_variable);
}

const fn frame_rate_default(geometry: St7735sGeometry) -> &'static [u8] {
    match geometry {
        St7735sGeometry::Rgb132x162 => &[0x05, 0x3a, 0x3a],
        St7735sGeometry::Rgb132x132 => &[0x08, 0x3b, 0x3b],
        St7735sGeometry::Rgb128x160 => &[0x05, 0x3c, 0x3c],
    }
}

const fn frame_rate_partial_default(geometry: St7735sGeometry) -> &'static [u8] {
    match geometry {
        St7735sGeometry::Rgb132x162 => &[0x05, 0x3a, 0x3a, 0x05, 0x3a, 0x3a],
        St7735sGeometry::Rgb132x132 => &[0x08, 0x3b, 0x3b, 0x08, 0x3b, 0x3b],
        St7735sGeometry::Rgb128x160 => &[0x05, 0x3c, 0x3c, 0x05, 0x3c, 0x3c],
    }
}

fn seed_defaults(state: &mut ControllerState, geometry: St7735sGeometry) {
    let (width, height) = geometry.dimensions();
    let defaults: &[(u8, &[u8])] = &[
        (0x04, &[0x7c, 0, 0]),
        (0x26, &[1]),
        (0x36, &[0]),
        (0x3a, &[0x06]),
        (0x51, &[0xff]),
        (0x53, &[0]),
        (0x55, &[0]),
        (0x5e, &[0]),
        (0x2a, &[0, 0, (width >> 8) as u8, width as u8 - 1]),
        (0x2b, &[0, 0, (height >> 8) as u8, height as u8 - 1]),
        (
            0x30,
            &[
                0,
                0,
                (geometry.partial_end() >> 8) as u8,
                geometry.partial_end() as u8,
            ],
        ),
        (0x33, &[0, 0, (height >> 8) as u8, height as u8, 0, 0]),
        (0x34, &[]),
        (0x35, &[0]),
        (0x37, &[0, 0]),
        (0xda, &[0x7c]),
        (0xdb, &[0]),
        (0xdc, &[0]),
        // Frame-rate defaults are geometry-specific in the datasheet.
        (0xb1, frame_rate_default(geometry)),
        (0xb2, frame_rate_default(geometry)),
        (0xb3, frame_rate_partial_default(geometry)),
        (0xb4, &[7]),
        (0xc0, &[0xa8, 8, 0x84]),
        (0xc1, &[0xc0]),
        (0xc2, &[0x0a, 0]),
        (0xc3, &[0x8a, 0x26]),
        (0xc4, &[0x8a, 0xee]),
        (0xc5, &[5]),
        (0xc7, &[0x10]),
        (0xd1, &[0]),
        (0xd2, &[0]),
        (0xd9, &[0]),
        (0xde, &[0xf5, 0xa5]),
        (0xdf, &[0x3a, 0xa5]),
        (0xe0, &[0; 16]),
        (0xe1, &[0; 16]),
        (0xfc, &[0x80]),
    ];
    for &(opcode, bytes) in defaults {
        state.set_register(opcode, bytes);
    }
    // Initialize pacing from the same register bytes exposed to the host.
    let normal = frame_rate_default(geometry);
    state.set_refresh_rate(
        RefreshMode::Normal,
        frame_rate_millihz(geometry, normal[0], normal[1], normal[2]),
    );
    state.set_refresh_rate(
        RefreshMode::Idle,
        frame_rate_millihz(geometry, normal[0], normal[1], normal[2]),
    );
    let partial = frame_rate_partial_default(geometry);
    let offset = if partial_in_column_inversion(state) {
        3
    } else {
        0
    };
    state.set_refresh_rate(
        RefreshMode::Partial,
        frame_rate_millihz(
            geometry,
            partial[offset],
            partial[offset + 1],
            partial[offset + 2],
        ),
    );
}

fn partial_in_column_inversion(state: &ControllerState) -> bool {
    register_byte(state, 0xb4, 0).unwrap_or(7) & 1 != 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BusOp, Controller, ErrorPolicy};

    #[test]
    fn all_geometry_profiles_have_documented_dimensions() {
        assert_eq!(St7735s::rgb132x162().dimensions(), (132, 162));
        assert_eq!(St7735s::rgb132x132().dimensions(), (132, 132));
        assert_eq!(St7735s::rgb128x160().dimensions(), (128, 160));
    }

    #[test]
    fn documented_lengths_and_defaults_are_exposed() {
        let d = St7735s::rgb132x162();
        assert_eq!(
            d.command(0x2d).unwrap().parameters,
            ParameterForm::Exact(128)
        );
        assert_eq!(
            d.command(0xe0).unwrap().parameters,
            ParameterForm::Exact(16)
        );
        let c = Controller::with_policy(Box::new(d), ErrorPolicy::Strict);
        assert_eq!(c.state().register(0xc0), Some(&[0xa8, 8, 0x84][..]));
        assert_eq!(c.state().register(0x33), Some(&[0, 0, 0, 162, 0, 0][..]));
    }

    #[test]
    fn default_rates_use_geometry_line_and_nominal_oscillator() {
        let c = Controller::with_policy(Box::new(St7735s::rgb132x162()), ErrorPolicy::Strict);
        // 850000*1000 / ((5*2+40) * (162+58+58+2)).
        assert_eq!(c.state().refresh_rates.normal_millihz, 60_714);
        assert_eq!(c.state().refresh_rates.idle_millihz, 60_714);
        assert_eq!(c.state().refresh_rates.partial_millihz, 60_714);
    }

    #[test]
    fn frame_rate_commands_update_their_mode() {
        let mut c = Controller::with_policy(Box::new(St7735s::rgb132x162()), ErrorPolicy::Strict);
        c.apply(BusOp::CsAssert).unwrap();
        c.apply(BusOp::Command(vec![0xb1])).unwrap();
        c.apply(BusOp::Data(vec![0, 1, 1])).unwrap();
        assert_eq!(c.state().refresh_rates.normal_millihz, 128_012);
        c.apply(BusOp::Command(vec![0xb3])).unwrap();
        c.apply(BusOp::Data(vec![0, 1, 1, 15, 2, 2])).unwrap();
        // B4 defaults to NLC=1, selecting FRMCTR3's column-inversion triplet.
        assert_eq!(c.state().refresh_rates.partial_millihz, 72_278);
        c.apply(BusOp::Command(vec![0xb4])).unwrap();
        c.apply(BusOp::Data(vec![0])).unwrap();
        assert_eq!(c.state().refresh_rates.partial_millihz, 128_012);
    }

    #[test]
    fn id_and_status_reads_are_raw_bytes() {
        let mut c = Controller::with_policy(Box::new(St7735s::rgb128x160()), ErrorPolicy::Strict);
        c.apply(BusOp::CsAssert).unwrap();
        c.apply(BusOp::Command(vec![0x04])).unwrap();
        assert_eq!(
            c.apply(BusOp::Read { clocks: 24 }).unwrap(),
            vec![0x7c, 0, 0]
        );
        c.apply(BusOp::Command(vec![0x0a])).unwrap();
        assert_eq!(c.apply(BusOp::Read { clocks: 8 }).unwrap(), vec![8]);
    }

    #[test]
    fn software_reset_retains_st7735s_madctl_colmod_and_gram() {
        let mut c = Controller::with_policy(Box::new(St7735s::rgb132x162()), ErrorPolicy::Strict);
        c.apply(BusOp::CsAssert).unwrap();
        c.apply(BusOp::Command(vec![0x11, 0x29, 0x36])).unwrap();
        c.apply(BusOp::Data(vec![0xa0])).unwrap();
        c.apply(BusOp::Command(vec![0x3a])).unwrap();
        c.apply(BusOp::Data(vec![0x05])).unwrap();
        c.apply(BusOp::Command(vec![0x2c])).unwrap();
        c.apply(BusOp::Data(vec![0xf8, 0, 0])).unwrap();
        c.apply(BusOp::Command(vec![0x01])).unwrap();
        assert_eq!(c.state().madctl.0, 0xa0);
        assert_eq!(c.state().pixel_format.dcs_value(), 0x05);
        assert_eq!(
            c.state().gram.get(131, 0),
            Some(crate::Rgb888::new(255, 0, 0))
        );
        assert!(c.state().sleeping);
    }
}
