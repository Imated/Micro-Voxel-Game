use bytemuck::{Pod, Zeroable};
use dear_imgui_reflect::{ImGuiReflect, ImGuiReflectExt, ImGuiValue, Inspector, ReflectSession};
use dear_imgui_rs::{ColorEditFlags, Condition, ImColor32, MouseButton, Ui, WindowFlags};
use glam::{Vec2, Vec3, Vec4, vec3};
use wgpu::{BindGroup, BindGroupLayout, ShaderStages};

use crate::{
    ecs::components::{PointLight, Transform},
    rendering::{
        bind::{ShaderResource, group, layout},
        buffer::{TypedArrayBuffer, TypedBuffer},
        context::RenderContext,
    },
};

#[repr(transparent)]
#[derive(Debug, Copy, Clone, Default, Pod, Zeroable)]
pub struct Direction3(pub Vec3);

impl ImGuiValue for Direction3 {
    fn imgui_value(inspector: &mut Inspector<'_, '_>, label: &str, value: &mut Self) -> bool {
        const RADIUS: f32 = 48.0;

        let ui = inspector.ui();
        let _id = ui.push_id(label);
        let mut changed = false;

        let origin = ui.cursor_screen_pos();
        let center = [origin[0] + RADIUS, origin[1] + RADIUS];

        ui.invisible_button("##disc", [RADIUS * 2.0, RADIUS * 2.0]);

        if ui.is_item_active() {
            let m = ui.mouse_pos();
            let mut p = Vec2::new((m[0] - center[0]) / RADIUS, (m[1] - center[1]) / RADIUS);
            if p.length() > 1.0 {
                p = p.normalize();
            }
            let y = (1.0 - p.length_squared()).max(0.0).sqrt();
            let y = if value.0.y < 0.0 { -y } else { y };
            value.0 = Vec3::new(p.x, y, p.y).normalize_or(Vec3::Y);
            changed = true;
        }
        if ui.is_item_hovered() && ui.is_mouse_clicked(MouseButton::Right) {
            value.0.y = -value.0.y;
            changed = true;
        }

        let dir = value.0.normalize_or(Vec3::Y);
        let above = dir.y >= 0.0;
        ui.with_window_draw_list(|dl| {
            let grey = ImColor32::from_rgb(110, 110, 110);
            dl.add_circle(center, RADIUS, ImColor32::from_rgba(0, 0, 0, 125))
                .filled(true)
                .build();
            dl.add_circle(center, RADIUS, grey).build();
            dl.add_circle(
                center,
                RADIUS * 0.5f32.sqrt(),
                ImColor32::from_rgba(110, 110, 110, 80),
            )
            .build();
            dl.add_line(
                [center[0] - RADIUS, center[1]],
                [center[0] + RADIUS, center[1]],
                grey,
            )
            .build();
            dl.add_line(
                [center[0], center[1] - RADIUS],
                [center[0], center[1] + RADIUS],
                grey,
            )
            .build();

            let tip = [
                dir.x.mul_add(RADIUS, center[0]),
                dir.z.mul_add(RADIUS, center[1]),
            ];
            let col = if above {
                ImColor32::from_rgb(255, 200, 80)
            } else {
                ImColor32::from_rgb(110, 85, 40)
            };
            dl.add_line(center, tip, col).thickness(2.0).build();
            dl.add_circle(tip, 4.0, col).filled(true).build();
        });

        ui.same_line();
        ui.group(|| {
            ui.text(label);
            let elevation = dir.y.clamp(-1.0, 1.0).asin().to_degrees();
            let azimuth = dir.x.atan2(dir.z).to_degrees();
            ui.text(format!("elev {elevation:6.1}°"));
            ui.text(format!("azim {azimuth:6.1}°"));
            ui.text(format!("{:.2} {:.2} {:.2}", dir.x, dir.y, dir.z));
            ui.text_disabled("RMB: flip");
        });

        changed
    }
}

#[repr(transparent)]
#[derive(Debug, Copy, Clone, Default, Pod, Zeroable)]
pub struct Color3(pub Vec3);

impl ImGuiValue for Color3 {
    fn imgui_value(inspector: &mut Inspector<'_, '_>, label: &str, value: &mut Self) -> bool {
        let mut arr = value.0.to_array();
        let changed = inspector
            .ui()
            .color_edit3_config(label, &mut arr)
            .flags(ColorEditFlags::HDR)
            .build();
        if changed {
            value.0 = Vec3::from_array(arr);
        }
        changed
    }
}

