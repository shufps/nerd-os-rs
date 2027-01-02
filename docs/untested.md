# Not tested on hardware

These parts of the Rust port have not been run on hardware yet. They are
covered only by host tests: unit tests, and golden tests with the outputs
of the former C/C++ code where those exist. Each entry says what is
missing and what a test would need. When an entry has been tested, delete
it.

## Boards

These boards build, but have not run the Rust firmware. Each needs a flash
and a comparison with the C firmware (the init log, `/api/system/info`):
- NerdOCTAXE+: control pins on GPIOs, chip temperatures from the ASICs
  every 15 s (the same code ran on a NerdQAxe+). Practically none exist
  (it was never sold).
- NerdEKO: only single units exist.
- NerdOCTAXE-γ with the TMP451 muxes (chip temperatures per ASIC); this
  variant is not in the field.

## Network

- **An Ethernet init failure** (the cleanup path): it tears down in the
  IDF order (glue, netif, driver, PHY/MAC) and leaks MAC/PHY instead of
  freeing them when the driver refuses to uninstall. Needs a W5500 that
  fails after the driver install, for example a missing interrupt line.
- **A 32-byte SSID and a 64-digit hex PSK** (#183): both are now kept
  whole (they were cut to 31 and 63 bytes). Needs an access point with a
  32-character SSID and one set up with a 64-digit hex PSK (given to the
  miner as its password): the miner connects to both, and a normal
  password of 8–63 characters still works.
- **Pool ping with other ICMP traffic** (#185): a ping round is skipped
  while the pool's last ping session still runs, so sessions no longer
  pile up. Needs a miner pinged by another host at ≥1 packet/s for an hour
  with the pool ping on: the free heap and the task list stay flat, and
  rounds are skipped only while the traffic lasts.
- **The captive portal on the setup access point** (#189): its DNS server
  now answers only while the access point is up (on the LAN it is silent,
  tested). Needs a phone on the setup access point: the setup page still
  opens on its own.
- **The router's NTP server** (#169): with the checkbox on and a router
  that announces no NTP server, the miner uses the public pool; and a DHCP
  renewal that changes the server while running.
- **SV2 on an SRI 0.10 pool** (#235): the device names go out as printable
  ASCII (`NerdOCTAXE-Gamma`, `NerdHaxe-Gamma`). Needs a NerdOCTAXE-γ or
  NerdHaxe-γ on a pool that runs sv2-apps v0.10 or newer: the
  SetupConnection is accepted and the miner gets jobs.

## Insights

- **Hash domain counters on BM1366 and BM1368** (registers 0x88–0x8B,
  read with 100 ms between the bursts): tested on the Q1373 (BM1373, 8
  domains) and on a NerdQAxe++ rev 6.1 (BM1370, #247). Needs a NerdQAxe+
  and a NerdAxe: the domains of a chip add up to about its hashrate plus
  its error hashrate, and the hashrate is the same as without them.
- **Dual pool mode with a GBT and a Stratum pool**: the virtual
  difficulty comes from the whole hashrate, so the GBT pool counts about
  one share per 20 s at a 50/50 balance. Needs both pools set up: the GBT
  pool's accepted shares grow at that rate, the Stratum pool's counters
  are its own.

## Display

- **The LAN and CAN icons of the Q1373 theme**: only the Wi-Fi icon was
  seen on the device. Needs a Q1373 with a LAN cable, and one as a CAN
  node: the icon next to the IP address on the mining screen.

## Power and hardware faults

- **TPS546 faults on the NerdAxe Gamma/Gaia**: tested on a Gaia (an
  over-current gave `boardError` 4 and `CURRENT PROTECTION` on the
  display). Still to test: the alert on the home page in a browser
  (standard and Gaia layout), and a NerdAxe Gamma.
- **No PSU fault after a shutdown**: a shut-down miner no longer checks its
  regulator (tested: two minutes shut down without a board error). Not
  tested: the 12 V supply actually pulled after the shutdown, the case
  behind the change. Needs someone at the miner.
- **EMC2101 below 0 °C** (#118): the internal temperature is read as two's
  complement, so a NerdAxe started below 0 °C no longer reads ~256 °C and
  trips the overheat shutdown. Needs a NerdAxe (or Gamma/Gaia before the
  chain is initialized) started below 0 °C.

## Found blocks and solo mining

- **A real mainnet block.** Solo mining (GBT) took the same path with a
  maximally full block on regtest, and mainnet checked its blocks through
  the proposal proxy (all valid), and the developer option `gbtBlockCheck`
  has the node check the block of each template, but no real block has
  been found yet.
- The mempool.space link of the found block banner, checked in a browser.
- Solo mining on testnet4.

## CAN

CAN works and has been tested with a master and slaves. A few details
have not been tested, because there are practically no users yet (CAN is
used on the Q1370/Q1373 with CAN adapter boards, and neither is available
to users yet):
- the mining pause on a master with active slaves;
- the frequency ramp on a slave (its frequency comes from the master);
- the slaves' shares on a Stratum V1 pool with a 2 or 3 byte extranonce2
  (#115, no duplicates).
