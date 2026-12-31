use crate::domain::{
    calculate_age, compute_followup_date, generate_uid, normalize_phone, normalize_vietnamese,
    parse_iso_date, validate_guardian_relation, validate_medication_form, validate_phone,
    validate_weight_kg, DEFAULT_MEDICATION_FORM,
};
use chrono::{Datelike, Duration, NaiveDate};
use rusqlite::{params, params_from_iter, types::Value, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PatientInput {
    pub full_name: String,
    pub dob: String,
    pub address: String,
    pub guardian_name: String,
    pub guardian_relation: String,
    #[serde(default)]
    pub phones: Vec<String>,
    pub notes: String,
}

fn default_medication_form() -> String {
    DEFAULT_MEDICATION_FORM.to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MedicationItem {
    pub drug_name: String,
    pub dosage: String,
    #[serde(default = "default_medication_form")]
    pub form: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VisitInput {
    pub patient_id: i64,
    pub visit_date: String,
    pub visit_type: String,
    pub weight_kg: Option<f64>,
    pub diagnosis: String,
    pub treatment_days: Option<i32>,
    pub followup_date: Option<String>,
    pub medications: Vec<MedicationItem>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PatientFilter {
    pub search: Option<String>,
    pub followup_filter: Option<String>,
    pub visit_date_filter: Option<String>,
    pub specific_visit_date: Option<String>,
    pub has_notes_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PatientSummary {
    pub id: i64,
    pub full_name: String,
    pub dob: String,
    pub age_display: String,
    pub address: String,
    pub guardian_name: String,
    pub guardian_relation: String,
    pub phones: Vec<String>,
    pub has_notes: bool,
    pub latest_visit_date: Option<String>,
    pub latest_followup_date: Option<String>,
    pub latest_weight_kg: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VisitDetail {
    pub id: i64,
    pub patient_id: i64,
    pub visit_date: String,
    pub visit_type: String,
    pub age_at_visit: String,
    pub weight_kg: Option<f64>,
    pub diagnosis: String,
    pub treatment_days: Option<i32>,
    pub followup_date: Option<String>,
    pub medications: Vec<MedicationItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PatientDetail {
    pub id: i64,
    pub full_name: String,
    pub dob: String,
    pub age_display: String,
    pub address: String,
    pub guardian_name: String,
    pub guardian_relation: String,
    pub phones: Vec<String>,
    pub notes: String,
    pub latest_weight_kg: Option<f64>,
    pub latest_weight_date: Option<String>,
    pub visits: Vec<VisitDetail>,
}

struct ValidatedPatient {
    full_name: String,
    full_name_norm: String,
    dob: String,
    address: String,
    address_norm: String,
    guardian_name: String,
    guardian_name_norm: String,
    guardian_relation: &'static str,
    phones: Vec<(String, String)>,
    notes: String,
}

struct ValidatedVisit {
    visit_date: String,
    visit_type: String,
    weight_kg: Option<f64>,
    diagnosis: String,
    treatment_days: Option<i32>,
    followup_date: Option<String>,
    medications: Vec<(String, String, String, &'static str)>,
}

fn db_err(context: &str, err: rusqlite::Error) -> String {
    format!("{context}: {err}")
}

fn format_date(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

fn escape_like(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' | '%' | '_' => {
                out.push('\\');
                out.push(ch);
            }
            other => out.push(other),
        }
    }
    out
}

fn validate_patient_input(
    input: &PatientInput,
    today: NaiveDate,
) -> Result<ValidatedPatient, String> {
    let full_name = input.full_name.trim().to_string();
    if full_name.is_empty() {
        return Err("Họ tên bệnh nhân không được để trống".to_string());
    }

    let dob_date = parse_iso_date(&input.dob)?;
    if dob_date > today {
        return Err("Ngày sinh không thể lớn hơn ngày hiện tại".to_string());
    }

    let guardian_relation = validate_guardian_relation(&input.guardian_relation)?;
    let address = input.address.trim().to_string();
    let guardian_name = input.guardian_name.trim().to_string();
    let notes = input.notes.trim().to_string();

    let mut phones = Vec::new();
    for raw_phone in &input.phones {
        if raw_phone.trim().is_empty() {
            continue;
        }
        phones.push(validate_phone(raw_phone)?);
    }

    Ok(ValidatedPatient {
        full_name_norm: normalize_vietnamese(&full_name),
        full_name,
        dob: format_date(dob_date),
        address_norm: normalize_vietnamese(&address),
        address,
        guardian_name_norm: normalize_vietnamese(&guardian_name),
        guardian_name,
        guardian_relation,
        phones,
        notes,
    })
}

fn validate_visit_input(conn: &Connection, input: &VisitInput) -> Result<ValidatedVisit, String> {
    let dob_raw: String = conn
        .query_row(
            "SELECT dob FROM patients WHERE id = ?1",
            [input.patient_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| db_err("Không thể kiểm tra bệnh nhân", e))?
        .ok_or_else(|| "Không tìm thấy bệnh nhân".to_string())?;
    let dob_date = parse_iso_date(&dob_raw)?;

    let visit_date = parse_iso_date(&input.visit_date)?;
    if visit_date < dob_date {
        return Err("Ngày khám không thể nhỏ hơn ngày sinh".to_string());
    }

    if input.visit_type != "new" && input.visit_type != "followup" {
        return Err("Loại đợt khám phải là 'new' hoặc 'followup'".to_string());
    }

    let weight_kg = validate_weight_kg(input.weight_kg)?;
    let computed_followup = compute_followup_date(visit_date, input.treatment_days)?;
    let followup_date_parsed = match input.followup_date.as_deref().map(str::trim) {
        Some(s) if !s.is_empty() => Some(parse_iso_date(s)?),
        _ => computed_followup,
    };
    if let Some(fd) = followup_date_parsed {
        if fd < visit_date {
            return Err("Ngày tái khám không thể nhỏ hơn ngày khám".to_string());
        }
    }
    let followup_date = followup_date_parsed.map(format_date);

    let mut medications = Vec::new();
    for m in &input.medications {
        let drug_name = m.drug_name.trim();
        if drug_name.is_empty() {
            continue;
        }
        let form = validate_medication_form(&m.form)?;
        medications.push((
            drug_name.to_string(),
            normalize_vietnamese(drug_name),
            m.dosage.trim().to_string(),
            form,
        ));
    }

    Ok(ValidatedVisit {
        visit_date: format_date(visit_date),
        visit_type: input.visit_type.clone(),
        weight_kg,
        diagnosis: input.diagnosis.trim().to_string(),
        treatment_days: input.treatment_days,
        followup_date,
        medications,
    })
}

pub(crate) fn insert_medications(
    tx: &Transaction<'_>,
    visit_id: i64,
    medications: &[(String, String, String, &'static str)],
) -> Result<(), String> {
    if medications.is_empty() {
        return Ok(());
    }
    let mut stmt = tx
        .prepare(
            "INSERT INTO visit_medications (visit_id, sort_order, drug_name, drug_name_norm, dosage, form)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )
        .map_err(|e| db_err("Không thể chuẩn bị câu lệnh lưu thuốc", e))?;

    for (idx, (drug_name, drug_name_norm, dosage, form)) in medications.iter().enumerate() {
        stmt.execute(params![visit_id, idx as i64, drug_name, drug_name_norm, dosage, form])
            .map_err(|e| db_err("Không thể lưu dòng thuốc", e))?;
    }
    Ok(())
}

pub(crate) fn insert_patient_phones(
    tx: &Transaction<'_>,
    patient_id: i64,
    phones: &[(String, String)],
) -> Result<(), String> {
    if phones.is_empty() {
        return Ok(());
    }
    let mut stmt = tx
        .prepare(
            "INSERT INTO patient_phones (patient_id, sort_order, phone, phone_norm)
             VALUES (?1, ?2, ?3, ?4)",
        )
        .map_err(|e| db_err("Không thể chuẩn bị câu lệnh lưu số điện thoại", e))?;

    for (idx, (phone, phone_norm)) in phones.iter().enumerate() {
        stmt.execute(params![patient_id, idx as i64, phone, phone_norm])
            .map_err(|e| db_err("Không thể lưu số điện thoại", e))?;
    }
    Ok(())
}

pub fn create_patient(
    conn: &Connection,
    input: &PatientInput,
    today: NaiveDate,
    now_iso: &str,
) -> Result<i64, String> {
    let p = validate_patient_input(input, today)?;
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| db_err("Không thể bắt đầu transaction tạo bệnh nhân", e))?;
    let uid = generate_uid("p");
    tx.execute(
        "INSERT INTO patients (
            uid, full_name, full_name_norm, dob,
            address, address_norm,
            guardian_name, guardian_name_norm, guardian_relation,
            notes, created_at, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            uid,
            p.full_name,
            p.full_name_norm,
            p.dob,
            p.address,
            p.address_norm,
            p.guardian_name,
            p.guardian_name_norm,
            p.guardian_relation,
            p.notes,
            now_iso,
            now_iso,
        ],
    )
    .map_err(|e| db_err("Không thể tạo hồ sơ bệnh nhân", e))?;

    let patient_id = tx.last_insert_rowid();
    insert_patient_phones(&tx, patient_id, &p.phones)?;
    tx.commit()
        .map_err(|e| db_err("Không thể commit tạo hồ sơ bệnh nhân", e))?;

    Ok(patient_id)
}

pub fn update_patient(
    conn: &Connection,
    id: i64,
    input: &PatientInput,
    today: NaiveDate,
    now_iso: &str,
) -> Result<(), String> {
    let p = validate_patient_input(input, today)?;
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| db_err("Không thể bắt đầu transaction cập nhật bệnh nhân", e))?;

    let has_earlier_visit: Option<i64> = tx
        .query_row(
            "SELECT 1 FROM visits WHERE patient_id = ?1 AND visit_date < ?2 LIMIT 1",
            params![id, p.dob],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| db_err("Không thể kiểm tra ngày khám hiện có", e))?;
    if has_earlier_visit.is_some() {
        return Err("Ngày sinh không thể lớn hơn ngày khám đã lưu".to_string());
    }

    let affected = tx
        .execute(
            "UPDATE patients SET
                full_name = ?1,
                full_name_norm = ?2,
                dob = ?3,
                address = ?4,
                address_norm = ?5,
                guardian_name = ?6,
                guardian_name_norm = ?7,
                guardian_relation = ?8,
                notes = ?9,
                updated_at = ?10
             WHERE id = ?11",
            params![
                p.full_name,
                p.full_name_norm,
                p.dob,
                p.address,
                p.address_norm,
                p.guardian_name,
                p.guardian_name_norm,
                p.guardian_relation,
                p.notes,
                now_iso,
                id,
            ],
        )
        .map_err(|e| db_err("Không thể cập nhật hồ sơ bệnh nhân", e))?;

    if affected == 0 {
        return Err("Không tìm thấy bệnh nhân để cập nhật".to_string());
    }
    tx.execute("DELETE FROM patient_phones WHERE patient_id = ?1", [id])
        .map_err(|e| db_err("Không thể cập nhật danh sách số điện thoại", e))?;
    insert_patient_phones(&tx, id, &p.phones)?;
    tx.commit()
        .map_err(|e| db_err("Không thể commit cập nhật hồ sơ bệnh nhân", e))?;
    Ok(())
}

pub fn delete_patient(conn: &Connection, id: i64) -> Result<(), String> {
    let affected = conn
        .execute("DELETE FROM patients WHERE id = ?1", [id])
        .map_err(|e| db_err("Không thể xóa hồ sơ bệnh nhân", e))?;

    if affected == 0 {
        return Err("Không tìm thấy bệnh nhân để xóa".to_string());
    }
    Ok(())
}

pub fn get_patient_detail(
    conn: &Connection,
    id: i64,
    today: NaiveDate,
) -> Result<PatientDetail, String> {
    let (full_name, dob, address, guardian_name, guardian_relation, notes): (
        String,
        String,
        String,
        String,
        String,
        String,
    ) = conn
        .query_row(
            "SELECT full_name, dob, address, guardian_name, guardian_relation, notes
             FROM patients WHERE id = ?1",
            [id],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                ))
            },
        )
        .optional()
        .map_err(|e| db_err("Không thể đọc hồ sơ bệnh nhân", e))?
        .ok_or_else(|| "Không tìm thấy bệnh nhân".to_string())?;

    let dob_date = parse_iso_date(&dob)?;
    let age_display = calculate_age(dob_date, today)?.display;

    let mut phone_stmt = conn
        .prepare(
            "SELECT phone FROM patient_phones
             WHERE patient_id = ?1
             ORDER BY sort_order ASC, id ASC",
        )
        .map_err(|e| db_err("Không thể đọc số điện thoại bệnh nhân", e))?;
    let phones: Vec<String> = phone_stmt
        .query_map([id], |row| row.get::<_, String>(0))
        .map_err(|e| db_err("Không thể truy vấn số điện thoại bệnh nhân", e))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| db_err("Không thể đọc dòng số điện thoại", e))?;

    let mut meds_by_visit: HashMap<i64, Vec<MedicationItem>> = HashMap::new();
    let mut med_stmt = conn
        .prepare(
            "SELECT m.visit_id, m.drug_name, m.dosage, m.form
             FROM visit_medications m
             JOIN visits v ON v.id = m.visit_id
             WHERE v.patient_id = ?1
             ORDER BY m.visit_id, m.sort_order ASC, m.id ASC",
        )
        .map_err(|e| db_err("Không thể đọc đơn thuốc", e))?;

    let med_rows = med_stmt
        .query_map([id], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                MedicationItem {
                    drug_name: row.get(1)?,
                    dosage: row.get(2)?,
                    form: row.get(3)?,
                },
            ))
        })
        .map_err(|e| db_err("Không thể truy vấn đơn thuốc", e))?;
    for row in med_rows {
        let (visit_id, item) = row.map_err(|e| db_err("Không thể đọc dòng thuốc", e))?;
        meds_by_visit.entry(visit_id).or_default().push(item);
    }

    let mut visit_stmt = conn
        .prepare(
            "SELECT id, patient_id, visit_date, visit_type, weight_kg, diagnosis, treatment_days, followup_date
             FROM visits
             WHERE patient_id = ?1
             ORDER BY visit_date DESC, id DESC",
        )
        .map_err(|e| db_err("Không thể đọc danh sách đợt khám", e))?;

    let visit_rows = visit_stmt
        .query_map([id], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Option<f64>>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, Option<i32>>(6)?,
                row.get::<_, Option<String>>(7)?,
            ))
        })
        .map_err(|e| db_err("Không thể truy vấn đợt khám", e))?;

    let mut visits = Vec::new();
    for row in visit_rows {
        let (vid, patient_id, visit_date, visit_type, weight_kg, diagnosis, treatment_days, followup_date) =
            row.map_err(|e| db_err("Không thể đọc dữ liệu đợt khám", e))?;
        let age_at_visit = calculate_age(dob_date, parse_iso_date(&visit_date)?)?.display;
        let medications = meds_by_visit.remove(&vid).unwrap_or_default();
        visits.push(VisitDetail {
            id: vid,
            patient_id,
            visit_date,
            visit_type,
            age_at_visit,
            weight_kg,
            diagnosis,
            treatment_days,
            followup_date,
            medications,
        });
    }

    let (latest_weight_kg, latest_weight_date) = visits
        .iter()
        .find(|v| v.weight_kg.is_some())
        .map(|v| (v.weight_kg, Some(v.visit_date.clone())))
        .unwrap_or((None, None));

    Ok(PatientDetail {
        id,
        full_name,
        dob,
        age_display,
        address,
        guardian_name,
        guardian_relation,
        phones,
        notes,
        latest_weight_kg,
        latest_weight_date,
        visits,
    })
}

