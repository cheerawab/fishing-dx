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
/** A link as the game writes it: scores, format (7, 9, 11 = 60, 90, 30 s), events [step, kind, player]. */
function link(scores: number[], format: number, events: number[][]) {
  const pairs = [scores[0], scores[1], 45 * format + events.length, ...events.map(([step, kind, p]) => (step * 12 + kind) * 2 + p)];
  while (pairs.length < 47) pairs.push(0);
  return pairs.map(pair).join('');
}

const LINK = '0Y0C9K1E233D3E6J719RAOD2E2EPFRGRHCJRKCLTM4MONSO3PFQ0RET3UPX2XFYS000000000000000000000000000000';

interface Shown {
  t: number;
  kind: string;
  p?: number;
  pts?: number;
}

function film(link: string) {
  const data = decode(link);
  const sounds: number[] = [];
  const r = new Replay(data, (n: number) => sounds.push(n));
  const shown: Shown[] = [];
  let pop = [0, 0];
  let shark = 0;
  let dark = 0;
  while (!r.done) {
    r.step(1 / 30);
    r.draw();
    const G = r.G;
    if (r.phase === 'round') {
      for (let p = 0; p < 2; p++) {
        if (G.p_pop[p] > pop[p]) shown.push({ t: r.tau, p, kind: G.p_popv[p] > 0 ? 'catch' : ['lost', 'gulp', 'boot', 'sting', 'tangle', 'double'][-G.p_popv[p]], pts: G.p_popv[p] });
      }
      if (G.sh_st === 2 && shark !== 2) shown.push({ t: r.tau, kind: 'shark' });
      pop = [...G.p_pop];
      shark = G.sh_st;
      // every picture has the score bar and the sea bed
      if (!r.lcd.get(60, 0) || !r.lcd.get(5, 126)) dark++;
    }
  }
  return { data, r, shown, sounds, dark };
}

describe('Fish Duel DX replay page', () => {
  it('reads the length of the round from the link (a game setting: 60, 90 or 30 s)', () => {
    // third pair: 45 * format + events; format 11 = 30 s
    const n = decode(LINK).events.length;
    const short = LINK.slice(0, 4) + pair(45 * 11 + n) + LINK.slice(6);
    const d = decode(short);
    expect(d.round).toBe(30);
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    expect((page as any).TOTAL).toBeCloseTo(TOTAL - 30, 5);
    expect(d.events.every((e: { t: number }) => e.t < 30)).toBe(true);
    const f = film(short);
    expect(f.r.t).toBeGreaterThanOrEqual(TOTAL - 30);
    expect(f.r.t).toBeLessThan(TOTAL - 25);
    expect(decode(LINK.slice(0, 4) + pair(45 * 9 + n) + LINK.slice(6)).round).toBe(90);
    expect(decode(LINK.slice(0, 4) + pair(45 * 8 + n) + LINK.slice(6)).error).toBeDefined();
    // links of older versions of the game are refused
    expect(decode(LINK.slice(0, 4) + pair(45 * 1 + n) + LINK.slice(6)).error).toBe('format');
    expect(decode(LINK).round).toBe(60);
  }, 60000);

  it('reads the link', () => {
    const d = decode('#' + LINK);
    expect(d.scores).toEqual([34, 12]);
    expect(d.events.length).toBe(29);
    expect(d.events.every((e: { t: number }) => e.t >= 0 && e.t < ROUND)).toBe(true);
    expect(decode('').error).toBeDefined();
    expect(decode(LINK.slice(2)).error).toBeDefined();
    expect(decode(LINK.slice(0, 4) + '00' + LINK.slice(6)).error).toBe('format');
  });

  /** Every event of the link is on the film, near its time; nothing else is. */
  function matches(l: string, tolerance: number) {
    const { data, r, shown, sounds, dark } = film(l);
    const names = ['catch', 'catch', 'catch', 'catch', 'lost', 'gulp', 'shark', 'boot', 'sting', 'catch', 'double'];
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
      take(kind, e.p, e.t, kind === 'catch' ? points[i] : null, `${kind} (event kind ${e.kind}) of P${e.p + 1}`);
      // a chest that tangles: the other player sees it
      if (e.kind === 9) take('tangle', 1 - e.p, e.t, null, `tangled line of P${2 - e.p}`);
    });
    expect(left).toEqual([]);
    expect(worst).toBeLessThan(tolerance);
    expect([...r.G.p_sc]).toEqual(data.scores);
    expect(r.G.p_n[0] + r.G.p_n[1]).toBe(data.events.filter((e: { kind: number }) => e.kind <= 3).length);
    expect(dark).toBe(0);
    return { data, r, shown, sounds };
  }

  it('shows every event of the link at its time and ends with the same scores', () => {
    // one time step of the link is 1.1 s
    const { r, sounds } = matches(LINK, 1.2);
    expect(r.t).toBeGreaterThanOrEqual(TOTAL);
    // jingles: start, strikes, catches, shark, double points, time up, result
    for (const n of [1, 2, 4, 7, 9, 11, 12, 13]) expect(sounds).toContain(n);
  }, 60000);

  it('knows the streak, the boot, the chest and the jellyfish', () => {
    // [step of 1.1 s, kind, player]
    const events = [
      [3, 0, 0], // P1 small fish: 1
      [6, 1, 0], // striped: 2 + 1
      [9, 0, 0], // small: 1 + 2
      [10, 8, 1], // P2 stung
      [13, 7, 0], // P1 boot: -3, streak gone
      [16, 0, 0], // small: 1
      [20, 10, 0], // chest, double: 2 + 1
      [23, 2, 0], // big fish within 8 s: (5 + 2) * 2
      [26, 1, 1], // P2 striped: 2
      [30, 9, 1], // P2 chest, P1 tangled: 2 + 1
      [34, 8, 0], // P1 stung ...
      [37, 8, 1], // ... and 3.3 s later P2, by the same jellyfish
      [44, 3, 1], // P2 golden in the last 15 s: 8 * 2 (the streak went with the sting)
    ];
    expect(pointsOfAll(decode(link([0, 0], 7, events)).events)).toEqual([1, 3, 3, null, -3, 1, 3, 14, 2, 3, null, null, 16]);
    const l = link([22, 21], 7, events);
    const { r, shown } = matches(l, 1.6);
    expect(shown.map((s: Shown) => s.kind)).toEqual(expect.arrayContaining(['boot', 'sting', 'tangle', 'double']));
    // one jellyfish for the two stings that fit together
    expect(r.plan.jellies.length).toBe(2);
    expect(r.plan.jellies[1].stings.length).toBe(2);
  }, 60000);

  it('plays the same film for the same link, and an empty round too', () => {
    const a = film(LINK);
    const b = film(LINK);
    expect(a.shown).toEqual(b.shown);
    expect([...a.r.lcd.bytes]).toEqual([...b.r.lcd.bytes]);
    const empty = film(link([0, 0], 7, []));
    expect(empty.shown).toEqual([]);
    expect([...empty.r.G.p_sc]).toEqual([0, 0]);
    // three whole rounds: slow when the machine is busy
  }, 60000);
});
