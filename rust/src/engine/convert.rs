use super::{Rates, ResultCard, fmt};

#[derive(PartialEq, Clone, Copy)]
enum Dimension {
    Length,
    Mass,
    Volume,
    Time,
    Temperature,
    Speed,
    Area,
}
use Dimension::*;

#[derive(Clone, Copy)]
struct Unit {
    code: &'static str,
    dimension: Dimension,
    scale: f64,
}

fn unit(s: &str) -> Option<Unit> {
    let (code, dimension, scale) = match s {
        "m" | "meter" | "meters" | "metre" | "metres" => ("m", Length, 1.),
        "km" | "kms" | "kilometer" | "kilometers" | "kilometre" | "kilometres" => {
            ("km", Length, 1000.)
        }
        "cm" | "centimeter" | "centimeters" | "centimetre" | "centimetres" => ("cm", Length, 0.01),
        "mm" | "millimeter" | "millimeters" | "millimetre" | "millimetres" => ("mm", Length, 0.001),
        "mi" | "mile" | "miles" => ("mi", Length, 1609.344),
        "ft" | "foot" | "feet" => ("ft", Length, 0.3048),
        "in" | "inch" | "inches" => ("in", Length, 0.0254),
        "yd" | "yds" | "yard" | "yards" => ("yd", Length, 0.9144),
        "mg" | "milligram" | "milligrams" => ("mg", Mass, 0.000001),
        "kg" | "kgs" | "kilo" | "kilos" | "kilogram" | "kilograms" => ("kg", Mass, 1.),
        "g" | "gram" | "grams" => ("g", Mass, 0.001),
        "lb" | "lbs" | "pound" | "pounds" => ("lb", Mass, 0.45359237),
        "oz" | "ounce" | "ounces" => ("oz", Mass, 0.028349523125),
        "l" | "liter" | "liters" | "litre" | "litres" => ("l", Volume, 1.),
        "ml" | "milliliter" | "milliliters" | "millilitre" | "millilitres" => ("ml", Volume, 0.001),
        "cl" | "centiliter" | "centiliters" | "centilitre" | "centilitres" => ("cl", Volume, 0.01),
        "gal" | "gallon" | "gallons" | "us gal" | "us gallon" | "us gallons" => {
            ("gal", Volume, 3.785411784)
        }
        "fl oz" | "floz" | "fluid ounce" | "fluid ounces" => ("fl oz", Volume, 0.0295735295625),
        "ms" | "millisecond" | "milliseconds" => ("ms", Time, 0.001),
        "min" | "minute" | "minutes" | "mins" => ("min", Time, 60.),
        "s" | "second" | "seconds" | "sec" | "secs" => ("s", Time, 1.),
        "h" | "hour" | "hours" | "hr" | "hrs" => ("h", Time, 3600.),
        "d" | "day" | "days" => ("day", Time, 86400.),
        "wk" | "week" | "weeks" => ("week", Time, 604800.),
        "c" | "celsius" | "centigrade" => ("c", Temperature, 1.),
        "f" | "fahrenheit" => ("f", Temperature, 1.),
        "k" | "kelvin" => ("k", Temperature, 1.),
        "mph" | "mi/h" | "miles per hour" => ("mph", Speed, 0.44704),
        "km/h" | "kmh" | "kph" | "kilometers per hour" | "kilometres per hour" => {
            ("km/h", Speed, 1. / 3.6)
        }
        "m/s" | "mps" | "meters per second" | "metres per second" => ("m/s", Speed, 1.),
        "m2" | "m²" | "m^2" | "sqm" | "sq m" | "square meters" | "square metres" => {
            ("m²", Area, 1.)
        }
        "ft2" | "ft²" | "ft^2" | "sqft" | "sq ft" | "square feet" | "square foot" => {
            ("ft²", Area, 0.09290304)
        }
        "ha" | "hectare" | "hectares" => ("ha", Area, 10000.),
        "acre" | "acres" => ("acre", Area, 4046.8564224),
        _ => return None,
    };
    Some(Unit {
        code,
        dimension,
        scale,
    })
}

