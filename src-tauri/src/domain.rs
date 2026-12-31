use chrono::{Datelike, Duration, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

static UID_COUNTER: AtomicU64 = AtomicU64::new(1);

pub fn generate_uid(prefix: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = UID_COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let host = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_default();
    let mut hasher = DefaultHasher::new();
    host.hash(&mut hasher);
    let host_tag = (hasher.finish() & 0xffff_ffff) as u32;
    format!("{prefix}-{host_tag:08x}-{pid:x}-{nanos:x}-{seq:x}")
}

pub const GUARDIAN_RELATIONS: [&str; 8] =
    ["Ba", "Mẹ", "Anh", "Chị", "Ông", "Bà", "Cô", "Chưa xác định"];

pub const MEDICATION_FORMS: [&str; 5] = ["TP", "gói", "viên", "ống", "siro"];
pub const DEFAULT_MEDICATION_FORM: &str = "TP";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AgeInfo {
    pub display: String,
    pub total_months: i32,
    pub total_days: i64,
}

pub fn calculate_age(dob: NaiveDate, reference: NaiveDate) -> Result<AgeInfo, String> {
    if dob > reference {
        return Err("Ngày sinh không thể lớn hơn ngày tham chiếu".to_string());
    }

    let total_days = (reference - dob).num_days();
    let total_months = (reference.year() - dob.year()) * 12
        + (reference.month() as i32 - dob.month() as i32)
        - if reference.day() < dob.day() { 1 } else { 0 };

    let display = if total_months < 1 {
        format!("{total_days} ngày tuổi")
    } else if total_months <= 39 {
        format!("{total_months} tháng")
    } else {
        let years = total_months / 12;
        match total_months % 12 {
            0..=3 => format!("{years} tuổi"),
            4..=8 => format!("{years}.5 tuổi"),
            _ => format!("{} tuổi", years + 1),
        }
    };

    Ok(AgeInfo {
        display,
        total_months,
        total_days,
    })
}

pub fn normalize_vietnamese(input: &str) -> String {
    let stripped: String = input
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .map(|c| match c {
            'đ' | 'Đ' => 'd',
            other => other,
        })
        .collect();

    stripped
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn normalize_phone(input: &str) -> String {
    input.chars().filter(char::is_ascii_digit).collect()
}

pub fn validate_phone(raw: &str) -> Result<(String, String), String> {
    let trimmed = raw.trim();
    let digits = normalize_phone(trimmed);
    if digits.len() < 3 {
        return Err("Số điện thoại không hợp lệ (cần ít nhất 3 chữ số)".to_string());
    }
    Ok((trimmed.to_string(), digits))
}

pub fn validate_weight_kg(weight: Option<f64>) -> Result<Option<f64>, String> {
    match weight {
        None => Ok(None),
        Some(w) if w.is_finite() && w > 0.0 && w <= 300.0 => Ok(Some(w)),
        Some(_) => Err("Cân nặng phải nằm trong khoảng (0, 300] kg".to_string()),
    }
}

pub fn parse_weight_kg(raw: Option<&str>) -> Result<Option<f64>, String> {
    let Some(text) = raw else {
        return Ok(None);
    };
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }

    let normalized = trimmed.replace(',', ".");
    let parsed: f64 = normalized
        .parse()
        .map_err(|_| "Cân nặng không hợp lệ".to_string())?;
    validate_weight_kg(Some(parsed))
}

pub fn validate_guardian_relation(relation: &str) -> Result<&'static str, String> {
    GUARDIAN_RELATIONS
        .iter()
        .copied()
        .find(|&valid| valid == relation)
        .ok_or_else(|| "Quan hệ người giám hộ không hợp lệ".to_string())
}

pub fn validate_medication_form(form: &str) -> Result<&'static str, String> {
    let trimmed = form.trim();
    if trimmed.is_empty() {
        return Ok(DEFAULT_MEDICATION_FORM);
    }
    MEDICATION_FORMS
        .iter()
        .copied()
        .find(|&valid| valid == trimmed)
        .ok_or_else(|| "Dạng thuốc không hợp lệ".to_string())
}

pub fn compute_followup_date(
    visit_date: NaiveDate,
    treatment_days: Option<i32>,
) -> Result<Option<NaiveDate>, String> {
    let Some(days) = treatment_days else {
        return Ok(None);
    };
    if !(1..=3650).contains(&days) {
        return Err("Số ngày điều trị phải từ 1 đến 3650 ngày".to_string());
    }

    visit_date
        .checked_add_signed(Duration::days(i64::from(days)))
        .map(Some)
        .ok_or_else(|| "Ngày tái khám vượt quá giới hạn hợp lệ".to_string())
}

