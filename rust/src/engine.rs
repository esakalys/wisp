use serde::{Deserialize, Serialize};
use std::collections::BTreeMap as Map;
#[derive(Serialize, Deserialize, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub shortcut: String,
    pub shortcuts: Map<String, String>,
    pub disabled: Vec<String>,
    pub adaptive: bool,
    #[cfg(feature = "gpui-ui")]
    pub tint: f64,
    #[cfg(not(feature = "gpui-ui"))]
    pub look: crate::mac::appkit::look::Look,
    pub appearance: String,
    pub launch_at_login: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            shortcut: if cfg!(feature = "gpui-ui") {
                "ctrl+option+r"
            } else {
                "cmd+space"
            }
            .into(),
            shortcuts: crate::COMMANDS.map(|s| (s.into(), String::new())).into(),
            disabled: vec![],
            adaptive: true,
            #[cfg(feature = "gpui-ui")]
            tint: 0.18,
            #[cfg(not(feature = "gpui-ui"))]
            look: Default::default(),
            appearance: "dark".into(),
            launch_at_login: false,
        }
    }
}
impl Settings {
    pub fn retain_supported_modes(&mut self) {
        self.shortcuts
            .retain(|name, _| crate::COMMANDS.contains(&name.as_str()));
        self.disabled
            .retain(|name| crate::COMMANDS.contains(&name.as_str()));
    }
    pub fn enabled(&self, name: &str) -> bool {
        !self.disabled.iter().any(|s| s == name)
    }
}
#[derive(Default, Serialize, Deserialize)]
pub struct Rank {
    uses: Map<String, i32>,
    learned: Map<String, String>,
    recent: Vec<String>,
}
impl Rank {
    pub fn record(&mut self, key: &str, q: &str, learn: bool) {
        self.recent.retain(|s| s != key);
        self.recent.insert(0, key.into());
        self.recent.truncate(64);
        if learn {
            *self.uses.entry(key.into()).or_default() += 1;
            if !q.is_empty() {
                self.learned.insert(q.to_lowercase(), key.into());
            }
        }
    }
    pub fn suggestion(&self, id: &str, adaptive: bool) -> i32 {
        let rec = self
            .recent
            .iter()
            .position(|v| v == id)
            .map_or(0, |i| 64 - i as i32);
        let frequency = if adaptive {
            self.uses.get(id).copied().unwrap_or(0).min(30)
        } else {
            0
        };
        rec + 8 * frequency
    }
    pub fn score(&self, title: &str, id: &str, q: &str, p: &Settings) -> Option<i32> {
        let name = title.to_lowercase();
        let q = q.to_lowercase();
        let rec = 64 - self.recent.iter().position(|s| s == id).unwrap_or(64) as i32;
        if q.is_empty() {
            return Some(rec);
        }
        let mut chars = name.chars();
        let mut cost = 0;
        for c in q.chars() {
            cost += chars.position(|x| x == c)? as i32
        }
        let base = if name == q {
            4000
        } else if name.starts_with(&q) {
            1600
        } else if name.contains(&q) {
            900
        } else {
            400
        };
        let bonus = if p.adaptive {
            if self.learned.get(&q).is_some_and(|s| s == id) {
                2500
            } else {
                0
            }
        } else {
            0
        };
        Some(
            base + bonus
                + if p.adaptive {
                    rec + 2 * self.uses.get(id).copied().unwrap_or(0).min(120)
                } else {
                    0
                }
                - (cost * 4 + name.chars().count() as i32).min(300),
        )
    }
}
struct Parser {
    s: Vec<u8>,
    i: usize,
}
impl Parser {
    fn take(&mut self, c: u8) -> bool {
        if self.s.get(self.i) == Some(&c) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn expr(&mut self, prec: i32) -> Option<f64> {
        let mut v = if self.take(b'-') {
            -self.expr(3)?
        } else if self.take(b'(') {
            let x = self.expr(0)?;
            if !self.take(b')') {
                return None;
            }
            x
        } else {
            let start = self.i;
            while self
                .s
                .get(self.i)
                .is_some_and(|c| c.is_ascii_digit() || *c == b'.')
            {
                self.i += 1
            }
            std::str::from_utf8(&self.s[start..self.i])
                .ok()?
                .parse()
                .ok()?
        };
        while let Some(&op) = self.s.get(self.i) {
            if self.take(b'%') {
                v /= 100.;
                continue;
            }
            let p = match op {
                b'+' | b'-' => 1,
                b'*' | b'/' => 2,
                b'^' => 3,
                _ => -1,
            };
            if p < prec {
                break;
            }
            self.i += 1;
            let b = self.expr(if op == b'^' { p } else { p + 1 })?;
            v = match op {
                b'+' => v + b,
                b'-' => v - b,
                b'*' => v * b,
                b'/' => v / b,
                _ => v.powf(b),
            };
        }
        v.is_finite().then_some(v)
    }
}
mod convert;
pub type Rates = Map<String, f64>;
pub fn rates(xml: &str) -> Rates {
    let mut r = Rates::from([("eur".into(), 1.)]);
    for part in xml.split("currency='").skip(1) {
        let mut bits = part.split('\'');
        let code = bits.next().unwrap();
        if let Some(rate) = bits
            .nth(1)
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|x| *x > 0.)
        {
            r.insert(code.to_lowercase(), rate);
        }
    }
    r
}
fn fmt(x: f64) -> String {
    let mut b = [0i8; 64];
    unsafe {
        libc::snprintf(b.as_mut_ptr(), 64, c"%.10g".as_ptr(), x);
        std::ffi::CStr::from_ptr(b.as_ptr())
            .to_string_lossy()
            .into_owned()
    }
}
#[derive(Clone)]
pub struct ResultCard {
    pub value: String,
    pub heading: &'static str,
    pub source: String,
    pub symbol: &'static str,
}

