//! The band scope and the home strip.

use super::*;

impl Radio {
    /// SCOPE-4, SCOPE-13: the scope on (the centre's chip sweeps, the other sleeps, the relay stays) or off (the
    /// engines retune on the next tick).
    pub(super) async fn scope(&mut self, centre: Freq10, step: u16, on: bool) {
        self.bcast_audio(now_ms() as u32, false); // the speaker off, or the broadcast's alone (MODE-5)
        if !on {
            self.sweep_hold.clear();
            self.tuned = [None; 2];
            for n in 0..2u8 {
                if self.has(n) {
                    self.chip(n).af_out(AfOut::Mute);
                }
            }
            self.scope = None;
            self.live.mode = ModeLive::Off;
            log(b"scope ", 0);
            return;
        }
        let chip = Sel::rx(centre).chip();
        let (n, tenths, strip) = self.scope_cfg;
        let home = strip.then_some(self.active);
        let n = n.clamp(1, ferrite_core::msg::SCOPE_BARS as u8);
        // The points already measured stay at their own frequencies when the centre moves (from Dipole, Mariano Dupont):
        // the sweep goes on from the edge the move uncovered, and the chip isn't set up again.
        let keep = self.scope.as_ref().filter(|sc| {
            sc.step == step as Freq10 && sc.n == n && sc.chip == chip && sc.home == home && Sel::rx(sc.centre).relay() == Sel::rx(centre).relay()
        });
        let mut last = keep.map_or([0; ferrite_core::msg::SCOPE_BARS], |sc| sc.last);
        let mut bars = match (&self.live.mode, keep) {
            (ModeLive::Scope { bars, .. }, Some(_)) => *bars,
            _ => last,
        };
        let shifted = keep.and_then(|sc| {
            ferrite_core::scopepan::shift(&mut last[..n as usize], sc.centre, centre, step as Freq10);
            ferrite_core::scopepan::shift(&mut bars[..n as usize], sc.centre, centre, step as Freq10)
        });
        let sweeps = keep.filter(|_| shifted.is_some()).map_or(0, |sc| sc.sweeps);
        let continuing = home.is_none()
            && shifted.is_some()
            && keep.is_some_and(|sc| sc.listen == 0 && Sel::rx(sc.centre) == Sel::rx(centre));
        self.scope = Some(ScopeRun {
            chip,
            centre,
            step: step as Freq10,
            n,
            dwell_us: tenths.max(1) as u32 * 100,
            walk: ferrite_core::scopepan::Pass::new(n, shifted),
            last,
            sweeps,
            started: now_ms() as u32,
            listen: 0,
            mode: 0,
            home,
            look: 0,
            since: 0,
            closed: 0,
        });
        self.live.mode = ModeLive::Scope { centre, bars, n, sweeps, listen: 0, open: false };
        if continuing {
            // the chip is sweeping this path already: the move is only its next point (the input hold stays too)
            self.scope_point();
            return;
        }
        self.sweep_hold.clear();
        self.tuned = [None; 2];
        if self.has(1 - chip) {
            self.tune_chip(1 - chip, None).await;
        }
        // The chip's full receive setup once on the centre (filter, demod, squelch), muted; the path asked for with
        // Cause::Auto, so the relay never moves (SCOPE-5). The strip's is its slot's own (tone, squelch level).
        self.tune_chip(chip, Some((home.unwrap_or(SCOPE_SLOT), centre))).await;
        self.chip(chip).af_out(AfOut::Mute);
        self.select_rx(centre, Cause::Auto).await;
        self.scope_point();
        log(b"scope points ", n as u32);
    }

    /// SCOPE-11: listen on `freq` with the scope's mode (the path set first); 0 goes back to sweeping.
    pub(super) async fn scope_listen(&mut self, freq: Freq10, mode: u8) {
        let Some(sc) = self.scope.as_mut() else { return };
        (sc.listen, sc.mode) = (freq, mode);
        let chip = sc.chip;
        let back = sc.centre;
        self.tuned[chip as usize] = None;
        self.tune_chip(chip, Some((SCOPE_SLOT, if freq != 0 { freq } else { back }))).await;
        self.chip(chip).af_out(AfOut::Mute);
        self.open_delay(chip, false); // SQL-17: listening is ordinary receive
        if freq != 0 {
            self.select_rx(freq, Cause::Auto).await;
        } else {
            speaker(false);
            self.scope_point();
        }
    }

    /// The frequency of point `i`, or None when it needs the other chip or relay state (SCOPE-5) or no chip
    /// receives it.
    fn scope_freq(sc: &ScopeRun, i: u8) -> Option<Freq10> {
        let low = sc.centre as i64 - sc.step as i64 * sc.n as i64 / 2;
        let f = low + sc.step as i64 * i as i64;
        let f = Freq10::try_from(f).ok()?;
        let (here, centre) = (Sel::rx(f), Sel::rx(sc.centre));
        (here.chip() == centre.chip() && here.relay() == centre.relay() && freq::receivable(f)).then_some(f)
    }

    /// Tune the scope's chip to its current point: stock's per-point sequence, frequency then the REG_30 retune.
    pub(super) fn scope_point(&mut self) {
        let Some(sc) = self.scope.as_ref() else { return };
        if let Some(f) = Self::scope_freq(sc, sc.walk.at) {
            let chip = sc.chip;
            let w = self.sqcal.rx_word(f); // CAL-12
            let bk = self.chip(chip);
            bk.set_freq(w * 10);
            bk.rx_on();
        }
    }

