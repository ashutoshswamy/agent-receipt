//! API list prices. The only place to edit when prices change.

use crate::logs::Usage;

/// The day the table was checked against:
/// https://platform.claude.com/docs/en/about-claude/pricing
/// https://developers.openai.com/api/docs/pricing (Standard)
pub const CHECKED: &str = "2026-12-26";

/// Model, the prompt size in tokens above which the row applies, then USD per million tokens:
/// input, short cache write (Claude 5m, OpenAI 30m), Claude 1h cache write, cache read, output.
/// OpenAI models without a cache write price bill writes as input.
#[rustfmt::skip]
const PRICES: &[(&str, u64, [f64; 5])] = &[
    ("claude-fable-5-2",        0, [ 8.00, 10.000, 16.00, 0.200, 40.00]),
    ("claude-fable-5-1",        0, [10.00, 12.500, 20.00, 0.250, 50.00]),
    ("claude-fable-5",          0, [10.00, 12.500, 20.00, 1.000, 50.00]),
    ("claude-opus-5-6",         0, [ 4.00,  5.000,  8.00, 0.200, 20.00]),
    ("claude-opus-5-5",         0, [ 4.00,  5.000,  8.00, 0.200, 20.00]),
    ("claude-opus-5",           0, [ 5.00,  6.250, 10.00, 0.500, 25.00]),
    ("claude-opus-4-8",         0, [ 5.00,  6.250, 10.00, 0.500, 25.00]),
    ("claude-opus-4-7",         0, [ 5.00,  6.250, 10.00, 0.500, 25.00]),
    ("claude-opus-4-6",         0, [ 5.00,  6.250, 10.00, 0.500, 25.00]),
    ("claude-opus-4-5",         0, [ 5.00,  6.250, 10.00, 0.500, 25.00]),
    ("claude-sonnet-5-6",       0, [ 2.00,  2.500,  4.00, 0.100, 10.00]),
    ("claude-sonnet-5-5",       0, [ 2.00,  2.500,  4.00, 0.100, 10.00]),
    ("claude-sonnet-5",         0, [ 2.00,  2.500,  4.00, 0.200, 10.00]),
    ("claude-sonnet-4-6",       0, [ 3.00,  3.750,  6.00, 0.300, 15.00]),
    ("claude-sonnet-4-5",       0, [ 3.00,  3.750,  6.00, 0.300, 15.00]),
    ("claude-haiku-5-5",        0, [ 0.10,  0.125,  0.20, 0.010,  0.50]),
    ("claude-haiku-5-5",  100_000, [ 0.50,  0.625,  1.00, 0.050,  2.50]),
    ("claude-haiku-4-5",        0, [ 1.00,  1.250,  2.00, 0.100,  5.00]),
    ("gpt-6.3-astra",           0, [ 8.00, 10.000,  0.00, 0.400, 40.00]),
    ("gpt-6.3-astra",     272_000, [16.00, 20.000,  0.00, 0.800, 60.00]),
    ("gpt-6.2-astra",           0, [ 8.00, 10.000,  0.00, 0.400, 40.00]),
    ("gpt-6.2-astra",     272_000, [16.00, 20.000,  0.00, 0.800, 60.00]),
    ("gpt-6-astra",             0, [10.00, 12.500,  0.00, 1.000, 50.00]),
    ("gpt-6-astra",       272_000, [20.00, 25.000,  0.00, 2.000, 75.00]),
    ("gpt-6.2-sol",             0, [ 2.00,  2.500,  0.00, 0.100, 10.00]),
    ("gpt-6.2-sol",       272_000, [ 4.00,  5.000,  0.00, 0.200, 15.00]),
    ("gpt-6.1-sol",             0, [ 2.00,  2.500,  0.00, 0.100, 10.00]),
    ("gpt-6.1-sol",       272_000, [ 4.00,  5.000,  0.00, 0.200, 15.00]),
    ("gpt-6-sol",               0, [ 2.00,  2.500,  0.00, 0.200, 10.00]),
    ("gpt-6-sol",         272_000, [ 4.00,  5.000,  0.00, 0.400, 15.00]),
    ("gpt-6.1-terra",           0, [ 1.00,  1.250,  0.00, 0.050,  5.00]),
    ("gpt-6.1-terra",     272_000, [ 2.00,  2.500,  0.00, 0.100,  7.50]),
    ("gpt-6-luna",              0, [ 0.10,  0.125,  0.00, 0.010,  0.50]),
    ("gpt-6-luna",        272_000, [ 0.20,  0.250,  0.00, 0.020,  0.75]),
    ("gpt-5.6-sol",             0, [ 5.00,  6.250,  0.00, 0.500, 30.00]),
    ("gpt-5.6-sol",       272_000, [10.00, 12.500,  0.00, 1.000, 45.00]),
    ("gpt-5.6-terra",           0, [ 2.00,  2.500,  0.00, 0.200, 12.00]),
    ("gpt-5.6-terra",     272_000, [ 4.00,  5.000,  0.00, 0.400, 18.00]),
    ("gpt-5.6-luna",            0, [ 0.20,  0.250,  0.00, 0.020,  1.20]),
    ("gpt-5.6-luna",      272_000, [ 0.40,  0.500,  0.00, 0.040,  1.80]),
    ("gpt-5.5",                 0, [ 5.00,  5.000,  0.00, 0.500, 30.00]),
    ("gpt-5.5",           272_000, [10.00, 10.000,  0.00, 1.000, 45.00]),
    ("gpt-5.4",                 0, [ 2.50,  2.500,  0.00, 0.250, 15.00]),
    ("gpt-5.4",           272_000, [ 5.00,  5.000,  0.00, 0.500, 22.50]),
    ("gpt-5.4-mini",            0, [ 0.75,  0.750,  0.00, 0.075,  4.50]),
];

