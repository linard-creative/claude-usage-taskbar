---
name: check
description: Format, lint, and test the Rust project. Use before saying any code change is done, or when the owner asks "does it build / pass?".
---

Run from the project root, in order, and stop at the first failure:

1. `cargo fmt` (formats the code; not a failure point)
2. `cargo clippy --all-targets -- -D warnings`
3. `cargo test`

Report in plain words: what passed, and for a failure, the file:line and a
one-line explanation of what's wrong. Then fix it (invoke `ponytail:ponytail`
first) and run the check again. Never call the work done while a step fails.
