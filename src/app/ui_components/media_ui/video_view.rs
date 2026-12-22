use egui::{ColorImage, Context, Image as EguiImage, TextureHandle, TextureOptions, Ui, Vec2};

use crate::app::ui_components::media_ui::media_state::FrameBuffer;

// Funciones usadas para el encuadre de video en la UI.

pub fn video_view(
    ctx: &Context,
    ui: &mut Ui,
    frame: &Option<FrameBuffer>,
    tex_slot: &mut Option<TextureHandle>,
    name: &str,
) {
    video_view_with_size(ctx, ui, frame, tex_slot, name, 1.0);
}

pub fn video_view_small(
    ctx: &Context,
    ui: &mut Ui,
    frame: &Option<FrameBuffer>,
    tex_slot: &mut Option<TextureHandle>,
    name: &str,
) {
    video_view_with_size(ctx, ui, frame, tex_slot, name, 0.25);
}

fn video_view_with_size(
    ctx: &Context,
    ui: &mut Ui,
    frame: &Option<FrameBuffer>,
    tex_slot: &mut Option<TextureHandle>,
    name: &str,
    size_scale: f32,
) {
    if tex_slot.is_none() {
        let dummy = ColorImage::new([1, 1], egui::Color32::BLACK);

        *tex_slot = Some(ctx.load_texture(
            format!("video_frame_{}", name),
            dummy,
            TextureOptions::LINEAR,
        ));
    }

    if let Some(frame) = frame
        && let Some(tex) = tex_slot.as_mut()
    {
        let image = ColorImage::from_rgba_unmultiplied([frame.width, frame.height], &frame.data);

        tex.set(image, TextureOptions::LINEAR);
    }

    ctx.request_repaint();

    if let Some(tex) = tex_slot {
        let max_width = ui.available_width().min(640.0) * size_scale;
        let tex_size = tex.size();
        let aspect = tex_size[1] as f32 / tex_size[0] as f32;
        let new_height = max_width * aspect;

        ui.add(EguiImage::new(&*tex).fit_to_exact_size(Vec2::new(max_width, new_height)));
    } else {
        ui.label(format!("Esperando video de {name}…"));
    }
}
