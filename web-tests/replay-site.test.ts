// The replay web page (site/replay): a link from the game's QR code becomes a film in which
// everything the link says happens, at the time it says. The page code is plain JavaScript
// modules without a build step; the link below is the round the bots play in
// crates/checks/tests/fish_duel_dx.rs.
import { describe, expect, it } from 'vitest';
import * as page from '../site/replay/director.js';

// the page is plain JavaScript (no types)
// eslint-disable-next-line @typescript-eslint/no-explicit-any
const { decode, pointsOfAll, Replay, ROUND, TOTAL } = page as any;

const B36 = '0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ';
const pair = (v: number) => B36[Math.floor(v / 36)] + B36[v % 36];
/** A link as the game writes it: scores, format (13, 15, 17 = 60, 90, 30 s), events [step, kind, player]. */
function link(scores: number[], format: number, events: number[][]) {
  const pairs = [scores[0], scores[1], 45 * format + events.length, ...events.map(([step, kind, p]) => (step * 13 + kind) * 2 + p)];
  while (pairs.length < 47) pairs.push(0);
  return pairs.map(pair).join('');
}

const LINK = '0E1AGW1E1F283M8E8BALBYD1EHFSFQKKKBNXOOPBQRRUS9SZTMY0000000000000000000000000000000000000000000';

interface Shown {
  t: number;
  kind: string;
  p?: number;
  pts?: number;
}

function film(link: string) {
  const data = decode(link);
  const sounds: number[] = [];
  const tune: number[][] = [];
  const r = new Replay(data, (n: number) => sounds.push(n), (f: number, sec: number, v: number) => tune.push([r.t, f, sec, v]));
  const shown: Shown[] = [];
  let pop = [0, 0];
  let shark = 0;
  let net = [0, 0];
  let dark = 0;
  while (!r.done) {
    r.step(1 / 30);
    r.draw();
    const G = r.G;
    if (r.phase === 'round') {
      for (let p = 0; p < 2; p++) {
        if (G.p_pop[p] > pop[p]) shown.push({ t: r.tau, p, kind: G.p_popv[p] > 0 ? 'catch' : ['lost', 'gulp', 'boot', 'sting', 'tangle', 'double'][-G.p_popv[p]], pts: G.p_popv[p] });
        if (G.p_net[p] > net[p]) shown.push({ t: r.tau, p, kind: 'net' });
      }
      if (G.sh_st === 2 && shark !== 2) shown.push({ t: r.tau, kind: 'shark' });
      pop = [...G.p_pop];
      net = [...G.p_net];
      shark = G.sh_st;
      // every picture has the score bar and the sea bed
      if (!r.lcd.get(60, 0) || !r.lcd.get(5, 126)) dark++;
    }
  }
  return { data, r, shown, sounds, dark, tune };
}

