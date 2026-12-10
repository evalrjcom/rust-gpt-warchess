use crate::lessons::{Lesson, BRANCHES};
use crate::pgn::{self, StartPosition, Tags};
use crate::rules::{AutomaticDraw, DrawClaim, History};
use chess::{
    get_bishop_moves, get_knight_moves, get_pawn_attacks, get_rook_moves, BitBoard, Board,
    BoardStatus, ChessMove, Color, MoveGen, Piece, Square,
};
use std::time::Instant;

pub const START_TIP: &str =
    "Select a piece to see its legal moves, or choose a lesson and step through it with Next Move.";

#[derive(Clone, Copy, Default)]
pub enum Theme {
    #[default]
    Military,
    Classic,
    Robots,
}

impl Theme {
    pub fn button_label(self) -> &'static str {
        match self {
            Self::Military => "Theme · Military",
            Self::Classic => "Theme · Classic",
            Self::Robots => "Theme · Robots",
        }
    }

    pub fn toggle(&mut self) {
        *self = match self {
            Self::Military => Self::Classic,
            Self::Classic => Self::Robots,
            Self::Robots => Self::Military,
        };
    }
}

pub struct Attack {
    pub played: ChessMove,
    pub captured: Option<Square>,
    pub before: Board,
    pub started: Instant,
}

impl Attack {
    pub fn progress(&self) -> f32 {
        let duration = if self.captured.is_some() { 1.05 } else { 0.48 };
        (self.started.elapsed().as_secs_f32() / duration).min(1.0)
    }
}

pub struct Study {
    pub name: &'static str,
    pub tip: &'static str,
    moves: Vec<ChessMove>,
    pub cursor: usize,
    start: StartPosition,
    tags: Tags,
    result: &'static str,
    branch: Option<(usize, &'static str)>,
}

impl Study {
    pub fn lesson(lesson: &Lesson) -> Result<Self, String> {
        Self::new(lesson.name, lesson.tip, lesson.line)
    }

    pub fn custom(line: &str) -> Result<Self, String> {
        Self::new(
            "Custom Line",
            "Before stepping forward, look for checks, captures and threats, then compare your choice with the line.",
            line,
        )
    }

    pub fn pgn(text: &str) -> Result<Self, String> {
        let imported = pgn::parse(text)?;
        if imported.moves.is_empty() && !imported.tags.iter().any(|(key, _)| key == "FEN") {
            return Err("This PGN has no moves or starting position.".into());
        }
        validate(imported.start, imported.moves.iter().copied().map(Ok))?;
        Ok(Self {
            name: "Imported PGN",
            tip: "Step through the main line or try to predict the next move.",
            moves: imported.moves,
            cursor: 0,
            start: imported.start,
            tags: imported.tags,
            result: imported.result,
            branch: None,
        })
    }

    fn new(name: &'static str, tip: &'static str, line: &str) -> Result<Self, String> {
        let start = StartPosition::default();
        let moves = validate(start, uci_moves(line))?;
        if moves.is_empty() {
            return Err("Paste at least one UCI move, such as e2e4.".into());
        }
        Ok(Self {
            name,
            tip,
            moves,
            cursor: 0,
            start,
            tags: Vec::new(),
            result: "*",
            branch: None,
        })
    }

    fn try_branch(&mut self, board: Board, played: ChessMove) -> bool {
        if self.branch.is_some() {
            return false;
        }
        let Some(branch) = BRANCHES.iter().find(|branch| {
            branch.lesson == self.name
                && branch.ply == self.cursor
                && branch.line.split_whitespace().next().and_then(parse_uci) == Some(played)
        }) else {
            return false;
        };
        let start = StartPosition {
            board,
            ..StartPosition::default()
        };
        let Ok(moves) = validate(start, uci_moves(branch.line)) else {
            return false;
        };
        self.moves.truncate(self.cursor);
        self.moves.extend(moves);
        self.branch = Some((self.cursor, branch.tip));
        true
    }

    pub fn display_tip(&self, guessing: bool) -> &'static str {
        if let Some((_, tip)) = self.branch {
            tip
        } else if guessing && self.next().is_some() {
            "Find the next move in the lesson. Play it on the board, or use Reveal Move to continue."
        } else {
            self.tip
        }
    }

    pub fn next(&self) -> Option<ChessMove> {
        self.moves.get(self.cursor).copied()
    }

