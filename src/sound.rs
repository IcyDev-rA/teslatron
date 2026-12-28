use web_sys::{AudioContext, AudioContextState, BiquadFilterType, OscillatorType};

use crate::config::PowerUpType;
use crate::rng::Rng;

pub struct SoundEngine {
    ctx: Option<AudioContext>,
    pub enabled: bool,
    volume: f32,
    rng: Rng,
}

impl SoundEngine {
    pub fn new(enabled: bool) -> Self {
        Self {
            ctx: None,
            enabled,
            volume: 0.28,
            rng: Rng::from_entropy(),
        }
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if let Some(ref ctx) = self.ctx {
            if enabled {
                if ctx.state() == AudioContextState::Suspended {
                    let _ = ctx.resume();
                }
            } else if ctx.state() == AudioContextState::Running {
                let _ = ctx.suspend();
            }
        }
    }

    fn ensure_ctx(&mut self) -> Option<&AudioContext> {
        if !self.enabled {
            return None;
        }
        if self.ctx.is_none() {
            self.ctx = AudioContext::new().ok();
        }
        if let Some(ref ctx) = self.ctx {
            if ctx.state() == AudioContextState::Suspended {
                let _ = ctx.resume();
            }
        }
        self.ctx.as_ref()
    }

    pub fn play_bomb_plant(&mut self) {
        let vol = self.volume;
        let Some(ctx) = self.ensure_ctx() else { return };
        let now = ctx.current_time();
        let (Ok(osc), Ok(gain)) = (ctx.create_oscillator(), ctx.create_gain()) else { return };
        osc.set_type(OscillatorType::Triangle);
        let _ = osc.frequency().set_value_at_time(190.0, now);
        let _ = osc.frequency().exponential_ramp_to_value_at_time(72.0, now + 0.11);
        let _ = gain.gain().set_value_at_time(vol * 0.85, now);
        let _ = gain.gain().exponential_ramp_to_value_at_time(0.001, now + 0.12);
        let _ = osc.connect_with_audio_node(&gain);
        let _ = gain.connect_with_audio_node(&ctx.destination());
        let _ = osc.start_with_when(now);
        let _ = osc.stop_with_when(now + 0.125);
    }

    pub fn play_explosion(&mut self, range: u8) {
        let vol = self.volume;
        let dur = (0.24 + (range as f64) * 0.025).min(0.42);
        // Generate noise directly at the AudioContext sample rate in one buffer
        let mut rng_copy = self.rng.clone();
        let Some(ctx) = self.ensure_ctx() else { return };
        let now = ctx.current_time();
        let sr = ctx.sample_rate();
        if !now.is_finite() || !sr.is_finite() || sr <= 0.0 {
            return;
        }
        let buf_len = (((sr as f64) * dur) as usize).clamp(1, 192_000);

        if let (Ok(buf), Ok(src), Ok(filter), Ok(ngain)) = (
            ctx.create_buffer(1, buf_len as u32, sr),
            ctx.create_buffer_source(),
            ctx.create_biquad_filter(),
            ctx.create_gain(),
        ) {
            let mut channel = Vec::with_capacity(buf_len);
            let denom = buf_len as f64;
            for i in 0..buf_len {
                let env = (1.0 - (i as f64) / denom).powf(1.4) as f32;
                let crackle = if i % 19 < 3 { 1.4 } else { 0.7 };
                channel.push((rng_copy.next_f64() as f32 * 2.0 - 1.0) * env * crackle);
            }
            let _ = buf.copy_to_channel(&channel, 0);
            src.set_buffer(Some(&buf));

            filter.set_type(BiquadFilterType::Bandpass);
            let _ = filter.frequency().set_value_at_time(1400.0, now);
            let _ = filter.frequency().exponential_ramp_to_value_at_time(220.0, now + dur);
            let _ = filter.q().set_value_at_time(1.2, now);

            let _ = ngain.gain().set_value_at_time(vol * 0.9, now);
            let _ = ngain.gain().exponential_ramp_to_value_at_time(0.001, now + dur);

            let _ = src.connect_with_audio_node(&filter);
            let _ = filter.connect_with_audio_node(&ngain);
            let _ = ngain.connect_with_audio_node(&ctx.destination());
            let _ = src.start_with_when(now);
        }

        if let (Ok(osc), Ok(ogain)) = (ctx.create_oscillator(), ctx.create_gain()) {
            osc.set_type(OscillatorType::Sawtooth);
            let _ = osc.frequency().set_value_at_time(260.0, now);
            let _ = osc.frequency().exponential_ramp_to_value_at_time(48.0, now + dur * 0.85);
            let _ = ogain.gain().set_value_at_time(vol * 0.55, now);
            let _ = ogain.gain().exponential_ramp_to_value_at_time(0.001, now + dur * 0.85);
            let _ = osc.connect_with_audio_node(&ogain);
            let _ = ogain.connect_with_audio_node(&ctx.destination());
            let _ = osc.start_with_when(now);
            let _ = osc.stop_with_when(now + dur);
        }
        self.rng = rng_copy;
    }

