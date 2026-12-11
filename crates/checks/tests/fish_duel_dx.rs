//! Fish Duel DX (fish_duel_dx.ev3s) played by two bots in the simulator: the whole
//! round runs without a VM error, fish are caught, the shark comes, the round ends with a result
//! screen, and every displayed frame is complete (the game redraws the whole screen each frame).
//!
//! `FISH_DX_FRAMES=<dir>` writes the displayed LCD as PNG ten times per second and the tones
//! as `sound.txt` (for a video, see game/video.py);
//! `FISH_DX_FONTS=builtin` uses the built-in font instead of the brick fonts in reference/fonts.

mod common;

use common::decode_replay;
use ev3_compiler::{compile, CompileOptions, Compiled};
use ev3_vm::{BrickButton, RunState, Vm, VmConfig};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

struct Game {
    vm: Vm,
    c: Compiled,
    frames: Option<PathBuf>,
    next_png: f64,
    png_no: u32,
    /// the moves as the game took them, tick by tick: one number per channel (steps of reel B,
    /// reel C, touch 1, touch 2)
    moves: Vec<f32>,
}

impl Game {
    fn new() -> Game {
        Game::with_speed(None)
    }

    /// `ips`: bytecode instructions per second of the simulated brick (None = the default).
    fn with_speed(ips: Option<f64>) -> Game {
        Game::made(ips, false)
    }

    /// `intro`: with the opening film (the other tests start at the title).
    fn made(ips: Option<f64>, intro: bool) -> Game {
        let mut src = std::fs::read_to_string(root().join("fish_duel_dx.ev3s")).unwrap();
        assert!(src.contains("\nvar i_on = 1\n") && src.contains("\nvar s_on = 1\n"));
        if !intro {
            src = src.replace("\nvar i_on = 1\n", "\nvar i_on = 0\n").replace("\nvar s_on = 1\n", "\nvar s_on = 0\n");
        }
        let p = ev3_lang::parse(&src).unwrap();
        let c = compile(&p, &CompileOptions::default()).unwrap();
        // the brick's own fonts, if an EV3 Studio checkout with them is around (else the built-in ones)
        let fonts = std::env::var("EV3_STUDIO").map(PathBuf::from).unwrap_or_else(|_| root().join("../ev3-studio")).join("reference/fonts");
        let builtin = std::env::var("FISH_DX_FONTS").map(|v| v == "builtin").unwrap_or(false);
        let mut cfg = VmConfig { font_dir: (fonts.exists() && !builtin).then_some(fonts), ..Default::default() };
        if let Some(ips) = ips {
            cfg.instructions_per_second = ips;
        }
        let vm = Vm::new(&c.bytes, cfg).unwrap();
        let frames = std::env::var("FISH_DX_FRAMES").ok().map(PathBuf::from);
        if let Some(d) = &frames {
            std::fs::create_dir_all(d).unwrap();
        }
        Game { vm, c, frames, next_png: 0.0, png_no: 0, moves: vec![] }
    }

    fn num(&self, name: &str) -> f32 {
        self.vm.global_f32(self.c.global(name).unwrap_or_else(|| panic!("no global {name}")).offset)
    }

    /// The check number of the round: 36 bits in the three parts of `rp_check`.
    fn check(&self) -> u64 {
        self.arr("rp_check").iter().rev().fold(0, |sum, p| sum * 4096 + *p as u64)
    }

    fn arr(&self, name: &str) -> Vec<f32> {
        let h = self.vm.global_i16(self.c.global(name).unwrap_or_else(|| panic!("no global {name}")).offset);
        self.vm.array_f32(h).unwrap_or_else(|| panic!("{name} is not a number array"))
    }

    fn run(&mut self, t: f64) {
        while self.vm.time() < t {
            // short steps: the moves of a tick (rp_v) are read right after the tick is counted,
            // before the next tick writes its own
            let step = (self.vm.time() + 0.004).min(t).max(self.vm.time() + 1e-6);
            let st = self.vm.run_until(step);
            assert!(!matches!(st, RunState::Error(_)), "VM error at {step}: {st:?}");
            let ticks = self.num("rp_n") as usize;
            if ticks * 4 < self.moves.len() {
                self.moves.clear();
            }
            if ticks * 4 > self.moves.len() {
                self.moves.extend(self.arr("rp_v"));
                assert_eq!(self.moves.len(), ticks * 4, "every tick was seen");
            }
            if let Some(dir) = &self.frames {
                while self.vm.time() >= self.next_png {
                    std::fs::write(dir.join(format!("f{:05}.png", self.png_no)), self.vm.lcd().to_png(4)).unwrap();
                    self.png_no += 1;
                    self.next_png += 0.1;
                }
            }
        }
    }

    fn press_center(&mut self, at: f64) {
        self.press(BrickButton::Enter, at);
    }

    fn press(&mut self, b: BrickButton, at: f64) {
        self.run(at);
        self.vm.set_button(b, true);
        self.run(at + 0.15);
        self.vm.set_button(b, false);
    }

    /// Runs until `ready` holds (at most `max` seconds).
    fn run_while(&mut self, max: f64, mut ready: impl FnMut(&Game) -> bool) -> bool {
        let end = self.vm.time() + max;
        while self.vm.time() < end {
            if ready(self) {
                return true;
            }
            let t = self.vm.time() + 0.05;
            self.run(t);
        }
        ready(self)
    }

    /// The program as the replay page starts it: LEFT and RIGHT held down, then seed and moves.
    fn replaying(seed: u32, moves: &[f32]) -> Game {
        let mut r = Game::new();
        r.vm.set_button(BrickButton::Left, true);
        r.vm.set_button(BrickButton::Right, true);
        r.run(0.5);
        r.vm.set_button(BrickButton::Left, false);
        r.vm.set_button(BrickButton::Right, false);
        assert_eq!(r.num("rp_mode"), 1.0);
        r.set_num("rp_seed", seed as f32);
        r.set_arr("rp_log", moves);
        r
    }

    fn set_num(&mut self, name: &str, v: f32) {
        let off = self.c.global(name).unwrap_or_else(|| panic!("no global {name}")).offset;
        assert!(self.vm.set_global_f32(off, v));
    }

    /// One element of an array of the program.
    fn poke(&mut self, name: &str, i: usize, v: f32) {
        let mut a = self.arr(name);
        a[i] = v;
        self.set_arr(name, &a);
    }

    /// Something of `kind` in fish slot `slot`, swimming to the right from x at height y.
    fn put(&mut self, slot: usize, kind: f32, x: f32, y: f32, speed: f32) {
        for (name, v) in [("f_k", kind), ("f_x", x), ("f_y0", y), ("f_y", y), ("f_v", speed), ("f_ph", 0.0), ("f_st", 0.0)] {
            self.poke(name, slot, v);
        }
    }

    /// An empty sea where nothing comes by itself: no fish, shark, jellyfish, crowd, king fish
    /// or storm, and reels that do not shake (the tests put things there one at a time).
    fn calm(&mut self) {
        self.set_arr("f_st", &[-1.0; 6]);
        self.set_arr("f_w", &[99.0; 6]);
        for (name, v) in [("sh_t", 99.0), ("j_t", 99.0), ("fz_t", 999.0), ("fz_on", 0.0), ("kg_t", 999.0), ("kg_go", 0.0), ("wx", 0.0), ("o_rm", 1.0)] {
            self.set_num(name, v);
        }
    }

    /// The picture of this moment as `<name>.png` (when FISH_DX_FRAMES names a folder).
    fn snap(&self, name: &str) {
        if let Some(dir) = &self.frames {
            std::fs::write(dir.join(format!("{name}.png")), self.vm.lcd().to_png(4)).unwrap();
        }
    }

    fn set_arr(&mut self, name: &str, v: &[f32]) {
        let h = self.vm.global_i16(self.c.global(name).unwrap_or_else(|| panic!("no global {name}")).offset);
        assert!(self.vm.set_array_f32(h, v), "{name} is not a number array");
    }

    /// What decides how the round goes on: scores, fish, shark, random numbers.
    fn state(&self) -> Vec<Vec<f32>> {
        let mut out: Vec<Vec<f32>> = ["p_sc", "p_n", "p_d", "p_f", "f_st", "f_k", "f_x", "f_y", "f_v", "b_x", "b_y", "ev", "rp_check"].iter().map(|n| self.arr(n)).collect();
        out.push(["rnd_x", "anim", "sh_st", "sh_x", "sh_y", "sh_t", "ev_n", "mult", "rp_n", "fz_t", "fz_on", "kg_t", "kg_go", "wx", "wx_t"].iter().map(|n| self.num(n)).collect());
        out
    }

    fn texts(&self) -> Vec<String> {
        self.vm.text_log().iter().map(|t| t.text.clone()).collect()
    }

    /// The displayed picture has the Chinese characters of `text` at (x, y), as `screen.text`
    /// lays them out (`scale` 2 = large font). The brick-font letters in between are skipped.
    fn shows(&self, text: &str, x: i32, y: i32, scale: i32) -> bool {
        let lcd = self.vm.lcd();
        let mut x = x;
        for ch in text.chars() {
            if ch.is_ascii() {
                x += 8 * scale;
                continue;
            }
            let g = ev3_glyphs::glyph(ch).unwrap_or_else(|| panic!("no glyph for {ch}"));
            for r in 0..12 {
                for c in 0..g.advance as i32 {
                    if lcd.pixel(x + c * scale, y + r * scale) != g.pixel_at(c, r) {
                        return false;
                    }
                }
            }
            x += g.advance as i32 * scale;
        }
        true
    }
}

/// The ports the game starts with: P1 motor A + sensor 1, P2 motor D + sensor 4 (motors are
/// counted from 0, sensors from 1).
const MOTOR: [u8; 2] = [0, 3];
const TOUCH: [u8; 2] = [1, 4];

/// Instructions per second of the slow simulated brick the round is played on.
const SLOW_BRICK: f64 = 40_000.0;

/// Reads the QR code on the screen like a phone camera would (4x enlarged, white margin).
fn read_qr(lcd: &ev3_vm::Lcd, version: usize) -> Result<String, String> {
    let (w, h) = (4 * 178 + 80, 4 * 128 + 80);
    let mut img = rqrr::PreparedImage::prepare_from_greyscale(w, h, |x, y| {
        let (px, py) = (x as i32 - 40, y as i32 - 40);
        let on = px >= 0 && py >= 0 && lcd.pixel(px / 4, py / 4);
        if on {
            0
        } else {
            255
        }
    });
    let grids = img.detect_grids();
    let grid = grids.first().ok_or("no QR code found")?;
    let (meta, content) = grid.decode().map_err(|e| format!("{e:?}"))?;
    if meta.version.0 != version {
        return Err(format!("version {} instead of {version}", meta.version.0));
    }
    Ok(content)
}

/// A player: turns the reel towards the next fish, strikes, reels in. `speed` = hook speed in
/// px/s, `sloppy` = strikes a little late.
struct Bot {
    p: usize,
    depth: f64,
    speed: f64,
    sloppy: f64,
    press_until: f64,
    /// lets go of the reel once while a fish of this kind is on the hook ("the fish gets away")
    drop_kind: Option<f32>,
    dropping: bool,
    /// keeps a hooked fish in the shark's way instead of reeling it in
    bait: bool,
    /// uses its item with the brick button
    items: bool,
}

