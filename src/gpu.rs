//! The graphics card: one device, and short ways to make what the engine needs on it.
use std::sync::Arc;
use wgpu::util::DeviceExt;

pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub adapter: wgpu::Adapter,
    pub instance: wgpu::Instance,
    pub nearest: wgpu::Sampler,
    pub linear: wgpu::Sampler,
    pub repeat: wgpu::Sampler,
    pub max_size: u32,
    pub max_layers: u32,
}

pub const RGBA: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
pub const MASK: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;

impl Gpu {
    /// The ways to the graphics card, best first. Windows has a second one for when Vulkan is missing.
    pub fn ways() -> Vec<wgpu::Backends> {
        let all = [wgpu::Backends::VULKAN, wgpu::Backends::DX12];
        match std::env::var("TEARSHEET_BACKEND") {
            Ok(b) => vec![all[b.starts_with('d') as usize]],
            Err(_) => all[..1 + cfg!(windows) as usize].to_vec(),
        }
    }
    pub fn instance(way: wgpu::Backends) -> wgpu::Instance {
        let mut d = wgpu::InstanceDescriptor::new_without_display_handle();
        d.backends = way;
        d.flags = if cfg!(debug_assertions) || std::env::var_os("TEARSHEET_VALIDATE").is_some() { wgpu::InstanceFlags::VALIDATION } else { wgpu::InstanceFlags::empty() };
        wgpu::Instance::new(d)
    }

    pub fn new(instance: wgpu::Instance, surface: Option<&wgpu::Surface<'_>>) -> Result<Arc<Self>, String> {
        let pick = |fallback| pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: fallback,
            compatible_surface: surface,
            ..Default::default()
        }));
        let adapter = pick(false).or_else(|_| pick(true)).map_err(|e| e.to_string())?;
        let have = adapter.limits();
        let limits = wgpu::Limits {
            max_texture_dimension_2d: have.max_texture_dimension_2d.min(16384),
            max_texture_array_layers: have.max_texture_array_layers.min(2048),
            max_buffer_size: have.max_buffer_size.min(1 << 30),
            ..wgpu::Limits::default()
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: None,
            required_features: wgpu::Features::empty(),
            required_limits: limits.clone(),
            memory_hints: wgpu::MemoryHints::Manual { suballocated_device_memory_block_size: (1 << 20)..(16 << 20) },
            ..Default::default()
        })).map_err(|e| e.to_string())?;
        // One wrong step on the card must not take the whole picture down with it.
        #[cfg(not(test))]
        device.on_uncaptured_error(Arc::new(|e| eprintln!("graphics: {e}")));
        let sampler = |f, m, a| device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: f, min_filter: f, mipmap_filter: m, address_mode_u: a, address_mode_v: a, ..Default::default() });
        use wgpu::{AddressMode::*, FilterMode::*, MipmapFilterMode as M};
        Ok(Arc::new(Self {
            nearest: sampler(Nearest, M::Nearest, ClampToEdge),
            linear: sampler(Linear, M::Linear, ClampToEdge),
            repeat: sampler(Linear, M::Linear, Repeat),
            max_size: limits.max_texture_dimension_2d,
            max_layers: limits.max_texture_array_layers,
            device, queue, adapter, instance,
        }))
    }

    /// Without a window: for tests and for tools.
    pub fn headless() -> Arc<Self> { Self::new(Self::instance(Self::ways()[0]), None).expect("no graphics driver") }

    pub fn texture(&self, w: u32, h: u32, layers: u32, mips: u32, samples: u32, format: wgpu::TextureFormat, usage: wgpu::TextureUsages) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: layers },
            mip_level_count: mips, sample_count: samples,
            dimension: wgpu::TextureDimension::D2, format, usage, view_formats: &[],
        })
    }

    pub fn uniform<T: bytemuck::Pod>(&self, v: &[T]) -> wgpu::Buffer { self.buffer(v, wgpu::BufferUsages::UNIFORM) }
    pub fn vertices<T: bytemuck::Pod>(&self, v: &[T]) -> wgpu::Buffer { self.buffer(v, wgpu::BufferUsages::VERTEX) }
    pub fn storage<T: bytemuck::Pod>(&self, v: &[T]) -> wgpu::Buffer { self.buffer(v, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST) }
    pub fn buffer<T: bytemuck::Pod>(&self, v: &[T], usage: wgpu::BufferUsages) -> wgpu::Buffer {
        self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(v), usage })
    }

    pub fn encoder(&self) -> wgpu::CommandEncoder { self.device.create_command_encoder(&Default::default()) }
    pub fn submit(&self, e: wgpu::CommandEncoder) { self.queue.submit([e.finish()]); }
    pub fn wait(&self) { let _ = self.device.poll(wgpu::PollType::wait_indefinitely()); }

    pub fn shader(&self, name: &str, parts: &[&str]) -> wgpu::ShaderModule {
        self.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(name), source: wgpu::ShaderSource::Wgsl(parts.concat().into()) })
    }

    pub fn group(&self, layout: &wgpu::BindGroupLayout, res: &[wgpu::BindingResource<'_>]) -> wgpu::BindGroup {
        let entries: Vec<_> = res.iter().enumerate().map(|(i, r)| wgpu::BindGroupEntry { binding: i as u32, resource: r.clone() }).collect();
        self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout, entries: &entries })
    }

    /// A pipeline that draws triangles; its bind group layouts come from the shader.
    #[allow(clippy::too_many_arguments)]
    pub fn pipeline(&self, m: &wgpu::ShaderModule, vs: &str, fs: &str, buffers: &[Option<wgpu::VertexBufferLayout<'_>>], targets: &[(wgpu::TextureFormat, Option<wgpu::BlendState>)], o: PipeOpts) -> wgpu::RenderPipeline {
        let targets: Vec<_> = targets.iter().map(|&(format, blend)| Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })).collect();
        self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(fs),
            layout: None,
            vertex: wgpu::VertexState { module: m, entry_point: Some(vs), buffers, compilation_options: Default::default() },
            fragment: Some(wgpu::FragmentState { module: m, entry_point: Some(fs), targets: &targets, compilation_options: Default::default() }),
            primitive: wgpu::PrimitiveState { topology: o.topology, cull_mode: o.cull, ..Default::default() },
            depth_stencil: o.depth.map(|(write, cmp)| wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(write), depth_compare: Some(cmp),
                stencil: Default::default(),
                bias: wgpu::DepthBiasState { constant: o.bias, slope_scale: o.bias as f32 * 0.5, clamp: 0.0 },
            }),
            multisample: wgpu::MultisampleState { count: o.samples, ..Default::default() },
            multiview_mask: None,
            cache: None,
        })
    }

    /// Reads a part of a texture back and waits for it: rows without padding.
    pub fn read(&self, t: &wgpu::Texture, mip: u32, layer: u32, x: u32, y: u32, w: u32, h: u32) -> Vec<u8> {
        let bpp = t.format().block_copy_size(None).unwrap();
        let stride = (w * bpp).next_multiple_of(256);
        let buf = self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (stride * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut e = self.encoder();
        e.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: t, mip_level: mip, origin: wgpu::Origin3d { x, y, z: layer }, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: None } },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.submit(e);
        buf.map_async(wgpu::MapMode::Read, .., |_| {});
        self.wait();
        let mut out = Vec::with_capacity((w * h * bpp) as usize);
        if let Ok(data) = buf.get_mapped_range(..) {
            for row in data.chunks(stride as usize) { out.extend_from_slice(&row[..(w * bpp) as usize]); }
        }
        out.resize((w * h * bpp) as usize, 0);
        out
    }

    pub fn write(&self, t: &wgpu::Texture, layer: u32, x: u32, y: u32, w: u32, h: u32, data: &[u8]) {
        let bpp = t.format().block_copy_size(None).unwrap();
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: t, mip_level: 0, origin: wgpu::Origin3d { x, y, z: layer }, aspect: wgpu::TextureAspect::All },
            data,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * bpp), rows_per_image: None },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
    }

    /// Makes the smaller copies of a texture. `rect` limits it to what changed.
    pub fn mips(&self, e: &mut wgpu::CommandEncoder, pipe: &wgpu::RenderPipeline, t: &wgpu::Texture, rect: [u32; 4]) {
        let layout = pipe.get_bind_group_layout(0);
        let [mut x0, mut y0, mut x1, mut y1] = rect;
        for m in 1..t.mip_level_count() {
            let (w, h) = ((t.width() >> m).max(1), (t.height() >> m).max(1));
            // One more on each side: a smaller copy's pixel looks at its neighbours when the size is odd.
            (x0, y0, x1, y1) = ((x0 / 2).saturating_sub(1).min(w - 1), (y0 / 2).saturating_sub(1).min(h - 1), (x1.div_ceil(2) + 1).min(w), (y1.div_ceil(2) + 1).min(h));
            let src = t.create_view(&wgpu::TextureViewDescriptor { base_mip_level: m - 1, mip_level_count: Some(1), ..Default::default() });
            let dst = t.create_view(&wgpu::TextureViewDescriptor { base_mip_level: m, mip_level_count: Some(1), ..Default::default() });
            let g = self.group(&layout, &[wgpu::BindingResource::TextureView(&src), wgpu::BindingResource::Sampler(&self.linear)]);
            let mut p = pass(e, &[(&dst, None)], None);
            p.set_pipeline(pipe);
            p.set_bind_group(0, &g, &[]);
            p.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
            p.draw(0..3, 0..1);
        }
    }
}