fn number(text: &str) -> Option<(f64, &str)> {
    let text = text.trim_start();
    let mut end = usize::from(text.starts_with(['+', '-']));
    end += text[end..]
        .bytes()
        .take_while(|b| b.is_ascii_digit() || *b == b'.')
        .count();
    if let Some(tail) = text[end..].strip_prefix('e') {
        let digits = tail.strip_prefix(['+', '-']).unwrap_or(tail);
        let count = digits.bytes().take_while(u8::is_ascii_digit).count();
        if count > 0 {
            end += 1 + tail.len() - digits.len() + count;
        }
    }
    let n = text[..end].parse::<f64>().ok().filter(|x| x.is_finite())?;
    Some((n, text[end..].trim_start()))
}

fn amount(text: &str) -> Option<(f64, Unit, String)> {
    let (n, rest) = number(text).unwrap_or((1., text));
    if let Some(u) = unit(rest) {
        return Some((n, u, format!("{} {}", fmt(n), rest)));
    }
    // Compound measurements, e.g. 5 ft 11 in, 1h30min or 1 m 80 cm.
    let split = rest.find(|c: char| c.is_ascii_digit() || c == '.')?;
    let first = unit(rest[..split].trim())?;
    let (extra, tail) = number(&rest[split..])?;
    let second = unit(if first.code == "ft" && tail.is_empty() {
        "in"
    } else {
        tail
    })?;
    if first.dimension != second.dimension || first.scale <= second.scale || extra < 0. {
        return None;
    }
    let total = n + extra.copysign(n) * second.scale / first.scale;
    Some((
        total,
        first,
        format!("{} {} {} {}", fmt(n), first.code, fmt(extra), second.code),
    ))
}

fn convert_units(source: &str, target: &str) -> Option<ResultCard> {
    let to = unit(target)?;
    let (n, from, source) = amount(source)?;
    if from.dimension != to.dimension {
        return None;
    }
    let out = if from.dimension == Temperature {
        let c = match from.code {
            "f" => (n - 32.) / 1.8,
            "k" => n - 273.15,
            _ => n,
        };
        match to.code {
            "f" => c * 1.8 + 32.,
            "k" => c + 273.15,
            _ => c,
        }
    } else {
        n * from.scale / to.scale
    };
    if !out.is_finite() {
        return None;
    }
    Some(ResultCard::conversion(
        "Unit Conversion",
        source,
        format!("{} {}", fmt(out), to.code),
    ))
}

fn money(input: &str, target: Option<&str>, rates: &Rates) -> Option<ResultCard> {
    let (n, from) = number(input)?;
    let to = target.unwrap_or(if from == "eur" { "usd" } else { "eur" });
    let out = n * rates.get(to)? / rates.get(from)?;
    if !out.is_finite() {
        return None;
    }
    let value = if out.fract() == 0. || out.abs() < 0.01 {
        fmt(out)
    } else {
        format!("{out:.2}")
    };
    Some(ResultCard::conversion(
        "Currency Conversion",
        format!("{} {}", fmt(n), from.to_uppercase()),
        format!("{value} {}", to.to_uppercase()),
    ))
}

