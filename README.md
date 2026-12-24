# Taskdroid

> A simple, usable, and modern mobile client for [Taskwarrior](https://taskwarrior.org/).

![Flutter](https://img.shields.io/badge/Flutter-%2302569B.svg?style=flat&logo=Flutter&logoColor=white)
![Rust](https://img.shields.io/badge/rust-%23E05D44.svg?style=flat&logo=rust&logoColor=white)
[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg)](https://www.gnu.org/licenses/gpl-3.0)

## Features

- **Full sync** – Works with a [TaskChampion sync server](https://github.com/GothenburgBitFactory/taskchampion-sync-server), including servers that use your own CA certificate
- **Multi-profile** – Separate tasks, sync server and config for each profile
- **Taskwarrior search** – Filter with queries like `project:work and (+urgent or due:today)`, with suggestions as you type
- **Filter tabs** – Save a search as a tab and open your "urgent" or "work" view in one tap
- **Contexts** – Focus on one area, and give new tasks its project and tags
- **Urgency** – Tasks sorted by Taskwarrior's urgency score, adjustable in each profile's `taskrc`
- **Recurring tasks** – Daily, weekly or custom repeats; edit one task or the whole series
- **Dependencies, notes and custom attributes** – Your Taskwarrior metadata stays intact
- **Calendar sync** – One‑way sync of dated tasks to a device calendar, with reminders
- **Home screen widgets** – A task list for any profile, context and filter tab, and a quick add button
- **Import & export** – Taskwarrior 3 compatible JSON, to and from files
- **Built for touch** – Swipe actions, bulk edits, undo, and light and dark themes

## Screenshots

<p align="center">
  <img src="screenshots/demo.gif" alt="Taskdroid screens: task list, task details, new task, home screen widgets, search, bulk edits, light theme, contexts, swipe actions, profiles, calendar sync, and import and export" width="800">
</p>

---

### Installation

#### Download a signed APK release (recommended)

Head to the [Releases](https://github.com/taskdroid/taskdroid/releases) page and grab the latest `.apk`.

#### Build from source

You need Flutter 3.50 or newer, Rust (via [rustup](https://rustup.rs)) and the Android SDK with the NDK.

```bash
git clone https://github.com/taskdroid/taskdroid.git
cd taskdroid
./build.sh --release --split
```

The APKs are saved in the project folder as `taskdroid-<abi>.apk`.
