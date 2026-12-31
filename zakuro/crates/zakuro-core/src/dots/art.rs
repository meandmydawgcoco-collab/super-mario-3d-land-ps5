//! the old-school walls' levels, 25 blocks wide and 10 high, and the game played in them. A block is 100 wide there, 16 dots.
//! How fast Mario goes, how high he jumps and how he stops was measured in Odyssey's own 2D sections.
use super::Sprites;

pub(super) const COLUMNS: usize = 25;
pub(super) const ROWS: usize = 10;
pub(super) const BLOCK: f32 = 100.0;
/// dots of a block
pub(super) const DOTS: usize = 16;
pub(super) const WIDE: usize = COLUMNS * DOTS;
pub(super) const HIGH: usize = ROWS * DOTS;

/// the sky's colour, whether it's under ground, and the level: `#` ground, `B` bricks, `?` a coin inside, `!` a heart inside,
/// `X` a hard block, `o` a coin, `g` a Goomba, `k` a Koopa Troopa, `<` where he comes in, `>` where he leaves
pub(super) struct Art {
    pub sky: [u8; 3],
    pub cave: bool,
    pub tune: &'static str,
    pub rows: [&'static str; ROWS],
}

pub(super) const ARTS: [Art; 6] = [
    Art { sky: [148, 148, 255], cave: false, tune: "RsBgmM1PL", rows: [
        "                         ",
        "                         ",
        "            oooo         ",
        "                    o    ",
        "      ?     B!BB   o o   ",
        "                         ",
        "                  X    >>",
        "<<       g       XX  g >>",
        "<<  ######  #############",
        "##########  #############",
    ] },
    Art { sky: [8, 8, 16], cave: true, tune: "RsBgmM1UG", rows: [
        "BBBBBBBBBBBBBBBBBBBBBBBBB",
        "                         ",
        "                  ooo    ",
        "     ooo                 ",
        "     B?B       X  BB!    ",
        "                         ",
        "           X           >>",
        "<<  g      X     k     >>",
        "<<  #########  ####  ####",
        "#############  ####  ####",
    ] },
    Art { sky: [148, 148, 255], cave: false, tune: "RsBgmM1PL", rows: [
        "                         ",
        "             o           ",
        "            o o          ",
        "                    oo   ",
        "     o      B!B          ",
        "        XX               ",
        "                    XX >>",
        "<<   X       XXXX    g >>",
        "<<        #         #####",
        "####      #         #####",
    ] },
    Art { sky: [8, 8, 16], cave: true, tune: "RsBgmM1UG", rows: [
        "                         ",
        "      oo                 ",
        "                         ",
        "      BB       ooo       ",
        "  B?B          B!B       ",
        "                         ",
        "        XX          X  >>",
        "<<    XXXX    k     XX >>",
        "<<  ### #### ####### ####",
        "####### #### ####### ####",
    ] },
    Art { sky: [148, 148, 255], cave: false, tune: "RsBgmM1PL", rows: [
        "                         ",
        "                         ",
        "         o   o   o       ",
        "                         ",
        "         B   ?   B       ",
        "                         ",
        "                       >>",
        "<<     k          g    >>",
        "<<  ######  ###  ########",
        "##########  ###  ########",
    ] },
    Art { sky: [8, 8, 16], cave: true, tune: "RsBgmM1UG", rows: [
        "BBBBBBBBBBBBBBBBBBBBBBBBB",
        "                         ",
        "           ooooo         ",
        "                         ",
        "           B?B!B         ",
        "       X                 ",
        "       X               >>",
        "<<    XX     g  g      >>",
        "<<  ################ ####",
        "#################### ####",
    ] },
];

/// a frame, all of Odyssey's
const WALK: f32 = 10.0;
const RUN: f32 = 17.0;
const GAINS: f32 = 0.65;
const GAINS_FAST: f32 = 0.23;
const TURNS: f32 = 2.0;
const JUMP: f32 = 23.5;
/// frames a jump goes on at that: at least, and at most as long as the button is held
const LEAST: u32 = 7;
const MOST: u32 = 10;
const FALLS: f32 = 1.5;
const FASTEST: f32 = 35.0;
/// half of Mario's width and how high he is
const HALF: f32 = 36.0;
const TALL: f32 = 188.0;
/// frames he takes through a pipe
const PIPE: u32 = 40;
const GOOMBA: f32 = 3.2;
const SHELL: f32 = 14.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Goomba,
    Koopa,
    /// lying there, and sliding
    Shell,
    Slides,
    Flat,
    /// knocked off the wall
    Falls,
}

