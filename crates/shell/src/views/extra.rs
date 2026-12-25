//! What else the pill opens: the pet and its games, words of a song, notes, assistants, wallpapers, tools.
use crate::state::*;
use crate::ui::*;
use smooth_compose::{Align, Painter, TextStyle};
use smooth_core::color::{rgb, Color, Palette};
use smooth_core::i18n::tr;
use smooth_core::play::{Board, End, Game, Pose, Species, Toy, FIELD, RUNNER, TRACK, WIDE, WIDE_ROWS};
use smooth_core::{rect, Rect};
use smooth_platform::convert;

const W: f32 = 456.0;
const PAD: f32 = 18.0;
pub const NAV: f32 = 38.0;
const HEAD: f32 = 40.0;

/// Buttons for all the pages; `None` is Home.
pub fn nav(ui: &mut Ui, r: Rect, now: Option<Extra>) {
    ui.p.fill(r, 13.0, ui.c.well);
    let all = [None].into_iter().chain(Extra::ALL.map(Some));
    for (e, cell) in all.zip(r.inset(3.0, 3.0).columns(Extra::ALL.len() + 1, 3.0)) {
        let on = e == now;
        if on {
            ui.p.fill(cell, 10.0, ui.c.raised);
        }
        let (glyph, name) = e.map_or((g::HOME, "Home"), |e| (e.glyph(), e.name()));
        ui.p.icon(glyph, cell, 15.0, if on { ui.c.accent } else { ui.c.dim });
        let s = ui.spot(cell, tr(name), 10.0, Act::Open(e.map_or(What::Home, What::Extra)));
        s.role = Role::Radio(on);
        s.tip = Some(tr(name).into());
    }
}

/// `x`, `ground`: the lower left corner of where it stands.
pub fn pet(p: &Painter, who: Species, x: f32, ground: f32, dot: f32, pose: Pose) {
    let (fur, light) = match who {
        Species::Robot => (rgb(0xcfd9e6), rgb(0x6ff0ff)),
        Species::Cat => (rgb(0xf0a04b), rgb(0xffe3bd)),
        Species::Dog => (rgb(0xb98056), rgb(0xf0d9c0)),
        Species::Bunny => (rgb(0xdedde6), Color::WHITE),
        Species::Chick => (rgb(0xffd84d), rgb(0xffefad)),
        Species::Ghost => (rgb(0xb9b4ff), Color::WHITE),
    };
    let (dark, pink) = (rgb(0x2a2530), rgb(0xff8f9c));
    // Eyes, and what is around them.
    let (eye, lid) = if who == Species::Robot { (light, dark) } else { (dark, fur) };
    let high = dot * pose.tall;
    let top = ground - (WIDE_ROWS as f32 * pose.tall + pose.up) * dot;
    let rows = who.picture(pose.step);
    for (j, row) in rows.iter().enumerate() {
        let row = row.as_bytes();
        let mut i = 0;
        while i < WIDE {
            let n = row[i..].iter().take_while(|c| **c == row[i]).count();
            let at = if pose.left { WIDE - i - n } else { i };
            // A little too big, so that no gaps show between them.
            let r = rect(x + at as f32 * dot, top + j as f32 * high, n as f32 * dot + 0.35, high + 0.35);
            let col = match row[i] {
                b'o' => fur,
                b'w' => light,
                b'd' => dark,
                b'p' => pink,
                b'a' => pink.alpha(if pose.lamp { 1.0 } else { 0.35 }),
                b'e' if pose.blink => lid,
                b'e' => eye,
                b't' => fur,
                _ => {
                    i += n;
                    continue;
                }
            };
            p.fill(if row[i] == b't' { r.offset(0.0, pose.wag * dot) } else { r }, 0.0, col);
            if row[i] == b'e' && pose.blink && rows.get(j + 1).is_none_or(|b| b.as_bytes()[i] != b'e') {
                p.fill(rect(r.x, r.y + high * 0.3, r.w, high * 0.4), 0.0, eye);
            }
            i += n;
        }
    }
}
/// The pet as it lives, with what it feels rising from its head.
pub fn alive(ui: &Ui, who: Species, x: f32, ground: f32, dot: f32) {
    let s = &ui.st.stroll;
    let mut pose = s.pose();
    if who == Species::Ghost {
        // It never quite touches the ground.
        pose.up += 0.5 + pose.wag;
    }
    pet(ui.p, who, x, ground, dot, pose);
    if let Some((sign, t)) = s.sign() {
        let col = if sign == "♥" { rgb(0xff6b81) } else { ui.c.accent };
        let size = 4.0 * dot;
        let head = if pose.left { x - size - t * dot } else { x + WIDE as f32 * dot + t * dot };
        let r = rect(head, ground - (5.0 + 5.0 * t) * dot - size * 0.5, size * 1.4, size * 1.5);
        ui.p.text(sign, r, TextStyle { size, weight: 600, align: Align::Left, color: col.alpha(((1.0 - t) * 1.6).min(1.0)), wrap: false });
    }
}

