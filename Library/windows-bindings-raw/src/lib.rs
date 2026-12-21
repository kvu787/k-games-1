//! Raw bindings for the Windows APIs that this repo uses.
//!
//! `bindings.rs` is generated, so don't edit it by hand. To change what it contains, edit the
//! filters in `Program/generate-windows-bindings`, then run:
//!
//! ```powershell
//! cargo run -p generate-windows-bindings
//! ```

// The generated code keeps the names that the Windows headers use.
#[allow(
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    clippy::all
)]
mod bindings;

pub use bindings::*;
