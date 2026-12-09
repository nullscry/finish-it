# Changelog

## 0.2.0

### Fixed

- A fresh install no longer fails with "unable to open database file". The
  database now lives in your user data directory instead of `var/fit.db`
  under the current directory. An existing `var/fit.db` is copied over once.
- Deleting a topic now deletes its items. Items orphaned by earlier versions
  are cleaned up on start.
- Topic names containing quotes no longer break queries.
- Recurring items roll over to 0% instead of 1%.
- The Items table no longer truncates its headers and progress bars, and the
  update popup's key hints are no longer cut off on smaller terminals.
- The terminal is restored if finish-it exits with an error or panics.
- Keys are no longer handled twice on Windows.

### Changed

- Moved from tui-rs to ratatui.
- Prebuilt binaries for x86_64 and aarch64 Linux and macOS, and x86_64 Windows.

## 0.1.0

Initial release.
