# Archived OpenCode API client experiment

`client.rs` is the former `lumen-platform::opencode` module, preserved from
commit `21053772dafee3701d9dd791fcf5abe1b44f6146`. Repository-wide caller review
found no active desktop or launcher consumer. It belongs to the earlier native
chat/companion experiment, superseded by the pinned OpenCode TUI adapter.

This source and its historical tests are **not compiled or validated** by the
current workspace. Current Lcode acceptance is in `tests/opencode` and
`platforms/windows/lcode-smoke.mjs`. Do not count a Cargo filter matching zero
archived tests as a successful run. Recover the original module from the commit
above if the old experiment is intentionally resumed.