pub fn size(st: &State, e: Extra, ctx: Ctx) -> (f32, f32) {
    let h = match (e, &st.game) {
        (Extra::Play, None) => 128.0 + 12.0 + 40.0 + 12.0 + 2.0 * 66.0 + 8.0,
        (Extra::Play, Some(g)) => HEAD + board_height(g.toy) + 30.0,
        (Extra::Lyrics, _) => 356.0,
        (Extra::Notes, _) => 380.0,
        (Extra::Ai, _) => 3.0 * 74.0,
        (Extra::Walls, _) => 436.0,
        (Extra::Tools, _) => 232.0,
    };
    (W, (PAD + NAV + 12.0 + h + PAD).min(ctx.h - 24.0))
}
fn board_height(t: Toy) -> f32 {
    match t {
        Toy::Run => TRACK.1,
        Toy::Snake => FIELD.1 as f32 * 21.0,
        Toy::Merge => 300.0,
        Toy::Pairs => 300.0,
        Toy::Tic => 264.0,
    }
}

pub fn draw(ui: &mut Ui, e: Extra) {
    let mut a = ui.p.area().inset(PAD, PAD);
    nav(ui, a.cut_top(NAV), Some(e));
    a.cut_top(12.0);
    match e {
        Extra::Play => match &ui.st.game {
            Some(g) => game(ui, a, g),
            None => play(ui, a),
        },
        Extra::Lyrics => lyrics(ui, a),
        Extra::Notes => {
            ui.field(a.cut_bottom(38.0), Field::Memo, tr("Write something down"), Some(g::ADD), 13.0);
            a.cut_bottom(8.0);
            if ui.st.keep.memos.is_empty() {
                ui.empty(a, g::EDIT, tr("No notes yet"), tr("Whatever you write here stays"));
            } else {
                let h = ui.st.keep.memos.iter().map(|m| memo_height(ui, m, a.w)).sum();
                ui.out.body = Some((a, h));
            }
        }
        Extra::Ai => ai(ui, a),
        Extra::Walls => {
            let items: Vec<_> = THEMES.iter().enumerate().map(|(i, t)| (tr(t.0).to_string(), i == ui.st.walls.0, Act::Do(Do::Theme(i)))).collect();
            ui.segments(a.cut_top(36.0), &items);
            a.cut_top(10.0);
            ui.p.text(tr("From wallhaven.cc. Click one to use it."), a.cut_bottom(18.0), Ui::style(11.5, 400, ui.c.faint, Align::Center));
            a.cut_bottom(6.0);
            match &ui.st.walls.1 {
                Some(v) if !v.is_empty() => ui.out.body = Some((a, v.len().div_ceil(2) as f32 * 120.0)),
                Some(_) => ui.empty(a, g::PICTURE, tr("No pictures came"), tr("Is there an internet connection?")),
                None => ui.empty(a, g::PICTURE, tr("Looking for pictures…"), ""),
            }
        }
        Extra::Tools => tools(ui, a),
    }
}