pub fn list_patients(
    conn: &Connection,
    filter: &PatientFilter,
    today: NaiveDate,
) -> Result<Vec<PatientSummary>, String> {
    let mut clauses: Vec<&'static str> = Vec::new();
    let mut params: Vec<Value> = Vec::new();

    if let Some(raw_search) = &filter.search {
        let norm = normalize_vietnamese(raw_search);
        let phone_digits = normalize_phone(raw_search);
        let has_letters = raw_search.chars().any(char::is_alphabetic);
        if !norm.is_empty() {
            let name_pattern = format!("%{}%", escape_like(&norm));
            if !phone_digits.is_empty() && !has_letters {
                let phone_pattern = format!("%{}%", escape_like(&phone_digits));
                clauses.push(
                    "(p.full_name_norm LIKE ? ESCAPE '\\' \
                      OR EXISTS (SELECT 1 FROM patient_phones pp WHERE pp.patient_id = p.id AND pp.phone_norm LIKE ? ESCAPE '\\'))",
                );
                params.push(Value::Text(name_pattern));
                params.push(Value::Text(phone_pattern));
            } else {
                clauses.push("p.full_name_norm LIKE ? ESCAPE '\\'");
                params.push(Value::Text(name_pattern));
            }
        }
    }

    let today_str = format_date(today);
    match filter.followup_filter.as_deref() {
        None | Some("all") => {}
        Some("today") => {
            clauses.push("lv.followup_date = ?");
            params.push(Value::Text(today_str.clone()));
        }
        Some("next_7_days") => {
            let end = format_date(today + Duration::days(7));
            clauses.push("lv.followup_date >= ? AND lv.followup_date <= ?");
            params.push(Value::Text(today_str.clone()));
            params.push(Value::Text(end));
        }
        Some("overdue_30d") => {
            let start = format_date(today - Duration::days(30));
            clauses.push("lv.followup_date >= ? AND lv.followup_date < ?");
            params.push(Value::Text(start));
            params.push(Value::Text(today_str.clone()));
        }
        Some(other) => {
            return Err(format!("Bộ lọc tái khám không hợp lệ: {other}"));
        }
    }

    match filter.visit_date_filter.as_deref() {
        None | Some("all") => {}
        Some("today") => {
            clauses.push("EXISTS (SELECT 1 FROM visits v WHERE v.patient_id = p.id AND v.visit_date = ?)");
            params.push(Value::Text(today_str.clone()));
        }
        Some("last_7_days") => {
            let start = format_date(today - Duration::days(6));
            clauses.push(
                "EXISTS (SELECT 1 FROM visits v WHERE v.patient_id = p.id AND v.visit_date >= ? AND v.visit_date <= ?)",
            );
            params.push(Value::Text(start));
            params.push(Value::Text(today_str));
        }
        Some("this_month") => {
            let month_prefix = format!("{:04}-{:02}", today.year(), today.month());
            clauses.push(
                "EXISTS (SELECT 1 FROM visits v WHERE v.patient_id = p.id AND substr(v.visit_date, 1, 7) = ?)",
            );
            params.push(Value::Text(month_prefix));
        }
        Some("specific") => {
            if let Some(raw_date) = filter.specific_visit_date.as_deref().map(str::trim) {
                if !raw_date.is_empty() {
                    let specific = format_date(parse_iso_date(raw_date)?);
                    clauses.push(
                        "EXISTS (SELECT 1 FROM visits v WHERE v.patient_id = p.id AND v.visit_date = ?)",
                    );
                    params.push(Value::Text(specific));
                }
            }
        }
        Some(other) => {
            return Err(format!("Bộ lọc ngày khám không hợp lệ: {other}"));
        }
    }

    if filter.has_notes_only {
        clauses.push("TRIM(p.notes) != ''");
    }

    let where_sql = if clauses.is_empty() {
        String::new()
    } else {
        format!("WHERE {}", clauses.join(" AND "))
    };

    let sql = format!(
        "WITH latest_visit AS (
            SELECT patient_id, visit_date, followup_date,
                   ROW_NUMBER() OVER (PARTITION BY patient_id ORDER BY visit_date DESC, id DESC) AS rn
            FROM visits
        ),
        latest_weight AS (
            SELECT patient_id, weight_kg,
                   ROW_NUMBER() OVER (PARTITION BY patient_id ORDER BY visit_date DESC, id DESC) AS rn
            FROM visits
            WHERE weight_kg IS NOT NULL
        )
        SELECT p.id, p.full_name, p.dob, p.address, p.guardian_name, p.guardian_relation,
               CASE WHEN TRIM(p.notes) != '' THEN 1 ELSE 0 END,
               lv.visit_date, lv.followup_date, lw.weight_kg
        FROM patients p
        LEFT JOIN latest_visit lv ON lv.patient_id = p.id AND lv.rn = 1
        LEFT JOIN latest_weight lw ON lw.patient_id = p.id AND lw.rn = 1
        {where_sql}
        ORDER BY COALESCE(lv.visit_date, '') DESC, p.updated_at DESC, p.id DESC"
    );

    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| db_err("Không thể chuẩn bị truy vấn danh sách bệnh nhân", e))?;

    let rows = stmt
        .query_map(params_from_iter(params), |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, i64>(6)? != 0,
                row.get::<_, Option<String>>(7)?,
                row.get::<_, Option<String>>(8)?,
                row.get::<_, Option<f64>>(9)?,
            ))
        })
        .map_err(|e| db_err("Không thể truy vấn danh sách bệnh nhân", e))?;

    let mut phones_by_patient: HashMap<i64, Vec<String>> = HashMap::new();
    let mut phone_stmt = conn
        .prepare(
            "SELECT patient_id, phone FROM patient_phones
             ORDER BY patient_id, sort_order ASC, id ASC",
        )
        .map_err(|e| db_err("Không thể chuẩn bị truy vấn số điện thoại", e))?;
    let phone_rows = phone_stmt
        .query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))
        .map_err(|e| db_err("Không thể truy vấn số điện thoại", e))?;
    for row in phone_rows {
        let (patient_id, phone) = row.map_err(|e| db_err("Không thể đọc số điện thoại", e))?;
        phones_by_patient.entry(patient_id).or_default().push(phone);
    }

    let mut result = Vec::new();
    for row in rows {
        let (
            id,
            full_name,
            dob,
            address,
            guardian_name,
            guardian_relation,
            has_notes,
            latest_visit_date,
            latest_followup_date,
            latest_weight_kg,
        ) = row.map_err(|e| db_err("Không thể đọc dòng bệnh nhân", e))?;
        let age_display = calculate_age(parse_iso_date(&dob)?, today)?.display;
        let phones = phones_by_patient.remove(&id).unwrap_or_default();
        result.push(PatientSummary {
            id,
            full_name,
            dob,
            age_display,
            address,
            guardian_name,
            guardian_relation,
            phones,
            has_notes,
            latest_visit_date,
            latest_followup_date,
            latest_weight_kg,
        });
    }

    Ok(result)
}