#[derive(Clone, Copy, Debug)]
struct Foe {
    kind: Kind,
    x: f32,
    y: f32,
    speed: [f32; 2],
    for_: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Thing {
    Coin,
    Heart,
    Chip,
}

/// something out of a block
#[derive(Clone, Copy, Debug)]
struct Bit {
    thing: Thing,
    x: f32,
    y: f32,
    speed: [f32; 2],
    for_: u32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Does {
    ComesIn(u32),
    Plays,
    GoesOut(u32),
}

/// what a step of it did
#[derive(Default, Debug)]
pub(super) struct Did {
    pub sounds: Vec<&'static str>,
    pub coins: u32,
    pub heart: bool,
    pub hurt: bool,
    pub out: bool,
}

#[derive(Clone)]
pub(super) struct Game {
    art: &'static Art,
    blocks: [[u8; COLUMNS]; ROWS],
    pub x: f32,
    pub y: f32,
    speed: [f32; 2],
    stands: bool,
    left: bool,
    jumps: u32,
    held: bool,
    turns: bool,
    walked: f32,
    does: Does,
    foes: Vec<Foe>,
    bits: Vec<Bit>,
    /// blocks he hit, and frames since
    bumps: Vec<(usize, usize, u32)>,
    clock: u32,
}

impl Game {
    pub fn new(art: &'static Art) -> Game {
        let mut game = Game { art, blocks: [[b' '; COLUMNS]; ROWS], x: BLOCK, y: BLOCK, speed: [0.0; 2], stands: true, left: false, jumps: 0, held: true, turns: false, walked: 0.0, does: Does::ComesIn(0), foes: Vec::new(), bits: Vec::new(), bumps: Vec::new(), clock: 0 };
        for (row, line) in art.rows.iter().enumerate() {
            for (column, block) in line.bytes().enumerate() {
                let (x, y) = ((column as f32 + 0.5) * BLOCK, (ROWS - 1 - row) as f32 * BLOCK);
                let kind = match block {
                    b'g' => Kind::Goomba,
                    b'k' => Kind::Koopa,
                    _ => {
                        game.blocks[row][column] = block;
                        continue;
                    }
                };
                game.foes.push(Foe { kind, x, y, speed: [-GOOMBA, 0.0], for_: 0 });
            }
        }
        game
    }

    /// once more from the start: what he took stays taken
    pub fn enter(&mut self) {
        let new = Game::new(self.art);
        *self = Game { blocks: self.blocks, clock: self.clock, ..new };
    }

    /// nobody's in it: only the coins shine
    pub fn idle(&mut self) {
        self.clock += 2;
    }

    /// for tests: he'd better jump now, tried out ahead of time
    pub fn leaps(&self) -> bool {
        if self.does != Does::Plays || !self.stands {
            return self.jumps > 0 && self.plan(MOST + 1 - self.jumps.min(MOST)) >= self.plan(0);
        }
        !self.held && self.plan(0) < 100 && [1, 6, 12].into_iter().any(|holds| self.plan(holds) > self.plan(0))
    }

    /// for tests: on top of the last pipe he has to go back a little
    pub fn back(&self) -> bool {
        self.x > (COLUMNS as f32 - 4.2) * BLOCK && self.y > 2.5 * BLOCK
    }

    /// how many frames it goes well when he holds the button that long and just walks on
    fn plan(&self, holds: u32) -> u32 {
        let mut game = self.clone();
        for frame in 0..100 {
            let mut did = Did::default();
            let was = game.x;
            game.frame(1.0, frame < holds, false, &mut did);
            let on_pipe = game.stands && game.x > (COLUMNS as f32 - 2.6) * BLOCK && game.y > 3.5 * BLOCK;
            if did.hurt || on_pipe || frame < 60 && game.x == was && game.stands && !did.out && game.does == Does::Plays {
                return frame;
            }
        }
        100
    }

    fn block(&self, x: f32, y: f32) -> Option<(usize, usize, u8)> {
        let (column, up) = ((x / BLOCK).floor(), (y / BLOCK).floor());
        if column < 0.0 || column >= COLUMNS as f32 {
            // the wall's edges
            return Some((0, 0, b'X'));
        }
        if up >= ROWS as f32 {
            // and its top
            return Some((0, 0, b'X'));
        }
        if up < 0.0 {
            return None;
        }
        let (row, column) = (ROWS - 1 - up as usize, column as usize);
        let block = self.blocks[row][column];
        matches!(block, b'#' | b'B' | b'?' | b'!' | b'X' | b'E' | b'<' | b'>').then_some((row, column, block))
    }