impl Bot {
    fn step(&mut self, g: &mut Game, dt: f64) {
        let p = self.p;
        let hx = 44.0 + 90.0 * p as f32;
        let (st, kind, fx, fy, fv) = (g.arr("f_st"), g.arr("f_k"), g.arr("f_x"), g.arr("f_y"), g.arr("f_v"));
        let hooked = g.arr("p_f")[p];
        let hw = g.arr("k_hw");
        let now = g.vm.time();
        let motor = MOTOR[p];
        // where the game has the hook (it follows the reel)
        self.depth = g.arr("p_d")[p] as f64;
        let mut target = self.depth;
        let mut hold = true;
        if hooked >= 0.0 {
            target = 0.0;
            if self.bait && g.num("sh_st") >= 1.0 {
                target = (g.num("sh_y") as f64 - 40.0).clamp(8.0, 80.0);
            }
            if self.drop_kind == Some(kind[hooked as usize]) {
                hold = false;
                self.dropping = true;
            }
        } else {
            if self.dropping {
                // the fish got away: from now on this player holds on
                self.dropping = false;
                self.drop_kind = None;
            }
            // the fish that reaches the hook first
            let mut best: Option<(f32, usize)> = None;
            // where a thing can be struck: at the hook, the eel in the middle between the hooks
            let at = |i: usize| if kind[i] == 6.0 { 89.0 } else { hx };
            for i in 0..6 {
                if st[i] != 0.0 {
                    continue;
                }
                let eta = (at(i) - fx[i]) / fv[i];
                if eta > -0.1 && best.is_none_or(|(b, _)| eta < b) {
                    best = Some((eta, i));
                }
            }
            if let Some((_, i)) = best {
                target = (fy[i] as f64 - 40.0).clamp(4.0, 80.0);
                let dx = (fx[i] - at(i)).abs() as f64;
                let lead = self.sloppy * fv[i].abs() as f64;
                let reach = if kind[i] == 6.0 { 12.0 } else { hw[kind[i] as usize] as f64 };
                if dx + lead <= reach && (self.depth - target).abs() < 5.0 && now > self.press_until + 0.3 {
                    self.press_until = now + 0.08;
                }
            }
        }
        // the item: the net when a fish is close to the hook, what a chest gave at once
        let item = g.arr("p_it")[p];
        let near = (0..6).any(|i| st[i] == 0.0 && kind[i] <= 3.0 && (fx[i] - hx).abs() < 24.0 && (fy[i] - 40.0 - self.depth as f32).abs() < 16.0);
        if self.items && hooked < 0.0 && (item >= 2.0 || item == 1.0 && near) && now > self.press_until + 0.3 {
            // the sensor held down uses the item
            self.press_until = now + 0.8;
        }
        if hold {
            let step = self.speed * dt;
            let turn = (target - self.depth).clamp(-step, step) * 3.0;
            let deg = g.vm.motor(motor).degrees;
            g.vm.set_motor_position(motor, deg + turn);
        }
        // not held: the fish pulls the free reel
        g.vm.hold_motor(motor, hold);
        g.vm.set_touch(TOUCH[p], now < self.press_until);
    }
}

