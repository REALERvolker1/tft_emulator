//! ILI9488 (320 RGB x 480) command profile.
//!
//! The ILI9488's analog, timing, power and DSI registers are retained as
//! bytes, but intentionally have no panel-side effect.  There is no physical
//! source driver or DSI PHY in this simulator; inventing one would make the
//! result less useful than deterministic register readback.

use crate::model::PixelFormat;

use super::{
    CommandDescriptor, ControllerError, ControllerState, DeviceModel, ParameterForm, RefreshMode,
    ResetKind,
};

const fn command(
    opcode: u8,
    name: &'static str,
    parameters: ParameterForm,
    write: super::WriteHandler,
    read: Option<super::ReadHandler>,
) -> CommandDescriptor {
    CommandDescriptor::new(opcode, name, parameters, write, read)
}

/// The ILI9488 display controller profile.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ili9488;

impl DeviceModel for Ili9488 {
    fn name(&self) -> &'static str {
        "ILI9488"
    }

    fn dimensions(&self) -> (u16, u16) {
        (320, 480)
    }

    fn command(&self, opcode: u8) -> Option<&'static CommandDescriptor> {
        Some(match opcode {
            // SWRESET has an ILI9488-specific COLMOD retention rule.  The
            // remaining MIPI DCS commands are supplied by common.rs.
            0x01 => &SWRESET,
            0x04 => &RDDIDIF,
            0x05 => &RDNUMED,
            0x09 => &RDDST,
            0x0a => &RDDPM,
            0x0b => &RDDMADCTL,
            0x0c => &RDDCOLMOD,
            0x3a => &COLMOD,
            0x0d => &RDDIM,
            0x0e => &RDDSM,
            0x0f => &RDDSDR,
            0x68 => &RDABCSDR,
            0xda => &RDID1,
            0xdb => &RDID2,
            0xdc => &RDID3,
            0xb0 => &IFMODE,
            0xb1 => &FRMCTR1,
            0xb2 => &FRMCTR2,
            0xb3 => &FRMCTR3,
            0xb4 => &INVTR,
            0xb5 => &PRCTR,
            0xb6 => &DISCTRL,
            0xb7 => &ETMOD,
            0xb9 => &CECTRL1,
            0xba => &CECTRL2,
            0xbe => &HSLCTRL,
            0xc0 => &PWCTRL1,
            0xc1 => &PWCTRL2,
            0xc2 => &PWCTRL3,
            0xc3 => &PWCTRL4,
            0xc4 => &PWCTRL5,
            0xc5 => &VCOM,
            0xc6 => &CABC1,
            0xc8 => &CABC2,
            0xc9 => &CABC3,
            0xca => &CABC4,
            0xcb => &CABC5,
            0xcc => &CABC6,
            0xcd => &CABC7,
            0xce => &CABC8,
            0xcf => &CABC9,
            0xd0 => &NVMWRITE,
            0xd1 => &NVMPKEY,
            0xd2 => &NVMSTATUS,
            0xd3 => &RDID4,
            0xd7 => &ADJCTRL1,
            0xd8 => &RDIDVERSION,
            0xe0 => &PGAMCTRL,
            0xe1 => &NGAMCTRL,
            0xe2 => &DGAMCTRL1,
            0xe3 => &DGAMCTRL2,
            0xe9 => &SETIMAGE,
            0xf2 => &ADJCTRL2,
            0xf7 => &ADJCTRL3,
            0xf8 => &ADJCTRL4,
            0xf9 => &ADJCTRL5,
            0xfb => &SPIREAD,
            0xfc => &ADJCTRL6,
            0xff => &ADJCTRL7,
            _ => return None,
        })
    }

    fn reset(&self, state: &mut ControllerState, kind: ResetKind) {
        // The data sheet specifies COLMOD SW reset as "No Change".  The
        // handler preserves it; this reset hook only restores extended regs.
        let _ = kind;
        seed_extended_defaults(state);
    }
}

static SWRESET: CommandDescriptor =
    command(0x01, "SWRESET", ParameterForm::Exact(0), swreset, None);
