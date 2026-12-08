use std::collections::BTreeSet;
use std::str::FromStr;

use number_formatter::currency::add_thousands_separator;
use number_formatter::{Decimal, Precision, Rounding, ValueStyle};
use primitives::{Asset, Currency};

use super::{GemFormattedNumber, GemNumberDisplay, GemNumberNotation, GemNumberRounding, GemNumberUnit};
use crate::percentage::GemPercentageStyle;
use crate::precision::{GemCurrencyStyle, GemPrecision};

const PRODUCT: &str = include_str!("../../../../docs/PRODUCT.md");
const NUMBERS_SECTION: &str = "## Numbers";
const WHERE_USED_SECTION: &str = "### Where each format is used";
const TABLES: [&str; 11] = [
    "Money",
    "Money: In list rows",
    "Money: Totals and payments",
    "Money: Large values",
    "Amounts",
    "Amounts: Exact",
    "Amounts: Sent",
    "Amounts: In list rows",
    "Percentages",
    "Other numbers: Gas prices in Gwei, exchange rates and chart candle prices",
    "Other numbers: Leverage",
];

struct Row {
    line: usize,
    table: String,
    value: String,
    shows: String,
    rule: String,
}

fn numbers_rows() -> Vec<Row> {
    let mut rows = Vec::new();
    let mut heading = String::new();
    let mut lead = String::new();
    let mut rule = String::new();
    let mut in_numbers = false;
    for (index, line) in PRODUCT.lines().enumerate() {
        if line == NUMBERS_SECTION {
            in_numbers = true;
            continue;
        }
        if !in_numbers {
            continue;
        }
        if line.starts_with("## ") || line == WHERE_USED_SECTION {
            break;
        }
        if let Some(title) = line.strip_prefix("### ") {
            heading = title.to_string();
            lead.clear();
            rule.clear();
            continue;
        }
        if let Some((title, _)) = line.strip_prefix("**").and_then(|bold| bold.split_once("**")) {
            lead = title.trim_end_matches(':').to_string();
            rule.clear();
            continue;
        }
        let Some(cells) = line.strip_prefix('|').and_then(|cells| cells.strip_suffix('|')) else { continue };
        let cells: Vec<&str> = cells.split('|').map(str::trim).collect();
        let [value, shows, third] = cells[..] else { continue };
        if value == "Value" || value.starts_with("---") {
            continue;
        }
        if !third.is_empty() {
            rule = third.to_string();
        }
        rows.push(Row {
            line: index + 1,
            table: if lead.is_empty() { heading.clone() } else { format!("{heading}: {lead}") },
            value: value.to_string(),
            shows: shows.trim_matches('`').to_string(),
            rule: rule.clone(),
        });
    }
    rows
}

fn formatted(row: &Row) -> GemFormattedNumber {
    let value: f64 = row.value.parse().unwrap();
    match row.table.as_str() {
        "Money" if row.rule.contains("shows its sign") => GemFormattedNumber::signed_usd(value),
        "Money" => GemFormattedNumber::usd(value),
        "Money: In list rows" => GemFormattedNumber::currency(value, Currency::USD, GemCurrencyStyle::Short),
        "Money: Totals and payments" => GemFormattedNumber::currency(value, Currency::USD, GemCurrencyStyle::Fiat),
        "Money: Large values" => GemFormattedNumber::usd_abbreviated(value),
        "Amounts" => asset_amount(row, ValueStyle::Auto),
        "Amounts: Exact" => asset_amount(row, ValueStyle::Full),
        "Amounts: Sent" => asset_amount(row, ValueStyle::Medium),
        "Amounts: In list rows" => asset_amount(row, ValueStyle::Short),
        "Percentages" => GemFormattedNumber::percentage(value, percentage_style(row)),
        "Other numbers: Gas prices in Gwei, exchange rates and chart candle prices" => GemFormattedNumber::adaptive(value, None),
        "Other numbers: Leverage" => GemFormattedNumber::leverage(value),
        table => panic!("PRODUCT.md:{}: no formatter is mapped to the table `{table}`", row.line),
    }
}

fn asset_amount(row: &Row, style: ValueStyle) -> GemFormattedNumber {
    let (digits, scale) = Decimal::from_str(&row.value).unwrap().into_parts();
    let (_, symbol) = row.shows.rsplit_once(' ').unwrap();
    let asset = Asset {
        symbol: symbol.to_string(),
        decimals: scale as u32,
        ..Asset::mock()
    };
    GemFormattedNumber::asset_amount(&digits, &asset, style)
}

