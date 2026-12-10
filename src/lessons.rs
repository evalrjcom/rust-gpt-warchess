pub struct Lesson {
    pub name: &'static str,
    pub line: &'static str,
    pub tip: &'static str,
}

pub const OPENINGS: &[Lesson] = &[
    Lesson {
        name: "Italian",
        line: "e2e4 e7e5 g1f3 b8c6 f1c4 f8c5 c2c3 g8f6 d2d3 d7d6 e1g1",
        tip: "The bishop eyes f7, while c3 prepares a later d4 and castling lets White challenge the center with the king safe.",
    },
    Lesson {
        name: "Sicilian",
        line: "e2e4 c7c5 g1f3 d7d6 d2d4 c5d4 f3d4 g8f6 b1c3 a7a6",
        tip: "In the Open Sicilian, Black trades a flank pawn for White's d-pawn and can use the half-open c-file for counterplay.",
    },
    Lesson {
        name: "Queen's Gambit",
        line: "d2d4 d7d5 c2c4 e7e6 b1c3 g8f6 c1g5 f8e7 e2e3 e8g8",
        tip: "White's c-pawn challenges d5, while Black supports the center with e6 and prepares to free the position with ...c5.",
    },
    Lesson {
        name: "King's Indian",
        line: "d2d4 g8f6 c2c4 g7g6 b1c3 f8g7 e2e4 d7d6 g1f3 e8g8 f1e2 e7e5",
        tip: "Black castles behind the fianchettoed bishop and strikes with ...e5 to challenge the broad pawn center White was allowed to build.",
    },
    Lesson {
        name: "French",
        line: "e2e4 e7e6 d2d4 d7d5 e4e5 c7c5 c2c3 b8c6 g1f3 d8b6",
        tip: "Attack the base of White's pawn chain on d4 with ...c5 and ...Qb6 before White can consolidate the space advantage.",
    },
    Lesson {
        name: "Ruy Lopez",
        line: "e2e4 e7e5 g1f3 b8c6 f1b5 a7a6 b5a4 g8f6 e1g1 f8e7 f1e1",
        tip: "Bb5 pressures the knight defending e5, and Re1 reinforces e4 before White prepares a central break with c3 and d4.",
    },
    Lesson {
        name: "Caro-Kann",
        line: "e2e4 c7c6 d2d4 d7d5 e4e5 c8f5 g1f3 e7e6 f1e2 c6c5",
        tip: "Develop the light-squared bishop to f5 before playing ...e6, then use ...c5 to challenge the base of White's pawn chain.",
    },
    Lesson {
        name: "London",
        line: "d2d4 d7d5 g1f3 g8f6 c1f4 c7c5 e2e3 b8c6 c2c3",
        tip: "Bring the dark-squared bishop outside the pawn chain before e3, then use c3 to keep d4 secure against ...c5.",
    },
];

