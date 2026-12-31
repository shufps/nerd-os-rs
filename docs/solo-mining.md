# Solo mining against your own Bitcoin Core node

nerd-os-rs can mine directly against your own Bitcoin Core node. There is no
pool, no Stratum server and no proxy in between: the miner asks your node
for a block template, builds the block itself, and hands a found block back
to your node, which broadcasts it to the network.

This document explains how that works, what its limits are, and how we made
sure it actually produces valid blocks. It is written for anyone curious
about how mining works under the hood, not only for firmware developers.

## Why this is not trivial

Normally a home miner talks Stratum to a pool. The pool runs a Bitcoin node,
picks the transactions, builds the block skeleton, and sends the miner only
the few hundred bytes it needs to hash: the parts of the coinbase
transaction around a space for the miner's extranonce, the merkle branches,
and the header fields.

Without a pool, the miner has to do the pool's work itself. The node offers
that work through `getblocktemplate` (BIP 22/23): a JSON document with every
transaction the node wants in the next block. On mainnet this document is
**around 4 to 5 MB of JSON**, up to 8 MB for a full block, with about 2,000
to 7,500 transactions in hex. The miner is
an ESP32-S3 microcontroller with 8 MB of PSRAM, of which roughly 7 MB are
free while mining.

## Configuring your node

Any Bitcoin Core node works, pruned or not. For the best results use
**Bitcoin Core 29 or newer**: two RPC calls the miner uses (`getmininginfo`
with the `next` block, and `waitfornewblock` with a tip to wait on) came with
it. Older nodes still work, with the limits described below.

The miner logs in with HTTP Basic Auth. The RPC interface has no encryption,
so the password travels unencrypted over your LAN and is stored on the miner.
That is why we recommend a separate RPC user for the miner that may only call
the five methods it needs.

Create the user with the script that ships with Bitcoin Core:

```sh
python3 share/rpcauth/rpcauth.py miner
```

It prints a line to add to `bitcoin.conf` and a newly generated password.
Keep the password; the node only stores a salted hash of it. You can also
pass your own password as a second argument.

Then add to `bitcoin.conf`, with your node's LAN address and network:

```ini
server=1
rpcbind=127.0.0.1
rpcbind=192.168.0.10
rpcallowip=127.0.0.1
rpcallowip=192.168.0.0/24
<the rpcauth=miner:… line printed by rpcauth.py>
rpcwhitelist=miner:getblocktemplate,submitblock,getbestblockhash,getmininginfo,waitfornewblock
rpcwhitelistdefault=0
```

Bind the RPC interface only to localhost and the node's LAN address, not to
`0.0.0.0`: that would open it on every network interface of the machine
(a VPN, Docker networks, a public address), and only `rpcallowip` would
still stand in the way. Never forward the RPC port to the internet.

`rpcwhitelistdefault=0` matters: as soon as any whitelist exists, Bitcoin
Core otherwise takes all rights away from users without one, including your
own main RPC user. Restart the node afterwards; `rpcallowip` and the users
are only read at startup. If a firewall runs on the node's machine, open the
RPC port (8332 on mainnet) for your LAN.

## Configuring the miner

In the pool settings, choose the protocol **"Bitcoin Core (solo,
getblocktemplate, experimental)"**. It can be the primary or the fallback
pool, and it can run in dual-pool mode next to a regular pool.

The option is still marked experimental.

