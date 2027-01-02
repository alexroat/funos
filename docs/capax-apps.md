# Capax Apps

Capax Apps gives the QEMU full/desktop userland a macOS-inspired application
model: bundles on the filesystem, a metadata manifest, file-type associations,
and a Launchpad in the desktop. It builds on the filesystem ELF loader
(ADR-0184) and the FAT32 long-name writer, so applications can be installed
without rebuilding the OS image.

![Launchpad](launchpad.png)

## Bundle layout

An application is a directory named `Name.app` under `/Applications`:

```text
/Applications/About.app/
  Contents/Info.capax
  Contents/MacOS/about
```

`Info.capax` is a small `key=value` manifest:

```text
name=About
version=1.0
executable=about
icon=A
description=System information
```

Optional keys:

- `types=txt;md` — file extensions handled by the app;
- `description=...` — displayed by `apps`;
- `icon=X` — glyph used by the Launchpad tile.

The executable is a static arm64 ELF up to 128 KiB (the loader limit from
ADR-0184). The QEMU rootfs ships three examples:

- **About** — system and bundle information;
- **Calculator** — interactive integer calculator;
- **Notes** — writes notes to `/Users/Shared/Notes.txt`; with a file argument
  it acts as a text viewer and is the default handler for `.txt` and `.md`.

## Commands

```sh
apps
apps --catalog
open /Applications/About.app
open /hello.txt
```

- `apps` lists installed bundles, sorted by display name.
- `apps --catalog` emits the structured `@BEGIN` / `@APP|name|bundle|icon` /
  `@END` stream consumed by the desktop Launchpad.
- `open APPBUNDLE [ARGS...]` reads the manifest and executes
  `Contents/MacOS/<executable>` in place of the `u` helper. It exports
  `CAPAX_APP`, `CAPAX_APP_NAME` and `CAPAX_APP_VERSION` to the app.
- `open FILE` searches `/Applications` for an app whose `types` contains the
  file extension and passes the file as the first argument.

## Launchpad

Click the **Apps** icon on the desktop. The desktop sends `apps --catalog`
through the interactive shell, captures the response without displaying it,
and renders the returned bundles as clickable tiles:

- click a tile to run its bundle through `open`; the terminal window shows the
  app;
- **Refresh** rescans `/Applications` at runtime (covered by the desktop CI
  smoke);
- click outside a tile or press `Esc` to return to the terminal.

The catalog is read through the existing POSIX shell, so the desktop does not
need a second filesystem client or any new shared service. H618's non-desktop
terminal is unaffected.

## Runtime installation

Inside the QEMU terminal:

```sh
mkdir -p /Applications/Hello.app/Contents/MacOS
cp /bin/hello /Applications/Hello.app/Contents/MacOS/hello
printf 'name=Hello\nversion=1.0\nexecutable=hello\n' > /Applications/Hello.app/Contents/Info.capax
printf 'icon=H\ndescription=Runtime app\n' >> /Applications/Hello.app/Contents/Info.capax
apps
open /Applications/Hello.app
```

The CI smoke (`posix-apps-smoke`) runs this flow and also verifies file-type
opening with `open /hello.txt`, the Notes app and the Calculator. The desktop
smoke (`desktop-apps-smoke`) clicks the Apps icon, waits for the dynamic
catalog, presses Refresh, then clicks the About tile and checks its output.
CI passed with **335.51 s, 162 smoke OK, 0 warnings and 107 host tests**.
`make userland-demo` keeps a writable disk at `out/arm64/userland-demo.img` so
runtime-installed apps survive subsequent interactive runs until
`make userland-demo-reset`.

![About opened from Launchpad](apps-launch.png)

## Current scope

Apps are terminal-hosted: the desktop opens them in the existing terminal
window rather than giving each bundle its own window. The manifest parser and
the Launchpad are deliberately small; there is no code signing, sandboxing,
permission manifest, native app window protocol or automatic update service
yet. The bundle and catalog model is isolated in `u-full` and the desktop
feature, so these can be added without changing the lean H618 image.