pub fn body(ui: &mut Ui, e: Extra) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    match e {
        Extra::Notes => {
            for (i, m) in st.keep.memos.iter().enumerate() {
                let mut r = a.cut_top(memo_height(ui, m, a.w));
                r.cut_bottom(6.0);
                ui.p.fill(r, 12.0, c.card);
                ui.spot(r, &format!("{}: {m}", tr("Copy")), 12.0, Act::Copy(m.clone()));
                let x = r.cut_right(38.0);
                ui.icon_button(x.center(28.0, 28.0), g::CLOSE, tr("Delete"), Act::Do(Do::MemoDelete(i)));
                ui.para(m, rect(r.x + 14.0, r.y + 9.0, r.w - 16.0, r.h), 13.0, c.text);
            }
        }
        Extra::Walls => {
            for row in st.walls.1.iter().flatten().collect::<Vec<_>>().chunks(2) {
                for ((thumb, full), r) in row.iter().zip(a.cut_top(120.0).columns(2, 8.0)) {
                    let r = rect(r.x, r.y, r.w, r.h - 8.0);
                    match st.icon(&format!("{}{thumb}", crate::icons::WEB)) {
                        Some(b) => ui.p.image(&b, r, 12.0, 1.0),
                        None => ui.p.fill(r, 12.0, c.card),
                    }
                    ui.spot(r, tr("Wallpaper"), 12.0, Act::Do(Do::Wall(full.clone())));
                }
            }
        }
        _ => {}
    }
}
fn memo_height(ui: &Ui, m: &str, w: f32) -> f32 {
    ui.p.height(m, 13.0, 400, w - 54.0).ceil() + 18.0 + 6.0
}

fn play(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let card = a.cut_top(128.0);
    ui.card(card);
    match st.keep.pet.kind {
        Some(k) => {
            let (food, joy) = st.keep.pet.feels(st.utc());
            let mut r = card.inset(16.0, 14.0);
            let home = r.cut_left(110.0);
            ui.p.fill(home, 14.0, c.well);
            alive(ui, k, home.cx() - WIDE as f32 * 2.25, home.bottom() - 18.0, 4.5);
            ui.spot(home, tr("Cuddle"), 14.0, Act::Do(Do::Care(0.0, 0.2)));
            r.cut_left(16.0);
            let mood = if food < 0.25 {
                tr("is hungry")
            } else if joy < 0.25 {
                tr("wants to play")
            } else {
                tr("is happy")
            };
            ui.text(&format!("{} {mood}", tr(k.name())), r.cut_top(22.0), 15.0, 600, c.text);
            for (name, v) in [(tr("Food"), food), (tr("Mood"), joy)] {
                let mut l = r.cut_top(20.0);
                ui.text(name, l.cut_left(48.0), 12.0, 400, c.dim);
                let l = l.center(l.w, 6.0);
                ui.p.fill(l, 3.0, c.track);
                ui.p.fill(rect(l.x, l.y, (l.w * v).max(6.0), l.h), 3.0, if v < 0.25 { c.warn } else { c.accent });
            }
            let b = r.cut_bottom(32.0).columns(2, 8.0);
            ui.button(b[0], None, tr("Feed"), Kind::Primary, Act::Do(Do::Care(0.35, 0.05)));
            ui.button(b[1], None, tr("Cuddle"), Kind::Normal, Act::Do(Do::Care(0.0, 0.2)));
        }
        None => ui.empty(card, g::PERSON, tr("Nobody lives here"), tr("Choose a pet for the notch")),
    }
    a.cut_top(12.0);
    let items: Vec<_> = [None].into_iter().chain(Species::ALL.map(Some)).map(|k| (tr(k.map_or("None", Species::name)).to_string(), k == st.keep.pet.kind, Act::Do(Do::Adopt(k)))).collect();
    ui.segments(a.cut_top(40.0), &items);
    a.cut_top(12.0);
    for row in Toy::ALL.chunks(3) {
        for (t, r) in row.iter().zip(a.cut_top(66.0).columns(row.len(), 8.0)) {
            ui.p.fill(r, 14.0, c.card);
            ui.center(tr(t.name()), rect(r.x, r.y + 13.0, r.w, 20.0), 14.0, 600, c.text);
            let best = st.keep.best.get(t.name()).map_or(tr("Play").to_string(), |b| format!("{} {b}", tr("Best:")));
            ui.center(&best, rect(r.x, r.y + 34.0, r.w, 18.0), 11.5, 400, c.dim);
            ui.spot(r, tr(t.name()), 14.0, Act::Do(Do::Toy(Some(*t))));
        }
        a.cut_top(8.0);
    }
}

