//! Reusable core of the SDL3 TFT controller simulator.
//!
//! Transport decoding, controller semantics, and rendering snapshots are kept
//! independent so the stdin and SDL threads can communicate with ordinary
//! standard-library channels.

pub mod app;
pub mod controller;
pub mod model;
pub mod protocol;

pub use controller::{
    CommandDescriptor, Controller, ControllerError, ControllerState, DeviceModel, ErrorPolicy,
    ParameterForm, ResetKind,
};
pub use model::{FrameSnapshot, Rgb888};
pub use protocol::{BusOp, ProtocolError, ProtocolReader};
