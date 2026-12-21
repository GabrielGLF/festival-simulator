//! Optional short-time master-output analysis. Decorative only: this data
//! never creates beat/cue IDs, a drop, or a structural blackout.
use serde::{Deserialize, Deserializer};

const MAX_AGE_MS: f64 = 180.0;

#[derive(Clone, Copy, Debug, Deserialize)]
pub(crate) struct AudioDetail {
    bands: [f32; 8],
    transients: [f32; 8],
    wave: [f32; 16],
    pub level: f32,
    pub silence: bool,
    sample_age_ms: f64,
}

// Malformed extensions must not prevent old clocks, decks and cues from loading.
// The extension parses only on new bridge packets, never during drawing.
pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<AudioDetail>, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(AudioDetail::deserialize(value).ok())
}

impl AudioDetail {
    pub(crate) fn fresh(mut self, packet: Option<f64>, wall_now: f64) -> Option<(Self, f32)> {
        // Browser and bridge run on the same machine. The native build has no
        // JS wall clock; it can still honor the capture age and local deadline.
        let wire_age = if wall_now > 0.0 {
            let stamp = packet.filter(|stamp| stamp.is_finite() && *stamp > 0.0)?;
            let age = (wall_now - stamp) * 1000.0;
            if age < -50.0 {
                return None;
            }
            age.max(0.0)
        } else {
            0.0
        };
        let elapsed = self.sample_age_ms + wire_age;
        if !self.sample_age_ms.is_finite()
            || self.sample_age_ms < 0.0
            || !(0.0..MAX_AGE_MS).contains(&elapsed)
        {
            return None;
        }
        for v in self
            .bands
            .iter_mut()
            .chain(self.transients.iter_mut())
            .chain(self.wave.iter_mut())
            .chain(std::iter::once(&mut self.level))
        {
            if !v.is_finite() {
                return None;
            }
            *v = v.clamp(0.0, 1.0);
        }
        Some((self, ((MAX_AGE_MS - elapsed) * 0.001) as f32))
    }

    pub(crate) fn band(&self, band: usize) -> f32 {
        if self.silence {
            0.0
        } else {
            (self.bands[band] + 0.17 * self.transients[band]).clamp(0.0, 1.0)
        }
    }

    pub(crate) fn transient(&self, band: usize) -> f32 {
        if self.silence { 0.0 } else { self.transients[band] }
    }

    pub(crate) fn envelope(&self, unit: f32) -> f32 {
        if self.silence {
            return 0.0;
        }
        let x = unit.clamp(0.0, 1.0) * 15.0;
        let i = x as usize;
        self.wave[i] + (self.wave[(i + 1).min(15)] - self.wave[i]) * x.fract()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> AudioDetail {
        AudioDetail {
            bands: [0.2, 0.9, 0.15, 0.4, 0.2, 0.01, 0.03, 0.8],
            transients: [0.0, 1.2, 0.0, 0.2, 0.0, 0.0, 0.0, 0.1],
            wave: std::array::from_fn(|i| i as f32 / 15.0),
            level: 0.4,
            silence: false,
            sample_age_ms: 15.0,
        }
    }

    #[test]
    fn age_combines_capture_and_delivery() {
        let (fresh, remaining) = fixture().fresh(Some(100.0), 100.03).unwrap();
        assert!((remaining - 0.135).abs() < 0.001);
        assert_eq!(fresh.band(1), 1.0);
        assert!(fixture().fresh(Some(100.0), 100.2).is_none());
        assert!(fixture().fresh(Some(101.0), 100.0).is_none());
        assert!(fixture().fresh(None, 100.0).is_none());
    }

    #[test]
    fn envelope_preserves_shape_and_silence_overrides_residual_energy() {
        let (mut fresh, _) = fixture().fresh(None, 0.0).unwrap();
        assert_eq!(fresh.envelope(0.0), 0.0);
        assert_eq!(fresh.envelope(1.0), 1.0);
        assert!((fresh.envelope(0.5) - 0.5).abs() < 0.001);
        fresh.silence = true;
        assert_eq!(fresh.envelope(1.0), 0.0);
        assert_eq!(fresh.band(1), 0.0);
        assert_eq!(fresh.transient(1), 0.0);
    }

    #[test]
    fn malformed_optional_payload_only_disables_the_extension() {
        #[derive(Deserialize)]
        struct Packet {
            playing: bool,
            #[serde(default, deserialize_with = "deserialize")]
            detail: Option<AudioDetail>,
        }
        for json in [
            r#"{"playing":true}"#,
            r#"{"playing":true,"detail":null}"#,
            r#"{"playing":true,"detail":{"bands":[1]}}"#,
        ] {
            let packet = serde_json::from_str::<Packet>(json).unwrap();
            assert!(packet.playing && packet.detail.is_none());
        }
    }
}
