//! MIPI DCS commands shared by the supported controller families.

use crate::model::{Madctl, PixelFormat};

use super::{CommandDescriptor, ControllerError, ControllerState, ParameterForm};

const fn command(
    opcode: u8,
    name: &'static str,
    parameters: ParameterForm,
    write: super::WriteHandler,
    read: Option<super::ReadHandler>,
) -> CommandDescriptor {
    CommandDescriptor::new(opcode, name, parameters, write, read)
}

static NOP: CommandDescriptor = command(0x00, "NOP", ParameterForm::Exact(0), nop, None);
static SWRESET: CommandDescriptor = command(
    0x01,
    "SWRESET",
    ParameterForm::Exact(0),
    software_reset,
    None,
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
static SLPIN: CommandDescriptor = command(0x10, "SLPIN", ParameterForm::Exact(0), sleep_in, None);
static SLPOUT: CommandDescriptor =
    command(0x11, "SLPOUT", ParameterForm::Exact(0), sleep_out, None);
static PTLON: CommandDescriptor = command(
    0x12,
    "PTLON",
    ParameterForm::Exact(0),
    partial_mode_on,
    None,
);
static NORON: CommandDescriptor =
    command(0x13, "NORON", ParameterForm::Exact(0), normal_mode_on, None);
static INVOFF: CommandDescriptor =
    command(0x20, "INVOFF", ParameterForm::Exact(0), inversion_off, None);
static INVON: CommandDescriptor =
    command(0x21, "INVON", ParameterForm::Exact(0), inversion_on, None);
static ALLPOFF: CommandDescriptor = command(
    0x22,
    "ALLPOFF",
    ParameterForm::Exact(0),
    all_pixels_off,
    None,
);
static ALLPON: CommandDescriptor =
    command(0x23, "ALLPON", ParameterForm::Exact(0), all_pixels_on, None);
static GAMSET: CommandDescriptor =
    command(0x26, "GAMSET", ParameterForm::Exact(1), gamma_set, None);
static DISPOFF: CommandDescriptor =
    command(0x28, "DISPOFF", ParameterForm::Exact(0), display_off, None);
static DISPON: CommandDescriptor =
    command(0x29, "DISPON", ParameterForm::Exact(0), display_on, None);
static CASET: CommandDescriptor = command(
    0x2a,
    "CASET",
    ParameterForm::Exact(4),
    column_address_set,
    None,
);
static PASET: CommandDescriptor = command(
    0x2b,
    "PASET",
    ParameterForm::Exact(4),
    page_address_set,
    None,
);
static RAMWR: CommandDescriptor = command(0x2c, "RAMWR", ParameterForm::Stream, memory_write, None);
static RAMRD: CommandDescriptor = command(
    0x2e,
    "RAMRD",
    ParameterForm::Exact(0),
    memory_read_command,
    Some(memory_read),
);
static PTLAR: CommandDescriptor =
    command(0x30, "PTLAR", ParameterForm::Exact(4), partial_area, None);
static VSCRDEF: CommandDescriptor = command(
    0x33,
    "VSCRDEF",
    ParameterForm::Exact(6),
    vertical_scroll_definition,
    None,
);
static TEOFF: CommandDescriptor = command(
    0x34,
    "TEOFF",
    ParameterForm::Exact(0),
    tearing_effect_off,
    None,
);
static TEON: CommandDescriptor = command(
    0x35,
    "TEON",
    ParameterForm::Exact(1),
    tearing_effect_on,
    None,
);
static MADCTL: CommandDescriptor = command(
    0x36,
    "MADCTL",
    ParameterForm::Exact(1),
    memory_access_control,
    Some(read_madctl),
);
static VSCRSADD: CommandDescriptor = command(
    0x37,
    "VSCRSADD",
    ParameterForm::Exact(2),
    vertical_scroll_start,
    None,
);
static IDMOFF: CommandDescriptor =
    command(0x38, "IDMOFF", ParameterForm::Exact(0), idle_mode_off, None);
static IDMON: CommandDescriptor =
    command(0x39, "IDMON", ParameterForm::Exact(0), idle_mode_on, None);
static COLMOD: CommandDescriptor = command(
    0x3a,
    "COLMOD",
    ParameterForm::Exact(1),
    interface_pixel_format,
    Some(read_colmod),
);
static RAMWRC: CommandDescriptor = command(
    0x3c,
    "RAMWRC",
    ParameterForm::Stream,
    memory_write_continue,
    None,
);
static RAMRDC: CommandDescriptor = command(
    0x3e,
    "RAMRDC",
    ParameterForm::Exact(0),
    memory_read_continue_command,
    Some(memory_read),
);
static SETSCAN: CommandDescriptor = command(
    0x44,
    "SET_TEAR_SCANLINE",
    ParameterForm::Exact(2),
    set_tear_scanline,
    None,
);
static GETSCAN: CommandDescriptor = command(
    0x45,
    "GET_SCANLINE",
    ParameterForm::Exact(0),
    get_scanline_command,
    Some(get_scanline),
);
static WRDISBV: CommandDescriptor = command(
    0x51,
    "WRDISBV",
    ParameterForm::Exact(1),
    write_display_brightness,
    Some(read_display_brightness),
);
static RDDISBV: CommandDescriptor = command(
    0x52,
    "RDDISBV",
    ParameterForm::Exact(0),
    read_display_brightness_command,
    Some(read_display_brightness),
);
static WRCTRLD: CommandDescriptor = command(
    0x53,
    "WRCTRLD",
    ParameterForm::Exact(1),
    write_control_display,
    Some(read_control_display),
);
static RDCTRLD: CommandDescriptor = command(
    0x54,
    "RDCTRLD",
    ParameterForm::Exact(0),
    read_control_display_command,
    Some(read_control_display),
);
static WRCACE: CommandDescriptor = command(
    0x55,
    "WRCACE",
    ParameterForm::Exact(1),
    write_adaptive_brightness,
    Some(read_adaptive_brightness),
);
static RDCABC: CommandDescriptor = command(
    0x56,
    "RDCABC",
    ParameterForm::Exact(0),
    read_adaptive_brightness_command,
    Some(read_adaptive_brightness),
);
static WRCABCMB: CommandDescriptor = command(
    0x5e,
    "WRCABCMB",
    ParameterForm::Exact(1),
    write_minimum_brightness,
    Some(read_minimum_brightness),
);
static RDCABCMB: CommandDescriptor = command(
    0x5f,
    "RDCABCMB",
    ParameterForm::Exact(0),
    read_minimum_brightness_command,
    Some(read_minimum_brightness),
);

pub fn descriptor(opcode: u8) -> Option<&'static CommandDescriptor> {
    Some(match opcode {
        0x00 => &NOP,
        0x01 => &SWRESET,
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
        0x22 => &ALLPOFF,
        0x23 => &ALLPON,
        0x26 => &GAMSET,
        0x28 => &DISPOFF,
        0x29 => &DISPON,
        0x2a => &CASET,
        0x2b => &PASET,
        0x2c => &RAMWR,
        0x2e => &RAMRD,
        0x30 => &PTLAR,
        0x33 => &VSCRDEF,
        0x34 => &TEOFF,
        0x35 => &TEON,
        0x36 => &MADCTL,
        0x37 => &VSCRSADD,
        0x38 => &IDMOFF,
        0x39 => &IDMON,
        0x3a => &COLMOD,
        0x3c => &RAMWRC,
        0x3e => &RAMRDC,
        0x44 => &SETSCAN,
        0x45 => &GETSCAN,
        0x51 => &WRDISBV,
        0x52 => &RDDISBV,
        0x53 => &WRCTRLD,
        0x54 => &RDCTRLD,
        0x55 => &WRCACE,
        0x56 => &RDCABC,
        0x5e => &WRCABCMB,
        0x5f => &RDCABCMB,
        _ => return None,
    })
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn nop(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
    let _ = (state, parameters);
    Ok(())
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn software_reset(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    let _ = parameters;
    state.software_reset();
    Ok(())
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn sleep_in(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
    let _ = parameters;
    state.sleeping = true;
    Ok(())
}
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn sleep_out(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
    let _ = parameters;
    state.sleeping = false;
    Ok(())
}
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn partial_mode_on(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    let _ = parameters;
    state.partial = true;
    Ok(())
}
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn normal_mode_on(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    let _ = parameters;
    state.partial = false;
    state.idle = false;
    Ok(())
}
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn inversion_off(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    let _ = parameters;
    state.inversion = false;
    Ok(())
}
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn inversion_on(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
    let _ = parameters;
    state.inversion = true;
    Ok(())
}
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn all_pixels_off(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    let _ = parameters;
    state.all_pixels_off = true;
    state.all_pixels_on = false;
    Ok(())
}
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn all_pixels_on(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    let _ = parameters;
    state.all_pixels_on = true;
    state.all_pixels_off = false;
    Ok(())
}

/// Gamma selection affects analog source-driver voltages. With no panel circuit
/// model, retaining the register value is the only grounded deterministic effect.
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn gamma_set(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
    let _ = (state, parameters);
    Ok(())
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn display_off(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
    let _ = parameters;
    state.display_on = false;
    Ok(())
}
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn display_on(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
    let _ = parameters;
    state.display_on = true;
    Ok(())
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn column_address_set(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    state.address_window.column_start = be_u16(parameters, 0);
    state.address_window.column_end = be_u16(parameters, 2);
    Ok(())
}
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn page_address_set(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    state.address_window.row_start = be_u16(parameters, 0);
    state.address_window.row_end = be_u16(parameters, 2);
    Ok(())
}
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn memory_write(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
    if parameters.is_empty() {
        state.begin_memory_write();
    } else {
        state.write_memory(parameters);
    }
    Ok(())
}
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn memory_write_continue(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    if !parameters.is_empty() {
        state.write_memory(parameters);
    }
    Ok(())
}
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn memory_read_command(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    let _ = (state, parameters);
    Ok(())
}
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn memory_read_continue_command(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    let _ = (state, parameters);
    Ok(())
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn partial_area(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
    state.partial_area = Some((be_u16(parameters, 0), be_u16(parameters, 2)));
    Ok(())
}
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn vertical_scroll_definition(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    state.scroll.top_fixed = be_u16(parameters, 0);
    state.scroll.scrolling_rows = be_u16(parameters, 2);
    state.scroll.bottom_fixed = be_u16(parameters, 4);
    Ok(())
}
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn tearing_effect_off(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    let _ = parameters;
    state.tearing_effect = false;
    Ok(())
}
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn tearing_effect_on(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    state.tearing_effect = true;
    state.tearing_scanline_mode = parameters.first().copied().unwrap_or(0) & 1 != 0;
    Ok(())
}
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn memory_access_control(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    state.madctl = Madctl(parameters[0]);
    Ok(())
}
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn vertical_scroll_start(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    state.scroll.start = be_u16(parameters, 0);
    Ok(())
}
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn idle_mode_off(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    let _ = parameters;
    state.idle = false;
    Ok(())
}
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn idle_mode_on(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
    let _ = parameters;
    state.idle = true;
    Ok(())
}
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn interface_pixel_format(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    let Some(format) = PixelFormat::from_dcs(parameters[0]) else {
        return Err(ControllerError::InvalidParameter {
            opcode: 0x3a,
            message: format!("reserved pixel format 0x{:02x}", parameters[0]),
        });
    };
    state.set_pixel_format(format);
    Ok(())
}
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn set_tear_scanline(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    state.tearing_scanline = be_u16(parameters, 0);
    Ok(())
}
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn get_scanline_command(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    let _ = (state, parameters);
    Ok(())
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn write_display_brightness(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    state.brightness = parameters[0];
    Ok(())
}
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn write_control_display(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    state.display_control = parameters[0];
    Ok(())
}

/// Content-adaptive brightness controls panel backlight/power circuitry. The
/// digital mode is retained for readback but does not alter ideal RGB GRAM.
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn write_adaptive_brightness(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    state.adaptive_brightness = parameters[0];
    Ok(())
}
/// Minimum CABC brightness is circuit-dependent; it is state-only in this model.
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn write_minimum_brightness(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    state.minimum_brightness = parameters[0];
    Ok(())
}

macro_rules! read_command {
    ($name:ident) => {
        #[tracing::instrument(level = "debug", skip(state, parameters))]
        pub fn $name(
            state: &mut ControllerState,
            parameters: &[u8],
        ) -> Result<(), ControllerError> {
            let _ = (state, parameters);
            Ok(())
        }
    };
}
read_command!(read_display_status_command);
read_command!(read_power_mode_command);
read_command!(read_madctl_command);
read_command!(read_colmod_command);
read_command!(read_image_mode_command);
read_command!(read_signal_mode_command);
read_command!(read_self_diagnostic_command);
read_command!(read_display_brightness_command);
read_command!(read_control_display_command);
read_command!(read_adaptive_brightness_command);
read_command!(read_minimum_brightness_command);

#[tracing::instrument(level = "debug", skip(state))]
pub fn read_display_status(state: &ControllerState) -> Vec<u8> {
    vec![
        0,
        read_power_mode(state)[0],
        state.madctl.0,
        state.pixel_format.dcs_value(),
    ]
}
#[tracing::instrument(level = "debug", skip(state))]
pub fn read_power_mode(state: &ControllerState) -> Vec<u8> {
    let mut value = 0x08; // display controller is powered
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
pub fn read_madctl(state: &ControllerState) -> Vec<u8> {
    vec![state.madctl.0 & 0xfc]
}
#[tracing::instrument(level = "debug", skip(state))]
pub fn read_colmod(state: &ControllerState) -> Vec<u8> {
    vec![state.pixel_format.dcs_value()]
}
#[tracing::instrument(level = "debug", skip(state))]
pub fn read_image_mode(state: &ControllerState) -> Vec<u8> {
    vec![(u8::from(state.inversion) << 5) | (u8::from(state.all_pixels_on) << 4)]
}
#[tracing::instrument(level = "debug", skip(state))]
pub fn read_signal_mode(state: &ControllerState) -> Vec<u8> {
    vec![(u8::from(state.tearing_effect) << 7) | (u8::from(state.tearing_scanline_mode) << 6)]
}
#[tracing::instrument(level = "debug", skip(state))]
pub fn read_self_diagnostic(state: &ControllerState) -> Vec<u8> {
    let _ = state;
    vec![0xc0]
}
#[tracing::instrument(level = "debug", skip(state))]
pub fn memory_read(state: &ControllerState) -> Vec<u8> {
    let window = state.address_window;
    let width = state.gram.width();
    let height = state.gram.height();
    if width == 0
        || height == 0
        || window.column_start > window.column_end
        || window.row_start > window.row_end
    {
        return Vec::new();
    }

    let (maximum_column, maximum_row) = if state.madctl.row_column_exchanged() {
        (height - 1, width - 1)
    } else {
        (width - 1, height - 1)
    };
    if window.column_start > maximum_column || window.row_start > maximum_row {
        return Vec::new();
    }
    let column_end = window.column_end.min(maximum_column);
    let row_end = window.row_end.min(maximum_row);
    let pixel_count = usize::from(column_end - window.column_start + 1)
        * usize::from(row_end - window.row_start + 1);
    let mut bytes = Vec::with_capacity(pixel_count * 3);
    let mut append_pixel = |column, row| {
        if let Some((x, y)) = state
            .madctl
            .map(column, row, state.gram.width(), state.gram.height())
            && let Some(mut pixel) = state.gram.get(x, y)
        {
            if state.madctl.bgr() {
                pixel = pixel.swap_red_blue();
            }
            bytes.extend([pixel.red, pixel.green, pixel.blue]);
        }
    };
    if state.madctl.row_column_exchanged() {
        for column in window.column_start..=column_end {
            for row in window.row_start..=row_end {
                append_pixel(column, row);
            }
        }
    } else {
        for row in window.row_start..=row_end {
            for column in window.column_start..=column_end {
                append_pixel(column, row);
            }
        }
    }
    bytes
}
#[tracing::instrument(level = "debug", skip(state))]
pub fn get_scanline(state: &ControllerState) -> Vec<u8> {
    state.tearing_scanline.to_be_bytes().to_vec()
}
#[tracing::instrument(level = "debug", skip(state))]
pub fn read_display_brightness(state: &ControllerState) -> Vec<u8> {
    vec![state.brightness]
}
#[tracing::instrument(level = "debug", skip(state))]
pub fn read_control_display(state: &ControllerState) -> Vec<u8> {
    vec![state.display_control]
}
#[tracing::instrument(level = "debug", skip(state))]
pub fn read_adaptive_brightness(state: &ControllerState) -> Vec<u8> {
    vec![state.adaptive_brightness]
}
#[tracing::instrument(level = "debug", skip(state))]
pub fn read_minimum_brightness(state: &ControllerState) -> Vec<u8> {
    vec![state.minimum_brightness]
}

fn be_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_be_bytes([bytes[offset], bytes[offset + 1]])
}
