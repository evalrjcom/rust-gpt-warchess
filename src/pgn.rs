use chess::{Board, BoardStatus, ChessMove, Color, MoveGen, Piece};
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

pub type Tags = Vec<(String, String)>;

#[derive(Clone, Copy)]
pub struct StartPosition {
    pub board: Board,
    pub halfmoves: u16,
    pub fullmove: u32,
}

impl Default for StartPosition {
    fn default() -> Self {
        Self {
            board: Board::default(),
            halfmoves: 0,
            fullmove: 1,
        }
    }
}

impl StartPosition {
    fn from_fen(fen: &str) -> Result<Self, String> {
        let fields: Vec<_> = fen.split_ascii_whitespace().collect();
        let [pieces, turn, castle, ep, halfmoves, fullmove] = fields.as_slice() else {
            return Err("FEN must contain six fields.".into());
        };
        let ranks: Vec<_> = pieces.split('/').collect();
        let ranks_ok = ranks.len() == 8
            && ranks.into_iter().all(|rank| {
                let mut width = 0;
                for byte in rank.bytes() {
                    match byte {
                        b'1'..=b'8' => width += usize::from(byte - b'0'),
                        b'p' | b'n' | b'b' | b'r' | b'q' | b'k' | b'P' | b'N' | b'B' | b'R'
                        | b'Q' | b'K' => width += 1,
                        _ => return false,
                    }
                }
                width == 8
            });
        let ep_ok = *ep == "-"
            || matches!(
                (turn.as_bytes(), ep.as_bytes()),
                ([b'w'], [b'a'..=b'h', b'6']) | ([b'b'], [b'a'..=b'h', b'3'])
            );
        let rights_ok = *castle == "-"
            || (!castle.is_empty()
                && castle.bytes().all(|right| {
                    b"KQkq".contains(&right) && castle.bytes().filter(|&b| b == right).count() == 1
                }));
        let material_ok =
            [(b'K', b'P', true), (b'k', b'p', false)]
                .into_iter()
                .all(|(king, pawn, white)| {
                    pieces.bytes().filter(|&b| b == king).count() == 1
                        && pieces.bytes().filter(|&b| b == pawn).count() <= 8
                        && pieces
                            .bytes()
                            .filter(|&b| {
                                if white {
                                    b.is_ascii_uppercase()
                                } else {
                                    b.is_ascii_lowercase()
                                }
                            })
                            .count()
                            <= 16
                });
        let pawns_on_back_rank = pieces
            .split('/')
            .enumerate()
            .any(|(index, rank)| (index == 0 || index == 7) && rank.contains(['p', 'P']));
        if !ranks_ok
            || !ep_ok
            || !rights_ok
            || !material_ok
            || pawns_on_back_rank
            || !matches!(*turn, "w" | "b")
        {
            return Err("Invalid FEN position.".into());
        }
        // Validate field boundaries before calling the chess crate's board parser.
        let board = fields
            .join(" ")
            .parse()
            .map_err(|_| "Invalid FEN position.")?;
        let halfmoves = halfmoves
            .parse()
            .map_err(|_| "Invalid FEN halfmove clock.")?;
        let fullmove = fullmove
            .parse::<u32>()
            .ok()
            .filter(|&n| n > 0)
            .ok_or("Invalid FEN fullmove number.")?;
        Ok(Self {
            board,
            halfmoves,
            fullmove,
        })
    }

    fn fen(self) -> String {
        let board = self.board.to_string();
        let position = board.rsplitn(3, ' ').last().unwrap_or(&board);
        format!("{position} {} {}", self.halfmoves, self.fullmove)
    }

    fn is_standard(self) -> bool {
        self.board == Board::default() && self.halfmoves == 0 && self.fullmove == 1
    }
}

pub struct ImportedGame {
    pub start: StartPosition,
    pub tags: Tags,
    pub moves: Vec<ChessMove>,
    pub result: &'static str,
}

