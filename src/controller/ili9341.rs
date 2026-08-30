//! ILI9341 (240x320) command/register model.
//!
//! The level-1 DCS commands are wrapped here rather than relying on the generic
//! table so that the read byte streams match the ILI9341 data sheet (including
//! its documented dummy bytes).  Level-2 commands have no circuit-independent
//! pixel effect; their exact bytes are nevertheless retained in `registers`.

use super::common;
use super::{
    CommandDescriptor, ControllerError, ControllerState, DeviceModel, ParameterForm, RefreshMode,
    ResetKind,
};

const fn descriptor(
    opcode: u8,
    name: &'static str,
    parameters: ParameterForm,
    write: super::WriteHandler,
    read: Option<super::ReadHandler>,
) -> CommandDescriptor {
    CommandDescriptor::new(opcode, name, parameters, write, read)
}

/// The ILI9341's native panel geometry.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ili9341;

impl Ili9341 {
    pub const WIDTH: u16 = 240;
    pub const HEIGHT: u16 = 320;

    pub const fn new() -> Self {
        Self
    }
}

impl DeviceModel for Ili9341 {
    fn name(&self) -> &'static str {
        "ILI9341"
    }

    fn dimensions(&self) -> (u16, u16) {
        (Self::WIDTH, Self::HEIGHT)
    }

    fn command(&self, opcode: u8) -> Option<&'static CommandDescriptor> {
        descriptor_for(opcode)
    }

    fn reset(&self, state: &mut ControllerState, _kind: ResetKind) {
        // Values are the reset values printed in the ILI9341 command tables.
        // The analog/panel effects of these registers are intentionally not
        // invented by this digital GRAM model.
        state.brightness = 0;
        state.display_control = 0;
        state.adaptive_brightness = 0;
        state.minimum_brightness = 0;
        state.set_register(0x36, &[0x00]);
        state.set_register(0x3a, &[0x06]);
        state.set_register(0x51, &[0x00]);
        state.set_register(0x53, &[0x00]);
        state.set_register(0x55, &[0x00]);
        state.set_register(0x5e, &[0x00]);
        state.set_register(0x04, &[0x00, 0x93, 0x41]);
        state.set_register(0xda, &[0x00]);
        state.set_register(0xdb, &[0x80]);
        state.set_register(0xdc, &[0x00]);
        state.set_register(0xd3, &[0x00, 0x93, 0x41]);
        state.set_register(0xb0, &[0x40]);
        state.set_register(0xb1, &[0x00, 0x1b]);
        state.set_register(0xb2, &[0x00, 0x1b]);
        state.set_register(0xb3, &[0x00, 0x1b]);
        state.set_register(0xb4, &[0x02]);
        state.set_register(0xb5, &[0x02, 0x02, 0x0a, 0x14]);
        state.set_register(0xb6, &[0x0a, 0x82, 0x27, 0x00]);
        state.set_register(0xb7, &[0x07]);
        state.set_register(0xb8, &[0x04]);
        state.set_register(0xb9, &[0xb8]);
        state.set_register(0xba, &[0x04]);
        state.set_register(0xbb, &[0xc9]);
        state.set_register(0xbc, &[0x44]);
        state.set_register(0xbe, &[0x0f]);
        state.set_register(0xbf, &[0x00]);
        state.set_register(0xc0, &[0x21]);
        state.set_register(0xc1, &[0x10]);
        state.set_register(0xc5, &[0x31, 0x3c]);
        state.set_register(0xc7, &[0xc0]);
        state.set_register(0xd0, &[0x00, 0x00]);
        state.set_register(0xd1, &[0x55, 0xaa, 0x66]);
        state.set_register(0xd2, &[0x00, 0x00]);
        // Only the constrained gamma nibbles have reset values in the table;
        // unspecified bits are represented as zero, not as random hardware.
        state.set_register(
            0xe0,
            &[
                0x08, 0x00, 0x00, 0x05, 0x00, 0x09, 0x00, 0x00, 0x00, 0x0b, 0x00, 0x00, 0x00, 0x00,
                0x00,
            ],
        );
        state.set_register(
            0xe1,
            &[
                0x08, 0x00, 0x00, 0x07, 0x00, 0x05, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x00,
                0x0f,
            ],
        );
        state.set_register(0xf6, &[0x01, 0x00, 0x00]);
        state.set_register(0xcb, &[0x39, 0x2c, 0x00, 0x34, 0x02]);
        state.set_register(0xcf, &[0x00, 0xa2, 0xf0]);
        state.set_register(0xe8, &[0x84, 0x11, 0x7a]);
        state.set_register(0xe9, &[0x84, 0x11, 0x7a]);
        state.set_register(0xea, &[0x66, 0x00]);
        state.set_register(0xed, &[0x55, 0x01, 0x23, 0x01]);
        state.set_register(0xf2, &[0x02]);
        state.set_register(0xf7, &[0x10]);
        // B1h/B2h/B3h reset to DIVA/B/C=0 and RTNA/B/C=1Bh; the data-sheet
        // table names that nominal setting as 70 Hz.
        state.set_refresh_rate(RefreshMode::Normal, 70_000);
        state.set_refresh_rate(RefreshMode::Idle, 70_000);
        state.set_refresh_rate(RefreshMode::Partial, 70_000);
    }
}

