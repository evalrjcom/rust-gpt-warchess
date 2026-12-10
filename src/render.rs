pub use crate::effects::GOLD;
use crate::effects::{self, disk, interval, lerp, smooth, toward};
use crate::game::{Attack, GameState, Theme, START_TIP};
use crate::pieces::PieceArt;
use chess::{Color as Side, File, Piece, Rank, Square};
use fltk::{
    draw,
    enums::{Align, Color, Font},
    frame::Frame,
    prelude::*,
};

pub const BACKGROUND: Color = Color::from_rgb(19, 24, 30);
pub const SURFACE: Color = Color::from_rgb(30, 38, 47);
pub const BORDER: Color = Color::from_rgb(57, 70, 81);
pub const TEXT: Color = Color::from_rgb(238, 241, 232);
pub const MUTED: Color = Color::from_rgb(168, 183, 192);
const BLUE: Color = Color::from_rgb(98, 197, 255);
const GREEN: Color = Color::from_rgb(151, 222, 151);
const RED: Color = Color::from_rgb(248, 139, 125);

pub struct BoardLayout {
    x: i32,
    y: i32,
    cell: i32,
}

impl BoardLayout {
    pub fn new(frame: &Frame) -> Self {
        let cell = ((frame.w().min(frame.h()) - 44) / 8).max(1);
        Self {
            x: frame.x() + (frame.w() - cell * 8) / 2,
            y: frame.y() + (frame.h() - cell * 8) / 2,
            cell,
        }
    }

    pub fn square_at(&self, x: i32, y: i32) -> Option<Square> {
        let (x, y) = (x - self.x, y - self.y);
        let range = 0..self.cell * 8;
        if !range.contains(&x) || !range.contains(&y) {
            return None;
        }
        Some(Square::make_square(
            Rank::from_index((7 - y / self.cell) as usize),
            File::from_index((x / self.cell) as usize),
        ))
    }

    fn corner(&self, square: Square) -> (i32, i32) {
        (
            self.x + square.get_file().to_index() as i32 * self.cell,
            self.y + (7 - square.get_rank().to_index() as i32) * self.cell,
        )
    }

    fn center(&self, square: Square) -> (i32, i32) {
        let (x, y) = self.corner(square);
        (x + self.cell / 2, y + self.cell / 2)
    }
}

pub fn draw_board(frame: &Frame, game: &GameState, art: &mut PieceArt) {
    let layout = BoardLayout::new(frame);
    let BoardLayout { x, y, cell } = layout;
    art.resize(cell);
    let board_size = cell * 8;
    draw::draw_rect_fill(frame.x(), frame.y(), frame.w(), frame.h(), BACKGROUND);
    draw::set_draw_color(SURFACE);
    draw::draw_rounded_rectf(x - 22, y - 4, board_size + 26, board_size + 24, 7);
    draw::draw_rect_with_color(x - 1, y - 1, board_size + 2, board_size + 2, BORDER);
    for i in 0..8 {
        let file = ((b'a' + i as u8) as char).to_string();
        let rank = (8 - i).to_string();
        label(
            &file,
            (x + i * cell, y + board_size, cell, 18),
            MUTED,
            Font::CourierBold,
            11,
            Align::Center,
        );
        label(
            &rank,
            (x - 20, y + i * cell, 18, cell),
            MUTED,
            Font::CourierBold,
            11,
            Align::Center,
        );
    }

    let legal_targets = game.selected.map_or(chess::EMPTY, |from| {
        game.input_moves()
            .filter(|played| played.get_source() == from)
            .fold(chess::EMPTY, |mask, played| {
                mask | chess::BitBoard::from_square(played.get_dest())
            })
    });
    let capture = game
        .attack
        .as_ref()
        .filter(|attack| attack.captured.is_some());
    let visible_position = capture
        .filter(|attack| attack.progress() < 0.70)
        .map_or(&game.board, |attack| &attack.before);
    let checked_king = (*visible_position.checkers() != chess::EMPTY)
        .then(|| visible_position.king_square(visible_position.side_to_move()));
    let (light, dark) = match game.theme {
        Theme::Military => (
            Color::from_rgb(191, 183, 153),
            Color::from_rgb(109, 117, 100),
        ),
        Theme::Classic => (
            Color::from_rgb(223, 198, 158),
            Color::from_rgb(145, 100, 75),
        ),
        Theme::Robots => (Color::from_rgb(171, 190, 205), Color::from_rgb(76, 91, 128)),
    };
    for square in chess::ALL_SQUARES {
        let (x, y) = layout.corner(square);
        let is_light = (square.get_rank().to_index() + square.get_file().to_index()) % 2 == 1;
        let mut tile = if is_light { light } else { dark };
        if let Some(last) = game.last_move {
            if [last.get_source(), last.get_dest()].contains(&square) {
                tile = Color::color_average(tile, TEXT, 0.78);
            }
        }
        if checked_king == Some(square) {
            tile = Color::color_average(tile, RED, 0.30);
        }
        draw::draw_rect_fill(x, y, cell, cell, tile);

        if let (Some(piece), Some(side)) =
            (game.board.piece_on(square), game.board.color_on(square))
        {
            if !capture.is_some_and(|attack| attack.played.get_dest() == square) {
                art.draw(game.theme, piece, side, x, y);
                draw_piece_badge(game.theme, piece, side, x, y, cell);
            }
        }
        if game.selected == Some(square) {
            outline(x, y, cell, 2, GREEN);
        }
        if let Some(hint) = &game.suggestion {
            if [hint.played.get_source(), hint.played.get_dest()].contains(&square) {
                outline(x, y, cell, 5, GOLD);
            }
        }
        if (legal_targets & chess::BitBoard::from_square(square)) != chess::EMPTY {
            let center = layout.center(square);
            if game.board.piece_on(square).is_some() {
                outline(x, y, cell, 3, BLUE);
            } else {
                disk(center, (cell / 9).max(3), BACKGROUND);
                disk(center, (cell / 9 - 2).max(2), BLUE);
            }
        }
    }
    if let Some(attack) = &game.attack {
        draw::push_clip(x, y, board_size, board_size);
        if let Some(target) = attack.captured {
            draw_capture(&layout, game, attack, target, art);
        } else {
            let progress = attack.progress();
            if progress < 0.86 {
                effects::projectile(
                    game.theme,
                    layout.center(attack.played.get_source()),
                    layout.center(attack.played.get_dest()),
                    cell,
                    (progress / 0.62).min(1.0),
                );
            }
        }
        draw::pop_clip();
    }
}