#[test]
fn bots_play_a_round() {
    // a brick that is too slow for 10 pictures per second: the game leaves pictures out, the
    // round still takes 60 seconds
    let mut g = Game::with_speed(Some(SLOW_BRICK));
    // title
    g.run(1.5);
    assert!(g.shows("釣魚對決", 41, 41, 2), "title\n{}", g.vm.lcd().to_ascii());
    assert!(g.vm.lcd().count_in(0, 119, 178, 9) > 1200, "sea bed drawn\n{}", g.vm.lcd().to_ascii());
    g.press_center(3.0);
    // 5 4 3 2 1 GO
    g.run(8.5);
    let t = g.texts();
    assert!(t.contains(&"5".to_string()) && t.contains(&"3".to_string()) && t.contains(&"1".to_string()), "countdown shown");
    let round = g.num("round_s") as f64;
    let mut bots = [
        Bot { p: 0, depth: 0.0, speed: 38.0, sloppy: 0.02, press_until: 0.0, drop_kind: None, dropping: false, bait: true, items: true },
        Bot { p: 1, depth: 0.0, speed: 40.0, sloppy: 0.03, press_until: 0.0, drop_kind: Some(2.0), dropping: false, bait: false, items: true },
    ];
    let start = g.vm.time();
    let (mut shark_seen, mut double_seen, mut hooked_seen) = (false, false, false);
    let mut go_seen = false;
    let mut pushes = g.vm.lcd_pushes();
    let mut last_ev = String::new();
    let mut paused = false;
    while g.num("tleft") > 0.0 && g.vm.time() < start + round + 9.0 {
        // the center button pauses the round: nothing moves and the clock stands still
        if !paused && g.vm.time() > start + 20.0 {
            paused = true;
            let at = g.vm.time();
            g.press_center(at);
            g.run(at + 0.5);
            assert!(g.shows("暫停", 65, 44, 2) && g.shows("按中鍵繼續", 59, 73, 1), "pause sign\n{}", g.vm.lcd().to_ascii());
            let before = (g.num("tleft"), g.arr("f_x"), g.arr("p_d"), g.arr("p_sc"), g.num("frames"), g.vm.lcd().as_bytes().to_vec());
            // the reels are free while paused: turning them changes nothing
            for m in MOTOR {
                let deg = g.vm.motor(m).degrees;
                g.vm.set_motor_position(m, deg + 90.0);
            }
            g.run(at + 3.0);
            let after = (g.num("tleft"), g.arr("f_x"), g.arr("p_d"), g.arr("p_sc"), g.num("frames"), g.vm.lcd().as_bytes().to_vec());
            assert!(before == after, "the game stands still while paused");
            g.press_center(at + 3.0);
            g.run(at + 3.8);
            let (tl, d) = (g.num("tleft"), g.arr("p_d"));
            assert!(tl < before.0 && tl > before.0 - 1.0, "the clock goes on where it stopped: {} -> {tl}", before.0);
            assert!((0..2).all(|p| (d[p] - before.2[p]).abs() < 12.0), "hooks stay where they were: {:?} -> {d:?}", before.2);
            assert!(!g.shows("暫停", 65, 44, 2), "pause sign gone");
        }
        let t = g.vm.time() + 0.02;
        g.run(t);
        for b in bots.iter_mut() {
            b.step(&mut g, 0.02);
        }
        if g.frames.is_some() {
            let ev = (g.num("sh_st"), g.arr("p_pop"), g.arr("p_popv"), g.num("mult"));
            let key = format!("shark {} pop {:?} {:?} x{}", ev.0, ev.1.iter().map(|v| *v > 0.0).collect::<Vec<_>>(), ev.2, ev.3);
            if key != last_ev {
                eprintln!("t={:.1} frame {} {key} scores {:?}", g.vm.time(), g.png_no, g.arr("p_sc"));
                last_ev = key;
            }
        }
        shark_seen |= g.num("sh_st") == 2.0;
        double_seen |= g.num("mult") == 2.0;
        hooked_seen |= g.arr("p_f").iter().any(|&f| f >= 0.0);
        // every displayed frame is whole: score bar, boat hull and sea bed are on it
        if g.vm.lcd_pushes() != pushes {
            pushes = g.vm.lcd_pushes();
            go_seen |= g.shows("開始！", 53, 55, 2);
            let lcd = g.vm.lcd();
            assert!(lcd.pixel(60, 0) && lcd.pixel(120, 9), "score bar missing at t={t}\n{}", lcd.to_ascii());
            assert!(lcd.pixel(89, 26), "boat missing at t={t}\n{}", lcd.to_ascii());
            assert!(lcd.pixel(5, 126), "sea bed missing at t={t}\n{}", lcd.to_ascii());
        }
    }
    assert!(paused, "the pause was tried");
    eprintln!("round: scores {:?} fish {:?} events {} | ev (kind, player) {:?}", g.arr("p_sc"), g.arr("p_n"), g.num("ev_n"), g.arr("ev").iter().take(g.num("ev_n") as usize).map(|e| (*e as u32 / 2 % 13, *e as u32 % 2)).collect::<Vec<_>>());
    let sc = g.arr("p_sc");
    let n = g.arr("p_n");
    assert!(hooked_seen && n[0] >= 3.0, "P1 lands fish: scores {sc:?}, fish {n:?}");
    assert!(sc[0] > 0.0 && sc[1] >= 0.0);
    assert!(shark_seen, "the shark crossed");
    assert!(double_seen, "double points in the last seconds");
    assert!(go_seen, "開始！ shown at the start of the round");
    // 600 ticks of game logic in 60 seconds, although the slow brick left pictures out
    let took = g.vm.time() - start;
    assert_eq!(g.num("rp_n") as f64, round * 10.0);
    assert!(took < round + 5.0, "the round (with 3.4 s of pause) took {took} s");
    let frames = g.num("frames") as f64;
    eprintln!("pictures drawn in the round: {frames} of {}", round * 10.0);
    assert!(frames > round * 4.0 && frames < round * 10.0, "frames {frames}");
    // motors are released at the end, result screen follows
    let end = g.vm.time();
    g.run(end + 1.0);
    assert!(g.shows("時間到！", 41, 55, 2), "time up\n{}", g.vm.lcd().to_ascii());
    let at_end = g.state();
    g.run(end + 3.5);
    if sc[0] != sc[1] {
        // the winner's show: the cup comes up on the winner's side, then fireworks at night
        // over the name (white on black: most of the screen is black), then the result
        let w = if sc[0] > sc[1] { 1.0 } else { 2.0 };
        assert_eq!((g.num("winner"), g.num("v_on")), (w, 1.0));
        assert!(g.run_while(3.0, |g| g.num("anim") > 4.0), "the show goes on: anim {} v_on {} choice {} t {} end {end}", g.num("anim"), g.num("v_on"), g.num("choice"), g.vm.time());
        let black = g.vm.lcd().to_ascii().chars().filter(|c| *c == '#').count();
        assert!(black > 178 * 128 * 6 / 10, "night: {black} black pixels");
        assert!(g.num("v_b") >= 1.0 && g.vm.sound_log().iter().any(|s| s.frequency == 147), "a rocket went off with a pop");
        assert!(g.run_while(6.0, |g| g.num("v_on") == 0.0), "the show ends");
        assert!(g.run_while(1.0, |g| g.num("v_up") == 1.0), "the points have counted up");
    }
    assert!(g.shows("P1 獲勝！", 29, 37, 2) || g.shows("P2 獲勝！", 29, 37, 2) || g.shows("平手！", 53, 37, 2), "result\n{}", g.vm.lcd().to_ascii());
    assert!(g.shows("最高 ", 24, 91, 1), "best score line\n{}", g.vm.lcd().to_ascii());
    assert_eq!(g.num("best"), sc[0].max(sc[1]));
    // sounds: strike, catch and the shark warning were played
    let freqs: Vec<i32> = g.vm.sound_log().iter().map(|s| s.frequency as i32).collect();
    for f in [2093, 1568, 165] {
        assert!(freqs.contains(&f), "tone {f} Hz missing");
    }
    // for the video: every tone as "time frequency duration_ms volume"
    if let Some(dir) = &g.frames {
        let lines: Vec<String> = g.vm.sound_log().iter().map(|e| format!("{} {} {} {}", e.time, e.frequency, e.duration_ms, e.volume)).collect();
        std::fs::write(dir.join("sound.txt"), lines.join("\n")).unwrap();
    }
    // DOWN on the result screen: the replay link as a QR code, worked out on the brick
    g.run(end + 4.0);
    assert!(g.run_while(4.0, |g| g.shows("上鍵：完整回放", 47, 104, 1)), "second hint\n{}", g.vm.lcd().to_ascii());
    assert!(g.run_while(4.0, |g| g.shows("中鍵再玩 下鍵回放", 37, 104, 1)), "hint\n{}", g.vm.lcd().to_ascii());
    // (held for half a second: on this slow brick a picture of the result screen takes longer
    // than a short tap, and the buttons are read once per picture)
    let at = g.vm.time();
    g.vm.set_button(BrickButton::Down, true);
    g.run(at + 0.5);
    g.vm.set_button(BrickButton::Down, false);
    let (t0, i0) = (g.vm.time(), g.vm.instructions());
    while !g.shows("看回放", 131, 46, 1) && g.vm.time() < t0 + 60.0 {
        let t = g.vm.time() + 0.1;
        g.run(t);
    }
    let (made_s, made_i) = (g.vm.time() - t0, g.vm.instructions() - i0);
    eprintln!("QR code after {made_s:.1} s (simulated), {made_i} instructions");
    assert!(made_s < 15.0, "QR code took {made_s} s; choice {} qi {} qn {}\n{}", g.num("choice"), g.num("qi"), g.num("qn"), g.vm.lcd().to_ascii());
    // a QR reader finds the link in the picture ...
    let link = read_qr(g.vm.lcd(), 5).unwrap_or_else(|e| panic!("QR code not readable: {e}\n{}", g.vm.lcd().to_ascii()));
    // ... and it says what happened in the round
    let (ev, ev_n) = (g.arr("ev"), g.num("ev_n") as usize);
    let mut pairs = vec![sc[0] as u32, sc[1] as u32, 45 * 13 + ev_n as u32];
    pairs.extend((0..44).map(|i| if i < ev_n { ev[i] as u32 } else { 0 }));
    const B36: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let payload: String = pairs.iter().flat_map(|v| [B36[(v / 36) as usize] as char, B36[(v % 36) as usize] as char]).collect();
    assert_eq!(link, format!("https://cheerawab.github.io/fishing-dx/#{payload}"));
    // (the log holds 44 events; these bots stay below that, so nothing is cut off)
    assert!(ev_n > 8 && ev_n < 44, "{ev_n} events");
    let (mut fish, mut kinds) = ([0.0f32; 2], [0u32; 13]);
    let mut last_step = 0;
    for e in &ev[..ev_n] {
        let e = *e as u32;
        let (p, kind, step) = ((e % 2) as usize, (e / 2 % 13) as usize, e / 26);
        assert!(step >= last_step && step < 49, "events are in time order");
        last_step = step;
        kinds[kind] += 1;
        if kind < 4 {
            fish[p] += 1.0;
        }
    }
    // (the points of a catch depend on the streak and on a chest's double: checked while playing)
    // (what a net caught is not in the log: at most 4 fish each)
    assert!((0..2).all(|p| fish[p] <= n[p] && n[p] <= fish[p] + 4.0), "the events add up to the fish that were landed: {fish:?} {n:?}");
    assert!(kinds[6] > 0, "the shark is in the log: {kinds:?}");
    // (a chest's item is used in `things_in_the_water`: whether a chest comes up here is luck)
    assert!(kinds[12] >= 1, "a net was thrown: {kinds:?}");
    if let Some(dir) = &g.frames {
        std::fs::write(dir.join("qr.png"), g.vm.lcd().to_png(4)).unwrap();
        std::fs::write(dir.join("link.txt"), &link).unwrap();
    }
    // CENTER: back to the result screen
    let at = g.vm.time();
    g.press_center(at + 0.2);
    assert!(g.run_while(3.0, |g| g.shows("最高 ", 24, 91, 1)), "result screen again\n{}", g.vm.lcd().to_ascii());

    // UP: the full replay, as pages of a big QR code
    let at = g.vm.time();
    g.press(BrickButton::Up, at + 1.5);
    let mut words: Vec<u32> = vec![];
    let mut links: Vec<String> = vec![];
    let pages;
    let (t0, i0) = (g.vm.time(), g.vm.instructions());
    let mut page = 0;
    loop {
        assert!(g.run_while(60.0, |g| g.num("rp_page") as usize == page && g.num("rp_show") == 1.0), "page {page}: program {:?}, choice {} rp_page {} rp_show {} at {:.1} s; anim {} v_on {} wx {} fz {} f_st {:?} f_k {:?} f_x {:?} f_w {:?} rp_pages {} qn {}\n{}", g.vm.state(), g.num("choice"), g.num("rp_page"), g.num("rp_show"), g.vm.time(), g.num("anim"), g.num("v_on"), g.num("wx"), g.num("fz_on"), g.arr("f_st"), g.arr("f_k"), g.arr("f_x"), g.arr("f_w"), g.num("rp_pages"), g.num("qn"), g.vm.lcd().to_ascii());
        let at = g.vm.time();
        g.run(at + 0.3);
        assert!(g.shows("下鍵返回", 128, 110, 1));
        if page == 0 {
            eprintln!("first big QR code after {:.1} s (simulated), {} instructions", g.vm.time() - t0, g.vm.instructions() - i0);
        }
        let text = read_qr(g.vm.lcd(), 10).unwrap_or_else(|e| panic!("big QR code not readable: {e}\n{}", g.vm.lcd().to_ascii()));
        if let Some(dir) = &g.frames {
            std::fs::write(dir.join(format!("page{page}.png")), g.vm.lcd().to_png(4)).unwrap();
            std::fs::write(dir.join(format!("page{page}.txt")), &text).unwrap();
        }
        let payload = text.strip_prefix("https://cheerawab.github.io/fishing-dx/#").expect("link");
        assert_eq!(payload.len(), 334);
        let digit = |c: u8| (c as char).to_digit(36).unwrap();
        let nums: Vec<u32> = payload.as_bytes().chunks(2).map(|c| digit(c[0]) * 36 + digit(c[1])).collect();
        let total = (nums[1] % 32 + 1) as usize;
        assert_eq!((nums[0], nums[1] / 32), (g.num("rp_seed") as u32 / 64, page as u32), "page header");
        words.extend(&nums[2..]);
        links.push(text.clone());
        page += 1;
        if page == total {
            pages = total;
            break;
        }
        let at = g.vm.time();
        g.press_center(at + 0.2);
    }
    // the pages hold the moves exactly as the game took them
    let moves = g.moves.clone();
    let rec = decode_replay(&words);
    eprintln!("full replay: {} numbers = {} bytes on {pages} pages (numbers per channel: {:?})", rec.words, rec.words * 10 / 8, rec.lens);
    assert_eq!(rec.kinds, [0, 0, 1, 1], "two reels and two switches");
    assert_eq!(pages, rec.words.div_ceil(165));
    assert_eq!((rec.format, rec.program, rec.seed, rec.ticks, rec.check), (4, g.num("rp_prog") as u32, g.num("rp_seed") as u32, 600, g.check()));
    assert!(rec.check > 1 << 24, "all three parts are in use: {}", rec.check);
    assert_eq!(rec.moves.len(), moves.len());
    let diff: Vec<(usize, usize, f32, f32)> = rec.moves.iter().zip(&moves).enumerate().filter(|(_, (a, b))| a != b).map(|(i, (a, b))| (i / 4, i % 4, *a, *b)).take(12).collect();
    assert!(rec.moves == moves, "the decoded moves are the recorded ones; first differences (tick, channel, decoded, seen): {diff:?}");
    assert!(moves.chunks(4).any(|m| m[0] != 0.0) && moves.chunks(4).any(|m| m[1] != 0.0) && moves.chunks(4).any(|m| m[2] == 1.0));
    // LEFT goes back a page, DOWN returns to the result screen
    let at = g.vm.time();
    g.press(BrickButton::Left, at + 0.2);
    assert!(g.run_while(60.0, |g| g.num("rp_page") as usize == pages.max(2) - 2 && g.num("rp_show") == 1.0), "page back");
    let at = g.vm.time();
    g.press(BrickButton::Down, at + 0.2);
    assert!(g.run_while(3.0, |g| g.shows("最高 ", 24, 91, 1)), "result screen after the pages\n{}", g.vm.lcd().to_ascii());

    // The same program with these moves plays the same round again: on a fast machine that
    // draws every picture, without sensors or motors.
    let mut r = Game::replaying(rec.seed, &rec.moves);
    assert!(r.run_while(80.0, |r| r.num("rp_n") == 600.0), "the replay reaches the end of the round");
    let at = r.vm.time();
    r.run(at + 1.0);
    assert!(r.state() == at_end, "the replay ends in the same state\n{:?}\n{at_end:?}", r.state());
    assert_eq!(r.num("frames"), 600.0, "the replay draws every tick");
    assert_eq!(r.check(), rec.check);
    let at = r.vm.time();
    r.run(at + 11.0);
    assert_eq!((r.arr("p_sc"), r.arr("p_n")), (sc.clone(), n.clone()));
    assert!(r.shows("P1 獲勝！", 29, 37, 2) || r.shows("P2 獲勝！", 29, 37, 2) || r.shows("平手！", 53, 37, 2), "result of the replay\n{}", r.vm.lcd().to_ascii());
    // the film the replay page shows: countdown, round, result; with the game's sounds
    let at = ev3_replay::Offsets::NAMES.map(|n| g.c.global(n).unwrap().offset);
    let film = ev3_replay::replay(&g.c.bytes, &ev3_replay::Offsets::new(at[0], at[1], at[2], at[3], at[4]), &rec.moves, rec.kinds.len() as u32, rec.seed, 6.0).unwrap();
    assert_eq!((film.check(), film.ticks()), (rec.check as f64, 600));
    assert!((film.round_end() - 65.0).abs() < 0.35, "countdown + round = {} s", film.round_end());
    assert_eq!(film.len(), ((film.round_end() + 6.0) * 10.0).round() as usize);
    assert_eq!(film.frames().len(), film.len() * ev3_replay::FRAME_BYTES);
    // the first picture is the game's (score bar, sea bed), not what the screen held before
    let first = &film.frames()[..ev3_replay::FRAME_BYTES];
    assert!(first.iter().map(|b| b.count_ones()).sum::<u32>() > 3000, "the film begins with a picture of the game, not with the brick's start screen");
    let tones = film.tones();
    assert!(tones.len() > 4 * 40 && tones[0] < 0.3, "sounds from the countdown on: {:?}", &tones[..8.min(tones.len())]);
    assert!(film.leds().iter().any(|&l| l != film.leds()[0]), "the brick light changes");
    // The round as a test case (and demonstration) for the replay page. It changes whenever the
    // game does: FISH_DX_FIXTURE=1 writes it anew.
    let fixture = format!(
        "{{\n\"program\": {},\n\"seed\": {},\n\"check\": {},\n\"scores\": [{}, {}],\n\"pages\": [\n{}\n],\n\"moves\": [{}]\n}}\n",
        rec.program,
        rec.seed,
        rec.check,
        sc[0],
        sc[1],
        links.iter().map(|l| format!("\"{l}\"")).collect::<Vec<_>>().join(",\n"),
        rec.moves.iter().map(|m| m.to_string()).collect::<Vec<_>>().join(",")
    );
    let path = root().join("site/replay/testdata/round.json");
    if std::env::var("FISH_DX_FIXTURE").is_ok() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &fixture).unwrap();
    }
    assert!(
        std::fs::read_to_string(&path).ok().as_deref() == Some(fixture.as_str()),
        "site/replay/testdata/round.json is out of date: run this test with FISH_DX_FIXTURE=1 (and game/build.py before)"
    );
    // other moves give another round (the check value on the pages would not fit)
    let mut other = rec.moves.clone();
    for m in other.chunks_mut(4).skip(100).take(60) {
        m[0] = 2.0;
    }
    let mut r = Game::replaying(rec.seed, &other);
    assert!(r.run_while(80.0, |r| r.num("rp_n") == 600.0));
    let at = r.vm.time();
    r.run(at + 1.0);
    assert!(r.state() != at_end);

    // back to the title and a second round starts
    let mut title = false;
    for _ in 0..12 {
        let at = g.vm.time();
        g.press_center(at + 0.5);
        g.run(at + 1.2);
        if g.shows("釣魚對決", 41, 41, 2) {
            title = true;
            break;
        }
    }
    assert!(title, "title again\n{}", g.vm.lcd().to_ascii());
    let at = g.vm.time();
    g.press_center(at + 0.5);
    g.run(at + 8.0);
    assert!(g.num("tleft") > round as f32 - 3.0 && g.num("rp_n") > 0.0 && g.arr("p_sc") == vec![0.0, 0.0], "second round started");
    assert!(g.num("rp_seed") as u32 != rec.seed, "another round, another seed");
}