// Every command gets its own named, instrumented entry point.  Delegating the
// visible DCS behavior keeps this profile consistent with the shared engine.
macro_rules! delegate_write {
    ($name:ident, $target:ident) => {
        #[tracing::instrument(level = "debug", skip(state, parameters))]
        pub fn $name(
            state: &mut ControllerState,
            parameters: &[u8],
        ) -> Result<(), ControllerError> {
            common::$target(state, parameters)
        }
    };
}
macro_rules! noop_command {
    ($name:ident) => {
        #[tracing::instrument(level = "debug", skip(state, parameters))]
        pub fn $name(
            state: &mut ControllerState,
            parameters: &[u8],
        ) -> Result<(), ControllerError> {
            // This command drives analog timing/voltage or factory circuitry.
            // It remains a digital register write, but has no grounded GRAM effect.
            let _ = (state, parameters);
            Ok(())
        }
    };
}

// Regulative command set.
delegate_write!(ili_nop, nop);
delegate_write!(ili_software_reset, software_reset);
delegate_write!(ili_sleep_in, sleep_in);
delegate_write!(ili_sleep_out, sleep_out);
delegate_write!(ili_partial_mode_on, partial_mode_on);
delegate_write!(ili_normal_mode_on, normal_mode_on);
delegate_write!(ili_inversion_off, inversion_off);
delegate_write!(ili_inversion_on, inversion_on);
delegate_write!(ili_gamma_set, gamma_set);
delegate_write!(ili_display_off, display_off);
delegate_write!(ili_display_on, display_on);
delegate_write!(ili_column_address_set, column_address_set);
delegate_write!(ili_page_address_set, page_address_set);
delegate_write!(ili_memory_write, memory_write);
delegate_write!(ili_memory_write_continue, memory_write_continue);
delegate_write!(ili_memory_read_command, memory_read_command);
delegate_write!(
    ili_memory_read_continue_command,
    memory_read_continue_command
);
delegate_write!(ili_partial_area, partial_area);
delegate_write!(ili_vertical_scroll_definition, vertical_scroll_definition);
delegate_write!(ili_tearing_effect_off, tearing_effect_off);
delegate_write!(ili_tearing_effect_on, tearing_effect_on);
delegate_write!(ili_memory_access_control, memory_access_control);
delegate_write!(ili_vertical_scroll_start, vertical_scroll_start);
delegate_write!(ili_idle_mode_off, idle_mode_off);
delegate_write!(ili_idle_mode_on, idle_mode_on);
#[tracing::instrument(level = "debug", skip(state, parameters))]
fn ili_interface_pixel_format(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    if !matches!(parameters[0], 0x05 | 0x06) {
        return Err(ControllerError::InvalidParameter {
            opcode: 0x3a,
            message: format!(
                "ILI9341 MCU interface supports only 16- and 18-bit pixels, got 0x{:02x}",
                parameters[0]
            ),
        });
    }
    common::interface_pixel_format(state, parameters)
}
delegate_write!(ili_set_tear_scanline, set_tear_scanline);
delegate_write!(ili_get_scanline_command, get_scanline_command);
delegate_write!(ili_write_display_brightness, write_display_brightness);
delegate_write!(
    ili_read_display_brightness_command,
    read_display_brightness_command
);
delegate_write!(ili_write_control_display, write_control_display);
delegate_write!(
    ili_read_control_display_command,
    read_control_display_command
);
delegate_write!(ili_write_adaptive_brightness, write_adaptive_brightness);
delegate_write!(
    ili_read_adaptive_brightness_command,
    read_adaptive_brightness_command
);
delegate_write!(ili_write_minimum_brightness, write_minimum_brightness);
delegate_write!(
    ili_read_minimum_brightness_command,
    read_minimum_brightness_command
);