| Field | Value |
|---|---|
| Node Address | the node's IP address or hostname |
| RPC Port | 8332 (mainnet), 48332 (testnet4), 38332 (signet), 18443 (regtest) |
| RPC Login | `miner:<password>`, i.e. RPC user and password |
| Payout Address | your address; a `.worker` suffix is ignored |
| Block Size | the largest block the miner builds (default 512 kB), see [The block size](#the-block-size) |

The first three say how to reach the node, the last two what goes into the
block. Each pool has its own values, so two nodes in dual-pool mode can
differ.

The payout address can be any address type of the Bitcoin networks: `bc1q…`,
`bc1p…` (Taproot), `1…`, `3…`, and the `tb1…`, `bcrt1…`, `m…`, `n…`, `2…`
addresses of the test networks.

The pool tile on the dashboard shows the Bitcoin symbol, the label "GBT",
the network difficulty, the height of your node's last block, and how long
ago the miner saw it arrive. Right after a boot, the age shows "–" until the
miner has seen the next block arrive: a template does not say when the last
block came.

There is no pool to set a share difficulty, so the miner sets one itself,
the **virtual difficulty**: from the measured hashrate, so that a nonce
reaches it about every 10 seconds, like a pool's vardiff. The dashboard
shows it as the pool difficulty, and the nonces at it count as accepted
shares, so the counters work as with a Stratum pool. Nothing is sent to the
node with them; only a nonce that meets the network target becomes a block.
The Insights page shows the shares per chip.

## How it works

### From a block template to work for the ASICs

The rest of the firmware already knows Stratum V2 extended jobs: the job
format in which a pool sends coinbase prefix, coinbase suffix and merkle
branches, and the miner rolls its own extranonce in between. Instead of
building a second mining pipeline, the solo mining code turns each block
template into exactly such a job and **injects it into the existing SV2 job
pipeline**. From there on, nothing is different from mining with an SV2
pool: the same job builder, the same version rolling (mask `0x1fffe000`), the
same ASIC driver, the same result handling.

To get there, the miner builds the coinbase transaction itself:

- **Input:** the null input of a coinbase, with a scriptSig of
  - the block height as BIP 34 requires (`OP_1`…`OP_16` for heights up to
    16, a sign byte where the top bit is set),
  - the tag `/nerd-os-rs/`,
  - 8 bytes of extranonce: 4 bytes fixed per miner (the last three bytes of
    its MAC address and the pool slot, so two miners paying to the same
    address never do the same work) and 4 bytes the job builder rolls.
- **Outputs:** the block subsidy plus the fees of the transactions in the
  block to your payout address, and the SegWit commitment (BIP 141) as a
  second, zero-value output. With the whole template that is
  `coinbasevalue` and the template's `default_witness_commitment`; with a
  smaller block (see [The block size](#the-block-size)) the miner computes
  both for the transactions it keeps.

The coinbase is split right before the extranonce: everything before it
becomes the job's coinbase prefix, everything after it the suffix, exactly
the shape an SV2 pool would send.

The **merkle branches** come from the IDs of the block's transactions: the
hashes the coinbase has to be combined with, level by level, to reach the
merkle root. A block of 4,000 transactions needs 12 of them.

Version, previous block hash, `bits` and `curtime` come straight from the
template.

### When a share is found

The job pipeline filters ASIC results by a "pool difficulty". For solo
mining that is the network difficulty, so practically only results that
could be a block reach the solo mining code. One exception is the
**suggested difficulty** setting, used as a floor: on regtest or testnet
almost every result would otherwise be a block.

A result that reaches the code is rebuilt into a full block header: the
coinbase with the result's extranonce, the merkle root, the rolled version,
the time and the nonce. If its hash really meets the network target, the
block is sent to the node with `submitblock`. The node checks it and, if
valid, broadcasts it.

A full block is up to ~4 MB, and as hex for the RPC call twice that. The
miner never builds it in memory: it streams the hex straight from the
template's transactions to the network connection in 4 KB pieces. How long
that takes, and why the miner keeps blocks smaller by default, is in
[The block size](#the-block-size).

### Receiving the template

The template is read with a **streaming JSON parser**, as it arrives over
the network. The parser keeps only what it needs (version, previous block
hash, bits, time, height, coinbase value, witness commitment, and per
transaction its ID, wtxid, fee, dependencies and raw data) and skips
everything else. The transaction hex is decoded to bytes on the fly, so the
4 to 8 MB of JSON never exist in memory at once; what stays is the raw data
of the transactions the block will carry: up to ~4 MB for the whole
template, at most the block size otherwise.

On the miner this takes **10 to 18 seconds** for a mainnet template, longer
the more transactions it has (we measured 11.2 s for 3.9 MB of JSON with
2,736 transactions and 18.2 s for 4.8 MB with over 7,000): most of it
network transfer, a few seconds of parsing. A PC does
the same in 40 ms. The microcontroller is the limit here, not the node.

Each new template is one line in the system log, with what the miner now
works on:

```
GBT: template for height 979789: 156 transactions (63 kB, at most 64 kB), reward 3.12500000 BTC + 0.00216363 BTC fees, read in 10554 ms, job 1 (new block)
```

### Bridging those seconds with an empty block

Twelve seconds matter after a new block: work on the old block is worthless
from that moment on. So the miner does what pools do. The moment it learns
about a new block, it immediately starts mining an **empty block** on top of
it: only the coinbase, no transactions. It needs very little for that:

- the new block hash (from `waitfornewblock`),
- the next height and difficulty (from `getmininginfo`),
- the version and time of the previous template,
- the block subsidy, which the miner computes itself (50 BTC halved every
  210,000 blocks; every 150 blocks on regtest).

A few hundred milliseconds later, the ASICs hash on the new block. When the
full template has been read, it replaces the empty job. A block found in
between is valid; it just carries no transaction fees. It is also the
fastest block to hand over: 188 bytes, at the node within 50 to 250 ms.

The miner does not wait for new blocks by asking repeatedly. It calls
`waitfornewblock`, and the node answers the moment a block arrives. We
measured **172 ms** from the node seeing a new mainnet block to the empty job
going to the ASICs. The call ends after one second without a block and
starts again, so stopping, pausing and updates react quickly. On nodes
older than 29, the miner asks for the best block hash every two seconds
instead, and has no empty job.

The miner reads **one template per block**. It does not fetch a fresh one
in between to pick up new transactions. This keeps only one template in
memory, and the miner never sits in the middle of a 12-second download when
the next block arrives. The price is that transactions arriving after a
block wait for the next one.

### The block size

A found block has to get from the miner to the node, as hex, before the
node can pass it on; every second of that is a second in which someone
else may find the block first (about 1/600 of the reward per second). The
upload runs at about **490 kB of block per second over Wi-Fi** and
**335 kB/s over LAN**: a full mainnet block of ~1.85 MB takes 3.5–3.9 s
over Wi-Fi and 5.5 s over LAN, a block of 512 kB about 1.1 s and 1.6 s, an
empty block (188 bytes) 50–250 ms from the share to the node's answer.
Once the node has the block, it relays it as a compact block, which hardly
depends on its size.

The first series of measurements, on a Q1373 over Wi-Fi, still with lwIP's
default TCP send buffer of 5.7 KB (~340 kB/s), each block checked by a
mainnet node through the proposal proxy (see
[How we validated it](#how-we-validated-it)), all valid:

| Block | Upload (at the proxy) | Share to the node's answer (on the miner) | Fees (one of the blocks) |
|---|---|---|---|
| empty, 188 bytes | 2–5 ms | 50–250 ms | none |
| 64 kB, 225–268 transactions | 0.17–0.19 s | 0.25–0.27 s | 36,311 sat |
| 512 kB, 1,300–2,300 transactions | 1.50–1.61 s | 1.56–1.89 s | 83,360 sat |
| full template, 1.75 MB, 4,870–4,941 transactions | 4.88–5.18 s | 5.3 s | 171,168 sat |

With a send buffer of 32 KB, the upload no longer waits for the ACKs every
few KB: over Wi-Fi a full block of 1.83–1.89 MB then took **3.46–3.93 s**
(~490 kB/s). Over LAN (the W5500 Ethernet of the Q1373 and of the
NerdQAxe++ LAN module, its SPI bus at 20 MHz) a full block took 5.2–5.5 s
(~335 kB/s) with either buffer: there the W5500 path is the limit, about a
quarter of what the 20 MHz bus could carry. A template took 18–20 s over
LAN. The node's own check took under 1 ms for an empty block and up to
32 ms for a full one. The spread of the small blocks (50 to 250 ms) most likely
comes from the Wi-Fi power saving, in which the ESP32 sleeps between the
access point's beacons; we have not measured that separately.

The numbers make the trade-off plain. The fees of the full block were
0.05 % of its reward (171,168 sat against 3.125 BTC of subsidy); the 4 to
5.5 seconds of uploading a full block cost about 0.7 to 0.9 % (4/600 to
5.5/600). The transactions are ordered
by value, so the first ones carry most of the fees: the 512 kB block, 30 %
of the full size, had about half of them, and 64 kB still about a fifth
(blocks of different templates, minutes apart). Fees change
with the mempool, though: the log line above shows 0.0022 BTC in 64 kB at
another moment.

So the miner caps the block: *Block Size* in the settings of the GBT pool
(each pool has its own) offers empty, 64 kB, 256 kB, **512 kB (the
default)**, 1 MB, 2 MB and the full template. The times next to them in
the settings are those of the first series, so on the safe side for both
links. The size counts the
raw bytes of the transactions (with their witness data), in kB of 1,000
bytes; header and coinbase add about 200 bytes. It applies from the next
block on. It does not shorten reading the template: the node's answer has
the fields the miner needs after the transactions.

### How a smaller block is built from the template

The node builds its template for a full block and does not take a size
from the miner, so the miner cuts the block down itself, while it reads
the template:

1. **The order is the node's.** Bitcoin Core fills a template by fee rate:
   it takes the transaction, or the group of a transaction with its
   unconfirmed parents, that pays the most per byte, then the next one. The
   list is therefore roughly ordered by fee per byte, and a parent always
   comes before its children. Each transaction names its parents in the template by
   their position (`depends`).
2. **One pass, keep or drop.** The parser goes through the transactions as
   they arrive. When one is complete, it is kept if it still fits into the
   size *and* all its parents were kept; otherwise its data is dropped at
   once. The pass does not stop at the first transaction that does not
   fit: a large one is skipped, and smaller ones after it can still fill
   the block. A child whose parent was dropped is dropped too, since a
   block may not contain a transaction without the one it spends from.
3. **The coinbase value.** `coinbasevalue` is the subsidy plus the fees of
   *all* transactions of the template. The miner adds up every fee while
   reading, so the subsidy is `coinbasevalue` minus that sum, and the
   coinbase pays the subsidy plus the fees of the transactions kept. If
   the node does not know a fee (BIP 22 allows that), the subsidy cannot
   be worked out, and the template is refused.
4. **The merkle root** is built from the IDs of the transactions kept,
   as for any block.
5. **The witness commitment.** The node's `default_witness_commitment`
   covers all its transactions, so it is wrong for a smaller block. The
   miner builds it the way BIP 141 defines it: a second merkle tree over
   the wtxids (the IDs including the witness data) of the transactions
   kept, with zero in the coinbase's place, then the double SHA-256 of
   that root and 32 zero bytes, the "witness reserved value" that the
   coinbase carries as its witness. The result goes into an output script
   `OP_RETURN aa21a9ed <32 bytes>`.

An example with three transactions: A (12 bytes, fee 100), B (10 bytes,
fee 50, spends from A) and C (3 bytes, fee 7). With room for 11 bytes, A
does not fit, B is dropped with it, and C fits: the block has C, and the
coinbase the subsidy plus 7. With room for 22 bytes, A and B fit, C no
longer does: plus 150. These are cases of the firmware's tests.

The order makes the cut cheap in value: the first transactions pay the
most per byte, so a small block keeps the bulk of the fees. A smaller
block of a valid template stays valid in every other respect as well, it
only has fewer transactions: its weight and its signature operations can
only be lower.

### What an empty block looks like

These 188 bytes are all that goes to the node for an empty block, as hex.
It is one the miner found on the proposal proxy's easy target, on top of
block 979,768:

| Bytes | Field | Value |
|---|---|---|
| 4 | version | `0x25884000` (with rolled version bits) |
| 32 | previous block | `…c694efb2…77567b41`, block 979,768 |
| 32 | merkle root | the coinbase's txid: it is the only transaction |
| 4 | time | 1797058208 |
| 4 | bits | the difficulty target (here the proxy's easy one) |
| 4 | nonce | `0x441aa295` |
| 1 | transaction count | 1 |
| 4 | coinbase version | 1 |
| 1 + 36 | input | the null input of a coinbase |
| 1 + 25 | scriptSig | `03 39f30e` (height 979,769), `0c` `/nerd-os-rs/`, extranonce `f5f878 00 000240f5` |
| 4 | sequence | `ffffffff` |
| 1 + 8 | output count, value | 1 output of 312,500,000 sat (3.125 BTC, the subsidy) |
| 1 + 22 | output script | `0014 9f00bf…f753`, the payout address (P2WPKH) |
| 4 | lock time | 0 |

The extranonce is the miner's three MAC bytes, the pool slot and the four
bytes the job builder rolled. Without transactions the block needs no
witness commitment, so the coinbase is serialized without witness data.

### Making sure the coinbase is right

A bug in the coinbase could send your block reward somewhere else. So every
solo mining job goes through the **coinbase verification** that the firmware
also uses for pools. It decodes the coinbase of the job as a pool's job
would be decoded, finds the outputs, and checks that your address is paid.
For solo mining the check is the strictest one, and always on: the whole
coinbase value must go to your address. If it does not, the pool is blocked
and the miner does not mine on it.

What makes this a real safety net: the verification decodes your address
with its own decoder, independent of the code that builds the coinbase. A
mistake in one of them shows up as a mismatch, and a test makes sure both
give the same result for every address type of every Bitcoin network.

### Asking the node about every block

The coinbase verification checks the payout, but not the rest of the
block. With the developer option **Check each block with the node** (pool
setting `gbtBlockCheck`, off by default; in the web UI it shows at the
highest support level, a double click on the danger zone button), the
miner also asks the node whether it would accept the block of each
template. It sends the block as a share would make it, after the cut to
the block size (extranonce2 zero, the template's time, nonce 0), with
`getblocktemplate` in `"proposal"` mode (BIP 23). The node runs every
consensus check on it except the hash against the difficulty, the same
check as in [How we validated it](#how-we-validated-it), now on the
miner's real work. The empty job right after a new block is not checked.

Each check logs one line with the job, the height, the transactions, the
size of the block and the time the node took:

```
GBT block check: job 7, height 981719, 133 tx, 63412 B, 270 ms: accepted
```

- **Accepted:** the node would take a found block.
- **Rejected:** an error with the node's reason (for example
  `bad-txnmrklroot`). Mining goes on: the node may be wrong too, for
  example an old one that does not know a new soft fork, and a found block
  is still sent.
- **Inconclusive:** a new block came in while the node checked, so it
  cannot tell (`inconclusive-not-best-prevblk`).
- **No answer** (a timeout, a broken connection): a warning. The check
  never ends the connection.

It costs one upload of the block per template, at the speeds measured in
[The block size](#the-block-size): 270 ms for a 64 kB block (measured on a
Q1373 over Wi-Fi), 1.1 to 1.6 s for the default 512 kB, 4 to 5.5 s for a
full block. The ASICs keep hashing meanwhile; only a new block that
arrives during the upload is noticed that much later. The node needs no
extra setting: the check uses `getblocktemplate`, which the whitelist
above already allows.

### Staying healthy

- **The watchdog** restarts a miner whose pool stops answering. A node
  answers no shares, so for solo mining every answer to the long poll counts
  as a sign of life. If the node stops answering, the miner restarts after
  one to two hours, as with a silent pool.
- **A stuck node**, one that answers but has no new block for **2 hours**
  (no peers, a stalled sync), ends the connection. The miner reconnects, or
  fails over to the other pool if there is one. On mainnet a 2-hour gap
  happens by chance about once in three years, and then it only costs a
  reconnect.
- **A node that is unreachable** ends the connection within a second, and
  the dashboard shows the pool as not connected.
- **GitHub updates** need 3 MB of PSRAM for the web interface image. Before
  downloading, the update puts solo mining on hold: the template is freed,
  including one still being read, and no new one is read until the update
  ends.

## Limits

| | |
|---|---|
| Block template size | One template in memory, up to the largest possible block (~4 MB of transaction data, 8 MB of JSON). Tested with 3.67 MB. |
| Time per template | 10–18 s on mainnet, 20 s for a maximally full block. Bridged by the empty block. |
| Fees | A block found in the first seconds after a new block is empty (no fees). Transactions that arrive after a block are not in the miner's block until the next one. The block size (default 512 kB) keeps the most valuable transactions only. |
| Block upload | About 490 kB/s over Wi-Fi, 335 kB/s over LAN: ~1.1 to 1.6 s for 512 kB, ~4 to 5.5 s for a full block. |
| Networks | Bitcoin only: mainnet, testnet, signet, regtest. Other SHA-256 coins differ in more than the address format (subsidy, version bits, no SegWit) and are not supported. |
| Node version | Bitcoin Core 29+ for the empty block and the instant block notice; older versions poll every 2 s and have no empty block. |
| Transport | Plain HTTP. Use a restricted RPC user (see above) and keep the node in your LAN. |
| Statistics | Nobody accepts shares: the accepted shares are the nonces at the miner's own virtual difficulty (about one per 10 s), and there are no rejected ones. The dashboard also shows the node's last block. |
| Payout | The whole block reward goes to one address. There is no pool and no pool fee, and no reward at all unless the miner finds a block. |

## How we validated it

A solo miner might run for years without finding a block, and then
everything has to be right the first time. We could not wait for a real
mainnet block, so we tested every part on its own, and then the whole chain
against real mainnet data.

**1. A prototype on a PC.** Before any firmware code, a small program mined
real blocks on a regtest node (a private Bitcoin network where blocks are
easy). It used the same code that later went into the firmware and mined
blocks at heights 2 to 21, which covers the special encoding of small
heights, with 0 to 200 transactions each. The node accepted every block,
and the coinbase paid the subsidy plus exactly the fees.

**2. Unit tests on the host.** These cover:
- the height encoding, merkle branches for 0 to 8 transactions, targets,
  coinbase layout and every address type;
- the streaming parser against a full JSON parser, cut into pieces of every
  size;
- the client against a simulated node: one template per block, the empty
  job, long polling, the hold during updates, the stuck node rule, and the
  chunked upload of a block;
- the block size: which transactions fit (with their dependencies), the
  coinbase value, and the witness commitment against a vector from a
  mainnet template (13 transactions, from an implementation that gave
  Core's commitment for all 4,870 of that template).

**3. The miner on regtest.** A Q1373 miner mined against regtest
nodes running Bitcoin Core 25.1 and 31.0. It mined blocks with and without
transactions, survived the node going away and coming back, and showed the
empty job and the fallback for older nodes.

**4. The largest possible block.** Normal transactions don't fill a block to
the byte limit; witness data does, as during an inscription wave. So we
filled the regtest mempool with 1,400 transactions that each carry a
~3.1 KB witness script (six 520-byte data pushes, no signature needed). The
template was 7.66 MB of JSON with 1,131 transactions. The miner read it in
20 seconds and found a block of **3,670,366 bytes and 3,990,013 weight units**
(the limit is 4,000,000), which the node accepted. Its coinbase paid the
subsidy plus exactly the template's fees, and the miner always had at
least 3 MB of memory left. The script that fills the mempool is
`tools/gbt/fill_mempool.py`.

**5. Real mainnet consensus, without real proof of work.** Bitcoin Core can
check a block without its proof of work: `getblocktemplate` in
`"proposal"` mode (BIP 23) runs every consensus check except the hash
against the difficulty. That gives the real verdict of mainnet on blocks
the miner builds:
- A block built by the firmware's code on a PC, from a mainnet template
  with 2,635 transactions, passed.
- The same block with one byte of the merkle root changed was rejected
  (`bad-txnmrklroot`), and with wrong difficulty bits too (`bad-diffbits`).
  So the check is real.
- A full-size block sent with `submitblock` was decoded completely by the
  node and refused only for its hash (`high-hash`), which shows the streamed
  upload arrives intact.

**6. The proposal proxy: the miner against mainnet.** A small proxy (about a
hundred lines of Python, `tools/gbt/proposal_proxy.py`) sits between the
miner and a mainnet node:
- It passes `getblocktemplate` and `getmininginfo` through, but replaces the
  difficulty with a very easy one. The miner then "finds blocks" on real
  mainnet templates every few minutes.
- It never forwards `submitblock`. It puts the real difficulty back into the
  block header and sends the block to the node as a proposal instead, then
  returns the node's verdict to the miner.
- Everything else (`waitfornewblock` and so on) passes through unchanged.

Over two real mainnet block changes, the miner found ten such blocks: nine
full blocks of 1.69 to 1.74 MB with 1,922 to 2,694 transactions, and one
empty block found right after a block change. Mainnet's verdict on all ten
was **valid**. That covers the coinbase, all the real transactions, the
witness commitment, version rolling, the extranonce, the empty block and
the upload, everything except a real proof of work.

A second series measured the block sizes: 28 blocks, empty, 64 kB, 512 kB
and full, all **valid**, including the witness commitment the miner
computes itself for a smaller block. The times are in
[The block size](#the-block-size).

**7. Long runs.** Solo mining as the only pool ran past one hour without a
watchdog restart, and survived a failed GitHub update (the template was
freed within a second). On mainnet the miner has mined across many block
changes since.

What remains untested is the one thing nobody can arrange: a real mainnet
block found by the miner. It would take exactly the path tested in steps 4
to 6.

## Where the code is

| File | What it does |
|---|---|
| `components/rust_core/src/pool/gbt.rs` | coinbase, merkle branches, witness commitment, header, block, payout addresses |
| `components/rust_core/src/pool/gbt_parse.rs` | the streaming template parser, the block size |
| `components/rust_core/src/pool/gbt_client.rs` | the RPC loop: long polling, the empty block, shares, `submitblock` |
| `components/rust_core/src/pool/manager.rs` | the connection to the pool manager, the job hook, the coinbase verification |
| `components/rust_core/examples/gbt_regtest.rs` | the PC prototype that mines on a regtest node |
| `tools/gbt/fill_mempool.py` | fills a regtest mempool for a maximally full block |
| `tools/gbt/proposal_proxy.py` | the proposal proxy: the miner's blocks checked by a mainnet node |