fn percentage_style(row: &Row) -> GemPercentageStyle {
    if row.rule.starts_with("a change") {
        GemPercentageStyle::Signed
    } else if row.rule.starts_with("a rate") {
        GemPercentageStyle::Unsigned
    } else if row.rule.starts_with("a preset") {
        GemPercentageStyle::UnsignedCompact
    } else {
        panic!("PRODUCT.md:{}: no percentage style is mapped to `{}`", row.line, row.rule)
    }
}

fn render_en_us(number: &GemFormattedNumber) -> String {
    let sign = if number.value < 0.0 {
        "-"
    } else if number.value > 0.0 && number.notation == GemNumberNotation::Signed {
        "+"
    } else {
        ""
    };
    let magnitude = Decimal::from_str(number.exact.as_deref().unwrap_or(&number.value.abs().to_string())).unwrap();
    let rounding = match number.rounding {
        GemNumberRounding::ToNearest => Rounding::HalfEven,
        GemNumberRounding::TowardZero => Rounding::Down,
        GemNumberRounding::AwayFromZero => Rounding::Up,
    };
    let (prefix, body) = match &number.display {
        GemNumberDisplay::Number { precision } => {
            let (min, max) = match *precision {
                GemPrecision::Fraction { min, max } => (min, max),
                GemPrecision::Significant { max } => (0, Precision::Significant { max }.fraction_places(number.value)),
            };
            ("", fraction(&magnitude, min, max, rounding))
        }
        GemNumberDisplay::Abbreviated => {
            let (exponent, suffix) = [(12, "T"), (9, "B"), (6, "M"), (3, "K")].into_iter().find(|(exponent, _)| magnitude >= Decimal::from(10_i64.pow(*exponent))).unwrap();
            let (digits, scale) = magnitude.into_parts();
            ("", format!("{}{suffix}", fraction(&Decimal::new(digits, scale + i64::from(exponent)), 0, 2, rounding)))
        }
        GemNumberDisplay::BelowThreshold { threshold, places } => ("<", fraction(&Decimal::from_str(&threshold.to_string()).unwrap(), *places, *places, rounding)),
    };
    let text = match &number.unit {
        GemNumberUnit::Currency { .. } => format!("{sign}{prefix}${body}"),
        GemNumberUnit::Symbol { symbol } => format!("{sign}{prefix}{body} {symbol}"),
        GemNumberUnit::Percent => format!("{sign}{prefix}{body}%"),
        GemNumberUnit::Multiplier => format!("{sign}{prefix}{body}x"),
        GemNumberUnit::Plain => format!("{sign}{prefix}{body}"),
    };
    match number.notation {
        GemNumberNotation::Parenthesised => format!("({text})"),
        GemNumberNotation::Plain | GemNumberNotation::Signed => text,
    }
}

fn fraction(magnitude: &Decimal, min: usize, max: usize, rounding: Rounding) -> String {
    let rounded = magnitude.with_scale_round(max as i64, rounding).to_plain_string();
    let (integer, decimals) = rounded.split_once('.').unwrap_or((&rounded, ""));
    let decimals = &decimals[..decimals.trim_end_matches('0').len().max(min)];
    let plain = if decimals.is_empty() { integer.to_string() } else { format!("{integer}.{decimals}") };
    add_thousands_separator(&plain, ',', '.')
}

#[test]
fn test_product_numbers_tables_render_as_written() {
    let rows = numbers_rows();

    assert_eq!(rows.iter().map(|row| row.table.as_str()).collect::<BTreeSet<_>>(), BTreeSet::from(TABLES));

    let mismatches: Vec<String> = rows
        .iter()
        .filter_map(|row| {
            let rendered = render_en_us(&formatted(row));
            (rendered != row.shows).then(|| format!("PRODUCT.md:{} `{}` reads `{}` in the table and `{rendered}` in Core", row.line, row.value, row.shows))
        })
        .collect();
    assert_eq!(mismatches, Vec::<String>::new());
}

#[test]
fn test_render_en_us_reads_as_the_apps_render() {
    assert_eq!(render_en_us(&GemFormattedNumber::signed_usd(0.0)), "$0.00");
    assert_eq!(render_en_us(&GemFormattedNumber::percentage(-2.0, GemPercentageStyle::Unsigned).in_parentheses()), "(-2.00%)");
    assert_eq!(render_en_us(&GemFormattedNumber::count(21_000_000)), "21,000,000");
}
