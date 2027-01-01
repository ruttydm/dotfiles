//! Draws the map: one pipeline, the land from a buffer that rarely changes and the people from one
//! that is filled every frame.

use std::collections::HashMap;

use rune::compose::{Compositor, DeviceKey, Frame};
use rune_gpu as gpu;

use crate::app::App;
use crate::geom::{Mesh, Vertex};
use crate::sky;

/// The element the map is drawn in.
pub const SLOT: u32 = 1;
const LIGHTS: usize = 64;
const SAMPLES: u32 = 4;
const COLOR: gpu::TextureFormat = gpu::TextureFormat::Rgba8Unorm;
const DEPTH: gpu::TextureFormat = gpu::TextureFormat::Depth32Float;

const WORLD: &str = r#"
struct Uniforms {
    x: vec4<f32>, y: vec4<f32>, z: vec4<f32>,
    // The daylight's colour, and how much night there is.
    sky: vec4<f32>,
    // Time, and the number of lights.
    more: vec4<f32>,
    lights: array<vec4<f32>, 64>,
}
@group(0) @binding(0) var<uniform> u: Uniforms;

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) at: vec3<f32>,
    @location(1) @interpolate(flat) normal: vec3<f32>,
    @location(2) @interpolate(flat) color: vec4<f32>,
}

@vertex
fn vs(@location(0) p: vec3<f32>, @location(1) normal: vec4<f32>, @location(2) color: vec4<f32>) -> Out {
    let q = vec4<f32>(p, 1.0);
    return Out(vec4<f32>(dot(u.x, q), dot(u.y, q), dot(u.z, q), 1.0), p, normal.xyz, color);
}

@fragment
fn fs(in: Out) -> @location(0) vec4<f32> {
    let n = normalize(in.normal);
    let sun = max(dot(n, vec3<f32>(-0.532, 0.726, 0.436)), 0.0);
    var c = in.color.rgb;
    if in.color.a < 0.25 {
        return vec4<f32>(c, 1.0);
    }
    var shade = 0.6 + 0.48 * sun;
    if in.color.a < 0.75 {
        let t = u.more.x;
        let a = sin(in.at.x * 1.9 + t * 0.9 + sin(in.at.z * 2.3 - t * 0.4) * 1.6);
        let b = sin(in.at.z * 5.5 - t * 1.1 + in.at.x * 0.8);
        shade += 0.16 * smoothstep(0.86, 0.97, a * 0.5 + b * 0.5) + 0.02 * a;
    }
    var lit = c * shade * u.sky.rgb;
    let night = u.sky.a;
    if night > 0.02 {
        var glow = 0.0;
        for (var i = 0u; i < u32(u.more.y); i++) {
            let l = u.lights[i];
            let d = l.xyz - in.at;
            let far = length(d);
            let k = clamp(1.0 - far / l.w, 0.0, 1.0);
            glow += k * k * (0.45 + 0.55 * max(dot(n, d / max(far, 0.01)), 0.0));
        }
        lit += (c * 0.8 + 0.1) * vec3<f32>(1.0, 0.68, 0.34) * min(glow, 1.25) * night;
    }
    return vec4<f32>(lit, 1.0);
}
"#;

const PAINT: &str = r#"
struct Place { rect: vec4<f32>, viewport: vec2<f32>, encoded: f32, pad: f32 }
var<immediate> place: Place;
@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var smooth_: sampler;
struct Out { @builtin(position) position: vec4<f32>, @location(0) uv: vec2<f32> }
@vertex
fn vs(@builtin(vertex_index) i: u32) -> Out {
    let corner = vec2<f32>(f32(i & 1u), f32(i >> 1u));
    let at = (place.rect.xy + corner * place.rect.zw) / place.viewport * 2.0 - 1.0;
    return Out(vec4<f32>(at.x, -at.y, 0.0, 1.0), corner);
}
@fragment
fn fs(in: Out) -> @location(0) vec4<f32> {
    let c = textureSample(image, smooth_, in.uv).rgb;
    let linear = select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
    return vec4<f32>(select(linear, c, place.encoded > 0.5), 1.0);
}
"#;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    rows: [[f32; 4]; 3],
    sky: [f32; 4],
    more: [f32; 4],
    lights: [[f32; 4]; LIGHTS],
}