/// The settings screen (RIGHT on the title): a 30 s round without tune and shark, and the
/// replay of that round plays with the same settings (they travel in the seed).
#[test]
fn settings_change_the_round() {
    let mut g = Game::new();
    g.run(1.5);
    g.press(BrickButton::Right, 2.0);
    g.run(2.6);
    assert!(g.shows("回合時間", 8, 21, 1) && g.shows("鯊魚水母", 8, 89, 1) && g.shows("60 秒", 116, 21, 1), "settings screen\n{}", g.vm.lcd().to_ascii());
    // round time: LEFT = 30 s; tune: middle -> soft -> off; jingles: middle -> loud; shark off
    g.press(BrickButton::Left, 3.0);
    g.press(BrickButton::Down, 3.4);
    g.press(BrickButton::Down, 3.8);
    assert!(g.shows("中", 128, 55, 1), "the tune is in the middle to begin with\n{}", g.vm.lcd().to_ascii());
    g.press(BrickButton::Left, 4.2);
    g.run(4.9);
    assert_eq!((g.num("o_mus"), g.num("o_mv"), g.num("mu_v")), (0.0, 0.0, 12.0));
    assert!(g.shows("小", 128, 55, 1));
    assert!(g.vm.sound_log().iter().any(|t| (t.frequency, t.volume) == (784, 12)), "a note at the new volume");
    g.press(BrickButton::Left, 5.0);
    g.press(BrickButton::Down, 5.4);
    g.press(BrickButton::Right, 5.8);
    g.run(6.2);
    assert!(g.shows("關", 128, 55, 1) && g.shows("大", 128, 72, 1), "{}", g.vm.lcd().to_ascii());
    assert_eq!((g.num("o_sv"), g.num("sf_v")), (2.0, 100.0));
    g.press(BrickButton::Down, 6.4);
    g.press(BrickButton::Left, 6.8);
    g.run(7.3);
    assert_eq!((g.num("o_len"), g.num("o_cpu"), g.num("o_mus"), g.num("o_sfx"), g.num("o_shk"), g.num("o_row")), (2.0, 0.0, 1.0, 0.0, 1.0, 4.0));
    assert!(g.shows("無", 128, 89, 1) && g.shows("2 人", 118, 38, 1), "shark and jellyfish: none\n{}", g.vm.lcd().to_ascii());
    // CENTER goes back to the title and does not start the round
    g.press_center(7.5);
    g.run(9.0);
    assert!(g.shows("釣魚對決", 41, 41, 2) && g.num("rp_n") == 0.0, "title again\n{}", g.vm.lcd().to_ascii());
    g.press_center(9.5);
    g.run(12.5);
    assert_eq!((g.num("round_s"), g.num("rp_seed") as u32 % 128), (30.0, 2 + 4 + 16));
    let mut bots = [
        Bot { p: 0, depth: 0.0, speed: 38.0, sloppy: 0.02, press_until: 0.0, drop_kind: None, dropping: false, bait: true, items: true },
        Bot { p: 1, depth: 0.0, speed: 40.0, sloppy: 0.03, press_until: 0.0, drop_kind: Some(2.0), dropping: false, bait: false, items: true },
    ];
    let start = g.vm.time();
    while g.num("tleft") > 0.0 && g.vm.time() < start + 40.0 {
        let t = g.vm.time() + 0.02;
        g.run(t);
        for b in bots.iter_mut() {
            b.step(&mut g, 0.02);
        }
        assert_eq!((g.num("sh_st"), g.num("j_st")), (0.0, 0.0), "no shark, no jellyfish");
    }
    assert_eq!(g.num("rp_n"), 300.0, "30 s of ticks");
    let end = g.vm.time();
    g.run(end + 1.0);
    let at_end = g.state();
    let sc = g.arr("p_sc");
    assert!(sc[0] + sc[1] > 0.0, "fish were landed: {sc:?}");
    // jingles were played (loud: 100), the tune (25, or 12 when soft) was not after the settings
    let in_round: Vec<u8> = g.vm.sound_log().iter().filter(|s| s.time > 12.5).map(|s| s.volume).collect();
    assert!(in_round.contains(&100) && in_round.iter().all(|v| *v == 100), "volumes in the round: {in_round:?}");
    // the small QR code says how long the round was: format 5 = 30 s
    let at = g.vm.time();
    g.run(at + 3.0);
    g.press(BrickButton::Down, at + 3.5);
    assert!(g.run_while(60.0, |g| read_qr(g.vm.lcd(), 5).is_ok()), "QR code\n{}", g.vm.lcd().to_ascii());
    let link = read_qr(g.vm.lcd(), 5).unwrap();
    let payload = link.strip_prefix("https://cheerawab.github.io/fishing-dx/#").expect("link");
    let digit = |c: u8| (c as char).to_digit(36).unwrap();
    let third = digit(payload.as_bytes()[4]) * 36 + digit(payload.as_bytes()[5]);
    assert_eq!(third, 45 * 17 + g.num("ev_n") as u32);

    // the replay: same seed, same moves -> same settings, same round
    let (seed, moves) = (g.num("rp_seed") as u32, g.moves.clone());
    assert_eq!(moves.len(), 300 * 4);
    let mut r = Game::replaying(seed, &moves);
    assert!(r.run_while(60.0, |r| r.num("rp_n") == 300.0), "the replay reaches the end of the round");
    let at = r.vm.time();
    r.run(at + 1.0);
    assert_eq!((r.num("round_s"), r.num("o_mus"), r.num("o_shk")), (30.0, 1.0, 1.0));
    assert!(r.state() == at_end, "the replay ends in the same state\n{:?}\n{at_end:?}", r.state());
    assert!(r.vm.sound_log().iter().all(|s| s.volume != 25));
}

/// Runs the round with the bots until `done` holds (at most `max` seconds).
fn play(g: &mut Game, bots: &mut [Bot], max: f64, mut done: impl FnMut(&Game) -> bool) -> bool {
    let end = g.vm.time() + max;
    while g.vm.time() < end {
        if done(g) {
            return true;
        }
        let t = g.vm.time() + 0.02;
        g.run(t);
        for b in bots.iter_mut() {
            b.step(g, 0.02);
        }
    }
    done(g)
}

fn events(g: &Game) -> Vec<(u32, u32)> {
    g.arr("ev").iter().take(g.num("ev_n") as usize).map(|e| (*e as u32 / 2 % 13, *e as u32 % 2)).collect()
}

