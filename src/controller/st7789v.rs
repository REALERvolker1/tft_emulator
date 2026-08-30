//! ST7789V command model, grounded in the supplied **ST7789VW** data sheet.
//!
//! The requested ST7789V is modeled using the VW variant (`ST7789VW`, revision
//! 1.0, 2017/09).  It specifies a 240 x 320, 18-bit frame RAM and the command
//! set below.  The suffix is not silently ignored: the identity values and the
//! extended command-2 registers are specifically those documented for VW.

use super::common;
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

macro_rules! state_command {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[tracing::instrument(level = "debug", skip(state, parameters))]
        pub fn $name(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
            // The command engine retains the exact bytes in registers. These
            // controls affect analog/timing circuitry absent from an ideal RGB
            // GRAM model, so retaining state is the deterministic behavior.
            let _ = (state, parameters);
            Ok(())
        }
    };
}

// Extended command 2 has no display-pipeline effect in this digital model.
state_command!(
    /// RAM interface selection is retained, but parallel/RGB bus transfers are
    /// outside the byte-oriented framed transport.
    ram_control
);
state_command!(
    /// RGB timing, polarity, and bus mode are state-only: no RGB pin waveform
    /// exists in the simulator.
    rgb_interface_control
);

state_command!(
    /// Partial scan source selection has no effect without analog gate driving.
    partial_control
);
state_command!(
    /// Gate voltage levels are analog driver settings; retain their register
    /// bytes without inventing a panel electrical model.
    gate_control
);
state_command!(
    /// Gate-on/off timing has no deterministic meaning without DOTCLK/HSYNC;
    /// the documented bytes remain available for readback.
    gate_timing_adjustment
);
state_command!(digital_gamma_enable);
state_command!(
    /// VCOM is an analog voltage. It is intentionally a state-only no-op.
    vcom_setting
);
state_command!(power_saving_mode);
state_command!(display_off_power_save);
state_command!(lcm_control);
state_command!(id_code_setting);
state_command!(
    /// VDV/VRH command gating controls the analog power block only.
    vdv_vrh_command_enable
);
state_command!(vrh_set);
state_command!(vdv_set);
state_command!(vcom_offset_set);

state_command!(cabc_control);
state_command!(register_value_selection_1);
state_command!(register_value_selection_2);
state_command!(pwm_frequency_selection);
state_command!(
    /// AVDD/AVCL/VDS are analog power values and cannot affect ideal GRAM.
    power_control_1
);
state_command!(
    /// VAP/VAN signal output is an analog power-control operation.
    vap_van_enable
);
state_command!(command_2_enable);
state_command!(
    /// Positive gamma changes source-driver voltages, not digital RGB pixels.
    positive_voltage_gamma
);
state_command!(
    /// Negative gamma changes source-driver voltages, not digital RGB pixels.
    negative_voltage_gamma
);
state_command!(
    /// The digital gamma table is retained for readback; the ideal RGB output
    /// deliberately does not apply an undocumented LUT transformation.
    digital_gamma_lut_red
);
state_command!(
    /// The digital gamma table is retained for readback; the ideal RGB output
    /// deliberately does not apply an undocumented LUT transformation.
    digital_gamma_lut_blue
);
state_command!(gate_control_2);
state_command!(
    /// SPI2 is a second data-lane serial electrical interface. The framed bus
    /// has no lane timing, so SPI2 enable/read bits are state-only.
    spi2_enable
);
state_command!(power_control_2);
state_command!(
    /// Equalization timing is panel analog timing and has no GRAM equivalent.
    equalize_time_control
);
state_command!(program_control);
state_command!(
    /// PROM/NVM programming is deliberately not simulated: programming flash
    /// would make tests and runs depend on hidden persistent state.
    program_mode_enable
);
state_command!(
    /// NVM address/data selection is retained, while the physical NVM is not.
    nvm_setting
);
state_command!(
    /// PROM action is a state-only no-op; no irreversible programming occurs.
    program_action
);

/// The VW data sheet documents a nominal 10 MHz internal oscillator for these
/// equations. Actual electrical oscillator frequency varies by device; this
/// nominal value keeps simulator pacing deterministic.
const ST7789VW_FOSC_HZ: u64 = 10_000_000;

