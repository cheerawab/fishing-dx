// Fish Duel DX replay: turns the link of the QR code back into a round.
//
// The link only says WHAT happened and WHEN (scores and up to 44 events: fish landed, fish got
// away, fish eaten by the shark, shark crossings; game/qr.py). This "director"
// plays a round in which exactly those things happen at those times, drawn by the game's own
// drawing blocks (game.gen.js). Where the fish swam and how the hooks moved in between is not
// in the link: that part is made up (the same way for the same link).

import { makeGame } from './game.gen.js';
import { LINK, JINGLES, TUNE } from './data.gen.js';
import { Lcd, makeScreen } from './lcd.js';

// length of the round of the link that decode() read last: 60, 90 or 30 s (a game setting)
export let ROUND = 60;
const ROUNDS = [60, 90, 30];
const TITLE = 2.0;
const COUNT = 5.0;
const TIMEUP = 1.8;
const RESULT = 6.0;
export let TOTAL = TITLE + COUNT + ROUND + TIMEUP + RESULT;
const T0 = TITLE + COUNT; // start of the round on the film

// what can be on a hook: 0-3 fish (small, striped, big, golden), 4 old boot, 5 treasure chest
const POINTS = [1, 2, 5, 8, -3, 2];
const UP_SPEED = [46, 42, 32, 44, 50, 36]; // reeling it in, pixels per second
const SWIM = [28, 18, 10, 50, 12, 14]; // slowest speed, and what chance adds to it
const SWIM_MORE = [22, 14, 8, 20, 8, 6];
const HIGHEST = [46, 56, 84, 92, 50, 104]; // where it swims: highest place, room below it
const ROOM = [26, 34, 22, 14, 54, 3];
// kinds of events (game/qr.py): 0-3 fish landed, then:
const LOST = 4;
const EATEN = 5;
const SHARK = 6;
const BOOT = 7;
const STUNG = 8;
const TANGLE = 9; // item used: the other player's line is tangled
const DOUBLE = 10; // item used: double points for 8 seconds
const CHEST = 11; // a chest was landed: an item for later
const NET = 12; // item used: the net
const JELLY_SPEED = 26;
const DOWN_SPEED = 55;
const HOOK_X = [44, 134];

