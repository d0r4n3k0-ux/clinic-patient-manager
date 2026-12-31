use crate::db::{open_and_migrate, DB_FILE_NAME};
use crate::domain::{calculate_age, parse_iso_date, AgeInfo};
use crate::merge::{self, ConflictMergePreview, ConflictMergeResult};
use crate::repo::{
    self, PatientDetail, PatientFilter, PatientInput, PatientSummary, VisitInput,
};
use crate::storage::{
    acquire_lock, check_lock, detect_conflict_files, ensure_daily_backup, load_config,
    release_lock, save_config, AppConfig, LockCheck, LockInfo,
};
use chrono::{Local, NaiveDate};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use tauri::State;

const SUGGEST_LIMIT: usize = 15;
const DAILY_BACKUP_KEEP: usize = 14;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StorageStatus {
    pub status: String,
    pub data_dir: Option<String>,
    pub read_only: bool,
    pub lock_info: Option<LockInfo>,
    pub conflict_files: Vec<String>,
    pub backup_warning: Option<String>,
    pub error_message: Option<String>,
}

impl StorageStatus {
    fn needs_folder() -> Self {
        Self {
            status: "needs_folder".to_string(),
            data_dir: None,
            read_only: false,
            lock_info: None,
            conflict_files: Vec::new(),
            backup_warning: None,
            error_message: None,
        }
    }

    fn error(
        data_dir: Option<String>,
        lock_info: Option<LockInfo>,
        conflict_files: Vec<String>,
        message: String,
    ) -> Self {
        Self {
            status: "error".to_string(),
            data_dir,
            read_only: false,
            lock_info,
            conflict_files,
            backup_warning: None,
            error_message: Some(message),
        }
    }
}

pub struct SessionService {
    config_dir: PathBuf,
    computer_name: String,
    pid: u32,
    data_dir: Option<PathBuf>,
    conn: Option<Connection>,
    read_only: bool,
    owned_lock: Option<LockInfo>,
    conflict_files: Vec<String>,
    last_status: StorageStatus,
}

impl SessionService {
    pub fn new(config_dir: PathBuf, computer_name: String, pid: u32) -> Self {
        Self {
            config_dir,
            computer_name,
            pid,
            data_dir: None,
            conn: None,
            read_only: false,
            owned_lock: None,
            conflict_files: Vec::new(),
            last_status: StorageStatus::needs_folder(),
        }
    }

    pub fn init_storage(&mut self, today: NaiveDate, now_iso: &str) -> Result<StorageStatus, String> {
        let cfg = match load_config(&self.config_dir) {
            Ok(cfg) => cfg,
            Err(err) => {
                self.close_session();
                let status = StorageStatus::error(None, None, Vec::new(), err);
                self.last_status = status.clone();
                return Ok(status);
            }
        };

        let Some(raw_dir) = cfg.data_dir.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
            self.close_session();
            return Ok(self.last_status.clone());
        };

        if !Path::new(raw_dir).is_dir() {
            self.close_session();
            return Ok(self.last_status.clone());
        }

