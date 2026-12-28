# Velstrap

Previously called Vels Multi Tool.

A Windows tool for running several Roblox accounts. Version 2 is a full rewrite in Rust with a native interface, so it no longer needs WebView2.

## Install

Run this in PowerShell:

```powershell
irm https://raw.githubusercontent.com/x4qo/vels-multi-tool/main/install.ps1 | iex
```

It downloads `Velstrap.exe` to `Downloads\Velstrap` and starts it. You can also download the exe from this page and run it from any folder you can write to.

If you already have version 1, use its own update button. Your accounts, places, history and look are kept.

## What it does

- **Multi Instance:** run more than one Roblox client. It does not need administrator rights, and Settings > Instances can keep it always on.
- **Accounts:** add them with a browser login, pasted cookies or a cookie file. Reorder, group, prioritise and rename them.
- **Launching:** send any number of accounts to a place, private server, public server or friend.
- **Servers:** browse public servers by size, ping and region, and rejoin from history.
- **Window layout:** arrange open clients in a grid.
- **Roblox client:** switch versions, remove the frame rate cap or limit it per account, change the font, cursor and sounds, and edit the allowed fast flags.
- **Tray and startup:** minimise to the tray, start with Windows, and close Roblox when it is only running in the tray.
- **Anti-AFK:** off by default. Clicks in each Roblox window every 18 minutes.
- **Discord:** optional Rich Presence with the game's name and picture.
- **Updates:** checks this repository at startup and offers new builds. Auto-update installs them without asking.

Administrator rights are only requested for changing a MAC address.

## Your data

Everything is stored next to the exe. `accounts.dat` is encrypted with Windows DPAPI, so it only opens for your Windows user on your PC. It holds login cookies: never share it.

Use the tool only with accounts you own or are allowed to manage.

## Requirements

- Windows 10 or 11
- Roblox
- Google Chrome, for browser login

## Build

You need [Rust](https://rustup.rs) with the `x86_64-pc-windows-gnu` toolchain, and MinGW-w64 with `windres` on `PATH`.

```powershell
./release.ps1
```

This writes `Velstrap.exe` to the project folder, plus the same file as `VelsMultiTool.exe`. Publish both together: copies from before the rename only look for the old name. Run the tests with `cargo test`.

## Layout

```text
src/core/   accounts, launching, Roblox, servers, updates and settings
src/ui/     window, drawing, controls and dialogs
assets/     icon, manifest, version details and the interface font
```
