#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod effects;
mod game;
mod lessons;
mod pgn;
mod pieces;
mod render;
mod rules;

use chess::{Piece, Square};
use fltk::{
    app,
    button::Button,
    dialog::{FileDialog, FileDialogAction, FileDialogOptions, FileDialogType},
    enums::{Align, Color, Event, Font, FrameType},
    frame::Frame,
    group::Flex,
    input::MultilineInput,
    prelude::*,
    window::Window,
};
use game::{piece_name, GameState, Study};
use lessons::{Lesson, OPENINGS, TRAPS};
use pieces::PieceArt;
use render::{BoardLayout, BACKGROUND, BORDER, GOLD, MUTED, SURFACE, TEXT};
use std::{
    cell::{Cell, RefCell},
    fs,
    path::PathBuf,
    rc::Rc,
};

#[derive(Clone, Copy)]
enum Action {
    Theme,
    Next,
    Suggest,
    Reset,
    Custom,
    ImportPgn,
    ExportPgn,
    Guess,
    Claim,
    Lesson(&'static Lesson),
    Square(Square),
}

struct View {
    board: Frame,
    coach: Frame,
    next: Button,
    guess: Button,
    claim: Button,
    theme: Button,
    lessons: Vec<(&'static Lesson, Button)>,
}

impl View {
    fn refresh(&mut self, game: &GameState) {
        self.theme.set_label(game.theme.button_label());
        self.next.set_label(if game.guessing {
            "Reveal Move"
        } else {
            "Next Move"
        });
        self.guess.set_label(if game.guessing {
            "Guess Mode: On"
        } else {
            "Guess the Move"
        });
        self.claim.set_label(if game.claim_mode {
            "Cancel Claim"
        } else {
            "Claim Draw"
        });
        if game.next_study_move().is_some() {
            self.next.activate();
        } else {
            self.next.deactivate();
        }
        for (lesson, button) in &mut self.lessons {
            let selected = game
                .study
                .as_ref()
                .is_some_and(|study| lesson.name == study.name);
            button.set_color(if selected { BORDER } else { SURFACE });
            button.set_label_color(if selected { GOLD } else { TEXT });
        }
        self.board.redraw();
        self.coach.redraw();
    }
}

fn main() -> Result<(), fltk::prelude::FltkError> {
    let app = app::App::default().with_scheme(app::Scheme::Gtk);
    app::set_visible_focus(true);
    #[cfg(target_os = "linux")]
    {
        app::set_option(app::Option::FnfcUsesGtk, false);
        app::set_option(app::Option::FnfcUsesZenity, false);
    }
    let state = Rc::new(RefCell::new(GameState::default()));
    let (sender, receiver) = app::channel::<Action>();
    let (mut window, mut view) = build_window(&state, sender, PieceArt::new()?);
    view.refresh(&state.borrow());
    window.show();

    while window.shown() {
        let animating = state.borrow().attack.is_some();
        // FLTK's boxed timeout callbacks retain their captures after firing.
        // Use the event loop as the frame clock and block normally when idle.
        if animating {
            app::wait_for(0.016)?;
        } else if !app.wait() {
            break;
        }
        if !window.shown() {
            break;
        }

        if animating {
            let mut game = state.borrow_mut();
            if game
                .attack
                .as_ref()
                .is_some_and(|attack| attack.progress() >= 1.0)
            {
                game.attack = None;
                view.refresh(&game);
            } else {
                view.board.redraw();
            }
        }
        while window.shown() {
            let Some(action) = receiver.recv() else {
                break;
            };
            handle_action(action, &state, &mut view);
        }
    }
    Ok(())
}

fn build_window(
    state: &Rc<RefCell<GameState>>,
    sender: app::Sender<Action>,
    mut art: PieceArt,
) -> (Window, View) {
    let mut window = Window::default()
        .with_size(1060, 901)
        .with_label("War Chess Trainer")
        .center_screen();
    window.set_color(BACKGROUND);
    window.size_range(890, 734, 0, 0);

    let mut layout = Flex::default_fill().column();
    layout.set_margins(22, 13, 22, 16);
    layout.set_pad(7);
    let title = heading("War Chess Trainer", 28, TEXT);
    layout.fixed(&title, 41);

    let mut toolbar = Flex::default().row();
    toolbar.set_pad(8);
    let mut theme = action_button("Theme · Military", Action::Theme, sender);
    theme.set_tooltip("Switch between Military, Classic, and Robots");
    let next = action_button("Next Move", Action::Next, sender);
    let mut suggest = action_button("Best Move", Action::Suggest, sender);
    suggest.set_color(GOLD);
    suggest.set_label_color(BACKGROUND);
    suggest.set_selection_color(Color::from_rgb(217, 179, 98));
    action_button("Reset", Action::Reset, sender);
    action_button("Load Moves", Action::Custom, sender);
    toolbar.end();
    layout.fixed(&toolbar, 36);

    let mut study_controls = Flex::default().row();
    study_controls.set_pad(8);
    let guess = action_button("Guess the Move", Action::Guess, sender);
    let claim = action_button("Claim Draw", Action::Claim, sender);
    action_button("Import PGN", Action::ImportPgn, sender);
    action_button("Export PGN", Action::ExportPgn, sender);
    study_controls.end();
    layout.fixed(&study_controls, 32);

    let mut lesson_buttons = Vec::new();
    let openings = heading("OPENING STRATEGIES", 11, MUTED);
    layout.fixed(&openings, 18);
    let row = lesson_row(OPENINGS, sender, &mut lesson_buttons);
    layout.fixed(&row, 31);

    let traps = heading("STUDY TRAPS", 11, MUTED);
    layout.fixed(&traps, 18);
    for lessons in TRAPS.chunks(7) {
        let row = lesson_row(lessons, sender, &mut lesson_buttons);
        layout.fixed(&row, 31);
    }

    let mut body = Flex::default().row();
    body.set_pad(15);
    let mut board = Frame::default();
    let mut coach = Frame::default();
    body.fixed(&coach, 282);
    body.end();
    layout.end();
    window.resizable(&layout);
    window.end();
    layout.recalc();

    let board_state = Rc::clone(state);
    board.draw(move |frame| render::draw_board(frame, &board_state.borrow(), &mut art));
    let coach_state = Rc::clone(state);
    coach.draw(move |frame| render::draw_coach(frame, &coach_state.borrow()));
    board.handle(move |frame, event| {
        if event == Event::Push && app::event_mouse_button() == app::MouseButton::Left {
            if let Some(square) = BoardLayout::new(frame).square_at(app::event_x(), app::event_y())
            {
                sender.send(Action::Square(square));
            }
            return true;
        }
        false
    });

    (
        window,
        View {
            board,
            coach,
            next,
            guess,
            claim,
            theme,
            lessons: lesson_buttons,
        },
    )
}

fn heading(title: &str, size: i32, color: Color) -> Frame {
    let mut frame = Frame::default().with_label(title);
    frame.set_label_font(Font::HelveticaBold);
    frame.set_label_size(size);
    frame.set_label_color(color);
    frame.set_align(Align::Left | Align::Inside);
    frame
}

fn button(label: &str, font_size: i32) -> Button {
    let mut button = Button::default().with_label(label);
    button.set_frame(FrameType::RFlatBox);
    button.set_down_frame(FrameType::RFlatBox);
    button.set_color(SURFACE);
    button.set_selection_color(BORDER);
    button.set_label_font(Font::HelveticaBold);
    button.set_label_size(font_size);
    button.set_label_color(TEXT);
    button
}

fn action_button(label: &str, action: Action, sender: app::Sender<Action>) -> Button {
    let mut button = button(label, 13);
    button.emit(sender, action);
    button
}

fn lesson_row(
    lessons: &'static [Lesson],
    sender: app::Sender<Action>,
    buttons: &mut Vec<(&'static Lesson, Button)>,
) -> Flex {
    let mut row = Flex::default().row();
    row.set_pad(5);
    for lesson in lessons {
        let mut button = button(lesson.name, 11);
        button.emit(sender, Action::Lesson(lesson));
        buttons.push((lesson, button));
    }
    row.end();
    row
}

fn handle_action(action: Action, state: &Rc<RefCell<GameState>>, view: &mut View) {
    match action {
        Action::Guess => state.borrow_mut().toggle_guess(),
        Action::Claim => state.borrow_mut().toggle_claim(),
        Action::ImportPgn | Action::ExportPgn => {
            state.borrow_mut().attack = None;
            view.refresh(&state.borrow());
            let result = if matches!(action, Action::ImportPgn) {
                import_pgn(state)
            } else {
                export_pgn(state)
            };
            if let Err(message) = result {
                let mut game = state.borrow_mut();
                game.suggestion = None;
                game.notice = Some(message);
            }
        }
        Action::Theme => state.borrow_mut().theme.toggle(),
        Action::Next => {
            let mut game = state.borrow_mut();
            if let Some(next) = game.next_study_move() {
                game.play(next);
            }
        }
        Action::Suggest => state.borrow_mut().suggest(),
        Action::Reset => state.borrow_mut().reset(),
        Action::Custom => {
            // The modal uses its own event loop. Settle the already-committed move first.
            state.borrow_mut().attack = None;
            view.refresh(&state.borrow());
            if let Some(study) = custom_line_dialog() {
                state.borrow_mut().load(study);
            }
        }
        Action::Lesson(lesson) => match Study::lesson(lesson) {
            Ok(study) => state.borrow_mut().load(study),
            Err(error) => {
                let mut game = state.borrow_mut();
                game.suggestion = None;
                game.notice = Some(error);
            }
        },
        Action::Square(square) => click_square(state, square),
    }
    view.refresh(&state.borrow());
}

fn click_square(state: &Rc<RefCell<GameState>>, square: Square) {
    let candidates = {
        let game = state.borrow();
        if game.attack.is_some() {
            return;
        }
        game.selected.map_or_else(Vec::new, |from| {
            game.input_moves()
                .filter(|played| played.get_source() == from && played.get_dest() == square)
                .collect::<Vec<_>>()
        })
    };
    let played = match candidates.as_slice() {
        [] => {
            state.borrow_mut().select(square);
            None
        }
        [only] => Some(*only),
        _ => promotion_dialog().and_then(|piece| {
            candidates
                .into_iter()
                .find(|played| played.get_promotion() == Some(piece))
        }),
    };
    if let Some(played) = played {
        state.borrow_mut().play_input(played);
    }
}

fn choose_pgn(save: bool) -> Result<Option<PathBuf>, String> {
    let kind = if save {
        FileDialogType::BrowseSaveFile
    } else {
        FileDialogType::BrowseFile
    };
    let mut dialog = FileDialog::new(kind);
    dialog.set_filter("Chess games\t*.pgn");
    if save {
        dialog.set_title("Export PGN");
        dialog.set_preset_file("war-chess.pgn");
        dialog.set_option(FileDialogOptions::SaveAsConfirm | FileDialogOptions::UseFilterExt);
    } else {
        dialog.set_title("Import PGN");
    }
    match dialog
        .try_show()
        .map_err(|error| format!("File dialog failed. {error}"))?
    {
        FileDialogAction::Success => Ok(Some(dialog.filename())),
        FileDialogAction::Cancelled => Ok(None),
    }
}

fn import_pgn(state: &Rc<RefCell<GameState>>) -> Result<(), String> {
    if let Some(path) = choose_pgn(false)? {
        let text = fs::read_to_string(path).map_err(|error| format!("Cannot read PGN. {error}"))?;
        let study = Study::pgn(&text)?;
        state.borrow_mut().load(study);
    }
    Ok(())
}

fn export_pgn(state: &Rc<RefCell<GameState>>) -> Result<(), String> {
    if let Some(path) = choose_pgn(true)? {
        let text = state.borrow().export_pgn();
        pgn::save(&path, &text).map_err(|error| format!("Cannot save PGN. {error}"))?;
        let mut game = state.borrow_mut();
        game.suggestion = None;
        game.notice = Some("PGN saved.".into());
    }
    Ok(())
}

fn modal(width: i32, height: i32, title: &'static str) -> Window {
    let mut window = Window::default()
        .with_size(width, height)
        .with_label(title)
        .center_screen();
    window.set_color(BACKGROUND);
    window.make_modal(true);
    window
}

fn custom_line_dialog() -> Option<Study> {
    let result = Rc::new(RefCell::new(None));
    let mut window = modal(544, 304, "Load Moves");
    let mut prompt = heading("Paste a UCI line from the starting position", 15, TEXT);
    prompt.resize(20, 13, 500, 24);
    let mut example = heading(
        "Separate moves with spaces or newlines. Example: e2e4 e7e5 g1f3",
        13,
        MUTED,
    );
    example.resize(20, 43, 504, 21);
    let mut input = MultilineInput::new(20, 76, 504, 124, None);
    input.set_text_size(14);
    input.set_text_font(Font::Courier);
    input.set_wrap(true);
    let mut error = heading("", 13, Color::from_rgb(255, 153, 139));
    error.resize(20, 203, 504, 40);
    error.set_align(Align::Left | Align::Inside | Align::Wrap | Align::Clip);

    let mut load = button("Load Line", 13)
        .with_pos(410, 247)
        .with_size(114, 36);
    load.set_color(GOLD);
    load.set_label_color(BACKGROUND);
    let mut cancel = button("Cancel", 13).with_pos(300, 247).with_size(100, 36);
    window.end();
    let loaded = Rc::clone(&result);
    let mut dialog = window.clone();
    let input_value = input.clone();
    load.set_callback(move |_| match Study::custom(&input_value.value()) {
        Ok(study) => {
            *loaded.borrow_mut() = Some(study);
            dialog.hide();
        }
        Err(message) => error.set_label(&message.replace('@', "@@")),
    });
    let mut dialog = window.clone();
    cancel.set_callback(move |_| dialog.hide());
    window.show();
    let _ = input.take_focus();
    while window.shown() && app::wait() {}
    app::delete_widget(window);
    result.take()
}

fn promotion_dialog() -> Option<Piece> {
    let result = Rc::new(Cell::new(None));
    let mut window = modal(430, 114, "Choose Promotion");
    let mut title = heading("Promote pawn to", 15, TEXT);
    title.resize(14, 12, 400, 24);
    for (index, (piece, label)) in [
        (Piece::Queen, "Queen"),
        (Piece::Rook, "Rook"),
        (Piece::Bishop, "Bishop"),
        (Piece::Knight, "Knight"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut option = button(label, 13)
            .with_pos(14 + index as i32 * 102, 51)
            .with_size(95, 38);
        option.set_tooltip(&format!("Promote to a {}", piece_name(piece)));
        let result = Rc::clone(&result);
        let mut dialog = window.clone();
        option.set_callback(move |_| {
            result.set(Some(piece));
            dialog.hide();
        });
    }
    window.end();
    window.show();
    while window.shown() && app::wait() {}
    app::delete_widget(window);
    result.get()
}