/// What the water holds besides fish, one thing at a time (put there by the test): the streak,
/// the boot, the chest, the jellyfish, a big fish that gets away.
#[test]
fn things_in_the_water() {
    let mut g = Game::new();
    g.run(1.5);
    g.press_center(2.0);
    assert!(g.run_while(6.0, |g| g.num("rp_n") > 3.0), "round started");
    // an empty sea: no fish of its own, no shark, no jellyfish for now
    let calm = |g: &mut Game| g.calm();
    calm(&mut g);
    let bot = |p| Bot { p, depth: 0.0, speed: 45.0, sloppy: 0.0, press_until: 0.0, drop_kind: None, dropping: false, bait: false, items: false };
    let mut p1 = [bot(0)];

    // three small fish in a row: 1, then 1 + 1, then 1 + 2 points
    for (i, total) in [1.0, 3.0, 6.0].into_iter().enumerate() {
        g.put(0, 0.0, 0.0, 60.0, 30.0);
        assert!(play(&mut g, &mut p1, 8.0, |g| g.arr("p_n")[0] == i as f32 + 1.0), "fish {i} landed\n{}", g.vm.lcd().to_ascii());
        assert_eq!((g.arr("p_sc")[0], g.arr("p_cb")[0]), (total, i as f32 + 1.0), "streak");
        calm(&mut g);
    }
    // the marks of the streak are under the score bar
    let at = g.vm.time();
    g.run(at + 0.3);
    assert!(g.vm.lcd().pixel(1, 11) && g.vm.lcd().pixel(11, 12) && !g.vm.lcd().pixel(175, 11), "three marks for P1, none for P2\n{}", g.vm.lcd().to_ascii());

    // an old boot: 3 points and the streak are gone, it is not counted as a fish
    g.put(0, 4.0, 0.0, 70.0, 30.0);
    assert!(play(&mut g, &mut p1, 8.0, |g| g.arr("p_cb")[0] == 0.0), "boot landed\n{}", g.vm.lcd().to_ascii());
    assert_eq!((g.arr("p_sc")[0], g.arr("p_n")[0], g.arr("p_popv")[0]), (3.0, 3.0, -2.0));
    assert_eq!(events(&g).last(), Some(&(7, 0)));
    calm(&mut g);

    // P1's sensor held down throws the net the round starts with: both fish near the hook are
    // landed at once (1 + 2 points), the boot is left in the water
    let hold = |g: &mut Game, p: usize| {
        let at = g.vm.time();
        g.vm.set_touch(TOUCH[p], true);
        g.run(at + 0.85);
        g.vm.set_touch(TOUCH[p], false);
        g.run(at + 1.1);
    };
    let hook_y = 40.0 + g.arr("p_d")[0];
    g.set_arr("p_it", &[1.0, 1.0]);
    g.put(0, 0.0, 30.0, hook_y - 10.0, 2.0);
    g.put(1, 1.0, 60.0, hook_y + 12.0, 2.0);
    g.put(2, 4.0, 68.0, hook_y, 2.0);
    g.put(3, 1.0, 100.0, hook_y, 2.0);
    let before = (g.arr("p_sc")[0], g.arr("p_n")[0], g.arr("p_cb")[0]);
    // a short press is only a strike
    g.vm.set_touch(TOUCH[0], true);
    let at = g.vm.time();
    g.run(at + 0.3);
    g.vm.set_touch(TOUCH[0], false);
    g.run(at + 0.8);
    assert_eq!(g.arr("p_it")[0], 1.0);
    hold(&mut g, 0);
    assert_eq!((g.arr("p_sc")[0], g.arr("p_n")[0], g.arr("p_cb")[0]), (before.0 + 3.0, before.1 + 2.0, before.2 + 1.0), "the net landed two fish");
    assert_eq!((g.arr("f_st"), g.arr("p_it"), events(&g).last()), (vec![-1.0, -1.0, 0.0, 0.0, -1.0, -1.0], vec![0.0, 1.0], Some(&(12, 0))), "boot and far fish stay; the net is gone");
    // P2's net into an empty sea: 撒空; the brick's buttons do nothing
    calm(&mut g);
    let n = events(&g).len();
    for b in [BrickButton::Left, BrickButton::Right] {
        let at = g.vm.time();
        g.vm.set_button(b, true);
        g.run(at + 0.3);
        g.vm.set_button(b, false);
        g.run(at + 0.5);
    }
    assert_eq!((events(&g).len(), g.arr("p_it")), (n, vec![0.0, 1.0]));
    hold(&mut g, 1);
    assert_eq!((g.arr("p_it"), g.arr("p_popv")[1], g.arr("p_sc")[1], events(&g).last()), (vec![0.0, 0.0], -6.0, 0.0, Some(&(12, 1))));

    // the chest from the sea bed: 2 points and an item, used by holding the sensor when P1 likes.
    let mut tangled = false;
    let mut doubled = false;
    // P2's hook hangs at depth 30 meanwhile
    let d0 = g.vm.motor(MOTOR[1]).degrees;
    g.vm.set_motor_position(MOTOR[1], d0 + 90.0);
    g.vm.hold_motor(MOTOR[1], true);
    for round in 0..12 {
        let before = (g.arr("p_sc")[0], g.arr("p_cb")[0]);
        g.put(0, 5.0, 0.0, 105.0, 30.0);
        let chests = events(&g).iter().filter(|e| e.0 == 11).count();
        assert!(play(&mut g, &mut p1, 10.0, |g| events(g).iter().filter(|e| e.0 == 11).count() > chests), "chest {round} landed\n{}", g.vm.lcd().to_ascii());
        assert_eq!(g.arr("p_sc")[0], before.0 + 2.0 + before.1.min(3.0), "chest {round}: points");
        let item = g.arr("p_it")[0];
        assert!(item == 2.0 || item == 3.0, "an item from the chest: {item}");
        calm(&mut g);
        // nothing happens until the sensor is held down; P2 holds a fish meanwhile
        g.put(1, 1.0, 134.0, 60.0, 5.0);
        g.poke("f_st", 1, 2.0);
        g.poke("p_f", 1, 1.0);
        let at = g.vm.time();
        g.vm.hold_motor(MOTOR[0], true);
        g.vm.hold_motor(MOTOR[1], true);
        g.run(at + 0.6);
        assert!(g.arr("p_stun")[1] == 0.0 && g.arr("p_dbl")[0] == 0.0 && g.arr("p_f")[1] == 1.0, "stun {:?} dbl {:?} p_f {:?} f_st {:?} p_d {:?}", g.arr("p_stun"), g.arr("p_dbl"), g.arr("p_f"), g.arr("f_st"), g.arr("p_d"));
        assert!(g.shows(if item == 2.0 { "纏" } else { "倍" }, 28, 13, 1), "the item is shown next to P1's rod\n{}", g.vm.lcd().to_ascii());
        hold(&mut g, 0);
        assert_eq!(g.arr("p_it")[0], 0.0, "used");
        assert_eq!((g.arr("p_bon")[0], g.arr("p_bc")[0]), (0.0, 0.0), "the hold that used the item is not bait");
        if item == 2.0 {
            // P2's line is tangled: its fish is gone, no strike and no item for 4 seconds
            assert_eq!(events(&g).last(), Some(&(9, 0)));
            assert!(g.arr("p_stun")[1] > 3.0 && g.arr("p_f")[1] == -1.0 && g.arr("p_popv")[1] == -4.0, "tangled");
            g.poke("p_it", 1, 3.0);
            hold(&mut g, 1);
            assert_eq!((g.arr("p_it")[1], g.arr("p_dbl")[1]), (3.0, 0.0), "a tangled player cannot use an item");
            g.poke("p_it", 1, 0.0);
            tangled = true;
        } else {
            assert_eq!(events(&g).last(), Some(&(10, 0)));
            assert!(g.arr("p_dbl")[0] > 7.0 && g.arr("p_popv")[0] == -5.0, "double");
            doubled = true;
            // a small fish now counts double: (1 + streak) * 2
            let before = (g.arr("p_sc")[0], g.arr("p_cb")[0], g.arr("p_n")[0]);
            calm(&mut g);
            g.put(0, 0.0, 20.0, 50.0, 30.0);
            assert!(play(&mut g, &mut p1, 6.0, |g| g.arr("p_n")[0] > before.2), "fish after the chest");
            assert_eq!(g.arr("p_sc")[0], before.0 + (1.0 + before.1.min(3.0)) * 2.0, "double points");
            let at = g.vm.time();
            g.run(at + 0.5);
            assert!(g.texts().contains(&"x2".to_string()), "x2 shown in the bar");
        }
        calm(&mut g);
        g.poke("p_dbl", 0, 0.0);
        g.poke("p_stun", 1, 0.0);
        if tangled && doubled {
            break;
        }
    }
    assert!(tangled && doubled, "both items of the chest came up");
    g.vm.set_motor_position(MOTOR[1], d0);
    let at = g.vm.time();
    g.run(at + 0.3);

    // bait: P1's sensor held down with an empty hook and no item. After 0.6 s the fish nearby come to the
    // hook's depth; a boot and a fish far away do not. 3 s at most, then 8 s without.
    g.set_arr("p_f", &[-1.0, -1.0]);
    g.set_arr("p_it", &[0.0, 0.0]);
    g.set_arr("p_bc", &[0.0, 0.0]);
    g.set_arr("p_ba", &[0.0, 0.0]);
    let hook_y = 40.0 + g.arr("p_d")[0];
    g.put(0, 2.0, 10.0, hook_y + 40.0, 3.0);
    g.put(1, 4.0, 60.0, hook_y + 40.0, 1.0);
    g.put(2, 1.0, 150.0, hook_y + 40.0, 1.0);
    g.vm.hold_motor(MOTOR[0], true);
    g.vm.set_touch(TOUCH[0], true);
    let at = g.vm.time();
    g.run(at + 0.45);
    assert_eq!((g.arr("p_bon")[0], g.arr("f_y0")[0]), (0.0, hook_y + 40.0), "not yet");
    assert!(g.run_while(2.5, |g| (g.arr("f_y0")[0] - hook_y).abs() < 0.01), "the big fish came to the hook's depth: {:?}, hook {hook_y}", g.arr("f_y0"));
    assert_eq!((g.arr("f_y0")[1], g.arr("f_y0")[2], g.arr("p_bon")[0]), (hook_y + 40.0, hook_y + 40.0, 1.0), "boot and far fish stay where they are");
    assert!(g.run_while(3.0, |g| g.arr("p_bc")[0] > 7.0), "used up after 3 s");
    // still held: nothing more for 8 seconds
    g.poke("f_y0", 0, hook_y + 40.0);
    let at = g.vm.time();
    g.run(at + 1.0);
    assert_eq!((g.arr("p_bon")[0], g.arr("f_y0")[0]), (0.0, hook_y + 40.0));
    g.vm.set_touch(TOUCH[0], false);
    g.poke("p_bc", 0, 0.0);
    let at = g.vm.time();
    g.run(at + 0.3);
    calm(&mut g);

    // the jellyfish drifts from left to right at depth 60: P1's hook is below its top, P2's above
    g.set_arr("p_f", &[-1.0, -1.0]);
    g.set_arr("f_st", &[-1.0; 6]);
    g.poke("p_cb", 0, 2.0);
    let deg = g.vm.motor(MOTOR[0]).degrees;
    let d = g.arr("p_d")[0] as f64;
    g.vm.set_motor_position(MOTOR[0], deg + (50.0 - d) * 3.0);
    g.vm.hold_motor(MOTOR[0], true);
    let at = g.vm.time();
    g.run(at + 1.2);
    assert!((g.arr("p_d")[0] - 50.0).abs() < 2.0 && g.arr("p_d")[1] < 5.0, "hooks {:?}", g.arr("p_d"));
    for (name, v) in [("j_st", 1.0), ("j_d", 1.0), ("j_x", 10.0), ("j_y0", 60.0), ("j_y", 60.0)] {
        g.set_num(name, v);
    }
    g.set_arr("j_hit", &[0.0, 0.0]);
    assert!(g.run_while(4.0, |g| g.arr("j_hit")[0] == 1.0), "stung");
    assert!(g.arr("p_stun")[0] > 1.5 && g.arr("p_cb")[0] == 0.0 && g.arr("p_popv")[0] == -3.0);
    assert_eq!(events(&g).last(), Some(&(8, 0)));
    assert!(g.run_while(1.0, |g| g.shows("麻痺", 2, 13 + (4.0 * g.arr("p_pop")[0]) as i32, 1)) || g.arr("p_pop")[0] > 0.0, "message");
    assert!(g.run_while(9.0, |g| g.num("j_st") == 0.0), "the jellyfish leaves");
    assert_eq!(g.arr("j_hit"), [1.0, 0.0], "P2's hook was above it");
    g.set_num("j_t", 99.0);

    // the shark crosses at the depth of P1's hook, where a fish hangs: eaten
    g.put(0, 1.0, 44.0, 90.0, 5.0);
    g.poke("f_st", 0, 1.0);
    g.poke("p_f", 0, 0.0);
    g.poke("p_cb", 0, 2.0);
    for (name, v) in [("sh_st", 2.0), ("sh_d", 1.0), ("sh_x", -30.0), ("sh_y", 90.0)] {
        g.set_num(name, v);
    }
    let eaten = events(&g).iter().filter(|e| *e == &(5, 0)).count();
    assert!(g.run_while(3.0, |g| events(g).iter().filter(|e| *e == &(5, 0)).count() > eaten), "eaten by the shark: hook {:?} fish y {:?}", g.arr("p_d"), g.arr("f_y"));
    assert!(g.arr("p_f")[0] == -1.0 && g.arr("p_stun")[0] > 1.0 && g.arr("p_cb")[0] == 0.0 && g.arr("p_popv")[0] == -1.0);
    assert!(g.run_while(6.0, |g| g.num("sh_st") == 0.0), "the shark leaves");
    g.set_num("sh_t", 99.0);
    g.poke("p_stun", 0, 0.0);

    // a big fish on a reel that is let go: it drags the hook down and gets away
    let mut loose = [Bot { drop_kind: Some(2.0), ..bot(0) }];
    g.poke("p_cb", 0, 1.0);
    g.put(0, 2.0, 0.0, 90.0, 30.0);
    let mut reel = false;
    let lost = events(&g).iter().filter(|e| e.0 == 4).count();
    assert!(
        play(&mut g, &mut loose, 12.0, |g| {
            reel |= g.shows("收線", 2, 14, 1);
            events(g).iter().filter(|e| e.0 == 4).count() > lost
        }),
        "the big fish got away\n{}",
        g.vm.lcd().to_ascii()
    );
    assert!(reel, "收線 was shown while it pulled");
    assert_eq!((g.arr("p_cb")[0], g.arr("p_popv")[0], g.arr("p_f")[0]), (0.0, 0.0, -1.0));
}

