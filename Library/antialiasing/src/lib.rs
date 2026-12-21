// Draws pixel art anywhere between the screen's pixels, antialiased, with
// Direct3D 12: a sprite, each of whose pixels is as big as one of the
// screen's, opaque in its own color or transparent, with its top left corner
// at a point that nothing snaps to the screen's pixels. Each of the screen's
// pixels shows the sprite's pixels that lie on it, each by how much of it
// they cover, over what's there, all of it added up in linear light. One quad
// with a shader of its own, Shaders/Sprite.hlsl, works that out from the
// sprite's pixels, which go to the GPU once, and draws it through the frame's
// sRGB view, which blends it in linear light. No sampler reads the sprite's
// pixels: the shader loads them by their integer coordinates and weighs them
// itself. See README.md.
//
// Library/gui-2 draws its pointer with it.

use graphics::{DescriptorHeap, Frame, Gpu, TARGET_SRGB_FORMAT, bytecode, create_shader_texture};
use windows_bindings_raw::*;
use windows_core::Result;

const VERTEX_SHADER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/SpriteVertex.cso"));
const PIXEL_SHADER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/SpritePixel.cso"));

// A sprite on the GPU, and what draws it.
pub struct AntialiasedSprite {
    root_signature: ID3D12RootSignature,
    pipeline: ID3D12PipelineState,
    // Kept for the descriptor of it, which the heap has.
    _texture: ID3D12Resource,
    descriptors: DescriptorHeap,
    width: u32,
    height: u32,
}

impl AntialiasedSprite {
    // The sprite of `width` × `height` pixels, a row at a time from the top,
    // each its red, green and blue in sRGB where it's opaque, or none where
    // it's transparent. Makes the pipeline, copies the pixels to the GPU, and
    // waits for the copy.
    pub fn new(gpu: &mut Gpu, width: u32, height: u32, pixels: &[Option<[u8; 3]>]) -> Result<Self> {
        assert!(width > 0 && height > 0, "a sprite of {width} x {height} pixels has none");
        assert_eq!(pixels.len(), width as usize * height as usize, "a sprite of {width} x {height} pixels");
        unsafe {
            let device = gpu.device.clone();
            let (root_signature, pipeline) = make_pipeline(&device)?;
            let descriptors = DescriptorHeap::new(&device, D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, 1, true)?;
            // Its view reads its colors in linear light.
            let texture = create_shader_texture(gpu, DXGI_FORMAT_R8G8B8A8_UNORM_SRGB, (width, height), 4, &texels(pixels), descriptors.cpu(0))?;
            Ok(Self {
                root_signature,
                pipeline,
                _texture: texture,
                descriptors,
                width,
                height,
            })
        }
    }

    // Records drawing it into the frame, over what the frame has, with its top
    // left corner at x and y, in the frame's pixels. It sets all that it draws
    // with on the frame's command list: the frame's sRGB view as the render
    // target, without a depth buffer, the whole frame as the viewport and
    // scissor, a triangle strip, and its own root signature, pipeline and
    // descriptor heap. So whatever draws after it in the frame sets its own
    // again, like a depth buffer.
    pub fn draw(&self, frame: &Frame, x: f32, y: f32) {
        let (left, top) = (x.floor(), y.floor());
        // As Sprite.hlsl's constants.
        let constants = [
            (frame.width as f32).to_bits(),
            (frame.height as f32).to_bits(),
            left as i32 as u32,
            top as i32 as u32,
            (x - left).to_bits(),
            (y - top).to_bits(),
            self.width,
            self.height,
        ];
        unsafe {
            let commands = &frame.list;
            commands.SetDescriptorHeaps(1, &Some(self.descriptors.heap.clone()));
            commands.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            frame.bind(true, None);
            commands.SetGraphicsRootSignature(&self.root_signature);
            commands.SetPipelineState(&self.pipeline);
            commands.SetGraphicsRoot32BitConstants(0, constants.len() as u32, constants.as_ptr() as *const core::ffi::c_void, 0);
            commands.SetGraphicsRootDescriptorTable(1, self.descriptors.gpu(0));
            commands.DrawInstanced(4, 1, 0, 0);
        }
    }
}

// The pixels as the shader's texture has them, each red, green, blue and
// alpha: an opaque one in its own color, and a transparent one all zeros, so
// that the shader's sum of them is premultiplied.
fn texels(pixels: &[Option<[u8; 3]>]) -> Vec<u8> {
    pixels.iter().flat_map(|pixel| pixel.map_or([0; 4], |[red, green, blue]| [red, green, blue, 255])).collect()
}

// The pipeline that draws the sprite's quad, and its root signature, into a
// frame's sRGB view, over what it has, with premultiplied alpha.
unsafe fn make_pipeline(device: &ID3D12Device) -> Result<(ID3D12RootSignature, ID3D12PipelineState)> {
    unsafe {
        let root_signature: ID3D12RootSignature = device.CreateRootSignature(0, VERTEX_SHADER.as_ptr().cast(), VERTEX_SHADER.len())?;
        let blend = D3D12_RENDER_TARGET_BLEND_DESC {
            BlendEnable: true.into(),
            SrcBlend: D3D12_BLEND_ONE,
            DestBlend: D3D12_BLEND_INV_SRC_ALPHA,
            BlendOp: D3D12_BLEND_OP_ADD,
            SrcBlendAlpha: D3D12_BLEND_ONE,
            DestBlendAlpha: D3D12_BLEND_INV_SRC_ALPHA,
            BlendOpAlpha: D3D12_BLEND_OP_ADD,
            RenderTargetWriteMask: D3D12_COLOR_WRITE_ENABLE_ALL as u8,
            ..Default::default()
        };
        let mut description = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
            pRootSignature: std::mem::transmute_copy(&root_signature),
            VS: bytecode(VERTEX_SHADER),
            PS: bytecode(PIXEL_SHADER),
            BlendState: D3D12_BLEND_DESC {
                RenderTarget: [blend; 8],
                ..Default::default()
            },
            SampleMask: u32::MAX,
            RasterizerState: D3D12_RASTERIZER_DESC {
                FillMode: D3D12_FILL_MODE_SOLID,
                CullMode: D3D12_CULL_MODE_NONE,
                DepthClipEnable: true.into(),
                ..Default::default()
            },
            PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
            NumRenderTargets: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            ..Default::default()
        };
        description.RTVFormats[0] = TARGET_SRGB_FORMAT;
        let pipeline: ID3D12PipelineState = device.CreateGraphicsPipelineState(&description)?;
        Ok((root_signature, pipeline))
    }
}
