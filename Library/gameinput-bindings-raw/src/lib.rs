//! Bindings for GameInput, as the Microsoft.GameInput 4.1.327 NuGet package declares it.
//!
//! `bindings.rs` is generated. README.md says how to change it.

#[allow(
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    clippy::all
)]
mod bindings;

pub use bindings::*;

/// The counterpart of the inline `GameInputCreate` function in `GameInput.h`.
#[allow(non_snake_case)]
pub fn GameInputCreate() -> windows_core::Result<IGameInput> {
    use windows_core::Interface;

    let mut game_input = std::ptr::null_mut();
    unsafe {
        GameInputInitialize(&IGameInput::IID, &mut game_input).ok()?;
        Ok(IGameInput::from_raw(game_input))
    }
}