/// The eel, the king fish, the crowd of fish, the storm, the shaking reel and the round's records,
/// one at a time on a calmed sea.
#[test]
fn more_in_the_water() {
    let mut g = Game::new();
    g.run(1.5);
    g.press_center(2.0);
    assert!(g.run_while(6.0, |g| g.num("rp_n") > 3.0), "round started");
    g.calm();
    let bot = |p| Bot { p, depth: 0.0, speed: 45.0, sloppy: 0.0, press_until: 0.0, drop_kind: None, dropping: false, bait: false, items: false };
    // both hooks at depth 30 (a thing at y 70 is at the hook)
    let hooks = |g: &mut Game, d: f64| {
        for (p, m) in MOTOR.iter().enumerate() {
            let deg = g.vm.motor(*m).degrees;
            let now = g.arr("p_d")[p] as f64;
            g.vm.set_motor_position(*m, deg + (d - now) * 3.0);
            g.vm.hold_motor(*m, true);
        }
        let at = g.vm.time();
        g.run(at + 1.0);
        assert!(g.arr("p_d").iter().all(|v| (*v as f64 - d).abs() < 2.0), "hooks {:?}", g.arr("p_d"));
    };
    let tap = |g: &mut Game, ps: &[usize]| {
        let at = g.vm.time();
        for p in ps {
            g.vm.set_touch(TOUCH[*p], true);
        }
        g.run(at + 0.15);
        for p in ps {
            g.vm.set_touch(TOUCH[*p], false);
        }
        g.run(at + 0.6);
    };
    hooks(&mut g, 30.0);
    g.set_arr("p_it", &[0.0, 0.0]);

    // ---- the eel. Its body lies over P1's hook, but it is not in the middle yet: a miss
    g.put(0, 6.0, 60.0, 70.0, 0.5);
    tap(&mut g, &[0]);
    assert_eq!((g.arr("p_f"), g.arr("f_st")[0]), (vec![-1.0, -1.0], 0.0), "the eel cannot be struck outside the middle");
    g.put(0, 6.0, 89.0, 70.0, 0.5);
    let at = g.vm.time();
    g.run(at + 0.2);
    g.snap("new_eel");
    // in the middle P2 strikes: P2 has it, the message says so, P1's reel would feel it
    g.put(0, 6.0, 89.0, 70.0, 0.5);
    g.set_num("o_rm", 0.0);
    tap(&mut g, &[1]);
    assert_eq!((g.arr("p_f"), g.arr("f_st")[0], g.arr("p_popv")[1]), (vec![-1.0, 0.0], 2.0, -7.0), "P2 got the eel");
    g.snap("new_eel_hooked");
    g.set_num("o_rm", 1.0);
    let mut p2 = [bot(1)];
    let before = (g.arr("p_sc")[1], g.arr("p_n")[1]);
    assert!(play(&mut g, &mut p2, 8.0, |g| g.arr("p_n")[1] == before.1 + 1.0), "the eel was landed\n{}", g.vm.lcd().to_ascii());
    assert_eq!((g.arr("p_sc")[1], events(&g).last()), (before.0 + 6.0, Some(&(2, 1))), "6 points; the short replay counts it as a big fish");
    // both strike in the same tick: a coin decides, each player gets it some of the time
    let mut got = [0, 0];
    for _ in 0..30 {
        g.calm();
        g.set_arr("p_f", &[-1.0, -1.0]);
        g.set_arr("p_cool", &[0.0, 0.0]);
        g.set_arr("p_stun", &[0.0, 0.0]);
        hooks(&mut g, 30.0);
        g.put(0, 6.0, 89.0, 70.0, 0.5);
        tap(&mut g, &[0, 1]);
        let f = g.arr("p_f");
        assert!(f == [0.0, -1.0] || f == [-1.0, 0.0], "exactly one player has the eel: {f:?}");
        got[if f[0] == 0.0 { 0 } else { 1 }] += 1;
        if got[0] > 0 && got[1] > 0 {
            break;
        }
    }
    assert!(got[0] > 0 && got[1] > 0, "each player wins the coin some of the time: {got:?}");
    g.calm();
    g.set_arr("p_f", &[-1.0, -1.0]);
    g.set_arr("p_stun", &[0.0, 0.0]);

    // ---- the king fish: when its time has come, the next fish is the king, with a sign
    g.set_num("kg_t", 0.05);
    g.poke("f_w", 2, 0.3);
    assert!(g.run_while(2.0, |g| g.arr("f_st")[2] == 0.0), "a fish came");
    assert_eq!((g.arr("f_k")[2], g.num("kg_go"), g.num("kg_s") > 0.5), (7.0, 0.0, true), "it is the king fish, once");
    assert!(g.run_while(1.0, |g| g.shows("魚王！", 71, 36, 1)), "its sign\n{}", g.vm.lcd().to_ascii());
    let at = g.vm.time();
    g.run(at + 1.0);
    g.snap("new_king");
    assert!(g.run_while(1.5, |g| g.vm.sound_log().iter().any(|t| t.frequency == 3136)), "its jingle");
    g.poke("f_w", 3, 0.2);
    assert!(g.run_while(2.0, |g| g.arr("f_st")[3] == 0.0) && g.arr("f_k")[3] != 7.0, "the fish after it is an ordinary one");
    // landed: 15 points, the mark for the result screen, a golden fish in the short replay
    g.calm();
    g.set_arr("p_cb", &[0.0, 0.0]);
    g.put(0, 7.0, 0.0, 70.0, 30.0);
    let mut p1 = [bot(0)];
    let before = g.arr("p_sc")[0];
    assert!(play(&mut g, &mut p1, 10.0, |g| g.arr("p_kg")[0] == 1.0), "the king fish was landed\n{}", g.vm.lcd().to_ascii());
    assert_eq!((g.arr("p_sc")[0], g.arr("p_mx")[0], events(&g).last()), (before + 15.0, 1.0, Some(&(3, 0))));
    g.calm();

    // ---- the crowd: the two extra places fill, no boot and no eel comes, a sign with a bar
    g.set_num("fz_t", 0.05);
    assert!(g.run_while(1.0, |g| g.num("fz_on") > 9.0), "the crowd has come");
    let n = g.vm.sound_log().len();
    assert!(g.run_while(1.5, |g| g.vm.sound_log()[n.saturating_sub(4)..].iter().any(|t| t.frequency == 2093 && t.duration_ms == 180)), "its jingle");
    let mut kinds = std::collections::BTreeSet::new();
    let mut sign = false;
    let mut most = 0;
    let at = g.vm.time();
    while g.vm.time() < at + 9.0 {
        let t = g.vm.time() + 0.1;
        g.run(t);
        let (st, k) = (g.arr("f_st"), g.arr("f_k"));
        most = most.max(st.iter().filter(|v| **v == 0.0).count());
        for i in 0..6 {
            if st[i] == 0.0 {
                kinds.insert(k[i] as i32);
            }
        }
        sign |= g.shows("魚群！", 71, 36, 1) && g.vm.lcd().pixel(72, 49);
        if most == 6 && g.shows("魚群！", 71, 36, 1) {
            g.snap("new_crowd");
        }
    }
    assert!(most == 6 && sign, "six fish at once ({most}) and the sign\n{}", g.vm.lcd().to_ascii());
    assert!(!kinds.contains(&4) && !kinds.contains(&6) && kinds.len() >= 2, "only fish in a crowd: {kinds:?}");
    // afterwards the two extra places empty and stay empty
    assert!(g.run_while(25.0, |g| g.num("fz_on") == 0.0 && g.arr("f_st")[4] == -1.0 && g.arr("f_st")[5] == -1.0), "the crowd is over: {:?}", g.arr("f_st"));
    let at = g.vm.time();
    g.run(at + 4.0);
    assert_eq!(&g.arr("f_st")[4..], [-1.0, -1.0], "no fish in the extra places outside a crowd");
    assert!(g.num("fz_t") <= 0.0, "it comes once a round");
    g.calm();

    // ---- the storm: a fish is thrown up and down three times as far, rain falls, lightning
    let swing = |g: &mut Game| {
        g.put(0, 1.0, 20.0, 80.0, 4.0);
        let (mut lo, mut hi) = (999.0f32, -999.0f32);
        let at = g.vm.time();
        while g.vm.time() < at + 2.5 {
            let t = g.vm.time() + 0.1;
            g.run(t);
            lo = lo.min(g.arr("f_y")[0]);
            hi = hi.max(g.arr("f_y")[0]);
        }
        hi - lo
    };
    let rain = |g: &mut Game| {
        // black pixels in the air left of P1's rod, over half a second of pictures
        let mut n = 0;
        let at = g.vm.time();
        while g.vm.time() < at + 0.5 {
            let t = g.vm.time() + 0.1;
            g.run(t);
            n += (4..26).flat_map(|x| (11..24).map(move |y| (x, y))).filter(|(x, y)| g.vm.lcd().pixel(*x, *y)).count();
        }
        n
    };
    let fair = (swing(&mut g), rain(&mut g));
    g.set_num("wx", 1.0);
    g.set_num("wx_t", 99.0);
    let storm = (swing(&mut g), rain(&mut g));
    assert!(fair.0 < 7.0 && storm.0 > 14.0, "the swing of a fish, fair and storm: {} {}", fair.0, storm.0);
    assert!(fair.1 == 0 && storm.1 > 10, "rain in the air, fair and storm: {} {}", fair.1, storm.1);
    g.set_num("wx_t", 0.05);
    assert!(g.run_while(1.0, |g| g.num("wx_f") > 0.0), "lightning");
    g.put(1, 2.0, 60.0, 90.0, 8.0);
    g.put(2, 0.0, 120.0, 55.0, -20.0);
    let at = g.vm.time();
    g.run(at + 0.2);
    g.snap("new_storm");
    assert!(g.run_while(1.5, |g| g.vm.sound_log().iter().any(|t| t.frequency == 55)), "thunder");
    assert!(g.num("wx_t") >= 3.5, "the next bolt is some seconds away");
    g.calm();

    // ---- the reel shakes after a bite (pushed one way and the other); not when switched off
    let shake = |g: &mut Game, on: bool| {
        g.calm();
        g.set_num("o_rm", if on { 0.0 } else { 1.0 });
        g.set_arr("p_f", &[-1.0, -1.0]);
        g.set_arr("p_cool", &[0.0, 0.0]);
        hooks(g, 30.0);
        g.put(0, 0.0, 44.0, 70.0, 0.5);
        g.vm.set_touch(TOUCH[0], true);
        let (mut lo, mut hi) = (0.0f32, 0.0f32);
        let at = g.vm.time();
        while g.vm.time() < at + 0.5 {
            let t = g.vm.time() + 0.02;
            g.run(t);
            lo = lo.min(g.arr("p_pw")[0]);
            hi = hi.max(g.arr("p_pw")[0]);
        }
        g.vm.set_touch(TOUCH[0], false);
        assert_eq!(g.arr("p_f")[0], 0.0, "the small fish is on the hook");
        (lo, hi)
    };
    // two ticks: the tick of the bite (nothing pulls yet) and the next (the fish pulls 10), pushed
    // 24 one way and then the other
    let (lo, hi) = shake(&mut g, true);
    assert!((lo, hi) == (-14.0, 24.0) || (lo, hi) == (-24.0, 34.0), "the shake of a bite: {lo} {hi}");
    let (lo, hi) = shake(&mut g, false);
    assert!(lo == 0.0 && (hi == 10.0 || hi == 22.0), "switched off: only the fish pulls (10, 22 while it thrashes): {lo} {hi}");
}

/// The wildest round the recorder can be given: 90 s in which both reels are thrown from full
/// speed one way to full speed the other and both sensors change at every tick. A reel's stream
/// is then longer than 1023 numbers (more than recording format 3 could say); the recording
/// still holds every move, on fewer than the 32 pages a page header can count.
#[test]
fn the_wildest_round_is_recorded() {
    let mut g = Game::new();
    g.run(1.5);
    g.set_num("o_len", 1.0);
    g.press_center(2.0);
    assert!(g.run_while(8.0, |g| g.num("rp_n") >= 1.0), "round started");
    assert_eq!(g.num("round_s"), 90.0);
    // steps of 3 degrees per tick; this turn of seven ticks was the costliest found for the code
    let wild = [60.0, -60.0, 0.0, 60.0, 0.0, -60.0, 0.0];
    let mut seen = 0;
    while g.num("rp_n") < 900.0 {
        let t = g.vm.time() + 0.004;
        g.run(t);
        assert!(t < 120.0, "the round ends");
        let n = g.num("rp_n") as usize;
        if n != seen {
            seen = n;
            for p in 0..2 {
                let deg = g.vm.motor(MOTOR[p]).degrees;
                g.vm.set_motor_position(MOTOR[p], deg + 3.0 * wild[(n + 3 * p) % 7]);
                g.vm.hold_motor(MOTOR[p], true);
                g.vm.set_touch(TOUCH[p], (n + p).is_multiple_of(2));
            }
        }
    }
    for port in TOUCH {
        g.vm.set_touch(port, false);
    }
    let moves = g.moves.clone();
    assert_eq!(moves.len(), 900 * 4);
    let wild_ticks = moves.chunks(4).filter(|m| m[0].abs() == 60.0).count();
    let flips = moves.chunks(4).zip(moves.chunks(4).skip(1)).filter(|(a, b)| a[2] != b[2]).count();
    assert!(wild_ticks > 450 && flips > 850, "the moves were as wild as meant: {wild_ticks} full steps, {flips} changes of the sensor");
    // UP on the result screen packs the recording
    assert!(g.run_while(20.0, |g| g.shows("最高 ", 24, 91, 1)), "result screen\n{}", g.vm.lcd().to_ascii());
    let at = g.vm.time();
    g.vm.set_button(BrickButton::Up, true);
    g.run(at + 0.6);
    g.vm.set_button(BrickButton::Up, false);
    assert!(g.run_while(240.0, |g| g.num("rp_show") == 1.0), "first page\n{}", g.vm.lcd().to_ascii());
    let used = g.arr("rp_len")[4] as usize;
    let words: Vec<u32> = g.arr("rp_w")[..used].iter().map(|w| *w as u32).collect();
    let rec = decode_replay(&words);
    let pages = g.num("rp_pages") as usize;
    eprintln!("wildest round: {used} numbers on {pages} pages, per channel {:?}", rec.lens);
    assert!(rec.lens[0] > 1023 && rec.lens[1] > 1023, "a reel's stream is longer than 10 bits can say: {:?}", rec.lens);
    assert_eq!((rec.format, rec.ticks, rec.words, rec.check), (4, 900, used, g.check()));
    assert!(rec.moves == moves, "every move is in the recording");
    assert!(pages == used.div_ceil(165) && pages <= 32, "{pages} pages");
    assert!(read_qr(g.vm.lcd(), 10).is_ok(), "the first page can be read\n{}", g.vm.lcd().to_ascii());
}

