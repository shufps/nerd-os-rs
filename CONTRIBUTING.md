# Contributing to nerd-os-rs

Contributions are welcome: bug fixes, tests, documentation, hardware test
reports and features. Small, focused pull requests are reviewed and merged
fastest.

## Before you start

- New work goes into this repository. The C/C++ firmware
  ([ESP-Miner-NerdQAxePlus](https://github.com/shufps/ESP-Miner-NerdQAxePlus))
  is feature-frozen and only gets fixes.
- For a new feature or a larger change, open an issue first, so we can agree
  on the approach before you spend time on it.
- A bug report helps most with the board, the firmware version, what you did,
  what happened, and the log (web UI log or serial).

## Pull requests

- **One topic per pull request.**
- **Minimally invasive:** change only what the topic needs. No renames,
  reformatting, refactoring or "improvements" elsewhere along the way. A
  two-line fix stays a two-line diff.
- **Explain it:** the problem, its cause with references to the code (file
  and line), what you changed, and how you tested it.
- **Match the surrounding code:** its naming, structure and comment density.
- **Commit messages:** a subject like `Area: what changes`, and a body that
  explains why.

## Tests and checks

- CI runs `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`
  and `cargo test --release` in `components/rust_core`; see
  [Tests and checks of the Rust code](readme.md#tests-and-checks-of-the-rust-code)
  for the Docker command. All of it must pass.
- A bug fix or a new behaviour comes with a host test.
- **Golden tests** compare with the recorded outputs of the former C/C++ code.
  If your change alters a golden output on purpose:
  - check that only the expected cases change;
  - say in the pull request which ones change and why;
  - only then bless with `GOLDEN_BLESS=1`.

  Never bless to make a failure go away.
- **Hardware:** say what you tested and on which board ("tested on a
  NerdQAxe++: …"), or that you did not test on hardware. Anything not tested on
  hardware goes into [docs/untested.md](docs/untested.md).
- CI runs of pull requests from forks start after a maintainer approves them.

## Translations

The web UI translations are JSON files; how to correct one, add a label or
add a language is described in
[INTERNATIONALIZATION.md](main/http_server/axe-os/INTERNATIONALIZATION.md).

## Using AI

AI-assisted contributions are welcome, with a few rules:

- You are responsible for every line. Read it, understand it, test it.
- Ask your AI to work **minimally invasive** and to stay within the topic.
  Review the diff yourself before you open the pull request.
- Report only tests you actually ran, with their real results.

## Scope

- **Bitcoin first.** Pools of other SHA-256 chains work through Stratum, but
  solo mining against a node (getblocktemplate) is Bitcoin only.
- **Stratum V2 standard channels are not supported.** CAN, extranonce2 and the
  coinbase verification need extended channels.
- **New boards** need someone who can test them on real hardware.
- **Pool quick links** (the link to the pool's stats on the home page) are
  added for pools that pass the coinbase verification ("honest") and are
  active: miners and hashrate visible on a public stats page, and the
  linked page needs no login. Please mention it if you run the pool.

## Licenses

- The firmware is licensed under the GPLv3; contributions are accepted under
  the same license.
- The board designs are licensed under the CERN-OHL-S-2.0.
- Forks and derived hardware are welcome as long as they comply with these
  licenses, including publishing their sources. Projects that build on the
  firmware or the board designs without complying get no support here.