    pub fn play_powerup(&mut self, kind: PowerUpType) {
        let vol = self.volume;
        let Some(ctx) = self.ensure_ctx() else { return };
        let now = ctx.current_time();
        let notes: &[f32] = match kind {
            PowerUpType::Heart => &[523.25, 659.25, 783.99, 1046.5],
            PowerUpType::Boot => &[440.0, 587.33, 880.0],
            _ => &[392.0, 523.25, 783.99],
        };
        for (idx, &freq) in notes.iter().enumerate() {
            let (Ok(osc), Ok(gain)) = (ctx.create_oscillator(), ctx.create_gain()) else { continue };
            let t = now + (idx as f64) * 0.055;
            osc.set_type(OscillatorType::Square);
            let _ = osc.frequency().set_value_at_time(freq, t);
            let _ = gain.gain().set_value_at_time(vol * 0.32, t);
            let _ = gain.gain().exponential_ramp_to_value_at_time(0.001, t + 0.11);
            let _ = osc.connect_with_audio_node(&gain);
            let _ = gain.connect_with_audio_node(&ctx.destination());
            let _ = osc.start_with_when(t);
            let _ = osc.stop_with_when(t + 0.12);
        }
    }

    pub fn play_damage(&mut self) {
        let vol = self.volume;
        let Some(ctx) = self.ensure_ctx() else { return };
        let now = ctx.current_time();
        if let (Ok(osc), Ok(gain)) = (ctx.create_oscillator(), ctx.create_gain()) {
            osc.set_type(OscillatorType::Sawtooth);
            let _ = osc.frequency().set_value_at_time(340.0, now);
            let _ = osc.frequency().linear_ramp_to_value_at_time(110.0, now + 0.22);
            let _ = gain.gain().set_value_at_time(vol * 0.56, now);
            let _ = gain.gain().exponential_ramp_to_value_at_time(0.001, now + 0.24);
            let _ = osc.connect_with_audio_node(&gain);
            let _ = gain.connect_with_audio_node(&ctx.destination());
            let _ = osc.start_with_when(now);
            let _ = osc.stop_with_when(now + 0.25);
        }
        // Crisp high-voltage crackle harmonic so stun-lock resets pop cleanly
        if let (Ok(osc), Ok(gain)) = (ctx.create_oscillator(), ctx.create_gain()) {
            osc.set_type(OscillatorType::Square);
            let _ = osc.frequency().set_value_at_time(760.0, now);
            let _ = osc.frequency().exponential_ramp_to_value_at_time(210.0, now + 0.10);
            let _ = gain.gain().set_value_at_time(vol * 0.22, now);
            let _ = gain.gain().exponential_ramp_to_value_at_time(0.001, now + 0.11);
            let _ = osc.connect_with_audio_node(&gain);
            let _ = gain.connect_with_audio_node(&ctx.destination());
            let _ = osc.start_with_when(now);
            let _ = osc.stop_with_when(now + 0.115);
        }
    }

    pub fn play_elimination(&mut self) {
        let vol = self.volume;
        let Some(ctx) = self.ensure_ctx() else { return };
        let now = ctx.current_time();
        for (idx, &freq) in [330.0f32, 277.18, 220.0, 146.83].iter().enumerate() {
            let (Ok(osc), Ok(gain)) = (ctx.create_oscillator(), ctx.create_gain()) else { continue };
            let t = now + (idx as f64) * 0.085;
            osc.set_type(OscillatorType::Sawtooth);
            let _ = osc.frequency().set_value_at_time(freq, t);
            let _ = gain.gain().set_value_at_time(vol * 0.42, t);
            let _ = gain.gain().exponential_ramp_to_value_at_time(0.001, t + 0.14);
            let _ = osc.connect_with_audio_node(&gain);
            let _ = gain.connect_with_audio_node(&ctx.destination());
            let _ = osc.start_with_when(t);
            let _ = osc.stop_with_when(t + 0.15);
        }
    }

