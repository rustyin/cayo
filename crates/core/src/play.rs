//! The pet that lives in the notch, and the small games. Rules only: nothing here draws or knows the time.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Species {
    Robot,
    Cat,
    Dog,
    Bunny,
    Chick,
    Ghost,
}
impl Species {
    pub const ALL: [Species; 6] = [Species::Robot, Species::Cat, Species::Dog, Species::Bunny, Species::Chick, Species::Ghost];
    pub fn name(self) -> &'static str {
        match self {
            Species::Robot => "Robot",
            Species::Cat => "Cat",
            Species::Dog => "Dog",
            Species::Bunny => "Bunny",
            Species::Chick => "Chick",
            Species::Ghost => "Ghost",
        }
    }
    /// Looking to the right: `o` fur, `w` light, `d` dark, `p` pink, `e` eyes, `t` a tail or ears, `a` a lamp. The last two rows of each step are the legs.
    pub fn picture(self, step: usize) -> [&'static str; WIDE_ROWS] {
        let (body, legs): ([&str; 8], [[&str; 2]; 2]) = match self {
            Species::Robot => (
                ["......aa......", ".......o......", "..oooooooooo..", ".ooddddddddoo.", ".oodddeddedoo.", ".oodddeddedoo.", "..oooooooooo..", "....ooppoo...."],
                [["...oooooooo...", "...oo....oo..."], ["...oooooooo...", "..oo......oo.."]],
            ),
            Species::Cat => (
                [".........o..o.", "t........oooo.", "t........oeoe.", "t........ooop.", ".oooooooooooo.", "..oooooooooo..", "..oowwwwoooo..", "..oooooooooo.."],
                [["..o..o..o..o..", "..o..o..o..o.."], ["...oo....oo...", "..o..o..o..o.."]],
            ),
            Species::Dog => (
                ["..............", ".........oooo.", "t.......doweo.", "t.......dooood", ".t......dooooo", ".oooooooooooo.", "..oooooooooo..", "..oowwwwoooo.."],
                [["..o..o..o..o..", "..o..o..o..o.."], ["...oo....oo...", "..o..o..o..o.."]],
            ),
            Species::Bunny => (
                [".........oo.oo", ".........op.op", ".........oo.oo", ".........ooooo", "...oooo..oeooe", "..ooooooooooop", ".wooooooooooo.", ".wooooooooooo."],
                [["..ooo....oo...", "..ooo....oo..."], [".ooo......oo..", "oo.........oo."]],
            ),
            Species::Chick => (
                ["..............", ".......oooo...", "......oooooo..", "......ooeooopp", "......oooooo..", "..oo.oooooo...", "..ooowwwoooo..", "...oooooooo..."],
                [[".....p..p.....", ".....pp.pp...."], ["......pp......", ".....pp.pp...."]],
            ),
            Species::Ghost => (
                ["....oooooo....", "...oooooooo...", "..oooooooooo..", "..oooweooweo..", "..oooooooooo..", "..oooooppooo..", "..oooooooooo..", "..oooooooooo.."],
                [["..oooooooooo..", "..oo.oooo.oo.."], ["..oooooooooo..", "...oo.oo.oo..."]],
            ),
        };
        let l = legs[step % 2];
        [body[0], body[1], body[2], body[3], body[4], body[5], body[6], body[7], l[0], l[1]]
    }
}
pub const WIDE: usize = 14;
pub const WIDE_ROWS: usize = 10;

/// How it was when somebody last looked after it. It gets hungry and bored, but never leaves.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pet {
    pub kind: Option<Species>,
    pub food: f32,
    pub joy: f32,
    /// In seconds since 1970.
    pub at: i64,
}
impl Default for Pet {
    fn default() -> Self {
        Pet { kind: Some(Species::Robot), food: 0.8, joy: 0.8, at: 0 }
    }
}
impl Pet {
    /// Food and joy now: a full bowl lasts ten hours, a good mood sixteen.
    pub fn feels(&self, now: i64) -> (f32, f32) {
        let h = if self.at == 0 { 0.0 } else { (now - self.at).max(0) as f32 / 3600.0 };
        ((self.food - h / 10.0).clamp(0.0, 1.0), (self.joy - h / 16.0).clamp(0.0, 1.0))
    }
    pub fn care(&mut self, now: i64, food: f32, joy: f32) {
        let f = self.feels(now);
        (self.food, self.joy, self.at) = ((f.0 + food).min(1.0), (f.1 + joy).min(1.0), now);
    }
}

