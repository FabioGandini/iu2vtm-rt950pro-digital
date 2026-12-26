//! CW sent from HF mode (its CW screen): the carrier itself keyed on HF mode's frequency, its edges ramped on the PA
//! drive. The transmitter comes up once for an over and stays up between the elements with the PA off; receive is
//! back [`cwkey::hang_us`] after the last one, as the band relay moves twice each time.

use super::*;
use ferrite_core::cwkey::{self, Keyer, Kind, RAMP};

/// REG_36 while the key is up: the chip's own power amplifier off, the synthesizer still locked (no chirp).
const PA_OFF: u16 = 0;
/// A step's work at most, before the task looks at its commands again.
const TURN_US: u64 = 20_000;
/// The sidetone, the pitch received signals have.
const SIDETONE_HZ: u32 = ferrite_core::ssb::CW_PITCH_HZ;

pub(super) struct CwRun {
    pub chip: u8,
    pub tune: bk4829::VernierTune,
    pub due: u64,
    keyer: Keyer,
    /// The PA drive and REG_36 with the key down.
    pa: u8,
    bias: u16,
    len: u8,
    /// Keyed and checked: the keyer runs.
    up: bool,
    on: bool,
    /// The sequencer's next look (battery, timeout, heat).
    check: u32,
}

impl Radio {
    /// The over's start. Refused as any other key-up, by the same checks.
    pub(super) async fn cw_key_up(&mut self, kind: Kind, len: u8, wpm: u8, power: u8, first: u8) {
        let Some(on) = self.hf.filter(|h| h.si) else { return };
        if self.cwtx.is_some() || self.path.keyed().is_some() {
            return;
        }
        self.tx.end_heard.key_up();
        self.fresh_cal();
        let Some((f, region, extend, confirmed)) = self.tx.plan.take() else {
            return self.refuse(HF_SLOT, Refusal::Locked);
        };
        if f != on.freq || f < mhz(18) {
            return self.refuse(HF_SLOT, Refusal::ReceiveOnlyHere);
        }
        if !self.ptt_seen_released() {
            return self.refuse(HF_SLOT, Refusal::PttAtBoot);
        }
        let mut req = Req {
            tx: f,
            rx: f,
            kind: TxKind::Data,
            person: true,
            confirmed,
            am: false,
            rx_only: false,
            busy: false,
            hf_si: false,
            si_on: false,
            region,
            extend,
            cal_ok: false, // these three: `key_check`
            cal_window: false,
            batt_ok: false,
            power: power.min(2),
        };
        if let Err(r) = self.key_check(&mut req, now_ms() as u32) {
            return self.refuse(HF_SLOT, r);
        }
        let pa = match self.pa_for(&req) {
            Ok(pa) => pa,
            Err(why) => return self.refuse(HF_SLOT, why),
        };
        let n = Sel::tx(f).chip();
        if !self.has(n) {
            return self.refuse(HF_SLOT, Refusal::Locked);
        }
        // The relay goes there and back: with no room for both, the guard would hold the antenna away from the
        // receiver after the over.
        let left = self.path.relay_left(now_ms() as u32);
        if left < 2 {
            return self.refuse(HF_SLOT, Refusal::RelayMismatch);
        }
        let hang = cwkey::hang_us(left);
        // the antenna from the SI4732 to chip 1's HF path (the relay), before the key-up
        let _ = self.si.mute(true, &mut BusyDelay);
        speaker(false);
        let mut s = Steps::default();
        if self.path.rx(Rx::Bk(Sel::rx(f)), Cause::HfReceiver, now_ms() as u32, &mut s).is_err() {
            let _ = self.si.mute(false, &mut BusyDelay);
            speaker(!self.muted);
            return self.refuse(HF_SLOT, Refusal::RelayMismatch);
        }
        self.run(&s).await;
        crate::chan::RF_STATE.fetch_or(crate::chan::RF_BUSY_KEYED, core::sync::atomic::Ordering::Relaxed);
        crate::tasks::gps::pb10_low_now();
        let a = self.save.activity(now_ms());
        self.apply(a).await;
        self.tune_chip(n ^ 1, None).await;
        self.tuned[n as usize] = Some((HF_SLOT, f));
        self.ldo_on(n);
        self.tx.narrow = true;
        self.tx_take(n);
        // the frequency with the crystal's trim, as every key-up
        let word = self.tx.cal.as_ref().map_or(f, |c| c.tx_word(f));
        let tune = bk4829::VernierTune { freq_word: word, reg3b: self.tx.reg3b[n as usize], error_mhz: 0 };
        radio_chip::tx_vernier_setup(&mut self.chip(n), tune);
        self.rx_set[n as usize] = None;
        self.tx.data = Some(req.power);
        self.tx.pa = 0; // the key-up's own ramp leaves the PA off: the first element raises it
        self.tx.fault = false;
        self.tx_shows(false, HF_SLOT, None, 0);
        (self.tx.slot, self.tx.dialled) = (HF_SLOT, true);
        let bias = if req.power == 2 { 0x7F } else { 0x57 };
        let keyer = Keyer::new(kind, wpm, first, hang, 0);
        self.cwtx = Some(CwRun { chip: n, tune, due: 0, keyer, pa, bias, len: len.min(cwkey::TEXT as u8), up: false, on: false, check: 0 });
        let mut st = Steps::default();
        if let Err(r) = self.tx.seq.key(&req, &mut self.path, now_ms() as u32, &mut st) {
            self.unkeyed();
            self.cw_receive().await;
            return self.refuse(HF_SLOT, r);
        }
        if !self.key_run(&st).await {
            self.unkeyed();
            self.cw_receive().await;
            return self.refuse(HF_SLOT, Refusal::Locked);
        }
        self.chip(n).write(bk4829::reg::PA, PA_OFF);
        self.live.tx.keyed = true;
        self.tx.chip = Some(n);
        speaker(true); // the sidetone (the SI4732 stays muted)
        let now = Instant::now().as_micros();
        if let Some(c) = &mut self.cwtx {
            (c.keyer, c.due, c.up) = (Keyer::new(kind, wpm, first, hang, now), now, true);
        }
        log(b"cw tx khz ", f / 100);
    }