    pub fn progress(&self) -> String {
        if let Some((start, _)) = self.branch {
            return format!(
                "Branch · {} of {} moves",
                self.cursor - start,
                self.moves.len() - start
            );
        }
        let total = self.moves.len();
        if self.cursor == total {
            format!("Complete · {total} of {total} moves")
        } else {
            format!("{} of {total} moves", self.cursor)
        }
    }
}

fn uci_moves(line: &str) -> impl Iterator<Item = Result<ChessMove, String>> + '_ {
    line.split_whitespace().map(|token| {
        parse_uci(token).ok_or_else(|| format!("({token:.22}): use UCI such as e2e4 or e7e8n."))
    })
}

fn validate(
    start: StartPosition,
    line: impl IntoIterator<Item = Result<ChessMove, String>>,
) -> Result<Vec<ChessMove>, String> {
    let mut board = start.board;
    let mut history = History::with_halfmoves(start.halfmoves);
    let mut draw = history.draw(&board, board.status());
    let mut moves = Vec::new();
    for (index, token) in line.into_iter().enumerate() {
        let number = index + 1;
        if let Some(reason) = draw {
            return Err(format!(
                "Move {number} comes after a draw by {}.",
                reason.reason()
            ));
        }
        let played = token.map_err(|error| format!("Move {number} {error}"))?;
        if !MoveGen::new_legal(&board).any(|legal| legal == played) {
            return Err(format!("Move {number} ({played}) is illegal here."));
        }
        moves.push(played);
        let next = board.make_move_new(played);
        history.record(&board, &next, irreversible(&board, played));
        board = next;
        draw = history.draw(&board, board.status());
    }
    Ok(moves)
}

fn parse_uci(token: &str) -> Option<ChessMove> {
    match token.as_bytes() {
        [b'a'..=b'h', b'1'..=b'8', b'a'..=b'h', b'1'..=b'8']
        | [b'a'..=b'h', b'1'..=b'8', b'a'..=b'h', b'1'..=b'8', b'q' | b'r' | b'b' | b'n'] => {
            token.parse().ok()
        }
        _ => None,
    }
}

#[derive(Default)]
pub struct GameState {
    pub board: Board,
    pub theme: Theme,
    pub selected: Option<Square>,
    pub suggestion: Option<Suggestion>,
    pub study: Option<Study>,
    pub attack: Option<Attack>,
    pub last_move: Option<ChessMove>,
    pub notice: Option<String>,
    history: History,
    draw: Option<AutomaticDraw>,
    claimed: Option<DrawClaim>,
    pub claim_mode: bool,
    pub guessing: bool,
    start: StartPosition,
    tags: Tags,
    record: Vec<ChessMove>,
    ply: usize,
}

impl GameState {
    pub fn reset(&mut self) {
        *self = Self {
            theme: self.theme,
            ..Self::default()
        };
    }

    pub fn load(&mut self, study: Study) {
        self.reset();
        self.start = study.start;
        self.board = self.start.board;
        self.ply = (self.start.fullmove.min(9) as usize - 1) * 2
            + usize::from(self.board.side_to_move() == Color::Black);
        self.history = History::with_halfmoves(self.start.halfmoves);
        self.draw = self.history.draw(&self.board, self.board.status());
        self.tags = study.tags.clone();
        self.study = Some(study);
    }

    pub fn status(&self) -> String {
        if let Some(claim) = self.claimed {
            return format!("Draw claimed · {}", claim.reason());
        }
        let side = match self.board.side_to_move() {
            Color::White => "White",
            Color::Black => "Black",
        };
        match self.board.status() {
            BoardStatus::Checkmate => {
                let winner = if self.board.side_to_move() == Color::White {
                    "Black"
                } else {
                    "White"
                };
                format!("Checkmate · {winner} wins")
            }
            BoardStatus::Stalemate => "Stalemate · Draw".into(),
            BoardStatus::Ongoing if self.draw.is_some() => {
                let reason = self.draw.map_or("", AutomaticDraw::reason);
                format!("Draw · {reason}")
            }
            BoardStatus::Ongoing if *self.board.checkers() != chess::EMPTY => {
                format!("{side} to move · In check")
            }
            BoardStatus::Ongoing => format!("{side} to move"),
        }
    }