#[derive(Clone, Copy)]
pub struct PipeOpts {
    pub topology: wgpu::PrimitiveTopology,
    pub cull: Option<wgpu::Face>,
    pub depth: Option<(bool, wgpu::CompareFunction)>,
    pub bias: i32,
    pub samples: u32,
}
impl Default for PipeOpts {
    fn default() -> Self { Self { topology: wgpu::PrimitiveTopology::TriangleList, cull: None, depth: None, bias: 0, samples: 1 } }
}

/// Starts drawing to the given views. A colour clears the view first, `None` keeps what is there.
pub fn pass<'a>(e: &'a mut wgpu::CommandEncoder, to: &[(&wgpu::TextureView, Option<[f64; 4]>)], depth: Option<&wgpu::TextureView>) -> wgpu::RenderPass<'a> {
    let color: Vec<_> = to.iter().map(|(view, clear)| Some(wgpu::RenderPassColorAttachment {
        view, depth_slice: None, resolve_target: None,
        ops: wgpu::Operations { load: clear.map_or(wgpu::LoadOp::Load, |[r, g, b, a]| wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a })), store: wgpu::StoreOp::Store },
    })).collect();
    e.begin_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &color,
        depth_stencil_attachment: depth.map(|view| wgpu::RenderPassDepthStencilAttachment { view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }), stencil_ops: None }),
        ..Default::default()
    })
}

pub fn view(t: &wgpu::Texture) -> wgpu::TextureView { t.create_view(&Default::default()) }
/// Only the full-size picture of a texture, for drawing to it.
pub fn top(t: &wgpu::Texture) -> wgpu::TextureView { t.create_view(&wgpu::TextureViewDescriptor { mip_level_count: Some(1), ..Default::default() }) }
