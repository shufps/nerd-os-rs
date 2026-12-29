//! The layout of the Q1373's "Event Horizon" theme: the hash rate in the
//! shadow of a black hole, the other values in panels. The screens and their
//! labels are the ones of `ui.rs`; this moves and recolors them to fit the
//! images (`main/displays/images/themes/Q1373/build.py` draws them; the
//! positions there and here belong together).

use super::*;

/// The values, and the bright ones (hash rate, texts on the background).
const VALUE: u32 = 0xffffff;
const WARM: u32 = 0xffe9c4;

/// Where a label is anchored: its left edge, center or right edge.
#[derive(Clone, Copy)]
enum At {
    Left(i16),
    Center(i16),
    Right(i16),
}

/// Puts a label at `at`, its middle at `y` (pixels from the top left).
fn put(l: &Lvgl, o: &Obj, at: At, y: i16, rgb: u32, font: &'static Font) {
    let (align, talign, x) = match at {
        At::Left(x) => (lv::LEFT_MID, lv::TEXT_LEFT, x),
        At::Center(x) => (lv::CENTER, lv::TEXT_CENTER, x - 160),
        At::Right(x) => (lv::RIGHT_MID, lv::TEXT_RIGHT, x - 320),
    };
    o.pos(l, x, y - 85)
        .set_align(l, align)
        .text_align(l, talign)
        .text_color(l, color(rgb))
        .font(l, font);
}

pub(super) fn splash2(l: &Lvgl, screen: &Obj, connecting: &Obj) {
    put(l, connecting, At::Right(310), 30, WARM, f13());
    // in the white field of the donation panel
    donation_qr(l, screen, -22, 22);
}

pub(super) fn portal(l: &Lvgl, ssid: &Obj) {
    put(l, ssid, At::Left(37), 83, VALUE, f14());
}

pub(super) fn mining(l: &Lvgl, m: &Mining, asic: &Obj) {
    let dn28 = asset!(ui_font_DigitalNumbers28);
    put(l, &m.hashrate, At::Center(84), 70, WARM, dn28);
    put(l, &m.rpm, At::Center(188), 68, VALUE, f14());
    put(l, &m.temp, At::Center(200), 109, VALUE, f24());
    for (o, x, y) in [
        (&m.vinput, 247, 35),
        (&m.vcore, 247, 57),
        (&m.current, 247, 78),
        (&m.power, 247, 100),
        (&m.efficiency, 247, 128),
        (&m.best_diff, 32, 154),
    ] {
        put(l, o, At::Left(x), y, VALUE, f14());
    }
    put(l, &m.time, At::Right(309), 154, WARM, f13());
    put(l, &m.ip, At::Center(178), 10, WARM, montserrat10());
    put(l, asic, At::Right(312), 10, WARM, f13());
    m.net.pos(l, 239 - 160, 10 - 85);
}

/// The network icons on a dark background (the other themes' are black on
/// their light bar).
pub(super) fn net_icon(icon: NetIcon) -> &'static Image {
    match icon {
        NetIcon::Wifi => asset!(ui_img_Q1373_wifi_png),
        NetIcon::Eth => asset!(ui_img_Q1373_eth_png),
        NetIcon::Can => asset!(ui_img_Q1373_can_png),
    }
}

pub(super) fn settings(l: &Lvgl, s: &Settings) {
    let dn28 = asset!(ui_font_DigitalNumbers28);
    put(l, &s.hashrate, At::Center(254), 48, WARM, dn28);
    for (o, x, y) in [
        (&s.vcore, 13, 42),
        (&s.freq, 87, 42),
        (&s.fan, 13, 71),
        (&s.best_diff, 87, 71),
        (&s.shares, 13, 100),
        (&s.pool_nr, 52, 135),
        (&s.port, 264, 135),
        (&s.pool, 16, 152),
    ] {
        put(l, o, At::Left(x), y, VALUE, f14());
    }
    put(l, &s.ip, At::Right(312), 10, WARM, montserrat10());
}

pub(super) fn btc(l: &Lvgl, b: &Btc) {
    put(l, &b.price, At::Left(9), 146, VALUE, f45());
    put(l, &b.hashrate, At::Left(13), 47, VALUE, f24());
    put(l, &b.temp, At::Left(13), 89, VALUE, f24());
}

pub(super) fn global(l: &Lvgl, g: &Global) {
    put(l, &g.low_fee, At::Center(195), 43, VALUE, f13());
    put(l, &g.mid_fee, At::Center(244), 43, VALUE, f13());
    put(l, &g.high_fee, At::Center(293), 43, VALUE, f13());
    put(l, &g.difficulty, At::Left(179), 79, VALUE, f24());
    put(l, &g.hashrate, At::Left(179), 116, VALUE, f24());
    put(l, &g.block, At::Left(179), 153, VALUE, f24());
    put(l, &g.blocks_to_halving, At::Left(13), 153, VALUE, f24());
    put(l, &g.halving_percent, At::Right(156), 153, WARM, f14());
}