fn tile(c: &Palette, v: u32) -> (Color, Color) {
    if v == 0 {
        return (c.track.alpha(c.track.a * 0.5), c.text);
    }
    // From the accent of the desktop, stronger with every step.
    let k = (v.ilog2() as f32 / 11.0).min(1.0);
    let bg = c.accent.mix(if c.dark { rgb(0x202028) } else { Color::WHITE }, 0.8 * (1.0 - k)).alpha(1.0);
    (bg, if bg.contrast(rgb(0x101014)) >= bg.contrast(Color::WHITE) { rgb(0x101014) } else { Color::WHITE })
}

fn game(ui: &mut Ui, mut a: Rect, g: &Game) {
    let (st, c) = (ui.st, ui.c);
    let mut head = a.cut_top(HEAD);
    head.cut_bottom(8.0);
    ui.icon_button(head.cut_left(32.0).center(30.0, 30.0), g::BACK, tr("Back"), Act::Do(Do::Toy(None)));
    ui.icon_button(head.cut_right(32.0).center(30.0, 30.0), g::RESTART, tr("New game"), Act::Do(Do::Toy(Some(g.toy))));
    head.cut_left(8.0);
    let score = match g.toy {
        Toy::Tic => String::new(),
        t => {
            let best = st.keep.best.get(t.name()).map_or(String::new(), |b| format!("  ·  {} {b}", tr("Best:")));
            format!("{} {}{best}", if t == Toy::Pairs { tr("Moves:") } else { tr("Score:") }, g.score)
        }
    };
    ui.right(&score, head, 12.5, 600, c.dim);
    ui.text(tr(g.toy.name()), head, 15.0, 600, c.text);
    let hint = a.cut_bottom(30.0);
    let field = a;
    match &g.board {
        Board::Run { y, gone, posts, .. } => {
            let r = field.center(TRACK.0, TRACK.1);
            ui.p.fill(r, 16.0, c.well);
            ui.p.clip(r);
            let ground = r.bottom() - 26.0;
            for i in 0..12 {
                let x = (i as f32 * 60.0 - gone * 0.35).rem_euclid(720.0) - 60.0;
                ui.p.circle(r.x + x, r.y + 30.0 + (i * 37 % 60) as f32, 1.6, c.faint);
                let x = (i as f32 * 48.0 - gone).rem_euclid(576.0) - 60.0;
                ui.p.fill(rect(r.x + x, ground + 9.0, 22.0, 2.0), 1.0, c.track);
            }
            ui.p.fill(rect(r.x, ground, r.w, 2.0), 0.0, c.faint);
            for (x, h) in posts {
                ui.p.fill(rect(r.x + x, ground - h, 14.0, h + 1.0), 5.0, c.good);
                ui.p.fill(rect(r.x + x - 5.0, ground - h * 0.62, 24.0, 6.0), 3.0, c.good);
            }
            let step = if *y > 0.0 { 1 } else { (gone / 22.0) as usize };
            pet(ui.p, st.keep.pet.kind.unwrap_or(Species::Robot), r.x + 40.0, ground - y, RUNNER / WIDE as f32, Pose { step, ..Pose::default() });
            ui.p.unclip();
            ui.spot(r, tr("Jump"), 16.0, Act::Do(Do::Push(smooth_core::play::Push::Go))).glow = None;
        }
        Board::Snake { body, food, .. } => {
            let k = 21.0;
            let r = field.center(FIELD.0 as f32 * k, FIELD.1 as f32 * k);
            ui.p.fill(r, 14.0, c.well);
            let cell = |(x, y): (usize, usize)| rect(r.x + x as f32 * k, r.y + y as f32 * k, k, k);
            let f = cell(*food);
            ui.p.circle(f.cx(), f.cy(), 6.5, c.bad);
            for (i, b) in body.iter().enumerate().rev() {
                ui.p.fill(cell(*b).inset(1.5, 1.5), 6.0, c.accent.mix(c.text, if i == 0 { 0.35 } else { 0.0 }));
            }
        }
        Board::Merge(b) => {
            let r = field.center(292.0, 292.0);
            ui.p.fill(r, 18.0, c.well);
            for (i, v) in b.iter().enumerate() {
                let t = rect(r.x + 8.0 + (i % 4) as f32 * 69.7, r.y + 8.0 + (i / 4) as f32 * 69.7, 67.0, 67.0);
                let (bg, fg) = tile(&c, *v);
                ui.p.fill(t, 12.0, bg);
                if *v > 0 {
                    ui.center(&v.to_string(), t, if *v > 999 { 20.0 } else { 25.0 }, 600, fg);
                }
            }
        }
        Board::Pairs { cards, found, open, .. } => {
            const FACES: [&str; 8] = ["🐱", "🐶", "🐰", "🐥", "👻", "🍕", "🚀", "🎵"];
            let r = field.center(420.0, 292.0);
            for (i, f) in cards.iter().enumerate() {
                let t = rect(r.x + (i % 4) as f32 * 107.0, r.y + (i / 4) as f32 * 74.0, 99.0, 68.0);
                let up = found[i] || open.contains(&i);
                ui.p.fill(t, 14.0, if up { c.raised } else { c.track });
                if up {
                    ui.p.text(FACES[*f], t, TextStyle { size: 30.0, weight: 400, align: Align::Center, color: c.text, wrap: false });
                }
                if found[i] {
                    ui.p.stroke(t, 14.0, 1.5, c.good);
                }
                let what = if up { FACES[*f].to_string() } else { format!("{} {}", tr("Card"), i + 1) };
                ui.spot(t, &what, 14.0, Act::Do(Do::Tap(i)));
            }
        }
        Board::Tic(b) => {
            let r = field.center(256.0, 256.0);
            for (i, v) in b.iter().enumerate() {
                let t = rect(r.x + (i % 3) as f32 * 87.0, r.y + (i / 3) as f32 * 87.0, 81.0, 81.0);
                ui.p.fill(t, 16.0, c.track);
                let what = match v {
                    1 => {
                        ui.p.icon(g::CLOSE, t, 34.0, c.accent);
                        "X"
                    }
                    2 => {
                        ui.p.ring(t.cx(), t.cy(), 18.0, 5.0, 1.0, c.warn, c.warn);
                        "O"
                    }
                    _ => tr("Empty square"),
                };
                ui.spot(t, &format!("{what} {}", i + 1), 16.0, Act::Do(Do::Tap(i)));
            }
        }
    }
    let say = match (&g.end, g.toy) {
        (Some(End::Won), _) => tr("You won!"),
        (Some(End::Draw), _) => tr("A draw"),
        (Some(End::Lost), Toy::Tic) => tr("The computer won"),
        (Some(End::Lost), _) => tr("Game over"),
        (None, Toy::Run) if !g.going => tr("Press Space or click to start and jump"),
        (None, Toy::Snake) if !g.going => tr("Press an arrow key to start"),
        (None, Toy::Merge) => tr("Arrow keys push the tiles"),
        _ => "",
    };
    let on = g.end.is_some();
    ui.p.text(say, rect(hint.x, hint.y + 8.0, hint.w, 20.0), Ui::style(12.5, if on { 600 } else { 400 }, if on { c.text } else { c.dim }, Align::Center));
}