fn outline(x: i32, y: i32, size: i32, inset: i32, color: Color) {
    draw::set_draw_color(color);
    for offset in inset..inset + 3 {
        draw::draw_rect(x + offset, y + offset, size - 2 * offset, size - 2 * offset);
    }
}

fn draw_piece_badge(theme: Theme, piece: Piece, side: Side, x: i32, y: i32, size: i32) {
    let (plate, ink) = match (theme, side) {
        (Theme::Military, Side::White) => {
            (Color::from_rgb(242, 226, 187), Color::from_rgb(64, 51, 35))
        }
        (Theme::Military, Side::Black) => {
            (Color::from_rgb(35, 55, 45), Color::from_rgb(226, 236, 216))
        }
        (Theme::Robots, Side::White) => {
            (Color::from_rgb(220, 239, 255), Color::from_rgb(32, 61, 105))
        }
        (Theme::Robots, Side::Black) => {
            (Color::from_rgb(61, 38, 94), Color::from_rgb(246, 221, 255))
        }
        (Theme::Classic, _) => return,
    };
    let badge = (size / 4).clamp(12, 19);
    let bounds = (x + 5, y + size - badge - 4, badge, badge);
    draw::set_draw_color(plate);
    draw::draw_rounded_rectf(bounds.0, bounds.1, bounds.2, bounds.3, 3);
    label(
        piece_letter(piece),
        bounds,
        ink,
        Font::CourierBold,
        badge - 2,
        Align::Center,
    );
}

fn piece_letter(piece: Piece) -> &'static str {
    match piece {
        Piece::Pawn => "P",
        Piece::Knight => "N",
        Piece::Bishop => "B",
        Piece::Rook => "R",
        Piece::Queen => "Q",
        Piece::King => "K",
    }
}

