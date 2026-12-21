// Draws a frame's draw list (drawing/painter.rs) with Direct3D 12, over
// whatever the frame has already, like the program's 3D view: the
// interface's quads, in order, in one instanced draw of a 4-vertex strip, and
// then the pointer, antialiased, with Library/antialiasing. The font's glyphs
// are in a texture of one row, which goes to the GPU once, and so does the
// pointer's sprite, and the frame's quads go into an upload buffer. No sampler
// reads the glyphs: the pixel shader loads them by their integer coordinates,
// so nothing is filtered by the GPU.
//
// The draw list is in the art's pixels, each of which the renderer draws as
// SCALE × SCALE of the screen's: the quads, and the pointer's sprite, which
// goes to the GPU with each of its pixels that many of the screen's, and is
// drawn where the pointer is, in the screen's pixels.

use antialiasing::AntialiasedSprite;
use graphics::{DescriptorHeap, Frame, Gpu, TARGET_FORMAT, UploadBuffer, bytecode, create_shader_texture};
use windows_bindings_raw::*;
use windows_core::Result;

use crate::design::tokens::SCALE;
use crate::drawing::painter::{DrawList, Quad};
use crate::drawing::text::Fonts;
use crate::widgets::pointer::PointerSprite;

const VERTEX_SHADER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/PixelsVertex.cso"));
const PIXEL_SHADER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/PixelsPixel.cso"));

// Where the atlas's view is in the descriptor heap.
const ATLAS_VIEW: usize = 0;

pub struct Renderer {
    // For the interface's quads, through the view that stores colors as they
    // are.
    root_signature: ID3D12RootSignature,
    pipeline: ID3D12PipelineState,
    // Kept for the descriptor of it, which the heap has.
    _atlas: ID3D12Resource,
    descriptors: DescriptorHeap,
    glyph_width: u32,
    upload: Option<UploadBuffer>,
    // The pointer's sprite, on the GPU.
    pointer: AntialiasedSprite,
}

impl Renderer {
    // Makes the pipelines, and copies the font's glyphs and the pointer's
    // sprite to the GPU, and waits for the copies.
    pub fn new(gpu: &mut Gpu, fonts: &Fonts, pointer: &PointerSprite) -> Result<Self> {
        let font = fonts.font();
        unsafe {
            let device = gpu.device.clone();
            let (root_signature, pipeline) = make_pipeline(&device, VERTEX_SHADER, PIXEL_SHADER)?;
            let descriptors = DescriptorHeap::new(&device, D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, 1, true)?;

            let (width, height, pixels) = font.atlas();
            let atlas = create_shader_texture(gpu, DXGI_FORMAT_R8_UNORM, (width, height), 1, &pixels, descriptors.cpu(ATLAS_VIEW))?;
            let sprite = pointer.sprite();
            let (width, height) = (sprite.width() as u32, sprite.height() as u32);
            let pixels = scaled(sprite.pixels(), width as usize);
            let pointer = AntialiasedSprite::new(gpu, width * SCALE, height * SCALE, &pixels)?;

            Ok(Self {
                root_signature,
                pipeline,
                _atlas: atlas,
                descriptors,
                glyph_width: font.glyph_width,
                upload: None,
                pointer,
            })
        }
    }

    // Records the list into the frame, over what it has: the interface's
    // quads, then the pointer. The GPU must be done with the last frame that
    // this renderer drew, whose quads the upload buffer has, which the main
    // loop's pacing and Offscreen::finish make sure of.
    pub fn draw(&mut self, gpu: &Gpu, frame: &Frame, list: &DrawList) -> Result<()> {
        unsafe {
            frame.list.SetDescriptorHeaps(1, &Some(self.descriptors.heap.clone()));
            frame.list.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
        }
        self.draw_quads(gpu, frame, list.quads())?;
        // With its top left corner, its hot spot, at the pointer.
        if let Some(at) = list.pointer() {
            self.pointer.draw(frame, at.x * SCALE as f32, at.y * SCALE as f32);
        }
        Ok(())
    }

    fn draw_quads(&mut self, gpu: &Gpu, frame: &Frame, quads: &[Quad]) -> Result<()> {
        if quads.is_empty() {
            return Ok(());
        }
        let bytes = size_of_val(quads);
        if self.upload.as_ref().is_none_or(|upload| upload.size < bytes) {
            // Twice as big, so that more text doesn't make a new buffer
            // every frame.
            self.upload = Some(unsafe { UploadBuffer::new(&gpu.device, (bytes * 2).max(64 * 1024))? });
        }
        let upload = self.upload.as_ref().unwrap();
        upload.write(0, quads);
        unsafe {
            let commands = &frame.list;
            frame.bind(false, None);
            commands.SetGraphicsRootSignature(&self.root_signature);
            commands.SetPipelineState(&self.pipeline);
            let constants = [(frame.width as f32).to_bits(), (frame.height as f32).to_bits(), self.glyph_width, SCALE];
            commands.SetGraphicsRoot32BitConstants(0, constants.len() as u32, constants.as_ptr() as *const core::ffi::c_void, 0);
            commands.SetGraphicsRootShaderResourceView(1, upload.gpu_address(0));
            commands.SetGraphicsRootDescriptorTable(2, self.descriptors.gpu(ATLAS_VIEW));
            commands.DrawInstanced(4, quads.len() as u32, 0, 0);
        }
        Ok(())
    }
}

// A sprite's pixels, a row of `width` at a time, with each of them SCALE ×
// SCALE of them.
fn scaled<T: Copy>(pixels: &[T], width: usize) -> Vec<T> {
    let scale = SCALE as usize;
    let mut out = Vec::with_capacity(pixels.len() * scale * scale);
    for row in pixels.chunks(width) {
        let wide: Vec<T> = row.iter().flat_map(|pixel| std::iter::repeat_n(*pixel, scale)).collect();
        for _ in 0..scale {
            out.extend_from_slice(&wide);
        }
    }
    out
}

// A pipeline that draws triangles with the shaders, and their root signature,
// through a frame's view that stores colors as they are, over what it has,
// with premultiplied alpha.
unsafe fn make_pipeline(device: &ID3D12Device, vertex_shader: &[u8], pixel_shader: &[u8]) -> Result<(ID3D12RootSignature, ID3D12PipelineState)> {
    unsafe {
        let root_signature: ID3D12RootSignature = device.CreateRootSignature(0, vertex_shader.as_ptr().cast(), vertex_shader.len())?;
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
            VS: bytecode(vertex_shader),
            PS: bytecode(pixel_shader),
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
        description.RTVFormats[0] = TARGET_FORMAT;
        let pipeline: ID3D12PipelineState = device.CreateGraphicsPipelineState(&description)?;
        Ok((root_signature, pipeline))
    }
}