pub fn create_visit(
    conn: &mut Connection,
    input: &VisitInput,
    now_iso: &str,
) -> Result<i64, String> {
    let tx = conn
        .transaction()
        .map_err(|e| db_err("Không thể bắt đầu transaction tạo đợt khám", e))?;
    let v = validate_visit_input(&tx, input)?;

    let uid = generate_uid("v");
    tx.execute(
        "INSERT INTO visits (
            uid, patient_id, visit_date, visit_type, weight_kg,
            diagnosis, treatment_days, followup_date,
            created_at, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            uid,
            input.patient_id,
            v.visit_date,
            v.visit_type,
            v.weight_kg,
            v.diagnosis,
            v.treatment_days,
            v.followup_date,
            now_iso,
            now_iso,
        ],
    )
    .map_err(|e| db_err("Không thể tạo đợt khám", e))?;

    let visit_id = tx.last_insert_rowid();
    insert_medications(&tx, visit_id, &v.medications)?;

    tx.commit()
        .map_err(|e| db_err("Không thể commit đợt khám", e))?;
    Ok(visit_id)
}

pub fn update_visit(
    conn: &mut Connection,
    visit_id: i64,
    input: &VisitInput,
    now_iso: &str,
) -> Result<(), String> {
    let tx = conn
        .transaction()
        .map_err(|e| db_err("Không thể bắt đầu transaction cập nhật đợt khám", e))?;

    let exists: Option<i64> = tx
        .query_row("SELECT 1 FROM visits WHERE id = ?1", [visit_id], |r| {
            r.get(0)
        })
        .optional()
        .map_err(|e| db_err("Không thể kiểm tra đợt khám", e))?;
    if exists.is_none() {
        return Err("Không tìm thấy đợt khám để cập nhật".to_string());
    }

    let v = validate_visit_input(&tx, input)?;
    tx.execute(
        "UPDATE visits SET
            patient_id = ?1,
            visit_date = ?2,
            visit_type = ?3,
            weight_kg = ?4,
            diagnosis = ?5,
            treatment_days = ?6,
            followup_date = ?7,
            updated_at = ?8
         WHERE id = ?9",
        params![
            input.patient_id,
            v.visit_date,
            v.visit_type,
            v.weight_kg,
            v.diagnosis,
            v.treatment_days,
            v.followup_date,
            now_iso,
            visit_id,
        ],
    )
    .map_err(|e| db_err("Không thể cập nhật đợt khám", e))?;

    tx.execute(
        "DELETE FROM visit_medications WHERE visit_id = ?1",
        [visit_id],
    )
    .map_err(|e| db_err("Không thể xóa đơn thuốc cũ", e))?;

    insert_medications(&tx, visit_id, &v.medications)?;

    tx.commit()
        .map_err(|e| db_err("Không thể commit cập nhật đợt khám", e))?;
    Ok(())
}

