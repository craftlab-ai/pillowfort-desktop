use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use image::{DynamicImage, ImageFormat, RgbaImage};
use pf_core::{CanvasPin, CoreError, CoreResult, StrokeShape};
use std::io::Cursor;
use tiny_skia::{
    Color, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Rect, Stroke, Transform,
};

/// Combina o frame PNG capturado do jogo com todos os traços vetoriais e pins numerados
/// em uma única imagem PNG base64 de alto contraste para envio ao modelo multimodal.
pub fn composite_annotations(
    frame_png_base64: &str,
    strokes: &[StrokeShape],
    pins: &[CanvasPin],
) -> CoreResult<String> {
    let raw_b64 = strip_data_url_prefix(frame_png_base64);
    let bytes = STANDARD
        .decode(raw_b64)
        .map_err(|e| CoreError::Canvas(format!("invalid base64 frame: {}", e)))?;

    let img = image::load_from_memory(&bytes)
        .map_err(|e| CoreError::Canvas(format!("failed to decode frame image: {}", e)))?
        .to_rgba8();

    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return Err(CoreError::Canvas("empty frame dimensions".into()));
    }

    let mut pixmap = Pixmap::new(w, h)
        .ok_or_else(|| CoreError::Canvas("failed to allocate pixmap".into()))?;

    // Copia pixels RGBA convertendo para premultiplied alpha exigido pelo tiny-skia
    let dst = pixmap.data_mut();
    let src = img.as_raw();
    for i in (0..src.len()).step_by(4) {
        let a = src[i + 3] as u32;
        dst[i] = ((src[i] as u32 * a + 127) / 255) as u8;
        dst[i + 1] = ((src[i + 1] as u32 * a + 127) / 255) as u8;
        dst[i + 2] = ((src[i + 2] as u32 * a + 127) / 255) as u8;
        dst[i + 3] = a as u8;
    }

    let wf = w as f32;
    let hf = h as f32;

    for shape in strokes {
        draw_shape(&mut pixmap, shape, wf, hf);
    }

    for pin in pins {
        draw_pin(&mut pixmap, pin, wf, hf);
    }

    // Desfaz premultiplied alpha para gerar PNG padrão
    let mut out_rgba = vec![0u8; (w * h * 4) as usize];
    let pdata = pixmap.data();
    for i in (0..pdata.len()).step_by(4) {
        let a = pdata[i + 3] as u32;
        if let Some(r) = (pdata[i] as u32 * 255).checked_div(a) {
            out_rgba[i] = r.min(255) as u8;
            out_rgba[i + 1] = ((pdata[i + 1] as u32 * 255).checked_div(a).unwrap_or(0)).min(255) as u8;
            out_rgba[i + 2] = ((pdata[i + 2] as u32 * 255).checked_div(a).unwrap_or(0)).min(255) as u8;
            out_rgba[i + 3] = a as u8;
        } else {
            out_rgba[i..i + 4].copy_from_slice(&[0, 0, 0, 0]);
        }
    }

    let rgba_img = RgbaImage::from_raw(w, h, out_rgba)
        .ok_or_else(|| CoreError::Canvas("failed to build output rgba".into()))?;
    let mut out_buf = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(rgba_img)
        .write_to(&mut out_buf, ImageFormat::Png)
        .map_err(|e| CoreError::Canvas(format!("failed to encode png: {}", e)))?;

    Ok(STANDARD.encode(out_buf.into_inner()))
}