    pub fn select(&mut self, square: Square) {
        if self.selected == Some(square) || self.legal_moves().next().is_none() {
            self.selected = None;
        } else if self.board.color_on(square) == Some(self.board.side_to_move()) {
            self.selected = Some(square);
        } else {
            self.selected = None;
        }
    }

    pub fn legal_moves(&self) -> impl Iterator<Item = ChessMove> + '_ {
        MoveGen::new_legal(&self.board).filter(|_| self.draw.is_none() && self.claimed.is_none())
    }

    pub fn next_study_move(&self) -> Option<ChessMove> {
        if self.attack.is_some() || self.claim_mode || self.claimed.is_some() || self.draw.is_some()
        {
            return None;
        }
        self.study.as_ref().and_then(Study::next)
    }

    pub fn input_moves(&self) -> impl Iterator<Item = ChessMove> + '_ {
        self.legal_moves()
            .filter(|&played| !self.claim_mode || self.claim_for(played).is_some())
    }

    fn claim_for(&self, played: ChessMove) -> Option<DrawClaim> {
        if irreversible(&self.board, played) {
            return None;
        }
        let after = self.board.make_move_new(played);
        self.history
            .claim_after(&after)
            .filter(|_| after.status() == BoardStatus::Ongoing)
    }

    pub fn toggle_claim(&mut self) {
        if self.attack.is_some() {
            return;
        }
        if self.claim_mode {
            self.claim_mode = false;
            self.selected = None;
            self.notice = None;
        } else if self.legal_moves().next().is_none() {
            self.notice = Some("This game has already ended.".into());
        } else if let Some(reason) = self.history.claim(&self.board) {
            self.finish_claim(reason);
        } else if self.history.can_claim_after_move()
            && self
                .legal_moves()
                .any(|played| self.claim_for(played).is_some())
        {
            self.claim_mode = true;
            self.selected = None;
            self.suggestion = None;
            self.notice = Some(
                "Select a move that qualifies. The board stays as it is when the claim succeeds."
                    .into(),
            );
        } else {
            self.suggestion = None;
            self.notice = Some("This position has no valid draw claim.".into());
        }
    }

    fn finish_claim(&mut self, reason: DrawClaim) {
        self.claimed = Some(reason);
        self.claim_mode = false;
        self.guessing = false;
        self.suggestion = None;
        self.selected = None;
        self.notice = None;
    }

    pub fn toggle_guess(&mut self) {
        if self.next_study_move().is_some() {
            self.guessing = !self.guessing;
            self.suggestion = None;
            self.notice = None;
        } else {
            self.notice = Some("Load a lesson or game to guess its next move.".into());
        }
    }

    pub fn play_input(&mut self, played: ChessMove) {
        if self.attack.is_some() || !self.input_moves().any(|legal| legal == played) {
            return;
        }
        if self.claim_mode {
            if let Some(reason) = self.claim_for(played) {
                self.finish_claim(reason);
            }
            return;
        }
        if self.guessing && self.study.as_ref().and_then(Study::next) != Some(played) {
            let branched = self
                .study
                .as_mut()
                .is_some_and(|study| study.try_branch(self.board, played));
            if branched {
                self.guessing = false;
                self.play(played);
                self.notice =
                    Some("Alternative line loaded. Use Next Move to see the response.".into());
            } else {
                let candidate = evaluate(&self.board, played, self.ply, &self.history);
                self.suggestion = None;
                self.selected = None;
                self.notice = Some(
                    if let Some(reply) = candidate
                        .reply
                        .filter(|reply| reply.mate || reply.gain >= 100)
                    {
                        format!(
                            "Look at {}. {}",
                            pgn::san(&self.board, played),
                            reply.label(&self.board.make_move_new(played))
                        )
                    } else {
                        "That is a legal alternative. Try the lesson move or choose Reveal Move."
                            .into()
                    },
                );
            }
            return;
        }
        let correct = self.guessing;
        self.play(played);
        if correct {
            self.notice = Some("Correct. You found the lesson move.".into());
        }
    }

    pub fn export_pgn(&self) -> String {
        let result = match self.board.status() {
            BoardStatus::Checkmate if self.board.side_to_move() == Color::White => "0-1",
            BoardStatus::Checkmate => "1-0",
            BoardStatus::Stalemate => "1/2-1/2",
            BoardStatus::Ongoing if self.draw.is_some() || self.claimed.is_some() => "1/2-1/2",
            BoardStatus::Ongoing => self
                .study
                .as_ref()
                .filter(|study| study.next().is_none() && study.branch.is_none())
                .map_or("*", |study| study.result),
        };
        pgn::export(self.start, &self.tags, &self.record, result)
    }

    pub fn play(&mut self, played: ChessMove) {
        if self.attack.is_some() || !self.legal_moves().any(|legal| legal == played) {
            return;
        }
        let captured = captured_square(&self.board, played);
        let follows_study = self.study.as_ref().and_then(Study::next) == Some(played);
        if let Some(study) = &mut self.study {
            if follows_study {
                study.cursor += 1;
            } else {
                self.study = None;
                self.guessing = false;
            }
        }
        let before = self.board;
        self.board = before.make_move_new(played);
        self.history
            .record(&before, &self.board, irreversible(&before, played));
        self.draw = self.history.draw(&self.board, self.board.status());
        self.record.push(played);
        self.ply += 1;
        if self.study.as_ref().and_then(Study::next).is_none() {
            self.guessing = false;
        }
        self.selected = None;
        self.suggestion = None;
        self.last_move = Some(played);
        self.notice = None;
        if captured.is_some() || follows_study {
            self.attack = Some(Attack {
                played,
                captured,
                before,
                started: Instant::now(),
            });
        }
    }

    pub fn suggest(&mut self) {
        if self.claim_mode {
            return;
        }
        let suggestion = self
            .legal_moves()
            .map(|played| evaluate(&self.board, played, self.ply, &self.history))
            .max_by_key(|suggestion| suggestion.score);
        self.suggestion = suggestion;
        self.notice = if self.suggestion.is_none() {
            Some("There are no legal moves in this position.".into())
        } else {
            None
        };
    }
}

