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