static RDDIDIF: CommandDescriptor = command(
    0x04,
    "RDDIDIF",
    ParameterForm::Exact(0),
    nop_rddidif,
    Some(read_id_information),
);
static RDNUMED: CommandDescriptor = command(
    0x05,
    "RDNUMED",
    ParameterForm::Exact(0),
    nop_rdnumed,
    Some(read_dsi_errors),
);
static RDDST: CommandDescriptor = command(
    0x09,
    "RDDST",
    ParameterForm::Exact(0),
    nop_rddst,
    Some(read_display_status_ili9488),
);
static RDDPM: CommandDescriptor = command(
    0x0a,
    "RDDPM",
    ParameterForm::Exact(0),
    nop_rddpm,
    Some(read_power_mode_ili9488),
);
static RDDMADCTL: CommandDescriptor = command(
    0x0b,
    "RDDMADCTL",
    ParameterForm::Exact(0),
    nop_rddmadctl,
    Some(read_madctl_ili9488),
);
static RDDCOLMOD: CommandDescriptor = command(
    0x0c,
    "RDDCOLMOD",
    ParameterForm::Exact(0),
    nop_rddcolmod,
    Some(read_colmod_ili9488),
);
static COLMOD: CommandDescriptor = command(
    0x3a,
    "COLMOD",
    ParameterForm::Exact(1),
    colmod_ili9488,
    Some(read_colmod_ili9488),
);
static RDDIM: CommandDescriptor = command(
    0x0d,
    "RDDIM",
    ParameterForm::Exact(0),
    nop_rddim,
    Some(read_image_mode_ili9488),
);
static RDDSM: CommandDescriptor = command(
    0x0e,
    "RDDSM",
    ParameterForm::Exact(0),
    nop_rddsm,
    Some(read_signal_mode_ili9488),
);
static RDDSDR: CommandDescriptor = command(
    0x0f,
    "RDDSDR",
    ParameterForm::Exact(0),
    nop_rddsdr,
    Some(read_self_diagnostic_ili9488),
);
static RDABCSDR: CommandDescriptor = command(
    0x68,
    "RDABCSDR",
    ParameterForm::Exact(0),
    nop_rdabcsdr,
    Some(read_abc_diagnostic),
);
static RDID1: CommandDescriptor = command(
    0xda,
    "RDID1",
    ParameterForm::Exact(0),
    nop_rdid1,
    Some(read_id1),
);
static RDID2: CommandDescriptor = command(
    0xdb,
    "RDID2",
    ParameterForm::Exact(0),
    nop_rdid2,
    Some(read_id2),
);
static RDID3: CommandDescriptor = command(
    0xdc,
    "RDID3",
    ParameterForm::Exact(0),
    nop_rdid3,
    Some(read_id3),
);

// Extended command lengths and power-on values are copied from data-sheet
// section 5.3.  These registers are state-only (see the module docs above).
static IFMODE: CommandDescriptor = command(0xb0, "IFMODE", ParameterForm::Exact(1), noop_b0, None);
static FRMCTR1: CommandDescriptor = command(
    0xb1,
    "FRMCTR1",
    ParameterForm::Exact(2),
    frame_rate_normal,
    None,
);
static FRMCTR2: CommandDescriptor = command(
    0xb2,
    "FRMCTR2",
    ParameterForm::Exact(2),
    frame_rate_idle,
    None,
);
static FRMCTR3: CommandDescriptor = command(
    0xb3,
    "FRMCTR3",
    ParameterForm::Exact(2),
    frame_rate_partial,
    None,
);
static INVTR: CommandDescriptor = command(0xb4, "INVTR", ParameterForm::Exact(1), noop_b4, None);
static PRCTR: CommandDescriptor = command(0xb5, "PRCTR", ParameterForm::Exact(4), noop_b5, None);
static DISCTRL: CommandDescriptor =
    command(0xb6, "DISCTRL", ParameterForm::Exact(3), noop_b6, None);
static ETMOD: CommandDescriptor = command(0xb7, "ETMOD", ParameterForm::Exact(1), noop_b7, None);
static CECTRL1: CommandDescriptor =
    command(0xb9, "CECTRL1", ParameterForm::Exact(12), noop_b9, None);
static CECTRL2: CommandDescriptor =
    command(0xba, "CECTRL2", ParameterForm::Exact(12), noop_ba, None);
static HSLCTRL: CommandDescriptor =
    command(0xbe, "HSLCTRL", ParameterForm::Exact(2), noop_be, None);