/// The table's name for a logged model, which may end in a release date.
pub fn listed(model: &str) -> Option<&'static str> {
    let model = match model.rsplit_once('-') {
        Some((name, date)) if date.len() == 8 && date.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => model,
    };
    PRICES.iter().find(|p| p.0 == model).map(|p| p.0)
}

/// USD for one request: input, output, cache write, cache read. None for unknown models.
pub fn cost(u: &Usage) -> Option<[f64; 4]> {
    let model = listed(&u.model)?;
    let prompt = u.input + u.write + u.write_1h + u.read;
    let rows = PRICES.iter().filter(|p| p.0 == model && (p.1 == 0 || prompt > p.1));
    let [input, write, write_1h, read, output] = rows.max_by_key(|p| p.1)?.2;
    let usd = |tokens: u64, price: f64| tokens as f64 * price / 1e6;
    Some([
        usd(u.input, input),
        usd(u.output, output),
        usd(u.write, write) + usd(u.write_1h, write_1h),
        usd(u.read, read),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(u: Usage, want: [f64; 4]) {
        let got = cost(&u).unwrap();
        assert!(got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-9), "{got:?} != {want:?}");
    }

    #[test]
    fn prices_each_kind_of_token() {
        let u = Usage {
            model: "claude-opus-5-6".into(),
            input: 1_000_000,
            write: 1_000_000,
            write_1h: 1_000_000,
            read: 1_000_000,
            output: 1_000_000,
        };
        close(u, [4.0, 20.0, 13.0, 0.2]);
    }

    #[test]
    fn long_prompts_cost_more() {
        let u = |read| Usage { model: "gpt-6.2-sol".into(), read, output: 1000, ..Default::default() };
        close(u(272_000), [0.0, 0.01, 0.0, 0.0272]);
        close(u(272_001), [0.0, 0.015, 0.0, 0.0544002]);
    }

    #[test]
    fn unknown_models_have_no_cost() {
        let of = |model: &str| cost(&Usage { model: model.into(), input: 1, ..Default::default() });
        assert!(of("claude-haiku-4-5-20251001").is_some());
        for unknown in ["claude-opus-5-7", "claude-opus-5-6 fast", "codex-auto-review", ""] {
            assert!(of(unknown).is_none(), "{unknown}");
        }
    }
}
