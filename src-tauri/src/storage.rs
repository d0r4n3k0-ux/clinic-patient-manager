use chrono::{Local, NaiveDate};
use rusqlite::{backup::Backup, Connection};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const CONFIG_FILE_NAME: &str = "config.json";
pub const LOCK_FILE_NAME: &str = "clinic_data.db.lock";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub data_dir: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LockInfo {
    pub computer_name: String,
    pub pid: u32,
    pub opened_at: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LockCheck {
    Free,
    Locked(LockInfo),
}

fn write_file_atomic(target_path: &Path, content: &[u8]) -> Result<(), String> {
    let parent = target_path
        .parent()
        .ok_or_else(|| format!("Đường dẫn không hợp lệ: {}", target_path.display()))?;
    fs::create_dir_all(parent).map_err(|e| format!("Không thể tạo thư mục: {e}"))?;

    let file_name = target_path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| format!("Tên file không hợp lệ: {}", target_path.display()))?;
    let tmp_path = parent.join(format!(".{file_name}.{}.tmp", std::process::id()));

    let write_res = (|| -> std::io::Result<()> {
        let mut file = File::create(&tmp_path)?;
        file.write_all(content)?;
        file.sync_all()?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Không thể ghi file {}: {err}", target_path.display()));
    }

    if let Err(err) = fs::rename(&tmp_path, target_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "Không thể hoàn tất ghi file {}: {err}",
            target_path.display()
        ));
    }
    Ok(())
}

pub fn load_config(config_dir: &Path) -> Result<AppConfig, String> {
    let path = config_dir.join(CONFIG_FILE_NAME);
    let raw = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(AppConfig::default()),
        Err(err) => return Err(format!("Không thể đọc file cấu hình: {err}")),
    };
    serde_json::from_str(&raw).map_err(|e| format!("File cấu hình không hợp lệ: {e}"))
}

pub fn save_config(config_dir: &Path, cfg: &AppConfig) -> Result<(), String> {
    let json = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("Không thể chuyển cấu hình sang JSON: {e}"))?;
    write_file_atomic(&config_dir.join(CONFIG_FILE_NAME), json.as_bytes())
}

pub fn check_lock(data_dir: &Path) -> Result<LockCheck, String> {
    let lock_path = data_dir.join(LOCK_FILE_NAME);
    let raw = match fs::read_to_string(&lock_path) {
        Ok(text) => text,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(LockCheck::Free),
        Err(_) => return Ok(LockCheck::Locked(corrupt_lock_info())),
    };

    match serde_json::from_str::<LockInfo>(&raw) {
        Ok(info) => Ok(LockCheck::Locked(info)),
        Err(_) => Ok(LockCheck::Locked(corrupt_lock_info())),
    }
}

fn corrupt_lock_info() -> LockInfo {
    LockInfo {
        computer_name: "Không rõ (file khóa lỗi)".to_string(),
        pid: 0,
        opened_at: String::new(),
    }
}

pub fn acquire_lock(
    data_dir: &Path,
    computer_name: &str,
    pid: u32,
    now_iso: &str,
) -> Result<LockInfo, String> {
    let info = LockInfo {
        computer_name: computer_name.to_string(),
        pid,
        opened_at: now_iso.to_string(),
    };
    let json = serde_json::to_string_pretty(&info)
        .map_err(|e| format!("Không thể tạo nội dung file khóa: {e}"))?;
    write_file_atomic(&data_dir.join(LOCK_FILE_NAME), json.as_bytes())?;
    Ok(info)
}

pub fn release_lock(data_dir: &Path, owned_lock: Option<&LockInfo>) -> Result<(), String> {
    let Some(mine) = owned_lock else {
        return Ok(());
    };

    let lock_path = data_dir.join(LOCK_FILE_NAME);
    let raw = match fs::read_to_string(&lock_path) {
        Ok(text) => text,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(()),
        // Non-UTF-8 lock content cannot be matched against `mine`, so leave it intact.
        Err(err) if err.kind() == ErrorKind::InvalidData => return Ok(()),
        Err(err) => return Err(format!("Không thể đọc file khóa khi đóng ứng dụng: {err}")),
    };

    // Only remove the lock file if it still matches this session (guards against force-acquire races).
    let Ok(current) = serde_json::from_str::<LockInfo>(&raw) else {
        return Ok(());
    };
    if &current != mine {
        return Ok(());
    }

    match fs::remove_file(&lock_path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(()),
        Err(err) => Err(format!("Không thể xóa file khóa: {err}")),
    }
}