#[repr(C)]
#[derive(Debug, Copy, Clone, Default, Pod, Zeroable, ImGuiReflect)]
pub struct LightingDataUniform {
    #[imgui(name = "Sun Color")]
    pub sun_color: Color3,
    #[imgui(name = "Sun Intensity")]
    #[imgui(slider, min = 0.0, max = 16.0, format = "%.2f")]
    pub sun_intensity: f32,
    #[imgui(name = "Sky Color")]
    pub sky_color: Color3,
    #[imgui(name = "Sky Intensity")]
    #[imgui(slider, min = 0.0, max = 16.0, format = "%.2f")]
    pub sky_intensity: f32,
    #[imgui(name = "Sun Direction")]
    pub sun_direction: Direction3,
    #[imgui(skip)]
    pub _pad0: f32,
}

#[repr(C)]
#[derive(Debug, Copy, Clone, Default, Pod, Zeroable)]
pub struct LightUniform {
    pub position_radius: Vec4,
    pub color_intensity: Vec4,
}

pub struct LightingManager {
    layout: BindGroupLayout,
    bind_group: BindGroup,
    light_buffer: TypedArrayBuffer<LightUniform>,
    lighting_data: LightingDataUniform,
    lighting_data_buffer: TypedBuffer<LightingDataUniform>,
    context: RenderContext,
    dirty: bool,
}

impl LightingManager {
    pub fn new(context: RenderContext) -> Self {
        let light_buffer = TypedArrayBuffer::with_capacity_storage(context.clone(), 1 << 2);

        let lighting_data = LightingDataUniform {
            sun_color: Color3(vec3(1.0, 0.82, 0.6)),
            sun_intensity: 9.0,
            sky_color: Color3(vec3(0.45, 0.65, 1.0)),
            sky_intensity: 1.25,
            sun_direction: Direction3(vec3(0.6, 0.4, 0.3).normalize()),
            _pad0: 0.0,
        };

        let lighting_data_buffer = TypedBuffer::new_uniform(context.clone(), lighting_data);

        let bind_group_layout = layout(
            &context,
            "Lighting",
            ShaderStages::COMPUTE,
            [
                light_buffer.binding_type(),
                lighting_data_buffer.binding_type(),
            ],
        );

        let bind_group = group(
            &context,
            "Lighting",
            &bind_group_layout,
            [light_buffer.binding(), lighting_data_buffer.binding()],
        );

        Self {
            layout: bind_group_layout,
            lighting_data,
            lighting_data_buffer,
            bind_group,
            light_buffer,
            context,
            dirty: true,
        }
    }

    pub fn build(&mut self, ui: &Ui, session: &ReflectSession) {
        ui.window("Debug")
            .position([8.0, 8.0], Condition::Once)
            .flags(
                WindowFlags::NO_TITLE_BAR
                    | WindowFlags::NO_RESIZE
                    | WindowFlags::NO_COLLAPSE
                    | WindowFlags::ALWAYS_AUTO_RESIZE,
            )
            .build(|| {
                let mut inspector = ui.inspector(session);
                if inspector.input("Lighting: ", &mut self.lighting_data) {
                    self.lighting_data_buffer.update(self.lighting_data);
                }
            });
    }

    pub fn update_light_sources(&mut self, entity_world: &hecs::World) {
        if !self.dirty {
            return;
        }
        self.dirty = false;

        let mut lights: Vec<LightUniform> = entity_world
            .query::<(&Transform, &PointLight)>()
            .iter()
            .map(|(transform, light)| LightUniform {
                position_radius: transform.position.extend(light.radius),
                color_intensity: light.color.extend(light.intensity),
            })
            .collect();

        let cap = self.light_buffer.capacity().max(lights.len());
        lights.resize(cap, LightUniform::default());

        if self.light_buffer.update(&lights) {
            self.bind_group = group(
                &self.context,
                "Lighting",
                &self.layout,
                [
                    self.light_buffer.binding(),
                    self.lighting_data_buffer.binding(),
                ],
            );
        }
    }
}

impl ShaderResource for LightingManager {
    fn layout(&self) -> &BindGroupLayout {
        &self.layout
    }

    fn bind_group(&self) -> &BindGroup {
        &self.bind_group
    }
}
