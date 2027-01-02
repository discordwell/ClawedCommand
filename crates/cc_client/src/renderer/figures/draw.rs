//! Puts the bent figures on the screen: all corners in one buffer, one draw
//! call for as many figures in a row as share a sheet. They sort by depth with
//! the sprites, like the engine's own (`bevy_sprite_render::render`).

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use bevy::asset::{embedded_asset, load_embedded_asset};
use bevy::core_pipeline::core_2d::{CORE_2D_DEPTH_FORMAT, Transparent2d};
use bevy::ecs::query::ROQueryItem;
use bevy::ecs::system::SystemParamItem;
use bevy::ecs::system::lifetimeless::{Read, SRes};
use bevy::image::BevyDefault;
use bevy::math::FloatOrd;
use bevy::mesh::VertexBufferLayout;
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_phase::{
    AddRenderCommand, DrawFunctions, PhaseItem, PhaseItemExtraIndex, RenderCommand,
    RenderCommandResult, SetItemPipeline, TrackedRenderPass, ViewSortedRenderPhases,
};
use bevy::render::render_resource::binding_types::{sampler, texture_2d, uniform_buffer};
use bevy::render::render_resource::{
    BindGroup, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, BlendState,
    BufferUsages, ColorTargetState, ColorWrites, CompareFunction, DepthBiasState,
    DepthStencilState, FragmentState, IndexFormat, MultisampleState, PipelineCache, RawBufferVec,
    RenderPipelineDescriptor, SamplerBindingType, ShaderStages, SpecializedRenderPipeline,
    SpecializedRenderPipelines, StencilState, TextureFormat, TextureSampleType, VertexAttribute,
    VertexFormat, VertexState, VertexStepMode,
};
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::texture::GpuImage;
use bevy::render::view::{
    ExtractedView, RetainedViewEntity, ViewTarget, ViewUniform, ViewUniformOffset, ViewUniforms,
};
use bevy::render::{ExtractSchedule, MainWorld, Render, RenderApp, RenderStartup, RenderSystems};

use cc_puppet::puppet::Puppet;

/// Place (3), pixel on the sheet (2), colour as four bytes, shape: see `figure.wgsl`.
pub type Corner = [u32; 7];

pub fn corner(place: Vec3, uv: Vec2, color: [u8; 4], shape: f32) -> Corner {
    [
        place.x.to_bits(),
        place.y.to_bits(),
        place.z.to_bits(),
        uv.x.to_bits(),
        uv.y.to_bits(),
        u32::from_le_bytes(color),
        shape.to_bits(),
    ]
}

/// One figure, or the outline of one.
pub struct Piece {
    pub depth: f32,
    pub sheet: AssetId<Image>,
    pub shape: Shape,
    /// Its first corner.
    pub first: u32,
}

#[derive(Clone, Copy)]
pub enum Shape {
    /// Its number: it knows its triangles.
    Puppet(usize),
    /// Four corners, clockwise.
    Quad,
}

/// Every figure of one picture, made in the game's world and handed over.
#[derive(Resource, Default)]
pub struct Troupe {
    pub puppets: Arc<Vec<Puppet>>,
    pub corners: Vec<Corner>,
    pub pieces: Vec<Piece>,
}

pub struct FigureDrawPlugin;

impl Plugin for FigureDrawPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "figure.wgsl");
        app.init_resource::<Troupe>();
        let Some(render) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        // Phase items want an entity; none of these is one.
        let nobody = render.world_mut().spawn_empty().id();
        render
            .insert_resource(Nobody(nobody))
            .init_resource::<Troupe>()
            .init_resource::<Ready>()
            .init_resource::<SpecializedRenderPipelines<FigurePipeline>>()
            .add_render_command::<Transparent2d, DrawFigures>()
            .add_systems(RenderStartup, make_pipeline)
            .add_systems(ExtractSchedule, take_over)
            .add_systems(
                Render,
                (
                    queue.in_set(RenderSystems::Queue),
                    prepare.in_set(RenderSystems::PrepareBindGroups),
                ),
            );
    }
}

#[derive(Resource)]
struct Nobody(Entity);

fn take_over(mut main: ResMut<MainWorld>, mut here: ResMut<Troupe>) {
    let mut there = main.resource_mut::<Troupe>();
    here.puppets = there.puppets.clone();
    std::mem::swap(&mut here.corners, &mut there.corners);
    std::mem::swap(&mut here.pieces, &mut there.pieces);
}