/** Link text after '#' -> { scores, events: [{ t, step, kind, p }] } or { error }. */
export function decode(fragment) {
  const s = (fragment || '').replace(/^#/, '').trim().toUpperCase();
  if (s.length !== 2 * LINK.pairs || /[^0-9A-Z]/.test(s)) return { error: 'length' };
  const v = [];
  for (let i = 0; i < LINK.pairs; i++) v.push(parseInt(s.substr(2 * i, 2), 36));
  // format 1, 3, 5: the round was 60, 90, 30 s long
  const length = (Math.floor(v[2] / 45) - LINK.format) / 2;
  if (!(length in ROUNDS)) return { error: 'format' };
  ROUND = ROUNDS[length];
  TOTAL = TITLE + COUNT + ROUND + TIMEUP + RESULT;
  const n = v[2] % 45;
  if (n > LINK.events) return { error: 'count' };
  const events = [];
  for (let i = 0; i < n; i++) {
    const e = v[3 + i];
    const step = Math.floor(e / (2 * LINK.kinds));
    const kind = Math.floor(e / 2) % LINK.kinds;
    if (step >= LINK.timeSteps) return { error: 'time' };
    if (kind > NET) return { error: 'kind' };
    events.push({ step, kind, p: e % 2, t: ((step + 0.5) / LINK.timeSteps) * ROUND });
  }
  return { scores: [v[0], v[1]], events, text: s, round: ROUND };
}

/**
 * What every event did to its player's score, in the order of the events: a fish or a chest
 * gets up to 3 points more for the streak (catches in a row), double while a chest's double
 * lasts and double in the last 15 seconds; a boot costs 3. null for events without points
 * and for the net (the link does not say what it caught).
 * (Times are only known to a second or so, and a net's catch counts for the streak: the film
 * can be off; the final scores come from the link itself.)
 */
export function pointsOfAll(events) {
  const streak = [0, 0];
  const double = [-1, -1];
  return events.map((e) => {
    const p = e.p;
    if (e.kind === SHARK) return null;
    if (e.kind === BOOT) {
      streak[p] = 0;
      return -3;
    }
    if (e.kind === LOST || e.kind === EATEN || e.kind === STUNG) {
      streak[p] = 0;
      return null;
    }
    if (e.kind === DOUBLE) double[p] = e.t + 8;
    if (e.kind === TANGLE || e.kind === DOUBLE || e.kind === NET) return null;
    const base = e.kind <= 3 ? POINTS[e.kind] : POINTS[5];
    const points = (base + Math.min(streak[p], 3)) * (e.t < double[p] ? 2 : 1) * (e.t >= ROUND - 15 ? 2 : 1);
    streak[p] += 1;
    return points;
  });
}

function rng(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

function hash(s) {
  let h = 2166136261;
  for (let i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 16777619);
  return h >>> 0;
}

/** When the shark's mouth is at player p's hook, counted from the start of its crossing. */
const mouthDelay = (p, dir) => (HOOK_X[p] - 89 + 109 * dir) / (75 * dir);

/** When the jellyfish is at player p's line, counted from the start of its drift. */
const jellyDelay = (p, dir) => (HOOK_X[p] - 89 + 100 * dir) / (JELLY_SPEED * dir);

/**
 * The script of the round: per player what its hook does ("attempts"), and the sharks.
 * attempt = { kind: 'catch' | 'lost' | 'gulp', k (fish kind), D (hook depth), tStrike, T,
 *             fish: { dir, speed } }
 */
export function plan(data) {
  const rnd = rng(hash(data.text) ^ 0x5eed);
  const points = pointsOfAll(data.events);
  const sharks = data.events.filter((e) => e.kind === SHARK).map((e) => ({ t: e.t, dir: e.p === 0 ? 1 : -1, y: 0, gulps: [] }));
  // every sting belongs to a jellyfish: one drift can sting both players, 3.5 s apart
  const jellies = [];
  for (const e of data.events) {
    if (e.kind !== STUNG) continue;
    const last = jellies[jellies.length - 1];
    if (last && last.stings.length === 1 && last.stings[0].p !== e.p && Math.abs(e.t - last.stings[0].t - 90 / JELLY_SPEED) < 1.8) {
      // the same one drifts on from the first player's line to the second's
      last.dir = last.stings[0].p === 0 ? 1 : -1;
      last.t = last.stings[0].t - jellyDelay(last.stings[0].p, last.dir);
      last.stings.push(e);
      e.jelly = last;
      e.at = last.t + jellyDelay(e.p, last.dir);
      continue;
    }
    const dir = rnd() < 0.5 ? 1 : -1;
    const j = { t: e.t - jellyDelay(e.p, dir), dir, y: 52 + Math.floor(rnd() * 44), stings: [e] };
    e.jelly = j;
    e.at = e.t;
    jellies.push(j);
  }
  // every "eaten" belongs to a shark crossing
  const gulps = data.events.filter((e) => e.kind === EATEN);
  for (const g of gulps) {
    let best = null;
    for (const s of sharks) {
      if (g.t >= s.t - 1.2 && g.t <= s.t + 4.6 && (!best || Math.abs(g.t - s.t) < Math.abs(g.t - best.t))) best = s;
    }
    if (!best) {
      best = { t: g.t - 1.5, dir: rnd() < 0.5 ? 1 : -1, y: 0, gulps: [] };
      sharks.push(best);
    }
    if (!best.gulps.some((x) => x.p === g.p)) best.gulps.push(g);
    g.shark = best;
  }
  sharks.sort((a, b) => a.t - b.t);
  for (const s of sharks) {
    s.y = 52 + Math.floor(rnd() * 49);
    if (s.gulps.length) {
      // the crossing starts so that the mouth is at the first victim's hook at the right time
      const g = s.gulps[0];
      s.t = Math.max(g.t - mouthDelay(g.p, s.dir), 1.6);
    }
    s.t = Math.min(s.t, ROUND - 3.5);
  }
  for (let i = 1; i < sharks.length; i++) sharks[i].t = Math.max(sharks[i].t, sharks[i - 1].t + 5.2);

  // items are used at once, whatever the hook does
  const uses = [0, 1].map((p) => data.events.filter((e) => e.p === p && (e.kind === TANGLE || e.kind === DOUBLE || e.kind === NET)));
  const attempts = [[], []];
  for (let p = 0; p < 2; p++) {
    let free = 0; // the hook is free from here on
    let depth = 0;
    let slotFree = -T0; // the player's fish slot is empty from here on
    for (let n = 0; n < data.events.length; n++) {
      const e = data.events[n];
      if (e.p !== p || e.kind === SHARK || e.kind === TANGLE || e.kind === DOUBLE || e.kind === NET) continue;
      let a;
      if (e.kind <= 3 || e.kind === BOOT || e.kind === CHEST) {
        // something is reeled in: a fish, a boot (kind 4 on the hook) or a chest (5)
        const k = e.kind <= 3 ? e.kind : e.kind === BOOT ? 4 : 5;
        const up = UP_SPEED[k];
        const T = Math.max(e.t, free + 0.45);
        const avail = T - free - 0.25;
        // it was hooked where its kind swims, or higher when there was no time for that
        let D = HIGHEST[k] - 40 + Math.floor(rnd() * (ROOM[k] + 1));
        while (D > 5 && Math.abs(D - depth) / DOWN_SPEED + D / up > avail) D -= 1;
        a = { kind: 'catch', k, D, tStrike: T - D / up, T, points: points[n] };
        if (k === 5) {
          // what was in the chest shows when it is used (not used: the link does not say)
          const used = data.events.slice(n + 1).find((x) => x.p === p && (x.kind === TANGLE || x.kind === DOUBLE || x.kind === CHEST));
          a.item = used && used.kind === DOUBLE ? 3 : 2;
          // used in the same time step as the chest came up: a moment after it, not before
          if (used && used.kind !== CHEST) used.at = Math.max(used.t, T + 0.7);
        }
        free = T;
        depth = 0;
      } else if (e.kind === STUNG) {
        // the hook waits below the jellyfish's top when it drifts by
        const T = Math.max(e.at, free + 0.5);
        const D = Math.max(12, Math.min(72, e.jelly.y - 36 + Math.floor(rnd() * 12)));
        a = { kind: 'sting', D, tStrike: T, T };
        free = T + 2.0;
        depth = D;
      } else if (e.kind === LOST) {
        const T = Math.max(e.t, free + 2.0);
        let D = 44 + Math.floor(rnd() * 20);
        const room = T - 1.25 - free - 0.3;
        D = Math.min(76, Math.max(D, Math.ceil(80 - 28 * room)));
        a = { kind: 'lost', k: rnd() < 0.7 ? 2 : 1, D, tStrike: T - 1.25 - (80 - D) / 28, T };
        free = T + 0.8;
        depth = 80;
      } else {
        const s = e.shark;
        const T = s.t + mouthDelay(p, s.dir);
        const D = Math.max(8, Math.min(62, s.y - 40));
        a = { kind: 'gulp', k: Math.floor(rnd() * 3), D, tStrike: Math.min(Math.max(free + 0.4, T - 1.0 - rnd() * 0.8), T - 0.3), T, shark: s };
        free = T + 1.5;
        depth = D;
      }
      if (a.kind === 'sting') {
        attempts[p].push(a);
        continue;
      }
      // the fish comes in from a side and is at the hook at the moment of the strike
      let dir = rnd() < 0.5 ? 1 : -1;
      let speed = (SWIM[a.k] + rnd() * SWIM_MORE[a.k]) * (a.tStrike > ROUND - 15 ? 1.2 : 1);
      const dist = (d) => Math.abs(HOOK_X[p] - (89 - 115 * d));
      const room = a.tStrike - slotFree - 0.2;
      if (dist(dir) / speed > room && dist(-dir) < dist(dir)) dir = -dir;
      if (dist(dir) / speed > room) speed = Math.min(dist(dir) / Math.max(room, 0.25), 170);
      a.fish = { dir, speed, from: Math.max(a.tStrike - dist(dir) / speed, slotFree + 0.2) };
      slotFree = a.kind === 'lost' ? a.T + 2.2 : a.T + 0.1;
      attempts[p].push(a);
    }
  }
  return { attempts, sharks, jellies, uses };
}

export class Replay {
  constructor(data, onSound = () => {}, onTone = () => {}) {
    this.data = data;
    this.onSound = onSound;
    this.onTone = onTone;
    // the tune of the round, like the game's sound thread plays it: a note at a time, silent
    // while a jingle sounds (jingles: one at a time, the newest waits for the running one)
    this.tune = { note: 0, next: 0, quiet: 0, pending: 0 };
    this.lcd = new Lcd();
    this.led = 'green';
    const ambient = rng(hash(data.text) ^ 0xf15b);
    this.random = (lo, hi) => lo + Math.floor(ambient() * (hi - lo + 1));
    const env = {
      random: this.random,
      sin: (d) => Math.sin((d * Math.PI) / 180),
      cos: (d) => Math.cos((d * Math.PI) / 180),
      light: {
        green: () => (this.led = 'green'),
        orange: () => (this.led = 'orange'),
        red: () => (this.led = 'red'),
        off: () => (this.led = 'off'),
      },
    };
    const game = makeGame(makeScreen(this.lcd), env);
    this.G = game.G;
    this.F = game.F;
    this.screen = makeScreen(this.lcd);
    this.plan = plan(data);
    this.t = 0;
    this.phase = '';
    this.next = [0, 0]; // index of each player's current attempt
    this.hooked = [false, false];
    this.sharkNo = 0;
    this.jellyNo = 0;
    this.useNo = [0, 0];
    this.count = 0;
    const G = this.G;
    // the game's own random numbers (new fish): another sequence for another link
    G.rnd_x = hash(data.text) % 65536;
    // like the game's start: fish are already swimming
    for (let i = 0; i < 4; i++) {
      this.F.spawn(i);
      G.f_x[i] = 20 + 45 * i;
    }
    G.f_st[0] = G.f_st[1] = -1;
    this.F.reset_players();
    G.p_d[0] = G.p_d[1] = 30;
    G.tleft = ROUND;
    G.best = Math.max(...data.scores);
    this.enter('title');
  }

  sfx(n) {
    const m = this.tune;
    const length = (k) => 0.01 + (JINGLES[k] || []).reduce((sum, tone) => sum + tone[1], 0);
    if (this.t >= m.quiet) m.quiet = this.t + length(n);
    else m.pending = n;
    this.jingleLength = length;
    this.onSound(n, this.t);
  }

  /** The next note of the tune when its time has come (in the round, between the jingles). */
  music() {
    const m = this.tune;
    if (m.pending && this.t >= m.quiet) {
      m.quiet += this.jingleLength(m.pending);
      m.pending = 0;
    }
    if (this.phase !== 'round' || this.t < m.next || this.t < m.quiet) return;
    const freq = TUNE.notes[m.note];
    m.note = (m.note + 1) % TUNE.notes.length;
    // faster in the last 15 seconds
    const seconds = 0.3 - 0.08 * this.G.mult;
    m.next = this.t + seconds;
    if (freq > 0) this.onTone(freq, seconds * 0.8, TUNE.volume);
  }

  enter(phase) {
    const G = this.G;
    this.phase = phase;
    if (phase === 'title') this.sfx(1);
    if (phase === 'count') {
      this.F.reset_players();
      this.F.set_led(0);
    }
    if (phase === 'round') {
      this.sfx(11);
      this.tune.note = 0;
      this.tune.next = 0;
    }
    if (phase === 'timeup') {
      G.tleft = 0;
      this.F.set_led(0);
      this.sfx(12);
    }
    if (phase === 'result') {
      G.p_sc[0] = this.data.scores[0];
      G.p_sc[1] = this.data.scores[1];
      G.winner = G.p_sc[0] > G.p_sc[1] ? 1 : G.p_sc[1] > G.p_sc[0] ? 2 : 0;
      G.p_f[0] = G.p_f[1] = -1;
      for (let i = 0; i < 4; i++) if (G.f_st[i] === 1 || G.f_st[i] === 2) G.f_st[i] = -1;
      G.sh_st = 0;
      G.j_st = 0;
      G.p_cb[0] = G.p_cb[1] = 0;
      G.p_dbl[0] = G.p_dbl[1] = 0;
      G.p_net[0] = G.p_net[1] = 0;
      G.anim = 0;
      this.sfx(13);
    }
  }

  /** Time on the round's clock (negative before it starts). */
  get tau() {
    return this.t - T0;
  }

  get done() {
    return this.t >= TOTAL;
  }

  step(dt) {
    const G = this.G;
    const F = this.F;
    this.t += dt;
    const tau = this.tau;
    const want = this.t < TITLE ? 'title' : tau < 0 ? 'count' : tau < ROUND ? 'round' : tau < ROUND + TIMEUP ? 'timeup' : 'result';
    if (want !== this.phase) this.enter(want);
    if (this.phase === 'count') {
      const c = 5 - Math.min(4, Math.floor(this.t - TITLE));
      if (c !== this.count) this.sfx(10);
      this.count = c;
    }
    if (this.phase === 'timeup') return; // the picture stands still
    // clocks and bubbles (the game's world() without the fish)
    G.dt = dt;
    G.anim += dt;
    G.wag = Math.floor(G.anim * 2.5) % 2;
    G.wag2 = 1 - 2 * (Math.floor(G.anim * 5) % 2);
    G.blink = Math.floor(G.anim * 2.5) % 2;
    G.wv = (G.anim * 10) % 8;
    for (let i = 0; i < 5; i++) {
      G.b_y[i] -= (12 + 3 * i) * dt;
      if (G.b_y[i] < 38) {
        G.b_y[i] = 117;
        G.b_x[i] = 6 + this.random(0, 165);
      }
    }
    // fish nobody will catch swim by the game's own rules (slots 2 and 3)
    F.step_fish(2);
    F.step_fish(3);
    for (let p = 0; p < 2; p++) this.targetFish(p, tau);
    if (this.phase !== 'round') return;
    G.tleft = ROUND - tau;
    if (G.tleft <= 15 && G.mult === 1) {
      G.mult = 2;
      this.sfx(9);
    }
    for (let p = 0; p < 2; p++) this.player(p, tau, dt);
    this.shark(tau, dt);
    this.jelly(tau, dt);
    let led = 0;
    if (G.p_f[0] >= 0 || G.p_f[1] >= 0) led = 3;
    if (G.mult === 2) led = 1;
    if (G.sh_st > 0) led = 2;
    F.set_led(led);
    this.music();
  }

  /** The fish in player p's slot: on its way to the hook, or fleeing after it got away. */
  targetFish(p, tau) {
    const G = this.G;
    const a = this.plan.attempts[p][this.next[p]];
    if (G.f_st[p] === 3) {
      G.f_x[p] += G.f_v[p] * G.dt;
      G.f_ph[p] += 200 * G.dt;
      G.f_y[p] = G.f_y0[p] + 3 * Math.sin((G.f_ph[p] * Math.PI) / 180);
      if (G.f_x[p] < -30 || G.f_x[p] > 208) G.f_st[p] = -1;
    }
    if (!a || !a.fish || this.hooked[p] || tau < a.fish.from || tau >= ROUND) return;
    G.f_st[p] = 0;
    G.f_k[p] = a.k;
    G.f_v[p] = a.fish.dir * a.fish.speed;
    G.f_x[p] = HOOK_X[p] - a.fish.dir * a.fish.speed * (a.tStrike - tau);
    G.f_y0[p] = 40 + a.D;
    G.f_y[p] = G.f_y0[p] + 3 * Math.sin((200 * (tau - a.tStrike) * Math.PI) / 180);
  }

  player(p, tau, dt) {
    const G = this.G;
    G.p_stun[p] = Math.max(G.p_stun[p] - dt, 0);
    G.p_ring[p] = Math.max(G.p_ring[p] - dt, 0);
    G.p_pop[p] = Math.max(G.p_pop[p] - dt, 0);
    G.p_dbl[p] = Math.max(G.p_dbl[p] - dt, 0);
    G.p_net[p] = Math.max(G.p_net[p] - dt, 0);
    // the item is used when the link says so
    const use = this.plan.uses[p][this.useNo[p]];
    if (use && tau >= (use.at ?? use.t)) {
      this.useNo[p] += 1;
      G.p_it[p] = 0;
      if (use.kind === TANGLE) {
        G.p_stun[1 - p] = 4;
        G.p_popv[1 - p] = -4;
        G.p_pop[1 - p] = 1.6;
        this.sfx(6);
      } else if (use.kind === DOUBLE) {
        G.p_dbl[p] = 8;
        G.p_popv[p] = -5;
        G.p_pop[p] = 1.2;
        this.sfx(5);
      } else {
        // the net is thrown (what it caught is not in the link)
        G.p_net[p] = 0.5;
        this.sfx(5);
      }
    }
    const a = this.plan.attempts[p][this.next[p]];
    if (!a) return;
    let d = G.p_d[p];
    if (a.kind === 'sting') {
      // the hook waits at its depth; the jellyfish drifts into the line
      const lead = Math.abs(a.D - d) / DOWN_SPEED + 0.6;
      if (tau >= a.T - lead) d += Math.max(-DOWN_SPEED * dt, Math.min(DOWN_SPEED * dt, a.D - d));
      if (tau >= a.T) {
        G.p_stun[p] = 2;
        G.p_cb[p] = 0;
        G.p_popv[p] = -3;
        G.p_pop[p] = 1.2;
        this.next[p] += 1;
        this.sfx(6);
      }
    } else if (!this.hooked[p]) {
      // lower (or raise) the hook to where the fish will be
      const lead = Math.abs(a.D - d) / DOWN_SPEED + 0.35;
      if (tau >= a.tStrike - lead) {
        const speed = Math.max(DOWN_SPEED, Math.abs(a.D - d) / Math.max(a.tStrike - 0.12 - tau, dt));
        d += Math.max(-speed * dt, Math.min(speed * dt, a.D - d));
      }
      if (tau >= a.tStrike) {
        d = a.D;
        this.hooked[p] = true;
        G.p_ring[p] = 0.2;
        G.f_st[p] = p + 1;
        G.f_k[p] = a.k;
        G.p_f[p] = p;
        this.sfx(2);
      }
    } else if (a.kind === 'catch') {
      d = a.D * Math.max(0, (a.T - tau) / Math.max(a.T - a.tStrike, 0.05));
      if (tau >= a.T) {
        d = 0;
        G.p_sc[p] = Math.max(G.p_sc[p] + a.points, 0);
        G.p_pop[p] = 1.2;
        G.f_st[p] = -1;
        this.release(p);
        if (a.k === 4) {
          // the boot
          G.p_cb[p] = 0;
          G.p_popv[p] = -2;
          this.sfx(6);
        } else {
          G.p_cb[p] += 1;
          G.p_popv[p] = a.points;
          if (a.k <= 3) G.p_n[p] += 1;
          if (a.k === 5) G.p_it[p] = a.item;
          this.sfx(a.k === 2 || a.k === 3 || a.k === 5 ? 5 : 4);
        }
      }
    } else if (a.kind === 'lost') {
      d = Math.min(80, a.D + 28 * (tau - a.tStrike));
      if (tau >= a.T) {
        G.f_st[p] = 3;
        G.f_y0[p] = G.f_y[p];
        G.f_v[p] = -90 + 180 * p;
        G.p_stun[p] = 0.8;
        G.p_cb[p] = 0;
        G.p_popv[p] = 0;
        G.p_pop[p] = 1.2;
        this.release(p);
        this.sfx(6);
      }
    } else if (tau >= a.T + 1.2) {
      this.eaten(p); // the shark should have been here by now
    }
    G.p_d[p] = d;
    if (this.hooked[p]) {
      G.f_x[p] = HOOK_X[p];
      G.f_y[p] = 36 + d + 4;
    }
  }

  release(p) {
    this.G.p_f[p] = -1;
    this.hooked[p] = false;
    this.next[p] += 1;
  }

  eaten(p) {
    const G = this.G;
    G.p_stun[p] = 1.5;
    G.p_cb[p] = 0;
    G.p_popv[p] = -1;
    G.p_pop[p] = 1.2;
    G.f_st[p] = -1;
    this.release(p);
    this.sfx(8);
  }

  shark(tau, dt) {
    const G = this.G;
    const s = this.plan.sharks[this.sharkNo];
    if (G.sh_st === 0) {
      if (s && tau >= s.t - 1.5) {
        G.sh_st = 1;
        G.sh_d = s.dir;
        G.sh_x = 89 - 125 * s.dir;
        G.sh_y = s.y;
        this.sfx(7);
      }
      return;
    }
    if (G.sh_st === 1) {
      if (tau >= s.t) G.sh_st = 2;
      return;
    }
    G.sh_x += 75 * G.sh_d * dt;
    const mouth = G.sh_x + 16 * G.sh_d;
    for (let i = 0; i < 4; i++) {
      if (G.f_st[i] < 0 || Math.abs(G.f_x[i] - mouth) >= 12 || Math.abs(G.f_y[i] - G.sh_y) >= 11) continue;
      if (i < 2) {
        // a player's fish: only eaten when the link says so
        const a = this.plan.attempts[i][this.next[i]];
        if (this.hooked[i] && a && a.kind === 'gulp') this.eaten(i);
      } else {
        G.f_st[i] = -1;
        G.f_w[i] = 1 + this.random(0, 15) / 10;
        this.sfx(8);
      }
    }
    if (G.sh_x < -40 || G.sh_x > 218) {
      G.sh_st = 0;
      this.sharkNo += 1;
    }
  }

  /** The jellyfish drifts across when the link says that it stung somebody. */
  jelly(tau, dt) {
    const G = this.G;
    const j = this.plan.jellies[this.jellyNo];
    if (G.j_st === 0) {
      if (j && tau >= j.t) {
        G.j_st = 1;
        G.j_d = j.dir;
        G.j_y0 = j.y;
        // (late when the one before was still on its way: it starts where it should be by now)
        G.j_x = 89 - 100 * j.dir + JELLY_SPEED * j.dir * (tau - j.t);
      }
      return;
    }
    G.j_x += JELLY_SPEED * G.j_d * dt;
    const w = (((G.anim * 60) % 360) / 180) - 1;
    G.j_y = G.j_y0 - 24 * w * (1 - Math.abs(w));
    if (G.j_x < -12 || G.j_x > 190) {
      G.j_st = 0;
      this.jellyNo += 1;
    }
  }

  /** Draws the current picture into this.lcd. */
  draw() {
    const { G, F, screen } = this;
    if (this.phase === 'title') {
      F.draw_world();
      F.boat();
      F.rig(0);
      F.rig(1);
      F.panel(9, 38, 160, 54);
      screen.text('釣魚對決', 41, 41, { font: 2 });
      screen.text('- DX -', 65, 67, { font: 1 });
      if (G.blink > 0) screen.text('回放', 77, 78);
      screen.rect(0, 0, 178, 10, { fill: true });
      screen.text('P1', 0, 1, { font: 1, invert: true });
      screen.text('P2', 160, 1, { font: 1, invert: true });
    } else if (this.phase === 'count') {
      F.draw_game();
      F.panel(73, 54, 32, 28);
      screen.text(this.count, 81, 60, { font: 2 });
    } else if (this.phase === 'round') {
      F.draw_game();
      if (G.tleft > ROUND - 0.8) {
        F.panel(47, 52, 84, 30);
        screen.text('開始！', 53, 55, { font: 2 });
      }
    } else if (this.phase === 'timeup') {
      F.draw_game();
      F.panel(35, 52, 108, 30);
      screen.text('時間到！', 41, 55, { font: 2 });
    } else {
      F.draw_world();
      F.boat();
      F.panel(15, 34, 148, 84);
      if (G.winner === 0) screen.text('平手！', 53, 37, { font: 2 });
      else screen.text(`P${G.winner} 獲勝！`, 29, 37, { font: 2 });
      if (G.winner > 0) F.trophy(34, 58 + 14 * (G.winner - 1) - G.wag, 1);
      screen.text('P1', 56, 62, { font: 1 });
      screen.text(G.p_sc[0], 80, 62, { font: 1 });
      screen.text('P2', 56, 76, { font: 1 });
      screen.text(G.p_sc[1], 80, 76, { font: 1 });
      F.fish_s(118, 66, 1, G.wag);
      screen.text('x' + G.p_n[0], 128, 62);
      F.fish_s(118, 80, 1, G.wag);
      screen.text('x' + G.p_n[1], 128, 76);
      screen.text('最高 ' + G.best, 24, 91);
      if (G.blink > 0) screen.text('回放結束', 65, 104);
    }
  }
}
