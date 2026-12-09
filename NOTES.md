# Notes of the work on the game

Written while the game was still part of the EV3 Studio repository (until December 2026), newest first.
Paths: `tools/fish_duel_dx/` is now `game/`, `examples/fish_duel_dx.ev3s` is `fish_duel_dx.ev3s`,
`crates/ev3s/tests/` is `crates/checks/tests/`, the page moved from `/ev3-studio/` to `/fishing-dx/`.

## The film before a round, countdown from 5
- Owner: another 3-D film after the start is pressed, at most 5 s, then a countdown of 5 s.
  `dive()` (4.4 s, `var s_on = 1`, tests switch it off like `i_on`): the same camera and
  `project()`, now looking at height `i_ty`: from 80 above the water around the boat down to
  70 below, target sinking to -45. Surface and sea bed as 3 x 3 nets, the boat without cabin,
  the lines down to two hooks, two wire fish circling (corners in `i_fl`, `i_fh`). Jingle 15.
  It runs after the seed is taken and before `rp_start()`, not in a replay.
- The countdown is 5 x 10 ticks now (was 3 x 7); `director.js` COUNT = 5.0; the film of a full
  replay has 12 s after the round (`film.js` TAIL; with 7 it ended inside the winner's show).
- The winner's show sets `anim = timer(2)`: with `dt` capped at 0.1 s it ran slow on a slow brick.

## The opening film (3-D camera)
- Owner asked for a film at the start with a 3-D camera move. `intro()` runs once when the
  program starts (not in a replay; `var i_on = 1`, the tests start with 0 by changing that line
  of the source, `Game::made(ips, true)` keeps it): a wire model of the boat (23 corners
  `i_x/i_y/i_z`, 28 edges written out as `screen.line` calls) on a 5 x 5 net of lines, seen by
  a camera that circles it (`project()`: turn by `i_ang`, look down at the middle from height
  `i_h` and distance `i_r`, divide by depth, focal length 150). 300 degrees around, from
  300 / 110 to 115 / 26, eased; horizon line and sun; the name comes up at 4.3 s. Any button ends it.
- **The compiler shows the screen at the end of every loop round that drew something.** A
  drawing loop therefore shows half-made pictures (and costs an update each round). Loops in
  the intro and in the winner's show only work things out; drawing is written out call by call
  (`leap(k)`, `rocket(k)`, `ray(a)`, `spark(a)` for the show).
- Test `opening_film` (slow brick model: more than 25 different pictures in 6 s, the boat stays
  in the picture and grows, a button ends it). No sound in the film.

## The video is worked out, not recorded
- Owner: the page should compute the video instead of playing the whole round. `render.js`:
  every picture of the replay goes into a `VideoEncoder` (H.264), the tones are rendered with
  an `OfflineAudioContext` and go into an `AudioEncoder` (AAC), `vendor/mp4-muxer.mjs` (MIT,
  v5.2.2) writes the MP4. `main.js` `makeVideo()` tries this first; where `fastVideo()` says no
  (no WebCodecs, no AAC encoder) or it throws, the old MediaRecorder recording runs.
- Measured in Chrome 158 on the Mac (busy machine): a 72 s event film and a 70 s full replay
  each in 16.7 s, 1.1 / 1.5 MB, 30 fps, with sound. Not tried: Safari, iPhone, Android,
  Firefox (Firefox has no AAC encoder: it will fall back to the recording).

## The winner's show
- `victory()` draws it while `v_on == 1 and anim < 5.6` in the result loop (clock: `anim`):
  0-1.6 s the cup comes up on the winner's line (the loser's holds a boot), 1.6-3.2 s three
  golden fish leap over the boat, 3.2-5.6 s night with rockets (ten rays each, `sin`/`cos`),
  the name bouncing and the cup in a white disc; then a curtain opens on `result_panel()`
  (the old body of the loop) and the points count up (`v_up`). Jingle 14 = a rocket's pop.
- Buttons work as on the result screen from 1 s on, so the show can be cut short. No show for
  a draw. It uses no rnd() and calls world() as before: replays end in the same state.
- The event film of the page (director.js draws its own result) does not have the show; the
  full replay does, as it runs the program.