#[derive(Resource)]
struct FigurePipeline {
    view: BindGroupLayoutDescriptor,
    sheet: BindGroupLayoutDescriptor,
    shader: Handle<Shader>,
}

fn make_pipeline(mut commands: Commands, server: Res<AssetServer>) {
    commands.insert_resource(FigurePipeline {
        view: BindGroupLayoutDescriptor::new(
            "figure_view",
            &BindGroupLayoutEntries::single(ShaderStages::VERTEX, uniform_buffer::<ViewUniform>(true)),
        ),
        sheet: BindGroupLayoutDescriptor::new(
            "figure_sheet",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (
                    texture_2d(TextureSampleType::Float { filterable: true }),
                    sampler(SamplerBindingType::Filtering),
                ),
            ),
        ),
        shader: load_embedded_asset!(server.as_ref(), "figure.wgsl"),
    });
}

impl SpecializedRenderPipeline for FigurePipeline {
    /// Samples per pixel, and whether the view is in high dynamic range.
    type Key = (u32, bool);

    fn specialize(&self, (samples, hdr): Self::Key) -> RenderPipelineDescriptor {
        let formats = [
            VertexFormat::Float32x3,
            VertexFormat::Float32x2,
            VertexFormat::Unorm8x4,
            VertexFormat::Float32,
        ];
        let mut offset = 0;
        let attributes = (0u32..)
            .zip(formats)
            .map(|(shader_location, format)| {
                let here = offset;
                offset += format.size();
                VertexAttribute { format, offset: here, shader_location }
            })
            .collect();
        RenderPipelineDescriptor {
            label: Some("figures".into()),
            layout: vec![self.view.clone(), self.sheet.clone()],
            vertex: VertexState {
                shader: self.shader.clone(),
                buffers: vec![VertexBufferLayout {
                    array_stride: size_of::<Corner>() as u64,
                    step_mode: VertexStepMode::Vertex,
                    attributes,
                }],
                ..default()
            },
            fragment: Some(FragmentState {
                shader: self.shader.clone(),
                targets: vec![Some(ColorTargetState {
                    format: if hdr { ViewTarget::TEXTURE_FORMAT_HDR } else { TextureFormat::bevy_default() },
                    blend: Some(BlendState::ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
                ..default()
            }),
            depth_stencil: Some(DepthStencilState {
                format: CORE_2D_DEPTH_FORMAT,
                depth_write_enabled: false,
                depth_compare: CompareFunction::GreaterEqual,
                stencil: StencilState::default(),
                bias: DepthBiasState::default(),
            }),
            multisample: MultisampleState { count: samples, ..default() },
            ..default()
        }
    }
}

fn queue(
    troupe: Res<Troupe>,
    nobody: Res<Nobody>,
    draws: Res<DrawFunctions<Transparent2d>>,
    pipeline: Res<FigurePipeline>,
    cache: Res<PipelineCache>,
    mut pipelines: ResMut<SpecializedRenderPipelines<FigurePipeline>>,
    mut phases: ResMut<ViewSortedRenderPhases<Transparent2d>>,
    views: Query<(&ExtractedView, &Msaa)>,
) {
    let draw_function = draws.read().id::<DrawFigures>();
    for (view, msaa) in &views {
        let Some(phase) = phases.get_mut(&view.retained_view_entity) else {
            continue;
        };
        let pipeline = pipelines.specialize(&cache, &pipeline, (msaa.samples(), view.hdr));
        phase.items.reserve(troupe.pieces.len());
        for (i, piece) in troupe.pieces.iter().enumerate() {
            phase.add(Transparent2d {
                sort_key: FloatOrd(piece.depth),
                entity: (nobody.0, nobody.0.into()),
                pipeline,
                draw_function,
                batch_range: 0..0,
                extracted_index: i,
                extra_index: PhaseItemExtraIndex::None,
                indexed: true,
            });
        }
    }
}

/// What goes to the graphics card.
#[derive(Resource)]
struct Ready {
    corners: RawBufferVec<Corner>,
    indices: RawBufferVec<u32>,
    view: Option<BindGroup>,
    sheets: HashMap<AssetId<Image>, (bevy::render::render_resource::TextureViewId, BindGroup)>,
    /// By the view and the first piece of a run.
    runs: HashMap<(RetainedViewEntity, usize), (AssetId<Image>, Range<u32>)>,
}

impl Default for Ready {
    fn default() -> Self {
        Self {
            corners: RawBufferVec::new(BufferUsages::VERTEX),
            indices: RawBufferVec::new(BufferUsages::INDEX),
            view: None,
            sheets: HashMap::new(),
            runs: HashMap::new(),
        }
    }
}

fn prepare(
    mut troupe: ResMut<Troupe>,
    nobody: Res<Nobody>,
    pipeline: Res<FigurePipeline>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    images: Res<RenderAssets<GpuImage>>,
    views: Res<ViewUniforms>,
    mut phases: ResMut<ViewSortedRenderPhases<Transparent2d>>,
    mut ready: ResMut<Ready>,
) {
    let ready = &mut *ready;
    ready.runs.clear();
    ready.indices.clear();
    if troupe.pieces.is_empty() {
        return;
    }
    let Some(binding) = views.uniforms.binding() else {
        return;
    };
    ready.view = Some(device.create_bind_group(
        "figure_view",
        &cache.get_bind_group_layout(&pipeline.view),
        &BindGroupEntries::single(binding),
    ));
    for (view, phase) in phases.iter_mut() {
        let mut run: Option<(usize, AssetId<Image>)> = None;
        for at in 0..phase.items.len() {
            let item = &phase.items[at];
            let index = item.extracted_index;
            let piece = troupe.pieces.get(index).filter(|_| item.entity() == nobody.0);
            let Some(piece) = piece else {
                run = None;
                continue;
            };
            let Some(image) = images.get(piece.sheet) else {
                run = None;
                continue;
            };
            let known = ready.sheets.get(&piece.sheet).is_some_and(|(id, _)| *id == image.texture_view.id());
            if !known {
                let group = device.create_bind_group(
                    "figure_sheet",
                    &cache.get_bind_group_layout(&pipeline.sheet),
                    &BindGroupEntries::sequential((&image.texture_view, &image.sampler)),
                );
                ready.sheets.insert(piece.sheet, (image.texture_view.id(), group));
            }
            let from = ready.indices.len() as u32;
            let triangles: &[[u16; 3]] = match piece.shape {
                Shape::Puppet(number) => &troupe.puppets[number].triangles,
                Shape::Quad => &[[0, 1, 2], [0, 2, 3]],
            };
            ready.indices.values_mut().extend(triangles.iter().flatten().map(|&c| piece.first + u32::from(c)));
            let to = ready.indices.len() as u32;
            // The first piece of a run draws it all; the others have nothing left to do.
            let first = match run {
                Some((first, sheet)) if sheet == piece.sheet => first,
                _ => {
                    run = Some((at, piece.sheet));
                    ready.runs.insert((*view, index), (piece.sheet, from..from));
                    at
                }
            };
            let first_index = phase.items[first].extracted_index;
            if let Some((_, range)) = ready.runs.get_mut(&(*view, first_index)) {
                range.end = to;
            }
            phase.items[first].batch_range_mut().end += 1;
        }
    }
    std::mem::swap(ready.corners.values_mut(), &mut troupe.corners);
    ready.corners.write_buffer(&device, &queue);
    ready.indices.write_buffer(&device, &queue);
}

type DrawFigures = (SetItemPipeline, DrawRun);

struct DrawRun;

impl RenderCommand<Transparent2d> for DrawRun {
    type Param = SRes<Ready>;
    type ViewQuery = (Read<ExtractedView>, Read<ViewUniformOffset>);
    type ItemQuery = ();

    fn render<'w>(
        item: &Transparent2d,
        (view, offset): ROQueryItem<'w, '_, Self::ViewQuery>,
        _: Option<()>,
        ready: SystemParamItem<'w, '_, Self::Param>,
        pass: &mut TrackedRenderPass<'w>,
    ) -> RenderCommandResult {
        let ready = ready.into_inner();
        let run = ready.runs.get(&(view.retained_view_entity, item.extracted_index));
        let (Some((sheet, range)), Some(view)) = (run, &ready.view) else {
            return RenderCommandResult::Skip;
        };
        let (Some((_, group)), Some(corners), Some(indices)) =
            (ready.sheets.get(sheet), ready.corners.buffer(), ready.indices.buffer())
        else {
            return RenderCommandResult::Skip;
        };
        pass.set_bind_group(0, view, &[offset.offset]);
        pass.set_bind_group(1, group, &[]);
        pass.set_vertex_buffer(0, corners.slice(..));
        pass.set_index_buffer(indices.slice(..), IndexFormat::Uint32);
        pass.draw_indexed(range.clone(), 0, 0..1);
        RenderCommandResult::Success
    }
}