describe('Fish Duel DX replay page', () => {
  it('plays the tune of the round between the jingles', () => {
    const { tune, r } = film(LINK);
    const T0 = r.t - r.tau;
    // only in the round, the game's first notes, at the game's volume
    expect(tune.every(([t]) => t - T0 > 0 && t - T0 < 60.1)).toBe(true);
    expect(tune.slice(0, 7).map((n) => n[1])).toEqual([392, 494, 587, 494, 659, 587, 494]);
    expect(tune.every((n) => n[3] === 25)).toBe(true);
    // it starts after the start jingle (0.35 s), a note every 0.22 s, every 0.14 s at the end
    expect(tune[0][0] - T0).toBeGreaterThan(0.3);
    expect(tune[0][0] - T0).toBeLessThan(0.5);
    const early = tune.filter(([t]) => t - T0 < 44);
    const late = tune.filter(([t]) => t - T0 > 46);
    expect(early.length).toBeGreaterThan(120);
    expect(late.length / 14).toBeGreaterThan(early.length / 44);
    expect(Math.min(...late.map((n) => n[2]))).toBeCloseTo(0.112, 3);
  });

  it('reads the length of the round from the link (a game setting: 60, 90 or 30 s)', () => {
    // third pair: 45 * format + events; format 17 = 30 s
    const n = decode(LINK).events.length;
    const short = LINK.slice(0, 4) + pair(45 * 17 + n) + LINK.slice(6);
    const d = decode(short);
    expect(d.round).toBe(30);
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    expect((page as any).TOTAL).toBeCloseTo(TOTAL - 30, 5);
    expect(d.events.every((e: { t: number }) => e.t < 30)).toBe(true);
    const f = film(short);
    expect(f.r.t).toBeGreaterThanOrEqual(TOTAL - 30);
    expect(f.r.t).toBeLessThan(TOTAL - 25);
    expect(decode(LINK.slice(0, 4) + pair(45 * 15 + n) + LINK.slice(6)).round).toBe(90);
    expect(decode(LINK.slice(0, 4) + pair(45 * 14 + n) + LINK.slice(6)).error).toBeDefined();
    // links of older versions of the game are refused
    expect(decode(LINK.slice(0, 4) + pair(45 * 7 + n) + LINK.slice(6)).error).toBe('format');
    expect(decode(LINK).round).toBe(60);
  }, 60000);

  it('reads the link', () => {
    const d = decode('#' + LINK);
    expect(d.scores).toEqual([14, 46]);
    expect(d.events.length).toBe(23);
    expect(d.events.every((e: { t: number }) => e.t >= 0 && e.t < ROUND)).toBe(true);
    expect(decode('').error).toBeDefined();
    expect(decode(LINK.slice(2)).error).toBeDefined();
    expect(decode(LINK.slice(0, 4) + '00' + LINK.slice(6)).error).toBe('format');
  });

  /** Every event of the link is on the film, near its time; nothing else is. */
  function matches(l: string, tolerance: number) {
    const { data, r, shown, sounds, dark } = film(l);
    const names = ['catch', 'catch', 'catch', 'catch', 'lost', 'gulp', 'shark', 'boot', 'sting', 'tangle', 'double', 'catch', 'net'];
    const points = pointsOfAll(data.events);
    const left = [...shown];
    let worst = 0;
    const take = (kind: string, p: number, t: number, pts: number | null, what: string) => {
      const cands = left.filter((s: Shown) => s.kind === kind && (kind === 'shark' || s.p === p) && (pts === null || s.pts === pts));
      expect(cands.length, `${what} at ${t.toFixed(1)} s`).toBeGreaterThan(0);
      const best = cands.reduce((a, b) => (Math.abs(a.t - t) <= Math.abs(b.t - t) ? a : b));
      worst = Math.max(worst, Math.abs(best.t - t));
      left.splice(left.indexOf(best), 1);
    };
    data.events.forEach((e: { kind: number; p: number; t: number }, i: number) => {
      const kind = names[e.kind];
      // a tangled line is shown at the other player
      take(kind, e.kind === 9 ? 1 - e.p : e.p, e.t, kind === 'catch' ? points[i] : null, `${kind} (event kind ${e.kind}) of P${e.p + 1}`);
    });
    expect(left).toEqual([]);
    expect(worst).toBeLessThan(tolerance);
    expect([...r.G.p_sc]).toEqual(data.scores);
    expect(r.G.p_n[0] + r.G.p_n[1]).toBe(data.events.filter((e: { kind: number }) => e.kind <= 3).length);
    expect(dark).toBe(0);
    return { data, r, shown, sounds };
  }

  it('shows every event of the link at its time and ends with the same scores', () => {
    // one time step of the link is 1.2 s
    const { r, sounds } = matches(LINK, 1.3);
    expect(r.t).toBeGreaterThanOrEqual(TOTAL);
    // jingles: start, strikes, catches, shark, double points, time up, result
    for (const n of [1, 2, 4, 7, 9, 11, 12, 13]) expect(sounds).toContain(n);
  }, 60000);

  it('knows the streak, the boot, the chest, the items and the jellyfish', () => {
    // [step of 1.2 s, kind, player]
    const events = [
      [2, 12, 1], // P2 throws the net (what it caught is not in the link)
      [3, 0, 0], // P1 small fish: 1
      [5, 1, 0], // striped: 2 + 1
      [8, 0, 0], // small: 1 + 2
      [9, 8, 1], // P2 stung
      [11, 7, 0], // P1 boot: -3, streak gone
      [14, 0, 0], // small: 1
      [17, 11, 0], // chest: 2 + 1, an item
      [18, 10, 0], // P1 uses it: double points for 8 s
      [20, 2, 0], // big fish within those 8 s: (5 + 2) * 2
      [23, 1, 1], // P2 striped: 2
      [26, 11, 1], // P2 chest: 2 + 1
      [28, 9, 1], // P2 uses it: P1's line is tangled
      [31, 8, 0], // P1 stung ...
      [34, 8, 1], // ... and 3.7 s later P2, by the same jellyfish
      [40, 3, 1], // P2 golden in the last 15 s: 8 * 2 (the streak went with the sting)
    ];
    expect(pointsOfAll(decode(link([0, 0], 13, events)).events)).toEqual([null, 1, 3, 3, null, -3, 1, 3, null, 14, 2, 3, null, null, null, 16]);
    const l = link([22, 21], 13, events);
    const { r, shown } = matches(l, 1.7);
    expect(shown.map((s: Shown) => s.kind)).toEqual(expect.arrayContaining(['boot', 'sting', 'tangle', 'double', 'net']));
    // the item next to the rod: the net at first, gone when thrown, the chest's until it is used
    const f = new Replay(decode(l), () => {});
    const items: number[][] = [];
    while (!f.done) {
      f.step(1 / 30);
      if (f.phase === 'round' && String(items[items.length - 1]) !== String([...f.G.p_it])) items.push([...f.G.p_it]);
    }
    expect(items).toEqual([[1, 1], [1, 0], [3, 0], [0, 0], [0, 2], [0, 0]]);
    // one jellyfish for the two stings that fit together
    expect(r.plan.jellies.length).toBe(2);
    expect(r.plan.jellies[1].stings.length).toBe(2);
  }, 60000);

  it('plays the same film for the same link, and an empty round too', () => {
    const a = film(LINK);
    const b = film(LINK);
    expect(a.shown).toEqual(b.shown);
    expect([...a.r.lcd.bytes]).toEqual([...b.r.lcd.bytes]);
    const empty = film(link([0, 0], 13, []));
    expect(empty.shown).toEqual([]);
    expect([...empty.r.G.p_sc]).toEqual([0, 0]);
    // three whole rounds: slow when the machine is busy
  }, 60000);
});