/// A vertex buffer that grows when it has to.
struct Store {
    buffer: gpu::Buffer,
    room: u64,
    count: u32,
}

impl Store {
    fn new(device: &gpu::Device, room: u64) -> Store {
        let usage = gpu::BufferUsages::VERTEX | gpu::BufferUsages::COPY_DST;
        let buffer = device.create_buffer(&gpu::BufferDescriptor { label: Some("gingerscape mesh"), size: room, usage, mapped_at_creation: false });
        Store { buffer, room, count: 0 }
    }

    fn fill(&mut self, f: &mut Frame<'_, App>, mesh: &Mesh) {
        let bytes: &[u8] = bytemuck::cast_slice(&mesh.v);
        if bytes.len() as u64 > self.room {
            *self = Store::new(f.device, (bytes.len() as u64 * 3 / 2).next_multiple_of(256));
        }
        if !bytes.is_empty() {
            f.write_buffer(&self.buffer, 0, bytes);
        }
        self.count = mesh.v.len() as u32;
    }
}

struct Target {
    size: (u32, u32),
    many: gpu::TextureView,
    depth: gpu::TextureView,
    image: gpu::TextureView,
    group: gpu::BindGroup,
}

struct Engine {
    world: gpu::RenderPipeline,
    uniforms: gpu::Buffer,
    uniform_group: gpu::BindGroup,
    land: Store,
    people: Store,
    target: Option<Target>,
    paint_module: gpu::ShaderModule,
    paint_layout: gpu::BindGroupLayout,
    sampler: gpu::Sampler,
    paint: HashMap<gpu::TextureFormat, gpu::RenderPipeline>,
}

