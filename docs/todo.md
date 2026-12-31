# To do

Small improvements noted while testing. When an entry is done, delete it.

## Web UI

- **WiFi scan in the portal: a spinner while scanning.** The scan takes a
  few seconds, and nothing shows that it is running.

## Security (after 2.0.0)

- **Confirm firmware updates with a button on the device.** The Bitaxe
  firmware has started gating updates behind a physical button press; it
  protects the firmware independently of OTP (anyone on the LAN can reach
  the update endpoints when OTP is off).
  - A switch on the Security page, next to OTP, turns it on and off. Like
    setting up OTP, it has its own endpoint (e.g. `/api/v2/update-lock`,
    as `/api/v2/otp` + `/api/v2/otp/status`): a request starts the change,
    the display asks for the button, and the page shows "press the button
    on the device" while it polls the status until the press or a timeout.
    So the change cannot be made remotely, and no settings dialog blocks;
    the setting is not part of `PATCH /api/v2/settings`.
  - When it is on, an update shows a screen on the display asking whether
    to install it (English only is fine), with a timeout that cancels.
  - Open: which updates it covers (firmware upload, web UI upload, the
    GitHub update; probably all three), and how the screen points to the
    right button. The buttons sit at different places per board and depend
    on the screen orientation (flip setting): on the Q1373 they are at the
    top and bottom edge of the screen, on the NerdAxe the screen is rotated
    and the buttons are to its left. An arrow towards the confirming
    button, placed by board and orientation, may work.

## Feature ideas

- **An "Insights" page** (own menu item, read-only, no OTP) with the
  internal numbers the other pages hide:
  - per chip: raw hashrate (nonce counter 0x90), hardware error rate
    (counter 0x4c), temperature where the board has it (`asicTemps`), and
    shares (`history.rs` counts them already); a table or heatmap, so a
    weak chip stands out;
  - per chip the 4 hash domains (counters 0x88–0x8B; the BM1373 also
    0xAC–0xAF), as Bitaxe reads them: a dead or weak domain shows early;
  - a share scatter plot: time on x, difficulty on a log y axis, with the
    pool and network difficulty as lines. Needs a ring buffer of the last
    few thousand shares (time, difficulty, chip, accepted) in PSRAM and an
    endpoint for it; the web UI's chart library is already there (mind the
    ~300 kB left in the www partition);
  - maybe more: pool difficulty changes, job and template age, ping and
    loss over time, regulator values and fault flags.
  - Not possible as far as known: the voltage of each domain. Bitaxe only
    reads the hash counters; their "voltage_domains" are chips in series
    on the board, and the analog mux is only set to the temperature diode.
- **Solo lottery numbers:** in the "Best Difficulty" tile, how close the
  best share came to a block (best share / network difficulty, useful for
  every pool); in the pool card, only while solo mining (GBT or a solo
  pool), the chance of a block per day and year and the expected time,
  from the hashrate and the pool's network difficulty, with a tooltip that
  explains the calculation.
- **A schedule for the profiles:** switch profiles by time of day (quiet
  at night), later maybe by electricity price. Profiles, NTP and applying
  without a restart exist already; requested in an issue before.