    /// as far as it goes that way: where to, and what's in the way
    fn blocked(&self, x: f32, y: f32, half: f32, tall: f32) -> Option<(usize, usize, u8)> {
        let mut best = None;
        for i in 0..=((tall / 50.0).ceil() as u32) {
            let up = y + (i as f32 * 50.0).min(tall - 1.0) + 0.5;
            // the middle first: that's the block he hits
            for side in [0.0, -half, half] {
                best = best.or(self.block(x + side, up));
            }
        }
        best
    }

    /// 60 times a second
    pub fn frame(&mut self, to: f32, jump: bool, fast: bool, did: &mut Did) {
        self.clock += 1;
        self.bumps.iter_mut().for_each(|bump| bump.2 += 1);
        self.bumps.retain(|bump| bump.2 < 16);
        self.bits(did);
        self.foes(did);
        let fresh = jump && !self.held;
        self.held = jump;
        match self.does {
            Does::ComesIn(frames) => {
                if frames == 0 {
                    did.sounds.push("Dot:Dokan2D:PgOut");
                }
                self.x = BLOCK + (BLOCK + HALF + 4.0) * frames as f32 / PIPE as f32;
                self.walked += 3.0;
                self.does = if frames >= PIPE { Does::Plays } else { Does::ComesIn(frames + 1) };
                return;
            }
            Does::GoesOut(frames) => {
                if frames == 0 {
                    did.sounds.push("Dot:Dokan2D:PgIn");
                }
                self.x += if self.left { -1.0 } else { 1.0 } * (BLOCK + HALF) / PIPE as f32;
                self.walked += 3.0;
                did.out = frames >= PIPE;
                self.does = Does::GoesOut(frames + 1);
                return;
            }
            Does::Plays => {}
        }
        // along: he stops at once when let go, and turns slower than that
        let most = if fast { RUN } else { WALK };
        self.turns = false;
        if to.abs() < 0.3 {
            if self.stands {
                self.speed[0] = 0.0;
            }
        } else {
            let way = to.signum();
            if self.speed[0] * way < 0.0 {
                if self.stands && self.speed[0].abs() > 8.0 {
                    did.sounds.push("Dot:MarioDot:Slip");
                }
                self.turns = self.stands;
                self.speed[0] += way * TURNS;
            } else if self.speed[0].abs() > most {
                self.speed[0] -= way * TURNS.min(self.speed[0].abs() - most);
            } else {
                let gain = if self.speed[0].abs() < WALK { GAINS } else { GAINS_FAST };
                self.speed[0] = way * (self.speed[0].abs() + gain).min(most);
            }
            if self.stands {
                self.left = way < 0.0;
            }
        }
        // up
        if fresh && self.stands {
            self.jumps = 1;
            self.stands = false;
            did.sounds.push("Dot:MarioDot:Jump");
        }
        if self.jumps > 0 {
            self.speed[1] = JUMP;
            self.jumps = if self.jumps < LEAST || jump && self.jumps < MOST { self.jumps + 1 } else { 0 };
        } else {
            self.speed[1] = (self.speed[1] - FALLS).max(-FASTEST);
        }
        let x = self.x + self.speed[0];
        if let Some((.., block)) = self.blocked(x, self.y, HALF, TALL) {
            if (block == b'>' && self.speed[0] > 0.0 || block == b'<' && self.speed[0] < 0.0) && self.stands {
                self.left = block == b'<';
                self.does = Does::GoesOut(0);
                self.speed = [0.0; 2];
                return;
            }
            self.speed[0] = 0.0;
        } else {
            self.x = x;
            self.walked += self.speed[0].abs();
        }
        let y = self.y + self.speed[1];
        self.stands = false;
        match self.blocked(self.x, y, HALF - 4.0, TALL) {
            Some((row, _, _)) if self.speed[1] <= 0.0 => {
                self.y = (ROWS - row) as f32 * BLOCK;
                // from the side it may be one he's in w/ his head
                if self.y > y + 60.0 {
                    self.y = y;
                } else {
                    self.speed[1] = 0.0;
                    self.stands = true;
                }
            }
            Some((row, column, block)) => {
                (self.speed[1], self.jumps) = (0.0, 0);
                self.hits(row, column, block, did);
            }
            None => self.y = y,
        }
        // coins
        for up in [30.0, 100.0, 170.0] {
            let (column, height) = ((self.x / BLOCK) as usize, ((self.y + up) / BLOCK).floor());
            if (0.0..ROWS as f32).contains(&height) && column < COLUMNS {
                let row = ROWS - 1 - height as usize;
                if self.blocks[row][column] == b'o' {
                    self.blocks[row][column] = b' ';
                    did.coins += 1;
                    did.sounds.push("Dot:CoinDot:PgGot");
                }
            }
        }
        if self.y < -220.0 {
            did.hurt = true;
            did.sounds.push("Dot:MarioDot:Dead");
        }
    }

