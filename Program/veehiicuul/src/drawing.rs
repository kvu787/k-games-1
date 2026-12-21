// The ground is drawn without a depth buffer, each part over the ones before,
// so that nothing on it z-fights, and then the models with one.
//
// One frame is on the GPU at a time, so the GPU is done with a buffer by the
// time that it's written again.

use graphics::{DEPTH_FORMAT, TARGET_FORMAT, TARGET_SRGB_FORMAT, DepthBuffer, Frame, Gpu, UploadBuffer};
use math::Matrix;
use meshes::Mesh as Triangles;
use simple_paint::direct3d12::{Mesh, OBJECT_SIZE, Pipeline, Target, UnlitColor, materials_size, unlit_colors_size};
use simple_paint::orthographic::{build_object_transforms, make_projection};
use simple_paint::{GpuMaterial, Material, Parameters, Vertex};
use windows_bindings_raw::*;
use windows_core::{Error, Result};

use crate::camera::{self, Eye};
use crate::ground;
use crate::models::{MOST_SLOTS, Models};
use crate::terrain::Terrain;
use crate::track::{Shape, Track};

static PAINT_VERTEX_SHADER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/SimplePaintVertex.cso"));
static PAINT_PIXEL_SHADER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/SimplePaintPixel.cso"));
static UNLIT_VERTEX_SHADER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/UnlitVertex.cso"));
static UNLIT_PIXEL_SHADER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/UnlitPixel.cso"));

const MATERIALS_SIZE: usize = materials_size(MOST_SLOTS);
const COLORS_SIZE: usize = unlit_colors_size(ground::COLOR_COUNT);
// The ground's transforms and colors, then each instance's transforms and
// materials.
const COLORS_OFFSET: usize = OBJECT_SIZE;
const INSTANCES_OFFSET: usize = COLORS_OFFSET + COLORS_SIZE;
const INSTANCE_SIZE: usize = OBJECT_SIZE + MATERIALS_SIZE;
pub const MOST_INSTANCES: usize = 512;

// `heading` is in radians from +Z toward +X.
pub struct Instance {
    pub model: usize,
    pub position: [f64; 2],
    pub heading: f64,
    pub scale: f64,
    pub materials: Vec<Parameters>,
}

pub struct Ground<'a> {
    pub terrain: &'a Terrain,
    pub track: &'a Track,
    pub shape: &'a Shape,
}

pub struct View<'a> {
    pub eye: Eye,
    // As sRGB, or None for the theme's background.
    pub background: Option<[f32; 3]>,
    pub ground: Option<Ground<'a>>,
    pub instances: &'a [Instance],
}

// A mesh that changes, in an upload buffer.
#[derive(Default)]
struct Changing {
    buffer: Option<UploadBuffer>,
    vertex_bytes: usize,
    index_count: u32,
}

impl Changing {
    fn set(&mut self, device: &ID3D12Device, mesh: &Triangles) -> Result<()> {
        let vertex_bytes = size_of_val(mesh.vertices.as_slice());
        let size = vertex_bytes + size_of_val(mesh.indices.as_slice());
        if self.buffer.as_ref().is_none_or(|buffer| buffer.size < size) {
            self.buffer = Some(unsafe { UploadBuffer::new(device, (size * 2).max(65536))? });
        }
        let buffer = self.buffer.as_ref().unwrap();
        buffer.write(0, &mesh.vertices);
        buffer.write(vertex_bytes, &mesh.indices);
        self.vertex_bytes = vertex_bytes;
        self.index_count = mesh.indices.len() as u32;
        Ok(())
    }

    unsafe fn draw(&self, list: &ID3D12GraphicsCommandList, object: D3D12_GPU_VIRTUAL_ADDRESS, colors: D3D12_GPU_VIRTUAL_ADDRESS) {
        let Some(buffer) = &self.buffer else {
            return;
        };
        if self.index_count == 0 {
            return;
        }
        unsafe {
            list.SetGraphicsRootConstantBufferView(0, object);
            list.SetGraphicsRootConstantBufferView(1, colors);
            list.IASetVertexBuffers(
                0,
                1,
                Some(&D3D12_VERTEX_BUFFER_VIEW {
                    BufferLocation: buffer.gpu_address(0),
                    SizeInBytes: self.vertex_bytes as u32,
                    StrideInBytes: size_of::<Vertex>() as u32,
                }),
            );
            list.IASetIndexBuffer(Some(&D3D12_INDEX_BUFFER_VIEW {
                BufferLocation: buffer.gpu_address(self.vertex_bytes),
                SizeInBytes: self.index_count * 4,
                Format: DXGI_FORMAT_R32_UINT,
            }));
            list.DrawIndexedInstanced(self.index_count, 1, 0, 0, 0);
        }
    }
}