        self.select_data_dir(raw_dir, "normal", today, now_iso)
    }

    pub fn select_data_dir(
        &mut self,
        dir_path: &str,
        mode: &str,
        today: NaiveDate,
        now_iso: &str,
    ) -> Result<StorageStatus, String> {
        if !matches!(mode, "normal" | "read_only" | "force") {
            return Err(format!("Chế độ mở không hợp lệ: {mode}"));
        }

        let trimmed = dir_path.trim();
        let dir = PathBuf::from(trimmed);
        if trimmed.is_empty() || !dir.is_dir() {
            return Ok(StorageStatus::error(
                Some(dir_path.to_string()),
                None,
                Vec::new(),
                format!("Thư mục dữ liệu không tồn tại: {dir_path}"),
            ));
        }

        let dir_str = trimmed.to_string();
        self.close_session();

        let conflict_files = detect_conflict_files(&dir);
        let db_path = dir.join(DB_FILE_NAME);
        let backups_dir = dir.join("backups");

        let status = match mode {
            "normal" => match check_lock(&dir) {
                Err(err) => self.fail_open(Some(dir_str), None, conflict_files, err),
                Ok(LockCheck::Locked(info)) => {
                    self.conflict_files = conflict_files.clone();
                    let status = StorageStatus {
                        status: "locked".to_string(),
                        data_dir: Some(dir_str),
                        read_only: false,
                        lock_info: Some(info),
                        conflict_files,
                        backup_warning: None,
                        error_message: None,
                    };
                    self.last_status = status.clone();
                    status
                }
                Ok(LockCheck::Free) => {
                    self.open_writable(dir, dir_str, db_path, backups_dir, conflict_files, today, now_iso)
                }
            },
            "read_only" => {
                let current_lock = match check_lock(&dir) {
                    Ok(LockCheck::Locked(info)) => Some(info),
                    Ok(LockCheck::Free) | Err(_) => None,
                };
                match open_and_migrate(&db_path, true, &backups_dir) {
                    Err(err) => self.fail_open(Some(dir_str), current_lock, conflict_files, err),
                    Ok(conn) => {
                        if let Err(err) = save_config(
                            &self.config_dir,
                            &AppConfig {
                                data_dir: Some(dir_str.clone()),
                            },
                        ) {
                            drop(conn);
                            return Ok(self.fail_open(
                                Some(dir_str),
                                current_lock,
                                conflict_files,
                                err,
                            ));
                        }
                        self.data_dir = Some(dir);
                        self.conn = Some(conn);
                        self.read_only = true;
                        self.owned_lock = None;
                        self.conflict_files = conflict_files.clone();
                        let status = StorageStatus {
                            status: "ready".to_string(),
                            data_dir: Some(dir_str),
                            read_only: true,
                            lock_info: current_lock,
                            conflict_files,
                            backup_warning: None,
                            error_message: None,
                        };
                        self.last_status = status.clone();
                        status
                    }
                }
            }
            "force" => {
                self.open_writable(dir, dir_str, db_path, backups_dir, conflict_files, today, now_iso)
            }
            _ => unreachable!("mode validated above"),
        };

        Ok(status)
    }

    #[allow(clippy::too_many_arguments)]
    fn open_writable(
        &mut self,
        dir: PathBuf,
        dir_str: String,
        db_path: PathBuf,
        backups_dir: PathBuf,
        conflict_files: Vec<String>,
        today: NaiveDate,
        now_iso: &str,
    ) -> StorageStatus {
        let conn = match open_and_migrate(&db_path, false, &backups_dir) {
            Ok(conn) => conn,
            Err(err) => return self.fail_open(Some(dir_str), None, conflict_files, err),
        };

        let lock = match acquire_lock(&dir, &self.computer_name, self.pid, now_iso) {
            Ok(lock) => lock,
            Err(err) => {
                drop(conn);
                return self.fail_open(Some(dir_str), None, conflict_files, err);
            }
        };

        let backup_warning = match ensure_daily_backup(&conn, &backups_dir, today, DAILY_BACKUP_KEEP) {
            Ok(_) => None,
            Err(err) => {
                let msg = format!("Sao lưu tự động hàng ngày thất bại: {err}");
                eprintln!("{msg}");
                Some(msg)
            }
        };

        if let Err(err) = save_config(
            &self.config_dir,
            &AppConfig {
                data_dir: Some(dir_str.clone()),
            },
        ) {
            drop(conn);
            let _ = release_lock(&dir, Some(&lock));
            return self.fail_open(Some(dir_str), None, conflict_files, err);
        }

        self.data_dir = Some(dir);
        self.conn = Some(conn);
        self.read_only = false;
        self.owned_lock = Some(lock.clone());
        self.conflict_files = conflict_files.clone();
        let status = StorageStatus {
            status: "ready".to_string(),
            data_dir: Some(dir_str),
            read_only: false,
            lock_info: Some(lock),
            conflict_files,
            backup_warning,
            error_message: None,
        };
        self.last_status = status.clone();
        status
    }

    fn fail_open(
        &mut self,
        data_dir: Option<String>,
        lock_info: Option<LockInfo>,
        conflict_files: Vec<String>,
        message: String,
    ) -> StorageStatus {
        self.conflict_files = conflict_files.clone();
        let status = StorageStatus::error(data_dir, lock_info, conflict_files, message);
        self.last_status = status.clone();
        status
    }

    pub fn get_storage_status(&self) -> StorageStatus {
        self.last_status.clone()
    }

    pub fn close_session(&mut self) {
        // Close SQLite handle before releasing .lock so Windows releases file locks cleanly.
        self.conn = None;
        if let Some(dir) = self.data_dir.take() {
            if let Err(err) = release_lock(&dir, self.owned_lock.as_ref()) {
                eprintln!("Không thể giải phóng file khóa khi đóng phiên: {err}");
            }
        }
        self.owned_lock = None;
        self.read_only = false;
        self.conflict_files.clear();
        self.last_status = StorageStatus::needs_folder();
    }

    fn require_conn(&self) -> Result<&Connection, String> {
        self.conn
            .as_ref()
            .ok_or_else(|| "Chưa mở thư mục dữ liệu.".to_string())
    }

    fn require_writable_conn(&mut self) -> Result<&mut Connection, String> {
        if self.conn.is_none() {
            return Err("Chưa mở thư mục dữ liệu.".to_string());
        }
        if self.read_only {
            return Err("Ứng dụng đang ở chế độ chỉ xem, không thể chỉnh sửa dữ liệu.".to_string());
        }
        Ok(self.conn.as_mut().expect("checked conn is Some"))
    }

    pub fn list_patients(
        &self,
        filter: &PatientFilter,
        today: NaiveDate,
    ) -> Result<Vec<PatientSummary>, String> {
        repo::list_patients(self.require_conn()?, filter, today)
    }

    pub fn get_patient_detail(
        &self,
        patient_id: i64,
        today: NaiveDate,
    ) -> Result<PatientDetail, String> {
        repo::get_patient_detail(self.require_conn()?, patient_id, today)
    }

    pub fn create_patient(
        &mut self,
        input: &PatientInput,
        today: NaiveDate,
        now_iso: &str,
    ) -> Result<i64, String> {
        repo::create_patient(self.require_writable_conn()?, input, today, now_iso)
    }

    pub fn update_patient(
        &mut self,
        patient_id: i64,
        input: &PatientInput,
        today: NaiveDate,
        now_iso: &str,
    ) -> Result<(), String> {
        repo::update_patient(
            self.require_writable_conn()?,
            patient_id,
            input,
            today,
            now_iso,
        )
    }

    pub fn delete_patient(&mut self, patient_id: i64) -> Result<(), String> {
        repo::delete_patient(self.require_writable_conn()?, patient_id)
    }

    pub fn create_visit(&mut self, input: &VisitInput, now_iso: &str) -> Result<i64, String> {
        repo::create_visit(self.require_writable_conn()?, input, now_iso)
    }

    pub fn update_visit(
        &mut self,
        visit_id: i64,
        input: &VisitInput,
        now_iso: &str,
    ) -> Result<(), String> {
        repo::update_visit(self.require_writable_conn()?, visit_id, input, now_iso)
    }

    pub fn delete_visit(&mut self, visit_id: i64) -> Result<(), String> {
        repo::delete_visit(self.require_writable_conn()?, visit_id)
    }

    pub fn suggest_addresses(&self, query: &str) -> Result<Vec<String>, String> {
        repo::suggest_addresses(self.require_conn()?, query, SUGGEST_LIMIT)
    }

    pub fn suggest_drugs(&self, query: &str) -> Result<Vec<String>, String> {
        repo::suggest_drugs(self.require_conn()?, query, SUGGEST_LIMIT)
    }

    pub fn preview_conflict_merge(
        &self,
        conflict_filename: &str,
    ) -> Result<ConflictMergePreview, String> {
        let data_dir = self
            .data_dir
            .as_deref()
            .ok_or_else(|| "Chưa mở thư mục dữ liệu.".to_string())?;
        let conn = self.require_conn()?;
        merge::preview_conflict_merge(conn, data_dir, conflict_filename)
    }

    pub fn apply_conflict_merge(
        &mut self,
        conflict_filename: &str,
    ) -> Result<ConflictMergeResult, String> {
        let data_dir = self
            .data_dir
            .clone()
            .ok_or_else(|| "Chưa mở thư mục dữ liệu.".to_string())?;
        let backups_dir = data_dir.join("backups");
        let conn = self.require_writable_conn()?;
        let result = merge::apply_conflict_merge(conn, &data_dir, &backups_dir, conflict_filename)?;
        self.conflict_files = result.remaining_conflicts.clone();
        self.last_status.conflict_files = result.remaining_conflicts.clone();
        Ok(result)
    }
}