    fn hits(&mut self, row: usize, column: usize, block: u8, did: &mut Did) {
        if !matches!(block, b'B' | b'?' | b'!') {
            return;
        }
        let (x, y) = ((column as f32 + 0.5) * BLOCK, (ROWS - row) as f32 * BLOCK);
        for foe in &mut self.foes {
            if (foe.x - x).abs() < 80.0 && (foe.y - y).abs() < 20.0 && !matches!(foe.kind, Kind::Flat | Kind::Falls) {
                (foe.kind, foe.speed) = (Kind::Falls, [foe.speed[0], 14.0]);
            }
        }
        if block == b'B' {
            self.blocks[row][column] = b' ';
            did.sounds.push("Dot:BlockBrickBreak2D:Break");
            for (way, up) in [(-4.0, 20.0), (4.0, 20.0), (-3.0, 12.0), (3.0, 12.0)] {
                self.bits.push(Bit { thing: Thing::Chip, x, y: y - 50.0, speed: [way, up], for_: 0 });
            }
            return;
        }
        self.blocks[row][column] = b'E';
        self.bumps.push((row, column, 0));
        did.sounds.push("Dot:BlockQuestion2D:Reaction");
        if block == b'?' {
            did.coins += 1;
            did.sounds.push("Dot:CoinDot:PgGot");
            self.bits.push(Bit { thing: Thing::Coin, x, y: y + 50.0, speed: [0.0, 22.0], for_: 0 });
        } else {
            did.sounds.push("Dot:LifeUpItem2D:Appear");
            self.bits.push(Bit { thing: Thing::Heart, x, y: y - 50.0, speed: [0.0; 2], for_: 0 });
        }
    }

    fn bits(&mut self, did: &mut Did) {
        let (x, y) = (self.x, self.y);
        self.bits.retain_mut(|bit| {
            bit.for_ += 1;
            match bit.thing {
                Thing::Coin | Thing::Chip => {
                    bit.speed[1] -= FALLS;
                    bit.x += bit.speed[0];
                    bit.y += bit.speed[1];
                    if bit.thing == Thing::Coin { bit.for_ < 28 } else { bit.y > -50.0 }
                }
                Thing::Heart => {
                    if bit.for_ <= 50 {
                        bit.y += 2.0;
                    }
                    let got = bit.for_ > 30 && (bit.x - x).abs() < 75.0 && (y - 50.0..y + TALL + 40.0).contains(&bit.y);
                    if got {
                        did.heart = true;
                        did.sounds.push("Dot:LifeUpItem2D:Get");
                    }
                    !got
                }
            }
        });
    }

