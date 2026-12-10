use crate::game::Theme;
use chess::{Color, Piece, NUM_PIECES};
use fltk::{
    enums::ColorDepth,
    image::{Image, PngImage, RgbImage, RgbScaling},
    prelude::*,
};

const TILE: usize = 160;
const MILITARY: &[u8] = include_bytes!("../assets/military.png");
const CLASSIC: &[u8] = include_bytes!("../assets/classic.png");
const ROBOTS: &[u8] = include_bytes!("../assets/robots.png");

pub struct PieceArt {
    military: Vec<RgbImage>,
    classic: Vec<RgbImage>,
    robots: Vec<RgbImage>,
    size: i32,
}

impl PieceArt {
    pub fn new() -> Result<Self, FltkError> {
        Image::set_scaling_algorithm(RgbScaling::Bilinear);
        RgbImage::set_scaling_algorithm(RgbScaling::Bilinear);
        Ok(Self {
            military: load_atlas(MILITARY)?,
            classic: load_atlas(CLASSIC)?,
            robots: load_atlas(ROBOTS)?,
            size: TILE as i32,
        })
    }

    pub fn resize(&mut self, size: i32) {
        if self.size != size {
            self.size = size;
            for sprite in [&mut self.military, &mut self.classic, &mut self.robots]
                .into_iter()
                .flatten()
            {
                sprite.scale(size, size, true, true);
            }
        }
    }

    pub fn draw(&mut self, theme: Theme, piece: Piece, side: Color, x: i32, y: i32) {
        self.draw_scaled(theme, piece, side, (x, y), self.size);
    }

    pub fn draw_scaled(
        &mut self,
        theme: Theme,
        piece: Piece,
        side: Color,
        (x, y): (i32, i32),
        size: i32,
    ) {
        let atlas = match theme {
            Theme::Military => &mut self.military,
            Theme::Classic => &mut self.classic,
            Theme::Robots => &mut self.robots,
        };
        let sprite = &mut atlas[side.to_index() * NUM_PIECES + piece.to_index()];
        if size != self.size {
            sprite.scale(size, size, true, true);
        }
        sprite.draw(x, y, size, size);
        if size != self.size {
            sprite.scale(self.size, self.size, true, true);
        }
    }
}

fn load_atlas(encoded: &[u8]) -> Result<Vec<RgbImage>, FltkError> {
    let atlas = PngImage::from_data(encoded)?;
    let width = TILE * NUM_PIECES;
    if atlas.data_w() != width as i32
        || atlas.data_h() != (TILE * 2) as i32
        || atlas.depth() != ColorDepth::Rgba8
    {
        return Err(FltkError::Internal(FltkErrorKind::ImageFormatError));
    }
    let pixels = atlas.to_rgb_data();
    let pixel_bytes = ColorDepth::Rgba8 as usize;
    let mut sprites = Vec::with_capacity(2 * NUM_PIECES);
    let mut sprite = Vec::with_capacity(TILE * TILE * pixel_bytes);
    // Rows are White, then Black, with columns in chess::Piece order.
    for side in 0..2 {
        for piece in 0..NUM_PIECES {
            sprite.clear();
            for y in side * TILE..(side + 1) * TILE {
                let start = (y * width + piece * TILE) * pixel_bytes;
                sprite.extend_from_slice(&pixels[start..start + TILE * pixel_bytes]);
            }
            sprites.push(RgbImage::new(
                &sprite,
                TILE as i32,
                TILE as i32,
                ColorDepth::Rgba8,
            )?);
        }
    }
    Ok(sprites)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_atlas_has_a_visible_sprite_for_each_piece_and_side() {
        for encoded in [MILITARY, CLASSIC, ROBOTS] {
            let sprites = load_atlas(encoded).unwrap();
            assert_eq!(sprites.len(), NUM_PIECES * 2);
            for sprite in sprites {
                let pixels = sprite.to_rgb_data();
                assert_eq!(pixels[3], 0);
                assert!(pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|pixel| pixel[3] == 255));
            }
        }
    }
}
