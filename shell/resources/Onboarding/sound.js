// Locally synthesized sound effects. Scene media plays through its own element.
window.chime = (() => {
  let audio, noise, enabled = false;
  const voices = new Set();

  function setEnabled(on) {
    enabled = Boolean(on && window.AudioContext);
    if (!enabled) return stop();
    if (!audio) {
      audio = new AudioContext();
      noise = audio.createBuffer(1, audio.sampleRate * 2, audio.sampleRate);
      const samples = noise.getChannelData(0);
      for (let i = 0; i < samples.length; i++) samples[i] = Math.random() * 2 - 1;
    }
    audio.resume().catch(() => {});
  }

  function stop() {
    for (const { source, gain } of voices) {
      const now = audio.currentTime;
      if (gain.cancelAndHoldAtTime) gain.cancelAndHoldAtTime(now);
      else gain.cancelScheduledValues(now);
      gain.setTargetAtTime(0, now, .004);
      source.stop(now + .02);
    }
    voices.clear();
  }

  // Oscillators and filtered bursts share the same envelope.
  function voice(kind, offset, pitch, endPitch, volume, attack, duration, pan, hold = 0) {
    const start = audio.currentTime + offset;
    const burst = kind === 'noise';
    const source = burst ? audio.createBufferSource() : audio.createOscillator();
    const tone = burst ? audio.createBiquadFilter() : source;
    if (burst) {
      source.buffer = noise;
      tone.type = 'bandpass';
      source.connect(tone);
    } else source.type = kind;
    tone.frequency.setValueAtTime(pitch, start);
    tone.frequency.exponentialRampToValueAtTime(endPitch, start + duration);
    const level = audio.createGain();
    const gain = level.gain;
    gain.value = 0;
    gain.setValueAtTime(0, start);
    gain.linearRampToValueAtTime(volume, start + attack);
    if (hold) gain.setValueAtTime(volume, start + attack + hold);
    gain.exponentialRampToValueAtTime(.00001, start + duration);
    const position = audio.createStereoPanner();
    position.pan.value = pan;
    tone.connect(level).connect(position).connect(audio.destination);
    const entry = { source, gain };
    voices.add(entry);
    source.onended = () => voices.delete(entry);
    if (burst) source.start(start, Math.random() * (noise.duration - duration));
    else source.start(start);
    source.stop(start + duration);
  }

  // Echo the stylus contact on each step. Save the falcon's D–A–E for the finish.
  function voyagerStep(finish) {
    voice('noise', 0, 3600, 1400, .13, .001, .039, -.06);
    voice('sine', 0, 330, 208, .079, .002, .105, 0);
    if (!finish) {
      voice('sine', .007, 664, 659.25, .043, .006, .31, .06);
      voice('sine', .007, 1320, 1318, .011, .003, .13, .06);
      return;
    }
    for (const [t, hz, pan] of [[0, 293.66, -.22], [.093, 440, 0], [.23, 659.25, .22]]) {
      voice('sine', t, hz, hz, .084, .012, 1.65, pan);
      voice('sine', t, hz * 2.003, hz * 2, .029, .008, .93, pan);
      voice('sine', t + .035, hz * 1.002, hz, .027, .048, 1.75, -pan);
    }
  }

  function play(name, index = 0) {
    if (!enabled) return;
    if (name === 'next' || name === 'done') {
      voyagerStep(name === 'done');
    } else if (name === 'key') {
      const pan = (index - 3) * .11;
      const k = .9 + index * .035 + Math.random() * .04;
      // The switch bottoms out, then catches on its return.
      voice('sine', 0, 340 * k, 157 * k, .16, .002, .092, pan);
      voice('noise', 0, 1700 * k, 660 * k, .31, .001, .052, pan);
      voice('sine', .003, 944 * k, 896 * k, .043, .001, .049, pan);
      voice('noise', .077, 3000 * k, 1600 * k, .14, .001, .04, pan);
      voice('sine', .077, 601 * k, 520 * k, .04, .002, .047, pan);
    }
  }

  return { setEnabled, play, stop };
})();
