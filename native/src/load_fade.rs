use eldenring::cs::{CSFade, CSNowLoadingHelper, GameMan};
use fromsoftware_shared::FromStatic;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct LoadFade {
    counter: Option<i32>,
    pending: Option<Instant>,
}

impl LoadFade {
    pub fn tick(&mut self, game: &GameMan) {
        let Ok(loader) = (unsafe { CSNowLoadingHelper::instance() }) else {
            *self = Self::default();
            return;
        };
        let count = loader.menu_load_counter;
        if game.save_slot < 0 || count <= 0 {
            self.counter = Some(count);
            self.pending = None;
            return;
        }
        if self
            .counter
            .replace(count)
            .is_some_and(|last| last != count)
        {
            self.pending = Some(Instant::now());
        }
        let Some(start) = self.pending else { return };
        if start.elapsed() > Duration::from_secs(30) {
            self.pending = None;
            return;
        }
        let Ok(fade) = (unsafe { CSFade::instance_mut() }) else {
            return;
        };
        let p = &mut fade.fade_plates[2];
        // Consume only the first reveal after a loading screen, never a later cutscene.
        if p.current_color.a == 1.0 && p.end_color.a == 1.0 {
            return;
        }
        self.pending = None;
        if game.warp_requested
            || !p.title.iter().copied().eq("InGame\0\0".encode_utf16())
            || p.start_color.a != 1.0
            || p.end_color.a != 0.0
            || p.fade_duration.time != 0.5
            || !(0.40..=0.5).contains(&p.fade_timer.time)
        {
            return;
        }
        // Keep the interpolation ratio intact.
        p.fade_timer.time *= 0.75;
        p.fade_duration.time *= 0.75;
        #[cfg(feature = "live-test")]
        crate::log(format!(
            "LIVE_FADE count={count} reveal=0.375 remaining={:.3}",
            p.fade_timer.time
        ));
    }
}