fn lyrics(ui: &mut Ui, a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.track else { return ui.empty(a, g::NOTE, tr("Nothing is playing"), "") };
    let Some(l) = st.lyrics.as_ref().filter(|l| l.song == (t.title.clone(), t.artist.clone())) else { return ui.empty(a, g::NOTE, tr("Looking for the words…"), "") };
    let mut a = a;
    ui.center(&format!("{}  ·  {}", t.title, t.artist), a.cut_top(22.0), 12.5, 600, c.dim);
    ui.center(tr("Words from lrclib.net"), a.cut_bottom(16.0), 11.0, 400, c.faint);
    if l.lines.is_empty() {
        return ui.empty(a, g::NOTE, tr("No words for this one"), tr("Radio and new songs often have none"));
    }
    let now = t.now() + 0.2;
    let at = l.lines.partition_point(|x| x.0 <= now).saturating_sub(1);
    let row = a.h / 9.0;
    for k in 0..9 {
        let Some((_, words)) = (at + k).checked_sub(4).and_then(|i| l.lines.get(i)) else { continue };
        let r = rect(a.x, a.y + k as f32 * row, a.w, row);
        let on = k == 4;
        let far = (k as f32 - 4.0).abs();
        // Long lines get smaller rather than cut off.
        let full = ui.p.measure(words, 17.0, 600).max(1.0);
        let size = if on { (17.0 * a.w / full).clamp(12.0, 17.0) } else { 13.0 };
        ui.p.text(if words.is_empty() { "♪" } else { words }, r, Ui::style(size, if on { 600 } else { 400 }, if on { c.text } else { c.dim.alpha(c.dim.a * (1.0 - far * 0.17)) }, Align::Center));
    }
}

