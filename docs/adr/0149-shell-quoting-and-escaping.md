# ADR-0149: shell quoting and backslash escaping

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0147, ADR-0148

## Context

ADR-0148 expanded `$NAME`/`${NAME}` before parsing. That made environment
values containing shell metacharacters act as syntax, and the shell had no way
to pass spaces or operators literally. A real shell tokenizer must distinguish
unquoted separators/operators from literal characters while preserving the
existing builtin and utility interfaces.

## Decision

The line is processed in one pass that combines quoting, escaping and
environment expansion, then the existing parser consumes the result.

- Three modes: unquoted, single-quoted and double-quoted.
  - Single quotes make every character literal; no expansion.
  - Double quotes preserve spaces/operators, allow `$NAME`/`${NAME}` and
    backslash escapes for `"`, `\` and `$`.
  - Unquoted backslash escapes the next character.
- Internal markers:
  - `SHELL_ESCAPE` (0x01) prefixes a literal character that would otherwise
    be split or parsed as `|`, `>`, `<` or a marker byte.
  - `SHELL_EMPTY` (0x02) represents an empty quoted word (`""`/`''`).
- Parser helpers skip marker pairs when finding `|`, redirection operators,
  commands and argument separators. `append_argument` decodes markers when
  building argv; builtins that interpret arguments (`cd`, `mkdir`, `save`,
  `run`, `export`, `unset`) decode them explicitly.
- Unquoted variable expansion preserves POSIX-like field splitting on spaces
  but protects operator characters from re-parsing. Quoted expansion protects
  everything. An unset unquoted variable disappears; an unquoted value's
  metacharacters are literal arguments.
- Redirection and input paths are decoded after extraction; quoted pipeline
  operators no longer split stages.

## Evidence

`make posix-shell-smoke-arm64` now covers:

- `echoargs "one two" three` -> three arguments, count 3;
- `echo 'literal $CAPAX_ENV'` -> literal dollar text;
- `echo "double $CAPAX_ENV"` -> expanded value;
- `echo "a|b > c"` -> literal operators, no pipeline/redirection;
- `export QUOTED="two words"` plus `printenv QUOTED`;
- `mkdir "space dir"`, `cd "space dir"`, `pwd` -> `/space dir`, `rmdir`;
- `echoargs a\ b` -> escaped space;
- `echoargs ""` -> empty argument kept;
- `export OPS="a|b > c"`, `echo $OPS` -> value not reparsed;
- `echo "quoted redirect" > "redir file"` plus quoted `cat`/`rm`.

## Limits

- No full POSIX field-splitting rules (`IFS`), pathname/glob expansion,
  `$?`/positional parameters, parameter expansion operators, command
  substitution, arithmetic, tilde expansion or comments.
- No backslash-newline continuation, `$'...'`, here-documents, functions,
  scripts, subshells, job control or assignment-prefix syntax.
- Single and double quote handling covers the common shell cases; there is no
  locale/Unicode discussion beyond byte-oriented file names.