    fn foes(&mut self, did: &mut Did) {
        let plays = self.does == Does::Plays;
        let mut foes = std::mem::take(&mut self.foes);
        let mut slides = Vec::new();
        for foe in &mut foes {
            foe.for_ += 1;
            match foe.kind {
                Kind::Flat => continue,
                Kind::Falls => {
                    foe.speed[1] -= FALLS;
                    foe.x += foe.speed[0];
                    foe.y += foe.speed[1];
                    continue;
                }
                _ => {}
            }
            // they wait until he's there
            if plays || foe.kind == Kind::Slides {
                let ahead = foe.x + foe.speed[0] + foe.speed[0].signum() * 46.0;
                let ground = foe.kind == Kind::Slides || self.block(ahead, foe.y - 10.0).is_some();
                if self.block(ahead, foe.y + 40.0).is_some() || !ground {
                    foe.speed[0] = -foe.speed[0];
                } else {
                    foe.x += foe.speed[0];
                }
                foe.speed[1] = (foe.speed[1] - FALLS).max(-FASTEST);
                let y = foe.y + foe.speed[1];
                if self.block(foe.x, y).is_some() {
                    foe.y = ((y / BLOCK).floor() + 1.0) * BLOCK;
                    foe.speed[1] = 0.0;
                } else {
                    foe.y = y;
                }
            }
            if foe.kind == Kind::Slides {
                slides.push((foe.x, foe.y));
            }
            let near = plays && (foe.x - self.x).abs() < HALF + 40.0 && self.y < foe.y + 90.0 && self.y + TALL > foe.y;
            if !near || foe.for_ < 12 {
                continue;
            }
            let lands = self.speed[1] < 0.0 && self.y > foe.y + 30.0;
            if foe.kind == Kind::Shell {
                (foe.kind, foe.for_) = (Kind::Slides, 0);
                foe.speed[0] = if foe.x < self.x { -SHELL } else { SHELL };
                did.sounds.push("Dot:Nokonoko2D:BlowDown");
            } else if lands {
                foe.for_ = 0;
                foe.kind = if foe.kind == Kind::Goomba { Kind::Flat } else { Kind::Shell };
                foe.speed[0] = 0.0;
                did.sounds.push(if foe.kind == Kind::Flat { "Dot:Kuribo2D:Stomped" } else { "Dot:Nokonoko2D:Stomped" });
            } else {
                did.hurt = true;
                did.sounds.push("Dot:MarioDot:Dead");
            }
            if lands {
                (self.speed[1], self.jumps, self.y) = (JUMP, if self.held { 1 } else { LEAST }, self.y.max(foe.y + 60.0));
            }
        }
        for (x, y) in slides {
            for foe in foes.iter_mut().filter(|foe| matches!(foe.kind, Kind::Goomba | Kind::Koopa)) {
                if (foe.x - x).abs() < 80.0 && (foe.y - y).abs() < 60.0 {
                    (foe.kind, foe.speed) = (Kind::Falls, [foe.speed[0], 14.0]);
                    did.sounds.push("Dot:Nokonoko2D:BlowDown");
                }
            }
        }
        foes.retain(|foe| foe.y > -200.0 && !(foe.kind == Kind::Flat && foe.for_ > 30));
        self.foes = foes;
    }

    /// all of it in dots, from the top left. `him` is off while he isn't in it
    pub fn paint(&self, sprites: &Sprites, him: bool, out: &mut [u16]) {
        let sky = super::packed(self.art.sky);
        out.fill(sky);
        let (cave, clock) = (self.art.cave, self.clock);
        if !cave {
            for (x, y, wide) in [(60, 22, 3), (210, 14, 2), (330, 30, 3)] {
                cloud(out, x, y, wide);
            }
        }
        // out of a block it comes from behind
        for bit in self.bits.iter().filter(|bit| bit.thing == Thing::Heart) {
            sprites.heart.lay(out, bit.x, bit.y, false, false);
        }
        let shine = [0, 0, 0, 1, 2, 1][(clock / 8 % 6) as usize];
        // through a pipe he's behind it
        let behind = him && self.does != Does::Plays;
        if behind {
            self.mario(sprites, out);
        }
        for (row, line) in self.blocks.iter().enumerate() {
            for (column, &block) in line.iter().enumerate() {
                let bump = self.bumps.iter().find(|bump| (bump.0, bump.1) == (row, column)).map_or(0.0, |bump| (bump.2 as f32 / 16.0 * std::f32::consts::PI).sin() * 40.0);
                let (x, y) = ((column as f32 + 0.5) * BLOCK, (ROWS - 1 - row) as f32 * BLOCK + bump);
                match block {
                    b'#' => sprites.ground[usize::from(cave)].lay(out, x, y, false, false),
                    b'B' => sprites.brick[usize::from(cave)].lay(out, x, y, false, false),
                    b'?' | b'!' => sprites.question[shine].lay(out, x, y, false, false),
                    b'E' | b'X' => sprites.empty.lay(out, x, y, false, false),
                    b'o' => sprites.coin[shine].lay(out, x, y + 50.0, false, false),
                    // the pipes lie on their side, two blocks each way
                    b'<' | b'>' if (block == b'<') == (column == 0) && row > 0 && self.blocks[row - 1][column] == block => {
                        let x = if block == b'<' { BLOCK } else { (COLUMNS - 1) as f32 * BLOCK };
                        sprites.pipe[usize::from(block == b'>')].lay(out, x, y, false, false);
                    }
                    _ => {}
                }
            }
        }
        for foe in &self.foes {
            let step = (clock / 12 % 2) as usize;
            let (sprite, over) = match foe.kind {
                Kind::Goomba => (&sprites.goomba[step], false),
                Kind::Flat => (&sprites.goomba[2], false),
                Kind::Koopa => (&sprites.koopa[step], false),
                Kind::Shell | Kind::Slides => (&sprites.koopa[2], false),
                Kind::Falls => (&sprites.goomba[0], true),
            };
            sprite.lay(out, foe.x, foe.y, foe.speed[0] < 0.0, over);
        }
        for bit in &self.bits {
            match bit.thing {
                Thing::Coin => sprites.coin[3 + (bit.for_ / 3 % 4) as usize].lay(out, bit.x, bit.y, false, false),
                Thing::Chip => {
                    let (x, y) = ((bit.x / BLOCK * DOTS as f32) as i32, HIGH as i32 - (bit.y / BLOCK * DOTS as f32) as i32);
                    for (dx, dy) in (0..6).flat_map(|dy| (0..6).map(move |dx| (dx, dy))) {
                        dot(out, x + dx - 3, y + dy - 3, if dx == 5 || dy == 5 { 0 } else { super::packed(if cave { [0, 112, 128] } else { [216, 76, 16] }) });
                    }
                }
                Thing::Heart => {}
            }
        }
        if him && !behind {
            self.mario(sprites, out);
        }
    }

