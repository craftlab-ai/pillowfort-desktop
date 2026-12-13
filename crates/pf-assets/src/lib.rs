use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use pf_core::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;
use std::io::Cursor;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SpriteKind {
    Character,
    Enemy,
    Coin,
    Tile,
    Projectile,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpriteSpec {
    pub kind: SpriteKind,
    pub seed: u64,
    #[serde(default = "default_sprite_size")]
    pub output_size: u32,
    #[serde(default = "default_primary_hex")]
    pub primary_hex: String,
    #[serde(default = "default_accent_hex")]
    pub accent_hex: String,
}

fn default_sprite_size() -> u32 {
    64
}
fn default_primary_hex() -> String {
    "#38bdf8".into()
}
fn default_accent_hex() -> String {
    "#f472b6".into()
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SfxPreset {
    Jump,
    Coin,
    Explosion,
    Laser,
    Powerup,
    Hit,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratedAsset {
    pub filename: String,
    pub mime_type: String,
    pub data_uri: String,
    #[serde(skip_serializing)]
    pub bytes: Vec<u8>,
}

/// Gera um sprite pixel-art determinístico (simétrico) e o escala com nearest-neighbor.
pub fn generate_pixel_sprite(spec: &SpriteSpec) -> CoreResult<GeneratedAsset> {
    let size = spec.output_size.clamp(16, 512);
    let primary = parse_hex_rgba(&spec.primary_hex).unwrap_or(Rgba([56, 189, 248, 255]));
    let accent = parse_hex_rgba(&spec.accent_hex).unwrap_or(Rgba([244, 114, 182, 255]));
    let outline = Rgba([15, 23, 42, 255]);
    let highlight = Rgba([
        primary[0].saturating_add(45),
        primary[1].saturating_add(45),
        primary[2].saturating_add(45),
        255,
    ]);

    let grid = 12u32;
    let mut base = RgbaImage::from_pixel(grid, grid, Rgba([0, 0, 0, 0]));
    let mut rng = SplitMix64::new(spec.seed ^ (spec.kind as u64).wrapping_mul(0x9E3779B97F4A7C15));

    match spec.kind {
        SpriteKind::Tile => {
            for y in 0..grid {
                for x in 0..grid {
                    let border = x == 0 || y == 0 || x == grid - 1 || y == grid - 1;
                    let color = if border {
                        outline
                    } else if (x + y).is_multiple_of(3) && rng.next_u32().is_multiple_of(3) {
                        accent
                    } else if rng.next_u32().is_multiple_of(5) {
                        highlight
                    } else {
                        primary
                    };
                    base.put_pixel(x, y, color);
                }
            }
        }
        SpriteKind::Coin => {
            let cx = (grid as f32 - 1.0) / 2.0;
            let cy = (grid as f32 - 1.0) / 2.0;
            for y in 0..grid {
                for x in 0..grid {
                    let dx = x as f32 - cx;
                    let dy = y as f32 - cy;
                    let dist = (dx * dx + dy * dy).sqrt();
                    if dist <= 4.7 {
                        let px = if dist >= 3.8 {
                            outline
                        } else if dx.abs() < 1.2 && dy.abs() < 2.2 {
                            accent
                        } else if dx < 0.0 && dy < 0.0 {
                            highlight
                        } else {
                            primary
                        };
                        base.put_pixel(x, y, px);
                    }
                }
            }
        }
        SpriteKind::Character | SpriteKind::Enemy | SpriteKind::Projectile => {
            let half = grid / 2;
            let mut mask = [[false; 12]; 12];
            for y in 1..(grid - 1) {
                for x in 1..half {
                    let center_bias = match spec.kind {
                        SpriteKind::Projectile => {
                            let dx = (half as i32 - x as i32).abs();
                            let dy = ((grid / 2) as i32 - y as i32).abs();
                            dx + dy <= 4
                        }
                        _ => (rng.next_u32() % 100) < if x >= 3 { 72 } else { 42 },
                    };
                    if center_bias {
                        mask[y as usize][x as usize] = true;
                        mask[y as usize][(grid - 1 - x) as usize] = true;
                    }
                }
            }

            // Fill body + 1px dark outline
            for y in 0..grid as usize {
                for x in 0..grid as usize {
                    if mask[y][x] {
                        let is_eye = matches!(spec.kind, SpriteKind::Character | SpriteKind::Enemy)
                            && y == 4
                            && (x == 4 || x == 7);
                        let color = if is_eye {
                            accent
                        } else if y <= 3 {
                            highlight
                        } else {
                            primary
                        };
                        base.put_pixel(x as u32, y as u32, color);
                    } else {
                        let has_neighbor = (y > 0 && mask[y - 1][x])
                            || (y + 1 < grid as usize && mask[y + 1][x])
                            || (x > 0 && mask[y][x - 1])
                            || (x + 1 < grid as usize && mask[y][x + 1]);
                        if has_neighbor {
                            base.put_pixel(x as u32, y as u32, outline);
                        }
                    }
                }
            }
        }
    }

    let scaled = image::imageops::resize(&base, size, size, FilterType::Nearest);
    let bytes = encode_png(&scaled)?;
    let kind_name = format!("{:?}", spec.kind).to_lowercase();
    let filename = format!("sprite_{}_{}.png", kind_name, spec.seed);
    let data_uri = format!("data:image/png;base64,{}", B64.encode(&bytes));

    Ok(GeneratedAsset {
        filename,
        mime_type: "image/png".into(),
        data_uri,
        bytes,
    })
}

/// Remove cor de fundo sólida usando a cor do pixel (0, 0) com tolerância Euclidiana em RGB.
pub fn remove_background_by_corner_color(png_bytes: &[u8], tolerance: u8) -> CoreResult<Vec<u8>> {
    let mut rgba = image::load_from_memory(png_bytes)
        .map_err(|e| CoreError::Canvas(format!("Invalid input image: {}", e)))?
        .to_rgba8();

    if rgba.width() == 0 || rgba.height() == 0 {
        return encode_png(&rgba);
    }

    let bg = *rgba.get_pixel(0, 0);
    let tol_sq = (tolerance as i32) * (tolerance as i32) * 3;

    for pixel in rgba.pixels_mut() {
        let dr = pixel[0] as i32 - bg[0] as i32;
        let dg = pixel[1] as i32 - bg[1] as i32;
        let db = pixel[2] as i32 - bg[2] as i32;
        if dr * dr + dg * dg + db * db <= tol_sq {
            pixel[3] = 0;
        }
    }

    encode_png(&rgba)
}

/// Redimensiona um sprite preservando bordas pixeladas (nearest-neighbor) ou suave (Lanczos3).
pub fn resize_png(png_bytes: &[u8], width: u32, height: u32, pixel_art: bool) -> CoreResult<Vec<u8>> {
    let img = image::load_from_memory(png_bytes)
        .map_err(|e| CoreError::Canvas(format!("Invalid input image: {}", e)))?;
    let filter = if pixel_art {
        FilterType::Nearest
    } else {
        FilterType::Lanczos3
    };
    let resized = img.resize_exact(width.max(1), height.max(1), filter).to_rgba8();
    encode_png(&resized)
}

/// Sintetiza um efeito sonoro retrô em formato WAV PCM 16-bit mono (44.1 kHz).
pub fn synthesize_sfx(preset: SfxPreset, seed: u64) -> CoreResult<GeneratedAsset> {
    const SAMPLE_RATE: u32 = 44_100;
    let duration_sec: f32 = match preset {
        SfxPreset::Jump => 0.22,
        SfxPreset::Coin => 0.28,
        SfxPreset::Explosion => 0.48,
        SfxPreset::Laser => 0.20,
        SfxPreset::Powerup => 0.45,
        SfxPreset::Hit => 0.16,
    };

    let num_samples = (SAMPLE_RATE as f32 * duration_sec) as usize;
    let mut samples = Vec::with_capacity(num_samples);
    let mut rng = SplitMix64::new(seed ^ (preset as u64).wrapping_mul(0xBF58476D1CE4E5B9));
    let mut phase = 0.0f32;

    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let progress = i as f32 / num_samples as f32;
        let env = (1.0 - progress).powf(1.4);

        let sample = match preset {
            SfxPreset::Jump => {
                let freq = 240.0 + 520.0 * progress;
                phase += 2.0 * PI * freq / SAMPLE_RATE as f32;
                let sq = if phase.sin() >= 0.0 { 1.0 } else { -1.0 };
                sq * env * 0.45
            }
            SfxPreset::Coin => {
                let freq = if progress < 0.28 { 987.77 } else { 1318.51 };
                phase += 2.0 * PI * freq / SAMPLE_RATE as f32;
                let wave = (phase.sin() + 0.35 * (phase * 2.0).sin()) * 0.7;
                wave * env * 0.5
            }
            SfxPreset::Explosion => {
                let noise = (rng.next_f32() * 2.0) - 1.0;
                let rumble = (2.0 * PI * (90.0 * (1.0 - progress * 0.7)) * t).sin();
                (noise * 0.7 + rumble * 0.3) * (1.0 - progress).powf(1.8) * 0.75
            }
            SfxPreset::Laser => {
                let freq = 1400.0 * (1.0 - progress * 0.82) + 120.0;
                phase += 2.0 * PI * freq / SAMPLE_RATE as f32;
                let saw = 2.0 * ((phase / (2.0 * PI)).fract()) - 1.0;
                saw * env * 0.45
            }
            SfxPreset::Powerup => {
                let step = (progress * 6.0).floor();
                let notes = [440.0, 554.37, 659.25, 880.0, 1108.73, 1318.51];
                let freq = notes[(step as usize).min(notes.len() - 1)];
                phase += 2.0 * PI * freq / SAMPLE_RATE as f32;
                let tri = (2.0 / PI) * phase.sin().asin();
                tri * env * 0.55
            }
            SfxPreset::Hit => {
                let noise = (rng.next_f32() * 2.0) - 1.0;
                let freq = 180.0 * (1.0 - progress * 0.6);
                phase += 2.0 * PI * freq / SAMPLE_RATE as f32;
                (phase.sin() * 0.6 + noise * 0.4) * (1.0 - progress).powf(2.2) * 0.7
            }
        };

        let clamped = (sample.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        samples.push(clamped);
    }

    let bytes = encode_wav_pcm16(&samples, SAMPLE_RATE);
    let preset_name = format!("{:?}", preset).to_lowercase();
    let filename = format!("sfx_{}_{}.wav", preset_name, seed);
    let data_uri = format!("data:audio/wav;base64,{}", B64.encode(&bytes));

    Ok(GeneratedAsset {
        filename,
        mime_type: "audio/wav".into(),
        data_uri,
        bytes,
    })
}

fn encode_png(rgba: &RgbaImage) -> CoreResult<Vec<u8>> {
    let mut out = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(rgba.clone())
        .write_to(&mut out, ImageFormat::Png)
        .map_err(|e| CoreError::Canvas(format!("PNG encode failed: {}", e)))?;
    Ok(out.into_inner())
}

fn encode_wav_pcm16(samples: &[i16], sample_rate: u32) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let riff_size = 36 + data_len;
    let byte_rate = sample_rate * 2;
    let mut buf = Vec::with_capacity(44 + data_len as usize);

    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&riff_size.to_le_bytes());
    buf.extend_from_slice(b"WAVE");

    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    buf.extend_from_slice(&1u16.to_le_bytes()); // Mono
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&byte_rate.to_le_bytes());
    buf.extend_from_slice(&2u16.to_le_bytes()); // Block align
    buf.extend_from_slice(&16u16.to_le_bytes()); // Bits per sample

    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        buf.extend_from_slice(&s.to_le_bytes());
    }
    buf
}