fn draw_shape(pixmap: &mut Pixmap, shape: &StrokeShape, w: f32, h: f32) {
    match shape {
        StrokeShape::Freehand {
            points,
            color,
            width,
        } => {
            if points.len() < 2 {
                return;
            }
            let mut pb = PathBuilder::new();
            pb.move_to(points[0].x * w, points[0].y * h);
            for pt in &points[1..] {
                pb.line_to(pt.x * w, pt.y * h);
            }
            if let Some(path) = pb.finish() {
                stroke_path(pixmap, &path, color, (*width).max(2.0));
            }
        }
        StrokeShape::Circle {
            center,
            radius_x,
            radius_y,
            color,
            width,
        } => {
            let cx = center.x * w;
            let cy = center.y * h;
            let rx = (radius_x * w).abs().max(4.0);
            let ry = (radius_y * h).abs().max(4.0);
            if let Some(rect) = Rect::from_ltrb(cx - rx, cy - ry, cx + rx, cy + ry) {
                if let Some(path) = PathBuilder::from_oval(rect) {
                    stroke_path(pixmap, &path, color, (*width).max(2.0));
                }
            }
        }
        StrokeShape::Rect {
            origin,
            width,
            height,
            color,
            width_px,
        } => {
            let x = origin.x * w;
            let y = origin.y * h;
            let rw = (width * w).abs().max(4.0);
            let rh = (height * h).abs().max(4.0);
            if let Some(rect) = Rect::from_xywh(x, y, rw, rh) {
                let path = PathBuilder::from_rect(rect);
                stroke_path(pixmap, &path, color, (*width_px).max(2.0));
            }
        }
        StrokeShape::Arrow {
            from,
            to,
            color,
            width,
        } => {
            let x1 = from.x * w;
            let y1 = from.y * h;
            let x2 = to.x * w;
            let y2 = to.y * h;
            let mut pb = PathBuilder::new();
            pb.move_to(x1, y1);
            pb.line_to(x2, y2);

            let angle = (y2 - y1).atan2(x2 - x1);
            let head_len = 18.0_f32;
            let spread = 0.45_f32;
            pb.move_to(x2, y2);
            pb.line_to(
                x2 - head_len * (angle - spread).cos(),
                y2 - head_len * (angle - spread).sin(),
            );
            pb.move_to(x2, y2);
            pb.line_to(
                x2 - head_len * (angle + spread).cos(),
                y2 - head_len * (angle + spread).sin(),
            );

            if let Some(path) = pb.finish() {
                stroke_path(pixmap, &path, color, (*width).max(3.0));
            }
        }
    }
}

fn draw_pin(pixmap: &mut Pixmap, pin: &CanvasPin, w: f32, h: f32) {
    let cx = (pin.position.x * w).clamp(16.0, w - 16.0);
    let cy = (pin.position.y * h).clamp(16.0, h - 16.0);
    let r = 15.0;

    // Aro branco externo para alto contraste
    if let Some(outer) = PathBuilder::from_circle(cx, cy, r + 3.0) {
        let mut white = Paint::default();
        white.set_color(Color::WHITE);
        white.anti_alias = true;
        pixmap.fill_path(&outer, &white, tiny_skia::FillRule::Winding, Transform::identity(), None);
    }

    // Círculo magenta/coral do pin
    if let Some(inner) = PathBuilder::from_circle(cx, cy, r) {
        let mut fill = Paint::default();
        fill.set_color_rgba8(244, 63, 94, 255);
        fill.anti_alias = true;
        pixmap.fill_path(&inner, &fill, tiny_skia::FillRule::Winding, Transform::identity(), None);
    }

    // Mira central para indicar a coordenada exata
    if let Some(dot) = PathBuilder::from_circle(cx, cy, 4.0) {
        let mut white = Paint::default();
        white.set_color(Color::WHITE);
        white.anti_alias = true;
        pixmap.fill_path(&dot, &white, tiny_skia::FillRule::Winding, Transform::identity(), None);
    }
}

fn stroke_path(pixmap: &mut Pixmap, path: &tiny_skia::Path, hex_color: &str, width: f32) {
    let mut paint = Paint::default();
    paint.set_color(parse_hex_color(hex_color));
    paint.anti_alias = true;

    let stroke = Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    };

    pixmap.stroke_path(path, &paint, &stroke, Transform::identity(), None);
}

fn parse_hex_color(hex: &str) -> Color {
    let h = hex.trim_start_matches('#');
    if h.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&h[0..2], 16),
            u8::from_str_radix(&h[2..4], 16),
            u8::from_str_radix(&h[4..6], 16),
        ) {
            return Color::from_rgba8(r, g, b, 255);
        }
    }
    Color::from_rgba8(255, 64, 129, 255)
}

pub fn strip_data_url_prefix(input: &str) -> &str {
    match input.find("base64,") {
        Some(idx) => &input[idx + 7..],
        None => input,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pf_core::NormPoint;

    #[test]
    fn composites_strokes_and_pins_onto_png() {
        let img = RgbaImage::from_pixel(128, 128, image::Rgba([20, 24, 38, 255]));
        let mut buf = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(img)
            .write_to(&mut buf, ImageFormat::Png)
            .unwrap();
        let b64 = STANDARD.encode(buf.into_inner());

        let out = composite_annotations(
            &b64,
            &[StrokeShape::Circle {
                center: NormPoint { x: 0.5, y: 0.5 },
                radius_x: 0.2,
                radius_y: 0.2,
                color: "#22d3ee".into(),
                width: 4.0,
            }],
            &[CanvasPin {
                number: 1,
                position: NormPoint { x: 0.3, y: 0.3 },
                comment: "Fix floor collision".into(),
            }],
        )
        .unwrap();

        assert!(!out.is_empty());
        assert_ne!(out, b64);
    }
}
