// video shader support!
use std::sync::Arc;

use eframe::egui;
use eframe::egui_wgpu;
use eframe::wgpu;

use crate::video::ShaderPreset;

const SHADER_WGSL: &str = r#"
struct Uniforms {
    src_size: vec2<f32>,
    dst_size: vec2<f32>,
    preset: u32,
    _pad: u32,
};

@group(0) @binding(0) var tex: texture_2d<f32>;
@group(0) @binding(1) var samp_nearest: sampler;
@group(0) @binding(2) var samp_linear: sampler;
@group(0) @binding(3) var<uniform> u: Uniforms;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VsOut {
    var positions = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0, -1.0),
        vec2<f32>(-1.0,  1.0),
        vec2<f32>(-1.0,  1.0),
        vec2<f32>( 1.0, -1.0),
        vec2<f32>( 1.0,  1.0),
    );
    var uvs = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 0.0),
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(1.0, 0.0),
    );
    var out: VsOut;
    out.pos = vec4<f32>(positions[idx], 0.0, 1.0);
    out.uv = uvs[idx];
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let px = in.uv * u.src_size;
    let cell = fract(px);
    let texel = vec2<f32>(1.0) / u.src_size;
    let base = textureSample(tex, samp_nearest, in.uv).rgb;

    if u.preset == 1u {
        // Dot-Matrix Glow
        let edge_x = smoothstep(0.0, 0.14, cell.x) * (1.0 - smoothstep(0.86, 1.0, cell.x));
        let edge_y = smoothstep(0.0, 0.14, cell.y) * (1.0 - smoothstep(0.86, 1.0, cell.y));
        let dot_mask = mix(0.76, 1.04, edge_x * edge_y);

        let glow = (
            textureSample(tex, samp_linear, in.uv + vec2<f32>( texel.x, 0.0)).rgb +
            textureSample(tex, samp_linear, in.uv + vec2<f32>(-texel.x, 0.0)).rgb +
            textureSample(tex, samp_linear, in.uv + vec2<f32>(0.0,  texel.y)).rgb +
            textureSample(tex, samp_linear, in.uv + vec2<f32>(0.0, -texel.y)).rgb
        ) * 0.25;

        let col = clamp(base * dot_mask + glow * 0.12, vec3<f32>(0.0), vec3<f32>(1.0));
        return vec4<f32>(col, 1.0);
    } else if u.preset == 2u {
        // GBC Subpixel & Color-Bleed
        let bleed_l = textureSample(tex, samp_nearest, in.uv - vec2<f32>(texel.x, 0.0)).rgb;
        let bleed_r = textureSample(tex, samp_nearest, in.uv + vec2<f32>(texel.x, 0.0)).rgb;
        let blended = base * 0.84 + (bleed_l + bleed_r) * 0.08;

        let sub = cell.x * 3.0;
        var mask = vec3<f32>(0.88);
        if sub < 1.0 {
            mask = vec3<f32>(1.12, 0.84, 0.84);
        } else if sub < 2.0 {
            mask = vec3<f32>(0.84, 1.12, 0.84);
        } else {
            mask = vec3<f32>(0.84, 0.84, 1.12);
        }
        let row_gap = mix(0.84, 1.0, smoothstep(0.0, 0.12, cell.y) * (1.0 - smoothstep(0.88, 1.0, cell.y)));
        let col = clamp(blended * mask * row_gap, vec3<f32>(0.0), vec3<f32>(1.0));
        return vec4<f32>(col, 1.0);
    } else if u.preset == 3u {
        // CRT Scanlines
        let scan = 0.82 + 0.18 * cos((cell.y - 0.5) * 6.2831853);
        let sub = fract(in.uv.x * u.dst_size.x / 3.0);
        var grille = vec3<f32>(1.0);
        if sub < 0.333 {
            grille = vec3<f32>(1.08, 0.90, 0.90);
        } else if sub < 0.666 {
            grille = vec3<f32>(0.90, 1.08, 0.90);
        } else {
            grille = vec3<f32>(0.90, 0.90, 1.08);
        }
        let bloom = textureSample(tex, samp_linear, in.uv).rgb;
        let centered = in.uv - vec2<f32>(0.5);
        let vig = clamp(1.0 - dot(centered, centered) * 0.25, 0.80, 1.0);
        let col = clamp((base * 0.86 + bloom * 0.16) * scan * grille * vig, vec3<f32>(0.0), vec3<f32>(1.0));
        return vec4<f32>(col, 1.0);
    }

    return vec4<f32>(base, 1.0);
}
"#;

#[repr(C)]
#[derive(Clone, Copy)]
struct ShaderUniforms {
    src_size: [f32; 2],
    dst_size: [f32; 2],
    preset: u32,
    _pad: u32,
}