pub fn parse(input: &str) -> Result<ImportedGame, String> {
    let mut text = input.trim_start_matches('\u{feff}').trim_start();
    let mut tags = Tags::new();
    loop {
        if text.starts_with('%') {
            text = text
                .find('\n')
                .map_or("", |index| text[index + 1..].trim_start());
            continue;
        }
        if !text.starts_with('[') {
            break;
        }
        let (entry, rest) = read_tag(text)?;
        if tags.iter().any(|(name, _)| *name == entry.0) {
            return Err(format!("Duplicate PGN tag {}.", entry.0));
        }
        tags.push(entry);
        text = rest.trim_start();
    }
    let tag = |name: &str| {
        tags.iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    };
    if tag("Variant").is_some_and(|variant| {
        !(variant.eq_ignore_ascii_case("Standard")
            || (variant.eq_ignore_ascii_case("From Position") && tag("FEN").is_some()))
    }) {
        return Err("Choose a PGN played under standard chess rules.".into());
    }
    let start = match tag("FEN") {
        Some(fen) => StartPosition::from_fen(fen)?,
        None if tag("SetUp") == Some("1") => return Err("The SetUp tag requires a FEN tag.".into()),
        None => StartPosition::default(),
    };
    let header_result = tag("Result")
        .map(|text| result_token(text).ok_or("Invalid PGN Result tag."))
        .transpose()?;
    let mut board = start.board;
    let mut moves = Vec::new();
    let mut result = None;
    for token in movetext(text)? {
        let token = if result_token(token).is_some() {
            token
        } else {
            let number = token.trim_start_matches(|c: char| c.is_ascii_digit());
            if number.starts_with('.') {
                number.trim_start_matches('.')
            } else {
                token
            }
        };
        if token.is_empty() || matches!(token, "e.p." | "ep") {
            continue;
        }
        if result.is_some() {
            return Err("Import one PGN game at a time.".into());
        }
        if let Some(value) = result_token(token) {
            result = Some(value);
            continue;
        }
        let played = parse_san(&board, token).ok_or_else(|| {
            format!(
                "Move {} ({:.24}) is invalid or ambiguous SAN.",
                moves.len() + 1,
                token
            )
        })?;
        moves.push(played);
        board = board.make_move_new(played);
    }
    if let (Some(header), Some(marker)) = (header_result, result) {
        if header != marker {
            return Err("The Result tag disagrees with the movetext.".into());
        }
    }
    Ok(ImportedGame {
        start,
        tags,
        moves,
        result: result.or(header_result).unwrap_or("*"),
    })
}

fn read_tag(text: &str) -> Result<((String, String), &str), String> {
    let err = || "Malformed PGN tag.".to_string();
    let text = text[1..].trim_start();
    let end = text.find(char::is_whitespace).ok_or_else(err)?;
    let name = &text[..end];
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return Err(err());
    }
    let text = text[end..].trim_start().strip_prefix('"').ok_or_else(err)?;
    let mut value = String::new();
    let mut escaped = false;
    for (i, c) in text.char_indices() {
        if escaped {
            if !matches!(c, '"' | '\\') {
                return Err(err());
            }
            value.push(c);
            escaped = false;
        } else {
            match c {
                '\\' => escaped = true,
                '"' => {
                    let rest = text[i + 1..]
                        .trim_start()
                        .strip_prefix(']')
                        .ok_or_else(err)?;
                    return Ok(((name.into(), value), rest));
                }
                c if c.is_control() => return Err(err()),
                c => value.push(c),
            }
        }
    }
    Err(err())
}

fn movetext(mut text: &str) -> Result<Vec<&str>, String> {
    let mut tokens = Vec::new();
    let mut variation = 0_usize;
    while !text.is_empty() {
        text = text.trim_start();
        let Some(first) = text.as_bytes().first() else {
            break;
        };
        match first {
            b'{' => {
                let end = text.find('}').ok_or("Unclosed PGN comment.")?;
                text = &text[end + 1..];
            }
            b';' | b'%' => text = text.find('\n').map_or("", |i| &text[i + 1..]),
            b'(' => {
                variation += 1;
                text = &text[1..];
            }
            b')' if variation > 0 => {
                variation -= 1;
                text = &text[1..];
            }
            b')' | b'}' => return Err("Unexpected PGN closing delimiter.".into()),
            b'[' if variation == 0 => return Err("Import one PGN game at a time.".into()),
            b'$' => {
                let rest = &text[1..];
                let after = rest.trim_start_matches(|c: char| c.is_ascii_digit());
                if after.len() == rest.len() {
                    return Err("Invalid PGN annotation glyph.".into());
                }
                text = after;
            }
            _ => {
                let end = text
                    .find(|c: char| c.is_whitespace() || "{}();%$[".contains(c))
                    .unwrap_or(text.len());
                if end == 0 {
                    return Err("Unexpected PGN tag in a variation.".into());
                }
                if variation == 0 {
                    tokens.push(&text[..end]);
                }
                text = &text[end..];
            }
        }
    }
    if variation != 0 {
        return Err("Unclosed PGN variation.".into());
    }
    Ok(tokens)
}

