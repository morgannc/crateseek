# ADR 002 — Local BPM and key analysis

Status: accepted (phase 5)
Date: 2026-12-22

## Context

Phase 5 adds local BPM and musical key detection for complete local audio files.
The project is GPL-3.0-or-later, the audio crate must stay `#![forbid(unsafe_code)]`,
and `deny.toml` allows only a fixed set of permissive licenses plus
GPL-3.0-or-later (not AGPL). We evaluated maintained libraries and crates for
tempo and key detection before writing DSP. Library facts below were checked
against crates.io, GitHub, and distribution metadata on 2026-12-22.

## Options evaluated

- **aubio via `aubio-rs` 0.2.0** (GPL-3.0 metadata on crates.io). aubio itself
  is GPL-3.0-or-later (latest tagged release 0.4.9, 2019-02-27; repository
  activity continues but no newer release tag). `aubio-rs` 0.2.0 dates from
  2020 and has no recent crate release; it builds the C library with FFTW via
  pkg-config or a vendored build. License-compatible, but the maintenance
  signal is weak, it adds a native C/FFTW build and FFI to every platform, and
  it targets onset/pitch/beat rather than key profiles. Rejected.
- **Essentia via `essentia` / `essentia-rs` 0.1.5**. The Rust wrapper is MIT
  (released July 2025), but the Essentia C++ core is AGPL-3.0-only (with a
  commercial license offered separately). AGPL is not allowed by `deny.toml`
  and would impose stronger terms than this GPL-3.0-or-later application.
  It also carries a large C++/FFI build (optional TensorFlow models). Rejected.
- **libKeyFinder 2.2.8** (Mixxx-maintained, GPL-3.0-or-later). Small C++11
  library using CMake and FFTW; detects key only, not tempo. No maintained Rust
  binding was found in the evaluated sources; using it would require a custom
  FFI wrapper plus a CMake/FFTW build. License-compatible, so it remains a
  fallback if real-world key accuracy becomes the bottleneck. Rejected for
  this phase.
- **`pitch-detection` 0.3.0** (MIT OR Apache-2.0, last release June 2022).
  Monophonic fundamental-frequency estimation only; not tempo detection and
  not key detection for polyphonic mixes. Rejected.
- **`rustfft` 6.4.1** (MIT OR Apache-2.0, published 2025-09-18 on crates.io,
  pure Rust, no native build). `realfft` 3.5.1 (MIT, published 2026-10-26)
  is a thin real-FFT layer over `rustfft` 6.4; it is optional and unnecessary
  for our frame sizes. `rustfft` is already used in the wider Rust audio
  ecosystem, passes `cargo deny` license checks, and keeps our crate free of
  unsafe code. Selected as the only new dependency.
- **Compact own DSP** in `crates/audio/src/analysis` using `rustfft`: selected.

## Decision

Implement BPM and key analysis locally in the `crateseek-audio` crate using
`rustfft = "6.4"` (locked to 6.4.1). Add no audio-analysis C/C++ dependency and
no FFI. Keep tag extraction (`TBPM`/`BPM`, `TKEY`/`initialkey`/`key`) in
`AudioMetadata`/`probe_audio`; local analysis is a separate API
(`analyze_samples`, `analyze_file`) that only reads a complete local file and
never writes files.

### BPM algorithm

- Build a positive-difference RMS energy onset envelope (5 ms hop, 20 ms
  window) from mono f32 samples.
- Compute normalized autocorrelation and scan 70..=180 BPM in 0.05 BPM steps
  with linear interpolation of fractional lags.
- Half/double handling: after finding the best candidate, if `2 * bpm` is
  inside 70..=180 and its autocorrelation is at least 0.5 times the candidate's,
  prefer the faster tempo. This keeps true 70 BPM tracks at 70 (half-period
  correlation is near zero) while resolving 140 and 180 BPM tracks, whose
  double-period autocorrelation is equally strong, to the faster tempo.
- Confidence is the normalized autocorrelation at the chosen lag clamped to
  0..=1; below 0.25 BPM is reported as `None`.

### Key algorithm

- 8192-point Hann-windowed FFT frames (50% hop), folding spectral magnitude in
  100..=2000 Hz into a 12-bin chroma vector using A440 equal temperament.
- Correlate chroma with rotated Krumhansl-Kessler major and minor profiles for
  all 24 keys (Pearson correlation).
- Confidence combines best correlation, margin over the runner-up, and chroma
  concentration (max bin / total); it is clamped to 0..=1. Below 0.25
  confidence or below 0.12 concentration key is reported as `None`.
- Canonical musical names use the 24 keys (`C major`, `Db major`, `F# minor`,
  ...), with Camelot mapping (C major = 8B, A minor = 8A, etc.). Helpers accept
  musical aliases (`Am`, `F#m`, `Db major`, unicode sharps/flats) and Camelot
  notation, and handle enharmonic equivalents.

### File analysis

- Decode mono f32 through Symphonia using the crate's existing codecs,
  downmixing channels and sanitizing non-finite samples.
- Analyze at most the first 90 seconds; downsample to 22050 Hz with linear
  interpolation when the source rate exceeds 44100 Hz.
- Return `AudioError::Decode` for unreadable or unsupported files without
  panicking; no temporary files are written.

## Accuracy limits and caveats

### Measured synthetic results

Tests use synthetic signals only (8 s click tracks, 4 s sine chord
progressions, deterministic white noise) at 22050 Hz:

- Click tracks at 70, 90, 100, 120, 140, 160 and 180 BPM are all detected
  within 1 BPM; observed worst error is 0.5 BPM at 180 BPM (others <= 0.35 BPM),
  with confidence 0.74..0.94. 70/140/180 are distinguished explicitly.
- Eight generated major/minor chord progressions (C, G, F#, Db major; A, E, F#,
  Eb minor) return the expected musical key and Camelot notation.
- Silence returns `None` for BPM/key with 0.0 confidence.
- Deterministic white noise returns `None` for BPM/key with measured confidence
  0.109 (BPM) and 0.091 (key).
- All tests are headless and complete well under 5 seconds.

### Real-world limits (unverified)

Real-music accuracy is **unverified**: tests use synthetic clicks and pure
sine chords, not recordings.

- **BPM, electronic/percussive material**: steady four-on-the-floor and click-like
  material is the easiest case. Strong off-beat hi-hats, syncopation, swing,
  half-time feel, and tempo changes can cause half/double errors or drift; the
  autocorrelation-only detector has no beat tracker, tempo prior curve, or
  genre model.
- **BPM, acoustic/live material**: weak or varying onsets, rubato, gradual
  tempo drift, and high noise floor reduce autocorrelation confidence; quiet
  intros or long ambient sections can lower confidence or return `None`.
- **Key, chromatic/modulating material**: Krumhansl-Schmuckler profiles are a
  Western tonal heuristic and average chroma over up to 90 s. Modulating tracks
  yield a compromise key; sparse diatonic loops, chord inversions, relative
  major/minor ambiguity, chromatic jazz/atonal passages, detuned recordings
  (away from A440), heavy harmonics, and percussion-dominated mixes reduce
  accuracy. Confidence is a heuristic score, not a calibrated probability.
- Manual correction remains part of the product flow; tag values take
  precedence over local analysis when present.