impl Engine {
    fn new(device: &gpu::Device) -> Engine {
        rune::gpu::register_wgsl_compiler();
        let shader = |label, code: &'static str| {
            device.create_shader_module(gpu::ShaderModuleDescriptor { label: Some(label), source: gpu::ShaderSource::Wgsl(code.into()) })
        };
        let layout = device.create_bind_group_layout(&gpu::BindGroupLayoutDescriptor {
            label: Some("world"),
            entries: &[gpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: gpu::ShaderStages::VERTEX_FRAGMENT,
                ty: gpu::BindingType::Buffer { ty: gpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let uniforms = device.create_buffer(&gpu::BufferDescriptor {
            label: Some("world"), size: size_of::<Uniforms>() as u64,
            usage: gpu::BufferUsages::UNIFORM | gpu::BufferUsages::COPY_DST, mapped_at_creation: false,
        });
        let uniform_group = device.create_bind_group(&gpu::BindGroupDescriptor {
            label: Some("world"), layout: &layout,
            entries: &[gpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() }],
        });
        let module = shader("world", WORLD);
        let pipeline_layout = device.create_pipeline_layout(&gpu::PipelineLayoutDescriptor { label: Some("world"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let attribute = |format, offset, shader_location| gpu::VertexAttribute { format, offset, shader_location };
        let attributes = [
            attribute(gpu::VertexFormat::Float32x3, 0, 0),
            attribute(gpu::VertexFormat::Snorm8x4, 12, 1),
            attribute(gpu::VertexFormat::Unorm8x4, 16, 2),
        ];
        let world = device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
            label: Some("world"),
            layout: Some(&pipeline_layout),
            vertex: gpu::VertexState {
                module: &module, entry_point: Some("vs"), compilation_options: Default::default(),
                buffers: &[Some(gpu::VertexBufferLayout {
                    array_stride: size_of::<Vertex>() as u64, step_mode: gpu::VertexStepMode::Vertex, attributes: &attributes,
                })],
            },
            fragment: Some(gpu::FragmentState {
                module: &module, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(COLOR.into())],
            }),
            primitive: gpu::PrimitiveState::default(),
            depth_stencil: Some(gpu::DepthStencilState {
                format: DEPTH, depth_write_enabled: Some(true), depth_compare: Some(gpu::CompareFunction::LessEqual),
                stencil: Default::default(), bias: Default::default(),
            }),
            multisample: gpu::MultisampleState { count: SAMPLES, ..Default::default() },
            multiview_mask: None,
            cache: None,
        });
        let entry = |binding, ty| gpu::BindGroupLayoutEntry { binding, visibility: gpu::ShaderStages::FRAGMENT, ty, count: None };
        let paint_layout = device.create_bind_group_layout(&gpu::BindGroupLayoutDescriptor {
            label: Some("paint"),
            entries: &[
                entry(0, gpu::BindingType::Texture {
                    sample_type: gpu::TextureSampleType::Float { filterable: true }, view_dimension: gpu::TextureViewDimension::D2, multisampled: false,
                }),
                entry(1, gpu::BindingType::Sampler(gpu::SamplerBindingType::Filtering)),
            ],
        });
        Engine {
            world, uniforms, uniform_group,
            land: Store::new(device, 1 << 21),
            people: Store::new(device, 1 << 20),
            target: None,
            paint_module: shader("paint", PAINT),
            paint_layout,
            sampler: device.create_sampler(&gpu::SamplerDescriptor { mag_filter: gpu::FilterMode::Linear, min_filter: gpu::FilterMode::Linear, ..Default::default() }),
            paint: HashMap::new(),
        }
    }

    fn resize(&mut self, device: &gpu::Device, size: (u32, u32)) {
        if self.target.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let texture = |format, samples, usage| {
            device.create_texture(&gpu::TextureDescriptor {
                label: Some("gingerscape"), size: gpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                mip_level_count: 1, sample_count: samples, dimension: gpu::TextureDimension::D2, format, usage, view_formats: &[],
            }).create_view(&Default::default())
        };
        let draw = gpu::TextureUsages::RENDER_ATTACHMENT;
        let image = texture(COLOR, 1, draw | gpu::TextureUsages::TEXTURE_BINDING);
        let group = device.create_bind_group(&gpu::BindGroupDescriptor {
            label: Some("paint"), layout: &self.paint_layout,
            entries: &[
                gpu::BindGroupEntry { binding: 0, resource: gpu::BindingResource::TextureView(&image) },
                gpu::BindGroupEntry { binding: 1, resource: gpu::BindingResource::Sampler(&self.sampler) },
            ],
        });
        self.target = Some(Target { size, many: texture(COLOR, SAMPLES, draw), depth: texture(DEPTH, SAMPLES, draw), image, group });
    }

    fn paint_for(&mut self, device: &gpu::Device, format: gpu::TextureFormat) -> &gpu::RenderPipeline {
        let (module, layout) = (&self.paint_module, &self.paint_layout);
        self.paint.entry(format).or_insert_with(|| {
            let layout = device.create_pipeline_layout(&gpu::PipelineLayoutDescriptor { label: Some("paint"), bind_group_layouts: &[Some(layout)], immediate_size: 32 });
            device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
                label: Some("paint"), layout: Some(&layout),
                vertex: gpu::VertexState { module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
                fragment: Some(gpu::FragmentState { module, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(format.into())] }),
                primitive: gpu::PrimitiveState { topology: gpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
                depth_stencil: None, multisample: Default::default(), multiview_mask: None, cache: None,
            })
        })
    }
}

#[derive(Default)]
pub struct Painter {
    key: Option<DeviceKey>,
    engine: Option<Engine>,
    mesh: Mesh,
    lamps: Vec<[f32; 4]>,
    lights: Vec<[f32; 4]>,
    /// The map in the land buffer: its day and version.
    shown: Option<(String, u64)>,
}

impl Compositor<App> for Painter {
    fn features(&self) -> gpu::Features {
        gpu::Features::IMMEDIATES
    }