pub fn parse_iso_date(s: &str) -> Result<NaiveDate, String> {
    let trimmed = s.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..7].iter().all(u8::is_ascii_digit)
        || !bytes[8..10].iter().all(u8::is_ascii_digit)
    {
        return Err("Ngày phải có định dạng YYYY-MM-DD".to_string());
    }

    NaiveDate::parse_from_str(trimmed, "%Y-%m-%d").map_err(|_| "Ngày không hợp lệ".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).expect("valid test date")
    }

    #[test]
    fn age_boundaries_and_rounding() {
        let cases = [
            (d(2026, 12, 29), d(2026, 12, 29), "0 ngày tuổi"),
            (d(2026, 12, 17), d(2026, 12, 29), "12 ngày tuổi"),
            (d(2026, 1, 31), d(2026, 2, 28), "28 ngày tuổi"),
            (d(2026, 11, 29), d(2026, 12, 29), "1 tháng"),
            (d(2023, 9, 29), d(2026, 12, 29), "39 tháng"),
            (d(2023, 8, 29), d(2026, 12, 29), "3.5 tuổi"),
            (d(2023, 4, 29), d(2026, 12, 29), "3.5 tuổi"),
            (d(2023, 3, 29), d(2026, 12, 29), "4 tuổi"),
            (d(2022, 12, 29), d(2026, 12, 29), "4 tuổi"),
            (d(2022, 9, 29), d(2026, 12, 29), "4 tuổi"),
            (d(2022, 8, 29), d(2026, 12, 29), "4.5 tuổi"),
            (d(2022, 4, 29), d(2026, 12, 29), "4.5 tuổi"),
            (d(2022, 3, 29), d(2026, 12, 29), "5 tuổi"),
            (d(2020, 2, 29), d(2025, 2, 28), "5 tuổi"),
        ];

        for (dob, reference, expected) in cases {
            let age = calculate_age(dob, reference)
                .unwrap_or_else(|e| panic!("unexpected error for {dob} -> {reference}: {e}"));
            assert_eq!(age.display, expected, "dob={dob}, ref={reference}");
        }

        let sample = calculate_age(d(2026, 11, 29), d(2026, 12, 29)).unwrap();
        let json = serde_json::to_value(&sample).unwrap();
        assert_eq!(json["display"], "1 tháng");
        assert_eq!(json["totalMonths"], 1);
        assert_eq!(json["totalDays"], 30);

        assert!(calculate_age(d(2027, 1, 1), d(2026, 12, 29)).is_err());
    }

    #[test]
    fn vietnamese_normalization_nfc_nfd_and_d_stroke() {
        assert_eq!(normalize_vietnamese("Nguyễn Minh Anh"), "nguyen minh anh");
        assert_eq!(
            normalize_vietnamese("Nguye\u{0302}\u{0303}n Minh Anh"),
            "nguyen minh anh"
        );
        assert_eq!(normalize_vietnamese("  Đà   Nẵng - đồi  "), "da nang - doi");
    }

    #[test]
    fn weight_and_followup_validation() {
        assert_eq!(parse_weight_kg(None), Ok(None));
        assert_eq!(parse_weight_kg(Some("  ")), Ok(None));
        assert_eq!(parse_weight_kg(Some("14,5")), Ok(Some(14.5)));
        assert_eq!(parse_weight_kg(Some("3.2")), Ok(Some(3.2)));
        assert_eq!(parse_weight_kg(Some("300")), Ok(Some(300.0)));

        assert!(parse_weight_kg(Some("0")).is_err());
        assert!(parse_weight_kg(Some("-2.5")).is_err());
        assert!(parse_weight_kg(Some("300.1")).is_err());
        assert!(parse_weight_kg(Some("abc")).is_err());
        assert!(validate_weight_kg(Some(f64::NAN)).is_err());
        assert!(validate_weight_kg(Some(f64::INFINITY)).is_err());

        assert_eq!(
            compute_followup_date(d(2026, 12, 29), Some(5)),
            Ok(Some(d(2027, 1, 3)))
        );
        assert_eq!(compute_followup_date(d(2026, 12, 29), None), Ok(None));
        assert!(compute_followup_date(d(2026, 12, 29), Some(0)).is_err());
        assert!(compute_followup_date(d(2026, 12, 29), Some(-3)).is_err());
        assert!(compute_followup_date(d(2026, 12, 29), Some(3651)).is_err());

        assert_eq!(validate_guardian_relation("Mẹ"), Ok("Mẹ"));
        assert!(validate_guardian_relation("Chú").is_err());

        assert_eq!(validate_medication_form(""), Ok("TP"));
        assert_eq!(validate_medication_form("  "), Ok("TP"));
        for form in ["TP", "gói", "viên", "ống", "siro"] {
            assert_eq!(validate_medication_form(form), Ok(form));
        }
        assert!(validate_medication_form("chai").is_err());

        assert_eq!(normalize_phone("0901 234.567"), "0901234567");
        assert_eq!(normalize_phone("+84-901-234-567 (Mẹ)"), "84901234567");
        assert_eq!(
            validate_phone(" 0901 234 567 "),
            Ok(("0901 234 567".to_string(), "0901234567".to_string()))
        );
        assert!(validate_phone("abc").is_err());
        assert!(validate_phone("12").is_err());

        assert_eq!(parse_iso_date("2026-12-29"), Ok(d(2026, 12, 29)));
        assert!(parse_iso_date("2026-02-30").is_err());
        assert!(parse_iso_date("2026-2-9").is_err());
    }
}
