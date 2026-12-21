use std::path::Path;

fn main() {
    shader_compiler::build_vertex_and_pixel(Path::new("Shaders/Pixels.hlsl"), &["-O3", "-WX"], "Pixels");
}