fn draw_capture(
    layout: &BoardLayout,
    game: &GameState,
    attack: &Attack,
    target: Square,
    art: &mut PieceArt,
) {
    let source = attack.played.get_source();
    let destination = attack.played.get_dest();
    let from = layout.center(source);
    let to = layout.center(destination);
    let hit = layout.center(target);
    let cell = layout.cell;
    let t = attack.progress();
    let classic = matches!(game.theme, Theme::Classic);
    let (contact, advance_start, advance_end) = if classic {
        (0.61, 0.18, 0.66)
    } else {
        (0.48, 0.60, 0.96)
    };
    let stagger = interval(t, contact, contact + 0.25);
    let advance = smooth(interval(t, advance_start, advance_end));
    let windup = smooth(interval(t, 0.0, 0.18)) * (1.0 - smooth(interval(t, 0.18, 0.39)));
    let drawn_from = toward(from, hit, -cell as f32 * 0.10 * windup);

    if let (Some(piece), Some(side)) = (
        attack.before.piece_on(target),
        attack.before.color_on(target),
    ) {
        if stagger < 1.0 {
            let recoil = cell as f32 * 0.25 * stagger;
            let (x, y) = toward(hit, from, -recoil);
            let size = (cell as f32 * (1.0 - 0.65 * smooth(stagger))) as i32;
            art.draw_scaled(game.theme, piece, side, (x - size / 2, y - size / 2), size);
            if stagger == 0.0 {
                draw_piece_badge(game.theme, piece, side, x - cell / 2, y - cell / 2, cell);
            }
        }
    }

    let side = attack.before.side_to_move();
    if let Some(piece) = if advance < 1.0 {
        attack.before.piece_on(source)
    } else {
        game.board.piece_on(destination)
    } {
        let (x, mut y) = lerp(drawn_from, to, advance);
        if piece == Piece::Knight {
            y -= (cell as f32 * 0.23 * (advance * std::f32::consts::PI).sin()) as i32;
        }
        art.draw(game.theme, piece, side, x - cell / 2, y - cell / 2);
        draw_piece_badge(game.theme, piece, side, x - cell / 2, y - cell / 2, cell);
    }

    if t < 0.18 {
        effects::charge(game.theme, from, cell, t / 0.18);
    } else if t < contact && !classic {
        let muzzle = toward(from, hit, cell as f32 * 0.28);
        effects::projectile(game.theme, muzzle, hit, cell, interval(t, 0.18, contact));
    } else if (contact..0.96).contains(&t) {
        effects::impact(game.theme, hit, cell, interval(t, contact, 0.96));
    }
}

pub fn draw_coach(frame: &Frame, game: &GameState) {
    let (x, y, w, h) = (frame.x(), frame.y(), frame.w(), frame.h());
    draw::draw_rect_fill(x, y, w, h, BACKGROUND);
    draw::set_draw_color(SURFACE);
    draw::draw_rounded_rectf(x, y, w, h, 9);
    let left = x + 16;
    let width = w - 32;
    let text = |value: &str, top, height, color, font, size| {
        label(
            value,
            (left, y + top, width, height),
            color,
            font,
            size,
            Align::Left | Align::Inside | Align::Wrap,
        );
    };
    text("POSITION", 12, 20, MUTED, Font::HelveticaBold, 11);
    let status = game.status();
    draw::set_font(Font::HelveticaBold, 20);
    let size = if draw::measure(&status, false).0 > width {
        16
    } else {
        20
    };
    text(&status, 32, 26, TEXT, Font::HelveticaBold, size);
    let last = game.last_move.map(|played| format!("Last move   {played}"));
    text(
        last.as_deref().unwrap_or("Starting position"),
        62,
        19,
        MUTED,
        Font::Courier,
        12,
    );

    draw::draw_rect_fill(left, y + 94, width, 1, BORDER);
    let (title, tip) = game
        .study
        .as_ref()
        .map_or(("Free play", START_TIP), |study| {
            (study.name, study.display_tip(game.guessing))
        });
    text(title, 105, 25, TEXT, Font::HelveticaBold, 18);
    if let Some(study) = &game.study {
        text(&study.progress(), 133, 18, MUTED, Font::Helvetica, 12);
    }
    label(
        tip,
        (left, y + 152, width, 116),
        TEXT,
        Font::Helvetica,
        14,
        Align::TopLeft | Align::Inside | Align::Wrap,
    );

    draw::draw_rect_fill(left, y + 274, width, 1, BORDER);
    if let Some(suggestion) = &game.suggestion {
        text(
            &format!("BEST MOVE   {}", suggestion.played),
            284,
            22,
            GOLD,
            Font::CourierBold,
            15,
        );
        let reason_top = if let Some(reply) = &suggestion.reply {
            let after = game.board.make_move_new(suggestion.played);
            text(
                &reply.label(&after),
                310,
                22,
                MUTED,
                Font::HelveticaBold,
                13,
            );
            338
        } else {
            314
        };
        label(
            &suggestion.reason,
            (left, y + reason_top, width, h - reason_top - 10),
            TEXT,
            Font::Helvetica,
            14,
            Align::TopLeft | Align::Inside | Align::Wrap,
        );
    } else if let Some(notice) = &game.notice {
        label(
            &notice.replace('@', "@@"),
            (left, y + 286, width, h - 298),
            TEXT,
            Font::Helvetica,
            14,
            Align::TopLeft | Align::Inside | Align::Wrap | Align::Clip,
        );
    } else {
        text(
            "Best Move explains a candidate.",
            284,
            32,
            MUTED,
            Font::Helvetica,
            14,
        );
    }
}

pub fn label(
    value: &str,
    bounds: (i32, i32, i32, i32),
    color: Color,
    font: Font,
    size: i32,
    align: Align,
) {
    draw::set_draw_color(color);
    draw::set_font(font, size);
    draw::draw_text2(value, bounds.0, bounds.1, bounds.2, bounds.3, align);
}