impl ShaderUniforms {
    fn as_bytes(&self) -> [u8; 24] {
        let mut out = [0u8; 24];
        out[0..4].copy_from_slice(&self.src_size[0].to_le_bytes());
        out[4..8].copy_from_slice(&self.src_size[1].to_le_bytes());
        out[8..12].copy_from_slice(&self.dst_size[0].to_le_bytes());
        out[12..16].copy_from_slice(&self.dst_size[1].to_le_bytes());
        out[16..20].copy_from_slice(&self.preset.to_le_bytes());
        out[20..24].copy_from_slice(&self._pad.to_le_bytes());
        out
    }
}

pub struct ShaderResources {
    pipeline: wgpu::RenderPipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    sampler_nearest: wgpu::Sampler,
    sampler_linear: wgpu::Sampler,
    uniform_buffer: wgpu::Buffer,
    tex_format: wgpu::TextureFormat,
    texture: Option<(u32, u32, wgpu::Texture, wgpu::BindGroup)>,
}

pub fn init_shader_resources(render_state: &egui_wgpu::RenderState) {
    let device = &render_state.device;
    let target_format = render_state.target_format;
    let tex_format = if target_format.is_srgb() {
        wgpu::TextureFormat::Rgba8UnormSrgb
    } else {
        wgpu::TextureFormat::Rgba8Unorm
    };

    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("accugb_post_shader"),
        source: wgpu::ShaderSource::Wgsl(SHADER_WGSL.into()),
    });

    let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("accugb_post_bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    multisampled: false,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    });

    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("accugb_post_pl"),
        bind_group_layouts: &[Some(&bind_group_layout)],
        immediate_size: 0,
    });

    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("accugb_post_pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState {
                format: target_format,
                blend: Some(wgpu::BlendState::REPLACE),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });

    let sampler_nearest = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("accugb_post_nearest"),
        mag_filter: wgpu::FilterMode::Nearest,
        min_filter: wgpu::FilterMode::Nearest,
        ..Default::default()
    });
    let sampler_linear = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("accugb_post_linear"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });

    let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("accugb_post_uniforms"),
        size: 24,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    render_state
        .renderer
        .write()
        .callback_resources
        .insert(ShaderResources {
            pipeline,
            bind_group_layout,
            sampler_nearest,
            sampler_linear,
            uniform_buffer,
            tex_format,
            texture: None,
        });
}

pub struct ShaderCallback {
    pub rgba: Arc<Vec<u8>>,
    pub width: u32,
    pub height: u32,
    pub preset: ShaderPreset,
    pub dst_size: [f32; 2],
}

impl egui_wgpu::CallbackTrait for ShaderCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen_descriptor: &egui_wgpu::ScreenDescriptor,
        _egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let Some(res) = callback_resources.get_mut::<ShaderResources>() else {
            return Vec::new();
        };

        let recreate = match &res.texture {
            Some((w, h, _, _)) => *w != self.width || *h != self.height,
            None => true,
        };
        if recreate && self.width > 0 && self.height > 0 {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("accugb_post_tex"),
                size: wgpu::Extent3d {
                    width: self.width,
                    height: self.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: res.tex_format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("accugb_post_bg"),
                layout: &res.bind_group_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&res.sampler_nearest),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&res.sampler_linear),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: res.uniform_buffer.as_entire_binding(),
                    },
                ],
            });
            res.texture = Some((self.width, self.height, tex, bg));
        }

        if let Some((_, _, tex, _)) = &res.texture {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &self.rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * self.width),
                    rows_per_image: Some(self.height),
                },
                wgpu::Extent3d {
                    width: self.width,
                    height: self.height,
                    depth_or_array_layers: 1,
                },
            );
        }

        let preset_id = match self.preset {
            ShaderPreset::Off => 0,
            ShaderPreset::DotMatrixGlow => 1,
            ShaderPreset::GbcSubpixel => 2,
            ShaderPreset::CrtScanlines => 3,
        };
        let uniforms = ShaderUniforms {
            src_size: [self.width as f32, self.height as f32],
            dst_size: self.dst_size,
            preset: preset_id,
            _pad: 0,
        };
        queue.write_buffer(&res.uniform_buffer, 0, &uniforms.as_bytes());
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        callback_resources: &egui_wgpu::CallbackResources,
    ) {
        let Some(res) = callback_resources.get::<ShaderResources>() else {
            return;
        };
        let Some((_, _, _, bg)) = &res.texture else {
            return;
        };
        render_pass.set_pipeline(&res.pipeline);
        render_pass.set_bind_group(0, bg, &[]);
        render_pass.draw(0..6, 0..1);
    }
}