#[tracing::instrument(level = "debug", skip(state))]
pub fn ili_read_madctl(state: &ControllerState) -> Vec<u8> {
    vec![0, state.madctl.0 & 0xfc]
}
#[tracing::instrument(level = "debug", skip(state))]
pub fn ili_read_colmod(state: &ControllerState) -> Vec<u8> {
    vec![0, state.pixel_format.dcs_value()]
}
#[tracing::instrument(level = "debug", skip(state))]
pub fn ili_read_display_brightness(state: &ControllerState) -> Vec<u8> {
    vec![0, state.brightness]
}
#[tracing::instrument(level = "debug", skip(state))]
pub fn ili_read_control_display(state: &ControllerState) -> Vec<u8> {
    vec![0, state.display_control]
}
#[tracing::instrument(level = "debug", skip(state))]
pub fn ili_read_adaptive_brightness(state: &ControllerState) -> Vec<u8> {
    vec![0, state.adaptive_brightness]
}
#[tracing::instrument(level = "debug", skip(state))]
pub fn ili_read_minimum_brightness(state: &ControllerState) -> Vec<u8> {
    vec![0, state.minimum_brightness]
}
#[tracing::instrument(level = "debug", skip(state))]
pub fn ili_memory_read(state: &ControllerState) -> Vec<u8> {
    let mut result = vec![0];
    result.extend_from_slice(&common::memory_read(state));
    result
}
#[tracing::instrument(level = "debug", skip(state))]
pub fn ili_get_scanline(state: &ControllerState) -> Vec<u8> {
    let mut result = vec![0];
    result.extend_from_slice(&common::get_scanline(state));
    result
}
delegate_write!(ili_read_identification_command, nop);
delegate_write!(ili_read_display_status_command, nop);
delegate_write!(ili_read_power_mode_command, nop);
delegate_write!(ili_read_madctl_command, nop);
delegate_write!(ili_read_colmod_command, nop);
delegate_write!(ili_read_image_mode_command, nop);
delegate_write!(ili_read_signal_mode_command, nop);
delegate_write!(ili_read_self_diagnostic_command, nop);
delegate_write!(ili_read_id1_command, nop);
delegate_write!(ili_read_id2_command, nop);
delegate_write!(ili_read_id3_command, nop);
delegate_write!(ili_read_id4_command, nop);

#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn ili_all_pixels_off(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    common::all_pixels_off(state, parameters)
}
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn ili_all_pixels_on(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    common::all_pixels_on(state, parameters)
}

#[tracing::instrument(level = "debug", skip(state))]
pub fn ili_read_display_status(state: &ControllerState) -> Vec<u8> {
    // The first byte is the DBI dummy byte.  Remaining bytes are the sparse
    // fields D[31:25], D[22:16], D[10:8], and D[7:5] respectively.
    let order = ((state.madctl.0 >> 1) & 0x7e) | ((state.madctl.0 & 0x04) >> 1);
    let format = match state.pixel_format {
        crate::model::PixelFormat::Bits16 => 0x50,
        crate::model::PixelFormat::Bits18 => 0x60,
        _ => 0x00,
    };
    let mode = format
        | (u8::from(state.idle) << 3)
        | (u8::from(state.partial) << 2)
        | (u8::from(!state.sleeping) << 1)
        | u8::from(!state.partial);
    let display = (u8::from(state.display_on) << 2) | (u8::from(state.tearing_effect) << 1);
    vec![0, order, mode, display, 0]
}

#[tracing::instrument(level = "debug", skip(state))]
pub fn ili_read_power_mode(state: &ControllerState) -> Vec<u8> {
    vec![
        0,
        (u8::from(state.idle) << 6)
            | (u8::from(state.partial) << 5)
            | (u8::from(!state.sleeping) << 4)
            | 0x08
            | (u8::from(state.display_on) << 2),
    ]
}
#[tracing::instrument(level = "debug", skip(state))]
pub fn ili_read_image_mode(state: &ControllerState) -> Vec<u8> {
    // RDDIM exposes the selected gamma curve as GC2:0; inversion is reported
    // by display status, not this register.
    let gamma = match state
        .register(0x26)
        .and_then(|value| value.first())
        .copied()
        .unwrap_or(0x01)
    {
        0x01 => 0,
        0x02 => 1,
        0x04 => 2,
        0x08 => 3,
        _ => 0,
    };
    vec![0, gamma]
}
#[tracing::instrument(level = "debug", skip(state))]
pub fn ili_read_signal_mode(state: &ControllerState) -> Vec<u8> {
    vec![
        0,
        (u8::from(state.tearing_effect) << 7) | (u8::from(state.tearing_scanline_mode) << 6),
    ]
}
#[tracing::instrument(level = "debug", skip(state))]
pub fn ili_read_self_diagnostic(state: &ControllerState) -> Vec<u8> {
    let _ = state;
    vec![0, 0]
}