static PWCTRL1: CommandDescriptor =
    command(0xc0, "PWCTRL1", ParameterForm::Exact(2), noop_c0, None);
static PWCTRL2: CommandDescriptor =
    command(0xc1, "PWCTRL2", ParameterForm::Exact(1), noop_c1, None);
static PWCTRL3: CommandDescriptor =
    command(0xc2, "PWCTRL3", ParameterForm::Exact(1), noop_c2, None);
static PWCTRL4: CommandDescriptor =
    command(0xc3, "PWCTRL4", ParameterForm::Exact(1), noop_c3, None);
static PWCTRL5: CommandDescriptor =
    command(0xc4, "PWCTRL5", ParameterForm::Exact(1), noop_c4, None);
static VCOM: CommandDescriptor = command(0xc5, "VCOM", ParameterForm::Exact(4), noop_c5, None);
static CABC1: CommandDescriptor = command(0xc6, "CABC1", ParameterForm::Exact(2), noop_c6, None);
static CABC2: CommandDescriptor = command(0xc8, "CABC2", ParameterForm::Exact(1), noop_c8, None);
static CABC3: CommandDescriptor = command(0xc9, "CABC3", ParameterForm::Exact(1), noop_c9, None);
static CABC4: CommandDescriptor = command(0xca, "CABC4", ParameterForm::Exact(1), noop_ca, None);
static CABC5: CommandDescriptor = command(0xcb, "CABC5", ParameterForm::Exact(1), noop_cb, None);
static CABC6: CommandDescriptor = command(0xcc, "CABC6", ParameterForm::Exact(1), noop_cc, None);
static CABC7: CommandDescriptor = command(0xcd, "CABC7", ParameterForm::Exact(1), noop_cd, None);
static CABC8: CommandDescriptor = command(0xce, "CABC8", ParameterForm::Exact(1), noop_ce, None);
static CABC9: CommandDescriptor = command(0xcf, "CABC9", ParameterForm::Exact(1), noop_cf, None);
static NVMWRITE: CommandDescriptor =
    command(0xd0, "NVMWRITE", ParameterForm::Exact(2), noop_d0, None);
static NVMPKEY: CommandDescriptor =
    command(0xd1, "NVMPKEY", ParameterForm::Exact(3), noop_d1, None);
static NVMSTATUS: CommandDescriptor = command(
    0xd2,
    "NVMSTATUS",
    ParameterForm::Exact(0),
    nop_nvmstatus,
    Some(read_nv_status),
);
static RDID4: CommandDescriptor = command(
    0xd3,
    "RDID4",
    ParameterForm::Exact(0),
    nop_rdid4,
    Some(read_id4),
);
static ADJCTRL1: CommandDescriptor =
    command(0xd7, "ADJCTRL1", ParameterForm::Exact(1), noop_d7, None);
static RDIDVERSION: CommandDescriptor = command(
    0xd8,
    "RDIDVERSION",
    ParameterForm::Exact(0),
    nop_rdidversion,
    Some(read_id_version),
);
static PGAMCTRL: CommandDescriptor =
    command(0xe0, "PGAMCTRL", ParameterForm::Exact(15), noop_e0, None);
static NGAMCTRL: CommandDescriptor =
    command(0xe1, "NGAMCTRL", ParameterForm::Exact(15), noop_e1, None);
static DGAMCTRL1: CommandDescriptor =
    command(0xe2, "DGAMCTRL1", ParameterForm::Exact(16), noop_e2, None);
static DGAMCTRL2: CommandDescriptor =
    command(0xe3, "DGAMCTRL2", ParameterForm::Exact(44), noop_e3, None);
static SETIMAGE: CommandDescriptor =
    command(0xe9, "SETIMAGE", ParameterForm::Exact(1), noop_e9, None);
static ADJCTRL2: CommandDescriptor =
    command(0xf2, "ADJCTRL2", ParameterForm::Exact(11), noop_f2, None);
static ADJCTRL3: CommandDescriptor =
    command(0xf7, "ADJCTRL3", ParameterForm::Exact(4), noop_f7, None);
static ADJCTRL4: CommandDescriptor =
    command(0xf8, "ADJCTRL4", ParameterForm::Exact(2), noop_f8, None);
