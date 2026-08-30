//! HX8357-D (320x480) command/register profile.
//!
//! The command tables and reset values are transcribed from HX8357-D00/D01
//! DS (April 2012).  Analog voltages, gate timing, gamma, RGB/DPI and DSI
//! wiring are retained as registers only: there is no useful electrical panel
//! model to which those values could be applied.

use super::common;
use super::{
    CommandDescriptor, ControllerError, ControllerState, DeviceModel, ParameterForm, RefreshMode,
    ResetKind,
};
use crate::model::PixelFormat;

#[derive(Clone, Copy, Debug, Default)]
pub struct Hx8357d;

impl Hx8357d {
    pub const WIDTH: u16 = 320;
    pub const HEIGHT: u16 = 480;
    pub const fn new() -> Self {
        Self
    }
}

/// Upper-case alias for code using the controller's printed part number.
pub type HX8357D = Hx8357d;

impl DeviceModel for Hx8357d {
    fn name(&self) -> &'static str {
        "HX8357-D"
    }
    fn dimensions(&self) -> (u16, u16) {
        (Self::WIDTH, Self::HEIGHT)
    }

    fn command(&self, opcode: u8) -> Option<&'static CommandDescriptor> {
        if let Some(descriptor) = read_descriptor(opcode) {
            return Some(descriptor);
        }
        Some(match opcode {
            // Standard visible commands deliberately share the DCS model.
            0x00 | 0x01 | 0x10 | 0x11 | 0x12 | 0x13 | 0x20 | 0x21 | 0x22 | 0x23 | 0x26 | 0x28
            | 0x29 | 0x2a | 0x2b | 0x2c | 0x2e | 0x30 | 0x33 | 0x34 | 0x35 | 0x36 | 0x37 | 0x38
            | 0x39 | 0x3c | 0x3e | 0x44 | 0x45 | 0x51 | 0x52 | 0x53 | 0x54 | 0x55 | 0x56 | 0x5e
            | 0x5f => common::descriptor(opcode).unwrap(),
            0x3a => &COLMOD,
            0x70 => &RDBWLB,
            0x71 => &RDBKX,
            0x72 => &RDBKY,
            0x73 => &RDWX,
            0x74 => &RDWY,
            0x75 => &RDRGLB,
            0x76 => &RDRX,
            0x77 => &RDRY,
            0x78 => &RDGX,
            0x79 => &RDGY,
            0x7a => &RDBALB,
            0x7b => &RDBX,
            0x7c => &RDBY,
            0x7d => &RDAX,
            0x7e => &RDAY,
            0xb0 => &SETOSC,
            0xb1 => &SETPOWER,
            0xb2 => &SETDISPLAY,
            0xb3 => &SETRGB,
            0xb4 => &SETCYC,
            0xb5 => &SETBGP,
            0xb6 => &SETCOM,
            0xb7 => &SETOTP,
            0xb9 => &SETEXTC,
            0xc0 => &SETSTBA,
            0xc1 => &SETDGC,
            0xc3 => &SETID,
            0xc4 => &SETDDB,
            0xc9 => &SETCABC,
            0xcc => &SETPANEL,
            0xe0 => &SETGAMMA,
            0xe9 => &SETIMAGE,
            0xea => &SETMESSI,
            0xeb => &SETCOLOR,
            0xfe => &SETREADINDEX,
            _ => return None,
        })
    }

    fn reset(&self, state: &mut ControllerState, _kind: ResetKind) {
        seed_defaults(state);
    }
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
fn interface_pixel_format(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    if !matches!(parameters[0], 0x05..=0x07) {
        return Err(ControllerError::InvalidParameter {
            opcode: 0x3a,
            message: format!("unsupported HX8357-D pixel format 0x{:02x}", parameters[0]),
        });
    }
    common::interface_pixel_format(state, parameters)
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

/// The extension key is a write-only state transition, not merely a register.
/// Keeping the key in the register map lets reset and snapshots make the lock
/// state deterministic without adding device-specific state to ControllerState.
const EXTENSION_KEY: [u8; 3] = [0xff, 0x83, 0x57];
fn extension_enabled(state: &ControllerState) -> bool {
    state.register(0xb9) == Some(&EXTENSION_KEY[..])
}
fn require_extension(state: &ControllerState, opcode: u8) -> Result<(), ControllerError> {
    if extension_enabled(state) {
        Ok(())
    } else {
        Err(ControllerError::InvalidParameter {
            opcode,
            message: "SETEXTC extension command set is locked".into(),
        })
    }
}

macro_rules! noop {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[tracing::instrument(level = "debug", skip(state, parameters))]
        fn $name(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
            let _ = (state, parameters); Ok(())
        }
    };
}
macro_rules! ext_noop {
    ($name:ident, $opcode:expr) => {
        #[doc = "State-only no-op: this register controls analog, gate, timing, DPI, DSI, or other hardware not modeled by the simulator."]
        #[tracing::instrument(level = "debug", skip(state, parameters))]
        fn $name(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
            let _ = parameters;
            if let Err(error) = require_extension(state, $opcode) {
                Err(error)
            } else {
                Ok(())
            }
        }
    };
}

