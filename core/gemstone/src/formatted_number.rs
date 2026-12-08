use crate::percentage::GemPercentageStyle;
use crate::precision::{GemCurrencyStyle, GemPrecision};
use number_formatter::ValueStyle;
use number_formatter::precision::round_to_places;
use primitives::Currency;

#[cfg(test)]
mod product_tables;

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum GemNumberUnit {
    Currency { code: String },
    Symbol { symbol: String },
    Percent,
    Plain,
    Multiplier,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GemValueTone {
    Plain,
    Neutral,
    Positive,
    Warning,
    Negative,
}

impl GemValueTone {
    pub fn of(value: f64) -> Self {
        match value.partial_cmp(&0.0) {
            Some(std::cmp::Ordering::Greater) => Self::Positive,
            Some(std::cmp::Ordering::Less) => Self::Negative,
            _ => Self::Neutral,
        }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum GemNumberNotation {
    Plain,
    Signed,
    Parenthesised,
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum GemNumberDisplay {
    Number { precision: GemPrecision },
    Abbreviated,
    BelowThreshold { threshold: f64, places: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GemNumberRounding {
    ToNearest,
    TowardZero,
    AwayFromZero,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemFormattedNumber {
    pub value: f64,
    pub unit: GemNumberUnit,
    pub display: GemNumberDisplay,
    pub notation: GemNumberNotation,
    pub tone: GemValueTone,
    pub rounding: GemNumberRounding,
    pub exact: Option<String>,
}

impl GemFormattedNumber {
    pub fn currency(value: f64, currency: Currency, style: GemCurrencyStyle) -> Self {
        Self::currency_code(value, currency.as_ref().to_string(), style)
    }

    pub fn currency_code(value: f64, code: String, style: GemCurrencyStyle) -> Self {
        Self {
            value,
            notation: GemNumberNotation::Plain,
            tone: GemValueTone::Plain,
            rounding: GemNumberRounding::ToNearest,
            exact: None,
            unit: GemNumberUnit::Currency { code },
            display: currency_display(value, style),
        }
    }

    pub fn asset_amount(value: &num_bigint::BigInt, asset: &primitives::Asset, style: ValueStyle) -> Self {
        Self {
            exact: match style {
                ValueStyle::Full | ValueStyle::Medium => number_formatter::BigNumberFormatter::plain_value(value.magnitude(), asset.decimals).ok(),
                ValueStyle::Short | ValueStyle::Auto => None,
            },
            ..Self::amount(number_formatter::BigNumberFormatter::f64_value(value, asset.decimals), Some(asset.symbol.clone()), style)
        }
    }

    pub fn usd(value: f64) -> Self {
        Self::currency(value, Currency::USD, GemCurrencyStyle::Currency)
    }

    pub fn signed_usd(value: f64) -> Self {
        Self::signed_currency(value, Currency::USD, GemCurrencyStyle::Currency)
    }

    pub fn usd_abbreviated(value: f64) -> Self {
        Self::currency(value, Currency::USD, GemCurrencyStyle::Abbreviated)
    }

    pub fn in_parentheses(self) -> Self {
        Self {
            notation: GemNumberNotation::Parenthesised,
            ..self
        }
    }

    pub fn toned(self) -> Self {
        Self {
            tone: GemValueTone::of(self.rounded_value()),
            ..self
        }
    }

    fn rounded_value(&self) -> f64 {
        match self.display {
            GemNumberDisplay::Number {
                precision: GemPrecision::Fraction { max, .. },
            } => round_to_places(self.value, max),
            _ => self.value,
        }
    }

    pub fn with_places(self, places: usize) -> Self {
        Self {
            display: GemNumberDisplay::Number {
                precision: GemPrecision::Fraction { min: places, max: places },
            },
            ..self
        }
    }

    pub fn signed_currency(value: f64, currency: Currency, style: GemCurrencyStyle) -> Self {
        Self::currency(value, currency, style).signed()
    }

    fn signed(self) -> Self {
        Self {
            notation: GemNumberNotation::Signed,
            ..self.toned()
        }
    }

    pub fn adaptive(value: f64, symbol: Option<String>) -> Self {
        Self {
            value,
            notation: GemNumberNotation::Plain,
            tone: GemValueTone::Plain,
            rounding: GemNumberRounding::ToNearest,
            exact: None,
            unit: unit(symbol),
            display: GemNumberDisplay::Number {
                precision: crate::precision::adaptive_precision(value),
            },
        }
    }

    pub fn percentage(value: f64, style: GemPercentageStyle) -> Self {
        let format = style.format();
        let percentage = Self {
            value,
            notation: GemNumberNotation::Plain,
            tone: GemValueTone::Plain,
            rounding: GemNumberRounding::ToNearest,
            exact: None,
            unit: GemNumberUnit::Percent,
            display: GemNumberDisplay::Number { precision: format.precision },
        };
        match format.shows_sign {
            true => percentage.signed(),
            false => percentage,
        }
    }

    pub fn amount(value: f64, symbol: Option<String>, style: ValueStyle) -> Self {
        Self {
            value,
            notation: GemNumberNotation::Plain,
            tone: GemValueTone::Plain,
            rounding: GemNumberRounding::TowardZero,
            exact: None,
            unit: unit(symbol),
            display: value_display(value, style),
        }
    }

    pub fn leverage(value: f64) -> Self {
        Self {
            value,
            notation: GemNumberNotation::Plain,
            tone: GemValueTone::Plain,
            rounding: GemNumberRounding::ToNearest,
            exact: None,
            unit: GemNumberUnit::Multiplier,
            display: GemNumberDisplay::Number {
                precision: number_formatter::Precision::UP_TO_TWO_PLACES.into(),
            },
        }
    }

    pub fn whole_currency(value: f64, currency: Currency) -> Self {
        Self::currency(value, currency, GemCurrencyStyle::Currency).with_places(0)
    }

    pub fn plain(value: f64, places: usize) -> Self {
        Self {
            value,
            notation: GemNumberNotation::Plain,
            tone: GemValueTone::Plain,
            rounding: GemNumberRounding::ToNearest,
            exact: None,
            unit: GemNumberUnit::Plain,
            display: GemNumberDisplay::Number {
                precision: GemPrecision::Fraction { min: places, max: places },
            },
        }
    }

    pub fn count(value: u64) -> Self {
        Self::plain(value as f64, 0)
    }
}

fn unit(symbol: Option<String>) -> GemNumberUnit {
    match symbol {
        Some(symbol) => GemNumberUnit::Symbol { symbol },
        None => GemNumberUnit::Plain,
    }
}

pub fn value_tone(value: f64) -> GemValueTone {
    GemValueTone::of(value)
}

#[uniffi::export]
pub fn formatted_currency(value: f64, code: String, style: GemCurrencyStyle) -> GemFormattedNumber {
    GemFormattedNumber::currency_code(value, code, style)
}

#[uniffi::export]
pub fn formatted_percentage(value: f64, style: GemPercentageStyle) -> GemFormattedNumber {
    GemFormattedNumber::percentage(value, style)
}

fn currency_display(value: f64, style: GemCurrencyStyle) -> GemNumberDisplay {
    if style.abbreviates(value) {
        return GemNumberDisplay::Abbreviated;
    }
    if style.is_dust(value) {
        return GemNumberDisplay::BelowThreshold {
            threshold: number_formatter::VALUE_DUST_THRESHOLD,
            places: number_formatter::VALUE_DUST_PLACES,
        };
    }
    GemNumberDisplay::Number { precision: style.precision(value) }
}

fn value_display(value: f64, style: ValueStyle) -> GemNumberDisplay {
    if number_formatter::precision::abbreviates_value(style, value) {
        return GemNumberDisplay::Abbreviated;
    }
    if number_formatter::precision::is_value_dust(style, value) {
        return GemNumberDisplay::BelowThreshold {
            threshold: number_formatter::VALUE_DUST_THRESHOLD,
            places: number_formatter::VALUE_DUST_PLACES,
        };
    }
    GemNumberDisplay::Number {
        precision: number_formatter::precision::value(style, value).into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_an_amount_never_rounds_above_what_is_held() {
        assert_eq!(GemFormattedNumber::amount(5.205516, Some("ATOM".to_string()), ValueStyle::Auto).rounding, GemNumberRounding::TowardZero);
        assert_eq!(GemFormattedNumber::usd(5.205516).rounding, GemNumberRounding::ToNearest);
        assert_eq!(GemFormattedNumber::percentage(5.205516, GemPercentageStyle::Unsigned).rounding, GemNumberRounding::ToNearest);
    }

    #[test]
    fn test_a_currency_number_carries_its_code_and_its_precision() {
        let fiat = GemFormattedNumber::currency(12.3456, Currency::USD, GemCurrencyStyle::Fiat);
        assert_eq!(fiat.value, 12.3456);
        assert_eq!(fiat.unit, GemNumberUnit::Currency { code: "USD".to_string() });
        assert_eq!(
            fiat.display,
            GemNumberDisplay::Number {
                precision: GemPrecision::Fraction { min: 2, max: 2 }
            }
        );
    }

    #[test]
    fn test_only_an_abbreviating_style_reads_as_abbreviated() {
        assert_eq!(GemFormattedNumber::currency(1_000_000.0, Currency::USD, GemCurrencyStyle::Abbreviated).display, GemNumberDisplay::Abbreviated);
        assert_eq!(
            GemFormattedNumber::currency(1_000_000.0, Currency::USD, GemCurrencyStyle::Currency).display,
            GemNumberDisplay::Number {
                precision: GemPrecision::Fraction { min: 2, max: 2 }
            }
        );
    }

    #[test]
    fn test_only_a_short_currency_reads_dust_below_the_amount_threshold() {
        let price = GemFormattedNumber::currency(0.00000783, Currency::USD, GemCurrencyStyle::Short);
        assert_eq!(price.unit, GemNumberUnit::Currency { code: "USD".to_string() });
        assert_eq!(price.display, GemNumberDisplay::BelowThreshold { threshold: 0.0001, places: 4 });

        assert_eq!(
            GemFormattedNumber::currency(0.0001, Currency::USD, GemCurrencyStyle::Short).display,
            GemNumberDisplay::Number {
                precision: GemPrecision::Fraction { min: 2, max: 7 }
            },
            "the threshold itself still reads as a number"
        );
        assert_eq!(
            GemFormattedNumber::currency(0.00000783, Currency::USD, GemCurrencyStyle::Currency).display,
            GemNumberDisplay::Number {
                precision: GemPrecision::Fraction { min: 2, max: 9 }
            },
            "a chart or alert price keeps its digits"
        );
    }

    #[test]
    fn test_a_percentage_carries_its_sign_rule_with_it() {
        let signed = GemFormattedNumber::percentage(-2.0, GemPercentageStyle::Signed);
        assert_eq!(signed.value, -2.0);
        assert_eq!(signed.unit, GemNumberUnit::Percent);
        assert_eq!(signed.notation, GemNumberNotation::Signed);
        assert_eq!(
            signed.display,
            GemNumberDisplay::Number {
                precision: GemPrecision::Fraction { min: 2, max: 2 }
            }
        );

        assert_eq!(GemFormattedNumber::percentage(5.0, GemPercentageStyle::Unsigned).notation, GemNumberNotation::Plain);
    }

    #[test]
    fn test_a_stablecoin_change_that_rounds_to_zero_is_neither_up_nor_down() {
        assert_eq!(GemFormattedNumber::percentage(-0.001, GemPercentageStyle::Signed).tone, GemValueTone::Neutral);
        assert_eq!(GemFormattedNumber::percentage(0.004, GemPercentageStyle::Unsigned).toned().tone, GemValueTone::Neutral);
        assert_eq!(GemFormattedNumber::percentage(-0.006, GemPercentageStyle::Signed).tone, GemValueTone::Negative);
    }

    #[test]
    fn test_a_count_reads_as_a_plain_integer() {
        let count = GemFormattedNumber::count(21_000_000);
        assert_eq!(count.value, 21_000_000.0);
        assert_eq!(count.unit, GemNumberUnit::Plain);
        assert_eq!(
            count.display,
            GemNumberDisplay::Number {
                precision: GemPrecision::Fraction { min: 0, max: 0 }
            }
        );
        assert_eq!(count.notation, GemNumberNotation::Plain);
    }

    #[test]
    fn test_a_leverage_number_keeps_two_places_behind_the_multiplier() {
        let leverage = GemFormattedNumber::leverage(2.5);

        assert_eq!(leverage.unit, GemNumberUnit::Multiplier);
        assert_eq!(
            leverage.display,
            GemNumberDisplay::Number {
                precision: number_formatter::Precision::UP_TO_TWO_PLACES.into()
            },
            "a whole leverage reads 5x, not 5.00x"
        );
        assert_eq!(leverage.notation, GemNumberNotation::Plain);
    }

    #[test]
    fn test_only_a_signed_number_carries_a_direction() {
        assert_eq!(GemFormattedNumber::usd(-5.0).tone, GemValueTone::Plain, "a price is not up or down");
        assert_eq!(GemFormattedNumber::signed_usd(-5.0).tone, GemValueTone::Negative);
        assert_eq!(value_tone(1.0), GemValueTone::Positive);
        assert_eq!(value_tone(-1.0), GemValueTone::Negative);
        assert_eq!(value_tone(0.0), GemValueTone::Neutral);
        assert_eq!(value_tone(f64::NAN), GemValueTone::Neutral, "a value that is not a number is neither up nor down");
        assert_eq!(GemFormattedNumber::signed_usd(5.0).tone, GemValueTone::Positive);
        assert_eq!(GemFormattedNumber::signed_usd(0.0).tone, GemValueTone::Neutral);
        assert_eq!(GemFormattedNumber::percentage(-2.0, GemPercentageStyle::Signed).tone, GemValueTone::Negative);
        assert_eq!(GemFormattedNumber::percentage(-2.0, GemPercentageStyle::Unsigned).tone, GemValueTone::Plain);
        assert_eq!(
            GemFormattedNumber::percentage(-2.0, GemPercentageStyle::Unsigned).toned().tone,
            GemValueTone::Negative,
            "an unsigned percentage can still be asked for its direction"
        );
    }

    #[test]
    fn test_an_adaptive_number_keeps_two_places_from_one_up_and_four_digits_below() {
        assert_eq!(
            GemFormattedNumber::adaptive(100.0, Some("USDT".to_string())).display,
            GemNumberDisplay::Number {
                precision: GemPrecision::Fraction { min: 2, max: 2 }
            }
        );
        assert_eq!(
            GemFormattedNumber::adaptive(0.000838216, None).display,
            GemNumberDisplay::Number {
                precision: GemPrecision::Significant { max: 4 }
            }
        );
    }

    #[test]
    fn test_an_amount_carries_its_symbol_and_reads_dust_below_the_threshold() {
        let dust = GemFormattedNumber::amount(0.00001, Some("BTC".to_string()), ValueStyle::Short);
        assert_eq!(dust.unit, GemNumberUnit::Symbol { symbol: "BTC".to_string() });
        assert_eq!(dust.display, GemNumberDisplay::BelowThreshold { threshold: 0.0001, places: 4 });

        let plain = GemFormattedNumber::amount(0.5, None, ValueStyle::Auto);
        assert_eq!(plain.unit, GemNumberUnit::Plain);
        assert_eq!(
            plain.display,
            GemNumberDisplay::Number {
                precision: GemPrecision::Significant { max: 4 }
            }
        );
    }
}
