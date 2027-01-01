//! FT8 and FT4 from a phone (the link's `FT8`): the decoded list, and answers, CQ and the auto level.
//!
//! It is the radio's own FT8 screen the phone works: opened as the menu opens it, with the same engine, checks and log.
//! What a session starts it holds ([`crate::ft8::Held`]): it stops when the phone goes quiet or away, and when a person
//! uses the radio's PTT or its FT8 keys.

use super::{le32, Out};
use crate::chan::ChannelStore;
use crate::ft8::{self, Held, Item};
use crate::screens::activity::Mode;
use crate::screens::nav::Dest;
use crate::{App, Screen};
use ferrite_core::ft8qso::{AutoLevel, CqState};
use ferrite_core::link::{ft8 as w, Status, MAX_PAYLOAD};
use ferrite_core::msg::Ft8Mode;
use ferrite_core::txplan;

/// `FT8`: an op, done, then the head (and the rows, for a read).
#[inline(never)]
pub(super) fn request<S: ChannelStore>(app: &mut App, st: &S, by: u8, now: u32, p: &[u8], o: &mut Out) -> Status {
    app.now = now;
    if app.ft8_held.by == by + 1 {
        app.ft8_held.last = now;
    }
    let (op, a) = p.split_first().map_or((w::READ, &[][..]), |(op, a)| (*op, a));
    let done = match (op, a) {
        (w::READ, []) => Ok(()),
        (w::READ, &[_, _, _, _]) => {
            head(app, st, by, o);
            rows(st, le32(a), o);
            return Status::Ok;
        }
        (w::OPEN, &[band, mode]) if (band == w::KEEP || (band as usize) < ft8::BANDS.len()) && matches!(mode, 0 | 1 | w::KEEP) => open(app, st, band, mode),
        (w::ANSWER, &[_, _, _, _]) => answer(app, st, by, le32(a)),
        (w::CQ, &[w::CQ_OFF]) | (w::STOP, []) => {
            // stopping is always allowed, whoever started it
            ft8::stop_all(app, st.data());
            app.ft8_held = Held::default();
            Ok(())
        }
        (w::CQ, &[how @ w::CQ_EVEN..=w::CQ_SOON]) => cq(app, st, by, how),
        (w::AUTO, &[level @ 0..=3]) => auto(app, st, by, level),
        _ => return Status::BadArg,
    };
    match done {
        Ok(()) => {
            head(app, st, by, o);
            Status::Ok
        }
        Err(why) => o.say(why.as_bytes()),
    }
}

/// The FT8 screen opened from home, or its band and mode changed.
fn open<S: ChannelStore>(app: &mut App, st: &S, band: u8, mode: u8) -> Result<(), &'static str> {
    if app.radio.keyed.is_some() {
        return Err("transmitting");
    }
    if ft8::view(app).is_none() {
        if app.low_power() {
            return Err("Low Power Mode on the radio");
        }
        if app.qmenu.is_some() || !matches!(app.screen, Screen::Home) {
            return Err("the radio is in a menu: home first");
        }
        if !matches!(app.radio.mode, Mode::Off | Mode::Strip) || app.radio.fm_on {
            return Err("another mode has the receiver");
        }
        app.open(Dest::Ft8);
    }
    let Some(s) = ft8::view(app) else { return Err("FT8 didn't open") };
    let to_band = if band == w::KEEP { s.band } else { band };
    let to_mode = match mode {
        0 if s.mode == Ft8Mode::Ft4 => Ft8Mode::Stream,
        1 => Ft8Mode::Ft4,
        _ => s.mode,
    };
    if (to_band, to_mode) != (s.band, s.mode) {
        if app.ft8_held.by != 0 {
            ft8::stop_all(app, st.data());
            app.ft8_held = Held::default();
        }
        ft8::set_dial(app, st.data(), to_band, to_mode);
    }
    Ok(())
}

/// May this be sent from here: the screen's own checks, and the band plan before anything waits for a period.
fn ready<S: ChannelStore>(app: &App, st: &S) -> Result<crate::screens::ft8::Ft8, &'static str> {
    let s = ft8::view(app).filter(|_| app.radio.mode == Mode::Ft8).ok_or("open FT8 first")?;
    if app.radio.keyed.is_some() {
        return Err("transmitting");
    }
    if let Some(why) = ft8::tx_refusal(app, s, st.data()) {
        return Err(why);
    }
    let f = ft8::dial(&s).0 + u32::from(app.set.ft8_tx_hz) / 10;
    match txplan::check(f, app.set.tx_region(), app.set.extend_tx) {
        Ok(_) => Ok(s),
        Err(r) => Err(crate::screens::transmit::short(r)),
    }
}

/// From here on the session must go on asking.
fn hold(app: &mut App, by: u8) {
    app.ft8_held = Held { by: by + 1, ended: w::END_NONE, last: app.now };
}