    /// The tick while an over runs: the elements due in the next [`TURN_US`], on time.
    pub(super) async fn cw_step(&mut self) {
        let start = Instant::now().as_micros();
        loop {
            let now = Instant::now().as_micros();
            let ms = now_ms() as u32;
            let Some(c) = self.cwtx.as_mut().filter(|c| c.up) else { return };
            if ms.wrapping_sub(c.check) >= 50 {
                c.check = ms;
                self.tx_tick(ms).await;
                if self.path.keyed().is_none() {
                    self.unkeyed(); // the sequencer took it down (`tx_tick` has said why)
                    return self.cw_receive().await;
                }
                continue;
            }
            let hand = tx::ptt_pressed();
            let keys = if hand & ferrite_radio::ptt::PTT_A != 0 { cwkey::DOT } else { 0 } | if hand & !ferrite_radio::ptt::PTT_A != 0 { cwkey::DASH } else { 0 };
            if now < c.due {
                if c.due >= start + TURN_US {
                    return;
                }
                Timer::at(Instant::from_micros(c.due)).await;
                continue;
            }
            let s = c.keyer.step(now, keys, &self.cw_text[..c.len as usize]);
            c.due = s.due;
            let turn = (s.on != c.on).then_some((s.on, c.chip, c.pa, c.bias));
            c.on = s.on;
            if let Some((on, chip, pa, bias)) = turn {
                self.cw_edge(on, chip, pa, bias).await;
            }
            if s.done {
                return self.cw_off().await;
            }
            if now >= start + TURN_US {
                return;
            }
        }
    }

    /// The carrier up or down over [`RAMP`], with the sidetone.
    async fn cw_edge(&mut self, on: bool, chip: u8, pa: u8, bias: u16) {
        if on {
            self.chip(chip).write(bk4829::reg::PA, bias);
            crate::hal::tone::start(SIDETONE_HZ, self.beep_level);
        }
        for k in 0..RAMP.len() {
            let r = if on { RAMP[k] } else { RAMP.len().checked_sub(k + 2).map_or(0, |i| RAMP[i]) };
            crate::hal::pa::set((u16::from(pa) * r >> 8).min(255) as u8);
            Timer::after_millis(1).await;
        }
        if !on {
            self.chip(chip).write(bk4829::reg::PA, PA_OFF);
            crate::hal::tone::stop();
        }
    }

    /// Off the air (the end of an over, or the screen's stop), and receive back.
    pub(super) async fn cw_off(&mut self) {
        if self.cwtx.is_none() {
            return;
        }
        self.cw_cut().await;
        self.cw_receive().await;
    }

    /// Off the air, nothing received yet.
    pub(super) async fn cw_cut(&mut self) {
        let Some((on, chip, pa, bias)) = self.cwtx.as_mut().map(|c| (core::mem::take(&mut c.on), c.chip, c.pa, c.bias)) else { return };
        if on {
            self.cw_edge(false, chip, pa, bias).await;
        }
        let mut st = Steps::default();
        let cfg = self.tx_cfg();
        self.tx.seq.cut(&cfg, &mut self.path, now_ms() as u32, &mut st);
        self.run(&st).await;
        self.unkeyed();
        self.hf_resume = false;
    }

    /// Called by [`Radio::unkeyed`] on every way off the air.
    pub(super) fn cw_on_unkey(&mut self) {
        if self.cwtx.take().is_some() {
            crate::hal::tone::stop();
            speaker(false);
        }
    }

    /// The antenna back on the SI4732, still tuned with its patch in.
    async fn cw_receive(&mut self) {
        self.hf_resume = false;
        for n in 0..2 {
            self.tune_chip(n, None).await;
        }
        let mut s = Steps::default();
        let _ = self.path.rx(Rx::Si, Cause::HfReceiver, now_ms() as u32, &mut s);
        self.run(&s).await;
        si_input(SiMode::Ssb);
        let _ = self.si.mute(false, &mut BusyDelay);
        speaker(!self.muted);
        self.hf_poll();
    }
}