fn result_token(token: &str) -> Option<&'static str> {
    match token {
        "1-0" => Some("1-0"),
        "0-1" => Some("0-1"),
        "1/2-1/2" => Some("1/2-1/2"),
        "*" => Some("*"),
        _ => None,
    }
}

fn parse_san(board: &Board, token: &str) -> Option<ChessMove> {
    let token = token
        .trim_end_matches(['!', '?', '+', '#'])
        .replace('0', "O");
    let moves: Vec<_> = MoveGen::new_legal(board).collect();
    moves
        .iter()
        .copied()
        .find(|&played| san_base(board, played, &moves) == token)
}

fn san_base(board: &Board, played: ChessMove, moves: &[ChessMove]) -> String {
    let source = played.get_source();
    let dest = played.get_dest();
    let piece = board.piece_on(source).expect("legal SAN move has a piece");
    let file_delta = source
        .get_file()
        .to_index()
        .abs_diff(dest.get_file().to_index());
    if piece == Piece::King && file_delta == 2 {
        return if dest.get_file().to_index() > source.get_file().to_index() {
            "O-O".into()
        } else {
            "O-O-O".into()
        };
    }
    let capture = board.piece_on(dest).is_some() || (piece == Piece::Pawn && file_delta != 0);
    let mut san = String::new();
    let file = |square: chess::Square| char::from(b'a' + square.get_file().to_index() as u8);
    let rank = |square: chess::Square| char::from(b'1' + square.get_rank().to_index() as u8);
    if piece == Piece::Pawn {
        if capture {
            san.push(file(source));
        }
    } else {
        san.push(
            piece
                .to_string(Color::White)
                .chars()
                .next()
                .expect("piece letter"),
        );
        let rivals = || {
            moves.iter().filter(|other| {
                other.get_source() != source
                    && other.get_dest() == dest
                    && board.piece_on(other.get_source()) == Some(piece)
            })
        };
        if rivals().next().is_some() {
            if !rivals().any(|other| file(other.get_source()) == file(source)) {
                san.push(file(source));
            } else if !rivals().any(|other| rank(other.get_source()) == rank(source)) {
                san.push(rank(source));
            } else {
                san.push(file(source));
                san.push(rank(source));
            }
        }
    }
    if capture {
        san.push('x');
    }
    san.push_str(&dest.to_string());
    if let Some(promotion) = played.get_promotion() {
        san.push('=');
        san.push_str(&promotion.to_string(Color::White));
    }
    san
}

pub fn san(board: &Board, played: ChessMove) -> String {
    let mut text = san_base(
        board,
        played,
        &MoveGen::new_legal(board).collect::<Vec<_>>(),
    );
    let after = board.make_move_new(played);
    if *after.checkers() != chess::EMPTY {
        text.push(if after.status() == BoardStatus::Checkmate {
            '#'
        } else {
            '+'
        });
    }
    text
}

pub fn export(start: StartPosition, tags: &Tags, moves: &[ChessMove], result: &str) -> String {
    let mut out = String::new();
    let mut tag = |name: &str, value: &str| {
        let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
        out.push_str(&format!("[{name} \"{escaped}\"]\n"));
    };
    const ROSTER: [(&str, &str); 6] = [
        ("Event", "War Chess Trainer"),
        ("Site", "?"),
        ("Date", "????.??.??"),
        ("Round", "?"),
        ("White", "?"),
        ("Black", "?"),
    ];
    for (key, default) in ROSTER {
        let value = tags
            .iter()
            .find(|(name, _)| name == key)
            .map_or(default, |(_, value)| value.as_str());
        tag(key, value);
    }
    tag("Result", result);
    for (key, value) in tags {
        if !matches!(key.as_str(), "Result" | "SetUp" | "FEN")
            && !ROSTER.iter().any(|(roster, _)| roster == key)
        {
            tag(key, value);
        }
    }
    if !start.is_standard() {
        tag("SetUp", "1");
        tag("FEN", &start.fen());
    }
    out.push('\n');

    let mut board = start.board;
    let mut number = start.fullmove;
    let mut width = 0;
    let mut word = |text: &str| {
        if width != 0 && width + 1 + text.len() > 79 {
            out.push('\n');
            width = 0;
        }
        if width != 0 {
            out.push(' ');
            width += 1;
        }
        out.push_str(text);
        width += text.len();
    };
    for (index, &played) in moves.iter().enumerate() {
        if board.side_to_move() == Color::White {
            word(&format!("{number}."));
        } else if index == 0 {
            word(&format!("{number}..."));
        }
        word(&san(&board, played));
        if board.side_to_move() == Color::Black {
            number = number.saturating_add(1);
        }
        board = board.make_move_new(played);
    }
    word(result);
    out.push('\n');
    out
}