fn answer<S: ChannelStore>(app: &mut App, st: &S, by: u8, id: u32) -> Result<(), &'static str> {
    let s = ready(app, st)?;
    let Some(Item::Heard(h)) = st.data().ft8().and_then(|l| l.row(id)) else { return Err("that line is gone") };
    hold(app, by);
    if ft8::answer(s, app, st.data(), &h) {
        return Ok(());
    }
    app.ft8_held = Held::default();
    Err("nobody to answer in that line")
}

fn cq<S: ChannelStore>(app: &mut App, st: &S, by: u8, how: u8) -> Result<(), &'static str> {
    let s = ready(app, st)?;
    let (sec, ms) = ft8::utc_clock(app, st.data());
    let (slot, into) = s.mode.proto().at(sec, ms);
    let odd = match how {
        w::CQ_EVEN => false,
        w::CQ_ODD => true,
        // this period only while it has just begun, else the next one
        _ => (slot & 1 != 0) == (into < 1_000),
    };
    hold(app, by);
    ft8::start_cq(s, app, st.data(), odd);
    Ok(())
}

fn auto<S: ChannelStore>(app: &mut App, st: &S, by: u8, level: u8) -> Result<(), &'static str> {
    let level = [AutoLevel::Off, AutoLevel::Res, AutoLevel::Full, AutoLevel::Pre][level as usize & 3];
    if level == AutoLevel::Off {
        ft8::stop_all(app, st.data());
        app.ft8_held = Held::default();
        return Ok(());
    }
    ready(app, st)?;
    hold(app, by);
    ft8::set_auto(app, st.data(), level);
    Ok(())
}

fn head<S: ChannelStore>(app: &App, st: &S, by: u8, o: &mut Out) {
    let data = st.data();
    let up = ft8::view(app).filter(|_| app.radio.mode == Mode::Ft8);
    let s = up.unwrap_or(crate::screens::ft8::Ft8::new());
    let clock = app.sat_now().is_some();
    let mut flags = 0;
    for (on, f) in [
        (up.is_some(), w::UP),
        (up.is_some_and(|s| s.tx), w::ON_AIR),
        (clock, w::CLOCK),
        (ready(app, st).is_ok(), w::CAN_TX),
        (app.ft8_held.by == by + 1, w::YOURS),
        (ft8::active(app, data), w::ACTIVE),
        (app.dry_tx(), w::DRY),
        (data.ft8().is_some_and(|l| l.done()), w::DONE),
    ] {
        flags |= if on { f } else { 0 };
    }
    let (auto, (cq, left), (first, next)) = match data.ft8() {
        Some(l) => (l.auto_level() as u8, l.cq_state(), l.rows()),
        None => (0, (CqState::Off, 0), (0, 0)),
    };
    let (sec, ms) = if clock { ft8::utc_clock(app, data) } else { (0, 0) };
    o.put(&[w::VERSION]);
    o.put(&flags.to_le_bytes());
    o.put(&[s.band, (s.mode == Ft8Mode::Ft4) as u8, auto, cq as u8, left]);
    o.put(&ft8::dial(&s).0.to_le_bytes());
    o.put(&app.set.ft8_tx_hz.to_le_bytes());
    o.put(&sec.to_le_bytes());
    o.put(&ms.to_le_bytes());
    o.put(&[app.ft8_held.ended]);
    let mut call = [0u8; w::CALL_LEN];
    let with = data.ft8().map(|l| l.working());
    if let Some(c) = with.as_ref().map(|c| c.as_bytes()) {
        let n = c.len().min(call.len());
        call[..n].copy_from_slice(&c[..n]);
    }
    o.put(&call);
    o.put(&first.to_le_bytes());
    o.put(&next.to_le_bytes());
}

/// The rows from number `from` on; from the first held when that one is gone, or from before a restart.
fn rows<S: ChannelStore>(st: &S, from: u32, o: &mut Out) {
    let Some(l) = st.data().ft8() else { return };
    let (first, next) = l.rows();
    let from = if (first..=next).contains(&from) { from } else { first };
    for id in from..next {
        let Some(item) = l.row(id) else { return };
        let (period, odd) = l.period(id);
        let mut f = if odd { w::ROW_ODD } else { 0 };
        let none = ([0u8; ft8::TEXT_CAP], 0u8);
        let (snr, dt, hz, (text, n)) = match item {
            Item::Title(..) => {
                f |= w::ROW_TITLE;
                (0, 0, 0, none)
            }
            Item::Tx { hz, text, len } => {
                f |= w::ROW_TX;
                (0, 0, hz, (text, len))
            }
            Item::Heard(h) => {
                f |= if h.to_me { w::ROW_TO_ME } else { 0 };
                (h.snr, h.dt, h.hz, (h.text, h.len))
            }
        };
        if o.n + 9 + n as usize > MAX_PAYLOAD {
            return;
        }
        o.put(&[(id - first) as u8, f, snr as u8, dt as u8]);
        o.put(&hz.to_le_bytes());
        o.put(&period.to_le_bytes());
        o.put(&[n]);
        o.put(&text[..n as usize]);
    }
}