fn irreversible(board: &Board, played: ChessMove) -> bool {
    board.piece_on(played.get_source()) == Some(Piece::Pawn)
        || captured_square(board, played).is_some()
}

fn captured_square(board: &Board, played: ChessMove) -> Option<Square> {
    let dest = played.get_dest();
    if board.piece_on(dest).is_some() {
        Some(dest)
    } else if board.piece_on(played.get_source()) == Some(Piece::Pawn)
        && played.get_source().get_file() != dest.get_file()
    {
        board.en_passant()
    } else {
        None
    }
}

fn piece_value(piece: Piece) -> i32 {
    match piece {
        Piece::Pawn => 100,
        Piece::Knight | Piece::Bishop => 320,
        Piece::Rook => 500,
        Piece::Queen => 900,
        Piece::King => 0,
    }
}

fn captured_piece(board: &Board, played: ChessMove) -> Option<Piece> {
    captured_square(board, played).and_then(|square| board.piece_on(square))
}

pub fn piece_name(piece: Piece) -> &'static str {
    match piece {
        Piece::Pawn => "pawn",
        Piece::Knight => "knight",
        Piece::Bishop => "bishop",
        Piece::Rook => "rook",
        Piece::Queen => "queen",
        Piece::King => "king",
    }
}

fn attacks(board: &Board, square: Square, side: Color, piece: Piece) -> BitBoard {
    let occupied = *board.combined();
    match piece {
        Piece::Knight => get_knight_moves(square),
        Piece::Bishop => get_bishop_moves(square, occupied),
        Piece::Rook => get_rook_moves(square, occupied),
        Piece::Queen => get_rook_moves(square, occupied) | get_bishop_moves(square, occupied),
        Piece::Pawn => get_pawn_attacks(square, side, !chess::EMPTY),
        Piece::King => chess::get_king_moves(square),
    }
}

fn material_gain(board: &Board, played: ChessMove) -> i32 {
    let capture = captured_piece(board, played).map_or(0, piece_value);
    let promotion = played
        .get_promotion()
        .map_or(0, |piece| piece_value(piece) - 100);
    capture + promotion
}

pub struct Reply {
    pub played: ChessMove,
    gain: i32,
    mate: bool,
    reason: &'static str,
}

impl Reply {
    pub fn label(&self, board: &Board) -> String {
        format!("Reply {} · {}", pgn::san(board, self.played), self.reason)
    }
}

pub struct Suggestion {
    pub played: ChessMove,
    pub reason: String,
    pub reply: Option<Reply>,
    score: i32,
}