    pub fn play_countdown(&mut self, is_go: bool) {
        let vol = self.volume;
        let Some(ctx) = self.ensure_ctx() else { return };
        let now = ctx.current_time();
        let (Ok(osc), Ok(gain)) = (ctx.create_oscillator(), ctx.create_gain()) else { return };
        osc.set_type(if is_go { OscillatorType::Triangle } else { OscillatorType::Square });
        let _ = osc.frequency().set_value_at_time(if is_go { 880.0 } else { 440.0 }, now);
        if is_go {
            let _ = osc.frequency().set_value_at_time(1174.66, now + 0.08);
        }
        let _ = gain.gain().set_value_at_time(vol * if is_go { 0.55 } else { 0.3 }, now);
        let _ = gain.gain().exponential_ramp_to_value_at_time(0.001, now + if is_go { 0.28 } else { 0.12 });
        let _ = osc.connect_with_audio_node(&gain);
        let _ = gain.connect_with_audio_node(&ctx.destination());
        let _ = osc.start_with_when(now);
        let _ = osc.stop_with_when(now + if is_go { 0.3 } else { 0.13 });
    }

    pub fn play_victory(&mut self) {
        let vol = self.volume;
        let Some(ctx) = self.ensure_ctx() else { return };
        let now = ctx.current_time();
        let notes: [(f32, f64, f64); 4] = [
            (523.25, 0.0, 0.12),
            (659.25, 0.12, 0.12),
            (783.99, 0.24, 0.12),
            (1046.5, 0.38, 0.36),
        ];
        for (freq, offset, dur) in notes {
            let (Ok(osc), Ok(gain)) = (ctx.create_oscillator(), ctx.create_gain()) else { continue };
            let t = now + offset;
            osc.set_type(OscillatorType::Triangle);
            let _ = osc.frequency().set_value_at_time(freq, t);
            let _ = gain.gain().set_value_at_time(vol * 0.55, t);
            let _ = gain.gain().exponential_ramp_to_value_at_time(0.001, t + dur);
            let _ = osc.connect_with_audio_node(&gain);
            let _ = gain.connect_with_audio_node(&ctx.destination());
            let _ = osc.start_with_when(t);
            let _ = osc.stop_with_when(t + dur + 0.02);
        }
    }

    pub fn play_ui_click(&mut self) {
        let vol = self.volume;
        let Some(ctx) = self.ensure_ctx() else { return };
        let now = ctx.current_time();
        let (Ok(osc), Ok(gain)) = (ctx.create_oscillator(), ctx.create_gain()) else { return };
        osc.set_type(OscillatorType::Sine);
        let _ = osc.frequency().set_value_at_time(620.0, now);
        let _ = osc.frequency().exponential_ramp_to_value_at_time(420.0, now + 0.04);
        let _ = gain.gain().set_value_at_time(vol * 0.2, now);
        let _ = gain.gain().exponential_ramp_to_value_at_time(0.001, now + 0.045);
        let _ = osc.connect_with_audio_node(&gain);
        let _ = gain.connect_with_audio_node(&ctx.destination());
        let _ = osc.start_with_when(now);
        let _ = osc.stop_with_when(now + 0.05);
    }

    pub fn play_chat_pop(&mut self) {
        let vol = self.volume;
        let Some(ctx) = self.ensure_ctx() else { return };
        let now = ctx.current_time();
        let (Ok(osc), Ok(gain)) = (ctx.create_oscillator(), ctx.create_gain()) else { return };
        osc.set_type(OscillatorType::Triangle);
        let _ = osc.frequency().set_value_at_time(520.0, now);
        let _ = osc.frequency().exponential_ramp_to_value_at_time(980.0, now + 0.06);
        let _ = gain.gain().set_value_at_time(vol * 0.28, now);
        let _ = gain.gain().exponential_ramp_to_value_at_time(0.001, now + 0.075);
        let _ = osc.connect_with_audio_node(&gain);
        let _ = gain.connect_with_audio_node(&ctx.destination());
        let _ = osc.start_with_when(now);
        let _ = osc.stop_with_when(now + 0.08);
    }