pub fn save(path: &Path, text: &str) -> io::Result<()> {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let staged = path.with_file_name(format!(
        ".war-chess-{}-{}.tmp",
        std::process::id(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&staged)?;
    // Keep the previous PGN intact if a write fails before completion.
    let result = file
        .write_all(text.as_bytes())
        .and_then(|_| file.sync_all());
    drop(file);
    let result = result.and_then(|_| fs::rename(&staged, path));
    if result.is_err() {
        let _ = fs::remove_file(staged);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_main_line_and_round_trips_tags_castling_and_result() {
        let text = "% generator escape\n[White \"Ada \\\"Ace\\\"\"]\n[Result \"1-0\"]\n\n\
                    1.e4 {Center} (1. d4 (1... Nf6) d5) e5$1 2.Nf3 Nc6\n\
                    3.Bc4 Nf6 ; comment\n4.0-0 1-0";
        let game = parse(text).unwrap();
        assert_eq!(game.moves.len(), 7);
        assert_eq!(game.moves[6], "e1g1".parse().unwrap());
        assert_eq!(game.result, "1-0");
        let exported = export(game.start, &game.tags, &game.moves, game.result);
        let round_trip = parse(&exported).unwrap();
        assert_eq!(round_trip.moves, game.moves);
        assert_eq!(
            round_trip
                .tags
                .iter()
                .find(|(key, _)| key == "White")
                .unwrap()
                .1,
            "Ada \"Ace\""
        );
        assert_eq!(round_trip.result, game.result);
    }

    #[test]
    fn keeps_fen_clocks_black_move_number_and_underpromotion() {
        let game =
            parse("[SetUp \"1\"]\n[FEN \"4k3/8/8/8/8/8/7p/4K3 b - - 97 42\"]\n42...h1=N 1/2-1/2")
                .unwrap();
        let exported = export(game.start, &game.tags, &game.moves, game.result);
        assert!(exported.contains("42... h1=N 1/2-1/2"));
        let round_trip = parse(&exported).unwrap();
        assert_eq!(round_trip.start.halfmoves, 97);
        assert_eq!(round_trip.start.fullmove, 42);
        assert_eq!(round_trip.start.board, game.start.board);
        assert_eq!(round_trip.moves, game.moves);
    }

    #[test]
    fn parses_en_passant_and_requires_disambiguation() {
        let game = parse("1.e4 a6 2.e5 d5 3.exd6 e.p. *").unwrap();
        assert_eq!(game.moves[4], "e5d6".parse().unwrap());
        let board = "4k3/8/8/8/8/8/4K3/R6R w - - 0 1".parse().unwrap();
        assert_eq!(parse_san(&board, "Re1"), None);
        assert_eq!(parse_san(&board, "Rae1"), Some("a1e1".parse().unwrap()));
        assert_eq!(san(&board, "h1e1".parse().unwrap()), "Rhe1");
    }

    #[test]
    fn reports_bad_input_and_a_second_game() {
        for input in [
            "1. e4 { missing",
            "1. e4 (1. d4",
            "1. e4 * 1. d4 *",
            "1. e4 [Event \"Second\"] 1. d4 *",
            "[FEN \"8/8/8/8/8/8/8/8 w - - 0 1\"] *",
            "[FEN \"8/8/8/8/8/8/7k/K9 w - - 0 1\"] *",
            "[Result \"1-0\"] 1.e4 0-1",
        ] {
            assert!(parse(input).is_err(), "{input}");
        }
    }
}