    fn render(&mut self, f: &mut Frame<'_, App>) {
        if self.key != Some(f.device_key()) {
            (self.key, self.shown) = (Some(f.device_key()), None);
            self.engine = Some(Engine::new(f.device));
        }
        let Some(mut engine) = self.engine.take() else { return f.draw_ui() };
        let t = f.rt.t;
        let app = &f.rt.state;
        let now = (app.scene.land.day.clone(), app.scene.version);
        let rebuilt = self.shown.as_ref() != Some(&now);
        if rebuilt {
            self.lamps = app.scene.build_land(&mut self.mesh);
            self.shown = Some(now);
            engine.land.fill(f, &self.mesh);
        }
        let app = &f.rt.state;
        self.lights.clear();
        app.scene.build_people(&mut self.mesh, t, app.marked(), &mut self.lights);
        if app.scene.land.snows() {
            sky::snow(&mut self.mesh, &app.camera, t);
        }
        self.lights.extend(&self.lamps);
        let (tint, night) = sky::light(app.hour());
        // With more lights than fit, the ones nearest the middle of the view win.
        let mid = app.camera.now.at;
        if self.lights.len() > LIGHTS {
            let far = |l: &[f32; 4]| (l[0] - mid[0]).hypot(l[2] - mid[1]);
            self.lights.sort_by(|a, b| far(a).total_cmp(&far(b)));
            self.lights.truncate(LIGHTS);
        }
        let mut u = Uniforms {
            rows: app.camera.rows(),
            sky: [tint[0], tint[1], tint[2], night],
            more: [(t % 3600.0) as f32, self.lights.len() as f32, 0.0, 0.0],
            lights: [[0.0, 0.0, 0.0, 1.0]; LIGHTS],
        };
        u.lights[..self.lights.len()].copy_from_slice(&self.lights);
        engine.people.fill(f, &self.mesh);
        f.write_buffer(&engine.uniforms, 0, bytemuck::bytes_of(&u));
        engine.resize(f.device, (f.size.0.max(1), f.size.1.max(1)));
        if let Some(target) = &engine.target {
            let mut pass = f.encoder.begin_render_pass(&gpu::RenderPassDescriptor {
                label: Some("world"),
                color_attachments: &[Some(gpu::RenderPassColorAttachment {
                    view: &target.many, depth_slice: None, resolve_target: Some(&target.image),
                    ops: gpu::Operations { load: gpu::LoadOp::Clear(gpu::Color::BLACK), store: gpu::StoreOp::Discard },
                })],
                depth_stencil_attachment: Some(gpu::RenderPassDepthStencilAttachment {
                    view: &target.depth,
                    depth_ops: Some(gpu::Operations { load: gpu::LoadOp::Clear(1.0), store: gpu::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&engine.world);
            pass.set_bind_group(0, &engine.uniform_group, &[]);
            for s in [&engine.land, &engine.people] {
                if s.count > 0 {
                    pass.set_vertex_buffer(0, s.buffer.slice(..));
                    pass.draw(0..s.count, 0..1);
                }
            }
        }
        let (device, clear) = (f.device, f.rt.clear_color());
        f.prepare_ui();
        f.ui.draw_with(f.encoder, f.target, clear, &mut |pass, site| {
            if site.mark != SLOT {
                return;
            }
            let [x, y, w, h] = site.instance.rect;
            let place = [
                x - site.origin[0], y - site.origin[1], w, h, site.size[0] as f32, site.size[1] as f32,
                if site.srgb_blend { 1.0 } else { 0.0 }, 0.0,
            ];
            pass.set_pipeline(engine.paint_for(device, site.format));
            if let Some(target) = &engine.target {
                pass.set_bind_group(0, &target.group, &[]);
                pass.set_immediates(0, bytemuck::cast_slice(&place));
                pass.draw(0..4, 0..1);
            }
        });
        self.engine = Some(engine);
    }

    fn release_gpu(&mut self) {
        (self.engine, self.key, self.shown) = (None, None, None);
    }

    fn animating(&self) -> bool {
        true
    }
}
