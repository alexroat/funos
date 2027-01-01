# Capax Unix-like userland demo

Capax keeps the kernel minimal (threads, address spaces, IPC/capabilities,
timers, IRQ/MMIO/DMA). The Unix-like experience in this demo comes from the
user-space POSIX personality, POSIX shell and `u` utility image; the desktop and
terminal are native user-space services, as allowed by the project scope.

## Run it

```sh
make unix-demo
```

The target boots the arm64 QEMU image with the native desktop/terminal, types a
POSIX shell session through QMP keyboard input, verifies each output, captures
the 640x480 framebuffer, and converts it to `out/arm64/unix-demo.png`.

## Session

```sh
capax-sh> uname -a
Capax capax 0.1 1 arm64
capax-sh> printf 'gamma\nalpha\nbeta\n' > /names; sort /names | tr a-z A-Z > /upper; cat /upper
ALPHA
BETA
GAMMA
capax-sh> echo "host=$(uname -n) lines=$(wc -l < /names)"
host=capax lines=3
capax-sh> f() { echo hi-$1; }; for n in a b; do f $n; done
hi-a
hi-b
capax-sh> case "$(printf x)" in x) echo case-ok;; esac
case-ok
capax-sh> ls
names
upper
capax-sh>
```

This exercises file creation and redirection, a pipeline with per-stage
redirection, `sort` and `tr`, command substitution, positional assignment,
functions, a loop, `case` pattern matching, `uname`, and the filesystem. The
QEMU image also has the fuller `u-full` tool set described in
[minimal-userland.md](minimal-userland.md). The
POSIX shell and utilities run as separate user processes over the POSIX
personality; the native terminal service displays the session.

## Screenshot

![Capax Unix demo](unix-demo.png)