    pub fn play_pause(&mut self, paused: bool) {
        let vol = self.volume;
        let Some(ctx) = self.ensure_ctx() else { return };
        let now = ctx.current_time();
        let notes: [f32; 2] = if paused { [660.0, 440.0] } else { [440.0, 660.0] };
        for (i, freq) in notes.iter().enumerate() {
            let (Ok(osc), Ok(gain)) = (ctx.create_oscillator(), ctx.create_gain()) else { continue };
            let t = now + (i as f64) * 0.06;
            osc.set_type(OscillatorType::Square);
            let _ = osc.frequency().set_value_at_time(*freq, t);
            let _ = gain.gain().set_value_at_time(vol * 0.22, t);
            let _ = gain.gain().exponential_ramp_to_value_at_time(0.001, t + 0.07);
            let _ = osc.connect_with_audio_node(&gain);
            let _ = gain.connect_with_audio_node(&ctx.destination());
            let _ = osc.start_with_when(t);
            let _ = osc.stop_with_when(t + 0.075);
        }
    }

    pub fn play_sudden_death(&mut self) {
        let vol = self.volume;
        let Some(ctx) = self.ensure_ctx() else { return };
        let now = ctx.current_time();
        for pulse in 0..3 {
            let t = now + (pulse as f64) * 0.22;
            let (Ok(osc), Ok(gain)) = (ctx.create_oscillator(), ctx.create_gain()) else { continue };
            osc.set_type(OscillatorType::Sawtooth);
            let _ = osc.frequency().set_value_at_time(740.0, t);
            let _ = osc.frequency().set_value_at_time(554.37, t + 0.09);
            let _ = gain.gain().set_value_at_time(vol * 0.36, t);
            let _ = gain.gain().exponential_ramp_to_value_at_time(0.001, t + 0.19);
            let _ = osc.connect_with_audio_node(&gain);
            let _ = gain.connect_with_audio_node(&ctx.destination());
            let _ = osc.start_with_when(t);
            let _ = osc.stop_with_when(t + 0.20);
        }
    }

    pub fn play_wall_drop(&mut self) {
        let vol = self.volume;
        let Some(ctx) = self.ensure_ctx() else { return };
        let now = ctx.current_time();
        let (Ok(osc), Ok(gain)) = (ctx.create_oscillator(), ctx.create_gain()) else { return };
        osc.set_type(OscillatorType::Triangle);
        let _ = osc.frequency().set_value_at_time(130.0, now);
        let _ = osc.frequency().exponential_ramp_to_value_at_time(52.0, now + 0.055);
        let _ = gain.gain().set_value_at_time(vol * 0.16, now);
        let _ = gain.gain().exponential_ramp_to_value_at_time(0.001, now + 0.06);
        let _ = osc.connect_with_audio_node(&gain);
        let _ = gain.connect_with_audio_node(&ctx.destination());
        let _ = osc.start_with_when(now);
        let _ = osc.stop_with_when(now + 0.065);
    }

    /// [CUSTOM FEATURE] Punchy thump when a player kicks a bomb down a corridor.
    pub fn play_bomb_kick(&mut self) {
        let vol = self.volume;
        let Some(ctx) = self.ensure_ctx() else { return };
        let now = ctx.current_time();
        let (Ok(osc), Ok(gain)) = (ctx.create_oscillator(), ctx.create_gain()) else { return };
        osc.set_type(OscillatorType::Triangle);
        let _ = osc.frequency().set_value_at_time(260.0, now);
        let _ = osc.frequency().exponential_ramp_to_value_at_time(85.0, now + 0.09);
        let _ = gain.gain().set_value_at_time(vol * 0.45, now);
        let _ = gain.gain().exponential_ramp_to_value_at_time(0.001, now + 0.10);
        let _ = osc.connect_with_audio_node(&gain);
        let _ = gain.connect_with_audio_node(&ctx.destination());
        let _ = osc.start_with_when(now);
        let _ = osc.stop_with_when(now + 0.11);
    }

    /// [CUSTOM FEATURE] Crisp 2-tone retro chime for First Blood / Double KO / Mega KO callouts.
    pub fn play_callout(&mut self) {
        let vol = self.volume;
        let Some(ctx) = self.ensure_ctx() else { return };
        let now = ctx.current_time();
        for (i, freq) in [587.33f32, 880.0f32].iter().enumerate() {
            let (Ok(osc), Ok(gain)) = (ctx.create_oscillator(), ctx.create_gain()) else { continue };
            let t = now + (i as f64) * 0.08;
            osc.set_type(OscillatorType::Square);
            let _ = osc.frequency().set_value_at_time(*freq, t);
            let _ = gain.gain().set_value_at_time(vol * 0.28, t);
            let _ = gain.gain().exponential_ramp_to_value_at_time(0.001, t + 0.16);
            let _ = osc.connect_with_audio_node(&gain);
            let _ = gain.connect_with_audio_node(&ctx.destination());
            let _ = osc.start_with_when(t);
            let _ = osc.stop_with_when(t + 0.17);
        }
    }
}