/// What the pet is doing just now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mood {
    #[default]
    Rest,
    Walk,
    Hop,
    Look,
    Dance,
    Sleep,
    Cheer,
    /// Off to the clock.
    Dash,
    /// Knocking against it.
    Knock,
    /// After a ball.
    Ball,
    /// Behind the clock to the other side.
    Cross,
    /// Out of sight, to get a friend.
    Fetch,
    /// With the friend, over the clock.
    Together,
}
/// What happens to the clock when the pet knocks against it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Trick {
    /// The next minute rolls in.
    Change,
    /// The digits jump, one after the other.
    Bounce,
    /// They spin like those of a slot machine.
    Spin,
}
/// One digit of the clock: which, how many dots above its place, and how much of it can be seen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Digit {
    pub n: Option<u8>,
    pub up: f32,
    pub seen: f32,
}
#[derive(Clone, Copy, Debug)]
pub struct Friend {
    /// As that of the pet, on its own side.
    pub x: f32,
    pub far: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Stroll {
    /// From 0 to 1, where the clock is if there is one. At -1 it is out of sight, at 2 on the other side of the clock.
    pub x: f32,
    /// It lives on the right of the clock now, and everything is the other way round.
    pub far: bool,
    /// Here when the minutes can be divided by five.
    pub friend: Option<Friend>,
    pub left: bool,
    pub mood: Mood,
    /// Pictures shown since the mood began, those still to come, and all of them.
    at: u32,
    more: u32,
    clock: u32,
    dice: u64,
    /// The minute of the day on the clock beside it, and the one that belongs there.
    shown: Option<u16>,
    time: u16,
    trick: Trick,
    /// Pictures since it was knocked.
    hit: Option<u32>,
}
impl Default for Stroll {
    fn default() -> Self {
        Stroll { x: 0.1, far: false, friend: None, left: false, mood: Mood::Rest, at: 0, more: 8, clock: 0, dice: 0x9e37_79b9_7f4a_7c15, shown: None, time: 0, trick: Trick::Bounce, hit: None }
    }
}
/// How it stands: heights in dots, `tall` as a factor.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub step: usize,
    pub left: bool,
    pub up: f32,
    pub tall: f32,
    pub wag: f32,
    pub blink: bool,
    pub lamp: bool,
}
impl Default for Pose {
    fn default() -> Self {
        Pose { step: 0, left: false, up: 0.0, tall: 1.0, wag: 0.0, blink: false, lamp: true }
    }
}
impl Stroll {
    fn begin(&mut self, m: Mood, more: u32) {
        (self.mood, self.at, self.more) = (m, 0, more);
    }
    /// Somebody was nice to it.
    pub fn cheer(&mut self) {
        // Not halfway to somewhere else.
        if (0.0..=1.0).contains(&self.x) {
            self.begin(Mood::Cheer, 40);
        }
    }
    /// On the hour, and every five minutes after it.
    fn party(&self) -> bool {
        self.shown.is_some_and(|s| s == self.time && s % 5 == 0)
    }
    /// The friend goes home once the next minute is on the clock.
    fn over(&self) -> bool {
        !self.party() && !matches!(self.mood, Mood::Dash | Mood::Knock)
    }
    /// The friend walks in behind the pet, and out again when its time is over.
    fn mind_the_friend(&mut self) {
        let over = self.over();
        let (x, far, at) = (self.x, self.far, self.at as f32);
        let Some(f) = &mut self.friend else { return };
        let to = match self.mood {
            _ if over => -1.0,
            // A step behind.
            Mood::Cross if f.far == far => (x - 0.9).clamp(-1.0, 0.6),
            Mood::Together => 0.6 + 0.35 * (at * 0.11).cos(),
            _ => f.x.max(0.6),
        };
        f.x += (to - f.x).clamp(-0.08, 0.08);
        if over && f.x <= -1.0 {
            self.friend = None;
        }
    }
    fn run_to_the_clock(&mut self, t: Trick) {
        self.trick = t;
        self.left = false;
        // Long enough from anywhere.
        self.begin(Mood::Dash, 40);
    }
    fn mind_the_clock(&mut self, time: Option<u16>) {
        let Some(now) = time else {
            (self.shown, self.hit, self.friend, self.far) = (None, None, None, false);
            self.x = self.x.clamp(0.0, 1.0);
            if matches!(self.mood, Mood::Cross | Mood::Fetch | Mood::Together) {
                self.begin(Mood::Rest, 4);
            }
            return;
        };
        self.time = now;
        self.hit = self.hit.map(|h| h + 1).filter(|h| *h < 30);
        let changing = self.trick == Trick::Change && (self.hit.is_some() || self.mood == Mood::Dash);
        match self.shown {
            Some(s) if s == now || changing => {}
            // Somebody has to bring the new minute.
            // It finishes what it is playing first.
            Some(s) if (s + 1) % 1440 == now => {
                if self.hit.is_none() && self.x <= 1.0 {
                    self.run_to_the_clock(Trick::Change);
                }
            }
            // Nobody looked for a while.
            _ => self.shown = Some(now),
        }
        if self.trick == Trick::Change && self.hit == Some(29) {
            self.shown = Some(now);
        }
    }
    /// The digits, from what they are for a minute of the day. Without anyone to push them they just tell the time.
    pub fn digits(&self, now: u16, of: impl Fn(u16) -> [Option<u8>; 4]) -> [Digit; 4] {
        let new = of(now);
        let old = self.shown.map_or(new, &of);
        std::array::from_fn(|i| {
            let still = Digit { n: old[i], up: 0.0, seen: 1.0 };
            if (self.mood == Mood::Dance || self.dancing()) && self.hit.is_none() {
                // They dance along.
                return Digit { up: (self.clock as f32 * 0.42 - i as f32 * 1.3).sin().max(0.0) * 1.5, ..still };
            }
            // It goes through them from the left, where it was knocked.
            let Some(at) = self.hit.and_then(|h| h.checked_sub(i as u32 * 2)) else { return still };
            let new = if self.trick == Trick::Change { new[i] } else { old[i] };
            let there = Digit { n: new, ..still };
            let jump = |n: u32, high: f32| {
                let t = at as f32 / n as f32;
                if at < n {
                    4.0 * t * (1.0 - t) * high
                } else {
                    0.0
                }
            };
            match self.trick {
                Trick::Change if old[i] != new => {
                    // Up and out, and the next one from below, a little too far at first.
                    let t = at as f32 / 7.0;
                    match at {
                        0..7 => Digit { n: old[i], up: t * 5.0, seen: 1.0 - t },
                        7..14 => Digit { n: new, up: (t - 2.0) * 5.0, seen: t - 1.0 },
                        14..18 => Digit { up: 0.7, ..there },
                        _ => there,
                    }
                }
                Trick::Spin if at < 16 && old[i].is_some() => Digit { n: Some(((at / 2 * 7 + self.clock / 2 + i as u32 * 3) % 10) as u8), up: (at as f32 * 1.6).sin() * 0.8, seen: 1.0 },
                Trick::Spin => there,
                _ => Digit { up: jump(9, 2.4), ..there },
            }
        })
    }
    /// The next picture. `time` is the minute of the day if there is a clock beside it. Returns for how many milliseconds it stays.
    pub fn tick(&mut self, music: bool, night: bool, time: Option<u16>) -> u64 {
        self.clock = self.clock.wrapping_add(1);
        self.mind_the_clock(time);
        self.mind_the_friend();
        self.at += 1;
        // There is less room beside a clock.
        let k = if time.is_some() { 2.0 } else { 1.0 };
        if self.more == 0 {
            let mut d = Dice(self.dice);
            let n = d.next(100);
            let long = d.next(30) as u32;
            self.dice = d.0;
            // It takes a breath only now and then, and never stays at the clock.
            match self.mood {
                _ if self.party() => match self.friend {
                    None => self.begin(Mood::Fetch, 200),
                    Some(f) if f.far == self.far => self.begin(Mood::Cross, 200),
                    // Until the next minute comes.
                    _ => self.begin(Mood::Together, 1200),
                },
                // Bye!
                Mood::Knock if self.friend.is_some() => self.begin(Mood::Cheer, 24),
                Mood::Knock => {
                    self.left = true;
                    self.begin(Mood::Walk, 14 + long);
                }
                Mood::Rest => {}
                _ if d.next(2) == 0 => self.begin(Mood::Rest, 4 + long / 4),
                _ => self.mood = Mood::Rest,
            }
            if self.mood == Mood::Rest && self.more == 0 {
                match n {
                    0..20 if time.is_some() && self.hit.is_none() => self.run_to_the_clock(if long % 2 == 0 { Trick::Bounce } else { Trick::Spin }),
                    20..50 if music => self.begin(Mood::Dance, 60 + long * 2),
                    20..25 => self.begin(Mood::Sleep, 40 + long),
                    26..34 if night => self.begin(Mood::Sleep, 40 + long),
                    52..70 => self.begin(Mood::Ball, 80 + long * 2),
                    70..75 => self.begin(Mood::Hop, 20),
                    75..80 => self.begin(Mood::Look, 20),
                    80..100 if time.is_some() => {
                        self.left = false;
                        self.begin(Mood::Cross, 200);
                    }
                    _ => {
                        // Where there is more room.
                        self.left = if time.is_some() { long % 3 == 0 } else { self.x > 0.6 || self.x > 0.4 && self.left };
                        self.begin(Mood::Walk, 24 + long * 2);
                    }
                }
            }
            self.dice = d.0;
        } else {
            self.more -= 1;
        }
        match self.mood {
            Mood::Dash => {
                self.x = (self.x + 0.05 * k).min(1.0);
                if self.x >= 1.0 {
                    self.hit = Some(0);
                    self.begin(Mood::Knock, 16);
                }
                50
            }
            Mood::Walk => {
                self.x += if self.left { -0.02 } else { 0.02 } * k;
                if self.x > 1.0 && time.is_some() {
                    // On to the other side of the clock.
                    self.x = 1.0;
                    self.begin(Mood::Cross, 200);
                }
                if !(0.0..=1.0).contains(&self.x) {
                    (self.x, self.left) = (self.x.clamp(0.0, 1.0), !self.left);
                }
                60
            }
            Mood::Look if self.at % 10 == 9 => {
                self.left = !self.left;
                60
            }
            Mood::Dance => {
                // From one side to the other, a few steps back each time.
                let ahead = self.at % 24 < 17;
                if self.x >= 1.0 && time.is_some() && self.at > 40 {
                    self.begin(Mood::Cross, 200);
                }
                self.x += if self.left == ahead { -0.013 } else { 0.013 } * k;
                if !(0.0..=1.0).contains(&self.x) {
                    (self.x, self.left) = (self.x.clamp(0.0, 1.0), !self.left);
                }
                60
            }
            Mood::Ball => {
                let to = self.ball().map_or(self.x, |b| b.0);
                if (to - self.x).abs() > 0.04 {
                    self.left = to < self.x;
                    self.x = (self.x + (to - self.x).clamp(-0.032, 0.032)).clamp(0.0, 1.0);
                }
                50
            }
            Mood::Fetch => {
                (self.left, self.x) = (true, self.x - 0.08);
                if self.x <= -1.0 {
                    self.x = -1.0;
                    self.friend = Some(Friend { x: -1.0, far: self.far });
                    self.begin(Mood::Cross, 200);
                }
                50
            }
            Mood::Cross => {
                let before = self.x;
                self.left = false;
                self.x += if before < 1.0 { 0.08 } else { 0.05 };
                if before <= 1.0 && self.x >= 1.0 && self.hit.is_none() {
                    // The digits make way.
                    (self.trick, self.hit) = (Trick::Bounce, Some(0));
                }
                if self.x >= 2.0 {
                    (self.x, self.far, self.left) = (1.0, !self.far, true);
                    self.begin(Mood::Walk, if self.friend.is_some() { 0 } else { 20 });
                }
                50
            }
            Mood::Together => {
                self.left = false;
                let to = 0.6 + 0.35 * (self.at as f32 * 0.09).sin();
                self.x += (to - self.x).clamp(-0.05, 0.05);
                if self.friend.is_none() {
                    self.more = 0;
                }
                50
            }
            Mood::Rest | Mood::Sleep if self.hit.is_none() => 130,
            _ => 60,
        }
    }
    /// The ball it runs after: where on the same way, and how high in dots.
    pub fn ball(&self) -> Option<(f32, f32)> {
        if self.mood != Mood::Ball {
            return None;
        }
        // There and back again, and up from the ground.
        let t = (self.at as f32 * 0.024 + 0.2) % 2.0;
        Some((1.0 - (t - 1.0).abs(), (self.at as f32 * 0.33).sin().abs() * 5.0))
    }
    /// They throw it for a while, and dance for a while.
    fn dancing(&self) -> bool {
        self.mood == Mood::Together && self.at % 224 >= 144
    }
    /// The ball between the two: how far it is from the pet to the friend, and how high in dots.
    pub fn throw(&self) -> Option<(f32, f32)> {
        if self.mood != Mood::Together || self.dancing() {
            return None;
        }
        let t = (self.at % 36) as f32 / 18.0;
        let to = 1.0 - (t - 1.0).abs();
        Some((to, 4.0 + 5.5 * (4.0 * to * (1.0 - to)).sqrt()))
    }
    /// Who comes: somebody else each time.
    pub fn guest(&self, own: Species) -> Species {
        let others: Vec<_> = Species::ALL.into_iter().filter(|s| *s != own).collect();
        // While it leaves, the next minute is there already.
        others[self.shown.unwrap_or(self.time) as usize / 5 % others.len()]
    }
    /// How the friend stands.
    pub fn friend_pose(&self, f: Friend) -> Pose {
        let c = self.clock as f32 + 5.0;
        let going = self.over();
        let mut p = Pose { step: self.clock as usize / 3, left: going != f.far, up: (c * 1.05).sin().abs() * 0.5, wag: (c * 0.6).sin(), blink: self.clock % 37 < 2, ..Pose::default() };
        if self.dancing() {
            (p.tall, p.up) = (1.0 + (c * 0.63).sin() * 0.09, (c * 0.63).cos().max(0.0) * 1.2);
        } else if self.throw().is_some_and(|b| b.0 > 0.8) {
            p.up = 1.8;
        }
        p
    }
    /// Nobody watches it, or it moved out: whatever the clock was going through is over. Returns whether that shows.
    pub fn leave(&mut self) -> bool {
        self.hit = None;
        self.shown.take().is_some_and(|s| s != self.time)
    }
    pub fn pose(&self) -> Pose {
        let c = self.clock as f32;
        // Up and down again, landing softly.
        let jump = |n: u32, high: f32| {
            let t = (self.at % n) as f32 / n as f32;
            (4.0 * t * (1.0 - t) * high, if t < 0.12 || t > 0.9 { 0.86 } else { 1.05 })
        };
        let mut p = Pose { left: self.left != self.far, wag: (c * 0.35).sin() * 0.4, tall: 1.0 + (c * 0.4).sin() * 0.03, blink: self.clock % 31 < 2, lamp: self.clock % 16 < 11, ..Pose::default() };
        match self.mood {
            Mood::Rest | Mood::Look => {}
            Mood::Walk => (p.step, p.up, p.wag) = (self.at as usize / 3, (c * 1.05).sin().abs() * 0.4, (c * 0.8).sin() * 0.6),
            Mood::Dash | Mood::Ball | Mood::Cross | Mood::Fetch => (p.step, p.up, p.wag) = (self.at as usize / 2, (c * 1.5).sin().abs() * 0.7, c.sin()),
            Mood::Knock => ((p.up, p.tall), p.wag) = (jump(8, 2.0), c.sin()),
            Mood::Hop => (p.up, p.tall) = jump(10, 2.2),
            Mood::Cheer => ((p.up, p.tall), p.wag, p.blink) = (jump(8, 2.4), c.sin(), true),
            Mood::Together if !self.dancing() => (p.step, p.up, p.wag) = (self.at as usize / 4, if self.throw().is_some_and(|b| b.0 < 0.2) { 1.8 } else { (c * 1.05).sin().abs() * 0.4 }, c.sin()),
            Mood::Dance | Mood::Together => (p.step, p.tall, p.wag, p.up) = (self.at as usize / 5, 1.0 + (c * 0.63).sin() * 0.09, (c * 0.63).sin(), (c * 0.63).cos().max(0.0) * 0.8),
            Mood::Sleep => (p.blink, p.tall, p.wag, p.lamp) = (true, 0.9 + (c * 0.25).sin() * 0.04, 0.0, self.clock % 24 < 4),
        }
        p
    }
    /// What rises from its head, and how far it has got, from 0 to 1.
    pub fn sign(&self) -> Option<(&'static str, f32)> {
        let s = match self.mood {
            Mood::Cheer => "♥",
            Mood::Dance => "♪",
            Mood::Together if self.dancing() => "♪",
            Mood::Sleep => "z",
            _ => return None,
        };
        Some((s, (self.at % 18) as f32 / 18.0))
    }
}