impl ResultCard {
    fn conversion(heading: &'static str, source: String, value: String) -> Self {
        Self {
            heading,
            source,
            value,
            symbol: "→",
        }
    }
}
pub fn result_card(input: &str, r: &Rates) -> Option<ResultCard> {
    if input.len() > 256 {
        return None;
    }
    let s = input.to_lowercase();
    if s.contains(|c: char| c.is_alphabetic() || matches!(c, '°' | '′' | '″')) {
        return convert::parse(&s, r);
    }
    if !s.contains(['+', '-', '*', '/', '^', '%']) {
        return None;
    }
    let mut p = Parser {
        s: s.bytes().filter(|x| !x.is_ascii_whitespace()).collect(),
        i: 0,
    };
    let v = p.expr(0)?;
    (p.i == p.s.len()).then(|| ResultCard {
        heading: "Calculator",
        source: input.to_owned(),
        symbol: "=",
        value: fmt(v),
    })
}
fn calculate(input: &str, r: &Rates) -> Option<String> {
    result_card(input, r).map(|card| card.value)
}
pub fn benchmark(path: &str) {
    let r = rates("<Cube currency='USD' rate='1.2'/>");
    for line in std::fs::read_to_string(path).unwrap().lines() {
        let (q, want) = line.split_once('\t').unwrap();
        assert_eq!(
            calculate(q, &r).as_deref().unwrap_or("invalid"),
            want,
            "{q}"
        );
    }
    assert_eq!(calculate("100 usd", &r).as_deref(), Some("83.33 EUR"));
    assert_eq!(calculate("100 EUR", &r).as_deref(), Some("120 USD"));
    assert_eq!(calculate("100 abc", &r), None);
    let mut rank = Rank::default();
    let p = Settings::default();
    assert!(rank.score("Safari", "a", "sf", &p) < rank.score("SF", "b", "sf", &p));
    assert!(rank.score("Safari", "a", "zz", &p).is_none());
    rank.record("b", "sf", true);
    assert!(rank.score("Space Finder", "b", "sf", &p) > rank.score("Space Finder", "c", "sf", &p));
    let input = (0..1000)
        .map(|i| format!("Application {i}"))
        .collect::<Vec<_>>();
    let mut samples = vec![];
    let mut total = 0;
    for _ in 0..101 {
        let now = std::time::Instant::now();
        let mut scores = input
            .iter()
            .filter_map(|s| rank.score(s, s, "ap1", &p))
            .collect::<Vec<_>>();
        scores.sort_by(|a, b| b.cmp(a));
        total += std::hint::black_box(scores).len();
        samples.push(now.elapsed());
    }
    samples.sort();
    println!(
        "{} {total} median µs {}",
        crate::VARIANT,
        samples[50].as_secs_f64() * 1e6
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_settings_keep_only_supported_modes() {
        let mut p: Settings = serde_json::from_str(r#"{"aliases":{"sf":"Safari"},"history":true,"commandTab":true,"shortcuts":{"clipboard":"cmd+j","files":"ctrl+f"},"disabled":["windows","calculator"],"launchAtLogin":true}"#).unwrap();
        p.retain_supported_modes();
        assert_eq!(p.shortcuts.len(), 1);
        assert_eq!(p.shortcuts["files"], "ctrl+f");
        assert_eq!(p.disabled, ["calculator"]);
        assert!(p.launch_at_login);
        let saved = serde_json::to_value(p).unwrap();
        for key in ["aliases", "history", "commandTab"] {
            assert!(saved.get(key).is_none());
        }
    }
}
