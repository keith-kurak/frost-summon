//! Frost Summon's render hooks: one HDR post pass, the haze and the mirror
//! (shaders/mirror.wgsl). It reads the simulation's `Mirror` resource and
//! never changes the world.
use exact_game_render::hooks::{Pipelines, PostInputs};
use exact_game_render::{FrameView, HookGpu, Hooks, Needs, RenderError, RenderWorld};
use exact_gpu::wgpu;
use frost_summon_logic::Mirror;

/// The reflected shader registry of render/shaders.
pub mod shaders {
    include!(concat!(env!("OUT_DIR"), "/shaders.rs"));
}

struct Pass {
    device: wgpu::Device,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
}

/// The game's passes: the mirror over the finished frame.
#[derive(Default)]
pub struct Passes {
    pass: Pipelines<Pass>,
}

impl Hooks for Passes {
    fn prepare(
        &mut self,
        gpu: &HookGpu<'_>,
        view: &FrameView<'_>,
        world: &RenderWorld<'_>,
    ) -> Result<(), RenderError> {
        if exact_gpu::shaders::shader_source(shaders::mirror::NAME).is_some() {
            let format = view.color_format;
            self.pass
                .update(gpu.device, view.time.shader_generation, || {
                    let module = gpu.device.create_shader_module(shaders::mirror::module());
                    let layout = gpu
                        .device
                        .create_bind_group_layout(&shaders::mirror::GROUP_0);
                    let pipeline_layout =
                        gpu.device
                            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                                label: Some("mirror"),
                                bind_group_layouts: &[Some(&layout)],
                                immediate_size: 0,
                            });
                    let pipeline =
                        gpu.device
                            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                                label: Some("mirror"),
                                layout: Some(&pipeline_layout),
                                vertex: wgpu::VertexState {
                                    module: &module,
                                    entry_point: Some(shaders::mirror::entry::MIRROR_VS),
                                    buffers: &[],
                                    compilation_options: Default::default(),
                                },
                                fragment: Some(wgpu::FragmentState {
                                    module: &module,
                                    entry_point: Some(shaders::mirror::entry::MIRROR_FS),
                                    targets: &[Some(format.into())],
                                    compilation_options: Default::default(),
                                }),
                                primitive: Default::default(),
                                depth_stencil: None,
                                multisample: Default::default(),
                                multiview_mask: None,
                                cache: gpu.pipeline_cache(),
                            });
                    let uniform = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("mirror"),
                        size: 48,
                        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    });
                    Pass {
                        device: gpu.device.clone(),
                        pipeline,
                        layout,
                        uniform,
                    }
                });
        }
        if let Some(pass) = self.pass.get() {
            let m = world.resource::<Mirror>().map(|m| *m).unwrap_or_default();
            let words = [
                m.amount,
                m.frost,
                m.spread,
                m.flash,
                view.pixels.0 as f32,
                view.pixels.1 as f32,
                m.time,
                0.,
                m.haze,
                m.haze_at[0],
                m.haze_at[1],
                m.haze_depth,
            ]
            .map(f32::to_le_bytes)
            .concat();
            gpu.queue.write_buffer(&pass.uniform, 0, &words);
        }
        Ok(())
    }
    fn needs(&self) -> Needs {
        match (self.pass.get().is_some(), self.pass.pending()) {
            (true, true) => Needs::HDR_POST | Needs::FINAL_DEPTH | Needs::PENDING,
            (true, false) => Needs::HDR_POST | Needs::FINAL_DEPTH,
            (false, _) => Needs::PENDING,
        }
    }
    fn pending_reason(&self) -> &str {
        "mirror pipeline validating"
    }
    fn error(&self) -> Option<&str> {
        self.pass.error()
    }
    fn post(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        inputs: &PostInputs<'_>,
        view: &FrameView<'_>,
    ) -> Result<(), RenderError> {
        let Some(pass) = self.pass.get() else {
            return Ok(());
        };
        let group = pass.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("mirror"),
            layout: &pass.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: pass.uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(inputs.input),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(inputs.depth.unwrap_or(inputs.input)),
                },
            ],
        });
        let mut draw = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("mirror"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: inputs.output,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        draw.set_viewport(0., 0., view.pixels.0 as f32, view.pixels.1 as f32, 0., 1.);
        draw.set_pipeline(&pass.pipeline);
        draw.set_bind_group(0, &group, &[]);
        draw.draw(0..3, 0..1);
        Ok(())
    }
}