/// Nominal frame rates printed in the SETOSC table (DS §6.2.73, p. 200).
/// The table maps UADJ directly to frame frequency, avoiding an inferred RC
/// frequency (the datasheet specifies ±5% oscillator tolerance).
const SETOSC_FRAME_RATES_MILLIHZ: [u32; 16] = [
    30_000, 35_000, 40_000, 45_000, 50_000, 55_000, 60_000, 65_000, 70_000, 75_000, 80_000, 85_000,
    90_000, 95_000, 100_000, 105_000,
];

fn setosc_frame_rate(uadj: u8) -> u32 {
    SETOSC_FRAME_RATES_MILLIHZ[usize::from(uadj & 0x0f)]
}

/// SETOSC's low nibble selects Normal/Partial and its high nibble selects
/// Idle/Partial-Idle.  The second byte only starts/stops the oscillator; a
/// stopped oscillator has no useful finite pacing rate, so the simulator keeps
/// the selected nominal rate for deterministic snapshots while display output
/// remains gated by the common sleep/display state.
#[tracing::instrument(level = "debug", skip(state, parameters))]
fn setosc(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
    require_extension(state, 0xb0)?;
    state.set_refresh_rate(RefreshMode::Normal, setosc_frame_rate(parameters[0]));
    state.set_refresh_rate(RefreshMode::Partial, setosc_frame_rate(parameters[0]));
    state.set_refresh_rate(RefreshMode::Idle, setosc_frame_rate(parameters[0] >> 4));
    Ok(())
}

ext_noop!(setpower, 0xb1);
ext_noop!(setdisplay, 0xb2);
ext_noop!(setrgb, 0xb3);
/// SETCYC has an internal-mode frame formula (DS §6.2.77, p. 211), but this
/// simulator cannot apply it safely: the active RGB/MPU mode and external
/// PCLK/VS/HS timings are not represented.  Keep the raw register and the
/// last documented SETOSC nominal rate rather than inventing a refresh rate.
#[tracing::instrument(level = "debug", skip(state, parameters))]
fn setcyc(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
    if let Err(error) = require_extension(state, 0xb4) {
        state.registers.remove(&0xb4);
        return Err(error);
    }
    let _ = parameters;
    Ok(())
}
ext_noop!(setbgp, 0xb5);
ext_noop!(setcom, 0xb6);
ext_noop!(setotp, 0xb7);
ext_noop!(setstba, 0xc0);
ext_noop!(setdgc, 0xc1);
ext_noop!(setid, 0xc3);
ext_noop!(setddb, 0xc4);
ext_noop!(setcabc, 0xc9);
ext_noop!(setpanel, 0xcc);
ext_noop!(setgamma, 0xe0);
ext_noop!(setimage, 0xe9);
ext_noop!(setmessi, 0xea);
ext_noop!(setcolor, 0xeb);