pub fn detect_conflict_files(data_dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(data_dir) else {
        return Vec::new();
    };

    let mut conflicts = Vec::new();
    for entry in entries.flatten() {
        let is_file = entry.file_type().map(|t| t.is_file()).unwrap_or(false);
        if !is_file {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let lower = name.to_ascii_lowercase();
        if lower != "clinic_data.db"
            && lower.ends_with(".db")
            && (lower.starts_with("clinic_data-")
                || lower.starts_with("clinic_data_")
                || lower.starts_with("clinic_data "))
        {
            conflicts.push(name);
        }
    }
    conflicts.sort();
    conflicts
}

fn is_daily_backup_filename(name: &str) -> bool {
    let Some(date_part) = name
        .strip_prefix("clinic_data_")
        .and_then(|s| s.strip_suffix(".db"))
    else {
        return false;
    };
    crate::domain::parse_iso_date(date_part).is_ok()
}

fn prune_daily_backups(backups_dir: &Path, max_keep: usize) -> Result<(), String> {
    let entries = fs::read_dir(backups_dir)
        .map_err(|e| format!("Không thể đọc thư mục sao lưu: {e}"))?;

    let mut files: Vec<String> = Vec::new();
    for entry in entries.flatten() {
        let is_file = entry.file_type().map(|t| t.is_file()).unwrap_or(false);
        if !is_file {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_daily_backup_filename(&name) {
            files.push(name);
        }
    }

    files.sort();
    let remove_count = files.len().saturating_sub(max_keep);
    for old_name in files.into_iter().take(remove_count) {
        fs::remove_file(backups_dir.join(old_name))
            .map_err(|e| format!("Không thể xóa bản sao lưu cũ: {e}"))?;
    }
    Ok(())
}

pub fn ensure_daily_backup(
    conn: &Connection,
    backups_dir: &Path,
    today: NaiveDate,
    max_keep: usize,
) -> Result<Option<PathBuf>, String> {
    fs::create_dir_all(backups_dir)
        .map_err(|e| format!("Không thể tạo thư mục sao lưu: {e}"))?;

    let date_str = today.format("%Y-%m-%d").to_string();
    let target_path = backups_dir.join(format!("clinic_data_{date_str}.db"));
    if target_path.exists() {
        return Ok(None);
    }

    let tmp_path = backups_dir.join(format!(".clinic_data_{date_str}.db.{}.tmp", std::process::id()));
    let _ = fs::remove_file(&tmp_path);

    let backup_res = (|| -> Result<(), String> {
        let mut dst_conn = Connection::open(&tmp_path)
            .map_err(|e| format!("Không thể tạo file sao lưu tạm: {e}"))?;
        {
            let backup = Backup::new(conn, &mut dst_conn)
                .map_err(|e| format!("Không thể khởi tạo sao lưu SQLite: {e}"))?;
            backup
                .run_to_completion(100, Duration::from_millis(10), None)
                .map_err(|e| format!("Sao lưu SQLite thất bại: {e}"))?;
        }
        // Keep the backup single-file (DELETE mode) even if the source is in-memory.
        dst_conn
            .execute_batch("PRAGMA journal_mode = DELETE; PRAGMA synchronous = FULL;")
            .map_err(|e| format!("Không thể đặt chế độ file đơn cho bản sao lưu: {e}"))?;
        drop(dst_conn);
        Ok(())
    })();

    if let Err(err) = backup_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    if let Err(err) = fs::rename(&tmp_path, &target_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Không thể hoàn tất bản sao lưu hàng ngày: {err}"));
    }

    prune_daily_backups(backups_dir, max_keep)?;
    Ok(Some(target_path))
}

pub fn create_pre_migration_backup(
    db_path: &Path,
    backups_dir: &Path,
    from_version: i32,
) -> Result<PathBuf, String> {
    fs::create_dir_all(backups_dir)
        .map_err(|e| format!("Không thể tạo thư mục sao lưu trước migration: {e}"))?;
    let timestamp = Local::now().format("%Y%m%d_%H%M%S");
    let backup_path = backups_dir.join(format!("clinic_data_pre_v{from_version}_{timestamp}.db"));
    fs::copy(db_path, &backup_path)
        .map_err(|e| format!("Không thể sao lưu DB trước migration: {e}"))?;
    Ok(backup_path)
}

pub fn create_pre_merge_backup(conn: &Connection, backups_dir: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(backups_dir)
        .map_err(|e| format!("Không thể tạo thư mục sao lưu trước khi gộp: {e}"))?;
    let timestamp = Local::now().format("%Y%m%d_%H%M%S");
    let target_path = backups_dir.join(format!("clinic_data_pre_merge_{timestamp}.db"));
    let tmp_path = backups_dir.join(format!(
        ".clinic_data_pre_merge_{timestamp}.{}.tmp",
        std::process::id()
    ));
    let _ = fs::remove_file(&tmp_path);

    let backup_res = (|| -> Result<(), String> {
        let mut dst_conn = Connection::open(&tmp_path)
            .map_err(|e| format!("Không thể tạo file sao lưu tạm trước khi gộp: {e}"))?;
        {
            let backup = Backup::new(conn, &mut dst_conn)
                .map_err(|e| format!("Không thể khởi tạo sao lưu trước khi gộp: {e}"))?;
            backup
                .run_to_completion(100, Duration::from_millis(10), None)
                .map_err(|e| format!("Sao lưu trước khi gộp thất bại: {e}"))?;
        }
        dst_conn
            .execute_batch("PRAGMA journal_mode = DELETE; PRAGMA synchronous = FULL;")
            .map_err(|e| format!("Không thể đặt chế độ file đơn cho bản sao lưu gộp: {e}"))?;
        drop(dst_conn);
        Ok(())
    })();

    if let Err(err) = backup_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    if let Err(err) = fs::rename(&tmp_path, &target_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Không thể hoàn tất sao lưu trước khi gộp: {err}"));
    }
    Ok(target_path)
}

pub fn archive_conflict_file(
    data_dir: &Path,
    backups_dir: &Path,
    conflict_filename: &str,
) -> Result<PathBuf, String> {
    fs::create_dir_all(backups_dir)
        .map_err(|e| format!("Không thể tạo thư mục backups để lưu file xung đột: {e}"))?;
    let src_path = data_dir.join(conflict_filename);
    let timestamp = Local::now().format("%Y%m%d_%H%M%S");
    let dst_path = backups_dir.join(format!("merged_{timestamp}_{conflict_filename}"));
    match fs::rename(&src_path, &dst_path) {
        Ok(()) => Ok(dst_path),
        Err(_) => {
            fs::copy(&src_path, &dst_path)
                .map_err(|e| format!("Không thể sao lưu file xung đột sang backups: {e}"))?;
            fs::remove_file(&src_path)
                .map_err(|e| format!("Đã sao lưu nhưng không thể dời file xung đột: {e}"))?;
            Ok(dst_path)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn lock_acquire_conflict_and_read_only_preserves_other_lock() {
        let dir = TempDir::new().unwrap();
        let data_dir = dir.path();

        assert_eq!(check_lock(data_dir).unwrap(), LockCheck::Free);

        let lock = acquire_lock(data_dir, "PC-PHONGKHAM", 1234, "2026-12-29T08:00:00").unwrap();
        assert_eq!(
            lock,
            LockInfo {
                computer_name: "PC-PHONGKHAM".to_string(),
                pid: 1234,
                opened_at: "2026-12-29T08:00:00".to_string(),
            }
        );

        let lock_json: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(data_dir.join(LOCK_FILE_NAME)).unwrap())
                .unwrap();
        assert_eq!(lock_json["computerName"], "PC-PHONGKHAM");
        assert_eq!(lock_json["pid"], 1234);
        assert_eq!(lock_json["openedAt"], "2026-12-29T08:00:00");

        assert_eq!(check_lock(data_dir).unwrap(), LockCheck::Locked(lock.clone()));

        // Read-only session (owned_lock == None) must never delete another PC's lock.
        release_lock(data_dir, None).unwrap();
        let preserved = fs::read_to_string(data_dir.join(LOCK_FILE_NAME)).unwrap();
        assert!(preserved.contains("PC-PHONGKHAM"));

        // Releasing with a mismatched lock (e.g. after force-acquire) must not delete the active lock.
        let other_lock = LockInfo {
            computer_name: "PC-PHONGKHAM".to_string(),
            pid: 9999,
            opened_at: "2026-12-29T08:00:00".to_string(),
        };
        release_lock(data_dir, Some(&other_lock)).unwrap();
        assert_eq!(check_lock(data_dir).unwrap(), LockCheck::Locked(lock.clone()));

        release_lock(data_dir, Some(&lock)).unwrap();
        assert!(!data_dir.join(LOCK_FILE_NAME).exists());
        assert_eq!(check_lock(data_dir).unwrap(), LockCheck::Free);
    }

    #[test]
    fn corrupt_lock_file_is_treated_as_locked_and_preserved() {
        let dir = TempDir::new().unwrap();
        let data_dir = dir.path();
        fs::write(data_dir.join(LOCK_FILE_NAME), "{not valid json").unwrap();

        match check_lock(data_dir).unwrap() {
            LockCheck::Locked(info) => {
                assert_eq!(info.computer_name, "Không rõ (file khóa lỗi)");
            }
            LockCheck::Free => panic!("corrupt lock file must not be treated as free"),
        }

        let fake_lock = LockInfo {
            computer_name: "PC-OTHER".to_string(),
            pid: 42,
            opened_at: "2026-12-29T09:00:00".to_string(),
        };
        release_lock(data_dir, Some(&fake_lock)).unwrap();
        assert!(data_dir.join(LOCK_FILE_NAME).exists());
    }

    #[test]
    fn detects_onedrive_conflict_files_only() {
        let dir = TempDir::new().unwrap();
        let data_dir = dir.path();

        for name in [
            "clinic_data.db",
            "clinic_data-DESKTOP-ABC.db",
            "clinic_data_conflict.db",
            "notes.txt",
        ] {
            fs::write(data_dir.join(name), b"x").unwrap();
        }

        assert_eq!(
            detect_conflict_files(data_dir),
            vec![
                "clinic_data-DESKTOP-ABC.db".to_string(),
                "clinic_data_conflict.db".to_string(),
            ]
        );
    }

    #[test]
    fn daily_backup_creates_once_per_day_and_prunes_to_14() {
        let dir = TempDir::new().unwrap();
        let backups_dir = dir.path().join("backups");
        fs::create_dir_all(&backups_dir).unwrap();

        for day in 1..=16u32 {
            fs::write(
                backups_dir.join(format!("clinic_data_2026-12-{day:02}.db")),
                b"old",
            )
            .unwrap();
        }

        let conn = crate::db::open_in_memory_for_test();
        conn.execute(
            "INSERT INTO patients (full_name, full_name_norm, dob, created_at, updated_at)
             VALUES ('Bé An', 'be an', '2024-01-01', '2026-12-29T08:00:00', '2026-12-29T08:00:00')",
            [],
        )
        .unwrap();

        let today = NaiveDate::from_ymd_opt(2026, 12, 29).unwrap();
        let created = ensure_daily_backup(&conn, &backups_dir, today, 14)
            .unwrap()
            .expect("should create daily backup");
        assert_eq!(created, backups_dir.join("clinic_data_2026-12-29.db"));

        // Verify the backup is a valid SQLite database with expected data and single-file journal mode.
        let backup_conn = Connection::open(&created).unwrap();
        let name: String = backup_conn
            .query_row("SELECT full_name FROM patients LIMIT 1", [], |row| row.get(0))
            .unwrap();
        assert_eq!(name, "Bé An");
        let mode: String = backup_conn
            .query_row("PRAGMA journal_mode;", [], |row| row.get(0))
            .unwrap();
        assert_eq!(mode.to_lowercase(), "delete");
        drop(backup_conn);

        let mut remaining: Vec<String> = fs::read_dir(&backups_dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        remaining.sort();

        let mut expected: Vec<String> = (4..=16u32)
            .map(|day| format!("clinic_data_2026-12-{day:02}.db"))
            .collect();
        expected.push("clinic_data_2026-12-29.db".to_string());
        assert_eq!(remaining.len(), 14);
        assert_eq!(remaining, expected);

        let second = ensure_daily_backup(&conn, &backups_dir, today, 14).unwrap();
        assert_eq!(second, None);
    }

    #[test]
    fn pre_migration_backup_copies_file_and_is_not_pruned_by_daily_retention() {
        let dir = TempDir::new().unwrap();
        let db_path = dir.path().join("clinic_data.db");
        let backups_dir = dir.path().join("backups");
        fs::write(&db_path, b"sqlite-bytes").unwrap();

        let backup_path = create_pre_migration_backup(&db_path, &backups_dir, 1).unwrap();
        let name = backup_path.file_name().unwrap().to_string_lossy();
        assert!(name.starts_with("clinic_data_pre_v1_"));
        assert!(name.ends_with(".db"));
        assert_eq!(fs::read(&backup_path).unwrap(), b"sqlite-bytes");

        let conn = crate::db::open_in_memory_for_test();
        let today = NaiveDate::from_ymd_opt(2026, 12, 29).unwrap();
        ensure_daily_backup(&conn, &backups_dir, today, 0).unwrap();
        assert!(backup_path.exists());
    }

    #[test]
    fn config_roundtrip() {
        let dir = TempDir::new().unwrap();
        let config_dir = dir.path().join("cfg");

        assert_eq!(load_config(&config_dir).unwrap(), AppConfig { data_dir: None });

        let cfg = AppConfig {
            data_dir: Some("C:\\Users\\Clinic\\OneDrive\\ClinicData".to_string()),
        };
        save_config(&config_dir, &cfg).unwrap();

        let raw: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(config_dir.join(CONFIG_FILE_NAME)).unwrap())
                .unwrap();
        assert_eq!(raw["dataDir"], "C:\\Users\\Clinic\\OneDrive\\ClinicData");
        assert_eq!(load_config(&config_dir).unwrap(), cfg);
    }
}
