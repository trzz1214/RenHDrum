//! Internal tuning file `renhdrum_fx_tuning.json`. Unsupported, not for players.
//! Shape: `{ "THUD": { "gain": 1.2, "ms_scale": 0.8 }, "LOOP_WIND": { "gain": 0.5 } }`.
//! Own tiny parser: the crate has no dependencies and this is a flat two-level object of numbers.

use super::kinds::*;

pub const TUNING_FILE: &str = "renhdrum_fx_tuning.json";

#[derive(Clone, Copy)]
pub struct Tuning {
    pub kind_gain: [f32; FX_KIND_COUNT],
    pub kind_ms: [f32; FX_KIND_COUNT],
    pub loop_gain: [f32; LOOP_COUNT],
    pub loop_ms: [f32; LOOP_COUNT],
}

impl Default for Tuning {
    fn default() -> Self {
        Self {
            kind_gain: [1.0; FX_KIND_COUNT],
            kind_ms: [1.0; FX_KIND_COUNT],
            loop_gain: [1.0; LOOP_COUNT],
            loop_ms: [1.0; LOOP_COUNT],
        }
    }
}

struct P<'a> {
    s: &'a [u8],
    i: usize,
}

impl P<'_> {
    fn ws(&mut self) {
        while self.s.get(self.i).is_some_and(u8::is_ascii_whitespace) {
            self.i += 1;
        }
    }
    fn eat(&mut self, c: u8) -> Option<()> {
        self.ws();
        (self.s.get(self.i) == Some(&c)).then(|| self.i += 1)
    }
    fn peek(&mut self, c: u8) -> bool {
        self.ws();
        self.s.get(self.i) == Some(&c)
    }
    fn string(&mut self) -> Option<&str> {
        self.eat(b'"')?;
        let st = self.i;
        while *self.s.get(self.i)? != b'"' {
            self.i += 1;
        }
        self.i += 1;
        std::str::from_utf8(&self.s[st..self.i - 1]).ok()
    }
    fn number(&mut self) -> Option<f32> {
        self.ws();
        let st = self.i;
        while self
            .s
            .get(self.i)
            .is_some_and(|c| c.is_ascii_digit() || b"+-.eE".contains(c))
        {
            self.i += 1;
        }
        std::str::from_utf8(&self.s[st..self.i])
            .ok()?
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite())
    }
}

/// None = broken file (caller keeps the old values). Unknown names and keys are ignored.
pub fn parse(text: &str) -> Option<Tuning> {
    let mut t = Tuning::default();
    let mut p = P {
        s: text.as_bytes(),
        i: 0,
    };
    p.eat(b'{')?;
    if !p.peek(b'}') {
        loop {
            let name = p.string()?.to_owned();
            p.eat(b':')?;
            p.eat(b'{')?;
            // Loops are named `LOOP_<NAME>` (HEARTBEAT is both a kind and a loop).
            let ki = KIND_NAMES
                .iter()
                .position(|n| n.eq_ignore_ascii_case(&name));
            let li = name
                .get(..5)
                .filter(|h| h.eq_ignore_ascii_case("LOOP_"))
                .and_then(|_| {
                    LOOP_NAMES
                        .iter()
                        .position(|n| n.eq_ignore_ascii_case(&name[5..]))
                });
            if !p.peek(b'}') {
                loop {
                    let key = p.string()?.to_owned();
                    p.eat(b':')?;
                    let v = p.number()?;
                    match key.as_str() {
                        "gain" => {
                            let v = v.clamp(0.0, 2.0);
                            ki.inspect(|&i| t.kind_gain[i] = v);
                            li.inspect(|&i| t.loop_gain[i] = v);
                        }
                        "ms_scale" => {
                            let v = v.clamp(0.5, 2.0);
                            ki.inspect(|&i| t.kind_ms[i] = v);
                            li.inspect(|&i| t.loop_ms[i] = v);
                        }
                        _ => {}
                    }
                    if p.eat(b',').is_none() {
                        break;
                    }
                }
            }
            p.eat(b'}')?;
            if p.eat(b',').is_none() {
                break;
            }
        }
    }
    p.eat(b'}')?;
    p.ws();
    (p.i == p.s.len()).then_some(t)
}