fn evaluate(board: &Board, played: ChessMove, ply: usize, history: &History) -> Suggestion {
    let after = board.make_move_new(played);
    let status = after.status();
    if status == BoardStatus::Checkmate {
        return Suggestion {
            played,
            reason: "Forces checkmate immediately.".into(),
            reply: None,
            score: 100_000,
        };
    }
    if history.would_draw(&after, status, irreversible(board, played)) {
        return Suggestion {
            played,
            reason: if status == BoardStatus::Stalemate {
                "Ends the game in stalemate.".into()
            } else {
                "Ends the game in an automatic draw.".into()
            },
            reply: None,
            // Compare the value of a draw with the current material advantage.
            score: -material_balance(board),
        };
    }

    let side = board.side_to_move();
    let source = played.get_source();
    let dest = played.get_dest();
    let piece = board.piece_on(source).expect("a legal move has a piece");
    let opening = ply < 16;
    let home_rank = side.to_my_backrank();
    let center = [Square::D4, Square::E4, Square::D5, Square::E5]
        .into_iter()
        .fold(chess::EMPTY, |mask, square| {
            mask | BitBoard::from_square(square)
        });
    let weak_square = if side == Color::White {
        Square::F7
    } else {
        Square::F2
    };
    let before_attacks = attacks(board, source, side, piece);
    let after_attacks = attacks(&after, dest, side, played.get_promotion().unwrap_or(piece));
    let control_change =
        (after_attacks & center).popcnt() as i32 - (before_attacks & center).popcnt() as i32;
    let mut score = material_gain(board, played);
    let mut reasons = Vec::new();

    if let Some(victim) = captured_piece(board, played) {
        reasons.push(format!("captures a {}", piece_name(victim)));
    }
    if let Some(promotion) = played.get_promotion() {
        reasons.push(format!("promotes to a {}", piece_name(promotion)));
    }
    if piece == Piece::King
        && source
            .get_file()
            .to_index()
            .abs_diff(dest.get_file().to_index())
            == 2
    {
        score += 75;
        reasons.push("castles to secure the king and activate a rook".into());
    }
    if (center & BitBoard::from_square(dest)) != chess::EMPTY
        && (center & BitBoard::from_square(source)) == chess::EMPTY
    {
        score += 22;
        reasons.push(format!("occupies the center on {dest}"));
    }
    score += 12 * control_change;
    if control_change > 0 {
        reasons.push("adds control of central squares".into());
    }
    if opening && matches!(piece, Piece::Knight | Piece::Bishop) && source.get_rank() == home_rank {
        score += 32;
        reasons.push(format!("develops the {}", piece_name(piece)));
    }
    if opening
        && piece == Piece::Pawn
        && matches!(source.get_file(), chess::File::D | chess::File::E)
        && source.get_rank() == side.to_second_rank()
    {
        score += 20;
        reasons.push("opens lines for the back-rank pieces".into());
    }
    if opening
        && after.color_on(weak_square) == Some(!side)
        && (after_attacks & !before_attacks & BitBoard::from_square(weak_square)) != chess::EMPTY
    {
        score += 12;
        reasons.push(format!("pressures {weak_square} near the king"));
    }
    if *after.checkers() != chess::EMPTY {
        score += 10;
        reasons.push("gives check".into());
    }

    let reply = strongest_reply(&after, center, ply + 1);
    if reply.as_ref().is_some_and(|reply| reply.mate) {
        return Suggestion {
            played,
            reason: "Allows immediate checkmate.".into(),
            score: -90_000 + score,
            reply,
        };
    }
    let reply_loss = reply.as_ref().map_or(0, |reply| reply.gain.max(0));
    score -= reply_loss;

    if reasons.is_empty() {
        reasons.push(if *board.checkers() != chess::EMPTY {
            "gets the king out of check".into()
        } else {
            "keeps immediate material losses low among the legal moves".into()
        });
    }
    // Keep coaching text short enough for the fixed-width panel.
    let mut clauses = reasons.into_iter();
    let first = clauses.next().expect("at least one reason");
    let mut reason = first[..1].to_ascii_uppercase() + &first[1..];
    if let Some(second) = clauses.next() {
        reason.push_str(" and ");
        reason.push_str(&second);
    }
    reason.push('.');
    if reply_loss >= 100 {
        reason.push_str(" The opponent still has a material-winning reply.");
    }
    Suggestion {
        played,
        reason,
        reply,
        score,
    }
}