/// One player against the brick (settings, 電腦 難): the brick catches fish as P2 without motor C,
/// and the replay of that round comes to the same moves of the brick.
#[test]
fn the_brick_plays_p2() {
    let mut g = Game::new();
    g.run(1.5);
    g.press(BrickButton::Right, 2.0);
    g.press(BrickButton::Down, 2.5);
    g.press(BrickButton::Right, 3.0);
    g.press(BrickButton::Right, 3.5);
    g.run(4.0);
    assert!(g.shows("電腦 難", 108, 38, 1), "settings\n{}", g.vm.lcd().to_ascii());
    g.press_center(4.2);
    g.run(5.2);
    assert!(g.texts().contains(&"P2:CPU".to_string()), "title says who P2 is");
    g.press_center(5.5);
    g.run(8.5);
    assert_eq!((g.num("o_cpu"), g.num("rp_seed") as u32 % 128), (2.0, 64));
    let mut p1 = [Bot { p: 0, depth: 0.0, speed: 38.0, sloppy: 0.02, press_until: 0.0, drop_kind: None, dropping: false, bait: false, items: true }];
    let c0 = g.vm.motor(MOTOR[1]).degrees;
    assert!(play(&mut g, &mut p1, 70.0, |g| g.num("tleft") <= 0.0), "round over");
    let (sc, n) = (g.arr("p_sc"), g.arr("p_n"));
    eprintln!("against the brick: scores {sc:?}, fish {n:?}, events {:?}", events(&g));
    assert!(n[0] >= 3.0 && n[1] >= 3.0, "both land fish: {n:?}");
    assert_eq!(g.vm.motor(MOTOR[1]).degrees, c0, "P2's motor is not driven");
    let end = g.vm.time();
    g.run(end + 1.0);
    let at_end = g.state();
    // what the recording holds of P2 is its unused motor and sensor: nothing. (The moves this
    // test saw are the brick's own, written over them after the recorder took its sample.)
    let seed = g.num("rp_seed") as u32;
    let mut moves = g.moves.clone();
    assert!(moves.chunks(4).any(|m| m[1] != 0.0) && moves.chunks(4).any(|m| m[3] == 1.0), "the brick moved its hook and struck");
    assert!(events(&g).iter().any(|e| e.1 == 1 && [9, 10, 12].contains(&e.0)), "the brick used an item");
    for m in moves.chunks_mut(4) {
        m[1] = 0.0;
        m[3] = 0.0;
    }
    let mut r = Game::replaying(seed, &moves);
    assert!(r.run_while(80.0, |r| r.num("rp_n") == 600.0), "the replay reaches the end of the round");
    let at = r.vm.time();
    r.run(at + 1.0);
    assert!(r.state() == at_end, "the replay ends in the same state\n{:?}\n{at_end:?}", r.state());
}

/// For tuning (`cargo test -p fishing-dx-checks --test fish_duel_dx cpu_scores -- --ignored --nocapture`):
/// what the brick scores alone, easy and hard, in a few rounds.
#[test]
#[ignore]
fn cpu_scores() {
    for level in [1, 2] {
        for start in [5.0, 5.37, 5.81, 6.4] {
            let mut g = Game::new();
            g.run(1.5);
            g.press(BrickButton::Right, 2.0);
            g.press(BrickButton::Down, 2.5);
            for i in 0..level {
                g.press(BrickButton::Right, 3.0 + 0.4 * i as f64);
            }
            g.press_center(4.2);
            g.press_center(start);
            assert!(play(&mut g, &mut [], 75.0, |g| g.num("tleft") <= 0.0 && g.num("rp_n") > 0.0));
            let ev = events(&g);
            let count = |k: u32| ev.iter().filter(|e| e.0 == k && e.1 == 1).count();
            eprintln!("level {level}: score {} fish {} | got away {} eaten {} boots {} stung {} chests {}", g.arr("p_sc")[1], g.arr("p_n")[1], count(4), count(5), count(7), count(8), count(9) + count(10));
        }
    }
}

/// The tutorial (LEFT on the title): P1 lowers the hook, strikes and lands a fish, the steps
/// go on by themselves; RIGHT shows the other steps with their things; CENTER goes back to the
/// title, and a round after it is a normal round.
#[test]
fn tutorial_for_one_player() {
    let mut g = Game::new();
    g.run(1.5);
    g.press(BrickButton::Left, 2.0);
    g.run(2.6);
    assert!(g.shows("轉 P1 的馬達，把魚鉤放下去", 5, 90, 1) && g.shows("右鍵下一步 中鍵離開", 53, 114, 1), "first step\n{}", g.vm.lcd().to_ascii());
    assert_eq!((g.num("t_s"), g.arr("f_st")), (0.0, vec![-1.0; 6]), "an empty sea");
    let mut p1 = [Bot { p: 0, depth: 0.0, speed: 45.0, sloppy: 0.0, press_until: 0.0, drop_kind: None, dropping: false, bait: false, items: false }];
    // lowering the hook: step 2, a small fish comes
    let deg = g.vm.motor(MOTOR[0]).degrees;
    g.vm.set_motor_position(MOTOR[0], deg + 40.0 * 3.0);
    assert!(g.run_while(2.0, |g| g.num("t_s") == 1.0), "step 2 after lowering the hook: depth {:?}", g.arr("p_d"));
    assert!(g.run_while(1.0, |g| g.shows("魚游到鉤上時按 P1 感測器", 5, 102, 1)), "second step\n{}", g.vm.lcd().to_ascii());
    // strike: step 3; landed: step 4
    let mut seen = vec![];
    assert!(
        play(&mut g, &mut p1, 15.0, |g| {
            if seen.last() != Some(&g.num("t_s")) {
                seen.push(g.num("t_s"));
            }
            g.num("t_s") == 3.0
        }),
        "the fish was landed: steps {seen:?}\n{}",
        g.vm.lcd().to_ascii()
    );
    assert_eq!((seen, g.arr("p_n")[0], g.arr("p_sc")[0]), (vec![1.0, 2.0, 3.0], 1.0, 1.0));
    assert!(g.run_while(1.0, |g| g.shows("連續釣到不失手會加分", 5, 90, 1)), "fourth step\n{}", g.vm.lcd().to_ascii());
    // RIGHT: the next steps bring their own things
    let frame = |g: &Game, name: &str| {
        if let Some(dir) = &g.frames {
            std::fs::write(dir.join(format!("tutorial_{name}.png")), g.vm.lcd().to_png(4)).unwrap();
        }
    };
    frame(&g, "4");
    let mut things = vec![];
    for step in 4..15 {
        let at = g.vm.time();
        g.press(BrickButton::Right, at + 0.2);
        let at = g.vm.time();
        g.vm.hold_motor(MOTOR[0], true);
        g.run(at + 2.6);
        assert_eq!(g.num("t_s"), step as f32);
        things.push((g.arr("f_k")[0], g.num("j_st"), g.num("sh_st") > 0.0));
        assert_eq!(g.arr("p_it")[0], if step == 8 { 1.0 } else { 0.0 }, "the net is there in the step about it (step {step})");
        frame(&g, &(step + 1).to_string());
    }
    assert_eq!(things.iter().map(|t| t.0).collect::<Vec<_>>(), [2.0, 4.0, 0.0, 0.0, 0.0, 5.0, 0.0, 6.0, 7.0, 0.0, 0.0], "big fish, boot, chest, eel, king fish in their steps");
    assert!(things[2].1 == 1.0 && things[3].2, "the jellyfish and the shark come in their steps: {things:?}");
    assert!(g.shows("教學結束，按中鍵回開始畫面", 5, 102, 1), "last step\n{}", g.vm.lcd().to_ascii());
    // CENTER: the title again, not a round
    let at = g.vm.time();
    g.press_center(at + 0.2);
    let at = g.vm.time();
    g.run(at + 1.0);
    assert!(g.shows("釣魚對決", 41, 41, 2) && g.num("rp_n") == 0.0, "title again\n{}", g.vm.lcd().to_ascii());
    assert!(g.arr("f_st")[..4].iter().all(|s| *s == 0.0) && g.arr("p_sc") == [0.0, 0.0], "fish swim again, scores are gone");
    // and a round after it is a round
    let at = g.vm.time();
    g.press_center(at + 0.3);
    assert!(g.run_while(8.0, |g| g.num("rp_n") > 20.0), "a round starts");
    assert_eq!((g.num("tleft") > 55.0, g.arr("p_sc"), g.num("sh_st")), (true, vec![0.0, 0.0], 0.0));
}