pub fn delete_visit(conn: &Connection, visit_id: i64) -> Result<(), String> {
    let affected = conn
        .execute("DELETE FROM visits WHERE id = ?1", [visit_id])
        .map_err(|e| db_err("Không thể xóa đợt khám", e))?;

    if affected == 0 {
        return Err("Không tìm thấy đợt khám để xóa".to_string());
    }
    Ok(())
}

pub fn suggest_addresses(
    conn: &Connection,
    query: &str,
    limit: usize,
) -> Result<Vec<String>, String> {
    if limit == 0 {
        return Ok(Vec::new());
    }
    let norm = normalize_vietnamese(query);
    let limit_i64 = i64::try_from(limit).unwrap_or(i64::MAX);

    let (sql, params): (&str, Vec<Value>) = if norm.is_empty() {
        (
            "SELECT address
             FROM patients
             WHERE TRIM(address) != ''
             GROUP BY address
             ORDER BY COUNT(*) DESC, MAX(updated_at) DESC, address ASC
             LIMIT ?",
            vec![Value::Integer(limit_i64)],
        )
    } else {
        (
            "SELECT address
             FROM patients
             WHERE TRIM(address) != '' AND address_norm LIKE ? ESCAPE '\\'
             GROUP BY address
             ORDER BY COUNT(*) DESC, MAX(updated_at) DESC, address ASC
             LIMIT ?",
            vec![
                Value::Text(format!("%{}%", escape_like(&norm))),
                Value::Integer(limit_i64),
            ],
        )
    };

    let mut stmt = conn
        .prepare(sql)
        .map_err(|e| db_err("Không thể chuẩn bị gợi ý địa chỉ", e))?;
    let rows = stmt
        .query_map(params_from_iter(params), |row| row.get::<_, String>(0))
        .map_err(|e| db_err("Không thể truy vấn gợi ý địa chỉ", e))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| db_err("Không thể đọc gợi ý địa chỉ", e))
}