pub struct AppState(pub Mutex<SessionService>);

impl AppState {
    pub fn new(service: SessionService) -> Self {
        Self(Mutex::new(service))
    }
}

fn lock_state<'a>(state: &'a State<'_, AppState>) -> Result<MutexGuard<'a, SessionService>, String> {
    state
        .0
        .lock()
        .map_err(|_| "Lỗi đồng bộ trạng thái phiên làm việc.".to_string())
}

pub fn close_storage_session(state: &AppState) {
    match state.0.lock() {
        Ok(mut service) => service.close_session(),
        Err(poisoned) => poisoned.into_inner().close_session(),
    }
}

pub fn preview_age_with_today(
    dob: &str,
    reference_date: Option<&str>,
    today: NaiveDate,
) -> Result<AgeInfo, String> {
    let dob_date = parse_iso_date(dob)?;
    let ref_date = match reference_date.map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => parse_iso_date(s)?,
        None => today,
    };
    calculate_age(dob_date, ref_date)
}

fn current_today() -> NaiveDate {
    Local::now().date_naive()
}

fn current_now_iso() -> String {
    Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

#[tauri::command]
pub fn init_storage(state: State<'_, AppState>) -> Result<StorageStatus, String> {
    lock_state(&state)?.init_storage(current_today(), &current_now_iso())
}

#[tauri::command]
pub fn select_data_dir(
    state: State<'_, AppState>,
    dir_path: String,
    mode: String,
) -> Result<StorageStatus, String> {
    lock_state(&state)?.select_data_dir(&dir_path, &mode, current_today(), &current_now_iso())
}

#[tauri::command]
pub fn get_storage_status(state: State<'_, AppState>) -> Result<StorageStatus, String> {
    Ok(lock_state(&state)?.get_storage_status())
}

#[tauri::command]
pub fn list_patients(
    state: State<'_, AppState>,
    filter: PatientFilter,
) -> Result<Vec<PatientSummary>, String> {
    lock_state(&state)?.list_patients(&filter, current_today())
}

#[tauri::command]
pub fn get_patient_detail(
    state: State<'_, AppState>,
    patient_id: i64,
) -> Result<PatientDetail, String> {
    lock_state(&state)?.get_patient_detail(patient_id, current_today())
}

#[tauri::command]
pub fn create_patient(
    state: State<'_, AppState>,
    input: PatientInput,
) -> Result<i64, String> {
    lock_state(&state)?.create_patient(&input, current_today(), &current_now_iso())
}

#[tauri::command]
pub fn update_patient(
    state: State<'_, AppState>,
    patient_id: i64,
    input: PatientInput,
) -> Result<(), String> {
    lock_state(&state)?.update_patient(patient_id, &input, current_today(), &current_now_iso())
}

#[tauri::command]
pub fn delete_patient(state: State<'_, AppState>, patient_id: i64) -> Result<(), String> {
    lock_state(&state)?.delete_patient(patient_id)
}

#[tauri::command]
pub fn create_visit(state: State<'_, AppState>, input: VisitInput) -> Result<i64, String> {
    lock_state(&state)?.create_visit(&input, &current_now_iso())
}

#[tauri::command]
pub fn update_visit(
    state: State<'_, AppState>,
    visit_id: i64,
    input: VisitInput,
) -> Result<(), String> {
    lock_state(&state)?.update_visit(visit_id, &input, &current_now_iso())
}

#[tauri::command]
pub fn delete_visit(state: State<'_, AppState>, visit_id: i64) -> Result<(), String> {
    lock_state(&state)?.delete_visit(visit_id)
}

#[tauri::command]
pub fn suggest_addresses(
    state: State<'_, AppState>,
    query: String,
) -> Result<Vec<String>, String> {
    lock_state(&state)?.suggest_addresses(&query)
}

#[tauri::command]
pub fn suggest_drugs(state: State<'_, AppState>, query: String) -> Result<Vec<String>, String> {
    lock_state(&state)?.suggest_drugs(&query)
}

#[tauri::command]
pub fn preview_age(dob: String, reference_date: Option<String>) -> Result<AgeInfo, String> {
    preview_age_with_today(&dob, reference_date.as_deref(), current_today())
}

#[tauri::command]
pub fn preview_conflict_merge(
    state: State<'_, AppState>,
    conflict_filename: String,
) -> Result<ConflictMergePreview, String> {
    lock_state(&state)?.preview_conflict_merge(&conflict_filename)
}

#[tauri::command]
pub fn apply_conflict_merge(
    state: State<'_, AppState>,
    conflict_filename: String,
) -> Result<ConflictMergeResult, String> {
    lock_state(&state)?.apply_conflict_merge(&conflict_filename)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{open_and_migrate, DB_FILE_NAME};
    use crate::storage::{acquire_lock, check_lock, LockCheck, LOCK_FILE_NAME};
    use std::fs;
    use tempfile::TempDir;

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 29).unwrap()
    }

    fn now_iso() -> &'static str {
        "2026-12-29T09:00:00"
    }

    fn sample_patient(name: &str) -> PatientInput {
        PatientInput {
            full_name: name.to_string(),
            dob: "2024-05-10".to_string(),
            address: "Quận 1, TP.HCM".to_string(),
            guardian_name: "Nguyễn Thị Lan".to_string(),
            guardian_relation: "Mẹ".to_string(),
            phones: vec!["0901 234 567".to_string()],
            notes: String::new(),
        }
    }

    fn sample_visit(patient_id: i64) -> VisitInput {
        VisitInput {
            patient_id,
            visit_date: "2026-12-29".to_string(),
            visit_type: "new".to_string(),
            weight_kg: Some(12.5),
            diagnosis: "Viêm họng".to_string(),
            treatment_days: Some(3),
            followup_date: None,
            medications: Vec::new(),
        }
    }

    fn seed_valid_db_with_patient(data_dir: &std::path::Path) -> (i64, i64) {
        let db_path = data_dir.join(DB_FILE_NAME);
        let backups_dir = data_dir.join("backups");
        let mut conn = open_and_migrate(&db_path, false, &backups_dir).unwrap();
        let pid =
            crate::repo::create_patient(&conn, &sample_patient("Bé Minh"), today(), now_iso())
                .unwrap();
        let vid = crate::repo::create_visit(&mut conn, &sample_visit(pid), now_iso()).unwrap();
        (pid, vid)
    }

    #[test]
    fn select_dir_detects_existing_lock_and_enforces_read_only() {
        let cfg_dir = TempDir::new().unwrap();
        let data_dir = TempDir::new().unwrap();
        let (patient_id, visit_id) = seed_valid_db_with_patient(data_dir.path());

        let other_lock = acquire_lock(data_dir.path(), "PC-KHAC", 9999, "2026-12-29T08:00:00")
            .unwrap();
        fs::write(data_dir.path().join("clinic_data-PC-KHAC.db"), b"conflict").unwrap();

        let mut svc = SessionService::new(cfg_dir.path().to_path_buf(), "PC-NAY".to_string(), 1111);
        let dir_str = data_dir.path().to_string_lossy().into_owned();

        let locked = svc
            .select_data_dir(&dir_str, "normal", today(), now_iso())
            .unwrap();
        assert_eq!(locked.status, "locked");
        assert!(!locked.read_only);
        assert_eq!(locked.lock_info.as_ref().unwrap().computer_name, "PC-KHAC");
        assert_eq!(locked.lock_info.as_ref().unwrap().pid, 9999);
        assert_eq!(
            locked.conflict_files,
            vec!["clinic_data-PC-KHAC.db".to_string()]
        );

        let ro = svc
            .select_data_dir(&dir_str, "read_only", today(), now_iso())
            .unwrap();
        assert_eq!(ro.status, "ready");
        assert!(ro.read_only);
        assert_eq!(ro.lock_info.as_ref(), Some(&other_lock));
        assert_eq!(svc.get_storage_status(), ro);

        let patients = svc
            .list_patients(&PatientFilter::default(), today())
            .unwrap();
        assert_eq!(patients.len(), 1);
        assert_eq!(patients[0].full_name, "Bé Minh");

        let detail = svc.get_patient_detail(patient_id, today()).unwrap();
        assert_eq!(detail.visits.len(), 1);

        let err_create_p = svc
            .create_patient(&sample_patient("Blocked"), today(), now_iso())
            .unwrap_err();
        let err_update_p = svc
            .update_patient(patient_id, &sample_patient("Blocked"), today(), now_iso())
            .unwrap_err();
        let err_delete_p = svc.delete_patient(patient_id).unwrap_err();
        let err_create_v = svc
            .create_visit(&sample_visit(patient_id), now_iso())
            .unwrap_err();
        let err_update_v = svc
            .update_visit(visit_id, &sample_visit(patient_id), now_iso())
            .unwrap_err();
        let err_delete_v = svc.delete_visit(visit_id).unwrap_err();

        for (name, err) in [
            ("create_patient", err_create_p),
            ("update_patient", err_update_p),
            ("delete_patient", err_delete_p),
            ("create_visit", err_create_v),
            ("update_visit", err_update_v),
            ("delete_visit", err_delete_v),
        ] {
            assert!(
                err.contains("chỉ xem"),
                "{name} must return read-only error containing 'chỉ xem', got: {err}"
            );
        }

        svc.close_session();
        assert!(data_dir.path().join(LOCK_FILE_NAME).exists());
        assert_eq!(
            check_lock(data_dir.path()).unwrap(),
            LockCheck::Locked(other_lock)
        );
    }

    #[test]
    fn force_open_replaces_lock_creates_backup_and_releases_on_close() {
        let cfg_dir = TempDir::new().unwrap();
        let data_dir = TempDir::new().unwrap();
        seed_valid_db_with_patient(data_dir.path());
        acquire_lock(data_dir.path(), "PC-KHAC", 9999, "2026-12-29T08:00:00").unwrap();

        let mut svc = SessionService::new(cfg_dir.path().to_path_buf(), "PC-NAY".to_string(), 2222);
        let dir_str = data_dir.path().to_string_lossy().into_owned();

        let status = svc
            .select_data_dir(&dir_str, "force", today(), now_iso())
            .unwrap();
        assert_eq!(status.status, "ready");
        assert!(!status.read_only);

        let new_id = svc
            .create_patient(&sample_patient("Bé Hoa"), today(), now_iso())
            .unwrap();
        assert!(new_id > 0);

        let backup_file = data_dir
            .path()
            .join("backups")
            .join("clinic_data_2026-12-29.db");
        assert!(backup_file.exists(), "daily backup must be created");

        match check_lock(data_dir.path()).unwrap() {
            LockCheck::Locked(info) => {
                assert_eq!(info.computer_name, "PC-NAY");
                assert_eq!(info.pid, 2222);
                assert_eq!(info.opened_at, now_iso());
            }
            LockCheck::Free => panic!("expected lock owned by current session"),
        }

        svc.close_session();
        assert_eq!(check_lock(data_dir.path()).unwrap(), LockCheck::Free);
        // Closing again must be safe and idempotent.
        svc.close_session();
    }

    #[test]
    fn switch_data_dir_releases_previous_lock() {
        let cfg_dir = TempDir::new().unwrap();
        let dir_a = TempDir::new().unwrap();
        let dir_b = TempDir::new().unwrap();

        let mut svc = SessionService::new(cfg_dir.path().to_path_buf(), "PC-A".to_string(), 3333);
        let a_str = dir_a.path().to_string_lossy().into_owned();
        let b_str = dir_b.path().to_string_lossy().into_owned();

        let status_a = svc
            .select_data_dir(&a_str, "normal", today(), now_iso())
            .unwrap();
        assert_eq!(status_a.status, "ready");
        assert!(matches!(
            check_lock(dir_a.path()).unwrap(),
            LockCheck::Locked(_)
        ));

        let status_b = svc
            .select_data_dir(&b_str, "normal", today(), now_iso())
            .unwrap();
        assert_eq!(status_b.status, "ready");
        assert_eq!(check_lock(dir_a.path()).unwrap(), LockCheck::Free);
        match check_lock(dir_b.path()).unwrap() {
            LockCheck::Locked(info) => {
                assert_eq!(info.computer_name, "PC-A");
                assert_eq!(info.pid, 3333);
            }
            LockCheck::Free => panic!("dir B should have new lock"),
        }

        svc.close_session();
        assert_eq!(check_lock(dir_b.path()).unwrap(), LockCheck::Free);

        let mut restarted =
            SessionService::new(cfg_dir.path().to_path_buf(), "PC-A".to_string(), 4444);
        let reopened = restarted.init_storage(today(), now_iso()).unwrap();
        assert_eq!(reopened.status, "ready");
        assert_eq!(reopened.data_dir.as_deref(), Some(b_str.as_str()));
        assert!(matches!(
            check_lock(dir_b.path()).unwrap(),
            LockCheck::Locked(info) if info.pid == 4444
        ));
        restarted.close_session();
    }

    #[test]
    fn open_corrupt_or_future_db_returns_error_without_creating_lock() {
        let cfg_dir = TempDir::new().unwrap();
        let corrupt_dir = TempDir::new().unwrap();
        fs::write(corrupt_dir.path().join(DB_FILE_NAME), b"not sqlite bytes").unwrap();

        let future_dir = TempDir::new().unwrap();
        {
            let conn = Connection::open(future_dir.path().join(DB_FILE_NAME)).unwrap();
            conn.execute_batch("PRAGMA user_version = 99;").unwrap();
        }

        let mut svc = SessionService::new(cfg_dir.path().to_path_buf(), "PC-ERR".to_string(), 5555);

        let corrupt_status = svc
            .select_data_dir(
                &corrupt_dir.path().to_string_lossy(),
                "normal",
                today(),
                now_iso(),
            )
            .unwrap();
        assert_eq!(corrupt_status.status, "error");
        assert!(corrupt_status.error_message.is_some());
        assert!(!corrupt_dir.path().join(LOCK_FILE_NAME).exists());

        let future_status = svc
            .select_data_dir(
                &future_dir.path().to_string_lossy(),
                "normal",
                today(),
                now_iso(),
            )
            .unwrap();
        assert_eq!(future_status.status, "error");
        assert!(future_status.error_message.is_some());
        assert!(!future_dir.path().join(LOCK_FILE_NAME).exists());
    }

    #[test]
    fn init_needs_folder_and_invalid_mode_errors_and_preview_age() {
        let cfg_dir = TempDir::new().unwrap();
        let mut svc = SessionService::new(cfg_dir.path().to_path_buf(), "PC-X".to_string(), 6666);

        let status = svc.init_storage(today(), now_iso()).unwrap();
        assert_eq!(status.status, "needs_folder");
        assert!(status.data_dir.is_none());

        assert!(svc
            .select_data_dir(&cfg_dir.path().to_string_lossy(), "invalid", today(), now_iso())
            .is_err());

        let age = preview_age_with_today("2026-11-29", None, today()).unwrap();
        assert_eq!(age.display, "1 tháng");
        assert_eq!(age.total_months, 1);

        let age_ref = preview_age_with_today("2026-11-29", Some("2026-12-10"), today()).unwrap();
        assert_eq!(age_ref.display, "11 ngày tuổi");
    }

    #[test]
    fn daily_backup_failure_populates_backup_warning_and_serializes_camel_case() {
        let cfg_dir = TempDir::new().unwrap();
        let data_dir = TempDir::new().unwrap();
        // Place a regular file where the backups directory should be created so daily backup fails.
        fs::write(data_dir.path().join("backups"), b"not-a-directory").unwrap();

        let mut svc = SessionService::new(cfg_dir.path().to_path_buf(), "PC-BK".to_string(), 7777);
        let dir_str = data_dir.path().to_string_lossy().into_owned();

        let status = svc
            .select_data_dir(&dir_str, "normal", today(), now_iso())
            .unwrap();
        assert_eq!(status.status, "ready");
        assert!(!status.read_only);
        let warning = status
            .backup_warning
            .as_deref()
            .expect("backup_warning must be populated when daily backup fails");
        assert!(warning.contains("Sao lưu tự động hàng ngày thất bại"));
        assert!(warning.contains("Không thể tạo thư mục sao lưu"));

        let json = serde_json::to_value(&status).unwrap();
        assert_eq!(json["backupWarning"], warning);

        svc.close_session();
        assert!(svc.get_storage_status().backup_warning.is_none());

        fs::remove_file(data_dir.path().join("backups")).unwrap();
        let healthy = svc
            .select_data_dir(&dir_str, "normal", today(), now_iso())
            .unwrap();
        assert_eq!(healthy.status, "ready");
        assert!(healthy.backup_warning.is_none());
        svc.close_session();
    }
}