fn parse_hex_rgba(hex: &str) -> Option<Rgba<u8>> {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() == 6 {
        let r = u8::from_str_radix(&clean[0..2], 16).ok()?;
        let g = u8::from_str_radix(&clean[2..4], 16).ok()?;
        let b = u8::from_str_radix(&clean[4..6], 16).ok()?;
        Some(Rgba([r, g, b, 255]))
    } else {
        None
    }
}

struct SplitMix64(u64);

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_add(0x9E3779B97F4A7C15))
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }

    fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }

    fn next_f32(&mut self) -> f32 {
        (self.next_u32() as f32) / (u32::MAX as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_deterministic_pixel_sprites() {
        let spec = SpriteSpec {
            kind: SpriteKind::Character,
            seed: 42,
            output_size: 48,
            primary_hex: "#38bdf8".into(),
            accent_hex: "#f43f5e".into(),
        };

        let a = generate_pixel_sprite(&spec).unwrap();
        let b = generate_pixel_sprite(&spec).unwrap();
        assert_eq!(a.bytes, b.bytes);
        assert_eq!(a.mime_type, "image/png");
        assert!(a.data_uri.starts_with("data:image/png;base64,"));

        let decoded = image::load_from_memory(&a.bytes).unwrap();
        assert_eq!(decoded.width(), 48);
        assert_eq!(decoded.height(), 48);
    }

    #[test]
    fn removes_solid_corner_background_and_resizes() {
        let mut img = RgbaImage::from_pixel(16, 16, Rgba([255, 0, 255, 255]));
        img.put_pixel(8, 8, Rgba([20, 200, 80, 255]));
        let raw_png = encode_png(&img).unwrap();

        let cleaned = remove_background_by_corner_color(&raw_png, 10).unwrap();
        let decoded = image::load_from_memory(&cleaned).unwrap().to_rgba8();
        assert_eq!(decoded.get_pixel(0, 0)[3], 0);
        assert_eq!(decoded.get_pixel(8, 8)[3], 255);

        let resized = resize_png(&cleaned, 32, 32, true).unwrap();
        let r_img = image::load_from_memory(&resized).unwrap();
        assert_eq!((r_img.width(), r_img.height()), (32, 32));
    }

    #[test]
    fn synthesizes_valid_wav_for_all_presets() {
        let presets = [
            SfxPreset::Jump,
            SfxPreset::Coin,
            SfxPreset::Explosion,
            SfxPreset::Laser,
            SfxPreset::Powerup,
            SfxPreset::Hit,
        ];
        for (idx, preset) in presets.iter().enumerate() {
            let asset = synthesize_sfx(*preset, idx as u64 + 7).unwrap();
            assert_eq!(asset.mime_type, "audio/wav");
            assert!(asset.data_uri.starts_with("data:audio/wav;base64,"));
            assert_eq!(&asset.bytes[0..4], b"RIFF");
            assert_eq!(&asset.bytes[8..12], b"WAVE");
            assert!(asset.bytes.len() > 44);
        }
    }
}