pub(super) fn parse(text: &str, rates: &Rates) -> Option<ResultCard> {
    if !text.contains(char::is_whitespace)
        && !text.contains(['→', '=', '°', '′', '″', '\'', '"'])
        && !text
            .starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '+' | '−' | '.' | ','))
    {
        return None;
    }
    let normalized = text
        .replace('−', "-")
        .replace(',', ".")
        .replace(['′', '’', '\''], " ft ")
        .replace(['″', '"'], " in ")
        .replace("->", " to ")
        .replace(['→', '='], " to ")
        .replace("degrees ", "")
        .replace("degree ", "")
        .replace('°', " ");
    let input = normalized.split_whitespace().collect::<Vec<_>>().join(" ");
    if let Some(card) = money(&input, None, rates) {
        return Some(card);
    }
    // Try each word boundary so "in" can mean either inches or a connector.
    for (i, _) in input.match_indices(' ') {
        let source = &input[..i];
        let rest = &input[i + 1..];
        let target = ["to ", "in ", "into ", "as "]
            .iter()
            .find_map(|sep| rest.strip_prefix(sep))
            .unwrap_or(rest);
        if let Some(card) =
            convert_units(source, target).or_else(|| money(source, Some(target), rates))
        {
            return Some(card);
        }
    }
    // Also allow a missing space on either side of "to", as in 10mtoft.
    if input.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '+' | '.')) {
        for (i, _) in input.match_indices("to") {
            let source = input[..i].trim();
            let target = input[i + 2..].trim();
            if let Some(card) =
                convert_units(source, target).or_else(|| money(source, Some(target), rates))
            {
                return Some(card);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use crate::engine::{Rates, calculate, result_card};

    #[test]
    fn everyday_queries() {
        let rates = Rates::from([("eur".into(), 1.), ("usd".into(), 1.2)]);
        for (q, expected) in [
            ("10m to feet", "32.80839895 ft"),
            ("10mtoft", "32.80839895 ft"),
            ("10m toft", "32.80839895 ft"),
            ("10m->feet", "32.80839895 ft"),
            ("10 METRES in FT", "32.80839895 ft"),
            ("10 meters feet", "32.80839895 ft"),
            ("10m→ft", "32.80839895 ft"),
            ("1 foot = inches", "12 in"),
            ("12in in feet", "1 ft"),
            ("1,5 km into meters", "1500 m"),
            ("  2.5  kilos AS grams ", "2500 g"),
            ("5'11\" to cm", "180.34 cm"),
            ("5′ 11″ in cm", "180.34 cm"),
            ("1m80cm to mm", "1800 mm"),
            ("1h30min to minutes", "90 min"),
            ("1 hour 15 minutes in seconds", "4500 s"),
            ("1 week in hrs", "168 h"),
            ("0.5 litres in ml", "500 ml"),
            ("1 gallon to fl oz", "128 fl oz"),
            ("−40°C to °F", "-40 f"),
            ("32 degrees Fahrenheit in Celsius", "0 c"),
            ("0 C to kelvin", "273.15 k"),
            ("60 mph to km/h", "96.56064 km/h"),
            ("36 kilometers per hour to m/s", "10 m/s"),
            ("100 square feet to m²", "9.290304 m²"),
            ("1kg lbs", "2.204622622 lb"),
            ("pounds to ounces", "16 oz"),
            ("100usd", "83.33 EUR"),
            ("100 EUR", "120 USD"),
            ("120usd to eur", "100 EUR"),
            ("100 + 50", "150"),
        ] {
            assert_eq!(calculate(q, &rates).as_deref(), Some(expected), "{q}");
        }
        for q in [
            "10m",
            "10m to",
            "kg to seconds",
            "5 kg in ft",
            "3m to kilograms",
            "1.2.3m in feet",
            "1e999m to ft",
            "10 m to nothing",
            "10usd m",
            "10foo to ft",
        ] {
            assert!(calculate(q, &rates).is_none(), "{q}");
        }
        for (q, heading, source, symbol) in [
            ("100 + 50", "Calculator", "100 + 50", "="),
            ("10m to feet", "Unit Conversion", "10 m", "→"),
            ("100usd", "Currency Conversion", "100 USD", "→"),
        ] {
            let card = result_card(q, &rates).unwrap();
            assert_eq!(
                (card.heading, card.source.as_str(), card.symbol),
                (heading, source, symbol)
            );
        }
    }
}