fn strongest_reply(board: &Board, center: BitBoard, ply: usize) -> Option<Reply> {
    let side = board.side_to_move();
    MoveGen::new_legal(board)
        .map(|played| {
            let after = board.make_move_new(played);
            let checking = *after.checkers() != chess::EMPTY;
            let mate = checking && MoveGen::new_legal(&after).len() == 0;
            let gross = material_gain(board, played);
            // Recaptures are evaluated on the landing square, including after en passant.
            let gain = gross - exchange_gain(&after, played.get_dest(), 3);
            let source = played.get_source();
            let dest = played.get_dest();
            let piece = board.piece_on(source).expect("legal reply has a piece");
            let development = ply < 16
                && matches!(piece, Piece::Knight | Piece::Bishop)
                && source.get_rank() == side.to_my_backrank();
            let central = ((BitBoard::from_square(dest) | attacks(&after, dest, side, piece))
                & center)
                .popcnt() as i32;
            let castles = piece == Piece::King
                && source
                    .get_file()
                    .to_index()
                    .abs_diff(dest.get_file().to_index())
                    == 2;
            let reason = if mate {
                "checkmate"
            } else if gain > 0 {
                "gains material"
            } else if checking {
                "gives check"
            } else if castles {
                "secures the king"
            } else if development {
                "develops a piece"
            } else if central > 0 {
                "contests the center"
            } else {
                "offers a quiet defense"
            };
            let activity = 20 * i32::from(checking)
                + 30 * i32::from(castles)
                + 12 * i32::from(development)
                + 5 * central;
            (
                (mate, gain, activity),
                Reply {
                    played,
                    gain,
                    mate,
                    reason,
                },
            )
        })
        .max_by_key(|(rank, _)| *rank)
        .map(|(_, reply)| reply)
}

fn material_balance(board: &Board) -> i32 {
    let ours = *board.color_combined(board.side_to_move());
    let theirs = *board.color_combined(!board.side_to_move());
    chess::ALL_PIECES
        .into_iter()
        .map(|piece| {
            let squares = *board.pieces(piece);
            ((squares & ours).popcnt() as i32 - (squares & theirs).popcnt() as i32)
                * piece_value(piece)
        })
        .sum()
}

