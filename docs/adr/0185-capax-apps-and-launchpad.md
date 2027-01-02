# ADR-0185: Capax Apps bundles and Launchpad

- Status: Implemented
- Date: 2027-01-02
- Related: ADR-0177, ADR-0182, ADR-0183, ADR-0184

## Context

The desktop had a single terminal window with decorative launcher icons. The
user asked for something genuinely integrated and macOS-inspired rather than a
longer list of missing POSIX pieces. Capax already had a filesystem ELF loader,
an interactive POSIX shell, and a native desktop with mouse input and a shared
surface. The missing piece was an application model and a visible way to launch
and install applications.

## Decision

1. **Bundle model.** An application is `/Applications/Name.app` with
   `Contents/Info.capax` and `Contents/MacOS/<executable>`. The manifest supports
   `name`, `version`, `executable`, `icon`, `description` and `types`.
2. **Runtime commands in `u-full`.** `apps` lists bundles, `apps --catalog`
   emits a line protocol for the desktop, and `open` launches a bundle or
   selects a file-type handler. `open` exports `CAPAX_APP`, `CAPAX_APP_NAME` and
   `CAPAX_APP_VERSION` before adopting the filesystem ELF.
3. **Runtime installation.** The FAT32 writer now emits LFN entries and the
   shell/`u-full` can create a new bundle by copying an ELF and writing
   `Info.capax`; `apps` finds it without rebuilding the image.
4. **Dynamic Launchpad.** The desktop feature (not the H618 terminal) sends
   `apps --catalog` through the existing shell input endpoint, captures and
   parses the response without displaying it, drops the extra prompt, and draws
   clickable app tiles. It supports Refresh, Esc/outside close, mouse tiles and
   number-key shortcuts. Launching a tile echoes `open <bundle>` into the
   terminal and sends it to the shell.
5. **Example apps.** Ship About, Calculator and Notes (with `.txt`/`.md`
   association and a viewer mode). `make apps-demo` produces Launchpad and
   app-launch screenshots; `posix-apps-smoke` covers CLI installation and file
   associations; `desktop-apps-smoke` exercises the mouse Launchpad path in CI.

## Evidence

- About opens from a Launchpad tile and prints its manifest/`CAPAX_APP` data.
- Runtime installation of `Hello.app` (copy `/bin/hello`, write manifest) is
  detected by `apps` and executed by `open`.
- `open /hello.txt` selects Notes by extension and displays the file.
- `make apps-demo` generates `docs/launchpad.png` and `docs/apps-launch.png`.
- CI passed with **335.51 s, 162 smoke OK, 0 warnings and 107 host tests**,
  including both new smokes and the Refresh path.

## Limits

The apps run inside the existing terminal window; per-bundle native windows
need a future window-server/app-window protocol. Bundle executables are static
arm64 ELF <=128 KiB from ADR-0184. There is no signing, sandboxing/entitlements,
bitmap icon format, dependency resolution or update service. The dynamic
catalog is captured through the shell's stdout protocol, which is intentionally
small and currently assumes an idle shell when Refresh is pressed. H618 remains
lean and keeps the non-desktop terminal.
