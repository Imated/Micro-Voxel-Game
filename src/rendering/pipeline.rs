use anyhow::anyhow;
use notify::{Config, EventKindMask, RecommendedWatcher, RecursiveMode};
use notify_debouncer_full::{
    DebounceEventResult, Debouncer, NoCache, RecommendedCache, new_debouncer_opt,
};
use std::{
    borrow::Cow,
    path::Path,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};
use tracing::{error, info};
use wesl::{
    Compiler,
    resolver::{FileResolver, Router},
    syntax::{ModulePath, PathOrigin},
};
use wgpu::{
    BindGroupLayout, BlendState, ColorTargetState, ColorWrites, ComputePipeline,
    ComputePipelineDescriptor, ErrorFilter, FragmentState, MultisampleState,
    PipelineCompilationOptions, PipelineLayout, PipelineLayoutDescriptor, PrimitiveState,
    RenderPipeline, RenderPipelineDescriptor, ShaderModule, ShaderModuleDescriptor, ShaderSource,
    TextureFormat, VertexState,
};

use crate::rendering::context::RenderContext;

pub trait Pipeline: Sized {
    type Config: Copy + Send + 'static;
    // Create default pipeline that MY game uses
    fn create(
        context: &RenderContext,
        layout: &PipelineLayout,
        path: &str,
        config: Self::Config,
    ) -> anyhow::Result<Self>;
}

impl Pipeline for ComputePipeline {
    type Config = ();
    fn create(
        context: &RenderContext,
        layout: &PipelineLayout,
        path: &str,
        _config: Self::Config,
    ) -> anyhow::Result<Self> {
        info!("Creating compute pipeline for {path:?}...");

        Ok(context
            .device
            .create_compute_pipeline(&ComputePipelineDescriptor {
                label: Some(path),
                layout: Some(layout),
                module: &make_wesl_shader(context, path)?,
                entry_point: None,
                compilation_options: PipelineCompilationOptions::default(),
                cache: None,
            }))
    }
}

impl Pipeline for RenderPipeline {
    type Config = TextureFormat;
    fn create(
        context: &RenderContext,
        layout: &PipelineLayout,
        path: &str,
        format: Self::Config,
    ) -> anyhow::Result<Self> {
        info!("Creating render pipeline for {path:?}...");

        let shader = make_wesl_shader(context, path)?;

        Ok(context
            .device
            .create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(path),
                layout: Some(layout),
                vertex: VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                fragment: Some(FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    compilation_options: PipelineCompilationOptions::default(),
                    targets: &[Some(ColorTargetState {
                        format,
                        blend: Some(BlendState::REPLACE),
                        write_mask: ColorWrites::ALL,
                    })],
                }),
                primitive: PrimitiveState::default(),
                depth_stencil: None,
                multisample: MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            }))
    }
}

pub struct HotReloadPipeline<P> {
    inner: Arc<Mutex<P>>,
    _debouncer: Debouncer<RecommendedWatcher, NoCache>,
}

impl<P: Pipeline + Send + Sync + 'static> HotReloadPipeline<P> {
    pub fn new<T: Into<String>>(
        context: &RenderContext,
        path: T,
        layouts: &[&BindGroupLayout],
        pipeline_config: P::Config,
    ) -> anyhow::Result<Self> {
        let path = path.into();
        let option_layouts: Vec<Option<&BindGroupLayout>> =
            layouts.iter().copied().map(Some).collect();
        let layout = context
            .device
            .create_pipeline_layout(&PipelineLayoutDescriptor {
                label: Some(&path),
                bind_group_layouts: &option_layouts,
                immediate_size: 0,
            });

        let inner_pipeline = Arc::new(Mutex::new(P::create(
            context,
            &layout,
            &path,
            pipeline_config,
        )?));

        let pipeline_handle = inner_pipeline.clone();
        let context_handle = context.clone();
        let path_handle = path.clone();
        let config = notify_debouncer_full::Config::default()
            .with_notify_config(Config::default().with_event_kinds(EventKindMask::MODIFY_DATA))
            .with_tick_rate(Duration::from_millis(500));
        let mut debouncer = new_debouncer_opt(
            config,
            move |res: DebounceEventResult| {
                if let Ok(events) = res {
                    if !events.is_empty() {
                        info!("File modified! Reloading...");
                        match P::create(&context_handle, &layout, &path_handle, pipeline_config) {
                            Ok(pipeline) => {
                                if let Ok(mut guard) = pipeline_handle.lock() {
                                    *guard = pipeline;
                                } else {
                                    error!("Pipeline mutex poisoned!!");
                                }
                            }
                            Err(err) => error!("{err:#}"),
                        }
                    }
                } else {
                    error!("Failed to notify pipeline for hot reload!");
                }
            },
            RecommendedCache::new(),
        )?;

        debouncer.watch(
            Path::new(&format!("res/{path}.wesl")),
            RecursiveMode::NonRecursive,
        )?;

        info!("Watching {path:?} for hot reloading...");

        Ok(Self {
            inner: inner_pipeline,
            _debouncer: debouncer,
        })
    }

    pub fn acquire(&self) -> anyhow::Result<MutexGuard<'_, P>> {
        self.inner
            .lock()
            .map_err(|_| anyhow::anyhow!("Mutex was poisoned! :despair:"))
    }
}

fn make_wesl_shader(context: &RenderContext, path: &str) -> anyhow::Result<ShaderModule> {
    let mut router = Router::new();
    router.mount_resolver(
        ModulePath::new(PathOrigin::Package("lygia".into()), vec![]),
        FileResolver::new("vendor/lygia"),
    );
    router.mount_fallback_resolver(FileResolver::new("res"));

    let mut compiler = Compiler::default().with_resolver(router);
    // lygia doesn't annotate declarations with `public`, and package imports require it.
    compiler.options.visibility = false;
    let name = path.trim_end_matches(".wesl").trim_end_matches(".wgsl");
    let main = ModulePath::new(PathOrigin::Absolute, vec![name.to_string()]);
    let src = compiler.compile_module(&main)?.to_string();

    let guard = context.device.push_error_scope(ErrorFilter::Validation);
    let shader = context.device.create_shader_module(ShaderModuleDescriptor {
        label: None,
        source: ShaderSource::Wgsl(Cow::Owned(src)),
    });

    let err = pollster::block_on(guard.pop());
    if let Some(err) = err {
        return Err(anyhow!("{path:?} failed to compile: {err}"));
    }

    info!("Compiled {path:?} shader!");
    Ok(shader)
}
