// Draws a frame's draw list over what the frame has already, each of the art's
// pixels as SCALE × SCALE of the screen's.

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

const ATLAS_VIEW: usize = 0;

pub struct Renderer {
    root_signature: ID3D12RootSignature,
    pipeline: ID3D12PipelineState,
    // Kept for its descriptor, which the heap has.
    _atlas: ID3D12Resource,
    descriptors: DescriptorHeap,
    glyph_width: u32,
    upload: Option<UploadBuffer>,
    pointer: AntialiasedSprite,
}

impl Renderer {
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

    // The GPU must be done with the last frame that this renderer drew, whose
    // quads the upload buffer has.
    pub fn draw(&mut self, gpu: &Gpu, frame: &Frame, list: &DrawList) -> Result<()> {
        unsafe {
            frame.list.SetDescriptorHeaps(1, &Some(self.descriptors.heap.clone()));
            frame.list.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
        }
        self.draw_quads(gpu, frame, list.quads())?;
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
            // Twice as big, so that more text doesn't make a new buffer every
            // frame.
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

// Each pixel as SCALE × SCALE pixels.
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

// For a view that stores colors as they are, with premultiplied alpha.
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
