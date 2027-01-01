# ADR-0177: `tr` base utility

- Status: Implemented
- Date: 2027-01-01
- Related: ADR-0085, ADR-0131, ADR-0153, ADR-0156, ADR-0167, ADR-0173

## Context

The multicall utility image already provided `printf`, `wc`, `grep`, `sort`
and other text helpers, but no byte translation/delete/squeeze filter. Scripts
therefore could not express common pipeline operations such as uppercasing or
removing whitespace.

## Decision

- Add `u tr` reading stdin and writing stdout:
  - options `-d` (delete), `-s` (squeeze), combined forms such as `-ds`, and
    `--` to end option processing;
  - character sets with `a-z` ranges, escaped bytes (`\n`, `\r`, `\t`, `\b`,
    `\f`, `\v`, `\a`, `\\`, `\xHH`, octal `\ddd`), and repeated members;
  - translation mode maps SET1 bytes through SET2 and pads SET2 with its last
    byte when shorter;
  - squeeze mode uses SET2 in two-set/translation mode and SET1 otherwise;
  - `-ds SET1 SET2` deletes SET1 and squeezes SET2; `-d` with two sets and no
    `-s` is rejected;
  - 256-byte input/output streaming buffers and byte values through the full
    0..255 range.
- Tests exercise translation, ranges, deletion, squeeze, escapes, `--`, and
  pipelines in the POSIX shell smoke.

## Evidence

The full shell smoke passed with all `tr` markers. CI passed with **314.75 s,
159 smoke OK, 0 warnings and 107 host tests**; image metrics are recorded in
`docs/status.md` and `docs/metrics.md`.

## Limits

- No `-c`/complement mode, file operands (stdin only), character/equivalence
  classes, locale/multibyte handling, or output object options.
- Sets are limited to 511 expanded bytes.
- Options must precede the set operands.
- The shell compiles `u`, so adding utilities increases the H618 initrd size;
  after ADR-0178/0179 the H618 base image has only an 880-byte margin under
  512 KiB and needs a size reduction before further growth.
