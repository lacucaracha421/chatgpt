(function (global) {
  'use strict';

  const MASTER_GAIN = 0.5;
  const MAX_CRINKLES = 5;

  let ctx = null;
  let masterGain = null;
  let compressor = null;
  let dryBus = null;
  let reverbSend = null;

  let whiteBuf = null;
  let pinkBuf = null;
  let crackleBuf = null;

  let tearChain = null;
  let slideChain = null;
  let peekChain = null;

  let isMuted = false;
  let activeCrinkles = 0;
  let lastCrinkleTime = 0;

  function clamp(v, lo, hi) {
    const n = Number(v);
    if (!Number.isFinite(n)) return lo;
    return n < lo ? lo : n > hi ? hi : n;
  }

  function rand(lo, hi) {
    return lo + Math.random() * (hi - lo);
  }

  function disconnectAll(nodes) {
    for (let i = 0; i < nodes.length; i++) {
      try {
        nodes[i].disconnect();
      } catch (_) {}
    }
  }

  function createNoiseBuffers(audioCtx) {
    const sr = audioCtx.sampleRate;

    // 2s stereo white noise
    const wLen = Math.floor(sr * 2.0);
    whiteBuf = audioCtx.createBuffer(2, wLen, sr);
    for (let ch = 0; ch < 2; ch++) {
      const data = whiteBuf.getChannelData(ch);
      for (let i = 0; i < wLen; i++) {
        data[i] = Math.random() * 2 - 1;
      }
    }

    // 2s stereo pink noise (Paul Kellet filter)
    const pLen = Math.floor(sr * 2.0);
    pinkBuf = audioCtx.createBuffer(2, pLen, sr);
    for (let ch = 0; ch < 2; ch++) {
      const data = pinkBuf.getChannelData(ch);
      let b0 = 0, b1 = 0, b2 = 0, b3 = 0, b4 = 0, b5 = 0, b6 = 0;
      for (let i = 0; i < pLen; i++) {
        const w = Math.random() * 2 - 1;
        b0 = 0.99886 * b0 + w * 0.0555179;
        b1 = 0.99332 * b1 + w * 0.0750759;
        b2 = 0.96900 * b2 + w * 0.1538520;
        b3 = 0.86650 * b3 + w * 0.3104856;
        b4 = 0.55000 * b4 + w * 0.5329522;
        b5 = -0.7616 * b5 - w * 0.0168980;
        data[i] = (b0 + b1 + b2 + b3 + b4 + b5 + b6 + w * 0.5362) * 0.11;
        b6 = w * 0.115926;
      }
    }

    // 1.5s mono crisp foil/serrated crackle texture
    const cLen = Math.floor(sr * 1.5);
    crackleBuf = audioCtx.createBuffer(1, cLen, sr);
    const cData = crackleBuf.getChannelData(0);
    let burst = 0;
    for (let i = 0; i < cLen; i++) {
      if (burst > 0) {
        cData[i] = (Math.random() * 2 - 1) * (burst / 14);
        burst--;
      } else if (Math.random() < 0.018) {
        burst = 4 + Math.floor(Math.random() * 12);
        cData[i] = (Math.random() * 2 - 1);
      } else {
        const s = Math.random() * 2 - 1;
        cData[i] = s * s * s * 0.35;
      }
    }
  }

  function createRoomImpulse(audioCtx) {
    const sr = audioCtx.sampleRate;
    const dur = 0.42;
    const len = Math.floor(sr * dur);
    const ir = audioCtx.createBuffer(2, len, sr);
    const early = [
      [0.009, 0.32, 0.22],
      [0.016, 0.18, 0.28],
      [0.024, 0.22, 0.16],
      [0.033, 0.14, 0.19]
    ];

    for (let ch = 0; ch < 2; ch++) {
      const data = ir.getChannelData(ch);
      let lp = 0;
      for (let i = 0; i < len; i++) {
        const t = i / len;
        const env = Math.pow(1 - t, 3.4);
        const w = Math.random() * 2 - 1;
        lp = lp * 0.62 + w * 0.38;
        data[i] = lp * env * 0.35;
      }
      for (let e = 0; e < early.length; e++) {
        const idx = Math.floor(early[e][0] * sr);
        if (idx < len) {
          data[idx] += early[e][ch + 1] * (Math.random() > 0.5 ? 1 : -1);
        }
      }
    }
    return ir;
  }

  function makePanner(pan) {
    if (typeof ctx.createStereoPanner === 'function') {
      const p = ctx.createStereoPanner();
      p.pan.value = clamp(pan, -1, 1);
      return p;
    }
    return null;
  }

  function routeOut(node, wet, pan) {
    const extra = [];
    let tail = node;
    if (pan) {
      const p = makePanner(pan);
      if (p) {
        tail.connect(p);
        tail = p;
        extra.push(p);
      }
    }
    tail.connect(dryBus);
    if (wet > 0) {
      const wGain = ctx.createGain();
      wGain.gain.value = wet;
      tail.connect(wGain);
      wGain.connect(reverbSend);
      extra.push(wGain);
    }
    return extra;
  }

  function initContinuousChains() {
    // Persistent tear chain: serrated crackle + high sheen + seam body
    const tearOut = ctx.createGain();
    tearOut.gain.value = 0;
    const tearWet = ctx.createGain();
    tearWet.gain.value = 0.14;
    tearOut.connect(dryBus);
    tearOut.connect(tearWet);
    tearWet.connect(reverbSend);

    const tSrc1 = ctx.createBufferSource();
    tSrc1.buffer = crackleBuf;
    tSrc1.loop = true;
    const tBp1 = ctx.createBiquadFilter();
    tBp1.type = 'bandpass';
    tBp1.frequency.value = 2400;
    tBp1.Q.value = 1.8;
    const tG1 = ctx.createGain();
    tG1.gain.value = 0.65;
    tSrc1.connect(tBp1);
    tBp1.connect(tG1);
    tG1.connect(tearOut);

    const tSrc2 = ctx.createBufferSource();
    tSrc2.buffer = whiteBuf;
    tSrc2.loop = true;
    const tBp2 = ctx.createBiquadFilter();
    tBp2.type = 'bandpass';
    tBp2.frequency.value = 5200;
    tBp2.Q.value = 2.4;
    const tG2 = ctx.createGain();
    tG2.gain.value = 0.32;
    tSrc2.connect(tBp2);
    tBp2.connect(tG2);
    tG2.connect(tearOut);

    const tSrc3 = ctx.createBufferSource();
    tSrc3.buffer = pinkBuf;
    tSrc3.loop = true;
    const tBp3 = ctx.createBiquadFilter();
    tBp3.type = 'bandpass';
    tBp3.frequency.value = 900;
    tBp3.Q.value = 1.3;
    const tG3 = ctx.createGain();
    tG3.gain.value = 0.45;
    tSrc3.connect(tBp3);
    tBp3.connect(tG3);
    tG3.connect(tearOut);

    tSrc1.start();
    tSrc2.start();
    tSrc3.start();
    tearChain = { out: tearOut, bp1: tBp1, bp2: tBp2, bp3: tBp3 };

    // Persistent slide chain: soft paper friction + smooth cardstock hiss
    const slideOut = ctx.createGain();
    slideOut.gain.value = 0;
    const slideWet = ctx.createGain();
    slideWet.gain.value = 0.12;
    slideOut.connect(dryBus);
    slideOut.connect(slideWet);
    slideWet.connect(reverbSend);

    const sSrc1 = ctx.createBufferSource();
    sSrc1.buffer = pinkBuf;
    sSrc1.loop = true;
    const sBp1 = ctx.createBiquadFilter();
    sBp1.type = 'bandpass';
    sBp1.frequency.value = 1500;
    sBp1.Q.value = 1.1;
    const sG1 = ctx.createGain();
    sG1.gain.value = 0.68;
    sSrc1.connect(sBp1);
    sBp1.connect(sG1);
    sG1.connect(slideOut);

    const sSrc2 = ctx.createBufferSource();
    sSrc2.buffer = whiteBuf;
    sSrc2.loop = true;
    const sBp2 = ctx.createBiquadFilter();
    sBp2.type = 'bandpass';
    sBp2.frequency.value = 3600;
    sBp2.Q.value = 1.4;
    const sG2 = ctx.createGain();
    sG2.gain.value = 0.24;
    sSrc2.connect(sBp2);
    sBp2.connect(sG2);
    sG2.connect(slideOut);

    sSrc1.start();
    sSrc2.start();
    slideChain = { out: slideOut, bp1: sBp1, bp2: sBp2 };

    // Persistent peek chain: airy rising shimmer + soft harmonic tension
    const peekOut = ctx.createGain();
    peekOut.gain.value = 0;
    const peekDry = ctx.createGain();
    peekDry.gain.value = 0.45;
    const peekWet = ctx.createGain();
    peekWet.gain.value = 0.65;
    peekOut.connect(peekDry);
    peekDry.connect(dryBus);
    peekOut.connect(peekWet);
    peekWet.connect(reverbSend);

    const pNoise = ctx.createBufferSource();
    pNoise.buffer = whiteBuf;
    pNoise.loop = true;
    const pBp = ctx.createBiquadFilter();
    pBp.type = 'bandpass';
    pBp.frequency.value = 1800;
    pBp.Q.value = 4.5;
    const pNGain = ctx.createGain();
    pNGain.gain.value = 0.14;
    pNoise.connect(pBp);
    pBp.connect(pNGain);
    pNGain.connect(peekOut);

    const pOsc1 = ctx.createOscillator();
    pOsc1.type = 'sine';
    pOsc1.frequency.value = 440;
    const pG1 = ctx.createGain();
    pG1.gain.value = 0.05;
    pOsc1.connect(pG1);
    pG1.connect(peekOut);

    const pOsc2 = ctx.createOscillator();
    pOsc2.type = 'triangle';
    pOsc2.frequency.value = 660;
    const pLp2 = ctx.createBiquadFilter();
    pLp2.type = 'lowpass';
    pLp2.frequency.value = 2200;
    const pG2 = ctx.createGain();
    pG2.gain.value = 0.028;
    pOsc2.connect(pLp2);
    pLp2.connect(pG2);
    pG2.connect(peekOut);

    const pLfo = ctx.createOscillator();
    pLfo.type = 'sine';
    pLfo.frequency.value = 5.4;
    const pLfoGain = ctx.createGain();
    pLfoGain.gain.value = 6;
    pLfo.connect(pLfoGain);
    pLfoGain.connect(pOsc2.frequency);

    pNoise.start();
    pOsc1.start();
    pOsc2.start();
    pLfo.start();
    peekChain = { out: peekOut, bp: pBp, osc1: pOsc1, osc2: pOsc2 };
  }

  function initContext() {
    const AC = global.AudioContext || global.webkitAudioContext;
    if (!AC) return false;

    ctx = new AC();

    compressor = ctx.createDynamicsCompressor();
    compressor.threshold.value = -14;
    compressor.knee.value = 18;
    compressor.ratio.value = 4;
    compressor.attack.value = 0.004;
    compressor.release.value = 0.12;

    masterGain = ctx.createGain();
    masterGain.gain.value = isMuted ? 0 : MASTER_GAIN;

    dryBus = ctx.createGain();
    dryBus.gain.value = 1;

    reverbSend = ctx.createGain();
    reverbSend.gain.value = 1;

    const convolver = ctx.createConvolver();
    convolver.buffer = createRoomImpulse(ctx);

    const revLp = ctx.createBiquadFilter();
    revLp.type = 'lowpass';
    revLp.frequency.value = 5200;

    const revReturn = ctx.createGain();
    revReturn.gain.value = 0.28;

    dryBus.connect(compressor);
    reverbSend.connect(convolver);
    convolver.connect(revLp);
    revLp.connect(revReturn);
    revReturn.connect(compressor);
    compressor.connect(masterGain);
    masterGain.connect(ctx.destination);

    createNoiseBuffers(ctx);
    initContinuousChains();
    return true;
  }

  function ready() {
    return ctx !== null && !isMuted;
  }

  function playNoiseBurst(opts) {
    const now = opts.start;
    const dur = opts.dur;
    const src = ctx.createBufferSource();
    src.buffer = opts.buffer;
    src.loop = true;

    const filter = ctx.createBiquadFilter();
    filter.type = opts.type || 'bandpass';
    filter.frequency.setValueAtTime(opts.freq, now);
    if (opts.freqEnd && opts.freqEnd !== opts.freq) {
      filter.frequency.exponentialRampToValueAtTime(Math.max(20, opts.freqEnd), now + dur);
    }
    if (opts.q !== undefined) filter.Q.value = opts.q;

    const env = ctx.createGain();
    const atk = Math.min(opts.attack || 0.005, dur * 0.5);
    env.gain.setValueAtTime(0.0001, now);
    env.gain.linearRampToValueAtTime(opts.gain, now + atk);
    env.gain.exponentialRampToValueAtTime(0.0001, now + dur);

    src.connect(filter);
    filter.connect(env);
    const routed = routeOut(env, opts.wet || 0, opts.pan || 0);
    const nodes = [src, filter, env].concat(routed);

    src.onended = () => disconnectAll(nodes);
    const offset = Math.random() * Math.max(0.01, opts.buffer.duration - 0.1);
    src.start(now, offset);
    src.stop(now + dur + 0.01);
  }

  function playTone(opts) {
    const now = opts.start;
    const dur = opts.dur;
    const osc = ctx.createOscillator();
    osc.type = opts.type || 'sine';
    osc.frequency.setValueAtTime(opts.freq, now);
    if (opts.freqEnd && opts.freqEnd !== opts.freq) {
      osc.frequency.exponentialRampToValueAtTime(Math.max(20, opts.freqEnd), now + (opts.glideDur || dur));
    }

    let last = osc;
    const nodes = [osc];
    if (opts.lp) {
      const lp = ctx.createBiquadFilter();
      lp.type = 'lowpass';
      lp.frequency.setValueAtTime(opts.lp, now);
      if (opts.lpEnd) {
        lp.frequency.exponentialRampToValueAtTime(Math.max(40, opts.lpEnd), now + dur);
      }
      last.connect(lp);
      last = lp;
      nodes.push(lp);
    }

    const env = ctx.createGain();
    const atk = Math.min(opts.attack || 0.005, dur * 0.45);
    env.gain.setValueAtTime(0.0001, now);
    env.gain.linearRampToValueAtTime(opts.gain, now + atk);
    env.gain.exponentialRampToValueAtTime(0.0001, now + dur);
    last.connect(env);
    nodes.push(env);

    const routed = routeOut(env, opts.wet || 0, opts.pan || 0);
    for (let i = 0; i < routed.length; i++) nodes.push(routed[i]);

    osc.onended = () => disconnectAll(nodes);
    osc.start(now);
    osc.stop(now + dur + 0.015);
  }

  function playChimeNote(freq, start, dur, gain, pan, wet) {
    playTone({ type: 'sine', freq, start, dur, attack: 0.004, gain, pan, wet });
    playTone({ type: 'sine', freq: freq * 2.0, start, dur: dur * 0.55, attack: 0.003, gain: gain * 0.28, pan, wet });
    playTone({ type: 'sine', freq: freq * 2.756, start, dur: dur * 0.3, attack: 0.002, gain: gain * 0.14, pan, wet });
  }

  function silenceContinuous(now) {
    if (tearChain) {
      tearChain.out.gain.cancelScheduledValues(now);
      tearChain.out.gain.setTargetAtTime(0, now, 0.01);
    }
    if (slideChain) {
      slideChain.out.gain.cancelScheduledValues(now);
      slideChain.out.gain.setTargetAtTime(0, now, 0.01);
    }
    if (peekChain) {
      peekChain.out.gain.cancelScheduledValues(now);
      peekChain.out.gain.setTargetAtTime(0, now, 0.015);
    }
  }

  const PackSound = {
    get muted() {
      return isMuted;
    },
    set muted(b) {
      PackSound.setMuted(b);
    },

    setMuted(b) {
      isMuted = Boolean(b);
      if (!ctx || !masterGain) return;
      const now = ctx.currentTime;
      masterGain.gain.cancelScheduledValues(now);
      masterGain.gain.setTargetAtTime(isMuted ? 0 : MASTER_GAIN, now, 0.015);
      if (isMuted) silenceContinuous(now);
    },

    resume() {
      if (!ctx) {
        if (!initContext()) return;
      }
      if (ctx.state === 'suspended' && typeof ctx.resume === 'function') {
        ctx.resume().catch(() => {});
      }
    },

    pickup() {
      if (!ready()) return;
      const now = ctx.currentTime;

      // Cardboard box rub + soft lift
      playNoiseBurst({
        buffer: pinkBuf, type: 'bandpass', freq: 520, freqEnd: 820, q: 1.4,
        start: now, dur: 0.19, attack: 0.035, gain: 0.22, wet: 0.12
      });
      playNoiseBurst({
        buffer: pinkBuf, type: 'lowpass', freq: 260,
        start: now, dur: 0.095, attack: 0.015, gain: 0.16, wet: 0.08
      });

      // Foil rustle
      playNoiseBurst({
        buffer: whiteBuf, type: 'bandpass', freq: 3400, freqEnd: 4900, q: 2.2,
        start: now + 0.045, dur: 0.205, attack: 0.055, gain: 0.13, wet: 0.14
      });

      // Sparse foil micro-crackles within the 250ms lift
      const taps = [0.065, 0.125, 0.185];
      for (let i = 0; i < taps.length; i++) {
        playNoiseBurst({
          buffer: crackleBuf, type: 'bandpass', freq: rand(4600, 7200), q: 3.0,
          start: now + taps[i], dur: 0.032, attack: 0.004, gain: rand(0.08, 0.13),
          pan: rand(-0.2, 0.2), wet: 0.1
        });
      }
    },

    crinkle(v) {
      if (!ready()) return;
      const speed = clamp(v, 0, 1);
      if (speed < 0.02 || activeCrinkles >= MAX_CRINKLES) return;

      const now = ctx.currentTime;
      const minGap = 0.095 - speed * 0.065;
      if (now - lastCrinkleTime < minGap) return;
      if (Math.random() > 0.22 + speed * 0.56) return;

      lastCrinkleTime = now;
      activeCrinkles++;

      const dur = rand(0.014, 0.036);
      const src = ctx.createBufferSource();
      src.buffer = crackleBuf;
      src.loop = true;

      const hp = ctx.createBiquadFilter();
      hp.type = 'highpass';
      hp.frequency.value = 1700 + speed * 1600;

      const bp = ctx.createBiquadFilter();
      bp.type = 'bandpass';
      bp.frequency.value = clamp(2800 + speed * 4400 + rand(-550, 950), 1800, 9500);
      bp.Q.value = rand(2.4, 5.6);

      const env = ctx.createGain();
      const peak = (0.055 + speed * 0.155) * rand(0.7, 1.15);
      env.gain.setValueAtTime(0.0001, now);
      env.gain.linearRampToValueAtTime(peak, now + 0.003);
      env.gain.exponentialRampToValueAtTime(0.0001, now + dur);

      src.connect(hp);
      hp.connect(bp);
      bp.connect(env);
      const routed = routeOut(env, 0.08, rand(-0.32, 0.32));
      const nodes = [src, hp, bp, env].concat(routed);

      src.onended = () => {
        activeCrinkles = Math.max(0, activeCrinkles - 1);
        disconnectAll(nodes);
      };
      src.start(now, Math.random() * 1.2);
      src.stop(now + dur + 0.008);
    },

    tear(v, p) {
      if (!ready() || !tearChain) return;
      const speed = clamp(v, 0, 1);
      const prog = clamp(p, 0, 1);
      const now = ctx.currentTime;

      if (speed < 0.015) {
        tearChain.out.gain.cancelScheduledValues(now);
        tearChain.out.gain.setTargetAtTime(0, now, 0.014);
        return;
      }

      tearChain.bp1.frequency.setTargetAtTime(2300 + prog * 1500 + speed * 650, now, 0.025);
      tearChain.bp2.frequency.setTargetAtTime(5000 + prog * 2600 + speed * 800, now, 0.025);
      tearChain.bp3.frequency.setTargetAtTime(850 + prog * 600 + speed * 250, now, 0.025);

      const target = Math.pow(speed, 0.85) * 0.34 * rand(0.9, 1.1);
      tearChain.out.gain.cancelScheduledValues(now);
      tearChain.out.gain.setTargetAtTime(target, now, 0.012);
      tearChain.out.gain.setTargetAtTime(0, now + 0.032, 0.014);
    },

    tearEnd() {
      if (!ready()) return;
      const now = ctx.currentTime;

      if (tearChain) {
        tearChain.out.gain.cancelScheduledValues(now);
        tearChain.out.gain.setTargetAtTime(0, now, 0.01);
      }

      // Bright foil snap-free rip
      playNoiseBurst({
        buffer: whiteBuf, type: 'bandpass', freq: 5400, freqEnd: 8200, q: 1.7,
        start: now, dur: 0.075, attack: 0.003, gain: 0.30, wet: 0.16
      });
      playNoiseBurst({
        buffer: crackleBuf, type: 'bandpass', freq: 4200, q: 2.5,
        start: now, dur: 0.04, attack: 0.002, gain: 0.24, wet: 0.12
      });

      // Low thump
      playNoiseBurst({
        buffer: pinkBuf, type: 'lowpass', freq: 230,
        start: now, dur: 0.085, attack: 0.003, gain: 0.26, wet: 0.1
      });
      playTone({
        type: 'triangle', freq: 135, freqEnd: 46, glideDur: 0.07,
        start: now, dur: 0.095, attack: 0.003, lp: 260, gain: 0.24, wet: 0.08
      });
    },

    slide(v) {
      if (!ready() || !slideChain) return;
      const speed = clamp(v, 0, 1);
      const now = ctx.currentTime;

      if (speed < 0.015) {
        slideChain.out.gain.cancelScheduledValues(now);
        slideChain.out.gain.setTargetAtTime(0, now, 0.018);
        return;
      }

      slideChain.bp1.frequency.setTargetAtTime(1300 + speed * 1400, now, 0.03);
      slideChain.bp2.frequency.setTargetAtTime(3200 + speed * 2300, now, 0.03);

      const target = Math.pow(speed, 0.9) * 0.22;
      slideChain.out.gain.cancelScheduledValues(now);
      slideChain.out.gain.setTargetAtTime(target, now, 0.018);
      slideChain.out.gain.setTargetAtTime(0, now + 0.038, 0.02);
    },

    flip() {
      if (!ready()) return;
      const now = ctx.currentTime;

      // Quick air whoosh
      playNoiseBurst({
        buffer: pinkBuf, type: 'bandpass', freq: 480, freqEnd: 1850, q: 1.3,
        start: now, dur: 0.11, attack: 0.032, gain: 0.20, wet: 0.15
      });
      // Stiff cardstock snap
      playNoiseBurst({
        buffer: whiteBuf, type: 'bandpass', freq: 2950, q: 2.6,
        start: now + 0.04, dur: 0.042, attack: 0.002, gain: 0.23, wet: 0.14
      });
      playNoiseBurst({
        buffer: pinkBuf, type: 'bandpass', freq: 920, q: 2.0,
        start: now + 0.04, dur: 0.032, attack: 0.002, gain: 0.22, wet: 0.12
      });
    },

    land(i) {
      if (!ready()) return;
      const idx = clamp(Math.round(Number(i) || 0), 0, 4);
      const now = ctx.currentTime;

      const bodyFreqs = [195, 215, 205, 228, 185];
      const brushFreqs = [780, 860, 810, 920, 740];
      const pans = [-0.22, -0.11, 0, 0.11, 0.22];

      const body = bodyFreqs[idx] * rand(0.97, 1.03);
      const brush = brushFreqs[idx] * rand(0.96, 1.04);
      const pan = pans[idx];

      // Dull cloth mat thud + card settle
      playNoiseBurst({
        buffer: pinkBuf, type: 'lowpass', freq: body * 1.4,
        start: now, dur: 0.068, attack: 0.004, gain: 0.28, pan, wet: 0.1
      });
      playNoiseBurst({
        buffer: pinkBuf, type: 'bandpass', freq: body, q: 2.2,
        start: now, dur: 0.055, attack: 0.003, gain: 0.19, pan, wet: 0.1
      });
      playNoiseBurst({
        buffer: whiteBuf, type: 'bandpass', freq: brush, q: 1.5,
        start: now, dur: 0.042, attack: 0.004, gain: 0.075, pan, wet: 0.08
      });
    },

    peek(v) {
      if (!ready() || !peekChain) return;
      const amt = clamp(v, 0, 1);
      const now = ctx.currentTime;

      if (amt < 0.01) {
        peekChain.out.gain.cancelScheduledValues(now);
        peekChain.out.gain.setTargetAtTime(0, now, 0.06);
        return;
      }

      const ratio = Math.pow(2, amt * 0.58);
      peekChain.bp.frequency.setTargetAtTime(1500 + amt * 4300, now, 0.05);
      peekChain.osc1.frequency.setTargetAtTime(440 * ratio, now, 0.05);
      peekChain.osc2.frequency.setTargetAtTime(660 * ratio * 1.004, now, 0.05);

      const target = Math.pow(amt, 1.15) * 0.24;
      peekChain.out.gain.cancelScheduledValues(now);
      peekChain.out.gain.setTargetAtTime(target, now, 0.04);
      peekChain.out.gain.setTargetAtTime(0, now + 0.065, 0.08);
    },

    reveal(rank) {
      if (!ready()) return;
      const r = clamp(Math.round(Number(rank) || 0), 0, 5);
      const now = ctx.currentTime;

      if (peekChain) {
        peekChain.out.gain.cancelScheduledValues(now);
        peekChain.out.gain.setTargetAtTime(0, now, 0.03);
      }

      if (r === 0) {
        // N: nearly nothing
        playNoiseBurst({
          buffer: pinkBuf, type: 'bandpass', freq: 1400, q: 1.4,
          start: now, dur: 0.045, attack: 0.005, gain: 0.045, wet: 0.06
        });
        return;
      }

      if (r === 1) {
        // R: small delicate tick
        playNoiseBurst({
          buffer: whiteBuf, type: 'bandpass', freq: 3200, q: 3.0,
          start: now, dur: 0.025, attack: 0.002, gain: 0.09, wet: 0.14
        });
        playTone({
          type: 'sine', freq: 1318.5, start: now, dur: 0.075,
          attack: 0.002, gain: 0.09, wet: 0.25
        });
        return;
      }

      if (r === 2) {
        // SR: short glassy chime
        playChimeNote(783.99, now, 0.45, 0.14, -0.15, 0.45);
        playChimeNote(1174.66, now + 0.038, 0.52, 0.13, 0.15, 0.48);
        return;
      }

      if (r === 3) {
        // SSR: brighter chime with tail
        const notes = [880, 1108.73, 1318.51, 1760];
        const pans = [-0.28, -0.08, 0.12, 0.3];
        for (let i = 0; i < notes.length; i++) {
          playChimeNote(notes[i], now + i * 0.045, 0.85 + i * 0.08, 0.13 - i * 0.01, pans[i], 0.58);
        }
        playNoiseBurst({
          buffer: whiteBuf, type: 'bandpass', freq: 6200, freqEnd: 8800, q: 2.2,
          start: now + 0.02, dur: 0.28, attack: 0.04, gain: 0.05, wet: 0.5
        });
        return;
      }

      if (r === 4) {
        // UR: deep impact + gold chord
        playTone({
          type: 'sine', freq: 112, freqEnd: 42, glideDur: 0.34,
          start: now, dur: 0.48, attack: 0.004, gain: 0.34, wet: 0.2
        });
        playNoiseBurst({
          buffer: pinkBuf, type: 'lowpass', freq: 340,
          start: now, dur: 0.22, attack: 0.004, gain: 0.24, wet: 0.25
        });

        // Gold Dmaj9 chord
        const chord = [146.83, 220.0, 369.99, 440.0, 554.37, 659.25];
        const pans = [-0.45, 0.45, -0.25, 0.25, -0.1, 0.1];
        for (let i = 0; i < chord.length; i++) {
          playTone({
            type: i < 2 ? 'triangle' : 'sawtooth',
            freq: chord[i], start: now + 0.015, dur: 1.65,
            attack: 0.055, lp: 2800, lpEnd: 900,
            gain: i < 2 ? 0.085 : 0.042, pan: pans[i], wet: 0.65
          });
        }
        playChimeNote(1108.73, now + 0.04, 1.05, 0.11, -0.2, 0.65);
        playChimeNote(1318.51, now + 0.095, 1.15, 0.11, 0.2, 0.65);
        return;
      }

      // LR (rank 5): inhale -> impact -> wide choir-like chord + sparkles (max 2.6s)
      const hit = now + 0.42;

      // Inhale swell (0..0.42s)
      const inSrc = ctx.createBufferSource();
      inSrc.buffer = whiteBuf;
      inSrc.loop = true;
      const inBp = ctx.createBiquadFilter();
      inBp.type = 'bandpass';
      inBp.frequency.setValueAtTime(420, now);
      inBp.frequency.exponentialRampToValueAtTime(3800, hit);
      inBp.Q.value = 1.8;
      const inEnv = ctx.createGain();
      inEnv.gain.setValueAtTime(0.0001, now);
      inEnv.gain.exponentialRampToValueAtTime(0.18, hit - 0.015);
      inEnv.gain.linearRampToValueAtTime(0.0001, hit);
      inSrc.connect(inBp);
      inBp.connect(inEnv);
      const inRouted = routeOut(inEnv, 0.35, 0);
      const inNodes = [inSrc, inBp, inEnv].concat(inRouted);
      inSrc.onended = () => disconnectAll(inNodes);
      inSrc.start(now, Math.random());
      inSrc.stop(hit + 0.01);

      playTone({
        type: 'sine', freq: 220, freqEnd: 440, glideDur: 0.41,
        start: now, dur: 0.42, attack: 0.34, gain: 0.06, wet: 0.4
      });

      // Impact at +0.42s
      playTone({
        type: 'sine', freq: 128, freqEnd: 38, glideDur: 0.42,
        start: hit, dur: 0.62, attack: 0.004, gain: 0.38, wet: 0.22
      });
      playNoiseBurst({
        buffer: pinkBuf, type: 'lowpass', freq: 440,
        start: hit, dur: 0.26, attack: 0.004, gain: 0.26, wet: 0.3
      });
      playNoiseBurst({
        buffer: whiteBuf, type: 'highpass', freq: 3600,
        start: hit, dur: 0.095, attack: 0.003, gain: 0.14, wet: 0.35
      });

      // Wide choir-like Cmaj9 chord (+0.42s..+2.48s)
      const choir = [
        [130.81, -0.6, 0.075],
        [196.00, 0.6, 0.065],
        [293.66, -0.45, 0.045],
        [329.63, 0.45, 0.045],
        [392.00, -0.25, 0.042],
        [493.88, 0.25, 0.040],
        [587.33, 0.0, 0.038]
      ];
      for (let i = 0; i < choir.length; i++) {
        const [f, pan, g] = choir[i];
        playTone({
          type: 'sawtooth', freq: f * 0.996, start: hit + 0.01, dur: 2.04,
          attack: 0.14, lp: 1750, lpEnd: 650, gain: g, pan, wet: 0.72
        });
        playTone({
          type: 'triangle', freq: f * 1.004, start: hit + 0.01, dur: 2.04,
          attack: 0.16, lp: 2200, lpEnd: 800, gain: g * 0.85, pan: -pan * 0.5, wet: 0.72
        });
      }

      // Sparkles (+0.48s..+2.50s)
      const spNotes = [1567.98, 1975.53, 2349.32, 2637.02, 3135.96, 3520.0, 3951.07, 2959.96, 2093.0];
      for (let i = 0; i < spNotes.length; i++) {
        const t = hit + 0.06 + i * 0.17 + rand(0, 0.04);
        const maxDur = Math.max(0.12, (now + 2.52) - t);
        const dur = Math.min(rand(0.22, 0.36), maxDur);
        playTone({
          type: 'sine', freq: spNotes[i], start: t, dur,
          attack: 0.004, gain: rand(0.035, 0.065), pan: rand(-0.75, 0.75), wet: 0.78
        });
      }
    },

    keep() {
      if (!ready()) return;
      const now = ctx.currentTime;

      // Two soft album-pocket slides
      playNoiseBurst({
        buffer: pinkBuf, type: 'bandpass', freq: 1500, freqEnd: 2200, q: 1.2,
        start: now, dur: 0.125, attack: 0.025, gain: 0.16, wet: 0.12
      });
      playNoiseBurst({
        buffer: whiteBuf, type: 'bandpass', freq: 3800, q: 1.6,
        start: now, dur: 0.115, attack: 0.025, gain: 0.065, wet: 0.12
      });

      playNoiseBurst({
        buffer: pinkBuf, type: 'bandpass', freq: 1900, freqEnd: 2700, q: 1.3,
        start: now + 0.13, dur: 0.12, attack: 0.022, gain: 0.14, wet: 0.12
      });
      playNoiseBurst({
        buffer: whiteBuf, type: 'bandpass', freq: 4500, q: 1.7,
        start: now + 0.13, dur: 0.11, attack: 0.022, gain: 0.055, wet: 0.12
      });

      // Soft settle click
      playNoiseBurst({
        buffer: whiteBuf, type: 'bandpass', freq: 3400, q: 3.0,
        start: now + 0.255, dur: 0.024, attack: 0.002, gain: 0.14, wet: 0.1
      });
      playNoiseBurst({
        buffer: pinkBuf, type: 'bandpass', freq: 620, q: 2.0,
        start: now + 0.255, dur: 0.03, attack: 0.002, gain: 0.14, wet: 0.08
      });
    }
  };

  global.PackSound = PackSound;
})(typeof window !== 'undefined' ? window : globalThis);
