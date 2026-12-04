//! Денежные правила, утверждённые 2026-12-04 (docs/DECISIONS.md §2).
//! REAL + ROUND_HALF_UP с epsilon-коррекцией; точность = минорные единицы валюты.

/// Экспонента минорных единиц ISO 4217 (подмножество MVP; default 2).
pub fn minor_exponent(currency: &str) -> u32 {
    match currency.to_ascii_uppercase().as_str() {
        "JPY" => 0,
        "KWD" | "BHD" => 3,
        _ => 2,
    }
}

/// ROUND_HALF_UP с epsilon-коррекцией ~1e-9 в единицах валюты:
/// double хранит 2.675 как 2.6749999…, наивное округление дало бы 2.67.
pub fn round_amount(value: f64, currency: &str) -> f64 {
    let factor = 10f64.powi(minor_exponent(currency) as i32);
    let scaled = value * factor;
    let epsilon = 1e-9 * factor;
    let magnitude = (scaled.abs() + 0.5 + epsilon).floor();
    magnitude.copysign(scaled) / factor
}

/// Конвертация в базовую валюту: округление один раз на границе (FR-CUR-03).
pub fn convert(amount: f64, rate: f64, target_currency: &str) -> f64 {
    round_amount(amount * rate, target_currency)
}

/// fx_rate хранится с 8 знаками (DECISIONS §2.5): HALF_UP с epsilon в scaled-домене.
pub fn round_rate(rate: f64) -> f64 {
    let factor = 1e8;
    let scaled = rate * factor;
    let magnitude = (scaled.abs() + 0.5 + 1e-7).floor();
    magnitude.copysign(scaled) / factor
}

/// Агрегаты: SUM хранимых округлённых значений + повторное округление результата.
pub fn round_sum(values: &[f64], currency: &str) -> f64 {
    round_amount(values.iter().sum::<f64>(), currency)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-9,
            "actual {actual} != expected {expected}"
        );
    }

    #[test]
    fn half_up_binary_pitfall_case() {
        assert_close(round_amount(2.675, "RUB"), 2.68);
    }

    #[test]
    fn half_up_basic_cases() {
        assert_close(round_amount(0.005, "RUB"), 0.01);
        assert_close(round_amount(2.665, "RUB"), 2.67);
        assert_close(round_amount(2.674999, "RUB"), 2.67);
        assert_close(round_amount(123.456, "RUB"), 123.46);
    }

    #[test]
    fn half_up_negative_symmetry() {
        assert_close(round_amount(-2.675, "RUB"), -2.68);
        assert_close(round_amount(-0.005, "RUB"), -0.01);
    }

    #[test]
    fn currency_exponents() {
        assert_eq!(minor_exponent("RUB"), 2);
        assert_eq!(minor_exponent("JPY"), 0);
        assert_eq!(minor_exponent("KWD"), 3);
        assert_close(round_amount(123.5, "JPY"), 124.0);
        assert_close(round_amount(1.2345, "KWD"), 1.235);
        assert_close(round_amount(1.2344, "KWD"), 1.234);
    }

    #[test]
    fn aggregate_sum_is_re_rounded() {
        assert_close(round_sum(&[0.1, 0.2], "RUB"), 0.3);
        assert_close(round_sum(&[1.01, 2.01], "RUB"), 3.02);
    }

    #[test]
    fn conversion_rounds_once() {
        assert_close(convert(100.0, 92.345678, "RUB"), 9234.57);
        assert_close(convert(10.0, 1.0 / 3.0, "RUB"), 3.33);
    }
}
