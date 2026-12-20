// SPDX-License-Identifier: Zlib

//! I1: plural categories and number/date formatting with `icu` (compiled data).

use icu::decimal::DecimalFormatter;
use icu::locale::locale;
use icu::plurals::{PluralCategory, PluralRules};

fn cat(rules: &PluralRules, n: u32) -> &'static str {
    match rules.category_for(n) {
        PluralCategory::Zero => "zero",
        PluralCategory::One => "one",
        PluralCategory::Two => "two",
        PluralCategory::Few => "few",
        PluralCategory::Many => "many",
        PluralCategory::Other => "other",
    }
}

fn dates() {
    use icu::calendar::Date;
    use icu::datetime::{DateTimeFormatter, fieldsets::YMD};
    let date = Date::try_new_iso(2026, 12, 20).expect("date");
    for (name, loc) in [
        ("en", icu::locale::Locale::from(locale!("en"))),
        ("es", locale!("es").into()),
        ("ar", locale!("ar").into()),
        ("ja", locale!("ja").into()),
    ] {
        let f = DateTimeFormatter::try_new((&loc).into(), YMD::long()).expect("date data");
        println!("{name}: {}", f.format(&date));
    }
}

fn main() {
    dates();
    let tests: [(&str, icu::locale::Locale, &[u32]); 4] = [
        ("en", locale!("en").into(), &[0, 1, 2, 5]),
        ("es", locale!("es").into(), &[0, 1, 2, 1_000_000]),
        ("ar", locale!("ar").into(), &[0, 1, 2, 3, 11, 100]),
        ("ja", locale!("ja").into(), &[0, 1, 2]),
    ];
    for (name, loc, nums) in tests {
        let rules = PluralRules::try_new_cardinal((&loc).into()).expect("plural data");
        let out: Vec<String> = nums.iter().map(|n| format!("{n}={}", cat(&rules, *n))).collect();
        println!("{name}: {}", out.join(" "));
        let fmt = DecimalFormatter::try_new((&loc).into(), Default::default()).expect("decimal data");
        println!("  1234567 -> {}", fmt.format(&1_234_567i64.into()));
    }
}
