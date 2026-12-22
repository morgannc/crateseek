# Phase 5: quality score, BPM, key
## Score (0 to 100, pure function in core, weights in one place)
- Format and bitrate, 50: lossless 50; 320 kbps 42; V0 or 256+ 36; 192+ 24; lower 10; unknown 15.
- Consistency, 15: size*8/duration matches advertised bitrate within 10% (lossless: plausible range).
  Missing data: 7. Inconsistent: 0 and a warning.
- Availability, 35: free slot 15; queue length up to 10; upload speed up to 10.
The score is a heuristic: it does not prove a file is genuine lossless. Say so in the tooltip,
which lists each component. Sort and filter by score.
## BPM and key
Order: file tags, provider (BPM), local analysis. Analysis only on complete local files,
background queue, cancellable, low priority, cached by file hash.
Store value, source, confidence. Show key in musical and Camelot notation. Allow manual correction.
Evaluate maintained GPL compatible libraries before writing DSP (ADR).
Acceptance: table tests for the score; BPM within 1 on click tracks from 70 to 180 (log half/double
handling); key correct on generated chord sets; report real accuracy limits in docs.
