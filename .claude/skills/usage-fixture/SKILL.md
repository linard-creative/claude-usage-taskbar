---
name: usage-fixture
description: Call Anthropic's usage endpoint once with Claude Code's saved login and save the raw response to tests/fixtures/usage.json. Use when building or fixing the usage parser, or when the app reports "usage format changed".
---

Run from the project root:

`powershell -NoProfile -ExecutionPolicy Bypass -File .claude\skills\usage-fixture\fetch.ps1`

The script reads the token from `%USERPROFILE%\.claude\.credentials.json`
(read-only), sends it only to `api.anthropic.com`, never prints it, and
refuses to save a response that contains it.

After it runs:

- Show the owner the saved JSON (it holds usage numbers and reset times, no
  secrets) and point out which fields hold the 5-hour and weekly limits.
- If the field names differ from what `src/usage.rs` expects, update the
  parser and its tests to match, then run the `check` skill.
- On 401: the login expired; ask the owner to open Claude Code once, then
  retry. On 429: wait at least 15 minutes. Never retry in a loop.
