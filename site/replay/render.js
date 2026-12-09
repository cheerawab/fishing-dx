// A video of a replay, worked out instead of recorded: every picture goes straight into a
// video encoder (WebCodecs) and the sound is rendered off line, so a minute of game takes a few
// seconds. Needs VideoEncoder with H.264 and AudioEncoder with AAC; where a browser lacks
// them, main.js records the playing canvas as before.

import { Muxer, ArrayBufferTarget } from './vendor/mp4-muxer.mjs';

const RATE = 48000;
const VIDEO = ['avc1.42001f', 'avc1.42E01F', 'avc1.4d0028', 'avc1.640028'];

/** The encoder settings this browser can do for a picture of width x height, or null. */
export async function fastVideo(width, height, fps) {
  if (!globalThis.VideoEncoder || !globalThis.AudioEncoder || !globalThis.VideoFrame || !globalThis.AudioData) return null;
  if (!globalThis.OfflineAudioContext && !globalThis.webkitOfflineAudioContext) return null;
  try {
    const audio = { codec: 'mp4a.40.2', sampleRate: RATE, numberOfChannels: 1, bitrate: 96000 };
    if (!(await AudioEncoder.isConfigSupported(audio)).supported) return null;
    for (const codec of VIDEO) {
      const video = { codec, width, height, bitrate: 2500000, framerate: fps, avc: { format: 'avc' } };
      if ((await VideoEncoder.isConfigSupported(video)).supported) return { video, audio };
    }
  } catch {
    return null;
  }
  return null;
}

/** The tones [{ t, freq, seconds, volume }] as square waves, like the page plays them. */
export async function renderSound(tones, seconds) {
  const OAC = globalThis.OfflineAudioContext || globalThis.webkitOfflineAudioContext;
  const ac = new OAC(1, Math.ceil(seconds * RATE), RATE);
  for (const tone of tones) {
    if (!(tone.freq > 0) || !(tone.seconds > 0) || tone.t >= seconds) continue;
    const osc = ac.createOscillator();
    const gain = ac.createGain();
    osc.type = 'square';
    osc.frequency.value = tone.freq;
    gain.gain.value = 0.1 * (tone.volume / 100);
    osc.connect(gain).connect(ac.destination);
    osc.start(tone.t);
    osc.stop(tone.t + Math.max(tone.seconds - 0.004, 0.01));
  }
  return (await ac.startRendering()).getChannelData(0);
}

/**
 * Makes the MP4. `settings` from fastVideo(); `frames` pictures, `fps` a second; draw(i) puts
 * picture i on `canvas`; `samples`: the sound (Float32Array at 48 kHz), read after
 * `beforeSound()` when all pictures are drawn; progress(0..1).
 */
export async function encode(job) {
  const { settings, canvas, frames, fps, draw, progress = () => {} } = job;
  const muxer = new Muxer({
    target: new ArrayBufferTarget(),
    video: { codec: 'avc', width: settings.video.width, height: settings.video.height, frameRate: fps },
    audio: { codec: 'aac', sampleRate: RATE, numberOfChannels: 1 },
    fastStart: 'in-memory',
  });
  let failed = null;
  const fail = (e) => {
    failed = failed || e;
  };
  const video = new VideoEncoder({ output: (chunk, meta) => muxer.addVideoChunk(chunk, meta), error: fail });
  video.configure(settings.video);
  const audio = new AudioEncoder({ output: (chunk, meta) => muxer.addAudioChunk(chunk, meta), error: fail });
  audio.configure(settings.audio);

  const step = 1e6 / fps;
  for (let i = 0; i < frames && !failed; i++) {
    draw(i);
    const frame = new VideoFrame(canvas, { timestamp: Math.round(i * step), duration: Math.round(step) });
    video.encode(frame, { keyFrame: i % (fps * 2) === 0 });
    frame.close();
    // do not run ahead of the encoder, and let the page breathe
    if (video.encodeQueueSize > 8 || i % 30 === 29) {
      progress((0.9 * i) / frames);
      await new Promise((r) => setTimeout(r, 0));
      while (video.encodeQueueSize > 8 && !failed) await new Promise((r) => setTimeout(r, 5));
    }
  }
  // the pictures are through: now the sounds they brought are known
  if (job.beforeSound) await job.beforeSound();
  const samples = job.samples;
  for (let at = 0; at < samples.length && !failed; at += RATE) {
    const part = samples.subarray(at, Math.min(at + RATE, samples.length));
    const data = new AudioData({ format: 'f32-planar', sampleRate: RATE, numberOfFrames: part.length, numberOfChannels: 1, timestamp: Math.round((at / RATE) * 1e6), data: part });
    audio.encode(data);
    data.close();
  }
  if (!failed) await Promise.all([video.flush(), audio.flush()]);
  video.state !== 'closed' && video.close();
  audio.state !== 'closed' && audio.close();
  if (failed) throw failed;
  muxer.finalize();
  progress(1);
  return new Blob([muxer.target.buffer], { type: 'video/mp4' });
}