pub const HELPERS: [(&str, &str); 9] = [
    ("Claude", "https://claude.ai/new"),
    ("ChatGPT", "https://chatgpt.com/"),
    ("Gemini", "https://gemini.google.com/app"),
    ("Copilot", "https://copilot.microsoft.com/"),
    ("Perplexity", "https://www.perplexity.ai/"),
    ("Grok", "https://grok.com/"),
    ("DeepSeek", "https://chat.deepseek.com/"),
    ("Mistral", "https://chat.mistral.ai/"),
    ("Notebook", "https://notebooklm.google.com/"),
];
fn ai(ui: &mut Ui, mut a: Rect) {
    for row in HELPERS.chunks(3) {
        for ((name, url), r) in row.iter().zip(a.cut_top(66.0).columns(3, 8.0)) {
            ui.p.fill(r, 14.0, ui.c.card);
            let mut t = r.inset(12.0, 0.0);
            let b = t.cut_left(32.0).center(32.0, 32.0);
            if let Some(i) = ui.st.icon(&format!("{}{name}", crate::icons::HELPER)) {
                ui.p.image(&i, b, 9.0, 1.0);
            }
            t.cut_left(9.0);
            ui.text(name, t, 13.0, 600, ui.c.text);
            ui.spot(r, name, 14.0, Act::Url((*url).into()));
        }
        a.cut_top(8.0);
    }
}

/// What to look for on wallhaven.cc.
pub const THEMES: [(&str, &str); 5] = [("Calm", "minimalism"), ("Nature", "landscape"), ("Space", "space"), ("City", "cityscape"), ("Dark", "dark")];

fn tools(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let top = a.cut_top(44.0).columns(2, 8.0);
    ui.button(top[0], Some(g::CAMERA), tr("Screenshot"), Kind::Normal, Act::Url("ms-screenclip:".into()));
    ui.button(top[1], Some(g::PICKER), tr("Pick a colour"), Kind::Normal, Act::ColorPicker);
    a.cut_top(12.0);
    ui.card(a);
    let mut r = a.inset(16.0, 14.0);
    ui.text(tr("Convert files"), r.cut_top(22.0), 14.5, 600, c.text);
    let (files, busy) = (&st.convert.0, st.convert.1);
    let about = match &files[..] {
        _ if busy => tr("Working on it…").to_string(),
        [] => tr("Pictures, sound and films. The new file goes next to the old one.").into(),
        [one] => smooth_platform::util::file_stem(one),
        more => format!("{} {}", more.len(), tr("files")),
    };
    ui.text(&about, r.cut_top(22.0), 12.5, 400, c.dim);
    let foot = r.cut_bottom(36.0);
    r.cut_bottom(10.0);
    if busy {
        return;
    }
    if let Some(k) = files.first().and_then(|f| convert::kind(f)) {
        let to = convert::offers(k);
        for (t, b) in to.iter().zip(r.cut_bottom(34.0).columns(to.len(), 8.0)) {
            ui.button(b, None, &t.to_uppercase(), Kind::Primary, Act::Do(Do::Convert(t)));
        }
    }
    ui.button(foot, Some(g::FOLDER), if files.is_empty() { tr("Choose files") } else { tr("Choose others") }, Kind::Normal, Act::Do(Do::Choose));
}
