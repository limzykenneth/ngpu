struct ColorUniforms {
  color: vec4f,
}

struct ScaleUniforms {
  scale: f32,
}

@group(0) @binding(0) var<uniform> colorUniforms: ColorUniforms;
@group(0) @binding(1) var<uniform> scaleUniforms: ScaleUniforms;

@vertex
fn vs_main(@builtin(vertex_index) vertexIndex: u32) -> @builtin(position) vec4f {
  var positions = array<vec2f, 3>(
    vec2f(0.0, 0.5),
    vec2f(-0.5, -0.5),
    vec2f(0.5, -0.5),
  );
  return vec4f(positions[vertexIndex] * scaleUniforms.scale, 0.0, 1.0);
}

@fragment
fn fs_main() -> @location(0) vec4f {
  return colorUniforms.color;
}