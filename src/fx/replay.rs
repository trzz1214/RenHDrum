//! Replay of `FX,` trace lines (plan 186): rebuilds the mixed sample stream on the 5 ms grid.
//! Game samples are not in the trace, so the replay is fx only (game = silent).

use super::Fx;
use crate::ffi::RenHdSideSample;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FxEvent {
    Play {
        kind: u32,
        strength: f32,
        pan: f32,
        front: f32,
    },
    Loop {
        kind: u32,
        level: f32,
        pan: f32,
    },
    State {
        flags: u32,
    },
    Grab {
        on: bool,
        level: f32,
    },
    /// Output record (a trigger pulse the host took); ignored by the replay.
    Pulse {
        side: u8,
        level: f32,
    },
}

/// Reads every `FX,` line of a trace CSV text; other lines and broken lines are skipped.
/// Returns (time in ms, event) in file order.
pub fn parse_fx_lines(text: &str) -> Vec<(u32, FxEvent)> {
    text.lines().filter_map(parse_line).collect()
}

fn parse_line(line: &str) -> Option<(u32, FxEvent)> {
    let mut it = line.trim().split(',');
    if it.next()? != "FX" {
        return None;
    }
    let ms = u32::try_from(it.next()?.parse::<i64>().ok()? / 1000).ok()?;
    let ev = it.next()?;
    let a: Vec<&str> = it.collect();
    let f = |i: usize| a.get(i)?.parse::<f32>().ok();
    let u = |i: usize| a.get(i)?.parse::<u32>().ok();
    let e = match ev {
        "play" => FxEvent::Play {
            kind: u(0)?,
            strength: f(1)?,
            pan: f(2)?,
            front: f(3)?,
        },
        "loop" => FxEvent::Loop {
            kind: u(0)?,
            level: f(1)?,
            pan: f(2)?,
        },
        "state" => FxEvent::State { flags: u(0)? },
        "grab" => FxEvent::Grab {
            on: u(0)? != 0,
            level: f(1)?,
        },
        "pulse" => FxEvent::Pulse {
            side: u(0)? as u8,
            level: f(1)?,
        },
        _ => return None,
    };
    Some((ms, e))
}

/// Replays events (sorted by time) and mixes every 5 ms from the first event to `tail_ms` after the last.
/// Returns (ms, left, right) per step.
pub fn replay(
    family: i32,
    events: &[(u32, FxEvent)],
    tail_ms: u32,
) -> Vec<(u32, RenHdSideSample, RenHdSideSample)> {
    let (Some(first), Some(last)) = (events.first(), events.last()) else {
        return Vec::new();
    };
    let mut fx = Fx::new(family);
    let mut out = Vec::new();
    let mut i = 0;
    let mut t = first.0;
    while t <= last.0.saturating_add(tail_ms) {
        while i < events.len() && events[i].0 <= t {
            let now = events[i].0;
            match events[i].1 {
                FxEvent::Play {
                    kind,
                    strength,
                    pan,
                    front,
                } => {
                    let _ = fx.play(kind, strength, pan, front, now);
                }
                FxEvent::Loop { kind, level, pan } => {
                    let _ = fx.loop_set(kind, level, pan, now);
                }
                FxEvent::State { flags } => fx.state(flags, now),
                FxEvent::Grab { on, level } => {
                    fx.grab(on, level, now);
                }
                FxEvent::Pulse { .. } => {}
            }
            i += 1;
        }
        let (l, r) = fx.mix(t, None, None);
        out.push((t, l, r));
        t += 5;
    }
    out
}