pub struct Drawing {
    paint: Pipeline,
    ground: Pipeline,
    models: Vec<Mesh>,
    terrain: Changing,
    track: Changing,
    terrain_of: Option<Terrain>,
    track_of: Option<Track>,
    constants: UploadBuffer,
    // Each instance's materials as of the last frame, so that they're compiled
    // again only when they change.
    compiled: Vec<(Vec<Parameters>, [GpuMaterial; MOST_SLOTS])>,
    depth: DepthBuffer,
}

fn invalid(error: simple_paint::Error) -> Error {
    Error::new(E_INVALIDARG, error.0)
}

impl Drawing {
    pub fn new(gpu: &mut Gpu, models: &Models) -> Result<Self> {
        unsafe {
            let device = gpu.device.clone();
            // The models' colors are linear, and the ground's already sRGB.
            let target = |format, depth_format| Target {
                format,
                depth_format,
                sample_count: 1,
                cull_mode: D3D12_CULL_MODE_NONE,
            };
            let paint = Pipeline::new(&device, PAINT_VERTEX_SHADER, PAINT_PIXEL_SHADER, &target(TARGET_SRGB_FORMAT, Some(DEPTH_FORMAT)))?;
            let ground = Pipeline::new(&device, UNLIT_VERTEX_SHADER, UNLIT_PIXEL_SHADER, &target(TARGET_FORMAT, None))?;
            let mut meshes = Vec::with_capacity(models.list.len());
            for model in &models.list {
                meshes.push(Mesh::new(gpu, &model.vertices, &model.indices, MOST_SLOTS as u32)?);
            }
            Ok(Drawing {
                paint,
                ground,
                models: meshes,
                terrain: Changing::default(),
                track: Changing::default(),
                terrain_of: None,
                track_of: None,
                constants: UploadBuffer::new(&device, INSTANCES_OFFSET + INSTANCE_SIZE * MOST_INSTANCES)?,
                compiled: Vec::new(),
                depth: DepthBuffer::new(gpu)?,
            })
        }
    }

    // Leaves the frame's target in the render target state.
    pub fn draw(&mut self, gpu: &Gpu, frame: &Frame, view: &View) -> Result<()> {
        let device = &gpu.device;
        let depth = self.depth.clear(gpu, frame)?;
        let eye_view = view.eye.view();
        let aspect = frame.width as f32 / frame.height as f32;
        let height = view.eye.height as f32;
        let projection = make_projection(height * aspect, height, camera::NEAR, camera::FAR).map_err(invalid)?;
        let transforms = |world: Matrix| build_object_transforms(&(world * eye_view), &projection).map_err(invalid);

        let list = &frame.list;
        unsafe {
            if let Some([red, green, blue]) = view.background {
                frame.clear([red, green, blue, 1.0]);
            }
        }
        if let Some(ground) = &view.ground {
            if self.terrain_of.as_ref() != Some(ground.terrain) {
                self.terrain.set(device, &ground::terrain_mesh(ground.terrain))?;
                self.terrain_of = Some(ground.terrain.clone());
            }
            if self.track_of.as_ref() != Some(ground.track) {
                self.track.set(device, &ground::track_mesh(ground.track, ground.shape))?;
                self.track_of = Some(ground.track.clone());
            }
            self.constants.write(0, &[transforms(Matrix::IDENTITY)?]);
            let colors: [UnlitColor; ground::COLOR_COUNT] =
                ground::colors(ground.terrain, ground.track).map(|[red, green, blue]| [red, green, blue, 1.0]);
            self.constants.write(COLORS_OFFSET, &colors);
            let [object, colors] = [self.constants.gpu_address(0), self.constants.gpu_address(COLORS_OFFSET)];
            unsafe {
                frame.bind(false, None);
                self.ground.bind(list);
                self.terrain.draw(list, object, colors);
                self.track.draw(list, object, colors);
            }
        }

        unsafe {
            frame.bind(true, Some(depth));
            self.paint.bind(list);
        }
        for (index, instance) in view.instances.iter().take(MOST_INSTANCES).enumerate() {
            let Some(mesh) = self.models.get(instance.model) else {
                continue;
            };
            let scale = instance.scale as f32;
            let [x, z] = instance.position.map(|value| value as f32);
            let world = Matrix::scaling(scale, scale, scale) * Matrix::rotation_y(instance.heading as f32) * Matrix::translation(x, 0.0, z);
            let offset = INSTANCES_OFFSET + INSTANCE_SIZE * index;
            self.constants.write(offset, &[transforms(world)?]);
            if self.compiled.len() <= index {
                self.compiled.push((Vec::new(), [GpuMaterial::default(); MOST_SLOTS]));
            }
            let (parameters, materials) = &mut self.compiled[index];
            if *parameters != instance.materials {
                for (material, parameters) in materials.iter_mut().zip(&instance.materials) {
                    *material = *Material::compile(parameters).map_err(invalid)?.constants();
                }
                *parameters = instance.materials.clone();
            }
            self.constants.write(offset + OBJECT_SIZE, materials.as_slice());
            unsafe {
                mesh.draw(list, self.constants.gpu_address(offset), self.constants.gpu_address(offset + OBJECT_SIZE));
            }
        }
        Ok(())
    }
}