fn exchange_gain(board: &Board, target: Square, depth: u8) -> i32 {
    if depth == 0 {
        return 0;
    }
    let mut replies = MoveGen::new_legal(board);
    replies.set_iterator_mask(BitBoard::from_square(target));
    replies
        .filter(|played| captured_square(board, *played).is_some())
        .map(|played| {
            material_gain(board, played)
                - exchange_gain(&board.make_move_new(played), target, depth - 1)
        })
        .max()
        .unwrap_or(0)
        .max(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lessons::{OPENINGS, TRAPS};

    fn play_tokens(game: &mut GameState, tokens: &[&str]) {
        for token in tokens {
            game.play(token.parse().unwrap());
            game.attack = None;
        }
    }

    #[test]
    fn permits_current_and_announced_threefold_claims() {
        let cycle = ["g1f3", "g8f6", "f3g1", "f6g8"];
        let mut game = GameState::default();
        play_tokens(&mut game, &cycle);
        play_tokens(&mut game, &cycle[..3]);
        game.toggle_claim();
        assert!(game.claim_mode);
        assert_eq!(
            game.input_moves().collect::<Vec<_>>(),
            vec!["f6g8".parse().unwrap()]
        );
        let before = game.board;
        game.play_input("f6g8".parse().unwrap());
        assert_eq!(game.claimed, Some(DrawClaim::Threefold));
        assert_eq!(game.board, before);
        assert!(game.export_pgn().ends_with("1/2-1/2\n"));

        game.reset();
        play_tokens(&mut game, &cycle.repeat(2));
        game.toggle_claim();
        assert_eq!(game.claimed, Some(DrawClaim::Threefold));
    }

    #[test]
    fn claims_fifty_moves_from_the_imported_halfmove_clock() {
        let mut game = GameState::default();
        game.load(Study::pgn("[FEN \"4k3/8/8/8/8/8/8/R3K3 w - - 99 50\"] *").unwrap());
        game.toggle_claim();
        assert!(game.claim_mode);
        game.play_input("a1a2".parse().unwrap());
        assert_eq!(game.claimed, Some(DrawClaim::FiftyMoves));
        assert_eq!(game.board.piece_on(Square::A1), Some(Piece::Rook));
        game.load(Study::pgn("[FEN \"4k3/8/8/8/8/8/8/R3K3 w - - 100 51\"] *").unwrap());
        game.toggle_claim();
        assert_eq!(game.claimed, Some(DrawClaim::FiftyMoves));
    }

    #[test]
    fn every_curated_branch_is_legal_and_replays_after_a_guess() {
        for branch in BRANCHES {
            let lesson = OPENINGS
                .iter()
                .chain(TRAPS)
                .find(|lesson| lesson.name == branch.lesson)
                .unwrap();
            let mut game = GameState::default();
            game.load(Study::lesson(lesson).unwrap());
            for _ in 0..branch.ply {
                game.play(game.next_study_move().unwrap());
                game.attack = None;
            }
            let moves: Vec<_> = uci_moves(branch.line).collect::<Result<_, _>>().unwrap();
            game.toggle_guess();
            game.play_input(moves[0]);
            assert_eq!(
                game.study.as_ref().unwrap().display_tip(false),
                branch.tip,
                "{}",
                branch.lesson
            );
            game.attack = None;
            for played in moves.into_iter().skip(1) {
                assert_eq!(game.next_study_move(), Some(played));
                game.play(played);
                game.attack = None;
            }
            assert!(game.next_study_move().is_none());
        }
    }

    #[test]
    fn incorrect_guess_can_retry_without_losing_the_lesson() {
        let mut game = GameState::default();
        game.load(Study::lesson(&OPENINGS[0]).unwrap());
        game.toggle_guess();
        game.play_input("a2a3".parse().unwrap());
        assert_eq!(game.board, Board::default());
        assert!(game.guessing);
        game.play_input("e2e4".parse().unwrap());
        assert!(game.notice.as_deref().unwrap().starts_with("Correct."));
        assert_eq!(game.study.as_ref().unwrap().cursor, 1);
    }

    #[test]
    fn suggests_a_legal_reply_and_identifies_a_material_winning_response() {
        let mut game = GameState::default();
        game.suggest();
        let suggestion = game.suggestion.unwrap();
        let after = game.board.make_move_new(suggestion.played);
        assert!(MoveGen::new_legal(&after)
            .any(|played| played == suggestion.reply.as_ref().unwrap().played));
        let board = "k3r3/8/8/8/3Q4/8/8/4K3 w - - 0 1".parse().unwrap();
        let suggestion = evaluate(&board, "d4e4".parse().unwrap(), 30, &History::default());
        let reply = suggestion.reply.unwrap();
        assert_eq!(reply.played, "e8e4".parse().unwrap());
        assert!(reply.gain >= 900);
    }

    #[test]
    fn exports_only_the_moves_played_from_an_imported_game() {
        let mut game = GameState::default();
        game.load(Study::pgn("[White \"Ada\"]\n1.e4 e5 2.Nf3 1-0").unwrap());
        game.play("e2e4".parse().unwrap());
        let exported = pgn::parse(&game.export_pgn()).unwrap();
        assert_eq!(exported.moves, vec!["e2e4".parse().unwrap()]);
        assert_eq!(exported.result, "*");
        game.attack = None;
        play_tokens(&mut game, &["e7e5", "g1f3"]);
        assert_eq!(pgn::parse(&game.export_pgn()).unwrap().result, "1-0");
    }

    #[test]
    #[ignore = "Run explicitly in release mode to report hint latency"]
    fn benchmark_hints() {
        for (name, fen) in [
            ("initial", None),
            (
                "busy middlegame",
                Some("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1"),
            ),
            (
                "promotion endgame",
                Some("1r2k3/P7/8/8/8/8/8/4K3 w - - 0 1"),
            ),
        ] {
            let mut game = GameState::default();
            if let Some(fen) = fen {
                game.board = fen.parse().unwrap();
                game.ply = 24;
            }
            let candidates = game.legal_moves().count();
            let mut times = Vec::new();
            for _ in 0..50 {
                let start = Instant::now();
                game.suggest();
                times.push(start.elapsed());
                std::hint::black_box(game.suggestion.as_ref().unwrap());
            }
            times.sort_unstable();
            println!(
                "{name} ({candidates} candidates): median {:?}, p95 {:?}",
                times[25], times[47]
            );
        }
    }

    #[test]
    fn fivefold_repetition_ends_play_and_rejects_extra_study_moves() {
        let mut game = GameState::default();
        let cycle = ["g1f3", "g8f6", "f3g1", "f6g8"];
        for turn in 0..4 {
            assert_eq!(game.draw, None, "premature draw after {turn} cycles");
            for text in cycle {
                game.play(text.parse().unwrap());
            }
        }
        assert_eq!(game.draw, Some(AutomaticDraw::FivefoldRepetition));
        assert!(game.legal_moves().next().is_none());
        game.suggest();
        assert!(game.suggestion.is_none());
        let line = "g1f3 g8f6 f3g1 f6g8 ".repeat(4);
        assert!(Study::custom(&line).is_ok());
        assert!(Study::custom(&(line + "e2e4")).is_err());
        game.reset();
        assert_eq!(game.legal_moves().count(), 20);
    }

    #[test]
    fn exchange_can_decline_a_recapture_that_loses_more_material() {
        let board: Board = "3q3k/3r4/8/8/3P4/8/8/K2Q4 b - - 0 1".parse().unwrap();
        assert_eq!(exchange_gain(&board, Square::D4, 3), 100);
    }

    #[test]
    fn every_lesson_can_be_played_in_order() {
        for lesson in OPENINGS.iter().chain(TRAPS) {
            let study =
                Study::lesson(lesson).unwrap_or_else(|error| panic!("{}: {error}", lesson.name));
            let moves = study.moves.len();
            let mut game = GameState::default();
            game.load(study);
            for _ in 0..moves {
                let played = game.study.as_ref().and_then(Study::next).unwrap();
                game.play(played);
                assert!(game.attack.take().is_some(), "{}", lesson.name);
            }
            assert_eq!(game.study.as_ref().unwrap().cursor, moves);
            if matches!(
                lesson.name,
                "Scholar's Mate"
                    | "Legal's Mate"
                    | "Blackburne Shilling"
                    | "Stafford Gambit"
                    | "Budapest Trap"
                    | "Englund Gambit"
            ) {
                assert_eq!(
                    game.board.status(),
                    BoardStatus::Checkmate,
                    "{}",
                    lesson.name
                );
            }
        }
    }

    #[test]
    fn custom_lines_reject_invalid_moves_and_accept_underpromotion() {
        for input in ["", "é2e4", "e2e4q", "e2e5", "e2e4 e7e5 e4e6"] {
            assert!(Study::custom(input).is_err(), "{input}");
        }
        let lasker = TRAPS
            .iter()
            .find(|lesson| lesson.name == "Lasker Trap")
            .unwrap();
        assert!(Study::custom(&lasker.line.replace(' ', "\n")).is_ok());
    }

    #[test]
    fn en_passant_animates_the_actual_captured_square() {
        let mut game = GameState::default();
        for text in ["e2e4", "a7a6", "e4e5", "d7d5", "e5d6"] {
            game.play(text.parse().unwrap());
        }
        let attack = game.attack.unwrap();
        assert_eq!(attack.captured, Some(Square::D5));
        assert_eq!(attack.before.piece_on(Square::D5), Some(Piece::Pawn));
        assert_eq!(game.board.piece_on(Square::D5), None);
        assert_eq!(game.board.piece_on(Square::D6), Some(Piece::Pawn));
    }

    #[test]
    fn capture_promotion_keeps_the_original_pawn_for_the_animation() {
        let mut game = GameState {
            board: "1r2k3/P7/8/8/8/8/8/4K3 w - - 0 1".parse().unwrap(),
            ..GameState::default()
        };
        game.play("a7b8n".parse().unwrap());
        let attack = game.attack.unwrap();
        assert_eq!(attack.before.piece_on(Square::A7), Some(Piece::Pawn));
        assert_eq!(attack.before.piece_on(Square::B8), Some(Piece::Rook));
        assert_eq!(game.board.piece_on(Square::B8), Some(Piece::Knight));
    }

    #[test]
    fn suggestion_prefers_mate_to_material() {
        let mut game = GameState::default();
        for text in ["e2e4", "e7e5", "f1c4", "b8c6", "d1h5", "g8f6"] {
            game.play(text.parse().unwrap());
        }
        game.suggest();
        assert_eq!(game.suggestion.unwrap().played, "h5f7".parse().unwrap());
    }
}
