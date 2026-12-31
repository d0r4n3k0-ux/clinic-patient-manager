use rusqlite::{Connection, OpenFlags};
use std::fs;
use std::path::Path;
use std::time::Duration;

pub const CURRENT_SCHEMA_VERSION: i32 = 4;
pub const DB_FILE_NAME: &str = "clinic_data.db";
const BUSY_TIMEOUT_MS: u64 = 5000;

const FUTURE_VERSION_ERR: &str =
    "Cơ sở dữ liệu thuộc phiên bản mới hơn. Vui lòng cập nhật file ứng dụng mới nhất.";

const SCHEMA_V1_SQL: &str = "
CREATE TABLE patients (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    full_name TEXT NOT NULL,
    full_name_norm TEXT NOT NULL,
    dob TEXT NOT NULL,
    address TEXT NOT NULL DEFAULT '',
    address_norm TEXT NOT NULL DEFAULT '',
    guardian_name TEXT NOT NULL DEFAULT '',
    guardian_name_norm TEXT NOT NULL DEFAULT '',
    guardian_relation TEXT NOT NULL DEFAULT 'Chưa xác định',
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE visits (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    patient_id INTEGER NOT NULL REFERENCES patients(id) ON DELETE CASCADE,
    visit_date TEXT NOT NULL,
    visit_type TEXT NOT NULL CHECK (visit_type IN ('new', 'followup')),
    weight_kg REAL NULL CHECK (weight_kg IS NULL OR (weight_kg > 0 AND weight_kg <= 300)),
    diagnosis TEXT NOT NULL DEFAULT '',
    treatment_days INTEGER NULL CHECK (treatment_days IS NULL OR treatment_days > 0),
    followup_date TEXT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE visit_medications (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    visit_id INTEGER NOT NULL REFERENCES visits(id) ON DELETE CASCADE,
    sort_order INTEGER NOT NULL,
    drug_name TEXT NOT NULL,
    drug_name_norm TEXT NOT NULL,
    dosage TEXT NOT NULL DEFAULT ''
);

CREATE INDEX idx_patients_name_norm ON patients(full_name_norm);
CREATE INDEX idx_patients_guardian_norm ON patients(guardian_name_norm);
CREATE INDEX idx_patients_address_norm ON patients(address_norm);
CREATE INDEX idx_visits_patient_date ON visits(patient_id, visit_date DESC);
CREATE INDEX idx_visits_followup ON visits(followup_date);
CREATE INDEX idx_meds_visit_order ON visit_medications(visit_id, sort_order);
CREATE INDEX idx_meds_name_norm ON visit_medications(drug_name_norm);
";

fn verify_quick_check(conn: &Connection) -> Result<(), String> {
    let status: String = conn
        .query_row("PRAGMA quick_check;", [], |row| row.get(0))
        .map_err(|e| format!("Tệp cơ sở dữ liệu bị lỗi hoặc không hợp lệ: {e}"))?;
    if !status.eq_ignore_ascii_case("ok") {
        return Err(format!("Kiểm tra toàn vẹn cơ sở dữ liệu thất bại: {status}"));
    }
    Ok(())
}

fn read_user_version(conn: &Connection) -> Result<i32, String> {
    conn.query_row("PRAGMA user_version;", [], |row| row.get(0))
        .map_err(|e| format!("Không thể đọc phiên bản cơ sở dữ liệu: {e}"))
}

fn migrate_v0_to_v1(conn: &mut Connection) -> Result<(), String> {
    let tx = conn
        .transaction()
        .map_err(|e| format!("Không thể bắt đầu transaction migration: {e}"))?;
    tx.execute_batch(SCHEMA_V1_SQL)
        .map_err(|e| format!("Không thể áp dụng schema v1: {e}"))?;
    tx.execute_batch("PRAGMA user_version = 1;")
        .map_err(|e| format!("Không thể cập nhật user_version: {e}"))?;
    tx.commit()
        .map_err(|e| format!("Không thể commit migration v1: {e}"))
}

fn migrate_v1_to_v2(conn: &mut Connection) -> Result<(), String> {
    let tx = conn
        .transaction()
        .map_err(|e| format!("Không thể bắt đầu transaction migration v2: {e}"))?;
    tx.execute_batch(
        "ALTER TABLE visit_medications ADD COLUMN form TEXT NOT NULL DEFAULT 'TP';
         PRAGMA user_version = 2;",
    )
    .map_err(|e| format!("Không thể áp dụng schema v2: {e}"))?;
    tx.commit()
        .map_err(|e| format!("Không thể commit migration v2: {e}"))
}

fn migrate_v2_to_v3(conn: &mut Connection) -> Result<(), String> {
    let tx = conn
        .transaction()
        .map_err(|e| format!("Không thể bắt đầu transaction migration v3: {e}"))?;
    tx.execute_batch(
        "CREATE TABLE patient_phones (
             id INTEGER PRIMARY KEY AUTOINCREMENT,
             patient_id INTEGER NOT NULL REFERENCES patients(id) ON DELETE CASCADE,
             sort_order INTEGER NOT NULL,
             phone TEXT NOT NULL,
             phone_norm TEXT NOT NULL
         );
         CREATE INDEX idx_patient_phones_patient_order ON patient_phones(patient_id, sort_order);
         CREATE INDEX idx_patient_phones_norm ON patient_phones(phone_norm);
         PRAGMA user_version = 3;",
    )
    .map_err(|e| format!("Không thể áp dụng schema v3: {e}"))?;
    tx.commit()
        .map_err(|e| format!("Không thể commit migration v3: {e}"))
}

fn migrate_v3_to_v4(conn: &mut Connection) -> Result<(), String> {
    let tx = conn
        .transaction()
        .map_err(|e| format!("Không thể bắt đầu transaction migration v4: {e}"))?;
    tx.execute_batch(
        "ALTER TABLE patients ADD COLUMN uid TEXT NOT NULL DEFAULT '';
         UPDATE patients SET uid = 'legacy-p-' || id || '-' || created_at WHERE uid = '';
         CREATE UNIQUE INDEX idx_patients_uid ON patients(uid);
         ALTER TABLE visits ADD COLUMN uid TEXT NOT NULL DEFAULT '';
         UPDATE visits SET uid = 'legacy-v-' || id || '-' || created_at WHERE uid = '';
         CREATE UNIQUE INDEX idx_visits_uid ON visits(uid);
         PRAGMA user_version = 4;",
    )
    .map_err(|e| format!("Không thể áp dụng schema v4: {e}"))?;
    tx.commit()
        .map_err(|e| format!("Không thể commit migration v4: {e}"))
}

pub fn open_and_migrate(
    db_path: &Path,
    read_only: bool,
    backups_dir: &Path,
) -> Result<Connection, String> {
    if read_only {
        if !db_path.exists() {
            return Err(format!(
                "Không tìm thấy tệp cơ sở dữ liệu: {}",
                db_path.display()
            ));
        }
        let conn = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|e| format!("Không thể mở cơ sở dữ liệu chỉ xem: {e}"))?;
        conn.busy_timeout(Duration::from_millis(BUSY_TIMEOUT_MS))
            .map_err(|e| format!("Không thể đặt busy_timeout: {e}"))?;
        verify_quick_check(&conn)?;
        let version = read_user_version(&conn)?;
        if version > CURRENT_SCHEMA_VERSION {
            return Err(FUTURE_VERSION_ERR.to_string());
        }
        if version < CURRENT_SCHEMA_VERSION {
            return Err(
                "Cơ sở dữ liệu cần được nâng cấp ở chế độ ghi trước khi mở chỉ xem.".to_string(),
            );
        }
        conn.execute_batch("PRAGMA foreign_keys = ON;")
            .map_err(|e| format!("Không thể bật foreign_keys: {e}"))?;
        return Ok(conn);
    }

    if let Some(parent) = db_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Không thể tạo thư mục dữ liệu: {e}"))?;
        }
    }

    let existed = db_path.exists();
    let mut conn = Connection::open_with_flags(
        db_path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE,
    )
    .map_err(|e| format!("Không thể mở cơ sở dữ liệu: {e}"))?;
    conn.busy_timeout(Duration::from_millis(BUSY_TIMEOUT_MS))
        .map_err(|e| format!("Không thể đặt busy_timeout: {e}"))?;

    verify_quick_check(&conn)?;
    let version = read_user_version(&conn)?;
    if version > CURRENT_SCHEMA_VERSION {
        return Err(FUTURE_VERSION_ERR.to_string());
    }
    if version < 0 {
        return Err("Phiên bản cơ sở dữ liệu không hợp lệ.".to_string());
    }
    if version > 0 && version < CURRENT_SCHEMA_VERSION && existed {
        crate::storage::create_pre_migration_backup(db_path, backups_dir, version)?;
    }

    // OneDrive does not sync -wal/-shm atomically with .db, so enforce single-file DELETE journaling.
    let journal_mode: String = conn
        .query_row("PRAGMA journal_mode = DELETE;", [], |row| row.get(0))
        .map_err(|e| format!("Không thể đặt journal_mode=DELETE: {e}"))?;
    if !journal_mode.eq_ignore_ascii_case("delete") {
        return Err(format!(
            "Không thể bật chế độ single-file DELETE journal (hiện tại: {journal_mode})."
        ));
    }
    conn.execute_batch("PRAGMA synchronous = FULL; PRAGMA foreign_keys = ON;")
        .map_err(|e| format!("Không thể thiết lập PRAGMA an toàn: {e}"))?;

    if version < 1 {
        migrate_v0_to_v1(&mut conn)?;
    }
    if version < 2 {
        migrate_v1_to_v2(&mut conn)?;
    }
    if version < 3 {
        migrate_v2_to_v3(&mut conn)?;
    }
    if version < 4 {
        migrate_v3_to_v4(&mut conn)?;
    }

    Ok(conn)
}

