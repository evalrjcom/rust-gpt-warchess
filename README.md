# War Chess Trainer

`rust-grok-warchess` is a desktop chess trainer for practicing openings and recognizing tactical traps. The board enforces legal moves, including castling, en passant and all four promotion choices.

Play stops on checkmate, stalemate, fivefold repetition, the 75-move rule, and common insufficient-material positions. **Claim Draw** handles threefold repetition and the 50-move rule. If the position qualifies only after an intended move, select one of the highlighted moves to claim the draw with the pieces still in place.

- **Play** by selecting a piece and clicking a blue target. The green outline marks the selected piece.
- **Best Move** marks a suggested move in gold and explains why. The coach weighs captures, central control, development, king safety and pressure on f7 or f2. It also shows the opponent's strongest reply found by the heuristic.
- **Study** eight opening strategies and 14 traps. Use **Next Move** to watch the lesson or enable **Guess the Move** to play it yourself. Some alternatives open a coached branch. Choose the lesson again to restart its main line. **Load Moves** accepts a space- or newline-separated UCI line, such as `e2e4 e7e5 g1f3`. Include a suffix for promotion, such as `e7e8n`.
- **Import PGN** loads one standard-chess game, including custom FEN starting positions. The trainer replays its main line and skips comments and variations. **Export PGN** writes the moves played so far, using standard algebraic notation and preserving game tags.
- **Theme** cycles through Military, Classic, and Robots. Military uses 3D-rendered vehicles with missile effects. Classic uses 3D-rendered Staunton pieces on a wood-toned board. Robots uses 3D-rendered anime-style mechs with laser effects. All three animate captures and lesson moves.
- **Captures** play as a short sequence. Military vehicles launch a missile and advance through the blast. Robots charge a laser and move in after a digital burst. Classic pieces glide into contact with a gold ripple. The next move is available when the sequence ends.

## Run from source

Use current stable Rust, plus `curl` and `tar` for the bundled FLTK archive. On Debian or Ubuntu, install the desktop development libraries first.

```sh
sudo apt-get install build-essential curl libx11-dev libxext-dev libxinerama-dev \
  libxcursor-dev libxrender-dev libxfixes-dev libxft-dev libfontconfig1-dev \
  libpango1.0-dev libcairo2-dev
cargo run --release --locked
```

On Windows, use an MSYS2 **MINGW64** shell with `mingw-w64-x86_64-gcc` installed and Cargo on `PATH`.

```sh
rustup target add x86_64-pc-windows-gnu
cargo run --release --locked --target x86_64-pc-windows-gnu
```

Run `cargo test --locked` on Linux to verify lesson legality, special moves and the hint scorer.

```sh
cargo test --release --locked benchmark_hints -- --ignored --nocapture
```

The benchmark reports median and 95th-percentile hint latency for the starting position, a busy middlegame, and a promotion endgame.

## Releases

Pull requests run Linux and Windows builds and tests. Pushing a `v*` tag also attaches two x86-64 executables to its GitHub Release. Both link the bundled FLTK archives statically. The Windows executable uses Windows system DLLs and bundles the MinGW runtime. The Linux executable uses the host's glibc, X11, Pango and Cairo libraries and runs under X11 or XWayland. Mark the Linux download executable with `chmod +x rust-grok-warchess-linux-x86_64`.

## Piece artwork

In the Military set, the scout vehicle is a pawn, the fighter is a knight, the helicopter is a bishop, the battle tank is a rook, the bomber is a queen, and the radar command vehicle is a king. Letter badges identify each piece during play.

In the Robots set, the pawn is a scout mech, the knight has jump fins, the bishop carries a signal staff, the rook has tower shields, the queen has swept wings, and the king has a command crest. White uses blue and pearl armor, and Black uses violet armor.

The executable embeds the rendered art. To edit the models and regenerate the textures, use Blender 4.3 or later and Python with Pillow, then run `python3 tools/render_pieces.py` from the repository root. Add `robots`, `military`, or `classic` to regenerate just that set.

## Roadmap

PGN annotation and variation editing.