    /// The scope's tick: while listening, the squelch decides the audio; while sweeping, the point tuned at the
    /// last wait is read (after the dwell) and the next is tuned. Each sweep's time goes to the bring-up log.
    /// In slow flash (memory.x): once a point, at least 2 ms apart; the chip's writes it calls stay fast.
    #[inline(never)]
    pub(super) fn scope_tick(&mut self, now: u32) {
        let Some(mut sc) = self.scope.take() else { return };
        let chip = sc.chip;
        // SQL-9.4: a latched or held monitor on the strip's slot holds it there, open, as on home without the strip
        // (it was ignored: monitor worked only once a menu stopped the strip). Not while the slot is muted or off.
        // SQL-13.2: level 0 likewise (always open: the strip stays on the slot, as on home without it).
        let silenced = |s: u8| (self.user_mute | self.user_off) & 1 << s != 0;
        let monitored = sc.home.is_some_and(|s| self.monitor & 1 << s != 0 && !silenced(s));
        let held = sc.home.is_some_and(|s| ferrite_core::softsq::strip_held(self.monitor & 1 << s != 0, self.slots[s as usize % SLOTS].sq, silenced(s)));
        if sc.listen != 0 {
            let bk = self.chip(chip);
            let (st, rssi) = (bk.status(), bk.rssi_dbm());
            let open = st.squelch_open || held;
            let mut heard = open;
            if let Some(s) = sc.home {
                // MODE-5: the strip held on its slot's frequency: that slot's tone and quick mute (HOME-15) decide
                // the audio, its card shows it; HOLD_CLOSED closed polls and the sweep goes on where it was.
                let i = s as usize % SLOTS;
                // SQL-13.2: level 0 holds the strip here (in `held`), open, its tone still deciding the audio
                heard = monitored || self.slots[i].toned(open, &st) && self.user_mute & 1 << s == 0;
                sc.closed = if open { 0 } else { sc.closed + 1 };
                if sc.closed >= HOLD_CLOSED {
                    sc.listen = 0;
                }
                let l = &mut self.live.slots[i];
                // SQL-12.4: home's meter shows the level while open or monitored, else empty; the squelch screen
                // reads `rssi_raw`, the level as read (SQL-12.1). Level 0 is in `open`.
                let shown = if open || monitored { rssi } else { rssi.min(-121) };
                (l.squelch_open, l.rssi, l.rssi_raw) = (open, shown, rssi);
                l.carrier = st.squelch_open; // SQL-13.1: the chip's own decision
            }
            self.chip(chip).af_out(if heard { AfOut::Normal } else { AfOut::Mute });
            self.bcast_audio(now, heard); // BCR-24: a call heard mutes the broadcast, which returns 2 s after
            if let ModeLive::Scope { listen, open: o, .. } = &mut self.live.mode {
                (*listen, *o) = (sc.listen, open);
            }
            let back = sc.listen == 0;
            self.scope = Some(sc);
            if back {
                self.scope_point();
            }
            return;
        }
        self.bcast_audio(now, false); // the broadcast's 2 s return after a hold (BCR-24)
        if self.sweep_hold.held(now) {
            self.scope = Some(sc);
            return; // SCOPE-14: the UI first
        }
        if sc.look > 0 {
            // MODE-5: the strip on its slot's own frequency: a carrier there holds the sweep.
            sc.look -= 1;
            let back = if held || self.chip(chip).status().squelch_open {
                (sc.listen, sc.closed, sc.look) = (self.slots[sc.home.unwrap_or(0) as usize % SLOTS].rx_freq(), 0, 0);
                self.open_delay(chip, false); // SQL-17: held on the call, ordinary receive
                false
            } else {
                sc.look == 0
            };
            self.scope = Some(sc);
            if back {
                self.scope_point();
            }
            return;
        }
        let i = sc.walk.at as usize;
        let valid = Self::scope_freq(&sc, sc.walk.at).is_some();
        // an empty register (the receiver restarting) is no reading: the point keeps what it had
        let reading = valid.then(|| ferrite_core::scopepan::bk_reading(self.chip(chip).rssi(), sc.last[i])).flatten();
        if let ModeLive::Scope { bars, listen, open, .. } = &mut self.live.mode {
            if let Some((level, bar)) = reading {
                (sc.last[i], bars[i]) = (level, bar);
            } else if !valid {
                (sc.last[i], bars[i]) = (0, 0);
            }
            (*listen, *open) = (0, false);
        }
        if sc.walk.advance(sc.n) {
            sc.sweeps = sc.sweeps.wrapping_add(1);
            if let ModeLive::Scope { sweeps, .. } = &mut self.live.mode {
                *sweeps = sc.sweeps;
            }
            log(b"scope sweep ms ", now.wrapping_sub(sc.started));
            sc.started = now;
        }
        if let Some(s) = sc.home {
            sc.since += 1;
            if sc.since >= LOOK_EVERY || held {
                // MODE-5: back to the slot's own frequency for a look, then on from the next point.
                (sc.since, sc.look) = (0, LOOK_WAITS);
                let f = self.slots[s as usize % SLOTS].rx_freq();
                self.scope = Some(sc);
                self.open_delay(chip, true); // SQL-17: the look hears a carrier at once
                let w = self.sqcal.rx_word(f); // CAL-12
                let bk = self.chip(chip);
                bk.set_freq(w * 10);
                bk.rx_on();
                return;
            }
        }
        self.scope = Some(sc);
        self.scope_point();
    }
}
