# Finish-it

[![Build Status](https://github.com/nullscry/finish-it/actions/workflows/ci.yml/badge.svg)](https://github.com/nullscry/finish-it/actions/workflows/ci.yml)
[![Release Status](https://github.com/nullscry/finish-it/actions/workflows/release.yml/badge.svg)](https://github.com/nullscry/finish-it/releases)
[![Crate Status](https://img.shields.io/crates/v/finish-it.svg)](https://crates.io/crates/finish-it)

A TUI application to track whatever it is you'd actually like to finish after starting:
books, courses, side projects, or recurring things like a daily reading streak.
Built with [ratatui](https://ratatui.rs) and SQLite.

## Installation

With cargo:

```sh
cargo install finish-it
```

Or download a prebuilt binary for your platform from
[releases](https://github.com/nullscry/finish-it/releases):
x86_64 and aarch64 Linux, x86_64 and aarch64 macOS, and x86_64 Windows.
On Linux and macOS you may need to `chmod +x finish-it` first.

## Usage

```sh
finish-it
```

Your topics and items are stored in a SQLite database in your user data directory:

| Platform | Location                                                  |
| -------- | --------------------------------------------------------- |
| Linux    | `~/.local/share/finish-it/fit.db` (or `$XDG_DATA_HOME`)   |
| macOS    | `~/Library/Application Support/finish-it/fit.db`          |
| Windows  | `%APPDATA%\finish-it\fit.db`                              |

Versions before 0.2 kept the database in `var/fit.db` under the directory you ran
finish-it from. If that file exists when you start 0.2 from the same directory,
it is copied to the new location.

### Keys

| Where             | Key                      | Action                                |
| ----------------- | ------------------------ | ------------------------------------- |
| Anywhere          | `Alt+h`                  | Home tab                              |
|                   | `Alt+t` / `Home`         | Topics tab                            |
|                   | `Alt+a` / `Insert`       | Add tab                               |
|                   | `Alt+q` / `End`          | Quit                                  |
| Topics tab        | `Up` / `Down`            | Select a topic or item                |
|                   | `Right` / `Left`         | Move between topics and items         |
|                   | `Enter` (on an item)     | Update its progress                   |
|                   | `Delete`                 | Delete the selected topic or item     |
| Update popup      | `Left` / `Right`         | Change progress by 1%                 |
|                   | `Tab`                    | Complete the item                     |
|                   | `Enter` / `Esc`          | Save / cancel                         |
| Add tab           | `Enter` / `Esc`          | Next / previous box; `Enter` on the last box adds the item |

A recurring item starts over at 0% each time it reaches 100%, counting how many
times you've finished it. The day limit is optional (0 means none); when set,
the Topics tab shows how many days are left.

## Home Tab

<img src="https://raw.githubusercontent.com/nullscry/finish-it/main/assets/home_tab.svg" alt="Screenshot of Home Tab">

## Topics Tab

<img src="https://raw.githubusercontent.com/nullscry/finish-it/main/assets/topics_tab.svg" alt="Screenshot of Topics Tab">

## Add Tab

<img src="https://raw.githubusercontent.com/nullscry/finish-it/main/assets/add_tab.svg" alt="Screenshot of Add Tab">

## Updating Progress

<img src="https://raw.githubusercontent.com/nullscry/finish-it/main/assets/update_tab.svg" alt="Screenshot of Update Popup in Topics Tab">

## Deleting

### Deleting Item

<img src="https://raw.githubusercontent.com/nullscry/finish-it/main/assets/delete_item.svg" alt="Screenshot of Delete Item Popup in Topics Tab">

### Deleting Topic

<img src="https://raw.githubusercontent.com/nullscry/finish-it/main/assets/delete_topic.svg" alt="Screenshot of Delete Topic Popup in Topics Tab">

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT), at your option.
