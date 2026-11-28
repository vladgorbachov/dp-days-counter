# DP Days Counter 2.1.1 — USB install, Windows build, updates

Native Slint app. Not Electron. Per-user NSIS. Journal files stay in `%APPDATA%\dp-days-counter` (`dp_days.json`, `settings.json`) and are **never** deleted by install or uninstall.

## USB stick (first install)

Copy this file onto the stick:

`apps/native/release/DP-Days-Counter-Setup-2.1.1.exe`

On the Windows PC:

1. Uninstall the old **Electron** app first (see below) — keep the JSON. If 2.1.0 is already installed, run 2.1.1 Setup over it (same folder, journal stays).
2. Double-click `DP-Days-Counter-Setup-2.1.1.exe`. No administrator account.
3. The wizard is Swiss C dark (charcoal `#322e28`, cream type, dp mark, progress bar, live log).
4. Default folder: `%LOCALAPPDATA%\Programs\DP Days Counter`.
5. Finish → “Open dp days counter”. No splash. Window 1920×1080 (Swiss C: month 88px, 7-column grid with 32px gaps, hours under underlined days).

SHA-256 of this Setup:

```
f5623a57c750fe43ae9a1341037241c7fbbef6942ca0da6d6adf53e11aa2bda0
```

## Old Electron app — uninstall, keep JSON

The native app reads the **same** folder Electron used (`name`: `dp-days-counter` → `%APPDATA%\dp-days-counter`).

1. Close DP Days Counter.
2. Settings → Apps → **DP Days Counter** → Uninstall (or Control Panel → Programs).
3. If the uninstaller asks to remove application data, **leave the data**.
4. Confirm these files still exist, then leave them:
   - `%APPDATA%\dp-days-counter\dp_days.json`
   - `%APPDATA%\dp-days-counter\settings.json`
5. If the journal is instead in `%APPDATA%\DP Days Counter\` (the old INSTALL.md path), **copy** both JSON files into `%APPDATA%\dp-days-counter\` before the first native launch. Do not delete the copies until you have opened 2.1.1 and seen your days.

Do not delete `%APPDATA%\dp-days-counter` to “clean up” after Electron.

## How updates work (after 2.1.1 is installed)

Settings (sidebar only). No header chip.

- **Auto-check** (default ON): ~8 s after start, if `lastUpdateCheck` is missing or ≥7 days old. The app writes the timestamp itself after every check.
- **Check now**: same GitHub request; result in Settings.
- Looks up `https://github.com/vladgorbachov/dp-days-counter/releases/latest/download/latest.json` first, then the Releases API.
- **Download** only after the user clicks it. Bytes must match `sha256` in `latest.json` when that field is present.
- **Install**: starts the new NSIS Setup and quits. User data is not in the install dir, so the journal survives.

USB 2.1.1 does not need the network. Later updates do.

## Develop on this Linux box

`libfontconfig-dev` is not installed system-wide. Use the extracted prefix:

```bash
export PKG_CONFIG_PATH="$HOME/.local/dp-sysroot/pkgconfig"
export RUSTFLAGS="-L $HOME/.local/dp-sysroot/lib"
cd apps/native
cargo run
cargo test
```

Data: `~/.config/dp-days-counter/`.

## Rebuild the Windows Setup (this Linux box already did it)

MinGW `x86_64-w64-mingw32-gcc` + `makensis`:

```bash
cd apps/native
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
cargo build --release --target x86_64-pc-windows-gnu
cd packaging
makensis -DAPP_VERSION=2.1.1 \
  -DDIST_DIR=../target/x86_64-pc-windows-gnu/release \
  -DOUT_FILE=../release/DP-Days-Counter-Setup-2.1.1.exe \
  installer.nsi
```

Icon: `packaging/dp-mark-dark.ico` (32 / 64 / 256, cream mark on `#322e28`). Embedded in the exe via winres.

## Rebuild on a Windows PC (MSVC)

```bat
cd apps\native
cargo build --release
cd packaging
makensis /DAPP_VERSION=2.1.1 /DDIST_DIR=../target/release /DOUT_FILE=../release/DP-Days-Counter-Setup-2.1.1.exe installer.nsi
```

## GitHub Release (optional, for in-app updates)

Attach both `DP-Days-Counter-Setup-2.1.1.exe` and `release/latest.json` to tag `v2.1.1`. `latest.json` already has this build’s sha256.
