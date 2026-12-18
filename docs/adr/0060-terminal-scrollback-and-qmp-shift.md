# ADR-0060: Terminal scrollback history and QMP Shift chords

- Status: Accepted (2026-12-18)
- Date: 2026-12-18
- Scope: Multi-screen scrollback and shifted keyboard input in the visual terminal
- Related: ADR-0055, ADR-0057

## Context

M4a.6 had one 80x30 screen with no scrollback history, and the QMP test runner
could only type lowercase/digits/unshifted punctuation. Those were accepted
M4a UI limitations. The remediation goal addressed them without expanding the
M4a UI scope to mouse, compositor, Unicode, or multiple terminals.

## Decision

1. **History retention.** The terminal keeps an eight-screen (240-line) ring of
   scrolled-off rows. Because the terminal is single-threaded and has a 4 KiB
   user stack, the ring lives in a zero-initialized BSS buffer rather than on
   the stack. Scrolling pushes the top live row into the ring before shifting.
2. **Navigation.** Evdev PageUp/PageDown (codes 104/109) move the view by one
   screen, capped at the available history. Rendering builds the view from
   history plus live rows; the cursor is hidden while viewing history. Any new
   output or non-page key snaps back to live and re-renders. Markers
   `funos-terminal: scrollback up` and `funos-terminal: scrollback down` are
   emitted when the view actually moves.
3. **QMP Shift chords.** The runner maps uppercase letters and shifted symbols
   to a QMP `send-key` chord `[shift, base-qcode]`; unshifted keys remain a
   single qcode. The terminal applies Shift to letters, digits, and supported
   punctuation. `terminal-smoke.json` now includes `echo Hello, World!` and the
   terminal transcript must contain the uppercase/punctuation output.
4. **Scrollback test.** Add `tools/scrollback-smoke.json`. It sends twenty `help`
   commands and one `echo scroll-ready`, sends QMP `pgup`, expects the scroll-up
   marker, sends QMP `pgdn`, and expects the scroll-down marker. The test runs on
   both arm64 and x86_64 in CI.

## Verification

- arm64 and x86_64 `m4a-terminal-smoke` include the Shifted `echo Hello, World!`
  command and four prompt markers.
- arm64 and x86_64 `m4a-terminal-scrollback-smoke` pass; the CI log contains
  `scrollback up` and `scrollback down` markers after a history-producing load.
- `make ci`: exit 0, 136 smoke OK results; see ADR-0058.

## Limits

- No scroll-wheel, mouse selection/copy, search, per-session history, or
  multi-terminal. History is fixed at eight screens.
- New output or typing while scrolled back snaps to live; there is no
  pin-history mode.
- Shifting covers ASCII letters, digits, and the listed punctuation. Unicode,
  dead keys, and non-ASCII layouts remain out of M4a.
