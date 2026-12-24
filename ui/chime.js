// Soft chimes, made on the spot. The audio engine exists only while one is sounding.

// [Hz, start in seconds]
const TUNES = {
  switch: [[659.26, 0]],
  end: [[523.25, 0], [783.99, 0.16]],
  done: [[523.25, 0], [659.26, 0.13], [1046.5, 0.26]]
};
const RING = 1.3;

/** Plays 'switch', 'end' or 'done'. */
export function chime(name) {
  const audio = new AudioContext(), start = audio.currentTime + 0.05;
  let last;
  for (const [pitch, delay] of TUNES[name]) {
    // A small bell: the tone, and a quiet octave above it that fades sooner.
    for (const [ratio, loudness, length] of [[1, 0.13, RING], [2.01, 0.035, RING / 2]]) {
      const tone = audio.createOscillator(), volume = audio.createGain(), at = start + delay;
      tone.frequency.value = pitch * ratio;
      volume.gain.setValueAtTime(0, at);
      volume.gain.linearRampToValueAtTime(loudness, at + 0.012);
      volume.gain.exponentialRampToValueAtTime(0.0001, at + length);
      tone.connect(volume).connect(audio.destination);
      tone.start(at);
      tone.stop(at + length);
      if (ratio === 1) last = tone;
    }
  }
  last.onended = () => audio.close();
}