/// The ports are a setting: P1 on motor B and sensor 2, P2 on motor C and sensor 3. The old
/// ports do nothing then, the new ones play, and a caught fish pulls the new motor.
#[test]
fn ports_are_a_setting() {
    let mut g = Game::new();
    g.run(1.5);
    assert_eq!((g.arr("o_m"), g.arr("o_t")), (vec![0.0, 3.0], vec![0.0, 3.0]), "A + 1 and D + 4 to begin with");
    assert!(g.texts().contains(&"P1:".to_string()) && g.texts().contains(&"A".to_string()) && g.texts().contains(&"D".to_string()), "title names the ports: {:?}", g.texts());
    g.press(BrickButton::Right, 2.0);
    // presses one after the other
    let press = |g: &mut Game, b: BrickButton, n: usize| {
        for _ in 0..n {
            let at = g.vm.time() + 0.25;
            g.press(b, at);
        }
        let at = g.vm.time() + 0.3;
        g.run(at);
    };
    // rows 5..8: P1 motor A -> B, P1 sensor 1 -> 2, P2 motor D -> C, P2 sensor 4 -> 3
    press(&mut g, BrickButton::Down, 5);
    press(&mut g, BrickButton::Right, 1);
    press(&mut g, BrickButton::Down, 1);
    press(&mut g, BrickButton::Right, 1);
    press(&mut g, BrickButton::Down, 1);
    press(&mut g, BrickButton::Left, 1);
    press(&mut g, BrickButton::Down, 1);
    press(&mut g, BrickButton::Left, 1);
    assert_eq!((g.arr("o_m"), g.arr("o_t"), g.num("o_row"), g.num("o_top")), (vec![1.0, 2.0], vec![1.0, 2.0], 8.0, 4.0));
    assert!(g.shows("P1 馬達", 8, 38, 1) && g.shows("P2 感測器", 8, 89, 1) && g.shows("鯊魚水母", 8, 21, 1), "the list has moved up\n{}", g.vm.lcd().to_ascii());
    // the last row: the shaking of the reels can be switched off (and on again)
    press(&mut g, BrickButton::Down, 1);
    assert!(g.num("o_row") == 9.0 && g.num("o_top") == 5.0 && g.shows("捲線器震動", 8, 89, 1) && g.shows("有", 128, 89, 1), "ten rows\n{}", g.vm.lcd().to_ascii());
    press(&mut g, BrickButton::Right, 1);
    assert!(g.num("o_rm") == 1.0 && g.shows("無", 128, 89, 1), "{}", g.vm.lcd().to_ascii());
    press(&mut g, BrickButton::Left, 1);
    assert_eq!(g.num("o_rm"), 0.0);
    press(&mut g, BrickButton::Up, 1);
    assert_eq!((g.num("o_row"), g.num("o_top")), (8.0, 5.0));
    // P2 cannot take P1's motor: LEFT from C skips B and goes to A; RIGHT from A skips B again
    press(&mut g, BrickButton::Up, 1);
    press(&mut g, BrickButton::Left, 1);
    assert_eq!(g.arr("o_m"), [1.0, 0.0], "before C comes A: B is P1's");
    press(&mut g, BrickButton::Right, 1);
    assert_eq!(g.arr("o_m"), [1.0, 2.0]);
    let at = g.vm.time();
    g.press_center(at + 0.2);
    g.run(at + 1.5);
    assert!(g.texts().contains(&"B".to_string()) && g.texts().contains(&"C".to_string()), "title names the new ports: {:?}", g.texts().iter().rev().take(12).collect::<Vec<_>>());
    g.press_center(at + 1.8);
    assert!(g.run_while(8.0, |g| g.num("rp_n") > 5.0), "round started");
    g.calm();
    // the old ports are not read
    for m in MOTOR {
        let deg = g.vm.motor(m).degrees;
        g.vm.set_motor_position(m, deg + 90.0);
    }
    g.vm.set_touch(1, true);
    g.vm.set_touch(4, true);
    let at = g.vm.time();
    g.run(at + 0.5);
    assert_eq!((g.arr("p_d"), g.arr("p_ring")), (vec![0.0, 0.0], vec![0.0, 0.0]), "motors A, D and sensors 1, 4 do nothing");
    g.vm.set_touch(1, false);
    g.vm.set_touch(4, false);
    // motor B is P1's reel, motor C P2's
    let (b, c) = (g.vm.motor(1).degrees, g.vm.motor(2).degrees);
    g.vm.set_motor_position(1, b + 20.0 * 3.0);
    g.vm.set_motor_position(2, c + 30.0 * 3.0);
    let at = g.vm.time();
    g.run(at + 1.0);
    let depth = g.arr("p_d");
    assert!((depth[0] - 20.0).abs() <= 1.0 && (depth[1] - 30.0).abs() <= 1.0, "hooks follow motors B and C: {depth:?}");
    // sensor 2 strikes for P1, sensor 3 for P2; a fish is at P1's hook
    g.put(0, 1.0, 44.0, 60.0, 1.0);
    g.vm.set_touch(2, true);
    g.vm.set_touch(3, true);
    assert!(g.run_while(1.0, |g| g.arr("p_f")[0] == 0.0), "P1 hooked the fish with sensor 2");
    assert!(g.arr("p_cool")[1] > 0.0, "P2 struck at nothing with sensor 3");
    g.vm.set_touch(2, false);
    g.vm.set_touch(3, false);
    // the fish pulls motor B, nothing pulls the others
    let at = g.vm.time();
    g.run(at + 0.3);
    assert!(g.vm.motor(1).running && g.vm.motor(1).power > 0.0, "motor B is pulled: {:?}", g.vm.motor(1).power);
    assert!(!g.vm.motor(0).running && !g.vm.motor(2).running && !g.vm.motor(3).running);
}

/// The opening film: 6.7 s of a scene of wire (boat, waves, sea bed, fish, gulls) with the
/// camera going around it; it ends where the game looks from, and the title's own picture
/// comes in over the wires. A button ends it early and does nothing else.
#[test]
fn opening_film() {
    let mut g = Game::made(Some(SLOW_BRICK), true);
    let mut pictures = std::collections::HashSet::new();
    let mut boxes = vec![];
    let mut t = 0.3;
    while t < 7.2 {
        g.run(t);
        pictures.insert(g.vm.lcd().as_bytes().to_vec());
        // the boat on the screen (corners 66..86 of the scene): the box around it
        let (sx, sy) = (g.arr("i_sx")[66..86].to_vec(), g.arr("i_sy")[66..86].to_vec());
        let w = sx.iter().cloned().fold(f32::MIN, f32::max) - sx.iter().cloned().fold(f32::MAX, f32::min);
        assert!(sx.iter().all(|x| *x > -20.0 && *x < 198.0) && sy.iter().all(|y| *y > -20.0 && *y < 128.0), "the boat stays in the picture at {t}: {sx:?} {sy:?}");
        boxes.push(w);
        if let Some(dir) = &g.frames {
            std::fs::write(dir.join(format!("intro_{:03}.png", (t * 10.0).round() as u32)), g.vm.lcd().to_png(4)).unwrap();
        }
        t += 0.1;
    }
    assert!(pictures.len() > 20, "the camera moves: {} different pictures in 6 s on the slow brick", pictures.len());
    assert!(boxes[boxes.len() - 1] > boxes[0] * 1.5, "the camera comes closer: {:?} -> {:?}", boxes[0], boxes[boxes.len() - 1]);
    // the wires end exactly on the game's picture: the boat's rim, the tip of P1's rod
    let (sx, sy) = (g.arr("i_sx"), g.arr("i_sy"));
    assert!((sx[66] - 56.0).abs() < 0.6 && (sy[66] - 25.0).abs() < 0.6 && (sx[85] - 44.0).abs() < 0.6 && (sy[85] - 12.0).abs() < 0.6, "the wires meet the picture: {:?} {:?}", (sx[66], sy[66]), (sx[85], sy[85]));
    assert!(g.shows("釣魚對決", 41, 41, 2), "the name is in its place at the end\n{}", g.vm.lcd().to_ascii());
    g.run(8.0);
    assert!(g.shows("釣魚對決", 41, 41, 2) && g.num("rp_n") == 0.0, "then the title\n{}", g.vm.lcd().to_ascii());

    // CENTER in the film: straight to the title, no round
    let mut g = Game::made(None, true);
    g.run(1.0);
    g.press_center(1.2);
    g.run(3.0);
    assert!(g.shows("釣魚對決", 41, 41, 2) && g.num("i_t") < 1.6 && g.num("rp_n") == 0.0, "the button ended the film\n{}", g.vm.lcd().to_ascii());
}

/// The film before a round: CENTER on the title, 5 s of the camera plunging from high above
/// the boat into the water and coming to rest where the game looks from, the game's picture
/// wiped in over the wires; then the countdown from 5, then the round.
#[test]
fn film_before_the_round() {
    let mut g = Game::made(Some(SLOW_BRICK), true);
    g.run(1.0);
    g.press_center(1.2);
    g.run(3.5);
    assert!(g.shows("釣魚對決", 41, 41, 2), "the opening film was cut short: title\n{}", g.vm.lcd().to_ascii());
    g.press_center(4.0);
    let mut pictures = std::collections::HashSet::new();
    let (mut high, mut low) = (0.0f32, 0.0f32);
    let mut t = 4.4;
    while t < 9.0 {
        g.run(t);
        pictures.insert(g.vm.lcd().as_bytes().to_vec());
        high = high.max(g.num("i_h"));
        low = low.min(g.num("i_h"));
        assert_eq!(g.num("rp_n"), 0.0, "no round yet");
        if let Some(dir) = &g.frames {
            std::fs::write(dir.join(format!("dive_{:03}.png", (t * 10.0).round() as u32)), g.vm.lcd().to_png(4)).unwrap();
        }
        t += 0.1;
    }
    // flat and at rest: the wires lay on the game's picture (rim of the boat, tip and hook of P2)
    let met = {
        let (sx, sy) = (g.arr("i_sx"), g.arr("i_sy"));
        assert!((sx[66] - 56.0).abs() < 0.6 && (sy[66] - 25.0).abs() < 0.6 && (sx[88] - 134.0).abs() < 0.6 && (sy[88] - 12.0).abs() < 0.6 && (sy[89] - 36.0).abs() < 0.6, "the wires meet the picture: {:?} {:?} {:?}", (sx[66], sy[66]), (sx[88], sy[88]), sy[89]);
        g.num("i_m") == 1.0
    };
    assert!(pictures.len() > 15, "the camera moves: {} different pictures in 4 s on the slow brick", pictures.len());
    assert!(high > 200.0 && low < -20.0 && met, "the camera goes from high above the water to below it: {high} .. {low}, met {met}");
    assert!(g.run_while(0.8, |g| g.shows("預備！", 56, 55, 2)), "ready\n{}", g.vm.lcd().to_ascii());
    assert!(g.vm.sound_log().iter().any(|s| s.frequency == 262), "the dive has its sound");
    // then the countdown from 5, one number a second, and the round
    let mut seen = vec![];
    let start = g.vm.time();
    assert!(g.run_while(8.0, |g| {
        let c = g.num("cnt");
        if (c == 5.0 || !seen.is_empty()) && seen.last() != Some(&c) {
            seen.push(c);
        }
        g.num("rp_n") > 0.0
    }), "the round starts");
    assert_eq!(seen, [5.0, 4.0, 3.0, 2.0, 1.0, 0.0]);
    let took = g.vm.time() - start;
    assert!(took > 4.9 && took < 6.5, "film end to round: {took} s");
}

/// For a video of everything in one go (game/video.py --whole): opening film, title, the film
/// before the round, countdown, a round of the two bots, the winner's show and the result.
/// Needs FISH_DX_FRAMES; run with `--ignored whole_game`.
#[test]
#[ignore = "only makes the pictures of a video"]
fn whole_game() {
    let mut g = Game::made(Some(SLOW_BRICK), true);
    let dir = g.frames.clone().expect("FISH_DX_FRAMES");
    // the opening film to its end, the title for three hints, then CENTER
    g.run(10.5);
    assert!(g.shows("釣魚對決", 41, 41, 2), "title\n{}", g.vm.lcd().to_ascii());
    g.press_center(10.6);
    assert!(g.run_while(12.0, |g| g.num("rp_n") > 0.0), "film, countdown, round");
    let mut bots = [
        Bot { p: 0, depth: 0.0, speed: 38.0, sloppy: 0.02, press_until: 0.0, drop_kind: None, dropping: false, bait: true, items: true },
        Bot { p: 1, depth: 0.0, speed: 40.0, sloppy: 0.03, press_until: 0.0, drop_kind: Some(2.0), dropping: false, bait: false, items: true },
    ];
    let start = g.vm.time();
    while g.num("tleft") > 0.0 && g.vm.time() < start + 70.0 {
        let t = g.vm.time() + 0.02;
        g.run(t);
        for b in bots.iter_mut() {
            b.step(&mut g, 0.02);
        }
    }
    // time up, the winner's show, the result with both hints
    let end = g.vm.time();
    g.run(end + 13.0);
    assert!(g.shows("最高 ", 24, 91, 1), "result\n{}", g.vm.lcd().to_ascii());
    let lines: Vec<String> = g.vm.sound_log().iter().map(|e| format!("{} {} {} {}", e.time, e.frequency, e.duration_ms, e.volume)).collect();
    std::fs::write(dir.join("sound.txt"), lines.join("\n")).unwrap();
    eprintln!("whole game: {:.1} s, scores {:?}", g.vm.time(), g.arr("p_sc"));
}