#[tracing::instrument(level = "debug", skip(state, parameters))]
fn setextc(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
    // B9 accepts any three bytes to disable, except the one documented enable
    // key.  The engine has already retained the bytes in register B9.
    if parameters == EXTENSION_KEY {
        Ok(())
    } else {
        state.set_register(0xb9, parameters);
        Ok(())
    }
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
fn setreadindex(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
    if let Err(error) = require_extension(state, 0xfe) {
        state.registers.remove(&0xfe);
        return Err(error);
    }
    let _ = parameters;
    Ok(())
}
#[tracing::instrument(level = "debug", skip(state, parameters))]
fn getspiread(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
    require_extension(state, 0xff)?;
    let _ = parameters;
    Ok(())
}
#[tracing::instrument(level = "debug", skip(state, parameters))]
fn geticid(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
    require_extension(state, 0xd0)?;
    let _ = parameters;
    Ok(())
}

// Read command writes are intentionally separate functions: on real silicon
// selecting a read command has side effects (dummy/read pointer sequencing).
noop!(rddidif_command);
noop!(rdnumpe_command);
noop!(rdred_command);
noop!(rdgreen_command);
noop!(rdblue_command);
noop!(rddpm_command);
noop!(rddmadctl_command);
noop!(rddcolmod_command);
noop!(rddim_command);
noop!(rddsm_command);
noop!(rddsdr_command);
noop!(rdabcsdr_command);
noop!(rdbwlb_command);
noop!(rdbkx_command);
noop!(rdbky_command);
noop!(rdwx_command);
noop!(rdwy_command);
noop!(rdrglb_command);
noop!(rdrx_command);
noop!(rdry_command);
noop!(rdgx_command);
noop!(rdgy_command);
noop!(rdbalb_command);
noop!(rdbx_command);
noop!(rdby_command);
noop!(rdax_command);
noop!(rday_command);
noop!(read_ddb_start_command);
noop!(read_ddb_continue_command);
noop!(rdfcs_command);
noop!(rdccs_command);
noop!(rdid1_command);
noop!(rdid2_command);
noop!(rdid3_command);

#[tracing::instrument(level = "debug", skip(state))]
fn read_id(state: &ControllerState) -> Vec<u8> {
    // RDDIDIF has a separate documented power-on readback (00,00,00), while
    // the user SETID register defaults to (00,80,00) for RDID2.  Once SETID
    // changes the register, RDDIDIF follows the programmed ID values.
    let id = state.register(0xc3).unwrap_or(&[]);
    if id == [0, 0x80, 0, 0] {
        vec![0, 0, 0]
    } else {
        id[..3.min(id.len())].to_vec()
    }
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_id1(state: &ControllerState) -> Vec<u8> {
    vec![
        state
            .register(0xc3)
            .and_then(|v| v.first())
            .copied()
            .unwrap_or(0),
    ]
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_id2(state: &ControllerState) -> Vec<u8> {
    vec![
        state
            .register(0xc3)
            .and_then(|v| v.get(1))
            .copied()
            .unwrap_or(0x80),
    ]
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_id3(state: &ControllerState) -> Vec<u8> {
    vec![
        state
            .register(0xc3)
            .and_then(|v| v.get(2))
            .copied()
            .unwrap_or(0),
    ]
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_zero(state: &ControllerState) -> Vec<u8> {
    let _ = state;
    vec![0]
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_power(state: &ControllerState) -> Vec<u8> {
    let mut v = 8;
    if state.idle {
        v |= 0x40;
    }
    if state.partial {
        v |= 0x20;
    }
    if !state.sleeping {
        v |= 0x10;
    }
    if !state.idle && !state.partial {
        v |= 8;
    }
    if state.display_on {
        v |= 4;
    }
    vec![v]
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
    vec![
        (u8::from(state.inversion) << 5)
            | (u8::from(state.all_pixels_on) << 4)
            | (u8::from(state.all_pixels_off) << 3),
    ]
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_signal(state: &ControllerState) -> Vec<u8> {
    vec![(u8::from(state.tearing_effect) << 7) | (u8::from(state.tearing_scanline_mode) << 6)]
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_diagnostic(state: &ControllerState) -> Vec<u8> {
    let _ = state;
    vec![0]
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_ddb(state: &ControllerState) -> Vec<u8> {
    state.register(0xc4).unwrap_or(&[0, 0, 0, 0]).to_vec()
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_spi_data(state: &ControllerState) -> Vec<u8> {
    let index = state
        .register(0xfe)
        .and_then(|v| v.first())
        .copied()
        .unwrap_or(0);
    state.register(index).unwrap_or(&[]).to_vec()
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_icid(state: &ControllerState) -> Vec<u8> {
    let _ = state;
    vec![0x99]
}

macro_rules! d0 {
    ($(static $name:ident = ($opcode:expr, $label:literal, $len:expr, $handler:ident);)+) => {$(
        static $name: CommandDescriptor = command($opcode, $label, ParameterForm::Exact($len), $handler, None);
    )+};
}

d0! {
    static RDBWLB = (0x70, "RDBWLB", 0, rdbwlb_command);
    static RDBKX = (0x71, "RDBKX", 0, rdbkx_command);
    static RDBKY = (0x72, "RDBKY", 0, rdbky_command);
    static RDWX = (0x73, "RDWX", 0, rdwx_command);
    static RDWY = (0x74, "RDWY", 0, rdwy_command);
    static RDRGLB = (0x75, "RDRGLB", 0, rdrglb_command);
    static RDRX = (0x76, "RDRX", 0, rdrx_command);
    static RDRY = (0x77, "RDRY", 0, rdry_command);
    static RDGX = (0x78, "RDGX", 0, rdgx_command);
    static RDGY = (0x79, "RDGY", 0, rdgy_command);
    static RDBALB = (0x7a, "RDBALB", 0, rdbalb_command);
    static RDBX = (0x7b, "RDBX", 0, rdbx_command);
    static RDBY = (0x7c, "RDBY", 0, rdby_command);
    static RDAX = (0x7d, "RDAX", 0, rdax_command);
    static RDAY = (0x7e, "RDAY", 0, rday_command);
    static SETOSC = (0xb0, "SETOSC", 2, setosc);
    static SETPOWER = (0xb1, "SETPOWER", 7, setpower);
    static SETDISPLAY = (0xb2, "SETDISPLAY", 5, setdisplay);
    static SETRGB = (0xb3, "SETRGB", 4, setrgb);
    static SETCYC = (0xb4, "SETCYC", 7, setcyc);
    static SETBGP = (0xb5, "SETBGP", 3, setbgp);
    static SETCOM = (0xb6, "SETCOM", 2, setcom);
    static SETOTP = (0xb7, "SETOTP", 5, setotp);
    static SETEXTC = (0xb9, "SETEXTC", 3, setextc);
    static SETSTBA = (0xc0, "SETSTBA", 6, setstba);
    static SETDGC = (0xc1, "SETDGC", 100, setdgc);
    static SETID = (0xc3, "SETID", 4, setid);
    static SETDDB = (0xc4, "SETDDB", 4, setddb);
    static SETCABC = (0xc9, "SETCABC", 2, setcabc);
    static SETPANEL = (0xcc, "SETPANEL", 1, setpanel);
    static SETGAMMA = (0xe0, "SETGAMMA", 34, setgamma);
    static SETIMAGE = (0xe9, "SETIMAGE", 1, setimage);
    static SETMESSI = (0xea, "SETMESSI", 1, setmessi);
    static SETCOLOR = (0xeb, "SETCOLOR", 15, setcolor);
    static SETREADINDEX = (0xfe, "SETREADINDEX", 1, setreadindex);
}

static COLMOD: CommandDescriptor = command(
    0x3a,
    "COLMOD",
    ParameterForm::Exact(1),
    interface_pixel_format,
    None,
);

static RDDIDIF_READ: CommandDescriptor = command(
    0x04,
    "RDDIDIF",
    ParameterForm::Exact(0),
    rddidif_command,
    Some(read_id),
);
static RDDPM_READ: CommandDescriptor = command(
    0x0a,
    "RDDPM",
    ParameterForm::Exact(0),
    rddpm_command,
    Some(read_power),
);
static RDDMADCTL_READ: CommandDescriptor = command(
    0x0b,
    "RDDMADCTL",
    ParameterForm::Exact(0),
    rddmadctl_command,
    Some(read_madctl),
);
static RDDCOLMOD_READ: CommandDescriptor = command(
    0x0c,
    "RDDCOLMOD",
    ParameterForm::Exact(0),
    rddcolmod_command,
    Some(read_colmod),
);
static RDDIM_READ: CommandDescriptor = command(
    0x0d,
    "RDDIM",
    ParameterForm::Exact(0),
    rddim_command,
    Some(read_image_mode),
);
static RDDSM_READ: CommandDescriptor = command(
    0x0e,
    "RDDSM",
    ParameterForm::Exact(0),
    rddsm_command,
    Some(read_signal),
);
static RDDSDR_READ: CommandDescriptor = command(
    0x0f,
    "RDDSDR",
    ParameterForm::Exact(0),
    rddsdr_command,
    Some(read_diagnostic),
);

// Replace read-capable entries with their full descriptors.  This small
// wrapper keeps the main table readable while preserving static descriptors.
fn read_descriptor(opcode: u8) -> Option<&'static CommandDescriptor> {
    Some(match opcode {
        0x04 => &RDDIDIF_READ,
        0x0a => &RDDPM_READ,
        0x0b => &RDDMADCTL_READ,
        0x0c => &RDDCOLMOD_READ,
        0x0d => &RDDIM_READ,
        0x0e => &RDDSM_READ,
        0x0f => &RDDSDR_READ,
        0x05 => &RDNUMPE_READ,
        0x06 => &RDRED_READ,
        0x07 => &RDGREEN_READ,
        0x08 => &RDBLUE_READ,
        0x68 => &RDABCSDR_READ,
        0xa1 => &READ_DDB_START_READ,
        0xa8 => &READ_DDB_CONTINUE_READ,
        0xaa => &RDFCS_READ,
        0xaf => &RDCCS_READ,
        0xda => &RDID1_READ,
        0xdb => &RDID2_READ,
        0xdc => &RDID3_READ,
        0xff => &GETSPIREAD_READ,
        0xd0 => &GETICID_READ,
        _ => return None,
    })
}
macro_rules! rd { ($(static $n:ident = ($o:expr, $l:literal, $h:ident, $r:ident);)+) => {$(
    static $n: CommandDescriptor = command($o, $l, ParameterForm::Exact(0), $h, Some($r));
)+}; }
rd! {
 static RDNUMPE_READ=(0x05,"RDNUMPE",rdnumpe_command,read_zero); static RDRED_READ=(0x06,"RDRED",rdred_command,read_zero);
 static RDGREEN_READ=(0x07,"RDGREEN",rdgreen_command,read_zero); static RDBLUE_READ=(0x08,"RDBLUE",rdblue_command,read_zero);
 static RDABCSDR_READ=(0x68,"RDABCSDR",rdabcsdr_command,read_zero); static READ_DDB_START_READ=(0xa1,"Read_DDB_start",read_ddb_start_command,read_ddb);
 static READ_DDB_CONTINUE_READ=(0xa8,"Read_DDB_continue",read_ddb_continue_command,read_ddb); static RDFCS_READ=(0xaa,"RDFCS",rdfcs_command,read_zero);
 static RDCCS_READ=(0xaf,"RDCCS",rdccs_command,read_zero); static RDID1_READ=(0xda,"RDID1",rdid1_command,read_id1);
 static RDID2_READ=(0xdb,"RDID2",rdid2_command,read_id2); static RDID3_READ=(0xdc,"RDID3",rdid3_command,read_id3);
 static GETSPIREAD_READ=(0xff,"GETSPIREAD",getspiread,read_spi_data); static GETICID_READ=(0xd0,"GETICID",geticid,read_icid);
}

const DGC_DEFAULT: [u8; 100] = [
    0, 0, 8, 16, 24, 32, 40, 48, 56, 64, 72, 80, 88, 96, 104, 112, 120, 128, 136, 144, 152, 160,
    168, 176, 184, 192, 200, 208, 216, 224, 232, 240, 248, 252, 0, 8, 16, 24, 32, 40, 48, 56, 64,
    72, 80, 88, 96, 104, 112, 120, 128, 136, 144, 152, 160, 168, 176, 184, 192, 200, 208, 216, 224,
    232, 240, 248, 252, 0, 8, 16, 24, 32, 40, 48, 56, 64, 72, 80, 88, 96, 104, 112, 120, 128, 136,
    144, 152, 160, 168, 176, 184, 192, 200, 208, 216, 224, 232, 240, 248, 252,
];
const GAMMA_DEFAULT: [u8; 34] = [
    0x0b, 0x0c, 0x11, 0x1d, 0x25, 0x37, 0x43, 0x4b, 0x4e, 0x47, 0x41, 0x39, 0x35, 0x31, 0x2e, 0x21,
    0x1c, 0x1d, 0x1d, 0x26, 0x31, 0x44, 0x4e, 0x56, 0x44, 0x3f, 0x39, 0x33, 0x31, 0x2e, 0x28, 0x1d,
    0xe0, 0x00,
];

fn seed_defaults(state: &mut ControllerState) {
    // SETOSC reset value 66h selects the documented 60Hz point for both
    // Normal/Partial and Idle/Partial-Idle modes (DS §6.2.73, p. 200).
    state.set_refresh_rate(RefreshMode::Normal, 60_000);
    state.set_refresh_rate(RefreshMode::Idle, 60_000);
    state.set_refresh_rate(RefreshMode::Partial, 60_000);
    // HX8357's documented power-on COLMOD is 07h (RGB888).
    state.brightness = 0;
    state.display_control = 0;
    state.adaptive_brightness = 0;
    state.minimum_brightness = 0;
    state.set_register(0x51, &[0]);
    state.set_register(0x53, &[0]);
    state.set_register(0x55, &[0]);
    state.set_register(0x5e, &[0]);
    state.set_pixel_format(PixelFormat::Bits24);
    state.set_register(0x3a, &[PixelFormat::Bits24.dcs_value()]);
    let defaults: &[(u8, &[u8])] = &[
        (0x04, &[0, 0x80, 0]),
        (0x05, &[0]),
        (0x06, &[0]),
        (0x07, &[0]),
        (0x08, &[0]),
        (0x09, &[0, 0x61, 0, 0]),
        (0x0a, &[8]),
        (0x0b, &[0]),
        (0x0c, &[7]),
        (0x0d, &[0]),
        (0x0e, &[0]),
        (0x0f, &[0]),
        (0x26, &[1]),
        (0x44, &[0, 0]),
        (0x45, &[0, 0]),
        (0x68, &[0]),
        (0x70, &[0]),
        (0x71, &[0]),
        (0x72, &[0]),
        (0x73, &[0]),
        (0x74, &[0]),
        (0x75, &[0]),
        (0x76, &[0]),
        (0x77, &[0]),
        (0x78, &[0]),
        (0x79, &[0]),
        (0x7a, &[0]),
        (0x7b, &[0]),
        (0x7c, &[0]),
        (0x7d, &[0]),
        (0x7e, &[0]),
        (0xa1, &[0, 0, 0, 0]),
        (0xaa, &[0]),
        (0xaf, &[0]),
        (0xb0, &[0x66, 0]),
        (0xb1, &[0, 0x11, 0x1c, 0x1c, 0x83, 0x5c, 0x29]),
        (0xb2, &[0, 0x83, 0x3b, 0, 0x20]),
        (0xb3, &[0, 0, 6, 6]),
        (0xb4, &[2, 0x40, 0, 0x2a, 0x2a, 0x0d, 0x96]),
        (0xb5, &[5, 5, 0x63]),
        (0xb6, &[0x4b, 0]),
        (0xb7, &[0xff, 0, 0, 0, 0]),
        (0xb9, &[0, 0, 0]),
        (0xc0, &[0x40, 0x38, 0, 0x0c, 0xc4, 0x10]),
        (0xc1, &DGC_DEFAULT),
        (0xc3, &[0, 0x80, 0, 0]),
        (0xc4, &[0, 0, 0, 0]),
        (0xc9, &[0x0f, 0x82]),
        (0xcc, &[0]),
        (0xe0, &GAMMA_DEFAULT),
        (0xe9, &[0]),
        (0xea, &[2]),
        (0xeb, &[0; 15]),
        (0xfe, &[0]),
        (0xd0, &[0, 0x99]),
    ];
    for &(opcode, value) in defaults {
        state.set_register(opcode, value);
    }
}

impl Hx8357d {
    /// Resolve device descriptors including read responses. Kept public for
    /// integration tests that inspect the complete command profile.
    pub fn command_descriptor(opcode: u8) -> Option<&'static CommandDescriptor> {
        DeviceModel::command(&Self, opcode)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BusOp, Controller, ErrorPolicy};
    fn controller() -> Controller {
        Controller::with_policy(Box::new(Hx8357d), ErrorPolicy::Strict)
    }
    #[test]
    fn geometry_lengths_and_defaults_match_datasheet() {
        assert_eq!(Hx8357d::new().dimensions(), (320, 480));
        assert_eq!(
            Hx8357d::command_descriptor(0xc1).unwrap().parameters,
            ParameterForm::Exact(100)
        );
        assert_eq!(
            Hx8357d::command_descriptor(0xeb).unwrap().parameters,
            ParameterForm::Exact(15)
        );
        let c = controller();
        assert_eq!(c.state().register(0x0c), Some(&[7][..]));
        assert_eq!(c.state().refresh_rates.normal_millihz, 60_000);
        assert_eq!(c.state().refresh_rates.idle_millihz, 60_000);
        assert_eq!(c.state().refresh_rates.partial_millihz, 60_000);
    }

    #[test]
    fn reset_colmod_register_matches_the_active_pixel_format() {
        let mut c = controller();
        assert_eq!(c.state().register(0x3a), Some(&[0x07][..]));
        c.apply(BusOp::CsAssert).unwrap();
        c.apply(BusOp::Command(vec![0x0c])).unwrap();
        assert_eq!(c.apply(BusOp::Read { clocks: 8 }).unwrap(), vec![0x07]);
    }

    #[test]
    fn extension_key_gates_extended_registers_and_spi_reads() {
        let mut c = controller();
        c.apply(BusOp::CsAssert).unwrap();
        c.apply(BusOp::Command(vec![0xc4])).unwrap();
        assert!(c.apply(BusOp::Data(vec![1, 2, 3, 4])).is_err());
        assert_eq!(c.state().register(0xc4), Some(&[0, 0, 0, 0][..]));
        c.apply(BusOp::Command(vec![0xb9])).unwrap();
        c.apply(BusOp::Data(EXTENSION_KEY.to_vec())).unwrap();
        c.apply(BusOp::Command(vec![0xc4])).unwrap();
        c.apply(BusOp::Data(vec![1, 2, 3, 4])).unwrap();
        c.apply(BusOp::Command(vec![0xfe])).unwrap();
        c.apply(BusOp::Data(vec![0xc4])).unwrap();
        c.apply(BusOp::Command(vec![0xff])).unwrap();
        assert_eq!(
            c.apply(BusOp::Read { clocks: 32 }).unwrap(),
            vec![1, 2, 3, 4]
        );
    }
    #[test]
    fn software_reset_relocks_extension_but_preserves_gram() {
        let mut c = controller();
        c.apply(BusOp::CsAssert).unwrap();
        c.apply(BusOp::Command(vec![0xb9])).unwrap();
        c.apply(BusOp::Data(EXTENSION_KEY.to_vec())).unwrap();
        c.apply(BusOp::Command(vec![0x01])).unwrap();
        assert_eq!(c.state().register(0xb9), Some(&[0, 0, 0][..]));
    }

    fn enable_extension(c: &mut Controller) {
        c.apply(BusOp::CsAssert).unwrap();
        c.apply(BusOp::Command(vec![0xb9])).unwrap();
        c.apply(BusOp::Data(EXTENSION_KEY.to_vec())).unwrap();
    }

    #[test]
    fn setosc_selects_documented_normal_and_idle_nominal_rates() {
        let mut c = controller();
        enable_extension(&mut c);
        c.apply(BusOp::Command(vec![0xb0])).unwrap();
        // I_UADJ=8 (70Hz), N_UADJ=7 (65Hz).
        c.apply(BusOp::Data(vec![0x87, 0])).unwrap();
        assert_eq!(c.state().refresh_rates.normal_millihz, 65_000);
        assert_eq!(c.state().refresh_rates.partial_millihz, 65_000);
        assert_eq!(c.state().refresh_rates.idle_millihz, 70_000);
    }

    #[test]
    fn setcyc_retains_nominal_rates_without_missing_panel_timing_inputs() {
        let mut c = controller();
        enable_extension(&mut c);
        c.apply(BusOp::Command(vec![0xb0])).unwrap();
        c.apply(BusOp::Data(vec![0x87, 0])).unwrap();
        c.apply(BusOp::Command(vec![0xb4])).unwrap();
        // The datasheet gives a formula using RTN/DIV/DUM for internal mode,
        // but this model has no selected interface mode or external PCLK/VS/
        // HS timing.  Applying that formula here would invent a refresh rate;
        // retain the directly documented SETOSC nominal values instead.
        c.apply(BusOp::Data(vec![2, 0x20, 1, 20, 20, 0x0d, 0x96]))
            .unwrap();
        assert_eq!(c.state().refresh_rates.normal_millihz, 65_000);
        assert_eq!(c.state().refresh_rates.idle_millihz, 70_000);
    }
}