#[tracing::instrument(level = "debug", skip(state))]
pub fn ili_read_identification(state: &ControllerState) -> Vec<u8> {
    let _ = state;
    vec![0, 0x00, 0x80, 0x00]
}
#[tracing::instrument(level = "debug", skip(state))]
pub fn ili_read_id1(state: &ControllerState) -> Vec<u8> {
    vec![
        0,
        state
            .register(0xda)
            .and_then(|v| v.first())
            .copied()
            .unwrap_or(0),
    ]
}
#[tracing::instrument(level = "debug", skip(state))]
pub fn ili_read_id2(state: &ControllerState) -> Vec<u8> {
    vec![
        0,
        state
            .register(0xdb)
            .and_then(|v| v.first())
            .copied()
            .unwrap_or(0x80),
    ]
}
#[tracing::instrument(level = "debug", skip(state))]
pub fn ili_read_id3(state: &ControllerState) -> Vec<u8> {
    vec![
        0,
        state
            .register(0xdc)
            .and_then(|v| v.first())
            .copied()
            .unwrap_or(0),
    ]
}
#[tracing::instrument(level = "debug", skip(state))]
pub fn ili_read_id4(state: &ControllerState) -> Vec<u8> {
    // D3 has a dummy first parameter followed by the three documented ID4
    // bytes (00h, 93h, 41h).
    state.register(0xd3).map_or_else(
        || vec![0, 0, 0x93, 0x41],
        |value| {
            let mut result = Vec::with_capacity(value.len() + 1);
            result.push(0);
            result.extend_from_slice(value);
            result
        },
    )
}

// Level-2 commands: retained register writes with deliberately no analog,
// timing, backlight, NVM, or gamma visual simulation.
noop_command!(ili_rgb_interface_signal_control);
/// ILI9341 section 8.3.2--8.3.4 gives a nominal 1.625 us clock unit and a
/// lookup table for RTN=16..31.  The table's rates are for DIVA=0; the other
/// DIVA settings divide that nominal rate by 2, 4, or 8.
const ILI9341_FRAME_RATES_HZ: [u32; 16] = [
    119, 112, 106, 100, 95, 90, 86, 83, 79, 76, 73, 70, 68, 65, 63, 61,
];