## Volumes in the settings
- Rows 2 and 3 are off / soft / middle / loud: `o_mus`, `o_sfx` stay the on-off bits that travel
  in the seed; the level is `o_mv`, `o_sv` (0-2) -> `mu_v` 12 / 25 / 50 and `sf_v` 40 / 70 / 100,
  used as `volume=` of every tone. The levels are not in the seed: the replay page plays the
  middle volumes (`webpage.py` reads `volume=sf_v` as 70).

## Items and bait (sensor held down)
- The owner wants few presses on the brick in a round: items were on LEFT / RIGHT for one
  commit, now the sensor held for 6 ticks uses the item, and only without an item it is bait
  (`p_bpr` = this hold has used the item). The brick as P2 uses its item through `c_it`.
  The recorder is back to four channels. Lines below that speak of buttons are history.
- `p_it[p]`: 0 none, 1 net, 2 tangle, 3 double; drawn next to the rod. Used with LEFT (P1) /
  RIGHT (P2): `use_item(p)`. A round starts with a net; a chest now gives 2 or 3 instead of
  acting at once. A stunned player cannot use an item.
- Bait: sensor down with an empty hook for 6 ticks -> `bait()` moves the swim depth (`f_y0`)
  of fish within 70 px towards the hook, 3 px a tick; 3 s at most, then 8 s off (`p_ba`, `p_bc`).
  A short press is still the strike (on the press edge), so a held strike turns into bait.
- The recorder has six channels now: the two buttons are `in_b[0]`, `in_b[1]` (read in
  `read_in()`), `rp_v[4]`, `rp_v[5]`. The brick as P2 writes `rp_v[5]` itself; it never baits.