pub fn open_in_memory_for_test() -> Connection {
    let mut conn = Connection::open_in_memory().expect("open in-memory sqlite");
    conn.execute_batch("PRAGMA foreign_keys = ON;")
        .expect("enable foreign keys");
    migrate_v0_to_v1(&mut conn).expect("migrate schema v1");
    migrate_v1_to_v2(&mut conn).expect("migrate schema v2");
    migrate_v2_to_v3(&mut conn).expect("migrate schema v3");
    migrate_v3_to_v4(&mut conn).expect("migrate schema v4");
    conn
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn pragmas_and_schema_v1_applied() {
        let dir = TempDir::new().unwrap();
        let db_path = dir.path().join(DB_FILE_NAME);
        let backups_dir = dir.path().join("backups");

        let conn = open_and_migrate(&db_path, false, &backups_dir).unwrap();

        let journal_mode: String = conn
            .query_row("PRAGMA journal_mode;", [], |r| r.get(0))
            .unwrap();
        let synchronous: i32 = conn
            .query_row("PRAGMA synchronous;", [], |r| r.get(0))
            .unwrap();
        let foreign_keys: i32 = conn
            .query_row("PRAGMA foreign_keys;", [], |r| r.get(0))
            .unwrap();
        let user_version: i32 = conn
            .query_row("PRAGMA user_version;", [], |r| r.get(0))
            .unwrap();
        let busy_timeout: i32 = conn
            .query_row("PRAGMA busy_timeout;", [], |r| r.get(0))
            .unwrap();

        assert_eq!(journal_mode.to_lowercase(), "delete");
        assert_eq!(synchronous, 2);
        assert_eq!(foreign_keys, 1);
        assert_eq!(user_version, CURRENT_SCHEMA_VERSION);
        assert_eq!(busy_timeout, BUSY_TIMEOUT_MS as i32);

        let mut stmt = conn
            .prepare("SELECT name FROM sqlite_master WHERE type='table' AND name IN ('patient_phones', 'patients', 'visits', 'visit_medications') ORDER BY name")
            .unwrap();
        let tables: Vec<String> = stmt
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        assert_eq!(
            tables,
            vec!["patient_phones", "patients", "visit_medications", "visits"]
        );

        let mut idx_stmt = conn
            .prepare("SELECT name FROM sqlite_master WHERE type='index' AND name LIKE 'idx_%' ORDER BY name")
            .unwrap();
        let indexes: Vec<String> = idx_stmt
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        assert_eq!(
            indexes,
            vec![
                "idx_meds_name_norm",
                "idx_meds_visit_order",
                "idx_patient_phones_norm",
                "idx_patient_phones_patient_order",
                "idx_patients_address_norm",
                "idx_patients_guardian_norm",
                "idx_patients_name_norm",
                "idx_patients_uid",
                "idx_visits_followup",
                "idx_visits_patient_date",
                "idx_visits_uid",
            ]
        );

        conn.execute(
            "INSERT INTO patients (uid, full_name, full_name_norm, dob, created_at, updated_at)
             VALUES ('p-test-1', 'Bé Minh', 'be minh', '2023-05-10', '2026-12-29T08:00:00', '2026-12-29T08:00:00')",
            [],
        )
        .unwrap();
        let patient_id = conn.last_insert_rowid();

        for invalid_weight in [0.0_f64, -1.0_f64, 301.0_f64] {
            let err = conn.execute(
                "INSERT INTO visits (uid, patient_id, visit_date, visit_type, weight_kg, created_at, updated_at)
                 VALUES ('v-invalid', ?1, '2026-12-29', 'new', ?2, '2026-12-29T08:00:00', '2026-12-29T08:00:00')",
                rusqlite::params![patient_id, invalid_weight],
            );
            assert!(err.is_err(), "weight_kg={invalid_weight} must be rejected");
        }

        conn.execute(
            "INSERT INTO visits (uid, patient_id, visit_date, visit_type, weight_kg, created_at, updated_at)
             VALUES ('v-test-1', ?1, '2026-12-29', 'new', NULL, '2026-12-29T08:00:00', '2026-12-29T08:00:00')",
            [patient_id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO visits (uid, patient_id, visit_date, visit_type, weight_kg, created_at, updated_at)
             VALUES ('v-test-2', ?1, '2026-12-30', 'followup', 14.5, '2026-12-30T08:00:00', '2026-12-30T08:00:00')",
            [patient_id],
        )
        .unwrap();

        assert!(!dir.path().join("clinic_data.db-wal").exists());
        assert!(!dir.path().join("clinic_data.db-shm").exists());
    }

    #[test]
    fn refuses_future_schema_version() {
        let dir = TempDir::new().unwrap();
        let db_path = dir.path().join(DB_FILE_NAME);
        let backups_dir = dir.path().join("backups");

        {
            let conn = Connection::open(&db_path).unwrap();
            conn.execute_batch("PRAGMA user_version = 99;").unwrap();
        }

        let err_rw = open_and_migrate(&db_path, false, &backups_dir).unwrap_err();
        assert!(
            err_rw.contains("cập nhật"),
            "unexpected rw error message: {err_rw}"
        );

        let err_ro = open_and_migrate(&db_path, true, &backups_dir).unwrap_err();
        assert!(
            err_ro.contains("cập nhật"),
            "unexpected ro error message: {err_ro}"
        );
    }

    #[test]
    fn detects_corrupt_db_file() {
        let dir = TempDir::new().unwrap();
        let db_path = dir.path().join(DB_FILE_NAME);
        let backups_dir = dir.path().join("backups");

        fs::write(&db_path, b"this is definitely not a valid sqlite database").unwrap();

        assert!(open_and_migrate(&db_path, false, &backups_dir).is_err());
        assert!(open_and_migrate(&db_path, true, &backups_dir).is_err());
    }

    #[test]
    fn read_only_mode_blocks_writes_and_handles_missing_db() {
        let dir = TempDir::new().unwrap();
        let missing_path = dir.path().join("missing.db");
        let backups_dir = dir.path().join("backups");

        assert!(open_and_migrate(&missing_path, true, &backups_dir).is_err());

        let db_path = dir.path().join(DB_FILE_NAME);
        let rw_conn = open_and_migrate(&db_path, false, &backups_dir).unwrap();
        drop(rw_conn);

        let ro_conn = open_and_migrate(&db_path, true, &backups_dir).unwrap();
        let count: i64 = ro_conn
            .query_row("SELECT COUNT(*) FROM patients", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 0);

        let insert_res = ro_conn.execute(
            "INSERT INTO patients (full_name, full_name_norm, dob, created_at, updated_at)
             VALUES ('Blocked', 'blocked', '2024-01-01', '2026-12-29T08:00:00', '2026-12-29T08:00:00')",
            [],
        );
        assert!(insert_res.is_err());
    }

    #[test]
    fn migrates_v1_to_v2_preserving_data_and_creating_backup() {
        let dir = TempDir::new().unwrap();
        let db_path = dir.path().join(DB_FILE_NAME);
        let backups_dir = dir.path().join("backups");

        {
            let mut conn = Connection::open(&db_path).unwrap();
            conn.execute_batch("PRAGMA journal_mode = DELETE; PRAGMA foreign_keys = ON;")
                .unwrap();
            migrate_v0_to_v1(&mut conn).unwrap();
            conn.execute(
                "INSERT INTO patients (full_name, full_name_norm, dob, created_at, updated_at)
                 VALUES ('Bé An', 'be an', '2023-05-10', '2026-12-29T08:00:00', '2026-12-29T08:00:00')",
                [],
            )
            .unwrap();
            let pid = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO visits (patient_id, visit_date, visit_type, created_at, updated_at)
                 VALUES (?1, '2026-12-29', 'new', '2026-12-29T08:00:00', '2026-12-29T08:00:00')",
                [pid],
            )
            .unwrap();
            let vid = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO visit_medications (visit_id, sort_order, drug_name, drug_name_norm, dosage)
                 VALUES (?1, 0, 'Augmentin', 'augmentin', 'Sáng 1/2, chiều 1/2')",
                [vid],
            )
            .unwrap();
        }

        let conn = open_and_migrate(&db_path, false, &backups_dir).unwrap();
        let user_version: i32 = conn
            .query_row("PRAGMA user_version;", [], |r| r.get(0))
            .unwrap();
        assert_eq!(user_version, CURRENT_SCHEMA_VERSION);

        let form: String = conn
            .query_row("SELECT form FROM visit_medications LIMIT 1", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(form, "TP");

        let phones_table_exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='patient_phones'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(phones_table_exists, 1);

        let patient_uid: String = conn
            .query_row("SELECT uid FROM patients LIMIT 1", [], |r| r.get(0))
            .unwrap();
        let visit_uid: String = conn
            .query_row("SELECT uid FROM visits LIMIT 1", [], |r| r.get(0))
            .unwrap();
        assert_eq!(patient_uid, "legacy-p-1-2026-12-29T08:00:00");
        assert_eq!(visit_uid, "legacy-v-1-2026-12-29T08:00:00");

        let pre_backups: Vec<_> = fs::read_dir(&backups_dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.starts_with("clinic_data_pre_v1_") && n.ends_with(".db"))
            .collect();
        assert_eq!(pre_backups.len(), 1);
    }
}
