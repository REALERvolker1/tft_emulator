//! ILI9486 (320x480) command/register profile.
//!
//! The register values in this module are deliberately retained even where the
//! simulator has no electrical model for them.  This makes initialization code
//! and readback deterministic without pretending that source-driver voltages,
//! gate timing, or panel chemistry are pixels.

use super::common;
use super::{
    CommandDescriptor, ControllerError, ControllerState, DeviceModel, ParameterForm, RefreshMode,
    ResetKind,
};

/// The ILI9486 controller profile.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ili9486;

impl Ili9486 {
    pub const WIDTH: u16 = 320;
    pub const HEIGHT: u16 = 480;

    pub const fn new() -> Self {
        Self
    }
}

/// Upper-case alias retained for callers that use the part-number spelling.
pub type ILI9486 = Ili9486;

impl DeviceModel for Ili9486 {
    fn name(&self) -> &'static str {
        "ILI9486"
    }

    fn dimensions(&self) -> (u16, u16) {
        (Self::WIDTH, Self::HEIGHT)
    }

    fn command(&self, opcode: u8) -> Option<&'static CommandDescriptor> {
        Some(match opcode {
            // Regular commands whose read response differs from the generic
            // DCS profile are provided here.  The remaining visible DCS
            // commands intentionally use the shared, instrumented handlers.
            0x04 => &RDDIDIF,
            0x05 => &RDNUMED,
            0x09 => &RDDST,
            0x0a => &RDDPM,
            0x0b => &RDDMADCTL,
            0x0c => &RDDCOLMOD,
            0x0d => &RDDIM,
            0x0e => &RDDSM,
            0x0f => &RDDSDR,
            0x2e => &RAMRD,
            0x3a => &COLMOD,
            0x3e => &RAMRDC,
            0xaa => &RDFCS,
            0xaf => &RDCFCS,
            0xb0 => &IFMODE,
            0xb1 => &FRMCTR1,
            0xb2 => &FRMCTR2,
            0xb3 => &FRMCTR3,
            0xb4 => &INVCTR,
            0xb5 => &PORCTRL,
            0xb6 => &DFUNCTR,
            0xb7 => &EMODE,
            0xc0 => &PWCTRL1,
            0xc1 => &PWCTRL2,
            0xc2 => &PWCTRL3,
            0xc3 => &PWCTRL4,
            0xc4 => &PWCTRL5,
            0xc5 => &VMCTRL,
            0xc6 => &CABCCTRL1,
            0xc8 => &CABCCTRL2,
            0xc9 => &CABCCTRL3,
            0xca => &CABCCTRL4,
            0xcb => &CABCCTRL5,
            0xcc => &CABCCTRL6,
            0xcd => &CABCCTRL7,
            0xce => &CABCCTRL8,
            0xcf => &CABCCTRL9,
            0xd0 => &NVMWRITE,
            0xd1 => &NVMKEY,
            0xd2 => &NVMSTATUS,
            0xd3 => &RDID4,
            0xda => &RDID1,
            0xdb => &RDID2,
            0xdc => &RDID3,
            0xe0 => &PGAMCTRL,
            0xe1 => &NGAMCTRL,
            0xe2 => &DGAMCTRL1,
            0xe3 => &DGAMCTRL2,
            0xfb => &SPIREAD,
            _ => return None,
        })
    }

    fn reset(&self, state: &mut ControllerState, _kind: ResetKind) {
        seed_defaults(state);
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

macro_rules! retained_command {
    ($(#[$meta:meta])* $function:ident) => {
        $(#[$meta])*
        #[doc = "Retains this documented controller register without inventing an electrical or visual effect."]
        #[tracing::instrument(level = "debug", skip(state, parameters))]
        fn $function(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
            let _ = (state, parameters);
            Ok(())
        }
    };
}

// The command functions below intentionally do not apply visual effects. The
// command engine has already retained exact write parameters in registers.
retained_command!(read_display_identification_command);
retained_command!(read_dsi_error_count_command);
retained_command!(read_display_status_command);
retained_command!(read_display_power_mode_command);
retained_command!(read_display_madctl_command);
retained_command!(read_display_pixel_format_command);
retained_command!(read_display_image_mode_command);
retained_command!(read_display_signal_mode_command);
retained_command!(read_display_self_diagnostic_command);
retained_command!(read_id1_command);
retained_command!(read_id2_command);
retained_command!(read_id3_command);
retained_command!(memory_read_command);
retained_command!(memory_read_continue_command);
retained_command!(read_first_checksum_command);
retained_command!(read_continue_checksum_command);
retained_command!(interface_mode_control);
// Frame timing, inversion cadence, porch, gate/source scan settings, entry
// mode, power voltages, VCOM, and CABC are retained as registers. They have no
// ideal-RGB effect because this simulator has no analog panel circuit.
/// The ILI9486 FRMCTR1 table (section 8.2.51) gives these nominal normal
/// mode frequencies for FRS=0..15.  DIVA still divides the selected clock.
const ILI9486_NORMAL_RATES_HZ: [u32; 16] = [
    28, 30, 32, 34, 36, 39, 42, 46, 50, 56, 62, 70, 81, 96, 117, 117,
];

/// The ILI9486 sheet specifies an RC oscillator but no tighter usable value;
/// use the 500 kHz nominal shared by the documented 480-line timing example.
const ILI9486_FOSC_HZ: u64 = 500_000;

fn frame_rate_formula(
    state: &ControllerState,
    parameters: &[u8],
    opcode: u8,
) -> Result<u32, ControllerError> {
    let Some((&divider, &rtn)) = parameters.first().zip(parameters.get(1)) else {
        return Err(ControllerError::InvalidParameter {
            opcode,
            message: "frame-rate control requires two parameters".into(),
        });
    };
    if divider & 0xfc != 0 || !(16..=31).contains(&rtn) {
        return Err(ControllerError::InvalidParameter {
            opcode,
            message: format!("reserved frame-rate setting [{divider:#04x}, {rtn:#04x}]"),
        });
    }
    let (vfp, vbp) = state
        .register(0xb5)
        .and_then(|value| value.get(0..2))
        .map(|value| (u64::from(value[0]), u64::from(value[1])))
        .unwrap_or((2, 2));
    let lines = u64::from(Ili9486::HEIGHT) + vfp + vbp;
    let divisor = 1u64 << u32::from(divider & 0x03);
    Ok(((ILI9486_FOSC_HZ * 1_000) / (u64::from(rtn) * divisor * lines)).max(1) as u32)
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
fn frame_rate_normal(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    let Some((&first, &rtn)) = parameters.first().zip(parameters.get(1)) else {
        return Err(ControllerError::InvalidParameter {
            opcode: 0xb1,
            message: "frame-rate control requires two parameters".into(),
        });
    };
    if first & 0x0c != 0 || !(16..=31).contains(&rtn) {
        return Err(ControllerError::InvalidParameter {
            opcode: 0xb1,
            message: format!("reserved frame-rate setting [{first:#04x}, {rtn:#04x}]"),
        });
    }
    let rate = ILI9486_NORMAL_RATES_HZ[usize::from(first >> 4)] * 1_000
        / (1u32 << u32::from(first & 0x03));
    state.set_refresh_rate(RefreshMode::Normal, rate);
    Ok(())
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
fn frame_rate_idle(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
    let rate = frame_rate_formula(state, parameters, 0xb2)?;
    state.set_refresh_rate(RefreshMode::Idle, rate);
    Ok(())
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
fn frame_rate_partial(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    let rate = frame_rate_formula(state, parameters, 0xb3)?;
    state.set_refresh_rate(RefreshMode::Partial, rate);
    Ok(())
}
retained_command!(inversion_control);
retained_command!(blanking_porch_control);
retained_command!(display_function_control);
retained_command!(entry_mode_set);
retained_command!(power_control_1);
retained_command!(power_control_2);
retained_command!(power_control_3);
retained_command!(power_control_4);
retained_command!(power_control_5);
retained_command!(vcom_control);
retained_command!(cabc_control_1);
retained_command!(cabc_control_2);
retained_command!(cabc_control_3);
retained_command!(cabc_control_4);
retained_command!(cabc_control_5);
retained_command!(cabc_control_6);
retained_command!(cabc_control_7);
retained_command!(cabc_control_8);
retained_command!(cabc_control_9);
// NV programming and protection keys cannot emulate OTP fuses; they are
// retained deterministically as ordinary register bytes.
retained_command!(nv_memory_write);
retained_command!(nv_memory_protection_key);
retained_command!(nv_memory_status_read_command);
retained_command!(read_id4_command);
retained_command!(positive_gamma_control);
retained_command!(negative_gamma_control);
retained_command!(digital_gamma_control_1);
retained_command!(digital_gamma_control_2);
// The profile is SPI-only: this command does not switch to parallel, RGB,
// DSI, or MDDI transport.
retained_command!(spi_read_command_setting);

#[tracing::instrument(level = "debug", skip(state, parameters))]
fn interface_pixel_format(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    if !matches!(parameters[0], 0x05 | 0x06) {
        return Err(ControllerError::InvalidParameter {
            opcode: 0x3a,
            message: format!(
                "ILI9486 SPI supports only 16- and 18-bit pixels, got 0x{:02x}",
                parameters[0]
            ),
        });
    }
    common::interface_pixel_format(state, parameters)
}

#[tracing::instrument(level = "debug", skip(state))]
fn read_display_identification(state: &ControllerState) -> Vec<u8> {
    let _ = state;
    // ID1 is supplier-defined and documented as unspecified; zero is the
    // deterministic simulator value. ID2/ID3 are the documented defaults.
    vec![0x00, 0x80, 0x00]
}

#[tracing::instrument(level = "debug", skip(state))]
fn read_dsi_error_count(state: &ControllerState) -> Vec<u8> {
    let _ = state;
    // Parallel/SPI operation has no DSI error counter (the datasheet returns 0).
    vec![0]
}

#[tracing::instrument(level = "debug", skip(state))]
fn read_display_status(state: &ControllerState) -> Vec<u8> {
    let madctl = state.madctl.0;
    let first = (madctl & 0xfc) >> 1; // D30..D25 mirror MADCTL MY..MH.
    let interface_format = state
        .register(0x3a)
        .and_then(|value| value.first())
        .copied()
        .unwrap_or_else(|| state.pixel_format.dcs_value());
    let second = (interface_format & 0x70)
        | (u8::from(state.idle) << 3)
        | (u8::from(state.partial) << 2)
        | (u8::from(!state.sleeping) << 1)
        | u8::from(!state.idle && !state.partial);
    let third = (u8::from(state.display_on) << 2) | (u8::from(state.tearing_effect) << 1);
    // D5 is the TE mode in the final status byte; gamma selection is not
    // modeled because it changes analog voltages, not GRAM.
    let fourth = u8::from(state.tearing_scanline_mode) << 5;
    vec![first, second, third, fourth]
}

#[tracing::instrument(level = "debug", skip(state))]
fn read_display_power_mode(state: &ControllerState) -> Vec<u8> {
    let mut value = 0x08; // booster status is 0 in the ideal simulator.
    if state.idle {
        value |= 0x40;
    }
    if state.partial {
        value |= 0x20;
    }
    if !state.sleeping {
        value |= 0x10;
    }
    if !state.idle && !state.partial {
        value |= 0x08;
    }
    if state.display_on {
        value |= 0x04;
    }
    vec![value]
}

#[tracing::instrument(level = "debug", skip(state))]
fn read_display_madctl(state: &ControllerState) -> Vec<u8> {
    vec![state.madctl.0 & 0xfc]
}

#[tracing::instrument(level = "debug", skip(state))]
fn read_display_pixel_format(state: &ControllerState) -> Vec<u8> {
    vec![
        state
            .register(0x3a)
            .and_then(|value| value.first())
            .copied()
            .unwrap_or_else(|| state.pixel_format.dcs_value()),
    ]
}

#[tracing::instrument(level = "debug", skip(state))]
fn read_display_image_mode(state: &ControllerState) -> Vec<u8> {
    vec![
        (u8::from(state.inversion) << 5)
            | (u8::from(state.all_pixels_on) << 4)
            | (u8::from(state.all_pixels_off) << 3),
    ]
}

#[tracing::instrument(level = "debug", skip(state))]
fn read_display_signal_mode(state: &ControllerState) -> Vec<u8> {
    vec![(u8::from(state.tearing_effect) << 7) | (u8::from(state.tearing_scanline_mode) << 6)]
}

#[tracing::instrument(level = "debug", skip(state))]
fn read_display_self_diagnostic(state: &ControllerState) -> Vec<u8> {
    let _ = state;
    // Register loading/checksum timing cannot be observed without hardware;
    // both documented diagnostic bits are therefore stable zero.
    vec![0]
}

#[tracing::instrument(level = "debug", skip(state))]
fn read_memory(state: &ControllerState) -> Vec<u8> {
    common::memory_read(state)
}

#[tracing::instrument(level = "debug", skip(state))]
fn read_first_checksum(state: &ControllerState) -> Vec<u8> {
    let _ = state;
    vec![0]
}

#[tracing::instrument(level = "debug", skip(state))]
fn read_continue_checksum(state: &ControllerState) -> Vec<u8> {
    let _ = state;
    vec![0]
}

#[tracing::instrument(level = "debug", skip(state))]
fn read_nv_memory_status(state: &ControllerState) -> Vec<u8> {
    let _ = state;
    // X/OTP fields are undefined until programming; zero is deterministic.
    vec![0, 0, 0, 0]
}

#[tracing::instrument(level = "debug", skip(state))]
fn read_id4(state: &ControllerState) -> Vec<u8> {
    let _ = state;
    vec![0x00, 0x94, 0x86]
}

#[tracing::instrument(level = "debug", skip(state))]
fn read_id1(state: &ControllerState) -> Vec<u8> {
    state.register(0xda).unwrap_or(&[0]).to_vec()
}

#[tracing::instrument(level = "debug", skip(state))]
fn read_id2(state: &ControllerState) -> Vec<u8> {
    state.register(0xdb).unwrap_or(&[0x80]).to_vec()
}

#[tracing::instrument(level = "debug", skip(state))]
fn read_id3(state: &ControllerState) -> Vec<u8> {
    state.register(0xdc).unwrap_or(&[0]).to_vec()
}

#[tracing::instrument(level = "debug", skip(state))]
fn read_vcom(state: &ControllerState) -> Vec<u8> {
    // The only read field is VCM_OUT, which is unspecified without programmed
    // NV memory.  Keep that hardware-undefined value deterministic.
    let _ = state;
    vec![0]
}

static RDDIDIF: CommandDescriptor = command(
    0x04,
    "RDDIDIF",
    ParameterForm::Exact(0),
    read_display_identification_command,
    Some(read_display_identification),
);
static RDNUMED: CommandDescriptor = command(
    0x05,
    "RDNUMED",
    ParameterForm::Exact(0),
    read_dsi_error_count_command,
    Some(read_dsi_error_count),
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
    read_display_power_mode_command,
    Some(read_display_power_mode),
);
static RDDMADCTL: CommandDescriptor = command(
    0x0b,
    "RDDMADCTL",
    ParameterForm::Exact(0),
    read_display_madctl_command,
    Some(read_display_madctl),
);
static RDDCOLMOD: CommandDescriptor = command(
    0x0c,
    "RDDCOLMOD",
    ParameterForm::Exact(0),
    read_display_pixel_format_command,
    Some(read_display_pixel_format),
);
static RDDIM: CommandDescriptor = command(
    0x0d,
    "RDDIM",
    ParameterForm::Exact(0),
    read_display_image_mode_command,
    Some(read_display_image_mode),
);
static RDDSM: CommandDescriptor = command(
    0x0e,
    "RDDSM",
    ParameterForm::Exact(0),
    read_display_signal_mode_command,
    Some(read_display_signal_mode),
);
static RDDSDR: CommandDescriptor = command(
    0x0f,
    "RDDSDR",
    ParameterForm::Exact(0),
    read_display_self_diagnostic_command,
    Some(read_display_self_diagnostic),
);
static RAMRD: CommandDescriptor = command(
    0x2e,
    "RAMRD",
    ParameterForm::Exact(0),
    memory_read_command,
    Some(read_memory),
);
static RAMRDC: CommandDescriptor = command(
    0x3e,
    "RAMRDC",
    ParameterForm::Exact(0),
    memory_read_continue_command,
    Some(read_memory),
);
static RDFCS: CommandDescriptor = command(
    0xaa,
    "RDFCS",
    ParameterForm::Exact(0),
    read_first_checksum_command,
    Some(read_first_checksum),
);
static RDCFCS: CommandDescriptor = command(
    0xaf,
    "RDCFCS",
    ParameterForm::Exact(0),
    read_continue_checksum_command,
    Some(read_continue_checksum),
);
static COLMOD: CommandDescriptor = command(
    0x3a,
    "COLMOD",
    ParameterForm::Exact(1),
    interface_pixel_format,
    None,
);

macro_rules! descriptor_decls {
    ($(static $name:ident = ($opcode:expr, $label:literal, $len:expr, $handler:ident);)+) => {
        $(static $name: CommandDescriptor = command(
            $opcode,
            $label,
            ParameterForm::Exact($len),
            $handler,
            None,
        );)+
    };
}

descriptor_decls! { static IFMODE = (0xb0, "IFMODE", 1, interface_mode_control);
static FRMCTR1 = (0xb1, "FRMCTR1", 2, frame_rate_normal);
static FRMCTR2 = (0xb2, "FRMCTR2", 2, frame_rate_idle);
static FRMCTR3 = (0xb3, "FRMCTR3", 2, frame_rate_partial);
static INVCTR = (0xb4, "INVCTR", 1, inversion_control);
static PORCTRL = (0xb5, "PORCTRL", 4, blanking_porch_control);
static DFUNCTR = (0xb6, "DFUNCTR", 3, display_function_control);
static EMODE = (0xb7, "EMODE", 1, entry_mode_set);
static PWCTRL1 = (0xc0, "PWCTRL1", 2, power_control_1);
static PWCTRL2 = (0xc1, "PWCTRL2", 2, power_control_2);
static PWCTRL3 = (0xc2, "PWCTRL3", 1, power_control_3);
static PWCTRL4 = (0xc3, "PWCTRL4", 1, power_control_4);
static PWCTRL5 = (0xc4, "PWCTRL5", 1, power_control_5);
static CABCCTRL1 = (0xc6, "CABCCTRL1", 2, cabc_control_1);
static CABCCTRL2 = (0xc8, "CABCCTRL2", 1, cabc_control_2);
static CABCCTRL3 = (0xc9, "CABCCTRL3", 1, cabc_control_3);
static CABCCTRL4 = (0xca, "CABCCTRL4", 1, cabc_control_4);
static CABCCTRL5 = (0xcb, "CABCCTRL5", 1, cabc_control_5);
static CABCCTRL6 = (0xcc, "CABCCTRL6", 1, cabc_control_6);
static CABCCTRL7 = (0xcd, "CABCCTRL7", 1, cabc_control_7);
static CABCCTRL8 = (0xce, "CABCCTRL8", 1, cabc_control_8);
static CABCCTRL9 = (0xcf, "CABCCTRL9", 1, cabc_control_9);
static NVMWRITE = (0xd0, "NVMWRITE", 2, nv_memory_write);
static NVMKEY = (0xd1, "NVMKEY", 3, nv_memory_protection_key);
static PGAMCTRL = (0xe0, "PGAMCTRL", 15, positive_gamma_control);
static NGAMCTRL = (0xe1, "NGAMCTRL", 15, negative_gamma_control);
static DGAMCTRL1 = (0xe2, "DGAMCTRL1", 16, digital_gamma_control_1);
static DGAMCTRL2 = (0xe3, "DGAMCTRL2", 64, digital_gamma_control_2);
static SPIREAD = (0xfb, "SPIREAD", 1, spi_read_command_setting); }

static VMCTRL: CommandDescriptor = command(
    0xc5,
    "VMCTRL",
    // C5 has two write bytes but a read form with no host data bytes.
    ParameterForm::Range {
        minimum: 0,
        maximum: 2,
    },
    vcom_control,
    Some(read_vcom),
);
static NVMSTATUS: CommandDescriptor = command(
    0xd2,
    "NVMSTATUS",
    ParameterForm::Exact(0),
    nv_memory_status_read_command,
    Some(read_nv_memory_status),
);
static RDID4: CommandDescriptor = command(
    0xd3,
    "RDID4",
    ParameterForm::Exact(0),
    read_id4_command,
    Some(read_id4),
);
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

// Device defaults transcribed from the ILI9486 register tables.  Values shown
// as X/TBD by the datasheet are represented by zero: random OTP/fuse state is
// hardware-undefined and random behavior is not useful in a simulator.
fn seed_defaults(state: &mut ControllerState) {
    let defaults: &[(u8, &[u8])] = &[
        (0x04, &[0, 0x80, 0]),
        (0x05, &[0]),
        (0x09, &[0, 0x61, 0, 0]),
        (0x0a, &[0x08]),
        (0x0b, &[0]),
        (0x0c, &[0x66]),
        (0x0d, &[0]),
        (0x0e, &[0]),
        (0x0f, &[0]),
        (0x30, &[0, 0, 1, 0xdf]),
        (0x51, &[0]),
        (0xaa, &[0]),
        (0xaf, &[0]),
        (0xb0, &[0]),
        (0xb1, &[0xb0, 0x11]),
        (0xb2, &[0, 0x11]),
        (0xb3, &[0, 0x11]),
        (0xb4, &[0]),
        (0xb5, &[2, 2, 10, 4]),
        (0xb6, &[0, 2, 0x3b]),
        (0xb7, &[0x06]),
        (0xc0, &[0x0e, 0x0e]),
        (0xc1, &[0x60, 0]),
        (0xc2, &[0x33]),
        (0xc3, &[0x33]),
        (0xc4, &[0x33]),
        (0xc5, &[0x60, 0]),
        (0xc6, &[1, 0xe0]),
        (0xc8, &[0]),
        (0xc9, &[0xbb]),
        (0xca, &[0x0b]),
        (0xcb, &[0xa8]),
        (0xcc, &[0x0c]),
        (0xcd, &[0x43]),
        (0xce, &[0x02]),
        (0xcf, &[0x18]),
        (0xd0, &[0, 0]),
        (0xd1, &[0x55, 0xaa, 0x66]),
        (0xd2, &[0, 0, 0, 0]),
        (0xd3, &[0, 0x94, 0x86]),
        (0xda, &[0]),
        (0xdb, &[0x80]),
        (0xdc, &[0]),
        (0xe0, &[0; 15]),
        (0xe1, &[0; 15]),
        (0xe2, &[0; 16]),
        (0xe3, &[0; 64]),
        (0xfb, &[0]),
    ];
    for &(opcode, value) in defaults {
        state.set_register(opcode, value);
    }
    state.brightness = 0;
    state.partial_area = Some((0, Ili9486::HEIGHT - 1));
    // B1h reset FRS=Bh is the documented 70 Hz normal-mode setting. B2h/B3h
    // use DIV=0, RTN=17 and the nominal 500 kHz RC timing model.
    state.set_refresh_rate(RefreshMode::Normal, 70_000);
    let default_formula =
        (ILI9486_FOSC_HZ * 1_000 / (17 * (u64::from(Ili9486::HEIGHT) + 2 + 2))) as u32;
    state.set_refresh_rate(RefreshMode::Idle, default_formula);
    state.set_refresh_rate(RefreshMode::Partial, default_formula);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BusOp, Controller, ErrorPolicy};

    fn controller() -> Controller {
        Controller::with_policy(Box::new(Ili9486::new()), ErrorPolicy::Strict)
    }

    #[test]
    fn profile_has_320x480_geometry_and_exact_extended_lengths() {
        let device = Ili9486;
        assert_eq!(device.dimensions(), (320, 480));
        assert_eq!(
            device.command(0xe0).unwrap().parameters,
            ParameterForm::Exact(15)
        );
        assert_eq!(
            device.command(0xe2).unwrap().parameters,
            ParameterForm::Exact(16)
        );
        assert_eq!(
            device.command(0xe3).unwrap().parameters,
            ParameterForm::Exact(64)
        );
    }

    #[test]
    fn identification_and_ic_code_are_raw_register_bytes() {
        let mut c = controller();
        c.apply(BusOp::CsAssert).unwrap();
        c.apply(BusOp::Command(vec![0x04])).unwrap();
        assert_eq!(
            c.apply(BusOp::Read { clocks: 24 }).unwrap(),
            vec![0, 0x80, 0]
        );
        c.apply(BusOp::Command(vec![0xd3])).unwrap();
        assert_eq!(
            c.apply(BusOp::Read { clocks: 24 }).unwrap(),
            vec![0, 0x94, 0x86]
        );
    }

    #[test]
    fn reset_refresh_rates_and_frame_rate_command() {
        let mut c = controller();
        assert_eq!(c.state().refresh_rates.normal_millihz, 70_000);
        assert_eq!(c.state().refresh_rates.idle_millihz, 60_768);
        assert_eq!(c.state().refresh_rates.partial_millihz, 60_768);
        c.apply(BusOp::CsAssert).unwrap();
        c.apply(BusOp::Command(vec![0xb1])).unwrap();
        c.apply(BusOp::Data(vec![0x00, 0x11])).unwrap();
        assert_eq!(c.state().refresh_rates.normal_millihz, 28_000);
        assert_eq!(c.state().register(0xb1), Some(&[0x00, 0x11][..]));
    }

    #[test]
    fn analog_registers_are_retained_without_changing_the_frame() {
        let mut c = controller();
        c.apply(BusOp::CsAssert).unwrap();
        c.apply(BusOp::Command(vec![0xc0])).unwrap();
        c.apply(BusOp::Data(vec![0x12, 0x34])).unwrap();
        assert_eq!(c.state().register(0xc0), Some(&[0x12, 0x34][..]));
        assert_eq!(c.snapshot().pixels[0], crate::Rgb888::BLACK);
    }
}
