# ADR-0176: shell `case` and pattern matching

- Status: Implemented
- Date: 2027-01-01
- Related: ADR-0160, ADR-0170, ADR-0172, ADR-0173

## Context

The shell had command lists, pipelines, `if`/`elif`, loops, functions and
positional parameters but no `case` control structure. It also had no glob
matching and did not protect `*`, `?` or `[` when they appeared inside quotes,
so a future case pattern matcher could not distinguish literal quoted
metacharacters from wildcards.

## Decision

- Extend the raw command splitter to recognize `;;` as a distinct branch
  terminator (`:` operator) instead of two semicolon separators; ordinary `;`
  and newline handling is unchanged.
- Recognize `case`/`esac` in control block-depth tracking, in the control-kind
  classifier, and as a top-level skip/dispatch control construct.
- Parse `case WORD in` (same-line first pattern/command is allowed):
  - expand/decode WORD once;
  - parse branch patterns before the first unquoted `)`, with `|` alternatives;
  - allow a branch command after `)` and additional command segments in the
    branch body;
  - require `;;` between branches, while allowing the final branch to end at
    `esac`.
- Match patterns with `*`, `?`, and bracket classes (ranges and `!`/`^`
  negation). Quoted/escaped metacharacters are protected with `SHELL_ESCAPE` and
  matched literally; these glob metacharacters are now included in quote
  protection.
- Track nested `if`/`while`/`for`/`until`/`case` while locating branch ends and
  the matching `esac`; nested cases work. Execute the selected branch's
  command rest and body through the normal range executor, preserving
  break/continue/return/exit status propagation.
- Tests cover exact/wildcard/bracket/alternation/default patterns, quoted
  literal metacharacters, quoted case words with spaces, variable patterns,
  branch status, no-match status, empty branches, final branch without `;;`,
  same-line and multi-line cases, `case` inside `if`, branch bodies containing
  `if`, and nested cases.

## Evidence

The full shell smoke passed with all case markers. CI passed with **301.32 s,
159 smoke OK, 0 warnings and 107 host tests**; shell runtime and image metrics
are recorded in `docs/status.md` and `docs/metrics.md`.

## Limits

- A compound command (e.g. `if`/`case`/`for`) immediately after `)` on the same
  line as its pattern is not supported; put the compound command in the
  following command segment/line. Pattern lines and simple same-line commands
  are supported.
- Only `;;` is supported; `;&` and `;;&` are not. Every non-final branch
  requires `;;`.
- Pattern classes support byte ranges and `!`/`^` negation but no POSIX
  character classes (`[[:alpha:]]`), collating symbols, or quoted members inside
  a class.
- Case patterns do not perform pathname expansion, there is no command
  substitution, and the shell still has no general globbing in command words.
- Control scanning operates at command-segment boundaries, so a control keyword
  hidden inside a same-line command rest is not tracked for nesting.