    fn mario(&self, sprites: &Sprites, out: &mut [u16]) {
        let which = if !self.stands && self.does == Does::Plays {
            3
        } else if self.turns {
            5
        } else if self.speed[0] != 0.0 || self.does != Does::Plays {
            [1, 2, 4][(self.walked / 45.0) as usize % 3]
        } else {
            0
        };
        sprites.mario[which].lay(out, self.x, self.y, self.left, false);
    }
}

pub(super) fn dot(out: &mut [u16], x: i32, y: i32, colour: u16) {
    if (0..WIDE as i32).contains(&x) && (0..HIGH as i32).contains(&y) {
        out[y as usize * WIDE + x as usize] = colour;
    }
}

fn cloud(out: &mut [u16], x: i32, y: i32, wide: i32) {
    for part in 0..wide {
        let (middle, round) = (x + part * 12, if part == wide / 2 { 9 } else { 7 });
        for (dx, dy) in (-round..=round).flat_map(|dy| (-round..=round).map(move |dx| (dx, dy))) {
            if dx * dx + dy * dy <= round * round && dy < 5 {
                dot(out, middle + dx, y + dy, super::packed(if dy > 2 { [186, 214, 255] } else { [252, 252, 252] }));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_jumps_as_high_as_in_odyssey() {
        for (held, most) in [(1, 336.5), (30, 407.0)] {
            let mut game = Game::new(&ARTS[2]);
            (game.does, game.held, game.x, game.y) = (Does::Plays, false, 250.0, 100.0);
            let mut high = 0.0f32;
            for i in 0..80 {
                game.frame(0.0, i < held, false, &mut Did::default());
                high = high.max(game.y - 100.0);
            }
            assert!((high - most).abs() < 8.0, "{high}");
            assert!(game.stands);
        }
    }

    /// a simple player gets through all of them
    #[test]
    fn all_can_be_played() {
        for (number, art) in ARTS.iter().enumerate() {
            assert!(art.rows.iter().all(|row| row.len() == COLUMNS));
            // plans: when he jumps, by places, looked for at random
            let mut chance = 12345u32;
            let done = (0..20_000).any(|_| {
                let mut game = Game::new(art);
                let (mut jump, mut wait) = (0u32, 0u32);
                for _ in 0..1500 {
                    chance ^= chance << 13;
                    chance ^= chance >> 17;
                    chance ^= chance << 5;
                    if jump == 0 && game.stands && chance % 23 == 0 {
                        jump = 2 + chance / 23 % 14;
                    }
                    if wait == 0 && chance % 90 == 1 {
                        wait = chance / 90 % 40;
                    }
                    let mut did = Did::default();
                    game.frame(if wait > 0 { 0.0 } else { 1.0 }, jump > 0, false, &mut did);
                    (jump, wait) = (jump.saturating_sub(1), wait.saturating_sub(1));
                    if did.hurt {
                        return false;
                    }
                    if did.out {
                        return true;
                    }
                }
                false
            });
            assert!(done, "number {number} can't be done");
        }
    }
}