static ADJCTRL5: CommandDescriptor =
    command(0xf9, "ADJCTRL5", ParameterForm::Exact(1), noop_f9, None);
static SPIREAD: CommandDescriptor =
    command(0xfb, "SPIREAD", ParameterForm::Exact(1), noop_fb, None);
static ADJCTRL6: CommandDescriptor =
    command(0xfc, "ADJCTRL6", ParameterForm::Exact(2), noop_fc, None);
static ADJCTRL7: CommandDescriptor =
    command(0xff, "ADJCTRL7", ParameterForm::Exact(1), noop_ff, None);

#[tracing::instrument(level = "debug", skip(state, parameters))]
fn swreset(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
    let _ = parameters;
    // Unlike generic DCS, ILI9488 keeps COLMOD across SWRESET (data sheet
    // 3Ah default table).  Save it before foundation reset clears registers.
    let format = state.pixel_format;
    state.software_reset();
    state.set_pixel_format(format);
    state.set_register(0x3a, &[format.dcs_value()]);
    Ok(())
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
fn colmod_ili9488(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
    // The ILI9488 additionally exposes DBI=001 as one RGB111 pixel per MCU
    // transfer. The upper DPI field is irrelevant to this framed MCU adapter.
    match parameters[0] & 0x07 {
        0x01 => state.set_pixel_format(PixelFormat::Bits3),
        0x05 => state.set_pixel_format(PixelFormat::Bits16),
        0x06 => state.set_pixel_format(PixelFormat::Bits18),
        0x07 => state.set_pixel_format(PixelFormat::Bits24),
        _ => {
            return Err(ControllerError::InvalidParameter {
                opcode: 0x3a,
                message: format!(
                    "unsupported ILI9488 DBI pixel format 0x{:02x}",
                    parameters[0]
                ),
            });
        }
    }
    Ok(())
}

#[tracing::instrument(level = "debug", skip(state))]
fn read_display_status_ili9488(state: &ControllerState) -> Vec<u8> {
    // RDDST is a four-byte status word; 00610000h is the documented reset
    // value (18-bit interface and normal display mode).
    let mut value = u32::from((state.madctl.0 & 0xfc) >> 1) << 24 | 0x0061_0000u32;
    value &= !(0x7 << 20);
    value |= match state.pixel_format {
        PixelFormat::Bits3 => 0x1 << 20,
        PixelFormat::Bits16 => 0x5 << 20,
        PixelFormat::Bits18 => 0x6 << 20,
        PixelFormat::Bits24 => 0x7 << 20,
        PixelFormat::Bits12 => 0,
    };
    if state.idle {
        value |= 1 << 19;
    } else {
        value &= !(1 << 19);
    }
    if state.partial {
        value |= 1 << 18;
    } else {
        value &= !(1 << 18);
    }
    if state.sleeping {
        value &= !(1 << 17);
    } else {
        value |= 1 << 17;
    }
    if state.display_on {
        value |= 1 << 10;
    } else {
        value &= !(1 << 10);
    }
    value.to_be_bytes().to_vec()
}

#[tracing::instrument(level = "debug", skip(state))]
fn read_power_mode_ili9488(state: &ControllerState) -> Vec<u8> {
    let mut value = 0x08;
    if !state.sleeping {
        value |= 0x10;
    }
    if state.display_on {
        value |= 0x04;
    }
    if state.partial {
        value |= 0x20;
    }
    if state.idle {
        value |= 0x40;
    }
    vec![value]
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_madctl_ili9488(state: &ControllerState) -> Vec<u8> {
    vec![state.madctl.0 & 0xfc]
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_colmod_ili9488(state: &ControllerState) -> Vec<u8> {
    vec![state.pixel_format.dcs_value()]
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_image_mode_ili9488(state: &ControllerState) -> Vec<u8> {
    // ILI9488 RDDIM defines only vertical-scroll and inversion bits.  The
    // simulator has no separate hardware scroll-enable latch.
    vec![u8::from(state.inversion) << 5]
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_signal_mode_ili9488(state: &ControllerState) -> Vec<u8> {
    vec![(u8::from(state.tearing_effect) << 7) | (u8::from(state.tearing_scanline_mode) << 6)]
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_self_diagnostic_ili9488(state: &ControllerState) -> Vec<u8> {
    let _ = state;
    vec![0]
}

#[tracing::instrument(level = "debug", skip(state))]
fn read_id_information(state: &ControllerState) -> Vec<u8> {
    let _ = state;
    // Serial/DSI reads omit the documented dummy period; only the three
    // meaningful ID bytes are returned to the foundation's raw-read path.
    vec![0x54, 0x80, 0x66]
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_dsi_errors(state: &ControllerState) -> Vec<u8> {
    let _ = state;
    vec![0]
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_abc_diagnostic(state: &ControllerState) -> Vec<u8> {
    let _ = state;
    vec![0]
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_id1(state: &ControllerState) -> Vec<u8> {
    let _ = state;
    vec![0x54]
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_id2(state: &ControllerState) -> Vec<u8> {
    let _ = state;
    vec![0x80]
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_id3(state: &ControllerState) -> Vec<u8> {
    let _ = state;
    vec![0x66]
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_nv_status(state: &ControllerState) -> Vec<u8> {
    let _ = state;
    vec![0, 0]
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_id4(state: &ControllerState) -> Vec<u8> {
    let _ = state;
    vec![0, 0x94, 0x88]
}
#[tracing::instrument(level = "debug", skip(state))]
fn read_id_version(state: &ControllerState) -> Vec<u8> {
    let _ = state;
    vec![0]
}

/// Nominal normal-mode rates listed by the ILI9488 data sheet (section 5.3.2)
/// for FRS=0..13 with the default DIVA/RTNA setup.  FRS=14 and 15 are not
/// listed and are therefore rejected as reserved rather than guessed.
const ILI9488_NORMAL_RATES_MILLIHZ: [u32; 14] = [
    28_780, 30_380, 32_170, 34_180, 36_460, 39_060, 42_070, 45_570, 49_710, 54_690, 60_760, 68_360,
    78_130, 91_150,
];

/// The ILI9488 timing example gives 60.76 Hz at RTN=17 and 480+2+2
/// lines; this corresponds to a nominal effective 500 kHz scan clock.  The
/// actual RC oscillator tolerance is intentionally not modeled.
const ILI9488_FOSC_HZ: u64 = 500_000;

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
        .map(|value| (u64::from(value[0] & 0x1f), u64::from(value[1] & 0x1f)))
        .unwrap_or((2, 2));
    let lines = 480 + vfp + vbp;
    let divisor = 1u64 << u32::from(divider & 0x03);
    Ok(((ILI9488_FOSC_HZ * 1_000) / (u64::from(rtn) * divisor * lines)).max(1) as u32)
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
    if first & 0x0c != 0 || !(16..=31).contains(&rtn) || (first >> 4) >= 14 {
        return Err(ControllerError::InvalidParameter {
            opcode: 0xb1,
            message: format!("reserved frame-rate setting [{first:#04x}, {rtn:#04x}]"),
        });
    }
    let rate =
        ILI9488_NORMAL_RATES_MILLIHZ[usize::from(first >> 4)] / (1u32 << u32::from(first & 0x03));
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

// Each register has its own named entry point so tracing identifies the
// actual command, while all non-timing registers deliberately share the same
// no-op effect.
macro_rules! state_only_commands {
    ($(($name:ident, $opcode:literal)),+ $(,)?) => {
        $(
        #[tracing::instrument(level = "debug", skip(state, parameters))]
        fn $name(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
            let _ = (state, parameters, $opcode);
            Ok(())
        }
        )+
    };
}
state_only_commands!(
    (nop_rddidif, 0x04),
    (nop_rdnumed, 0x05),
    (nop_rddst, 0x09),
    (nop_rdabcsdr, 0x68),
    (nop_rdid1, 0xda),
    (nop_rdid2, 0xdb),
    (nop_rdid3, 0xdc),
    (nop_rddpm, 0x0a),
    (nop_rddmadctl, 0x0b),
    (nop_rddcolmod, 0x0c),
    (nop_rddim, 0x0d),
    (nop_rddsm, 0x0e),
    (nop_rddsdr, 0x0f),
    (nop_nvmstatus, 0xd2),
    (nop_rdid4, 0xd3),
    (nop_rdidversion, 0xd8),
    (noop_b0, 0xb0),
    (noop_b4, 0xb4),
    (noop_b5, 0xb5),
    (noop_b6, 0xb6),
    (noop_b7, 0xb7),
    (noop_b9, 0xb9),
    (noop_ba, 0xba),
    (noop_be, 0xbe),
    (noop_c0, 0xc0),
    (noop_c1, 0xc1),
    (noop_c2, 0xc2),
    (noop_c3, 0xc3),
    (noop_c4, 0xc4),
    (noop_c5, 0xc5),
    (noop_c6, 0xc6),
    (noop_c8, 0xc8),
    (noop_c9, 0xc9),
    (noop_ca, 0xca),
    (noop_cb, 0xcb),
    (noop_cc, 0xcc),
    (noop_cd, 0xcd),
    (noop_ce, 0xce),
    (noop_cf, 0xcf),
    (noop_d0, 0xd0),
    (noop_d1, 0xd1),
    (noop_d7, 0xd7),
    (noop_e0, 0xe0),
    (noop_e1, 0xe1),
    (noop_e2, 0xe2),
    (noop_e3, 0xe3),
    (noop_e9, 0xe9),
    (noop_f2, 0xf2),
    (noop_f7, 0xf7),
    (noop_f8, 0xf8),
    (noop_f9, 0xf9),
    (noop_fb, 0xfb),
    (noop_fc, 0xfc),
    (noop_ff, 0xff),
);

fn seed_extended_defaults(state: &mut ControllerState) {
    const ZERO1: [u8; 1] = [0];
    state.set_register(0xb0, &ZERO1);
    state.set_register(0xb1, &[0xa0, 0x11]);
    state.set_register(0xb2, &[0x00, 0x11]);
    state.set_register(0xb3, &[0x00, 0x11]);
    state.set_register(0xb4, &[0x02]);
    state.set_register(0xb5, &[0x02, 0x02, 0x0a, 0x04]);
    state.set_register(0xb6, &[0x02, 0x02, 0x3b]);
    state.set_register(0xb7, &[0x06]);
    state.set_register(0xb9, &[0x04; 12]);
    state.set_register(0xba, &[0x04; 12]);
    state.set_register(0xbe, &[0x00, 0x00]);
    state.set_register(0xc0, &[0x0e, 0x0e]);
    state.set_register(0xc1, &[0x44]);
    state.set_register(0xc2, &[0x33]);
    state.set_register(0xc3, &[0x33]);
    state.set_register(0xc4, &[0x33]);
    state.set_register(0xc5, &[0x00, 0x40, 0x00, 0x40]);
    state.set_register(0xc6, &[0xe0, 0x01]);
    state.set_register(0xc8, &[0xb0]);
    state.set_register(0xc9, &[0xbb]);
    state.set_register(0xca, &[0x0b]);
    state.set_register(0xcb, &[0xa8]);
    state.set_register(0xcc, &[0x03]);
    state.set_register(0xcd, &[0x43]);
    state.set_register(0xce, &[0x02]);
    state.set_register(0xcf, &[0xf8]);
    state.set_register(0xd0, &[0x00, 0x00]);
    state.set_register(0xd1, &[0x55, 0xaa, 0x66]);
    state.set_register(0xd7, &[0x00]);
    state.set_register(
        0xe0,
        &[
            0x00, 0x07, 0x0c, 0x05, 0x13, 0x09, 0x36, 0xaa, 0x46, 0x09, 0x10, 0x0d, 0x1a, 0x1e,
            0x0f,
        ],
    );
    state.set_register(
        0xe1,
        &[
            0x00, 0x20, 0x23, 0x04, 0x10, 0x06, 0x37, 0x56, 0x49, 0x04, 0x0c, 0x0a, 0x33, 0x37,
            0x0f,
        ],
    );
    state.set_register(0xe2, &[0x00; 16]);
    state.set_register(0xe3, &[0x00; 44]);
    state.set_register(0xe9, &[0x00]);
    state.set_register(
        0xf2,
        &[
            0x58, 0x04, 0x12, 0x02, 0x22, 0x42, 0xff, 0x0a, 0x90, 0x14, 0x88,
        ],
    );
    state.set_register(0xf7, &[0xa9, 0x51, 0x2c, 0x82]);
    state.set_register(0xf8, &[0x21, 0x00]);
    state.set_register(0xf9, &[0x00]);
    state.set_register(0xfb, &[0x00]);
    state.set_register(0xfc, &[0x00, 0x05]);
    state.set_register(0xff, &[0x42]);
    // B1h reset FRS=Ah is the documented 60.76 Hz normal-mode setting;
    // B2h/B3h reset to DIV=0, RTN=17, which gives the same nominal timing
    // under the data-sheet's 500 kHz example oscillator.
    state.set_refresh_rate(RefreshMode::Normal, 60_760);
    let default_formula = (ILI9488_FOSC_HZ * 1_000 / (17 * (480 + 2 + 2))) as u32;
    state.set_refresh_rate(RefreshMode::Idle, default_formula);
    state.set_refresh_rate(RefreshMode::Partial, default_formula);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BusOp, Controller, ErrorPolicy};

    fn controller() -> Controller {
        Controller::with_policy(Box::new(Ili9488), ErrorPolicy::Strict)
    }

    fn read(controller: &mut Controller, opcode: u8, clocks: u32) -> Vec<u8> {
        controller.apply(BusOp::CsAssert).unwrap();
        controller.apply(BusOp::Command(vec![opcode])).unwrap();
        controller.apply(BusOp::Read { clocks }).unwrap()
    }

    #[test]
    fn profile_has_documented_geometry_and_ids() {
        let mut c = controller();
        assert_eq!(c.state().gram.width(), 320);
        assert_eq!(c.state().gram.height(), 480);
        assert_eq!(read(&mut c, 0x04, 24), vec![0x54, 0x80, 0x66]);
        assert_eq!(read(&mut c, 0xda, 8), vec![0x54]);
        assert_eq!(read(&mut c, 0xd3, 24), vec![0, 0x94, 0x88]);
    }

    #[test]
    fn twenty_four_bit_write_and_continue_are_rgb888() {
        let mut c = controller();
        c.apply(BusOp::CsAssert).unwrap();
        c.apply(BusOp::Command(vec![0x11, 0x29, 0x3a])).unwrap();
        c.apply(BusOp::Data(vec![0x07])).unwrap();
        c.apply(BusOp::Command(vec![0x2a])).unwrap();
        c.apply(BusOp::Data(vec![0, 0, 0, 1])).unwrap();
        c.apply(BusOp::Command(vec![0x2b])).unwrap();
        c.apply(BusOp::Data(vec![0, 0, 0, 0])).unwrap();
        c.apply(BusOp::Command(vec![0x2c])).unwrap();
        c.apply(BusOp::Data(vec![1, 2, 3])).unwrap();
        c.apply(BusOp::Command(vec![0x3c])).unwrap();
        c.apply(BusOp::Data(vec![4, 5, 6])).unwrap();
        assert_eq!(c.state().gram.get(0, 0).unwrap().red, 1);
        assert_eq!(c.state().gram.get(1, 0).unwrap().blue, 6);
    }

    #[test]
    fn reset_refresh_rates_and_frame_rate_command() {
        let mut c = controller();
        assert_eq!(c.state().refresh_rates.normal_millihz, 60_760);
        assert_eq!(c.state().refresh_rates.idle_millihz, 60_768);
        assert_eq!(c.state().refresh_rates.partial_millihz, 60_768);
        c.apply(BusOp::CsAssert).unwrap();
        c.apply(BusOp::Command(vec![0xb2])).unwrap();
        c.apply(BusOp::Data(vec![0x01, 0x11])).unwrap();
        assert_eq!(c.state().refresh_rates.idle_millihz, 30_384);
        assert_eq!(c.state().register(0xb2), Some(&[0x01, 0x11][..]));
    }

    #[test]
    fn extended_commands_keep_exact_lengths_and_readback() {
        let mut c = controller();
        c.apply(BusOp::CsAssert).unwrap();
        c.apply(BusOp::Command(vec![0xb9])).unwrap();
        c.apply(BusOp::Data(vec![0x09; 12])).unwrap();
        assert_eq!(c.state().register(0xb9), Some(&[0x09; 12][..]));
        assert_eq!(read(&mut c, 0xd2, 24), vec![0, 0, 0]);
    }
}
