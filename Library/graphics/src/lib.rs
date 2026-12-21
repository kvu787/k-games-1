mod depth;
mod device;
mod frame;
mod png;
mod presenter;
mod resources;
mod timer;

pub use depth::DepthBuffer;
pub use device::{AdapterChoice, Gpu, GpuPriority, VideoMemory, gpu_priority, set_gpu_priority};
pub use frame::{Frame, Image, Offscreen, Readback};
pub use png::write_png;
pub use presenter::{PRESENT_ARGUMENTS, PresentStep, Presenter, frame_can_begin, present_then_signal, wait_for_frame};
pub use resources::{
    DescriptorHeap, UploadBuffer, bytecode, create_buffer, create_shader_texture, create_texture,
    heap_properties, transition,
};
pub use timer::{GpuTimer, Span};

use windows_bindings_raw::*;

// Of every frame's target. Flip model swap chains can't be sRGB, so frames
// have an sRGB view as well.
pub const TARGET_FORMAT: DXGI_FORMAT = DXGI_FORMAT_B8G8R8A8_UNORM;
pub const TARGET_SRGB_FORMAT: DXGI_FORMAT = DXGI_FORMAT_B8G8R8A8_UNORM_SRGB;
pub const DEPTH_FORMAT: DXGI_FORMAT = DXGI_FORMAT_D32_FLOAT;