fn register_byte(state: &ControllerState, opcode: u8, index: usize, default: u8) -> u8 {
    state
        .register(opcode)
        .and_then(|bytes| bytes.get(index))
        .copied()
        .unwrap_or(default)
}

fn frame_rate_millihz(porch_lines: u32, rtn: u8, divide: u32) -> u32 {
    // The data-sheet equations are written as two factors in the
    // denominator: oscillator / (scan lines + porch) / (250 + RTN*16).
    let denominator =
        (320 + porch_lines) as u64 * (250 + u64::from(rtn & 0x1f) * 16) * u64::from(divide);
    ((ST7789VW_FOSC_HZ * 1_000) / denominator).max(1) as u32
}

fn update_refresh_rates(state: &mut ControllerState) {
    let bpa = u32::from(register_byte(state, 0xb2, 0, 0x0c) & 0x7f);
    let fpa = u32::from(register_byte(state, 0xb2, 1, 0x0c) & 0x7f);
    // PSEN=0 makes all modes use the normal FPA/BPA pair; PSEN=1 enables
    // the four-line-scaled FPB/BPB and FPC/BPC pairs from PORCTRL.
    let separate_porch = register_byte(state, 0xb2, 2, 0) & 1 != 0;
    let bpb = u32::from(register_byte(state, 0xb2, 3, 0x33) >> 4 & 0x0f);
    let fpb = u32::from(register_byte(state, 0xb2, 3, 0x33) & 0x0f);
    let bpc = u32::from(register_byte(state, 0xb2, 4, 0x33) >> 4 & 0x0f);
    let fpc = u32::from(register_byte(state, 0xb2, 4, 0x33) & 0x0f);
    let normal_porch = fpa + bpa;
    let normal_rtn = register_byte(state, 0xc6, 0, 0x0f);
    let normal = frame_rate_millihz(normal_porch, normal_rtn, 1);
    state.set_refresh_rate(RefreshMode::Normal, normal);

    let b3_0 = register_byte(state, 0xb3, 0, 0x00);
    let divide = 1u32 << u32::from(b3_0 & 0x03);
    let idle_porch = if separate_porch {
        (fpb + bpb) * 4
    } else {
        normal_porch
    };
    let partial_porch = if separate_porch {
        (fpc + bpc) * 4
    } else {
        normal_porch
    };
    let (idle, partial) = if b3_0 & 0x08 != 0 {
        (
            frame_rate_millihz(idle_porch, register_byte(state, 0xb3, 1, 0x0f), divide),
            frame_rate_millihz(partial_porch, register_byte(state, 0xb3, 2, 0x0f), divide),
        )
    } else {
        // FRSEN=0 explicitly makes both modes follow C6's normal-mode rate.
        (normal, normal)
    };
    state.set_refresh_rate(RefreshMode::Idle, idle);
    state.set_refresh_rate(RefreshMode::Partial, partial);
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
fn porch_setting(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
    let _ = parameters;
    update_refresh_rates(state);
    Ok(())
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
fn frame_rate_control_1(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    let _ = parameters;
    update_refresh_rates(state);
    Ok(())
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
fn frame_rate_control_2(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    let _ = parameters;
    update_refresh_rates(state);
    Ok(())
}

/// Turn on the tearing-effect output. The VW data sheet requires exactly one
/// parameter (TEM), unlike the foundation's optional-parameter DCS fallback.
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn tearing_effect_on(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    state.tearing_effect = true;
    state.tearing_scanline_mode = parameters[0] & 1 != 0;
    Ok(())
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
fn interface_pixel_format(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    if !matches!(parameters[0], 0x03 | 0x05 | 0x06) {
        return Err(ControllerError::InvalidParameter {
            opcode: 0x3a,
            message: format!("unsupported ST7789VW pixel format 0x{:02x}", parameters[0]),
        });
    }
    common::interface_pixel_format(state, parameters)
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn read_display_id(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    let _ = (state, parameters);
    Ok(())
}

#[tracing::instrument(level = "debug", skip(state))]
pub fn display_id(state: &ControllerState) -> Vec<u8> {
    // RDDID's first serial byte is a protocol dummy; the model exposes the
    // three documented ID bytes as register data (the transport has no dummy
    // clock operation). IDSET (C1h) changes these values on the VW model.
    state
        .register(0xc1)
        .map_or_else(|| vec![0x85, 0x85, 0x52], ToOwned::to_owned)
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn read_abc_self_diagnostic(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    let _ = (state, parameters);
    Ok(())
}

#[tracing::instrument(level = "debug", skip(state))]
pub fn abc_self_diagnostic(state: &ControllerState) -> Vec<u8> {
    let _ = state;
    // VW default: D7/D6 both zero (register-loading/functionality checks pass).
    vec![0]
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn read_display_brightness_command(
    state: &mut ControllerState,
    parameters: &[u8],
) -> Result<(), ControllerError> {
    let _ = (state, parameters);
    Ok(())
}

/// RDDISBV reads zero while sleeping or when the VW BCTRL bit is disabled;
/// this is a register readback rule, not a simulated backlight brightness.
#[tracing::instrument(level = "debug", skip(state))]
pub fn display_brightness(state: &ControllerState) -> Vec<u8> {
    if state.sleeping || state.display_control & 0x20 == 0 {
        vec![0]
    } else {
        vec![state.brightness]
    }
}

#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn read_id_1(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
    let _ = (state, parameters);
    Ok(())
}
#[tracing::instrument(level = "debug", skip(state))]
pub fn id_1(state: &ControllerState) -> Vec<u8> {
    vec![
        state
            .register(0xc1)
            .and_then(|value| value.first())
            .copied()
            .unwrap_or(0x85),
    ]
}
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn read_id_2(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
    let _ = (state, parameters);
    Ok(())
}
#[tracing::instrument(level = "debug", skip(state))]
pub fn id_2(state: &ControllerState) -> Vec<u8> {
    vec![
        state
            .register(0xc1)
            .and_then(|value| value.get(1))
            .copied()
            .unwrap_or(0x85),
    ]
}
#[tracing::instrument(level = "debug", skip(state, parameters))]
pub fn read_id_3(state: &mut ControllerState, parameters: &[u8]) -> Result<(), ControllerError> {
    let _ = (state, parameters);
    Ok(())
}
#[tracing::instrument(level = "debug", skip(state))]
pub fn id_3(state: &ControllerState) -> Vec<u8> {
    vec![
        state
            .register(0xc1)
            .and_then(|value| value.get(2))
            .copied()
            .unwrap_or(0x52),
    ]
}

macro_rules! descriptor {
    ($static_name:ident, $opcode:expr, $name:expr, $length:expr, $handler:ident) => {
        static $static_name: CommandDescriptor = command(
            $opcode,
            $name,
            ParameterForm::Exact($length),
            $handler,
            None,
        );
    };
    ($static_name:ident, $opcode:expr, $name:expr, $length:expr, $handler:ident, $read:ident) => {
        static $static_name: CommandDescriptor = command(
            $opcode,
            $name,
            ParameterForm::Exact($length),
            $handler,
            Some($read),
        );
    };
}

descriptor!(RDDID, 0x04, "RDDID", 0, read_display_id, display_id);
descriptor!(TEON, 0x35, "TEON", 1, tearing_effect_on);
descriptor!(COLMOD, 0x3a, "COLMOD", 1, interface_pixel_format);
descriptor!(
    RDDISBV,
    0x52,
    "RDDISBV",
    0,
    read_display_brightness_command,
    display_brightness
);
descriptor!(
    RDABCSDR,
    0x68,
    "RDABCSDR",
    0,
    read_abc_self_diagnostic,
    abc_self_diagnostic
);
descriptor!(RDID1, 0xda, "RDID1", 0, read_id_1, id_1);
descriptor!(RDID2, 0xdb, "RDID2", 0, read_id_2, id_2);
descriptor!(RDID3, 0xdc, "RDID3", 0, read_id_3, id_3);

descriptor!(RAMCTRL, 0xb0, "RAMCTRL", 2, ram_control);
descriptor!(RGBCTRL, 0xb1, "RGBCTRL", 3, rgb_interface_control);
descriptor!(PORCTRL, 0xb2, "PORCTRL", 5, porch_setting);
descriptor!(FRCTRL1, 0xb3, "FRCTRL1", 3, frame_rate_control_1);
descriptor!(PARCTRL, 0xb5, "PARCTRL", 1, partial_control);
descriptor!(GCTRL, 0xb7, "GCTRL", 1, gate_control);
descriptor!(GTADJ, 0xb8, "GTADJ", 4, gate_timing_adjustment);
descriptor!(DGMEN, 0xba, "DGMEN", 1, digital_gamma_enable);
descriptor!(VCOMS, 0xbb, "VCOMS", 1, vcom_setting);
descriptor!(POWSAVE, 0xbc, "POWSAVE", 1, power_saving_mode);
descriptor!(DLPOFFSAVE, 0xbd, "DLPOFFSAVE", 1, display_off_power_save);
descriptor!(LCMCTRL, 0xc0, "LCMCTRL", 1, lcm_control);
descriptor!(IDSET, 0xc1, "IDSET", 3, id_code_setting);
descriptor!(VDVVRHEN, 0xc2, "VDVVRHEN", 2, vdv_vrh_command_enable);
descriptor!(VRHS, 0xc3, "VRHS", 1, vrh_set);
descriptor!(VDVS, 0xc4, "VDVS", 1, vdv_set);
descriptor!(VCMOFSET, 0xc5, "VCMOFSET", 1, vcom_offset_set);
descriptor!(FRCTRL2, 0xc6, "FRCTRL2", 1, frame_rate_control_2);
descriptor!(CABCCTRL, 0xc7, "CABCCTRL", 1, cabc_control);
descriptor!(REGSEL1, 0xc8, "REGSEL1", 1, register_value_selection_1);
descriptor!(REGSEL2, 0xca, "REGSEL2", 1, register_value_selection_2);
descriptor!(PWMFRSEL, 0xcc, "PWMFRSEL", 1, pwm_frequency_selection);
descriptor!(PWCTRL1, 0xd0, "PWCTRL1", 2, power_control_1);
descriptor!(VAPVANEN, 0xd2, "VAPVANEN", 1, vap_van_enable);
descriptor!(CMD2EN, 0xdf, "CMD2EN", 4, command_2_enable);
descriptor!(PVGAMCTRL, 0xe0, "PVGAMCTRL", 14, positive_voltage_gamma);
descriptor!(NVGAMCTRL, 0xe1, "NVGAMCTRL", 14, negative_voltage_gamma);
descriptor!(DGMLUTR, 0xe2, "DGMLUTR", 64, digital_gamma_lut_red);
descriptor!(DGMLUTB, 0xe3, "DGMLUTB", 64, digital_gamma_lut_blue);
descriptor!(GATECTRL, 0xe4, "GATECTRL", 3, gate_control_2);
descriptor!(SPI2EN, 0xe7, "SPI2EN", 1, spi2_enable);
descriptor!(PWCTRL2, 0xe8, "PWCTRL2", 1, power_control_2);
descriptor!(EQCTRL, 0xe9, "EQCTRL", 3, equalize_time_control);
descriptor!(PROMCTRL, 0xec, "PROMCTRL", 1, program_control);
descriptor!(PROMEN, 0xfa, "PROMEN", 4, program_mode_enable);
descriptor!(NVMSET, 0xfc, "NVMSET", 2, nvm_setting);
descriptor!(PROMACT, 0xfe, "PROMACT", 2, program_action);

/// The complete command-2/device-specific lookup. Common MIPI DCS commands
/// are supplied by `controller::common` after this table is consulted.
pub fn descriptor_for(opcode: u8) -> Option<&'static CommandDescriptor> {
    Some(match opcode {
        0x04 => &RDDID,
        0x35 => &TEON,
        0x3a => &COLMOD,
        0x52 => &RDDISBV,
        0x68 => &RDABCSDR,
        0xb0 => &RAMCTRL,
        0xb1 => &RGBCTRL,
        0xb2 => &PORCTRL,
        0xb3 => &FRCTRL1,
        0xb5 => &PARCTRL,
        0xb7 => &GCTRL,
        0xb8 => &GTADJ,
        0xba => &DGMEN,
        0xbb => &VCOMS,
        0xbc => &POWSAVE,
        0xbd => &DLPOFFSAVE,
        0xc0 => &LCMCTRL,
        0xc1 => &IDSET,
        0xc2 => &VDVVRHEN,
        0xc3 => &VRHS,
        0xc4 => &VDVS,
        0xc5 => &VCMOFSET,
        0xc6 => &FRCTRL2,
        0xc7 => &CABCCTRL,
        0xc8 => &REGSEL1,
        0xca => &REGSEL2,
        0xcc => &PWMFRSEL,
        0xd0 => &PWCTRL1,
        0xd2 => &VAPVANEN,
        0xda => &RDID1,
        0xdb => &RDID2,
        0xdc => &RDID3,
        0xdf => &CMD2EN,
        0xe0 => &PVGAMCTRL,
        0xe1 => &NVGAMCTRL,
        0xe2 => &DGMLUTR,
        0xe3 => &DGMLUTB,
        0xe4 => &GATECTRL,
        0xe7 => &SPI2EN,
        0xe8 => &PWCTRL2,
        0xe9 => &EQCTRL,
        0xec => &PROMCTRL,
        0xfa => &PROMEN,
        0xfc => &NVMSET,
        0xfe => &PROMACT,
        _ => return None,
    })
}

/// Zero-sized ST7789VW-backed ST7789V model.
pub struct St7789v;

impl DeviceModel for St7789v {
    fn name(&self) -> &'static str {
        "ST7789V (ST7789VW datasheet variant)"
    }

    fn dimensions(&self) -> (u16, u16) {
        (240, 320)
    }

    fn command(&self, opcode: u8) -> Option<&'static CommandDescriptor> {
        descriptor_for(opcode)
    }

    fn reset(&self, state: &mut ControllerState, _kind: ResetKind) {
        seed_defaults(state);
    }
}

/// Populate power-on, software-reset, and hardware-reset defaults from the VW
/// register tables. LUT defaults are the documented 00h, 04h ... FCh ramps.
fn seed_defaults(state: &mut ControllerState) {
    // VW specifies DBV=00h after reset (unlike the foundation's generic
    // convenience default). This also makes RDDISBV readback exact.
    state.brightness = 0;
    state.set_register(0x51, &[0]);
    // GAMSET is a common DCS command, but its VW reset selection is explicit.
    state.set_register(0x26, &[0x01]);
    const DEFAULTS: &[(u8, &[u8])] = &[
        (0xb0, &[0x00, 0xf0]),
        (0xb1, &[0x40, 0x02, 0x14]),
        (0xb2, &[0x0c, 0x0c, 0x00, 0x33, 0x33]),
        (0xb3, &[0x00, 0x0f, 0x0f]),
        (0xb5, &[0x00]),
        (0xb7, &[0x35]),
        (0xb8, &[0x2a, 0x2b, 0x22, 0x75]),
        (0xba, &[0x00]),
        (0xbb, &[0x20]),
        (0xbc, &[0xff]),
        (0xbd, &[0x2c]),
        (0xc0, &[0x2c]),
        (0xc1, &[0x85, 0x85, 0x52]),
        (0xc2, &[0x01, 0xff]),
        (0xc3, &[0x0b]),
        (0xc4, &[0x20]),
        (0xc5, &[0x20]),
        (0xc6, &[0x0f]),
        (0xc7, &[0x00]),
        (0xc8, &[0x08]),
        (0xca, &[0x0f]),
        (0xcc, &[0x02]),
        (0xd0, &[0xa4, 0xa1]),
        (0xd2, &[0x00]),
        (0xdf, &[0x5a, 0x69, 0x02, 0x00]),
        (0xe4, &[0x27, 0x00, 0x10]),
        (0xe7, &[0x00]),
        (0xe8, &[0x93]),
        (0xe9, &[0x11, 0x11, 0x08]),
        (0xec, &[0x00]),
        (0xfa, &[0x00, 0x00, 0x00, 0x00]),
        (0xfc, &[0x00, 0x00]),
        (0xfe, &[0x00, 0x00]),
    ];
    for &(opcode, value) in DEFAULTS {
        state.set_register(opcode, value);
    }
    let gamma: Vec<u8> = (0..64).map(|index| index * 4).collect();
    state.set_register(0xe2, &gamma);
    state.set_register(0xe3, &gamma);
    // E0/E1 use the VW's 14 individually documented defaults. Keeping the
    // bytes in table order also makes reads and snapshots unsurprising.
    let voltage = [
        0x70, 0x2c, 0x2e, 0x15, 0x10, 0x09, 0x48, 0x03, 0x53, 0x0b, 0x19, 0x18, 0x20, 0x25,
    ];
    state.set_register(0xe0, &voltage);
    state.set_register(0xe1, &voltage);
    update_refresh_rates(state);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BusOp, Controller, ErrorPolicy};

    #[test]
    fn vw_identity_dimensions_and_default_rate_are_explicit() {
        let mut state = ControllerState::new(240, 320);
        St7789v.reset(&mut state, ResetKind::Hardware);
        assert_eq!(St7789v.dimensions(), (240, 320));
        assert_eq!(display_id(&state), vec![0x85, 0x85, 0x52]);
        assert_eq!(state.register(0xb0), Some(&[0x00, 0xf0][..]));
        // 10 MHz*1000 / ((320+12+12) * (250+15*16)).
        assert_eq!(state.refresh_rates.normal_millihz, 59_326);
        assert_eq!(state.refresh_rates.idle_millihz, 59_326);
        assert_eq!(state.refresh_rates.partial_millihz, 59_326);
    }

    #[test]
    fn porch_and_frame_rate_commands_update_active_mode_rates() {
        let mut controller = Controller::with_policy(Box::new(St7789v), ErrorPolicy::Strict);
        controller.apply(BusOp::CsAssert).unwrap();
        controller.apply(BusOp::Command(vec![0xc6])).unwrap();
        controller.apply(BusOp::Data(vec![0])).unwrap();
        assert_eq!(controller.state().refresh_rates.normal_millihz, 116_279);
        controller.apply(BusOp::Command(vec![0xb2])).unwrap();
        controller
            .apply(BusOp::Data(vec![1, 2, 1, 0x34, 0x56]))
            .unwrap();
        assert_eq!(controller.state().refresh_rates.normal_millihz, 123_839);
        // PSEN=1 selects B2's separate four-line idle/partial porches;
        // FRSEN=1 selects B3's RTNB/RTNC and DIV settings.
        controller.apply(BusOp::Command(vec![0xb3])).unwrap();
        controller.apply(BusOp::Data(vec![0x08, 1, 2])).unwrap();
        assert_eq!(controller.state().refresh_rates.idle_millihz, 108_028);
        assert_eq!(controller.state().refresh_rates.partial_millihz, 97_420);
    }

    #[test]
    fn extended_commands_have_datasheet_lengths() {
        assert_eq!(
            descriptor_for(0xb2).map(|d| d.parameters),
            Some(ParameterForm::Exact(5))
        );
        assert_eq!(
            descriptor_for(0x35).map(|d| d.parameters),
            Some(ParameterForm::Exact(1))
        );
        assert_eq!(
            descriptor_for(0xe0).map(|d| d.parameters),
            Some(ParameterForm::Exact(14))
        );
        assert_eq!(
            descriptor_for(0xe2).map(|d| d.parameters),
            Some(ParameterForm::Exact(64))
        );
        assert_eq!(
            descriptor_for(0xfe).map(|d| d.parameters),
            Some(ParameterForm::Exact(2))
        );
    }

    #[test]
    fn lut_defaults_are_the_documented_full_ramp() {
        let mut state = ControllerState::new(240, 320);
        seed_defaults(&mut state);
        let lut = state.register(0xe2).expect("red LUT default");
        assert_eq!(lut.len(), 64);
        assert_eq!((lut[0], lut[31], lut[63]), (0x00, 0x7c, 0xfc));
    }
}