/// What is kept from one run to the next.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Keep {
    pub pet: Pet,
    pub best: BTreeMap<String, u32>,
    pub memos: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toy {
    Run,
    Snake,
    Merge,
    Pairs,
    Tic,
}
impl Toy {
    pub const ALL: [Toy; 5] = [Toy::Run, Toy::Snake, Toy::Merge, Toy::Pairs, Toy::Tic];
    pub fn name(self) -> &'static str {
        match self {
            Toy::Run => "Pet run",
            Toy::Snake => "Snake",
            Toy::Merge => "2048",
            Toy::Pairs => "Pairs",
            Toy::Tic => "Tic-tac-toe",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Push {
    Up,
    Down,
    Left,
    Right,
    Go,
}

#[derive(Clone, Debug)]
struct Dice(u64);
impl Dice {
    fn next(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }
}

pub const FIELD: (usize, usize) = (20, 12);
/// The track of the run, in units of the interface.
pub const TRACK: (f32, f32) = (420.0, 200.0);
pub const RUNNER: f32 = 42.0;
const START_X: f32 = 40.0;

#[derive(Clone, Debug)]
pub enum Board {
    Run {
        y: f32,
        vy: f32,
        gone: f32,
        posts: Vec<(f32, f32)>,
    },
    Snake {
        body: VecDeque<(usize, usize)>,
        dir: Push,
        turns: VecDeque<Push>,
        food: (usize, usize),
        wait: f32,
    },
    Merge([u32; 16]),
    /// Which picture is on each card, which are found, which lie open, and how long two wrong ones stay so.
    Pairs {
        cards: Vec<usize>,
        found: Vec<bool>,
        open: Vec<usize>,
        wait: f32,
    },
    /// 0 nobody, 1 the user, 2 the computer.
    Tic([u8; 9]),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    Won,
    Lost,
    Draw,
}

#[derive(Clone, Debug)]
pub struct Game {
    pub toy: Toy,
    pub board: Board,
    pub score: u32,
    pub end: Option<End>,
    /// Runs by itself. Until something is pressed, and after the panel was closed, it waits.
    pub going: bool,
    dice: Dice,
}

impl Game {
    pub fn new(toy: Toy, seed: u64) -> Game {
        let mut dice = Dice(seed | 1);
        for _ in 0..8 {
            dice.next(2);
        }
        let board = match toy {
            Toy::Run => Board::Run { y: 0.0, vy: 0.0, gone: 0.0, posts: vec![(TRACK.0 + 60.0, 26.0)] },
            Toy::Snake => Board::Snake { body: [(6, 6), (5, 6), (4, 6)].into(), dir: Push::Right, turns: VecDeque::new(), food: (14, 6), wait: 0.0 },
            Toy::Merge => {
                let mut b = [0; 16];
                drop_tile(&mut b, &mut dice);
                drop_tile(&mut b, &mut dice);
                Board::Merge(b)
            }
            Toy::Pairs => {
                let mut cards: Vec<usize> = (0..16).map(|i| i / 2).collect();
                for i in (1..16).rev() {
                    cards.swap(i, dice.next(i + 1));
                }
                Board::Pairs { cards, found: vec![false; 16], open: vec![], wait: 0.0 }
            }
            Toy::Tic => Board::Tic([0; 9]),
        };
        Game { toy, board, score: 0, end: None, going: false, dice }
    }
    /// Does time matter right now?
    pub fn moves(&self) -> bool {
        self.end.is_none()
            && match &self.board {
                Board::Pairs { wait, .. } => *wait > 0.0,
                _ => self.going,
            }
    }
    /// Whether the arrow keys and the space bar belong to it.
    pub fn keys(&self) -> bool {
        matches!(self.toy, Toy::Run | Toy::Snake | Toy::Merge)
    }
    /// Fewer is better in this one.
    pub fn better(&self, best: Option<u32>) -> bool {
        match self.toy {
            Toy::Tic => false,
            Toy::Pairs => self.end == Some(End::Won) && best.is_none_or(|b| self.score < b),
            _ => self.score > best.unwrap_or(0),
        }
    }

    pub fn push(&mut self, k: Push) {
        if self.end.is_some() {
            return;
        }
        match &mut self.board {
            Board::Run { y, vy, .. } => {
                if matches!(k, Push::Go | Push::Up) {
                    self.going = true;
                    if *y <= 0.0 {
                        *vy = 560.0;
                    }
                }
            }
            Board::Snake { dir, turns, .. } => {
                self.going = true;
                let last = *turns.back().unwrap_or(dir);
                let flat = |p| matches!(p, Push::Left | Push::Right);
                if k != Push::Go && flat(k) != flat(last) && turns.len() < 2 {
                    turns.push_back(k);
                }
            }
            Board::Merge(b) => {
                let Some((next, won)) = slide(b, k) else { return };
                *b = next;
                self.score += won;
                drop_tile(b, &mut self.dice);
                if [Push::Up, Push::Down, Push::Left, Push::Right].into_iter().all(|k| slide(b, k).is_none()) {
                    self.end = Some(End::Lost);
                }
            }
            _ => {}
        }
    }
    /// A card or a square was clicked.
    pub fn tap(&mut self, i: usize) {
        if self.end.is_some() {
            return;
        }
        match &mut self.board {
            Board::Pairs { cards, found, open, wait } => {
                if *wait > 0.0 {
                    // No need to wait for the wrong ones to turn back.
                    (*wait, *open) = (0.0, vec![]);
                }
                if i >= cards.len() || found[i] || open.contains(&i) {
                    return;
                }
                open.push(i);
                if let [a, b] = open[..] {
                    self.score += 1;
                    if cards[a] == cards[b] {
                        (found[a], found[b]) = (true, true);
                        open.clear();
                        if found.iter().all(|f| *f) {
                            self.end = Some(End::Won);
                        }
                    } else {
                        *wait = 0.9;
                    }
                }
            }
            Board::Tic(b) => {
                if i >= 9 || b[i] != 0 {
                    return;
                }
                b[i] = 1;
                self.end = tic_end(b);
                if self.end.is_none() {
                    let free: Vec<usize> = (0..9).filter(|i| b[*i] == 0).collect();
                    // Perfect play would never let anyone win.
                    let to = if self.dice.next(4) == 0 { free[self.dice.next(free.len())] } else { *free.iter().max_by_key(|m| tic_worth(b, **m, 2)).unwrap() };
                    b[to] = 2;
                    self.end = tic_end(b);
                }
            }
            _ => {}
        }
    }
    /// `dt` seconds go by.
    pub fn step(&mut self, dt: f32) {
        if !self.moves() {
            return;
        }
        match &mut self.board {
            Board::Run { y, vy, gone, posts } => {
                let speed = 210.0 + (*gone / 40.0).min(230.0);
                *gone += speed * dt;
                *vy -= 1750.0 * dt;
                *y += *vy * dt;
                if *y <= 0.0 {
                    (*y, *vy) = (0.0, 0.0);
                }
                posts.iter_mut().for_each(|p| p.0 -= speed * dt);
                posts.retain(|p| p.0 > -30.0);
                if posts.last().is_none_or(|p| p.0 < TRACK.0 - 210.0) {
                    posts.push((TRACK.0 + 20.0 + self.dice.next(190) as f32, 20.0 + self.dice.next(4) as f32 * 7.0));
                }
                self.score = (*gone / 50.0) as u32;
                // A little less than what can be seen, or it would feel unfair.
                if posts.iter().any(|(x, h)| *x < START_X + RUNNER - 9.0 && x + 14.0 > START_X + 9.0 && *y < h - 4.0) {
                    self.end = Some(End::Lost);
                }
            }
            Board::Snake { body, dir, turns, food, wait } => {
                *wait += dt;
                let pace = (0.15 - body.len() as f32 * 0.002).max(0.07);
                while *wait >= pace && self.end.is_none() {
                    *wait -= pace;
                    *dir = turns.pop_front().unwrap_or(*dir);
                    let (x, y) = body[0];
                    let next = match dir {
                        Push::Left => (x.wrapping_sub(1), y),
                        Push::Up => (x, y.wrapping_sub(1)),
                        Push::Down => (x, y + 1),
                        _ => (x + 1, y),
                    };
                    let ate = next == *food;
                    // The end of the tail makes room, unless it grows.
                    let stays = body.len() - usize::from(!ate);
                    if next.0 >= FIELD.0 || next.1 >= FIELD.1 || body.iter().take(stays).any(|b| *b == next) {
                        self.end = Some(End::Lost);
                        return;
                    }
                    body.truncate(stays);
                    body.push_front(next);
                    if ate {
                        self.score += 1;
                        let free: Vec<_> = (0..FIELD.0 * FIELD.1).map(|i| (i % FIELD.0, i / FIELD.0)).filter(|c| !body.contains(c)).collect();
                        match free.len() {
                            0 => self.end = Some(End::Won),
                            n => *food = free[self.dice.next(n)],
                        }
                    }
                }
            }
            Board::Pairs { open, wait, .. } => {
                *wait -= dt;
                if *wait <= 0.0 {
                    open.clear();
                }
            }
            _ => {}
        }
    }
}

fn drop_tile(b: &mut [u32; 16], dice: &mut Dice) {
    let free: Vec<usize> = (0..16).filter(|i| b[*i] == 0).collect();
    if !free.is_empty() {
        b[free[dice.next(free.len())]] = if dice.next(10) == 0 { 4 } else { 2 };
    }
}
/// The board after a push and what it was worth; `None` if nothing would move.
fn slide(b: &[u32; 16], k: Push) -> Option<([u32; 16], u32)> {
    let at = |line: usize, i: usize| match k {
        Push::Left => line * 4 + i,
        Push::Right => line * 4 + 3 - i,
        Push::Up => i * 4 + line,
        _ => (3 - i) * 4 + line,
    };
    if k == Push::Go {
        return None;
    }
    let (mut out, mut won) = ([0; 16], 0);
    for line in 0..4 {
        let mut row: Vec<(u32, bool)> = vec![];
        for v in (0..4).map(|i| b[at(line, i)]).filter(|v| *v > 0) {
            match row.last_mut() {
                Some(l) if *l == (v, false) => {
                    *l = (v * 2, true);
                    won += v * 2;
                }
                _ => row.push((v, false)),
            }
        }
        for (i, v) in row.iter().enumerate() {
            out[at(line, i)] = v.0;
        }
    }
    (out != *b).then_some((out, won))
}

const LINES: [[usize; 3]; 8] = [[0, 1, 2], [3, 4, 5], [6, 7, 8], [0, 3, 6], [1, 4, 7], [2, 5, 8], [0, 4, 8], [2, 4, 6]];
fn tic_end(b: &[u8; 9]) -> Option<End> {
    match LINES.iter().find(|l| b[l[0]] != 0 && l.iter().all(|i| b[*i] == b[l[0]])).map(|l| b[l[0]]) {
        Some(1) => Some(End::Won),
        Some(_) => Some(End::Lost),
        None => b.iter().all(|v| *v != 0).then_some(End::Draw),
    }
}
/// How good it is for the computer when `who` takes square `m`.
fn tic_worth(b: &[u8; 9], m: usize, who: u8) -> i32 {
    let mut b = *b;
    b[m] = who;
    let left = b.iter().filter(|v| **v == 0).count() as i32;
    match tic_end(&b) {
        Some(End::Lost) => 10 + left,
        Some(End::Won) => -10 - left,
        Some(End::Draw) => 0,
        None => {
            let next = (0..9).filter(|i| b[*i] == 0).map(|i| tic_worth(&b, i, 3 - who));
            if who == 2 { next.min() } else { next.max() }.unwrap_or(0)
        }
    }
}

/// Words of a song with the second each line begins, from the `[mm:ss.xx]` format.
pub fn lyrics(s: &str) -> Vec<(f64, String)> {
    let stamp = |t: &str| {
        let (m, s) = t.split_once(':')?;
        Some(m.trim().parse::<u32>().ok()? as f64 * 60.0 + s.trim().parse::<f64>().ok().filter(|s| (0.0..60.0).contains(s))?)
    };
    let mut out = vec![];
    for mut rest in s.lines() {
        let mut at = vec![];
        while let Some((t, after)) = rest.trim_start().strip_prefix('[').and_then(|r| r.split_once(']')) {
            let Some(v) = stamp(t) else { break };
            at.push(v);
            rest = after;
        }
        out.extend(at.into_iter().map(|a| (a, rest.trim().to_string())));
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pets_are_drawn_whole() {
        for s in Species::ALL {
            for row in s.picture(0).into_iter().chain(s.picture(1)) {
                assert!(row.len() == WIDE && row.chars().all(|c| ".owdpeta".contains(c)), "{s:?} {row}");
            }
        }
    }
    #[test]
    fn a_pet_gets_hungry_and_is_fed() {
        let mut p = Pet { kind: Some(Species::Dog), food: 1.0, joy: 1.0, at: 1000 };
        assert_eq!(p.feels(1000), (1.0, 1.0));
        assert_eq!(p.feels(1000 + 5 * 3600).0, 0.5);
        p.care(1000 + 5 * 3600, 0.3, 0.0);
        assert!((p.food - 0.8).abs() < 0.01 && p.joy < 1.0);
        assert_eq!(p.feels(i64::MAX / 2), (0.0, 0.0));
        assert_eq!(Pet::default().feels(1_700_000_000).0, 0.8, "a new one is not starved");
    }
    #[test]
    fn a_pet_has_a_life_of_its_own() {
        for (music, night) in [(false, false), (true, false), (false, true)] {
            let (mut s, mut seen) = (Stroll::default(), vec![]);
            for _ in 0..6000 {
                assert!((50..=130).contains(&s.tick(music, night, None)));
                let p = s.pose();
                assert!((0.0..=1.0).contains(&s.x) && (0.0..=2.5).contains(&p.up) && (0.8..1.15).contains(&p.tall) && p.wag.abs() <= 1.0);
                if !seen.contains(&s.mood) {
                    seen.push(s.mood);
                }
            }
            assert_eq!((seen.contains(&Mood::Dance), seen.contains(&Mood::Sleep)), (music, !music));
            assert!([Mood::Rest, Mood::Walk, Mood::Hop, Mood::Look, Mood::Ball].iter().all(|m| seen.contains(m)));
            s.cheer();
            assert!(s.sign().is_some_and(|s| s.0 == "♥"));
        }
    }
    #[test]
    fn a_pet_does_not_stand_around() {
        for music in [false, true] {
            let (mut s, mut still, mut longest, mut beside, mut all) = (Stroll::default(), 0, 0, 0, 0);
            for _ in 0..20_000 {
                let x = s.x;
                let ms = s.tick(music, false, Some(601));
                all += ms;
                beside += if s.x > 0.95 { ms } else { 0 };
                still = if s.x == x && s.mood != Mood::Sleep { still + ms } else { 0 };
                longest = longest.max(still);
            }
            assert!(longest < 9000, "{longest} ms without a step");
            assert!(beside * 4 < all, "{beside} of {all} ms next to the clock");
        }
    }
    #[test]
    fn a_pet_lives_on_both_sides_of_the_clock() {
        for music in [false, true] {
            let (mut s, mut all, mut far, mut turns) = (Stroll::default(), 0, 0, 0);
            for _ in 0..40_000 {
                let was = s.far;
                let ms = s.tick(music, false, Some(601));
                all += ms;
                far += if s.far { ms } else { 0 };
                turns += u64::from(s.far != was);
            }
            assert!((30..70).contains(&(far * 100 / all)), "{far} of {all} ms on the right");
            assert!(all / turns < 20_000, "every {} ms", all / turns);
        }
    }
    #[test]
    fn a_friend_comes_every_five_minutes() {
        for m in 0..1440u16 {
            let mut s = Stroll { dice: m as u64 * 977 + 1, ..Stroll::default() };
            let (mut ms, mut played, mut before) = (0, 0, s.x);
            while ms < 60_000 {
                let far = s.far;
                let t = s.tick(m % 2 == 0, false, Some(m));
                ms += t;
                assert!((-1.0..=2.0).contains(&s.x) && s.friend.is_none_or(|f| (-1.01..=1.0).contains(&f.x)));
                assert!(s.far != far || (s.x - before).abs() < 0.11, "it does not jump");
                before = s.x;
                if s.mood == Mood::Together {
                    assert!(s.friend.is_some_and(|f| f.far != s.far), "one on each side");
                    played += t;
                }
            }
            assert_eq!(played > 35_000, m % 5 == 0, "{played} ms at {m}");
            // The next minute sends it home.
            let mut bye = false;
            for _ in 0..200 {
                s.tick(false, false, Some((m + 1) % 1440));
                bye |= s.mood == Mood::Cheer && s.friend.is_some();
            }
            assert!(s.friend.is_none() || (m + 1) % 5 == 0);
            assert_eq!(bye, m % 5 == 0, "it says goodbye");
            s.tick(false, false, None);
            assert!(s.friend.is_none() && !s.far && (0.0..=1.0).contains(&s.x));
        }
        let guests: Vec<_> = (0..5).map(|i| Stroll { shown: Some(i * 5), ..Stroll::default() }.guest(Species::Robot)).collect();
        assert_eq!(guests, Species::ALL[1..]);
    }
    #[test]
    fn the_clock_is_right_without_a_pet() {
        let of = |m: u16| [None, None, Some((m / 10) as u8), Some((m % 10) as u8)];
        let mut s = Stroll::default();
        s.tick(false, false, Some(34));
        s.leave();
        assert_eq!(s.digits(35, of).map(|d| d.n), of(35));
    }
    #[test]
    fn a_pet_brings_the_next_minute() {
        let of = |m: u16| [Some((m / 600) as u8), Some((m / 60 % 10) as u8), Some((m % 60 / 10) as u8), Some((m % 10) as u8)];
        let told = |s: &Stroll, m: u16| s.digits(m, of).map(|d| d.n);
        let mut s = Stroll::default();
        assert_eq!(told(&s, 754), of(754), "right even if it never moves");
        let (mut played, mut m) = (0, 754);
        s.tick(false, false, Some(m));
        for _ in 0..200 {
            m += 1;
            let (mut steps, mut rolled) = (0, false);
            while told(&s, m) != of(m) || s.hit.is_some() || !rolled {
                s.tick(false, false, Some(m));
                let d = s.digits(m, of);
                assert!(d.iter().all(|d| d.up.abs() <= 5.0 && (0.0..=1.0).contains(&d.seen)));
                rolled |= d[3].seen < 1.0;
                steps += 1;
                assert!(steps < 120, "it takes too long");
            }
            for _ in 0..200 {
                s.tick(false, false, Some(m));
                played += u32::from(s.hit == Some(1));
                assert!(s.hit.is_some() || told(&s, m) == of(m));
            }
        }
        assert!(played > 50, "{played}");
        // After a sleep of the computer nobody rolls through all the minutes.
        s.tick(false, false, Some(100));
        s.hit = None;
        s.tick(false, false, Some(300));
        assert_eq!(told(&s, 300), of(300));
    }
    #[test]
    fn tiles_merge_once() {
        let mut b = [0; 16];
        b[..4].copy_from_slice(&[2, 2, 4, 0]);
        let (l, won) = slide(&b, Push::Left).unwrap();
        assert_eq!((&l[..4], won), (&[4, 4, 0, 0][..], 4));
        assert_eq!(&slide(&b, Push::Right).unwrap().0[..4], &[0, 0, 4, 4]);
        assert_eq!(slide(&b, Push::Down).unwrap().0[12..], [2, 2, 4, 0]);
        assert!(slide(&b, Push::Up).is_none() && slide(&b, Push::Go).is_none());
    }
    #[test]
    fn a_snake_eats_turns_and_hits_the_wall() {
        let mut g = Game::new(Toy::Snake, 7);
        g.step(1.0);
        assert!(!g.moves(), "it waits for a key");
        g.push(Push::Left);
        for _ in 0..40 {
            g.step(0.04);
        }
        assert_eq!((g.score, g.end.clone()), (1, None), "it cannot turn back on itself, and finds the first bite");
        g.push(Push::Up);
        for _ in 0..200 {
            g.step(0.04);
        }
        assert_eq!(g.end, Some(End::Lost));
        assert!(matches!(&g.board, Board::Snake { body, .. } if body.len() == 3 + g.score as usize), "it stays whole");
    }
    #[test]
    fn a_runner_that_jumps_gets_further() {
        let play = |jump: bool| {
            let mut g = Game::new(Toy::Run, 5);
            g.push(Push::Go);
            for _ in 0..3000 {
                let near = matches!(&g.board, Board::Run { posts, .. } if posts.iter().any(|p| p.0 > START_X + 20.0 && p.0 < START_X + RUNNER + 45.0));
                if jump && near {
                    g.push(Push::Go);
                }
                g.step(0.016);
            }
            g.score
        };
        assert!(play(true) > play(false) * 3, "{} {}", play(true), play(false));
    }
    #[test]
    fn all_pairs_can_be_found() {
        let mut g = Game::new(Toy::Pairs, 3);
        let Board::Pairs { cards, .. } = g.board.clone() else { panic!() };
        let other = cards.iter().position(|c| *c != cards[0]).unwrap();
        g.tap(0);
        g.tap(other);
        assert!(g.moves());
        g.step(1.0);
        for p in 0..8 {
            cards.iter().enumerate().filter(|c| *c.1 == p).for_each(|c| g.tap(c.0));
        }
        assert_eq!((g.end.clone(), g.score), (Some(End::Won), 9));
        assert!(g.better(Some(10)) && !g.better(Some(8)));
    }
    #[test]
    fn the_computer_takes_a_win_and_stops_one() {
        let best = |b: [u8; 9]| (0..9).filter(|i| b[*i] == 0).max_by_key(|m| tic_worth(&b, *m, 2)).unwrap();
        assert_eq!(best([2, 2, 0, 1, 1, 0, 0, 0, 0]), 2);
        assert_eq!(best([1, 1, 0, 0, 2, 0, 0, 0, 0]), 2);
        for seed in 0..30 {
            let mut g = Game::new(Toy::Tic, seed);
            (0..9).for_each(|i| g.tap(i));
            assert!(g.end.is_some());
        }
    }
    #[test]
    fn reads_timed_words() {
        let l = lyrics("[ar:Someone]\n[00:12.50]One\n[01:02.00][00:05]Two\n[00:99]no\nplain");
        assert_eq!(l, [(5.0, "Two".to_string()), (12.5, "One".into()), (62.0, "Two".into())]);
    }
}