pub const TRAPS: &[Lesson] = &[
    Lesson {
        name: "Scholar's Mate",
        line: "e2e4 e7e5 f1c4 b8c6 d1h5 g8f6 h5f7",
        tip: "The queen and bishop combine on f7, so meet Qh5 with ...g6 once e5 is defended instead of attacking the queen with ...Nf6.",
    },
    Lesson {
        name: "Fried Liver",
        line: "e2e4 e7e5 g1f3 b8c6 f1c4 g8f6 f3g5 d7d5 e4d5 f6d5 g5f7 e8f7 d1f3 f7e6 b1c3",
        tip: "Nxf7 draws the king into the center and Qf3 checks with tempo, so after exd5 consider ...Na5 to drive the bishop away.",
    },
    Lesson {
        name: "Legal's Mate",
        line: "e2e4 e7e5 g1f3 b8c6 f1c4 d7d6 b1c3 c8g4 h2h3 g4h5 f3e5 h5d1 c4f7 e8e7 c3d5",
        tip: "Check whether a pin is absolute before trusting it, because here taking the queen allows Bxf7+ and Nd5 mate.",
    },
    Lesson {
        name: "Blackburne Shilling",
        line: "e2e4 e7e5 g1f3 b8c6 f1c4 c6d4 f3e5 d8g5 e5f7 g5g2 h1f1 g2e4 c4e2 d4f3",
        tip: "When ...Nd4 invites Nxe5, trade knights with Nxd4 to avoid ...Qg5 and the smothered mate on f3.",
    },
    Lesson {
        name: "Elephant Trap",
        line: "d2d4 d7d5 c2c4 e7e6 b1c3 g8f6 c1g5 b8d7 c4d5 e6d5 c3d5 f6d5 g5d8 f8b4 d1d2 b4d2 e1d2 e8d8",
        tip: "The f6 knight can move despite the pin to the queen, because ...Bb4+ forces White to give back the queen and lose a piece.",
    },
    Lesson {
        name: "Lasker Trap",
        line: "d2d4 d7d5 c2c4 e7e5 d4e5 d5d4 e2e3 f8b4 c1d2 d4e3 d2b4 e3f2 e1e2 f2g1n h1g1 c8g4 e2e1 d8d1",
        tip: "In the Albin, avoid opening the e-file with e3 while the king is exposed, since Black's d-pawn can underpromote to a knight with check.",
    },
    Lesson {
        name: "Damiano Trap",
        line: "e2e4 e7e5 g1f3 f7f6 f3e5 f6e5 d1h5 g7g6 h5e5 d8e7 e5h8",
        tip: "Moving the f-pawn opens the h5–e8 diagonal, so defend e5 with ...Nc6 rather than inviting Nxe5 and Qh5+.",
    },
    Lesson {
        name: "Stafford Gambit",
        line: "e2e4 e7e5 g1f3 g8f6 f3e5 b8c6 e5c6 d7c6 d2d3 f8c5 c1g5 f6e4 g5d8 c5f2 e1e2 c8g4",
        tip: "The queen on d8 is bait once ...Nxe4 opens the line to f2, so look for ...Bxf2+ and ...Bg4 mate before taking it.",
    },
    Lesson {
        name: "Fishing Pole",
        line: "e2e4 e7e5 g1f3 b8c6 f1b5 g8f6 e1g1 f6g4 h2h3 h7h5 h3g4 h5g4 f3h2 d8h4 f1e1 h4h2 g1f1 c6d4",
        tip: "Leave the knight on g4 alone after ...h5, because taking it opens the h-file for Black's rook and queen.",
    },
    Lesson {
        name: "Noah's Ark",
        line: "e2e4 e7e5 g1f3 b8c6 f1b5 a7a6 b5a4 d7d6 d2d4 b7b5 a4b3 c6d4 f3d4 e5d4 d1d4 c7c5 d4d5 c8e6 d5c6 e6d7 c6d5 c5c4",
        tip: "Before grabbing the d4 pawn with the queen, see how ...c5 and ...c4 can trap the bishop on b3.",
    },
    Lesson {
        name: "Traxler Counter",
        line: "e2e4 e7e5 g1f3 b8c6 f1c4 g8f6 f3g5 f8c5 g5f7 c5f2 e1f2 f6e4 f2g1 d8h4",
        tip: "Against ...Bc5, taking on f7 with the knight permits ...Bxf2+ and a king hunt, while Bxf7+ keeps the initiative with a check.",
    },
    Lesson {
        name: "Cambridge Springs",
        line: "d2d4 d7d5 c2c4 e7e6 b1c3 g8f6 c1g5 b8d7 e2e3 c7c6 g1f3 d8a5 f1d3 f6e4 e1g1 e4g5 f3g5 d5c4",
        tip: "After ...Qa5, account for the queen's reach along the fifth rank, as ...dxc4 exposes the knight on g5 while attacking Bd3.",
    },
    Lesson {
        name: "Budapest Trap",
        line: "d2d4 g8f6 c2c4 e7e5 d4e5 f6g4 c1f4 b8c6 g1f3 f8b4 b1d2 d8e7 a2a3 g4e5 a3b4 e5d3",
        tip: "Before taking on b4, check whether the e-pawn can capture on d3, since ...Qe7 pins it and allows ...Nd3 mate.",
    },
    Lesson {
        name: "Englund Gambit",
        line: "d2d4 e7e5 d4e5 b8c6 g1f3 d8e7 c1f4 e7b4 f4d2 b4b2 d2c3 f8b4 d1d2 b4c3 d2c3 b2c1",
        tip: "Once Black's queen reaches b2, calculate the back-rank check on c1 before trying to trap it with Bc3 and Qd2.",
    },
];

pub struct LessonBranch {
    pub lesson: &'static str,
    pub ply: usize,
    // The first move is the learner's choice. The rest shows the consequence.
    pub line: &'static str,
    pub tip: &'static str,
}

pub const BRANCHES: &[LessonBranch] = &[
    LessonBranch {
        lesson: "Scholar's Mate",
        ply: 5,
        line: "g7g6 h5f3 g8f6",
        tip: "Good defense. ...g6 attacks the queen. If she switches to f3, ...Nf6 closes the renewed route to f7.",
    },
    LessonBranch {
        lesson: "Fried Liver",
        ply: 8,
        line: "g5f7 e8f7 e4d5",
        tip: "Nxf7 is premature. The d5 pawn blocks the bishop's diagonal, so Black can take the knight while the queen is still home.",
    },
    LessonBranch {
        lesson: "Legal's Mate",
        ply: 11,
        line: "d6e5 d1h5 g7g6 h5e5",
        tip: "Taking the knight avoids the mating net. White can take the bishop and regain the pawn, but Black has escaped the trap.",
    },
    LessonBranch {
        lesson: "Queen's Gambit",
        ply: 3,
        line: "d5c4 e2e3 g8f6 f1c4",
        tip: "Black accepts the gambit. White opens the bishop's diagonal and recovers c4 while developing a piece.",
    },
    LessonBranch {
        lesson: "Italian",
        ply: 6,
        line: "e1g1 g8f6 d2d3",
        tip: "Castling is a sound alternative. White trades the immediate c3 preparation for king safety and supports e4 with d3.",
    },
    LessonBranch {
        lesson: "Budapest Trap",
        ply: 14,
        line: "e2e3 b4d2 d1d2",
        tip: "e3 avoids the trap. White keeps the a-pawn on a3 and can recapture on d2 with the queen after Black trades the bishop.",
    },
];
