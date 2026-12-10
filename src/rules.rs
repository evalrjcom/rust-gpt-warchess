use chess::{BitBoard, Board, BoardBuilder, BoardStatus, MoveGen, Piece};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AutomaticDraw {
    InsufficientMaterial,
    FivefoldRepetition,
    SeventyFiveMoves,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DrawClaim {
    Threefold,
    FiftyMoves,
}

impl DrawClaim {
    pub fn reason(self) -> &'static str {
        match self {
            Self::Threefold => "threefold repetition",
            Self::FiftyMoves => "50-move rule",
        }
    }
}

impl AutomaticDraw {
    pub fn reason(self) -> &'static str {
        match self {
            Self::InsufficientMaterial => "insufficient material",
            Self::FivefoldRepetition => "fivefold repetition",
            Self::SeventyFiveMoves => "75-move rule",
        }
    }
}

#[derive(Default)]
pub struct History {
    positions: HashMap<Board, u8>,
    quiet_plies: u16,
}

impl History {
    pub fn with_halfmoves(quiet_plies: u16) -> Self {
        Self {
            quiet_plies,
            ..Self::default()
        }
    }

    pub fn claim(&self, board: &Board) -> Option<DrawClaim> {
        if self.visits(board) >= 3 {
            Some(DrawClaim::Threefold)
        } else if self.quiet_plies >= 100 {
            Some(DrawClaim::FiftyMoves)
        } else {
            None
        }
    }

    pub fn claim_after(&self, after: &Board) -> Option<DrawClaim> {
        // Only call for a legal move that neither captures nor moves a pawn.
        if self.visits(after) >= 2 {
            Some(DrawClaim::Threefold)
        } else if self.quiet_plies >= 99 {
            Some(DrawClaim::FiftyMoves)
        } else {
            None
        }
    }

    pub fn can_claim_after_move(&self) -> bool {
        self.quiet_plies >= 99 || self.positions.values().any(|&visits| visits >= 2)
    }

    fn visits(&self, board: &Board) -> u8 {
        self.positions
            .get(&repetition_key(board))
            .copied()
            .unwrap_or(0)
    }

    pub fn record(&mut self, before: &Board, after: &Board, irreversible: bool) {
        let after = repetition_key(after);
        if irreversible {
            // A capture or pawn move makes every earlier position unreachable.
            self.quiet_plies = 0;
            self.positions.clear();
        } else {
            self.quiet_plies = self.quiet_plies.saturating_add(1);
            if self.positions.is_empty() {
                self.positions.insert(repetition_key(before), 1);
            }
        }
        let visits = self.positions.entry(after).or_default();
        *visits = visits.saturating_add(1);
    }

    pub fn draw(&self, board: &Board, status: BoardStatus) -> Option<AutomaticDraw> {
        if status != BoardStatus::Ongoing {
            return None;
        }
        if insufficient_material(board) {
            Some(AutomaticDraw::InsufficientMaterial)
        } else if self.quiet_plies >= 150 {
            Some(AutomaticDraw::SeventyFiveMoves)
        } else if self.visits(board) >= 5 {
            Some(AutomaticDraw::FivefoldRepetition)
        } else {
            None
        }
    }

    pub fn would_draw(&self, after: &Board, status: BoardStatus, irreversible: bool) -> bool {
        if status != BoardStatus::Ongoing {
            return status == BoardStatus::Stalemate;
        }
        insufficient_material(after)
            || (!irreversible && (self.quiet_plies >= 149 || self.visits(after) >= 4))
    }
}

fn repetition_key(board: &Board) -> Board {
    let Some(pawn) = board.en_passant() else {
        return *board;
    };
    let Some(target) = pawn.forward(board.side_to_move()) else {
        return *board;
    };
    if MoveGen::new_legal(board).any(|played| {
        played.get_dest() == target
            && played.get_source().get_file() != target.get_file()
            && board.piece_on(played.get_source()) == Some(Piece::Pawn)
    }) {
        return *board;
    }
    // chess retains an en passant marker for adjacent pawns, even a pinned pawn.
    // Repetition only distinguishes that marker when the capture is legal.
    let mut builder = BoardBuilder::from(board);
    builder.en_passant(None);
    Board::try_from(&builder).unwrap_or(*board)
}

fn insufficient_material(board: &Board) -> bool {
    if [Piece::Pawn, Piece::Rook, Piece::Queen]
        .into_iter()
        .any(|piece| *board.pieces(piece) != chess::EMPTY)
    {
        return false;
    }
    let bishops = *board.pieces(Piece::Bishop);
    let knights = *board.pieces(Piece::Knight);
    let light_squares = BitBoard(0x55aa_55aa_55aa_55aa);
    (bishops | knights).popcnt() <= 1
        || (knights == chess::EMPTY
            && ((bishops & light_squares) == chess::EMPTY
                || (bishops & !light_squares) == chess::EMPTY))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_pinned_en_passant_for_repetition_but_keeps_legal_en_passant() {
        let pinned: Board = "k3r3/8/8/3pP3/8/8/8/4K3 w - d6 0 1".parse().unwrap();
        let no_ep: Board = "k3r3/8/8/3pP3/8/8/8/4K3 w - - 0 1".parse().unwrap();
        let free: Board = "k7/8/8/3pP3/8/8/8/4K3 w - d6 0 1".parse().unwrap();

        assert!(pinned.en_passant().is_some());
        assert_eq!(repetition_key(&pinned), no_ep);
        assert_eq!(repetition_key(&free), free);
    }

    #[test]
    fn distinguishes_dead_material_from_possible_mates() {
        for fen in [
            "4k3/8/8/8/8/8/8/2B1K3 w - - 0 1",
            "4k3/8/8/8/5b2/8/8/2B1K3 w - - 0 1",
            "4k3/8/8/8/8/8/8/2N1K3 w - - 0 1",
            "4k3/8/8/8/8/8/8/4K3 w - - 0 1",
        ] {
            assert!(insufficient_material(&fen.parse().unwrap()), "{fen}");
        }
        for fen in [
            "4k3/8/8/8/6b1/8/8/2B1K3 w - - 0 1",
            "4k3/8/8/8/8/8/8/1N2K1N1 w - - 0 1",
        ] {
            assert!(!insufficient_material(&fen.parse().unwrap()), "{fen}");
        }
    }

    #[test]
    fn quiet_move_limit_resets_and_checkmate_has_priority() {
        let mut history = History {
            quiet_plies: 149,
            ..History::default()
        };
        let board = Board::default();
        let quiet = board.make_move_new("g1f3".parse().unwrap());
        assert!(history.would_draw(&quiet, BoardStatus::Ongoing, false));
        history.record(&board, &quiet, false);
        assert_eq!(
            history.draw(&quiet, BoardStatus::Ongoing),
            Some(AutomaticDraw::SeventyFiveMoves)
        );
        assert_eq!(history.draw(&quiet, BoardStatus::Checkmate), None);

        let pawn_move = quiet.make_move_new("e7e5".parse().unwrap());
        history.record(&quiet, &pawn_move, true);
        assert_eq!(history.draw(&pawn_move, BoardStatus::Ongoing), None);
    }
}
