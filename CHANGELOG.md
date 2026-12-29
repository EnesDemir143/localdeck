# Changelog

All notable changes to LocalDeck are recorded here.

## [Unreleased]

## [0.1.0] - 2026-12-29

The first release of LocalDeck, a desktop app that groups your local dev servers, processes and ports into projects.

### What it does

- Finds running projects by itself and keeps the ones that stopped
- Shows CPU, memory, ports and components for each project
- Starts, restarts and stops projects, with launch profiles and free ports
- Lists every listening port with its project, component and process
- Opens the address, folder, editor or terminal of a project
- Command palette, menu bar panel, notifications and optional auto-restart

### Install

| System | File |
| --- | --- |
| macOS (Apple Silicon and Intel) | `LocalDeck_0.1.0_universal.dmg` |
| Debian, Ubuntu (x86-64) | `LocalDeck_0.1.0_amd64.deb` |
| Fedora, openSUSE (x86-64) | `LocalDeck-0.1.0-1.x86_64.rpm` |
| Other Linux (x86-64) | `LocalDeck_0.1.0_amd64.AppImage` |

`SHA256SUMS.txt` holds the checksums.

**macOS:** the app is not notarized by Apple, so macOS blocks it the first time. Open it once, then choose **System Settings → Privacy & Security → Open Anyway**.

**Linux:** the `.deb` and the AppImage were opened in an automated test on Ubuntu 22.04. The `.rpm` has not been tried.