pub fn suggest_drugs(
    conn: &Connection,
    query: &str,
    limit: usize,
) -> Result<Vec<String>, String> {
    if limit == 0 {
        return Ok(Vec::new());
    }
    let norm = normalize_vietnamese(query);
    let limit_i64 = i64::try_from(limit).unwrap_or(i64::MAX);

    // Clinical safety: select ONLY m.drug_name, never m.dosage.
    let (sql, params): (&str, Vec<Value>) = if norm.is_empty() {
        (
            "SELECT m.drug_name
             FROM visit_medications m
             JOIN visits v ON v.id = m.visit_id
             WHERE TRIM(m.drug_name) != ''
             GROUP BY m.drug_name
             ORDER BY COUNT(*) DESC, MAX(v.visit_date) DESC, MAX(v.updated_at) DESC, m.drug_name ASC
             LIMIT ?",
            vec![Value::Integer(limit_i64)],
        )
    } else {
        (
            "SELECT m.drug_name
             FROM visit_medications m
             JOIN visits v ON v.id = m.visit_id
             WHERE TRIM(m.drug_name) != '' AND m.drug_name_norm LIKE ? ESCAPE '\\'
             GROUP BY m.drug_name
             ORDER BY COUNT(*) DESC, MAX(v.visit_date) DESC, MAX(v.updated_at) DESC, m.drug_name ASC
             LIMIT ?",
            vec![
                Value::Text(format!("%{}%", escape_like(&norm))),
                Value::Integer(limit_i64),
            ],
        )
    };

    let mut stmt = conn
        .prepare(sql)
        .map_err(|e| db_err("Không thể chuẩn bị gợi ý tên thuốc", e))?;
    let rows = stmt
        .query_map(params_from_iter(params), |row| row.get::<_, String>(0))
        .map_err(|e| db_err("Không thể truy vấn gợi ý tên thuốc", e))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| db_err("Không thể đọc gợi ý tên thuốc", e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory_for_test;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).expect("valid test date")
    }

    fn patient_input(
        full_name: &str,
        dob: &str,
        address: &str,
        guardian_name: &str,
        guardian_relation: &str,
        notes: &str,
    ) -> PatientInput {
        PatientInput {
            full_name: full_name.to_string(),
            dob: dob.to_string(),
            address: address.to_string(),
            guardian_name: guardian_name.to_string(),
            guardian_relation: guardian_relation.to_string(),
            phones: Vec::new(),
            notes: notes.to_string(),
        }
    }

    fn med(drug_name: &str, dosage: &str) -> MedicationItem {
        MedicationItem {
            drug_name: drug_name.to_string(),
            dosage: dosage.to_string(),
            form: "TP".to_string(),
        }
    }

    fn med_with_form(drug_name: &str, dosage: &str, form: &str) -> MedicationItem {
        MedicationItem {
            drug_name: drug_name.to_string(),
            dosage: dosage.to_string(),
            form: form.to_string(),
        }
    }

    fn visit_input(
        patient_id: i64,
        visit_date: &str,
        visit_type: &str,
        weight_kg: Option<f64>,
        diagnosis: &str,
        treatment_days: Option<i32>,
        followup_date: Option<&str>,
        medications: Vec<MedicationItem>,
    ) -> VisitInput {
        VisitInput {
            patient_id,
            visit_date: visit_date.to_string(),
            visit_type: visit_type.to_string(),
            weight_kg,
            diagnosis: diagnosis.to_string(),
            treatment_days,
            followup_date: followup_date.map(str::to_string),
            medications,
        }
    }

    #[test]
    fn patient_and_visit_crud_with_weight_and_cascade() {
        let mut conn = open_in_memory_for_test();
        let today = d(2026, 12, 29);
        let now = "2026-12-29T09:00:00";

        // Reject invalid patient inputs
        assert!(create_patient(
            &conn,
            &patient_input("   ", "2023-08-15", "Bình Thạnh", "Lan", "Mẹ", ""),
            today,
            now,
        )
        .is_err());
        assert!(create_patient(
            &conn,
            &patient_input("Bé Tương Lai", "2027-01-01", "Q1", "Lan", "Mẹ", ""),
            today,
            now,
        )
        .is_err());
        assert!(create_patient(
            &conn,
            &patient_input("Bé A", "2023-08-15", "Q1", "Chú Ba", "Chú", ""),
            today,
            now,
        )
        .is_err());

        let pid = create_patient(
            &conn,
            &patient_input(
                "Nguyễn Minh Anh",
                "2023-08-15",
                "Bình Thạnh",
                "Trần Thị Lan",
                "Mẹ",
                "Dị ứng penicillin",
            ),
            today,
            now,
        )
        .unwrap();

        // Reject invalid visit inputs
        assert!(create_visit(
            &mut conn,
            &visit_input(pid, "2023-08-14", "new", None, "Sốt", None, None, vec![]),
            now,
        )
        .is_err());
        assert!(create_visit(
            &mut conn,
            &visit_input(pid, "2026-12-29", "checkup", None, "Sốt", None, None, vec![]),
            now,
        )
        .is_err());
        assert!(create_visit(
            &mut conn,
            &visit_input(pid, "2026-12-29", "new", Some(0.0), "Sốt", None, None, vec![]),
            now,
        )
        .is_err());
        assert!(create_visit(
            &mut conn,
            &visit_input(
                pid,
                "2026-12-29",
                "new",
                Some(300.1),
                "Sốt",
                None,
                None,
                vec![]
            ),
            now,
        )
        .is_err());
        // Invalid treatment_days must still be rejected even when followup_date is manually given
        assert!(create_visit(
            &mut conn,
            &visit_input(
                pid,
                "2026-12-29",
                "new",
                None,
                "Sốt",
                Some(0),
                Some("2027-01-05"),
                vec![]
            ),
            now,
        )
        .is_err());
        assert!(create_visit(
            &mut conn,
            &visit_input(
                pid,
                "2026-12-29",
                "new",
                None,
                "Sốt",
                Some(3651),
                Some("2027-01-05"),
                vec![]
            ),
            now,
        )
        .is_err());
        assert!(create_visit(
            &mut conn,
            &visit_input(9999, "2026-12-29", "new", None, "Sốt", None, None, vec![]),
            now,
        )
        .is_err());

        // Visit 1: weight 14.2, auto-computed followup_date from treatment_days=5, blank med skipped
        let v1 = create_visit(
            &mut conn,
            &visit_input(
                pid,
                "2026-11-29",
                "new",
                Some(14.2),
                "Viêm họng",
                Some(5),
                None,
                vec![
                    med("Amoxicillin", "250mg x 2"),
                    med("   ", "ignored"),
                    med("Paracetamol", "150mg"),
                ],
            ),
            now,
        )
        .unwrap();

        // Visit 2: weight None, manual followup_date overrides treatment_days
        let v2 = create_visit(
            &mut conn,
            &visit_input(
                pid,
                "2026-12-29",
                "followup",
                None,
                "Tái khám",
                Some(7),
                Some("2027-01-10"),
                vec![med("Vitamin C", "1 gói")],
            ),
            "2026-12-29T10:00:00",
        )
        .unwrap();

        let detail = get_patient_detail(&conn, pid, today).unwrap();
        assert_eq!(detail.full_name, "Nguyễn Minh Anh");
        assert_eq!(detail.age_display, "3.5 tuổi");
        assert_eq!(detail.latest_weight_kg, Some(14.2));
        assert_eq!(detail.latest_weight_date.as_deref(), Some("2026-11-29"));
        assert_eq!(detail.visits.len(), 2);
        assert_eq!(detail.visits[0].id, v2);
        assert_eq!(detail.visits[0].age_at_visit, "3.5 tuổi");
        assert_eq!(detail.visits[0].followup_date.as_deref(), Some("2027-01-10"));
        assert_eq!(detail.visits[1].id, v1);
        assert_eq!(detail.visits[1].age_at_visit, "39 tháng");
        assert_eq!(detail.visits[1].followup_date.as_deref(), Some("2026-12-04"));
        assert_eq!(
            detail.visits[1].medications,
            vec![
                med("Amoxicillin", "250mg x 2"),
                med("Paracetamol", "150mg"),
            ]
        );

        // Update visit 2: add weight 14.5, replace medications cleanly, manual followup_date
        update_visit(
            &mut conn,
            v2,
            &visit_input(
                pid,
                "2026-12-29",
                "followup",
                Some(14.5),
                "Khỏi bệnh",
                Some(3),
                Some("2027-01-12"),
                vec![med("Cetirizine", "5ml")],
            ),
            "2026-12-29T11:00:00",
        )
        .unwrap();

        let updated_detail = get_patient_detail(&conn, pid, today).unwrap();
        assert_eq!(updated_detail.latest_weight_kg, Some(14.5));
        assert_eq!(
            updated_detail.latest_weight_date.as_deref(),
            Some("2026-12-29")
        );
        assert_eq!(
            updated_detail.visits[0].followup_date.as_deref(),
            Some("2027-01-12")
        );
        assert_eq!(
            updated_detail.visits[0].medications,
            vec![med("Cetirizine", "5ml")]
        );

        // CamelCase serde check
        let json = serde_json::to_value(&updated_detail).unwrap();
        assert_eq!(json["fullName"], "Nguyễn Minh Anh");
        assert_eq!(json["latestWeightKg"], 14.5);
        assert_eq!(json["latestWeightDate"], "2026-12-29");
        assert_eq!(json["visits"][0]["ageAtVisit"], "3.5 tuổi");

        // Reject updating dob past an existing visit (still <= today), keep record readable
        let dob_after_visit_err = update_patient(
            &conn,
            pid,
            &patient_input(
                "Nguyễn Minh Anh",
                "2026-11-30",
                "Bình Thạnh",
                "Trần Thị Lan",
                "Mẹ",
                "Dị ứng penicillin",
            ),
            today,
            "2026-12-29T11:30:00",
        )
        .unwrap_err();
        assert!(
            dob_after_visit_err.contains("ngày khám"),
            "unexpected error: {dob_after_visit_err}"
        );
        let still_readable = get_patient_detail(&conn, pid, today).unwrap();
        assert_eq!(still_readable.dob, "2023-08-15");

        // Boundary: dob equal to earliest visit_date is allowed
        update_patient(
            &conn,
            pid,
            &patient_input(
                "Nguyễn Minh Anh",
                "2026-11-29",
                "Bình Thạnh",
                "Trần Thị Lan",
                "Mẹ",
                "Dị ứng penicillin",
            ),
            today,
            "2026-12-29T11:35:00",
        )
        .unwrap();
        assert_eq!(
            get_patient_detail(&conn, pid, today).unwrap().visits[1].age_at_visit,
            "0 ngày tuổi"
        );

        // Non-existent updates/deletes fail
        assert!(update_patient(
            &conn,
            9999,
            &patient_input("X", "2023-01-01", "", "", "Chưa xác định", ""),
            today,
            now,
        )
        .is_err());
        assert!(update_visit(
            &mut conn,
            9999,
            &visit_input(pid, "2026-12-29", "new", None, "", None, None, vec![]),
            now,
        )
        .is_err());
        assert!(update_visit(
            &mut conn,
            v2,
            &visit_input(9999, "2026-12-29", "new", None, "", None, None, vec![]),
            now,
        )
        .is_err());
        assert!(delete_visit(&conn, 9999).is_err());
        assert!(delete_patient(&conn, 9999).is_err());

        // Delete one visit leaves the other
        delete_visit(&conn, v1).unwrap();
        assert_eq!(get_patient_detail(&conn, pid, today).unwrap().visits.len(), 1);

        // Delete patient cascades visits & visit_medications
        delete_patient(&conn, pid).unwrap();
        let visits_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM visits", [], |r| r.get(0))
            .unwrap();
        let meds_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM visit_medications", [], |r| r.get(0))
            .unwrap();
        assert_eq!(visits_count, 0);
        assert_eq!(meds_count, 0);
    }

    #[test]
    fn search_limited_to_patient_name_and_phones() {
        let conn = open_in_memory_for_test();
        let today = d(2026, 12, 29);
        let now = "2026-12-29T09:00:00";

        let mut p1_input = patient_input(
            "Nguyễn Minh Anh %",
            "2023-08-15",
            "100% Bình Thạnh",
            "Trần Thị Lan",
            "Mẹ",
            "",
        );
        p1_input.phones = vec![
            "0901 234 567".to_string(),
            "0988.777.666".to_string(),
            "   ".to_string(),
        ];
        let p1 = create_patient(&conn, &p1_input, today, now).unwrap();

        let mut p2_input = patient_input(
            "Bé Bo 2",
            "2022-05-10",
            "Quận 1",
            "Phạm Văn Hùng",
            "Ba",
            "",
        );
        p2_input.phones = vec!["0912345678".to_string()];
        let p2 = create_patient(&conn, &p2_input, today, now).unwrap();

        // Patient phones persisted cleanly (blanks stripped)
        let detail = get_patient_detail(&conn, p1, today).unwrap();
        assert_eq!(detail.phones, vec!["0901 234 567", "0988.777.666"]);

        // Reject invalid phone (<3 digits)
        let mut bad_phone = patient_input("Bé Lỗi", "2023-01-01", "", "", "Mẹ", "");
        bad_phone.phones = vec!["abc".to_string()];
        assert!(create_patient(&conn, &bad_phone, today, now).is_err());

        // Matches patient name (accent-insensitive, literal %) and any of patient's phones
        for term in ["nguyen minh", "%", "0901234567", "0901 234", "777-666"] {
            let rows = list_patients(
                &conn,
                &PatientFilter {
                    search: Some(term.to_string()),
                    ..Default::default()
                },
                today,
            )
            .unwrap();
            let ids: Vec<i64> = rows.iter().map(|r| r.id).collect();
            assert_eq!(ids, vec![p1], "search term: {term}");
            assert_eq!(rows[0].phones, vec!["0901 234 567", "0988.777.666"]);
        }

        // Mixed letters+digits ("Bo 2") matches patient name only, not unrelated phones containing "2"
        let bo_rows = list_patients(
            &conn,
            &PatientFilter {
                search: Some("bo 2".to_string()),
                ..Default::default()
            },
            today,
        )
        .unwrap();
        assert_eq!(bo_rows.iter().map(|r| r.id).collect::<Vec<_>>(), vec![p2]);

        // Guardian name & address must NOT match search (restricted to patient name + phone)
        for excluded in ["tran thi", "binh thanh", "pham van", "quan 1", "_", "\\"] {
            let rows = list_patients(
                &conn,
                &PatientFilter {
                    search: Some(excluded.to_string()),
                    ..Default::default()
                },
                today,
            )
            .unwrap();
            assert!(
                rows.is_empty(),
                "term '{excluded}' must not match guardian/address or act as wildcard"
            );
        }

        // Updating patient replaces phones and deleting cascades patient_phones
        p1_input.phones = vec!["0933 111 222".to_string()];
        update_patient(&conn, p1, &p1_input, today, now).unwrap();
        assert_eq!(
            get_patient_detail(&conn, p1, today).unwrap().phones,
            vec!["0933 111 222"]
        );
        delete_patient(&conn, p1).unwrap();
        let remaining_p1_phones: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM patient_phones WHERE patient_id = ?1",
                [p1],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(remaining_p1_phones, 0);
    }

    #[test]
    fn followup_filter_uses_latest_visit_and_30_day_cap() {
        let mut conn = open_in_memory_for_test();
        let today = d(2026, 12, 29);
        let now = "2026-12-29T09:00:00";

        let mk_patient = |conn: &Connection, name: &str| {
            create_patient(
                conn,
                &patient_input(name, "2023-01-01", "Q1", "PH", "Mẹ", ""),
                today,
                now,
            )
            .unwrap()
        };

        let a = mk_patient(&conn, "A");
        create_visit(
            &mut conn,
            &visit_input(a, "2026-12-10", "new", None, "", None, Some("2026-12-20"), vec![]),
            now,
        )
        .unwrap();
        create_visit(
            &mut conn,
            &visit_input(a, "2026-12-28", "followup", None, "", None, None, vec![]),
            now,
        )
        .unwrap();

        let b = mk_patient(&conn, "B");
        create_visit(
            &mut conn,
            &visit_input(b, "2026-12-18", "new", None, "", None, Some("2026-12-25"), vec![]),
            now,
        )
        .unwrap();

        let c = mk_patient(&conn, "C");
        create_visit(
            &mut conn,
            &visit_input(c, "2026-11-20", "new", None, "", None, Some("2026-11-28"), vec![]),
            now,
        )
        .unwrap();

        let c2 = mk_patient(&conn, "C2");
        create_visit(
            &mut conn,
            &visit_input(c2, "2026-11-21", "new", None, "", None, Some("2026-11-29"), vec![]),
            now,
        )
        .unwrap();

        let d_pat = mk_patient(&conn, "D");
        create_visit(
            &mut conn,
            &visit_input(
                d_pat,
                "2026-12-22",
                "new",
                None,
                "",
                None,
                Some("2026-12-29"),
                vec![],
            ),
            now,
        )
        .unwrap();

        let e = mk_patient(&conn, "E");
        create_visit(
            &mut conn,
            &visit_input(e, "2026-12-22", "new", None, "", None, Some("2027-01-05"), vec![]),
            now,
        )
        .unwrap();

        let f = mk_patient(&conn, "F");
        create_visit(
            &mut conn,
            &visit_input(f, "2026-12-22", "new", None, "", None, Some("2027-01-06"), vec![]),
            now,
        )
        .unwrap();

        let query_names = |conn: &Connection, ff: &str| {
            let mut names: Vec<String> = list_patients(
                conn,
                &PatientFilter {
                    followup_filter: Some(ff.to_string()),
                    ..Default::default()
                },
                today,
            )
            .unwrap()
            .into_iter()
            .map(|p| p.full_name)
            .collect();
            names.sort();
            names
        };

        assert_eq!(query_names(&conn, "overdue_30d"), vec!["B", "C2"]);
        assert_eq!(query_names(&conn, "today"), vec!["D"]);
        assert_eq!(query_names(&conn, "next_7_days"), vec!["D", "E"]);
        assert!(list_patients(
            &conn,
            &PatientFilter {
                followup_filter: Some("invalid".to_string()),
                ..Default::default()
            },
            today,
        )
        .is_err());
    }

    #[test]
    fn visit_date_and_notes_filters() {
        let mut conn = open_in_memory_for_test();
        let today = d(2026, 12, 29);
        let now = "2026-12-29T09:00:00";

        let p1 = create_patient(
            &conn,
            &patient_input("P1", "2023-01-01", "", "", "Mẹ", "Sốt cao"),
            today,
            now,
        )
        .unwrap();
        let p2 = create_patient(
            &conn,
            &patient_input("P2", "2023-01-01", "", "", "Mẹ", "   "),
            today,
            now,
        )
        .unwrap();
        let p3 = create_patient(
            &conn,
            &patient_input("P3", "2023-01-01", "", "", "Mẹ", ""),
            today,
            now,
        )
        .unwrap();
        let p4 = create_patient(
            &conn,
            &patient_input("P4", "2023-01-01", "", "", "Mẹ", "Tiền sử hen"),
            today,
            now,
        )
        .unwrap();

        for (pid, visit_date) in [
            (p1, "2026-12-29"),
            (p2, "2026-12-23"),
            (p3, "2026-12-22"),
            (p4, "2026-11-30"),
        ] {
            create_visit(
                &mut conn,
                &visit_input(pid, visit_date, "new", None, "", None, None, vec![]),
                now,
            )
            .unwrap();
        }

        let query_names = |filter: PatientFilter| {
            let mut names: Vec<String> = list_patients(&conn, &filter, today)
                .unwrap()
                .into_iter()
                .map(|p| p.full_name)
                .collect();
            names.sort();
            names
        };

        assert_eq!(
            query_names(PatientFilter {
                visit_date_filter: Some("today".to_string()),
                ..Default::default()
            }),
            vec!["P1"]
        );
        assert_eq!(
            query_names(PatientFilter {
                visit_date_filter: Some("last_7_days".to_string()),
                ..Default::default()
            }),
            vec!["P1", "P2"]
        );
        assert_eq!(
            query_names(PatientFilter {
                visit_date_filter: Some("this_month".to_string()),
                ..Default::default()
            }),
            vec!["P1", "P2", "P3"]
        );
        assert_eq!(
            query_names(PatientFilter {
                visit_date_filter: Some("specific".to_string()),
                specific_visit_date: Some("2026-11-30".to_string()),
                ..Default::default()
            }),
            vec!["P4"]
        );
        assert_eq!(
            query_names(PatientFilter {
                visit_date_filter: Some("specific".to_string()),
                specific_visit_date: Some("  ".to_string()),
                ..Default::default()
            }),
            vec!["P1", "P2", "P3", "P4"]
        );
        assert_eq!(
            query_names(PatientFilter {
                has_notes_only: true,
                ..Default::default()
            }),
            vec!["P1", "P4"]
        );

        assert!(list_patients(
            &conn,
            &PatientFilter {
                visit_date_filter: Some("specific".to_string()),
                specific_visit_date: Some("not-a-date".to_string()),
                ..Default::default()
            },
            today,
        )
        .is_err());
        assert!(list_patients(
            &conn,
            &PatientFilter {
                visit_date_filter: Some("unknown".to_string()),
                ..Default::default()
            },
            today,
        )
        .is_err());
    }

    #[test]
    fn suggestions_sorted_by_frequency_and_typos_disappear() {
        let mut conn = open_in_memory_for_test();
        let today = d(2026, 12, 29);
        let now = "2026-12-29T09:00:00";

        let p1 = create_patient(
            &conn,
            &patient_input("Bé 1", "2023-01-01", "Phường Bình Thạnh", "", "Mẹ", ""),
            today,
            now,
        )
        .unwrap();
        let p2 = create_patient(
            &conn,
            &patient_input("Bé 2", "2023-01-01", "Phường Bình Thạnh", "", "Mẹ", ""),
            today,
            now,
        )
        .unwrap();
        let p3 = create_patient(
            &conn,
            &patient_input("Bé 3", "2023-01-01", "Quận Gò Vấp", "", "Mẹ", ""),
            today,
            now,
        )
        .unwrap();
        create_patient(
            &conn,
            &patient_input("Bé 4", "2023-01-01", "   ", "", "Mẹ", ""),
            today,
            now,
        )
        .unwrap();

        assert_eq!(
            suggest_addresses(&conn, "", 10).unwrap(),
            vec!["Phường Bình Thạnh", "Quận Gò Vấp"]
        );
        assert_eq!(
            suggest_addresses(&conn, "binh thanh", 10).unwrap(),
            vec!["Phường Bình Thạnh"]
        );
        assert_eq!(
            suggest_addresses(&conn, "go vap", 1).unwrap(),
            vec!["Quận Gò Vấp"]
        );
        assert!(suggest_addresses(&conn, "%", 10).unwrap().is_empty());

        // Fix typo on p3 -> old address disappears
        update_patient(
            &conn,
            p3,
            &patient_input("Bé 3", "2023-01-01", "Quận Phú Nhuận", "", "Mẹ", ""),
            today,
            "2026-12-29T10:00:00",
        )
        .unwrap();
        assert_eq!(
            suggest_addresses(&conn, "", 10).unwrap(),
            vec!["Phường Bình Thạnh", "Quận Phú Nhuận"]
        );

        let v1 = create_visit(
            &mut conn,
            &visit_input(
                p1,
                "2026-12-28",
                "new",
                None,
                "",
                None,
                None,
                vec![med("Paracetamol", "150mg"), med("Amoxicillin", "250mg")],
            ),
            now,
        )
        .unwrap();
        create_visit(
            &mut conn,
            &visit_input(
                p2,
                "2026-12-29",
                "new",
                None,
                "",
                None,
                None,
                vec![med("Paracetamol", "250mg")],
            ),
            now,
        )
        .unwrap();

        // Clinical safety: suggest_drugs returns ONLY drug names, never dosages
        assert_eq!(
            suggest_drugs(&conn, "", 10).unwrap(),
            vec!["Paracetamol", "Amoxicillin"]
        );
        assert_eq!(
            suggest_drugs(&conn, "amox", 10).unwrap(),
            vec!["Amoxicillin"]
        );
        assert!(suggest_drugs(&conn, "%", 10).unwrap().is_empty());

        // Fix drug typo on v1 -> old drug disappears
        update_visit(
            &mut conn,
            v1,
            &visit_input(
                p1,
                "2026-12-28",
                "new",
                None,
                "",
                None,
                None,
                vec![med("Paracetamol", "150mg"), med("Azithromycin", "200mg")],
            ),
            "2026-12-29T10:00:00",
        )
        .unwrap();
        assert_eq!(
            suggest_drugs(&conn, "", 10).unwrap(),
            vec!["Paracetamol", "Azithromycin"]
        );
    }

    #[test]
    fn followup_date_must_not_precede_visit_date() {
        let mut conn = open_in_memory_for_test();
        let today = d(2026, 12, 29);
        let now = "2026-12-29T09:00:00";

        let pid = create_patient(
            &conn,
            &patient_input("Bé Nam", "2023-01-01", "Q1", "Lan", "Mẹ", ""),
            today,
            now,
        )
        .unwrap();

        let err_create = create_visit(
            &mut conn,
            &visit_input(
                pid,
                "2026-12-29",
                "new",
                None,
                "Sốt",
                None,
                Some("2026-01-03"),
                vec![],
            ),
            now,
        )
        .unwrap_err();
        assert!(err_create.contains("Ngày tái khám không thể nhỏ hơn ngày khám"));

        let vid = create_visit(
            &mut conn,
            &visit_input(
                pid,
                "2026-12-29",
                "new",
                None,
                "Sốt",
                None,
                Some("2026-12-29"),
                vec![],
            ),
            now,
        )
        .unwrap();

        let err_update = update_visit(
            &mut conn,
            vid,
            &visit_input(
                pid,
                "2026-12-29",
                "new",
                None,
                "Sốt",
                None,
                Some("2026-12-28"),
                vec![],
            ),
            now,
        )
        .unwrap_err();
        assert!(err_update.contains("Ngày tái khám không thể nhỏ hơn ngày khám"));
        assert_eq!(
            get_patient_detail(&conn, pid, today).unwrap().visits[0]
                .followup_date
                .as_deref(),
            Some("2026-12-29")
        );

        update_visit(
            &mut conn,
            vid,
            &visit_input(
                pid,
                "2026-12-30",
                "new",
                None,
                "Sốt",
                None,
                Some("2026-12-30"),
                vec![],
            ),
            now,
        )
        .unwrap();
    }

    #[test]
    fn medication_form_roundtrip_and_validation() {
        let mut conn = open_in_memory_for_test();
        let today = d(2026, 12, 29);
        let now = "2026-12-29T09:00:00";

        let pid = create_patient(
            &conn,
            &patient_input("Bé B", "2023-08-15", "Q1", "Lan", "Mẹ", ""),
            today,
            now,
        )
        .unwrap();

        // Reject invalid form
        assert!(create_visit(
            &mut conn,
            &visit_input(
                pid,
                "2026-12-29",
                "new",
                None,
                "Ho",
                None,
                None,
                vec![med_with_form("Prospan", "2.5ml", "chai")],
            ),
            now,
        )
        .is_err());

        // Blank form defaults to TP; all valid forms persist cleanly
        let vid = create_visit(
            &mut conn,
            &visit_input(
                pid,
                "2026-12-29",
                "new",
                None,
                "Ho",
                Some(5),
                None,
                vec![
                    med_with_form("Augmentin", "Sáng 1/2, chiều 1/2", ""),
                    med_with_form("Hapacol", "1 khi sốt", "gói"),
                    med_with_form("Zyrtec", "1 tối", "viên"),
                    med_with_form("Enterogermina", "1 sáng", "ống"),
                    med_with_form("Prospan", "2.5ml x 3", "siro"),
                ],
            ),
            now,
        )
        .unwrap();

        let detail = get_patient_detail(&conn, pid, today).unwrap();
        assert_eq!(detail.visits[0].id, vid);
        let forms: Vec<&str> = detail.visits[0]
            .medications
            .iter()
            .map(|m| m.form.as_str())
            .collect();
        assert_eq!(forms, vec!["TP", "gói", "viên", "ống", "siro"]);
    }
}
