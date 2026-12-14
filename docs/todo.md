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
  - A setting switches it on and off; saving a change to it needs a button
    press on the device as well, so it cannot be switched off remotely.
  - When it is on, an update shows a screen on the display asking whether
    to install it (English only is fine), with a timeout that cancels.
  - Open: which updates it covers (firmware upload, web UI upload, the
    GitHub update; probably all three), and how the screen points to the
    right button. The buttons sit at different places per board and depend
    on the screen orientation (flip setting): on the Q1373 they are at the
    top and bottom edge of the screen, on the NerdAxe the screen is rotated
    and the buttons are to its left. An arrow towards the confirming
    button, placed by board and orientation, may work.