fn ili9341_frame_rate(opcode: u8, parameters: &[u8]) -> Result<u32, ControllerError> {
    let Some((&first, &second)) = parameters.first().zip(parameters.get(1)) else {
        return Err(ControllerError::InvalidParameter {
            opcode,
            message: "frame-rate control requires two parameters".into(),
        });
    };
    // DIVA/DIVB/DIVC occupy only the low two bits; RTN values below 16 are
    // explicitly marked Setting prohibited in the data sheet.
    if first & 0xfc != 0 || !(16..=31).contains(&second) {
        return Err(ControllerError::InvalidParameter {
            opcode,
            message: format!("reserved frame-rate setting [{first:#04x}, {second:#04x}]"),
        });
    }
    let divisor = 1u32 << u32::from(first & 0x03);
    // Each profile command retains its exact bytes in Controller::execute;
    // this only computes the pacing projection.
    Ok(ILI9341_FRAME_RATES_HZ[usize::from(second - 16)] * 1_000 / divisor)
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
fn ili_frame_control_normal(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    let rate = ili9341_frame_rate(0xb1, parameters)?;
    state.set_refresh_rate(RefreshMode::Normal, rate);
    Ok(())
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
fn ili_frame_control_idle(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    let rate = ili9341_frame_rate(0xb2, parameters)?;
    state.set_refresh_rate(RefreshMode::Idle, rate);
    Ok(())
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
fn ili_frame_control_partial(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    let rate = ili9341_frame_rate(0xb3, parameters)?;
    state.set_refresh_rate(RefreshMode::Partial, rate);
    Ok(())
}
noop_command!(ili_display_inversion_control);
noop_command!(ili_blanking_porch_control);
noop_command!(ili_display_function_control);
noop_command!(ili_entry_mode_set);
noop_command!(ili_backlight_control_1);
noop_command!(ili_backlight_control_2);
noop_command!(ili_backlight_control_3);
noop_command!(ili_backlight_control_4);
noop_command!(ili_backlight_control_5);
noop_command!(ili_backlight_control_7);
noop_command!(ili_backlight_control_8);
noop_command!(ili_power_control_1);
noop_command!(ili_power_control_2);
noop_command!(ili_vcom_control_1);
noop_command!(ili_vcom_control_2);
noop_command!(ili_nv_memory_write);
noop_command!(ili_nv_memory_protection_key);
noop_command!(ili_positive_gamma_correction);
noop_command!(ili_negative_gamma_correction);
noop_command!(ili_digital_gamma_control_1);
noop_command!(ili_digital_gamma_control_2);
noop_command!(ili_interface_control);
// Extend-register command set (section 8.4 of the data sheet).
noop_command!(ili_power_control_a);
noop_command!(ili_power_control_b);
noop_command!(ili_driver_timing_control_a);
noop_command!(ili_driver_timing_control_a_external);
noop_command!(ili_driver_timing_control_b);
noop_command!(ili_power_on_sequence_control);
noop_command!(ili_enable_3g);
noop_command!(ili_pump_ratio_control);

#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn ili_color_set(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    // RGBSET requires exactly 128 bytes.  Its LUT is protected across software
    // reset; this handler only stores a deterministic digital copy.
    if parameters.is_empty() {
        return Ok(());
    }
    let mut value = state.register(0x2d).unwrap_or(&[]).to_vec();
    value.extend_from_slice(parameters);
    value.truncate(128);
    state.set_register(0x2d, &value);
    Ok(())
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn ili_nv_memory_status_read(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    let _ = (state, parameters);
    Ok(())
}

macro_rules! d {
    ($static_name:ident, $opcode:expr, $name:expr, $params:expr, $write:ident, $read:expr) => {
        static $static_name: CommandDescriptor = descriptor($opcode, $name, $params, $write, $read);
    };
}

d!(D00, 0x00, "NOP", ParameterForm::Exact(0), ili_nop, None);
d!(
    D01,
    0x01,
    "SWRESET",
    ParameterForm::Exact(0),
    ili_software_reset,
    None
);
d!(
    D04,
    0x04,
    "RDDIDIF",
    ParameterForm::Exact(0),
    ili_read_identification_command,
    Some(ili_read_identification)
);
d!(
    D09,
    0x09,
    "RDDST",
    ParameterForm::Exact(0),
    ili_read_display_status_command,
    Some(ili_read_display_status)
);
d!(
    D0A,
    0x0a,
    "RDDPM",
    ParameterForm::Exact(0),
    ili_read_power_mode_command,
    Some(ili_read_power_mode)
);
d!(
    D0B,
    0x0b,
    "RDDMADCTL",
    ParameterForm::Exact(0),
    ili_read_madctl_command,
    Some(ili_read_madctl)
);
d!(
    D0C,
    0x0c,
    "RDDCOLMOD",
    ParameterForm::Exact(0),
    ili_read_colmod_command,
    Some(ili_read_colmod)
);
d!(
    D0D,
    0x0d,
    "RDDIM",
    ParameterForm::Exact(0),
    ili_read_image_mode_command,
    Some(ili_read_image_mode)
);
d!(
    D0E,
    0x0e,
    "RDDSM",
    ParameterForm::Exact(0),
    ili_read_signal_mode_command,
    Some(ili_read_signal_mode)
);
d!(
    D0F,
    0x0f,
    "RDDSDR",
    ParameterForm::Exact(0),
    ili_read_self_diagnostic_command,
    Some(ili_read_self_diagnostic)
);
d!(
    D10,
    0x10,
    "SLPIN",
    ParameterForm::Exact(0),
    ili_sleep_in,
    None
);
d!(
    D11,
    0x11,
    "SLPOUT",
    ParameterForm::Exact(0),
    ili_sleep_out,
    None
);
d!(
    D12,
    0x12,
    "PTLON",
    ParameterForm::Exact(0),
    ili_partial_mode_on,
    None
);
d!(
    D13,
    0x13,
    "NORON",
    ParameterForm::Exact(0),
    ili_normal_mode_on,
    None
);
d!(
    D20,
    0x20,
    "INVOFF",
    ParameterForm::Exact(0),
    ili_inversion_off,
    None
);
d!(
    D21,
    0x21,
    "INVON",
    ParameterForm::Exact(0),
    ili_inversion_on,
    None
);
d!(
    D26,
    0x26,
    "GAMSET",
    ParameterForm::Exact(1),
    ili_gamma_set,
    None
);
d!(
    D22,
    0x22,
    "ALLPOFF",
    ParameterForm::Exact(0),
    ili_all_pixels_off,
    None
);
d!(
    D23,
    0x23,
    "ALLPON",
    ParameterForm::Exact(0),
    ili_all_pixels_on,
    None
);
d!(
    D28,
    0x28,
    "DISPOFF",
    ParameterForm::Exact(0),
    ili_display_off,
    None
);
d!(
    D29,
    0x29,
    "DISPON",
    ParameterForm::Exact(0),
    ili_display_on,
    None
);
d!(
    D2A,
    0x2a,
    "CASET",
    ParameterForm::Exact(4),
    ili_column_address_set,
    None
);
d!(
    D2B,
    0x2b,
    "PASET",
    ParameterForm::Exact(4),
    ili_page_address_set,
    None
);
d!(
    D2C,
    0x2c,
    "RAMWR",
    ParameterForm::Stream,
    ili_memory_write,
    None
);
d!(
    D2D,
    0x2d,
    "RGBSET",
    ParameterForm::Exact(128),
    ili_color_set,
    None
);
d!(
    D2E,
    0x2e,
    "RAMRD",
    ParameterForm::Exact(0),
    ili_memory_read_command,
    Some(ili_memory_read)
);
d!(
    D30,
    0x30,
    "PTLAR",
    ParameterForm::Exact(4),
    ili_partial_area,
    None
);
d!(
    D33,
    0x33,
    "VSCRDEF",
    ParameterForm::Exact(6),
    ili_vertical_scroll_definition,
    None
);
d!(
    D34,
    0x34,
    "TEOFF",
    ParameterForm::Exact(0),
    ili_tearing_effect_off,
    None
);
d!(
    D35,
    0x35,
    "TEON",
    ParameterForm::Range {
        minimum: 0,
        maximum: 1
    },
    ili_tearing_effect_on,
    None
);
d!(
    D36,
    0x36,
    "MADCTL",
    ParameterForm::Exact(1),
    ili_memory_access_control,
    Some(ili_read_madctl)
);
d!(
    D37,
    0x37,
    "VSCRSADD",
    ParameterForm::Exact(2),
    ili_vertical_scroll_start,
    None
);
d!(
    D38,
    0x38,
    "IDMOFF",
    ParameterForm::Exact(0),
    ili_idle_mode_off,
    None
);
d!(
    D39,
    0x39,
    "IDMON",
    ParameterForm::Exact(0),
    ili_idle_mode_on,
    None
);
d!(
    D3A,
    0x3a,
    "COLMOD",
    ParameterForm::Exact(1),
    ili_interface_pixel_format,
    Some(ili_read_colmod)
);
d!(
    D3C,
    0x3c,
    "RAMWRC",
    ParameterForm::Stream,
    ili_memory_write_continue,
    None
);
d!(
    D3E,
    0x3e,
    "RAMRDC",
    ParameterForm::Exact(0),
    ili_memory_read_continue_command,
    Some(ili_memory_read)
);
d!(
    D44,
    0x44,
    "SETSCAN",
    ParameterForm::Exact(2),
    ili_set_tear_scanline,
    None
);
d!(
    D45,
    0x45,
    "GETSCAN",
    ParameterForm::Exact(0),
    ili_get_scanline_command,
    Some(ili_get_scanline)
);
d!(
    D51,
    0x51,
    "WRDISBV",
    ParameterForm::Exact(1),
    ili_write_display_brightness,
    Some(ili_read_display_brightness)
);
d!(
    D52,
    0x52,
    "RDDISBV",
    ParameterForm::Exact(0),
    ili_read_display_brightness_command,
    Some(ili_read_display_brightness)
);
d!(
    D53,
    0x53,
    "WRCTRLD",
    ParameterForm::Exact(1),
    ili_write_control_display,
    Some(ili_read_control_display)
);
d!(
    D54,
    0x54,
    "RDCTRLD",
    ParameterForm::Exact(0),
    ili_read_control_display_command,
    Some(ili_read_control_display)
);
d!(
    D55,
    0x55,
    "WRCACE",
    ParameterForm::Exact(1),
    ili_write_adaptive_brightness,
    Some(ili_read_adaptive_brightness)
);
d!(
    D56,
    0x56,
    "RDCABC",
    ParameterForm::Exact(0),
    ili_read_adaptive_brightness_command,
    Some(ili_read_adaptive_brightness)
);
d!(
    D5E,
    0x5e,
    "WRCABCMB",
    ParameterForm::Exact(1),
    ili_write_minimum_brightness,
    Some(ili_read_minimum_brightness)
);
d!(
    D5F,
    0x5f,
    "RDCABCMB",
    ParameterForm::Exact(0),
    ili_read_minimum_brightness_command,
    Some(ili_read_minimum_brightness)
);
d!(
    DDA,
    0xda,
    "RDID1",
    ParameterForm::Exact(0),
    ili_read_id1_command,
    Some(ili_read_id1)
);
d!(
    DDB,
    0xdb,
    "RDID2",
    ParameterForm::Exact(0),
    ili_read_id2_command,
    Some(ili_read_id2)
);
d!(
    DDC,
    0xdc,
    "RDID3",
    ParameterForm::Exact(0),
    ili_read_id3_command,
    Some(ili_read_id3)
);
d!(
    DB0,
    0xb0,
    "IFMODE",
    ParameterForm::Exact(1),
    ili_rgb_interface_signal_control,
    None
);
d!(
    DB1,
    0xb1,
    "FRMCTR1",
    ParameterForm::Exact(2),
    ili_frame_control_normal,
    None
);
d!(
    DB2,
    0xb2,
    "FRMCTR2",
    ParameterForm::Exact(2),
    ili_frame_control_idle,
    None
);
d!(
    DB3,
    0xb3,
    "FRMCTR3",
    ParameterForm::Exact(2),
    ili_frame_control_partial,
    None
);
d!(
    DB4,
    0xb4,
    "INVCTR",
    ParameterForm::Exact(1),
    ili_display_inversion_control,
    None
);
d!(
    DB5,
    0xb5,
    "DISPCTRL",
    ParameterForm::Exact(4),
    ili_blanking_porch_control,
    None
);
d!(
    DB6,
    0xb6,
    "DFUNCTR",
    ParameterForm::Exact(4),
    ili_display_function_control,
    None
);
d!(
    DB7,
    0xb7,
    "EMSET",
    ParameterForm::Exact(1),
    ili_entry_mode_set,
    None
);
d!(
    DB8,
    0xb8,
    "BACKLIGHT1",
    ParameterForm::Exact(1),
    ili_backlight_control_1,
    None
);
d!(
    DB9,
    0xb9,
    "BACKLIGHT2",
    ParameterForm::Exact(1),
    ili_backlight_control_2,
    None
);
d!(
    DBA,
    0xba,
    "BACKLIGHT3",
    ParameterForm::Exact(1),
    ili_backlight_control_3,
    None
);
d!(
    DBB,
    0xbb,
    "BACKLIGHT4",
    ParameterForm::Exact(1),
    ili_backlight_control_4,
    None
);
d!(
    DBC,
    0xbc,
    "BACKLIGHT5",
    ParameterForm::Exact(1),
    ili_backlight_control_5,
    None
);
d!(
    DBE,
    0xbe,
    "BACKLIGHT7",
    ParameterForm::Exact(1),
    ili_backlight_control_7,
    None
);
d!(
    DBF,
    0xbf,
    "BACKLIGHT8",
    ParameterForm::Exact(1),
    ili_backlight_control_8,
    None
);
d!(
    DC0,
    0xc0,
    "PWCTR1",
    ParameterForm::Exact(1),
    ili_power_control_1,
    None
);
d!(
    DC1,
    0xc1,
    "PWCTR2",
    ParameterForm::Exact(1),
    ili_power_control_2,
    None
);
d!(
    DC5,
    0xc5,
    "VMCTR1",
    ParameterForm::Exact(2),
    ili_vcom_control_1,
    None
);
d!(
    DC7,
    0xc7,
    "VMCTR2",
    ParameterForm::Exact(1),
    ili_vcom_control_2,
    None
);
d!(
    DD0,
    0xd0,
    "NVWR",
    ParameterForm::Exact(2),
    ili_nv_memory_write,
    None
);
d!(
    DD1,
    0xd1,
    "NVKEY",
    ParameterForm::Exact(3),
    ili_nv_memory_protection_key,
    None
);
d!(
    DD2,
    0xd2,
    "NVSR",
    ParameterForm::Exact(0),
    ili_nv_memory_status_read,
    Some(ili_read_nv_status)
);
d!(
    DD3,
    0xd3,
    "RDID4",
    ParameterForm::Exact(0),
    ili_read_id4_command,
    Some(ili_read_id4)
);
d!(
    DE0,
    0xe0,
    "PGAMCTRL",
    ParameterForm::Exact(15),
    ili_positive_gamma_correction,
    None
);
d!(
    DE1,
    0xe1,
    "NGAMCTRL",
    ParameterForm::Exact(15),
    ili_negative_gamma_correction,
    None
);
d!(
    DE2,
    0xe2,
    "DGAMCTRL1",
    ParameterForm::Exact(16),
    ili_digital_gamma_control_1,
    None
);
d!(
    DE3,
    0xe3,
    "DGAMCTRL2",
    ParameterForm::Exact(64),
    ili_digital_gamma_control_2,
    None
);
d!(
    DF6,
    0xf6,
    "IFCTL",
    ParameterForm::Exact(3),
    ili_interface_control,
    None
);
d!(
    DCB,
    0xcb,
    "PCTRL_A",
    ParameterForm::Exact(5),
    ili_power_control_a,
    None
);
d!(
    DCF,
    0xcf,
    "PCTRL_B",
    ParameterForm::Exact(3),
    ili_power_control_b,
    None
);
d!(
    DE8,
    0xe8,
    "DTCTRL_A",
    ParameterForm::Exact(3),
    ili_driver_timing_control_a,
    None
);
d!(
    DE9,
    0xe9,
    "DTCTRL_A_EXT",
    ParameterForm::Exact(3),
    ili_driver_timing_control_a_external,
    None
);
d!(
    DEA,
    0xea,
    "DTCTRL_B",
    ParameterForm::Exact(2),
    ili_driver_timing_control_b,
    None
);
d!(
    DED,
    0xed,
    "PSEQCTRL",
    ParameterForm::Exact(4),
    ili_power_on_sequence_control,
    None
);
d!(
    DF2,
    0xf2,
    "ENABLE_3G",
    ParameterForm::Exact(1),
    ili_enable_3g,
    None
);
d!(
    DF7,
    0xf7,
    "PUMPRATIO",
    ParameterForm::Exact(1),
    ili_pump_ratio_control,
    None
);

#[tracing::instrument(level = "debug", skip(state))]
pub fn ili_read_nv_status(state: &ControllerState) -> Vec<u8> {
    state.register(0xd2).map_or_else(
        || vec![0, 0, 0],
        |value| {
            let mut output = vec![0];
            output.extend_from_slice(value);
            output
        },
    )
}

fn descriptor_for(opcode: u8) -> Option<&'static CommandDescriptor> {
    Some(match opcode {
        0x00 => &D00,
        0x01 => &D01,
        0x04 => &D04,
        0x09 => &D09,
        0x0a => &D0A,
        0x0b => &D0B,
        0x0c => &D0C,
        0x0d => &D0D,
        0x0e => &D0E,
        0x0f => &D0F,
        0x10 => &D10,
        0x11 => &D11,
        0x12 => &D12,
        0x13 => &D13,
        0x20 => &D20,
        0x21 => &D21,
        0x22 => &D22,
        0x23 => &D23,
        0x26 => &D26,
        0x28 => &D28,
        0x29 => &D29,
        0x2a => &D2A,
        0x2b => &D2B,
        0x2c => &D2C,
        0x2d => &D2D,
        0x2e => &D2E,
        0x30 => &D30,
        0x33 => &D33,
        0x34 => &D34,
        0x35 => &D35,
        0x36 => &D36,
        0x37 => &D37,
        0x38 => &D38,
        0x39 => &D39,
        0x3a => &D3A,
        0x3c => &D3C,
        0x3e => &D3E,
        0x44 => &D44,
        0x45 => &D45,
        0x51 => &D51,
        0x52 => &D52,
        0x53 => &D53,
        0x54 => &D54,
        0x55 => &D55,
        0x56 => &D56,
        0x5e => &D5E,
        0x5f => &D5F,
        0xda => &DDA,
        0xdb => &DDB,
        0xdc => &DDC,
        0xb0 => &DB0,
        0xb1 => &DB1,
        0xb2 => &DB2,
        0xb3 => &DB3,
        0xb4 => &DB4,
        0xb5 => &DB5,
        0xb6 => &DB6,
        0xb7 => &DB7,
        0xb8 => &DB8,
        0xb9 => &DB9,
        0xba => &DBA,
        0xbb => &DBB,
        0xbc => &DBC,
        0xbe => &DBE,
        0xbf => &DBF,
        0xc0 => &DC0,
        0xc1 => &DC1,
        0xc5 => &DC5,
        0xc7 => &DC7,
        0xd0 => &DD0,
        0xd1 => &DD1,
        0xd2 => &DD2,
        0xd3 => &DD3,
        0xe0 => &DE0,
        0xe1 => &DE1,
        0xe2 => &DE2,
        0xe3 => &DE3,
        0xf6 => &DF6,
        0xcb => &DCB,
        0xcf => &DCF,
        0xe8 => &DE8,
        0xe9 => &DE9,
        0xea => &DEA,
        0xed => &DED,
        0xf2 => &DF2,
        0xf7 => &DF7,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BusOp, Controller, ErrorPolicy, Rgb888};

    fn controller() -> Controller {
        Controller::with_policy(Box::new(Ili9341::new()), ErrorPolicy::Strict)
    }

    fn command(controller: &mut Controller, opcode: u8) {
        controller.apply(BusOp::CsAssert).unwrap();
        controller.apply(BusOp::Command(vec![opcode])).unwrap();
    }

    #[test]
    fn reset_defaults_and_ids_match_data_sheet() {
        let mut c = controller();
        assert_eq!(c.state().gram.width(), 240);
        assert_eq!(c.state().gram.height(), 320);
        command(&mut c, 0xdb);
        assert_eq!(c.apply(BusOp::Read { clocks: 16 }).unwrap(), vec![0, 0x80]);
        command(&mut c, 0xd3);
        assert_eq!(
            c.apply(BusOp::Read { clocks: 32 }).unwrap(),
            vec![0, 0, 0x93, 0x41]
        );
        assert_eq!(c.state().register(0xb1), Some(&[0, 0x1b][..]));
    }

    #[test]
    fn reset_refresh_rates_and_frame_rate_command() {
        let mut c = controller();
        assert_eq!(c.state().refresh_rates.normal_millihz, 70_000);
        assert_eq!(c.state().refresh_rates.idle_millihz, 70_000);
        assert_eq!(c.state().refresh_rates.partial_millihz, 70_000);
        command(&mut c, 0xb1);
        c.apply(BusOp::Data(vec![0x00, 0x1f])).unwrap();
        assert_eq!(c.state().refresh_rates.normal_millihz, 61_000);
        assert_eq!(c.state().register(0xb1), Some(&[0x00, 0x1f][..]));
    }

    #[test]
    fn register_write_reads_back_raw_value() {
        let mut c = controller();
        command(&mut c, 0x51);
        c.apply(BusOp::Data(vec![0x42])).unwrap();
        command(&mut c, 0x52);
        assert_eq!(c.apply(BusOp::Read { clocks: 16 }).unwrap(), vec![0, 0x42]);
    }

    #[test]
    fn core_memory_write_is_visible() {
        let mut c = controller();
        command(&mut c, 0x11);
        command(&mut c, 0x29);
        command(&mut c, 0x3a);
        c.apply(BusOp::Data(vec![0x05])).unwrap();
        command(&mut c, 0x2c);
        c.apply(BusOp::Data(vec![0xf8, 0x00])).unwrap();
        assert_eq!(c.snapshot().pixels[0], Rgb888::new(255, 0, 0));
    }
}
