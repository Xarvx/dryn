// SPDX-License-Identifier: Zlib

//! I1: load plurals, decimals and dates from a data blob file at run time (lazy, from bytes).
//! Usage: blob <path-to-blob>

use icu::calendar::Date;
use icu::datetime::{DateTimeFormatter, fieldsets::YMD};
use icu::decimal::DecimalFormatter;
use icu::locale::locale;
use icu::plurals::PluralRules;
use icu_provider_blob::BlobDataProvider;

fn main() {
    let path = std::env::args().nth(1).expect("blob path");
    let bytes = std::fs::read(&path).expect("read blob");
    println!("blob size: {} bytes", bytes.len());
    let provider = BlobDataProvider::try_new_from_blob(bytes.into()).expect("valid blob");
    for (name, loc) in [
        ("en", icu::locale::Locale::from(locale!("en"))),
        ("es", locale!("es").into()),
        ("ar", locale!("ar").into()),
        ("ja", locale!("ja").into()),
    ] {
        let rules = PluralRules::try_new_cardinal_with_buffer_provider(&provider, (&loc).into())
            .expect("plural");
        let fmt = DecimalFormatter::try_new_with_buffer_provider(&provider, (&loc).into(), Default::default())
            .expect("decimal");
        let df = DateTimeFormatter::try_new_with_buffer_provider(&provider, (&loc).into(), YMD::long())
            .expect("date");
        let date = Date::try_new_iso(2026, 12, 20).expect("date");
        println!(
            "{name}: plural(11)={:?} number={} date={}",
            rules.category_for(11u32),
            fmt.format(&1_234_567i64.into()),
            df.format(&date)
        );
    }
    // A language that is not in the blob must fail cleanly, not panic.
    let fr = icu::locale::Locale::from(locale!("fr"));
    println!("fr plural: {:?}", PluralRules::try_new_cardinal_with_buffer_provider(&provider, (&fr).into()).is_err());
}