- Event link: 13 kinds x 49 time steps (1.2 s of a 60 s round), format 13 / 15 / 17. Kind 9 and
  10 are now "item used", 11 chest landed, 12 net thrown. What a net caught is NOT in the link:
  the event film shows the net but not its fish, and its running score can be behind until
  the end (the final scores are the link's). The full replay is exact as before.
- Cost: 2,185 blocks, .rbf 79 KB; on the slow brick model 466 of 600 pictures (was 495).
- Nobody has played it: the numbers (net 30 x 22 px, bait 70 px / 3 s / 8 s) are guesses.

## Ports are a setting
- The ports the game starts with are A + 1 (P1) and D + 4 (P2) since the owner asked for it
  (they were B + 1 and C + 2).
- `o_m` (motor port of P1, P2: 0-3 = A-D), `o_t` (sensor port 0-3 = 1-4). The language has no
  port in a variable, so `read_in()` reads the chosen ports with if-chains into `in_m`, `in_t`,
  and `reel(p, power)` drives the chosen motor; only the chosen ports are touched.
- The recorder's channels are now `in_m[0]`, `in_m[1]`, `in_t[0] == 1`, `in_t[1] == 1`;
  `replay.insert(..., poll="read_in()")` puts the call before every read (tick loop, sample,
  resync). The recording does not know the ports; they are not in the seed.
- Settings: 9 rows, 5 on the screen (`o_top`), rows 5-8 are the ports; a port of the other
  player is skipped (`next_port`). The title bar names the ports. `motor.X.reset()` at the
  start of a round is gone (the recorder takes its own zero).
- Test `ports_are_a_setting` (A + 3 and D + 4: old ports dead, new ones play, the catch pulls
  motor A). The shark eating a catch moved from the bots' round (luck) to `things_in_the_water`.
- Not known: what the real brick returns for a touch sensor port with nothing plugged in
  (only read when chosen).

## Tutorial (LEFT on the title)
- `tutorial()`: one player (reel B, sensor 1) in the real game code (`player(0)`, `world()`,
  `jelly_step`, `shark_step`) with a sea that holds only the thing of the step (`tutor_step`:
  `t_k` = kind in slot 0; jellyfish / shark timers). Steps 0-2 go on when done (hook down,
  strike, landed), RIGHT = next, CENTER = title. Reel read directly (no recorder, no ticks).
- Title hints are three now (start / settings / tutorial), 1.2 s each.
- 62 more Chinese characters: the .rbf went from 52 to 70 KB. 1,937 blocks.
- Test `tutorial_for_one_player`. Not tried by a person: the wording, and whether 26 px/s is a
  good speed for a first fish.

## More to the game: streak, depth, boot, jellyfish, chest, the brick as P2
- Kinds on a hook are now 0-3 fish, 4 boot, 5 chest (`k_*` arrays have 6 entries, `k_y0`/`k_yr`
  say where each kind swims: small near the surface, big and golden deep, the chest on the bed).
- Streak `p_cb`: a catch gets `min(streak, 3)` more points; reset by got away / eaten / boot /
  sting. Chest: `rnd` picks tangle (other player: `drop_fish`, 4 s without strike) or double
  (`p_dbl` 8 s). Jellyfish (`jelly_step`, with the shark setting): stings a line whose hook is
  below its top. Marks of the streak under the bar; the bar shows x2 / x4 per player.
- `cpu()` (setting 玩家: 2 人 / 電腦 易 / 電腦 難, 2 more bits in the seed, now 7): writes
  `rp_v[1]`, `rp_v[3]` after `rp_sample()` in normal and in replay mode, so nothing about it is
  recorded and the recorder did not change; motor C is not driven. Alone in the sea it scores
  about 6-47 (easy) and 53-93 (hard) in 60 s (`cpu_scores`, ignored test). Not tried against people.
- Page id of the big QR codes is `seed / 64` (the low bits are settings now).
- Small QR code: 12 kinds x 54 time steps (1.1 s; was 7 x 92), format 7 / 9 / 11; new kinds 7 boot,
  8 stung, 9 chest + tangle, 10 chest + double. `director.js`: `pointsOfAll` (streak, double),
  boots and chests are reeled in like fish, a jellyfish drifts by for every sting (two stings
  that fit are one jellyfish), a tangled player only shows the message (if the link has it
  land something meanwhile, the film shows that too).
- Tests: `things_in_the_water` puts each thing at the hook and checks points and effects,
  `the_brick_plays_p2` plays and replays a round against the brick; the web test has a made-up
  link with every kind.
- Slow simulated brick: 508 of 600 pictures (520-529 before). 1,794 blocks, .rbf 52 KB.
- Open: balance (a perfect bot reaches 88 with streaks), the hard brick may be too strong,
  whether people notice the jellyfish in time on the real LCD.

## Check number of the full replay: 36 bits over every move (recording format 3)
- Was 10 bits made from the end scores. Now three sums modulo 4093, 4091, 4079 (`rp_mix`,
  products below 2^24 so the brick's 32-bit floats stay exact) over the seed, every channel
  value of every tick, the game's end number and the tick count; kept in `rp_c0..2`, stored in
  the array `rp_check`, 3 x 12 bits in the header. The page and `ev3-replay` compare all 36 bits
  (`Film::check()` is an f64). Old pages (format 2) are refused.
- Cost on the slow simulated brick: none measurable (529 of 600 pictures drawn, 520 before).
- The owner had asked for a SHA-256 page; not built: the language has no bit operations and
  only 24 exact bits, so it would take the brick a long time (not measured), need one more
  page, and without a secret it would not stop forgery either. He chose the longer check.
- Test changes: the simulator is stepped in 4 ms (the moves of a tick were sometimes read while
  the next tick was writing its own), DOWN on the result screen is held 0.5 s (the buttons are
  read once per picture there; on a slow brick a short tap can be missed - not changed in the game).

## Fish Duel DX: background tune and a settings screen
- Tune: 32 notes played by the sound thread between jingles (volume 25, faster in the last 15 s,
  silent while paused). The final `else:` of the jingle chain became `elif cur == 13:`.
- Settings (RIGHT on the title; UP/DOWN row, LEFT/RIGHT change, CENTER back): round time
  60/90/30 s, tune, jingles, shark. Kept until the program ends (nothing is stored on the brick).
- They travel in the low 5 bits of `rp_seed`, so the full replay plays with the same settings
  without a change of format; the small QR code says the round length in its format number
  (1, 3, 5 = 60, 90, 30 s) and the page's director follows it (`ROUND`, `TOTAL` are set by
  `decode`). Test `settings_change_the_round` (menu, 30 s round, no shark, no tune, replay equal).
- A 90 s round was only run once in the simulator (3 pages with sparse moves); real play will
  need more pages. The event replay has no tune.

## Job: Fish Duel DX – full replay from recorded moves (several pages of a big QR code)
Owner's request: a general replay instead of one that acts out events; several QR codes, the
web page asks for the next page ("掃完一個後要求按主機按鈕翻頁"). Built without the brick; a scan
test program for the real LCD was handed over (2 px vs 3 px squares), result not known yet.

- **Measured first** (`crates/ev3s/examples/dx_trace.rs`, hand-like players in the simulator):
  the moves of a 60 s round need 380 (no tremor at all) to 870 bytes (wild spinning), about
  550 for a normal player; close to what an arithmetic coder would reach. One QR code that
  the LCD can show holds about 206 bytes, so one code is never enough: 2 to 5 pages.
- **The game is now deterministic from the countdown on** (`tools/fish_duel_dx/replay.ev3s.in`,
  inserted at `#@REPLAY`): ticks of 0.1 s (`tick()`: waits on timer 1, latches short touch
  presses, leaves every second picture out when the brick is slow, never a tick), own random
  numbers (`rnd()`, x = (75 x + 74) mod 65537, seed from the title screen's clock), no `sin`
  in the logic, `reset_world()`. Inputs are read once per tick by `rp_sample()`: reel steps of
  3 degrees (-60..60 per tick) and the two touch sensors.
- **Recorder on the brick**: four bit streams (10 bits per number): reels = rest runs
  (Exp-Golomb order 2) / change of the step as adaptive Rice code with escape; touch = ticks
  until the next change. `rp_pack()` adds a header (format, program number, seed, ticks,
  check value, stream lengths).
- **Big QR code** (`tools/fish_duel_dx/qr10.py`, checked against the `qrcode` package):
  version 10, level L, mask 0, four Reed-Solomon blocks, 2 x 2 pixels per square (114 px).
  Link prefix + 334 characters = 167 numbers: seed % 1024, page * 32 + pages - 1, 165 numbers
  of the recording. UP on the result screen; CENTER next page, LEFT back, DOWN returns to the
  result screen (the small code on DOWN is still there, and also returns to the result screen
  now). First page in the simulator: about 460,000 VM instructions.
- **Replay = the same program**: started with LEFT + RIGHT held down it sets `rp_mode = 1`,
  waits for `rp_log` (four numbers per tick) and `rp_seed`, then plays the round from them.
  `crates/ev3-replay` (new, also WebAssembly for the page) does that in `ev3-vm` and returns a
  film: LCD and brick light 10 times per second, all tones. `Vm::set_global_f32` /
  `set_array_f32` are new. The program's `rp_check` (from scores and fish) must equal the
  recorded one, else the page warns.
- **Page** (`site/`, see `site/README.md`): `pages.js` (links, collecting pages, decoder),
  `film.js`, `scan.js` (camera: `BarcodeDetector` or the vendored jsQR), `main.js` (both kinds
  of replay in one player). Pages scanned with the phone's camera app one by one are kept in
  localStorage for 30 minutes, so the in-page camera is optional. The program is found by its
  number in `site/replay/programs/` (`build.py` writes the current one; `rp_prog` is the CRC
  of the source).
- Tests: the bot test plays on a slow simulated brick (pictures get left out), reads every page
  with `rqrr`, decodes it, compares with the moves the game took, replays in a fresh VM (same
  end state including the random number generator, all 600 pictures drawn), makes the film,
  and keeps `site/replay/testdata/round.json` current (`FISH_DX_FIXTURE=1`). vitest
  `replay-full.test.ts`: page collection, decoder, film through the WebAssembly build.
  By hand: the page in Chrome (first page by link, the others through `scanned()`), jsQR on
  the simulated page pictures (reads them also with low contrast, tilted, small; not with
  heavy blur).
- **Not tested**: everything on a real brick (does a phone read 2 px squares on the LCD; how
  long a page takes; whether the brick keeps 10 ticks per second; whether its float results
  equal the simulator's, which the replay needs: + - * / floor and % only, by design); the
  camera in the page on any phone; iOS/Android video recording.
- Older links (94 characters) still work; programs from before this change have no `rp_*`.
- **Inputs are no longer fixed to motors B, C and touch 1, 2** (owner: 把寫死的BC12改掉). A
  program lists its channels in one place (`CHANNELS` in `build.py`: `reel(expr, step)`,
  `value(expr, step)`, `switch(expr)`, up to 8, any expression of the language);
  `tools/fish_duel_dx/replay.py` makes the blocks that depend on them and inserts them into
  `replay.ev3s.in`. The recording's header (format 2) lists the kind of every channel, so the
  decoder (`site/replay/pages.js`), `ev3-replay` and the page know nothing about ports.
  Second program as proof: `crates/ev3s/tests/data/replay_demo.ev3s` (distance, motor A, button
  up, touch 3, reflected light; made by `python3 tools/fish_duel_dx/replay.py`), test
  `replay_recorder.rs`; it found that a negative check number corrupted the header (now
  `floor(abs(check)) % 1024`). Still specific to the fishing game: the page's title and texts.

## Job: Fish Duel DX – pause, QR code of the round, replay web page
Owner's requests: 按主機中間按鈕可以暫停遊戲; 加入 qr code 編碼器，遊戲結束後生成 QR code，可以生成遊戲回放影片.
Decisions (asked): encoder only inside the game (not a new EV3 Studio block); page on GitHub
Pages of this repo; built without waiting for a scan test on the real brick.

- **Pause**: CENTER during the round. Reels coast, clock/animation/reel positions continue
  where they were (`pause_t`, `last`, `p_last`).
- **Event log**: the game records up to 44 events (`ev`, `log_ev`): fish landed (kind 0-3),
  got away, eaten by the shark, shark starts to cross; each `((time step 0..91) * 7 + kind) * 2
  + player`. The double-points switch moved before `player()` so points follow from the step.
- **QR code on the brick** (DOWN on the result screen), all in the .ev3s language
  (`tools/fish_duel_dx/qr.py` has the format, the small tables and a reference encoder that is
  checked against the `qrcode` Python package): version 5, level L, mask 0, 3 x 3 pixels per
  square (111 px). Content = `https://cheerawab.github.io/ev3-studio/#` (byte mode) + 94
  characters 0-9 A-Z (alphanumeric mode) = 47 pairs: 2 scores, format + count, 44 events.
  `qr_tables()` builds the XOR table and GF(256) log/exp tables on first use (the language has
  no bit operations and big array literals make huge blocks), `make_qr()` fills the data
  codewords and does the Reed-Solomon division, `draw_qr()` walks the data squares.
  Simulator: about 194,000 VM instructions for the first code. Time on a real brick: unknown.
- **Replay page** `site/` → <https://cheerawab.github.io/ev3-studio/> (workflow
  `.github/workflows/pages.yml`, plain ES modules, no build step):
  - `replay/game.gen.js`: the game's variables and blocks transpiled to JavaScript by
    `tools/fish_duel_dx/webpage.py`, so the page draws with the same code as the brick;
    `replay/data.gen.js`: the simulator's own fonts, the Chinese glyphs in use, the jingles;
  - `replay/lcd.js`: port of the firmware drawing routines (from `crates/ev3-vm/src/lcd.rs`)
    and of the compiler's text layout;
  - `replay/director.js`: makes a round in which exactly the logged events happen at the logged
    times; fish routes and hook movement between events are invented (same link = same film);
  - `replay/main.js`: player, sound (WebAudio square waves), "製作影片" (MediaRecorder on the
    canvas + sound, mp4 or webm depending on the browser).
- Tests: the bot test presses DOWN, reads the QR code on the simulated LCD with the `rqrr`
  crate and checks that the link equals scores + event log and that the events add up to the
  scores; vitest `replay-site.test.ts` plays that link through the director (every event shown
  within one time step, same scores, deterministic). By hand: OpenCV also reads the picture
  (also blurred with low contrast); Chrome on macOS recorded a 72 s h264 + aac mp4.
- **Not tested**: scanning the real LCD with a phone (contrast, 0.75 mm squares); how long
  the brick needs for the code; Safari / iOS and Android video recording; more than 44 events
  in a round are cut off (the page then shows the link's final scores at the end).

