use crate::db::CURRENT_SCHEMA_VERSION;
use crate::domain::{
    normalize_phone, normalize_vietnamese, validate_guardian_relation, validate_medication_form,
    validate_weight_kg, DEFAULT_MEDICATION_FORM,
};
use crate::storage::{archive_conflict_file, create_pre_merge_backup, detect_conflict_files};
use rusqlite::{params, Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MergePatientItem {
    pub full_name: String,
    pub dob: String,
    pub visit_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MergePatientUpdate {
    pub full_name: String,
    pub dob: String,
    pub conflict_updated_at: String,
    pub main_updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MergeVisitItem {
    pub patient_name: String,
    pub visit_date: String,
    pub diagnosis: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MergeVisitUpdate {
    pub patient_name: String,
    pub visit_date: String,
    pub diagnosis: String,
    pub conflict_updated_at: String,
    pub main_updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConflictMergePreview {
    pub conflict_filename: String,
    pub new_patients: Vec<MergePatientItem>,
    pub updated_patients: Vec<MergePatientUpdate>,
    pub new_visits: Vec<MergeVisitItem>,
    pub updated_visits: Vec<MergeVisitUpdate>,
    pub unchanged_or_older_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConflictMergeResult {
    pub conflict_filename: String,
    pub added_patients: usize,
    pub updated_patients: usize,
    pub added_visits: usize,
    pub updated_visits: usize,
    pub backup_file: String,
    pub archived_conflict_file: String,
    pub remaining_conflicts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
struct RawMed {
    drug_name: String,
    dosage: String,
    form: String,
}

#[derive(Debug, Clone)]
struct RawVisit {
    id: i64,
    uid: String,
    patient_id: i64,
    visit_date: String,
    visit_type: String,
    weight_kg: Option<f64>,
    diagnosis: String,
    treatment_days: Option<i32>,
    followup_date: Option<String>,
    created_at: String,
    updated_at: String,
    medications: Vec<RawMed>,
}

#[derive(Debug, Clone)]
struct RawPatient {
    id: i64,
    uid: String,
    full_name: String,
    dob: String,
    address: String,
    guardian_name: String,
    guardian_relation: String,
    notes: String,
    created_at: String,
    updated_at: String,
    phones: Vec<String>,
}

struct DbSnapshot {
    has_phones_table: bool,
    patients: Vec<RawPatient>,
    visits: Vec<RawVisit>,
}

fn has_column(conn: &Connection, table: &str, column: &str) -> Result<bool, String> {
    let mut stmt = conn
        .prepare(&format!("PRAGMA table_info({table});"))
        .map_err(|e| format!("Không thể kiểm tra cấu trúc bảng {table}: {e}"))?;
    let cols: Vec<String> = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|e| format!("Không thể đọc cột của bảng {table}: {e}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("Lỗi đọc thông tin cột {table}: {e}"))?;
    Ok(cols.iter().any(|c| c.eq_ignore_ascii_case(column)))
}

fn has_table(conn: &Connection, table: &str) -> Result<bool, String> {
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
            [table],
            |row| row.get(0),
        )
        .map_err(|e| format!("Không thể kiểm tra bảng {table}: {e}"))?;
    Ok(count > 0)
}

fn resolve_conflict_path(data_dir: &Path, conflict_filename: &str) -> Result<PathBuf, String> {
    if conflict_filename.contains('/')
        || conflict_filename.contains('\\')
        || conflict_filename.contains("..")
    {
        return Err("Tên file xung đột không hợp lệ.".to_string());
    }
    let valid_files = detect_conflict_files(data_dir);
    if !valid_files.iter().any(|f| f == conflict_filename) {
        return Err(format!(
            "Không tìm thấy file xung đột '{conflict_filename}' trong thư mục dữ liệu."
        ));
    }
    Ok(data_dir.join(conflict_filename))
}

fn read_snapshot(conn: &Connection) -> Result<DbSnapshot, String> {
    let has_patient_uid = has_column(conn, "patients", "uid")?;
    let has_visit_uid = has_column(conn, "visits", "uid")?;
    let has_phones_table = has_table(conn, "patient_phones")?;
    let has_med_form = has_column(conn, "visit_medications", "form")?;

    let mut phones_by_patient: HashMap<i64, Vec<String>> = HashMap::new();
    if has_phones_table {
        let mut stmt = conn
            .prepare(
                "SELECT patient_id, phone FROM patient_phones
                 ORDER BY patient_id, sort_order ASC, id ASC",
            )
            .map_err(|e| format!("Không thể đọc danh sách SĐT: {e}"))?;
        let rows = stmt
            .query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))
            .map_err(|e| format!("Không thể truy vấn SĐT: {e}"))?;
        for row in rows {
            let (pid, phone) = row.map_err(|e| format!("Lỗi đọc dòng SĐT: {e}"))?;
            phones_by_patient.entry(pid).or_default().push(phone);
        }
    }

    let patient_sql = if has_patient_uid {
        "SELECT id, uid, full_name, dob, address, guardian_name, guardian_relation, notes, created_at, updated_at
         FROM patients ORDER BY id ASC"
    } else {
        "SELECT id, 'legacy-p-' || id || '-' || created_at, full_name, dob, address, guardian_name, guardian_relation, notes, created_at, updated_at
         FROM patients ORDER BY id ASC"
    };
    let mut p_stmt = conn
        .prepare(patient_sql)
        .map_err(|e| format!("Không thể đọc bảng bệnh nhân: {e}"))?;
    let patients: Vec<RawPatient> = p_stmt
        .query_map([], |row| {
            let id: i64 = row.get(0)?;
            Ok(RawPatient {
                id,
                uid: row.get(1)?,
                full_name: row.get(2)?,
                dob: row.get(3)?,
                address: row.get(4)?,
                guardian_name: row.get(5)?,
                guardian_relation: row.get(6)?,
                notes: row.get(7)?,
                created_at: row.get(8)?,
                updated_at: row.get(9)?,
                phones: Vec::new(),
            })
        })
        .map_err(|e| format!("Không thể truy vấn bệnh nhân: {e}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("Lỗi đọc dòng bệnh nhân: {e}"))?
        .into_iter()
        .map(|mut p| {
            p.phones = phones_by_patient.remove(&p.id).unwrap_or_default();
            p
        })
        .collect();

    let mut meds_by_visit: HashMap<i64, Vec<RawMed>> = HashMap::new();
    let med_sql = if has_med_form {
        "SELECT visit_id, drug_name, dosage, form FROM visit_medications ORDER BY visit_id, sort_order ASC, id ASC"
    } else {
        "SELECT visit_id, drug_name, dosage, 'TP' FROM visit_medications ORDER BY visit_id, sort_order ASC, id ASC"
    };
    let mut m_stmt = conn
        .prepare(med_sql)
        .map_err(|e| format!("Không thể đọc bảng thuốc: {e}"))?;
    let med_rows = m_stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                RawMed {
                    drug_name: row.get(1)?,
                    dosage: row.get(2)?,
                    form: row.get(3)?,
                },
            ))
        })
        .map_err(|e| format!("Không thể truy vấn thuốc: {e}"))?;
    for row in med_rows {
        let (vid, med) = row.map_err(|e| format!("Lỗi đọc dòng thuốc: {e}"))?;
        meds_by_visit.entry(vid).or_default().push(med);
    }

    let visit_sql = if has_visit_uid {
        "SELECT id, uid, patient_id, visit_date, visit_type, weight_kg, diagnosis, treatment_days, followup_date, created_at, updated_at
         FROM visits ORDER BY id ASC"
    } else {
        "SELECT id, 'legacy-v-' || id || '-' || created_at, patient_id, visit_date, visit_type, weight_kg, diagnosis, treatment_days, followup_date, created_at, updated_at
         FROM visits ORDER BY id ASC"
    };
    let mut v_stmt = conn
        .prepare(visit_sql)
        .map_err(|e| format!("Không thể đọc bảng đợt khám: {e}"))?;
    let visits: Vec<RawVisit> = v_stmt
        .query_map([], |row| {
            let id: i64 = row.get(0)?;
            Ok(RawVisit {
                id,
                uid: row.get(1)?,
                patient_id: row.get(2)?,
                visit_date: row.get(3)?,
                visit_type: row.get(4)?,
                weight_kg: row.get(5)?,
                diagnosis: row.get(6)?,
                treatment_days: row.get(7)?,
                followup_date: row.get(8)?,
                created_at: row.get(9)?,
                updated_at: row.get(10)?,
                medications: Vec::new(),
            })
        })
        .map_err(|e| format!("Không thể truy vấn đợt khám: {e}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("Lỗi đọc dòng đợt khám: {e}"))?
        .into_iter()
        .map(|mut v| {
            v.medications = meds_by_visit.remove(&v.id).unwrap_or_default();
            v
        })
        .collect();

    Ok(DbSnapshot {
        has_phones_table,
        patients,
        visits,
    })
}

fn read_conflict_snapshot(conflict_path: &Path) -> Result<DbSnapshot, String> {
    let conn = Connection::open_with_flags(conflict_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| format!("Không thể mở file xung đột để kiểm tra: {e}"))?;
    let check: String = conn
        .query_row("PRAGMA quick_check;", [], |r| r.get(0))
        .map_err(|e| format!("File xung đột bị hỏng hoặc không phải SQLite: {e}"))?;
    if !check.eq_ignore_ascii_case("ok") {
        return Err(format!("File xung đột không toàn vẹn: {check}"));
    }
    let version: i32 = conn
        .query_row("PRAGMA user_version;", [], |r| r.get(0))
        .map_err(|e| format!("Không thể đọc phiên bản file xung đột: {e}"))?;
    if version < 1 {
        return Err("File xung đột chưa có dữ liệu phòng khám hợp lệ.".to_string());
    }
    if version > CURRENT_SCHEMA_VERSION {
        return Err(
            "File xung đột thuộc phiên bản ứng dụng mới hơn. Vui lòng cập nhật file .exe trước khi gộp."
                .to_string(),
        );
    }
    read_snapshot(&conn)
}

fn patient_content_differs(main_p: &RawPatient, conf_p: &RawPatient, compare_phones: bool) -> bool {
    main_p.full_name != conf_p.full_name
        || main_p.dob != conf_p.dob
        || main_p.address != conf_p.address
        || main_p.guardian_name != conf_p.guardian_name
        || main_p.guardian_relation != conf_p.guardian_relation
        || main_p.notes != conf_p.notes
        || (compare_phones && main_p.phones != conf_p.phones)
}

fn visit_content_differs(main_v: &RawVisit, conf_v: &RawVisit) -> bool {
    main_v.visit_date != conf_v.visit_date
        || main_v.visit_type != conf_v.visit_type
        || main_v.weight_kg != conf_v.weight_kg
        || main_v.diagnosis != conf_v.diagnosis
        || main_v.treatment_days != conf_v.treatment_days
        || main_v.followup_date != conf_v.followup_date
        || main_v.medications != conf_v.medications
}

struct MergePlan {
    new_patients: Vec<RawPatient>,
    updated_patients: Vec<(i64, RawPatient, String)>, // (main_patient_id, effective_patient, main_updated_at)
    new_visits: Vec<(String, String, RawVisit)>,      // (patient_uid, patient_name, visit)
    updated_visits: Vec<(i64, String, RawVisit, String)>, // (main_visit_id, patient_name, visit, main_updated_at)
    unchanged_or_older_count: usize,
    replace_phones_on_update: bool,
}

fn build_merge_plan(main_snap: &DbSnapshot, conf_snap: &DbSnapshot) -> MergePlan {
    let main_patients_by_uid: HashMap<&str, &RawPatient> = main_snap
        .patients
        .iter()
        .map(|p| (p.uid.as_str(), p))
        .collect();
    let main_visits_by_uid: HashMap<&str, &RawVisit> = main_snap
        .visits
        .iter()
        .map(|v| (v.uid.as_str(), v))
        .collect();
    let conf_patients_by_id: HashMap<i64, &RawPatient> =
        conf_snap.patients.iter().map(|p| (p.id, p)).collect();

    // Precompute earliest visit date per patient UID across both DBs so updating DOB never breaks age math.
    let main_patient_uid_by_id: HashMap<i64, &str> = main_snap
        .patients
        .iter()
        .map(|p| (p.id, p.uid.as_str()))
        .collect();
    let mut earliest_visit_by_puid: HashMap<&str, &str> = HashMap::new();
    for v in &main_snap.visits {
        if let Some(&puid) = main_patient_uid_by_id.get(&v.patient_id) {
            earliest_visit_by_puid
                .entry(puid)
                .and_modify(|e| {
                    if v.visit_date.as_str() < *e {
                        *e = v.visit_date.as_str();
                    }
                })
                .or_insert(v.visit_date.as_str());
        }
    }
    for v in &conf_snap.visits {
        if let Some(cp) = conf_patients_by_id.get(&v.patient_id) {
            earliest_visit_by_puid
                .entry(cp.uid.as_str())
                .and_modify(|e| {
                    if v.visit_date.as_str() < *e {
                        *e = v.visit_date.as_str();
                    }
                })
                .or_insert(v.visit_date.as_str());
        }
    }

    let mut new_patients = Vec::new();
    let mut updated_patients = Vec::new();
    let mut unchanged_or_older_count = 0usize;

    for cp in &conf_snap.patients {
        if let Some(mp) = main_patients_by_uid.get(cp.uid.as_str()) {
            if cp.updated_at > mp.updated_at
                && patient_content_differs(mp, cp, conf_snap.has_phones_table)
            {
                let mut effective = cp.clone();
                if let Some(&min_vdate) = earliest_visit_by_puid.get(cp.uid.as_str()) {
                    if effective.dob.as_str() > min_vdate {
                        effective.dob = mp.dob.clone();
                    }
                }
                updated_patients.push((mp.id, effective, mp.updated_at.clone()));
            } else {
                unchanged_or_older_count += 1;
            }
        } else {
            new_patients.push(cp.clone());
        }
    }

    let mut new_visits = Vec::new();
    let mut updated_visits = Vec::new();
    for cv in &conf_snap.visits {
        let Some(cp) = conf_patients_by_id.get(&cv.patient_id) else {
            continue;
        };
        if let Some(mv) = main_visits_by_uid.get(cv.uid.as_str()) {
            if cv.updated_at > mv.updated_at && visit_content_differs(mv, cv) {
                updated_visits.push((
                    mv.id,
                    cp.full_name.clone(),
                    cv.clone(),
                    mv.updated_at.clone(),
                ));
            } else {
                unchanged_or_older_count += 1;
            }
        } else {
            new_visits.push((cp.uid.clone(), cp.full_name.clone(), cv.clone()));
        }
    }

    MergePlan {
        new_patients,
        updated_patients,
        new_visits,
        updated_visits,
        unchanged_or_older_count,
        replace_phones_on_update: conf_snap.has_phones_table,
    }
}

pub fn preview_conflict_merge(
    main_conn: &Connection,
    data_dir: &Path,
    conflict_filename: &str,
) -> Result<ConflictMergePreview, String> {
    let conflict_path = resolve_conflict_path(data_dir, conflict_filename)?;
    let main_snap = read_snapshot(main_conn)?;
    let conf_snap = read_conflict_snapshot(&conflict_path)?;
    let plan = build_merge_plan(&main_snap, &conf_snap);

    let mut visit_count_by_puid: HashMap<&str, usize> = HashMap::new();
    for (puid, _, _) in &plan.new_visits {
        *visit_count_by_puid.entry(puid.as_str()).or_insert(0) += 1;
    }

    let new_patient_uids: HashMap<&str, ()> = plan
        .new_patients
        .iter()
        .map(|p| (p.uid.as_str(), ()))
        .collect();

    let new_patients = plan
        .new_patients
        .iter()
        .map(|p| MergePatientItem {
            full_name: p.full_name.clone(),
            dob: p.dob.clone(),
            visit_count: *visit_count_by_puid.get(p.uid.as_str()).unwrap_or(&0),
        })
        .collect();

    let updated_patients = plan
        .updated_patients
        .iter()
        .map(|(_, p, main_updated_at)| MergePatientUpdate {
            full_name: p.full_name.clone(),
            dob: p.dob.clone(),
            conflict_updated_at: p.updated_at.clone(),
            main_updated_at: main_updated_at.clone(),
        })
        .collect();

    // Only list standalone new visits for existing patients (visits for new patients are counted under new_patients).
    let new_visits = plan
        .new_visits
        .iter()
        .filter(|(puid, _, _)| !new_patient_uids.contains_key(puid.as_str()))
        .map(|(_, patient_name, v)| MergeVisitItem {
            patient_name: patient_name.clone(),
            visit_date: v.visit_date.clone(),
            diagnosis: v.diagnosis.clone(),
        })
        .collect();

    let updated_visits = plan
        .updated_visits
        .iter()
        .map(|(_, patient_name, v, main_updated_at)| MergeVisitUpdate {
            patient_name: patient_name.clone(),
            visit_date: v.visit_date.clone(),
            diagnosis: v.diagnosis.clone(),
            conflict_updated_at: v.updated_at.clone(),
            main_updated_at: main_updated_at.clone(),
        })
        .collect();

    Ok(ConflictMergePreview {
        conflict_filename: conflict_filename.to_string(),
        new_patients,
        updated_patients,
        new_visits,
        updated_visits,
        unchanged_or_older_count: plan.unchanged_or_older_count,
    })
}

pub fn apply_conflict_merge(
    main_conn: &mut Connection,
    data_dir: &Path,
    backups_dir: &Path,
    conflict_filename: &str,
) -> Result<ConflictMergeResult, String> {
    let conflict_path = resolve_conflict_path(data_dir, conflict_filename)?;
    let main_snap = read_snapshot(main_conn)?;
    let conf_snap = read_conflict_snapshot(&conflict_path)?;
    let plan = build_merge_plan(&main_snap, &conf_snap);

    let backup_path = create_pre_merge_backup(main_conn, backups_dir)?;

    let mut patient_id_by_uid: HashMap<String, i64> = main_snap
        .patients
        .iter()
        .map(|p| (p.uid.clone(), p.id))
        .collect();

    let tx = main_conn
        .transaction()
        .map_err(|e| format!("Không thể bắt đầu transaction gộp dữ liệu: {e}"))?;

    for p in &plan.new_patients {
        let relation = validate_guardian_relation(&p.guardian_relation).unwrap_or("Chưa xác định");
        tx.execute(
            "INSERT INTO patients (
                uid, full_name, full_name_norm, dob,
                address, address_norm,
                guardian_name, guardian_name_norm, guardian_relation,
                notes, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                p.uid,
                p.full_name,
                normalize_vietnamese(&p.full_name),
                p.dob,
                p.address,
                normalize_vietnamese(&p.address),
                p.guardian_name,
                normalize_vietnamese(&p.guardian_name),
                relation,
                p.notes,
                p.created_at,
                p.updated_at,
            ],
        )
        .map_err(|e| format!("Không thể thêm bệnh nhân '{}' khi gộp: {e}", p.full_name))?;
        let new_pid = tx.last_insert_rowid();
        patient_id_by_uid.insert(p.uid.clone(), new_pid);
        for (idx, phone) in p.phones.iter().enumerate() {
            let trimmed = phone.trim();
            if trimmed.is_empty() {
                continue;
            }
            tx.execute(
                "INSERT INTO patient_phones (patient_id, sort_order, phone, phone_norm)
                 VALUES (?1, ?2, ?3, ?4)",
                params![new_pid, idx as i64, trimmed, normalize_phone(trimmed)],
            )
            .map_err(|e| format!("Không thể thêm SĐT khi gộp: {e}"))?;
        }
    }

    for (main_pid, p, _) in &plan.updated_patients {
        let relation = validate_guardian_relation(&p.guardian_relation).unwrap_or("Chưa xác định");
        tx.execute(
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
                normalize_vietnamese(&p.full_name),
                p.dob,
                p.address,
                normalize_vietnamese(&p.address),
                p.guardian_name,
                normalize_vietnamese(&p.guardian_name),
                relation,
                p.notes,
                p.updated_at,
                main_pid,
            ],
        )
        .map_err(|e| format!("Không thể cập nhật bệnh nhân '{}' khi gộp: {e}", p.full_name))?;

        if plan.replace_phones_on_update {
            tx.execute(
                "DELETE FROM patient_phones WHERE patient_id = ?1",
                [main_pid],
            )
            .map_err(|e| format!("Không thể cập nhật SĐT khi gộp: {e}"))?;
            for (idx, phone) in p.phones.iter().enumerate() {
                let trimmed = phone.trim();
                if trimmed.is_empty() {
                    continue;
                }
                tx.execute(
                    "INSERT INTO patient_phones (patient_id, sort_order, phone, phone_norm)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![main_pid, idx as i64, trimmed, normalize_phone(trimmed)],
                )
                .map_err(|e| format!("Không thể lưu SĐT khi gộp: {e}"))?;
            }
        }
    }

    for (puid, _, v) in &plan.new_visits {
        let Some(&target_pid) = patient_id_by_uid.get(puid) else {
            continue;
        };
        let visit_type = if v.visit_type == "followup" {
            "followup"
        } else {
            "new"
        };
        let weight_kg = validate_weight_kg(v.weight_kg).unwrap_or(None);
        tx.execute(
            "INSERT INTO visits (
                uid, patient_id, visit_date, visit_type, weight_kg,
                diagnosis, treatment_days, followup_date, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                v.uid,
                target_pid,
                v.visit_date,
                visit_type,
                weight_kg,
                v.diagnosis,
                v.treatment_days,
                v.followup_date,
                v.created_at,
                v.updated_at,
            ],
        )
        .map_err(|e| format!("Không thể thêm đợt khám ngày {} khi gộp: {e}", v.visit_date))?;
        let new_vid = tx.last_insert_rowid();
        for (idx, m) in v.medications.iter().enumerate() {
            let name = m.drug_name.trim();
            if name.is_empty() {
                continue;
            }
            let form = validate_medication_form(&m.form).unwrap_or(DEFAULT_MEDICATION_FORM);
            tx.execute(
                "INSERT INTO visit_medications (visit_id, sort_order, drug_name, drug_name_norm, dosage, form)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    new_vid,
                    idx as i64,
                    name,
                    normalize_vietnamese(name),
                    m.dosage.trim(),
                    form,
                ],
            )
            .map_err(|e| format!("Không thể thêm dòng thuốc khi gộp: {e}"))?;
        }
    }

    for (main_vid, _, v, _) in &plan.updated_visits {
        let visit_type = if v.visit_type == "followup" {
            "followup"
        } else {
            "new"
        };
        let weight_kg = validate_weight_kg(v.weight_kg).unwrap_or(None);
        tx.execute(
            "UPDATE visits SET
                visit_date = ?1,
                visit_type = ?2,
                weight_kg = ?3,
                diagnosis = ?4,
                treatment_days = ?5,
                followup_date = ?6,
                updated_at = ?7
             WHERE id = ?8",
            params![
                v.visit_date,
                visit_type,
                weight_kg,
                v.diagnosis,
                v.treatment_days,
                v.followup_date,
                v.updated_at,
                main_vid,
            ],
        )
        .map_err(|e| format!("Không thể cập nhật đợt khám ngày {} khi gộp: {e}", v.visit_date))?;
        tx.execute(
            "DELETE FROM visit_medications WHERE visit_id = ?1",
            [main_vid],
        )
        .map_err(|e| format!("Không thể xóa thuốc cũ khi gộp: {e}"))?;
        for (idx, m) in v.medications.iter().enumerate() {
            let name = m.drug_name.trim();
            if name.is_empty() {
                continue;
            }
            let form = validate_medication_form(&m.form).unwrap_or(DEFAULT_MEDICATION_FORM);
            tx.execute(
                "INSERT INTO visit_medications (visit_id, sort_order, drug_name, drug_name_norm, dosage, form)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    main_vid,
                    idx as i64,
                    name,
                    normalize_vietnamese(name),
                    m.dosage.trim(),
                    form,
                ],
            )
            .map_err(|e| format!("Không thể lưu dòng thuốc khi gộp: {e}"))?;
        }
    }

    tx.commit()
        .map_err(|e| format!("Không thể commit gộp dữ liệu xung đột: {e}"))?;

    let archived_path = archive_conflict_file(data_dir, backups_dir, conflict_filename)?;
    let remaining_conflicts = detect_conflict_files(data_dir);

    Ok(ConflictMergeResult {
        conflict_filename: conflict_filename.to_string(),
        added_patients: plan.new_patients.len(),
        updated_patients: plan.updated_patients.len(),
        added_visits: plan.new_visits.len(),
        updated_visits: plan.updated_visits.len(),
        backup_file: backup_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        archived_conflict_file: archived_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        remaining_conflicts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{open_and_migrate, DB_FILE_NAME};
    use crate::repo::{
        create_patient, create_visit, get_patient_detail, list_patients, update_patient,
        update_visit, MedicationItem, PatientFilter, PatientInput, VisitInput,
    };
    use chrono::NaiveDate;
    use std::fs;
    use tempfile::TempDir;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn p_input(name: &str, dob: &str, notes: &str, phones: Vec<&str>) -> PatientInput {
        PatientInput {
            full_name: name.to_string(),
            dob: dob.to_string(),
            address: "Q1".to_string(),
            guardian_name: "Lan".to_string(),
            guardian_relation: "Mẹ".to_string(),
            phones: phones.into_iter().map(str::to_string).collect(),
            notes: notes.to_string(),
        }
    }

    fn v_input(pid: i64, date: &str, diag: &str, drug: &str) -> VisitInput {
        VisitInput {
            patient_id: pid,
            visit_date: date.to_string(),
            visit_type: "new".to_string(),
            weight_kg: Some(12.5),
            diagnosis: diag.to_string(),
            treatment_days: Some(3),
            followup_date: None,
            medications: vec![MedicationItem {
                drug_name: drug.to_string(),
                dosage: "2".to_string(),
                form: "gói".to_string(),
            }],
        }
    }

    #[test]
    fn offline_divergence_merges_distinct_new_patients_and_newer_updates_without_collision() {
        let dir = TempDir::new().unwrap();
        let data_dir = dir.path();
        let backups_dir = data_dir.join("backups");
        let main_path = data_dir.join(DB_FILE_NAME);
        let conflict_name = "clinic_data-PC-PHONGKHAM.db";
        let conflict_path = data_dir.join(conflict_name);
        let today = d(2026, 12, 31);

        // Step 1: Common baseline shared by both PCs before going offline
        let mut main_conn = open_and_migrate(&main_path, false, &backups_dir).unwrap();
        let shared_pid = create_patient(
            &main_conn,
            &p_input("Bé Chung", "2024-01-01", "Ban đầu", vec!["0901111111"]),
            today,
            "2026-12-30T08:00:00",
        )
        .unwrap();
        let shared_vid = create_visit(
            &mut main_conn,
            &v_input(shared_pid, "2026-12-30", "Ho nhẹ", "Prospan"),
            "2026-12-30T08:05:00",
        )
        .unwrap();
        drop(main_conn);

        // Copy baseline to simulate PC-B's offline copy
        fs::copy(&main_path, &conflict_path).unwrap();

        // Step 2: PC-A (main) adds patient #2 ("Bé An") and edits shared visit at 10:00
        let mut main_conn = open_and_migrate(&main_path, false, &backups_dir).unwrap();
        create_patient(
            &main_conn,
            &p_input("Bé An (PC-A)", "2023-05-01", "", vec!["0902222222"]),
            today,
            "2026-12-31T09:00:00",
        )
        .unwrap();
        update_visit(
            &mut main_conn,
            shared_vid,
            &v_input(shared_pid, "2026-12-30", "Sửa mới hơn ở PC-A", "Prospan"),
            "2026-12-31T10:00:00",
        )
        .unwrap();

        // Step 3: PC-B (conflict) ALSO gets id=2 ("Bé Bình"), updates Bé Chung's profile at 11:00,
        // adds a brand-new visit for Bé Chung, and had an older edit on shared_vid at 09:30
        {
            let mut conf_conn = open_and_migrate(&conflict_path, false, &backups_dir).unwrap();
            let conf_new_pid = create_patient(
                &conf_conn,
                &p_input("Bé Bình (PC-B)", "2022-07-01", "Dị ứng", vec!["0903333333"]),
                today,
                "2026-12-31T09:10:00",
            )
            .unwrap();
            create_visit(
                &mut conf_conn,
                &v_input(conf_new_pid, "2026-12-31", "Sốt siêu vi", "Hapacol"),
                "2026-12-31T09:15:00",
            )
            .unwrap();
            update_patient(
                &conf_conn,
                shared_pid,
                &p_input("Bé Chung", "2024-01-01", "Cập nhật từ PC-B", vec!["0901111111", "0909999999"]),
                today,
                "2026-12-31T11:00:00",
            )
            .unwrap();
            create_visit(
                &mut conf_conn,
                &v_input(shared_pid, "2026-12-31", "Tái khám ở PC-B", "Augmentin"),
                "2026-12-31T11:05:00",
            )
            .unwrap();
            update_visit(
                &mut conf_conn,
                shared_vid,
                &v_input(shared_pid, "2026-12-30", "Sửa cũ hơn ở PC-B", "Prospan"),
                "2026-12-31T09:30:00",
            )
            .unwrap();
        }

        // Step 4: Preview must report exact diff without mutating main
        let preview = preview_conflict_merge(&main_conn, data_dir, conflict_name).unwrap();
        assert_eq!(preview.new_patients.len(), 1);
        assert_eq!(preview.new_patients[0].full_name, "Bé Bình (PC-B)");
        assert_eq!(preview.new_patients[0].visit_count, 1);
        assert_eq!(preview.updated_patients.len(), 1);
        assert_eq!(preview.updated_patients[0].full_name, "Bé Chung");
        assert_eq!(preview.new_visits.len(), 1);
        assert_eq!(preview.new_visits[0].diagnosis, "Tái khám ở PC-B");
        assert_eq!(preview.updated_visits.len(), 0); // PC-A's 10:00 edit beats PC-B's 09:30 edit

        // Step 5: Apply merge
        let res = apply_conflict_merge(&mut main_conn, data_dir, &backups_dir, conflict_name).unwrap();
        assert_eq!(res.added_patients, 1);
        assert_eq!(res.updated_patients, 1);
        assert_eq!(res.added_visits, 2); // 1 for Bé Bình + 1 new visit for Bé Chung
        assert_eq!(res.updated_visits, 0);
        assert!(res.remaining_conflicts.is_empty());
        assert!(!conflict_path.exists());
        assert!(backups_dir.join(&res.backup_file).exists());
        assert!(backups_dir.join(&res.archived_conflict_file).exists());

        // Verify ALL 3 patients coexist cleanly with exact data
        let all = list_patients(&main_conn, &PatientFilter::default(), today).unwrap();
        let names: Vec<&str> = all.iter().map(|p| p.full_name.as_str()).collect();
        assert_eq!(all.len(), 3);
        assert!(names.contains(&"Bé Chung"));
        assert!(names.contains(&"Bé An (PC-A)"));
        assert!(names.contains(&"Bé Bình (PC-B)"));

        let chung = get_patient_detail(&main_conn, shared_pid, today).unwrap();
        assert_eq!(chung.notes, "Cập nhật từ PC-B");
        assert_eq!(chung.phones, vec!["0901111111", "0909999999"]);
        assert_eq!(chung.visits.len(), 2);
        assert_eq!(chung.visits[0].diagnosis, "Tái khám ở PC-B");
        assert_eq!(chung.visits[1].diagnosis, "Sửa mới hơn ở PC-A");
    }

    #[test]
    fn rejects_path_traversal_and_non_conflict_files() {
        let dir = TempDir::new().unwrap();
        let data_dir = dir.path();
        let backups_dir = data_dir.join("backups");
        let main_path = data_dir.join(DB_FILE_NAME);
        let main_conn = open_and_migrate(&main_path, false, &backups_dir).unwrap();

        assert!(preview_conflict_merge(&main_conn, data_dir, "../evil.db").is_err());
        assert!(preview_conflict_merge(&main_conn, data_dir, "clinic_data.db").is_err());
        assert!(preview_conflict_merge(&main_conn, data_dir, "clinic_data-missing.db").is_err());
    }

    #[test]
    fn merges_older_schema_conflict_preserving_main_phones_and_archives_noop_conflict() {
        let dir = TempDir::new().unwrap();
        let data_dir = dir.path();
        let backups_dir = data_dir.join("backups");
        let main_path = data_dir.join(DB_FILE_NAME);
        let legacy_conflict_name = "clinic_data (1).db";
        let legacy_conflict_path = data_dir.join(legacy_conflict_name);
        let today = d(2026, 12, 31);

        // Seed a minimal v1 conflict DB (no uid, no patient_phones, no visit_medications.form)
        {
            let conn = Connection::open(&legacy_conflict_path).unwrap();
            conn.execute_batch(
                "CREATE TABLE patients (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    full_name TEXT NOT NULL, full_name_norm TEXT NOT NULL, dob TEXT NOT NULL,
                    address TEXT NOT NULL DEFAULT '', address_norm TEXT NOT NULL DEFAULT '',
                    guardian_name TEXT NOT NULL DEFAULT '', guardian_name_norm TEXT NOT NULL DEFAULT '',
                    guardian_relation TEXT NOT NULL DEFAULT 'Chưa xác định',
                    notes TEXT NOT NULL DEFAULT '', created_at TEXT NOT NULL, updated_at TEXT NOT NULL
                );
                CREATE TABLE visits (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    patient_id INTEGER NOT NULL, visit_date TEXT NOT NULL, visit_type TEXT NOT NULL,
                    weight_kg REAL NULL, diagnosis TEXT NOT NULL DEFAULT '',
                    treatment_days INTEGER NULL, followup_date TEXT NULL,
                    created_at TEXT NOT NULL, updated_at TEXT NOT NULL
                );
                CREATE TABLE visit_medications (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    visit_id INTEGER NOT NULL, sort_order INTEGER NOT NULL,
                    drug_name TEXT NOT NULL, drug_name_norm TEXT NOT NULL, dosage TEXT NOT NULL DEFAULT ''
                );
                INSERT INTO patients (id, full_name, full_name_norm, dob, notes, created_at, updated_at)
                VALUES (1, 'Bé Cũ', 'be cu', '2023-05-10', 'Cập nhật v1 mới hơn', '2026-12-29T08:00:00', '2026-12-31T12:00:00');
                INSERT INTO visits (id, patient_id, visit_date, visit_type, diagnosis, created_at, updated_at)
                VALUES (1, 1, '2026-12-31', 'new', 'Khám ở v1', '2026-12-31T12:00:00', '2026-12-31T12:00:00');
                INSERT INTO visit_medications (visit_id, sort_order, drug_name, drug_name_norm, dosage)
                VALUES (1, 0, 'Hapacol', 'hapacol', '2');
                PRAGMA user_version = 1;",
            )
            .unwrap();
        }

        // Main v4 DB has the same pre-v4 patient (same deterministic legacy UID) with phones already added
        let mut main_conn = open_and_migrate(&main_path, false, &backups_dir).unwrap();
        main_conn
            .execute(
                "INSERT INTO patients (uid, full_name, full_name_norm, dob, notes, created_at, updated_at)
                 VALUES ('legacy-p-1-2026-12-29T08:00:00', 'Bé Cũ', 'be cu', '2023-05-10', 'Cũ', '2026-12-29T08:00:00', '2026-12-29T08:00:00')",
                [],
            )
            .unwrap();
        let pid = main_conn.last_insert_rowid();
        main_conn
            .execute(
                "INSERT INTO patient_phones (patient_id, sort_order, phone, phone_norm)
                 VALUES (?1, 0, '0909 888 777', '0909888777')",
                [pid],
            )
            .unwrap();

        let res = apply_conflict_merge(&mut main_conn, data_dir, &backups_dir, legacy_conflict_name).unwrap();
        assert_eq!(res.added_patients, 0);
        assert_eq!(res.updated_patients, 1);
        assert_eq!(res.added_visits, 1);

        let detail = get_patient_detail(&main_conn, pid, today).unwrap();
        assert_eq!(detail.notes, "Cập nhật v1 mới hơn");
        // Phones in v4 main DB must NOT be wiped when merging from pre-v3 conflict DB
        assert_eq!(detail.phones, vec!["0909 888 777"]);
        assert_eq!(detail.visits.len(), 1);
        assert_eq!(detail.visits[0].medications[0].form, "TP");

        // Archiving a conflict DB with 0 newer changes still clears conflict cleanly
        let noop_conflict = "clinic_data - Copy.db";
        fs::copy(&main_path, data_dir.join(noop_conflict)).unwrap();
        let noop_preview = preview_conflict_merge(&main_conn, data_dir, noop_conflict).unwrap();
        assert!(noop_preview.new_patients.is_empty());
        assert!(noop_preview.updated_patients.is_empty());
        assert!(noop_preview.new_visits.is_empty());
        assert!(noop_preview.updated_visits.is_empty());
        let noop_res = apply_conflict_merge(&mut main_conn, data_dir, &backups_dir, noop_conflict).unwrap();
        assert!(noop_res.remaining_conflicts.is_empty());
        assert!(!data_dir.join(noop_conflict).exists());
    }
}
