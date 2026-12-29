# Kế hoạch Triển khai Ứng dụng Quản lý Bệnh nhân Phòng khám

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Xây dựng ứng dụng desktop thuần Windows (Tauri v2 + React/TypeScript + SQLite đơn file) giúp phòng khám quản lý hồ sơ bệnh nhân, lịch sử các đợt khám (kèm cân nặng, chẩn đoán, phác đồ thuốc, ngày tái khám), tìm kiếm/lọc tiếng Việt không dấu và đồng bộ an toàn qua OneDrive giữa nhiều PC dùng lần lượt.

**Architecture:** Backend viết bằng Rust nhúng sẵn SQLite (`rusqlite` bật feature `bundled`) xử lý toàn bộ nghiệp vụ cốt lõi (tính tuổi, chuẩn hóa tiếng Việt không dấu, migration DB, tìm kiếm/lọc, cơ chế khóa `.lock`, phát hiện xung đột OneDrive và sao lưu hàng ngày). Frontend React + TypeScript + CSS thuần giao tiếp qua Tauri commands (`invoke`), giữ bố cục 2 cột gọn nhẹ, tối ưu thao tác bàn phím và tuyệt đối tách biệt lớp dữ liệu khỏi lớp hiển thị.

**Tech Stack:** Tauri v2 (`tauri`, `tauri-plugin-dialog`), Rust `1.100+` (`rusqlite` bundled, `chrono`, `serde`, `serde_json`, `unicode-normalization`, `tempfile`), Node `v26+`, Vite, React 19, TypeScript (strict), Vitest, CSS thuần.

**Spec:** `d:\project\clinic-patient-manager\docs\superpowers\specs\2026-12-29-clinic-patient-manager-design.md`

## Global Constraints

- Thư mục gốc dự án: `d:\project\clinic-patient-manager`.
- Nền tảng đích: Windows 10/11 (`x86_64-pc-windows-msvc`, dùng sẵn Edge WebView2), đóng gói file chạy không cần cài runtime hay DB server ngoài.
- Trên máy hiện tại PowerShell chặn `.ps1`: mọi lệnh npm/npx trong shell PHẢI chạy qua `npm.cmd` và `npx.cmd`.
- Không đăng nhập/mật khẩu, không in đơn thuốc, không xuất PDF/Excel ở bản v1.
- CSDL SQLite bắt buộc chạy ở `PRAGMA journal_mode = DELETE;`, `PRAGMA synchronous = FULL;`, `PRAGMA foreign_keys = ON;`, tên file `clinic_data.db` nằm trong thư mục OneDrive do người dùng chọn (đường dẫn lưu cục bộ per-PC ở `app_config_dir/config.json`).
- Quan hệ người giám hộ cố định đúng 8 giá trị: `Ba`, `Mẹ`, `Anh`, `Chị`, `Ông`, `Bà`, `Cô`, `Chưa xác định` (mặc định `Chưa xác định`).
- Quy tắc tính tuổi: `< 1 tháng` hiện `<N> ngày tuổi`; `1..39 tháng` hiện `<M> tháng`; `>= 40 tháng` đổi sang tuổi (`R = M % 12`: `0..3` → `Y tuổi`, `4..8` → `Y.5 tuổi`, `9..11` → `(Y+1) tuổi`).
- An toàn lâm sàng: ô gợi ý thuốc CHỈ điền tên thuốc, tuyệt đối không tự điền liều lượng từ bệnh nhân/đơn trước.
- Cân nặng (`weight_kg`): không bắt buộc, chấp nhận `.` và `,`, hợp lệ trong khoảng `(0, 300]`.
- Lọc "Quá hạn tái khám": xét duy nhất `followup_date` của đợt khám mới nhất và giới hạn trong 30 ngày quá hạn gần nhất (`today - 30d <= followup_date < today`).

## Review Focus

1. **Ngày sinh năm nhuận / cuối tháng / tương lai:** `dob = 29/02/2020` hay `dob = 31/01/2026` xem vào `28/02/2026` không được panic và phải ra `28 ngày tuổi` (chưa đủ 1 tháng); `dob > ref_date` trả lỗi rõ ràng thay vì tuổi âm *(kiểm chứng ở Task 2)*.
2. **Tiếng Việt tổ hợp NFD vs dựng sẵn NFC và chữ `đ/Đ`:** Dữ liệu gõ từ bộ gõ Windows (UniKey/EVKey) dạng NFD (`Nguyễn`) hay có `Đà Nẵng` phải chuẩn hóa trùng khớp với tìm kiếm không dấu (`nguyen`, `da nang`) *(kiểm chứng ở Task 2)*.
3. **Chặn ghi thực sự ở chế độ "Mở chỉ xem" & bảo toàn khóa của máy khác:** Mọi lệnh tạo/sửa/xóa ở backend phải từ chối khi `read_only == true`, và đóng app ở chế độ chỉ xem tuyệt đối KHÔNG xóa file `clinic_data.db.lock` của máy khác *(kiểm chứng ở Task 3 và Task 5)*.
4. **Lọc "Quá hạn tái khám" không báo giả khi bệnh nhân đã quay lại khám hoặc quá 30 ngày:** Bệnh nhân có đợt 1 quá hạn nhưng đã có đợt 2 mới hơn (không hẹn hoặc hẹn tương lai) không được hiện ở danh sách quá hạn; đợt quá hạn 31 ngày phải tự biến mất khỏi bộ lọc *(kiểm chứng ở Task 4)*.
5. **Thập phân dấu phẩy `,` và bảo toàn ngày tái khám chỉnh tay trên form khám:** Nhập `14,5` kg lưu thành `14.5`, chặn `0`/`-1`/`301`; khi sửa đợt khám cũ chỉ đổi chẩn đoán hoặc thuốc phải giữ nguyên `followup_date` bác sĩ từng chỉnh tay, chỉ tự tính lại khi người dùng đổi `visit_date` hoặc `treatment_days` *(kiểm chứng ở Task 2 và Task 6)*.

---

## Cấu trúc Thư mục & Trách nhiệm File

```text
d:\project\clinic-patient-manager\
├── package.json                       # Scripts dev/build/test, deps React/Vite/Tauri API/Vitest
├── tsconfig.json                      # TypeScript strict
├── vite.config.ts                     # Cấu hình Vite + Vitest (cổng 1420 cho Tauri)
├── index.html                         # Entry HTML tiếng Việt (lang="vi")
├── src/
│   ├── main.tsx                       # Mount React App
│   ├── App.tsx                        # Trạng thái tổng thể, điều phối StorageGate + bố cục 2 cột
│   ├── styles.css                     # Giao diện sạch, rõ ràng, tương phản cao (CSS thuần)
│   ├── types.ts                       # Kiểu DTO khớp 1-1 với Rust serde
│   ├── api.ts                         # Wrapper typed gọi Tauri invoke + chọn thư mục
│   ├── utils/
│   │   ├── date.ts                    # Parse/format dd/mm/yyyy, cộng ngày, thứ tiếng Việt, tính tái khám form
│   │   └── date.test.ts               # Unit tests Vitest cho date.ts
│   └── components/
│       ├── AutocompleteInput.tsx      # Combobox gợi ý bàn phím cho Địa chỉ & Tên thuốc
│       ├── DateInput.tsx              # Ô nhập dd/mm/yyyy nhanh + lịch chọn ngày
│       ├── StorageGate.tsx            # Chọn thư mục OneDrive lần đầu, cảnh báo khóa/lỗi DB
│       ├── TopBar.tsx                 # Thanh tiêu đề, nút đổi thư mục, cảnh báo xung đột OneDrive
│       ├── PatientSidebar.tsx         # Tìm kiếm, bộ lọc và danh sách bệnh nhân bên trái
│       ├── PatientHeader.tsx          # Thẻ hồ sơ bệnh nhân + form thêm/sửa mục 1–5
│       ├── VisitList.tsx              # Lịch sử các đợt khám (mới nhất trên cùng)
│       └── VisitForm.tsx              # Form thêm/sửa đợt khám (cân nặng, chẩn đoán, dòng thuốc, tái khám)
└── src-tauri/
    ├── Cargo.toml                     # Crates Rust (tauri, rusqlite bundled, chrono, serde, unicode-normalization)
    ├── build.rs                       # tauri_build::build()
    ├── tauri.conf.json                # Cấu hình cửa sổ & đóng gói Windows
    ├── capabilities/default.json      # Quyền core:default + dialog:allow-open
    ├── icons/                         # Icon ứng dụng tối thiểu cho Tauri build
    └── src/
        ├── main.rs                    # Entry point Windows desktop
        ├── lib.rs                     # Khởi tạo Tauri App, đăng ký commands & hook giải phóng lock khi đóng
        ├── domain.rs                  # Logic thuần: tính tuổi, chuẩn hóa TV, cân nặng, ngày tái khám, quan hệ
        ├── storage.rs                 # Config cục bộ, file .lock, quét xung đột OneDrive, sao lưu 14 bản
        ├── db.rs                      # Mở SQLite (DELETE/FULL/FK), kiểm tra user_version, quick_check, migration
        ├── repo.rs                    # CRUD bệnh nhân/đợt khám, tìm kiếm, lọc và truy vấn gợi ý địa chỉ/thuốc
        └── commands.rs                # Tauri commands mỏng bọc AppState + cưỡng chế chế độ read_only
```

---

### Task 1: Khởi tạo Git Repo & Khung Dự án Tauri v2 + Vite/React/TS

**Files:**
- Create: `d:\project\clinic-patient-manager\.gitignore`
- Create: `d:\project\clinic-patient-manager\package.json`
- Create: `d:\project\clinic-patient-manager\tsconfig.json`
- Create: `d:\project\clinic-patient-manager\vite.config.ts`
- Create: `d:\project\clinic-patient-manager\index.html`
- Create: `d:\project\clinic-patient-manager\src\main.tsx`
- Create: `d:\project\clinic-patient-manager\src\App.tsx`
- Create: `d:\project\clinic-patient-manager\src-tauri\Cargo.toml`
- Create: `d:\project\clinic-patient-manager\src-tauri\build.rs`
- Create: `d:\project\clinic-patient-manager\src-tauri\tauri.conf.json`
- Create: `d:\project\clinic-patient-manager\src-tauri\capabilities\default.json`
- Create: `d:\project\clinic-patient-manager\src-tauri\icons\icon.ico` (và `32x32.png`, `128x128.png`)
- Create: `d:\project\clinic-patient-manager\src-tauri\src\main.rs`
- Create: `d:\project\clinic-patient-manager\src-tauri\src\lib.rs`

**Interfaces:**
- Consumes: Không (khởi tạo mới).
- Produces: Bộ khung build/test hoạt động đầy đủ: `cargo test`, `npm.cmd test`, `npm.cmd run build`, thư viện crate `clinic_patient_manager_lib` với `pub fn run()`.

- [ ] **Step 1: Khởi tạo git repo và commit tài liệu spec + plan**

Chạy trong `d:\project\clinic-patient-manager`:
```powershell
git init
```
Tạo `.gitignore` bỏ qua `node_modules/`, `dist/`, `src-tauri/target/`, `*.db`, `*.lock`.

- [ ] **Step 2: Tạo cấu hình Frontend (`package.json`, `tsconfig.json`, `vite.config.ts`, `index.html`, `src/main.tsx`, `src/App.tsx`)**

- `package.json`: dependencies gồm `react`, `react-dom`, `@tauri-apps/api` (`^2`), `@tauri-apps/plugin-dialog` (`^2`); devDependencies gồm `@tauri-apps/cli` (`^2`), `@vitejs/plugin-react`, `typescript`, `@types/react`, `@types/react-dom`, `vite`, `vitest`. Scripts: `"dev": "vite"`, `"build": "tsc --noEmit && vite build"`, `"test": "vitest run"`, `"tauri": "tauri"`.
- `vite.config.ts`: server `port: 1420`, `strictPort: true`; `test: { environment: "node" }`.
- `src/App.tsx`: placeholder tối giản render tiêu đề `"Quản lý Bệnh nhân Phòng khám"`.

- [ ] **Step 3: Tạo cấu hình Backend Tauri v2 (`src-tauri/Cargo.toml`, `build.rs`, `tauri.conf.json`, `capabilities/default.json`, icons, `main.rs`, `lib.rs`)**

- `Cargo.toml`: `name = "clinic-patient-manager"`, `[lib] name = "clinic_patient_manager_lib"`, deps: `tauri = { version = "2", features = [] }`, `tauri-plugin-dialog = "2"`, `rusqlite = { version = "0.32", features = ["bundled"] }`, `chrono = { version = "0.4", features = ["serde"] }`, `serde = { version = "1", features = ["derive"] }`, `serde_json = "1"`, `unicode-normalization = "0.1"`; `[dev-dependencies] tempfile = "3"`.
- `tauri.conf.json`: `productName: "QuanLyBenhNhan"`, `identifier: "vn.clinic.patientmanager"`, cửa sổ chính `title: "Quản lý Bệnh nhân Phòng khám"`, `width: 1200`, `height: 760`, `minWidth: 960`, `minHeight: 600`, `frontendDist: "../dist"`, `devUrl: "http://localhost:1420"`, `bundle.targets: ["nsis"]`.
- `capabilities/default.json`: permissions `["core:default", "dialog:allow-open"]`.
- Tạo icon hợp lệ tối thiểu trong `src-tauri/icons/` (32x32, 128x128 PNG + `icon.ico` để `tauri_build` và Windows bundle không lỗi).

- [ ] **Step 4: Cài đặt npm packages và xác minh cả Frontend & Backend biên dịch sạch**

Run:
```powershell
cd d:\project\clinic-patient-manager; npm.cmd install; npm.cmd run build; cargo check --manifest-path src-tauri/Cargo.toml
```
Expected: `npm.cmd run build` xuất `dist/` không lỗi TypeScript; `cargo check` kết thúc với exit code 0.

- [ ] **Step 5: Commit**

```powershell
git add .gitignore docs package.json package-lock.json tsconfig.json vite.config.ts index.html src src-tauri
git commit -m "chore: scaffold Tauri v2 + React/TS project with spec and plan"
```

---

### Task 2: Logic Nghiệp vụ Thuần (`src-tauri/src/domain.rs`)

**Files:**
- Create: `d:\project\clinic-patient-manager\src-tauri\src\domain.rs`
- Modify: `d:\project\clinic-patient-manager\src-tauri\src\lib.rs` (khai báo `pub mod domain;`)
- Test: module `#[cfg(test)] mod tests` trong `src-tauri/src/domain.rs`

**Interfaces:**
- Consumes: `chrono::NaiveDate`, `serde::{Serialize, Deserialize}`, `unicode_normalization::UnicodeNormalization`.
- Produces:
  - `pub const GUARDIAN_RELATIONS: [&str; 8] = ["Ba", "Mẹ", "Anh", "Chị", "Ông", "Bà", "Cô", "Chưa xác định"];`
  - `pub struct AgeInfo { pub display: String, pub total_months: i32, pub total_days: i64 }`
  - `pub fn calculate_age(dob: NaiveDate, reference: NaiveDate) -> Result<AgeInfo, String>`
  - `pub fn normalize_vietnamese(input: &str) -> String`
  - `pub fn parse_weight_kg(raw: Option<&str>) -> Result<Option<f64>, String>`
  - `pub fn validate_weight_kg(weight: Option<f64>) -> Result<Option<f64>, String>`
  - `pub fn validate_guardian_relation(relation: &str) -> Result<&'static str, String>`
  - `pub fn compute_followup_date(visit_date: NaiveDate, treatment_days: Option<i32>) -> Result<Option<NaiveDate>, String>`
  - `pub fn parse_iso_date(s: &str) -> Result<NaiveDate, String>`

- [ ] **Step 1: Viết bộ test thất bại bao phủ toàn bộ quy tắc spec và Review Focus #1, #2, #5**

Trong `src-tauri/src/domain.rs`, viết các unit test với giá trị chính xác từ spec:
```rust
#[test]
fn age_boundaries_and_rounding() {
    let d = |y, m, day| NaiveDate::from_ymd_opt(y, m, day).unwrap();
    // Dưới 1 tháng (kể cả sơ sinh 0 ngày và tháng ngắn 31/01 -> 28/02)
    assert_eq!(calculate_age(d(2026, 12, 29), d(2026, 12, 29)).unwrap().display, "0 ngày tuổi");
    assert_eq!(calculate_age(d(2026, 12, 17), d(2026, 12, 29)).unwrap().display, "12 ngày tuổi");
    assert_eq!(calculate_age(d(2026, 1, 31), d(2026, 2, 28)).unwrap().display, "28 ngày tuổi");
    // 1..39 tháng
    assert_eq!(calculate_age(d(2026, 11, 29), d(2026, 12, 29)).unwrap().display, "1 tháng");
    assert_eq!(calculate_age(d(2023, 9, 29), d(2026, 12, 29)).unwrap().display, "39 tháng");
    // >= 40 tháng và mọi mốc dư R = 0..11
    assert_eq!(calculate_age(d(2023, 8, 29), d(2026, 12, 29)).unwrap().display, "3.5 tuổi"); // 40m (R=4)
    assert_eq!(calculate_age(d(2023, 4, 29), d(2026, 12, 29)).unwrap().display, "3.5 tuổi"); // 44m (R=8)
    assert_eq!(calculate_age(d(2023, 3, 29), d(2026, 12, 29)).unwrap().display, "4 tuổi");   // 45m (R=9)
    assert_eq!(calculate_age(d(2022, 12, 29), d(2026, 12, 29)).unwrap().display, "4 tuổi");  // 48m (R=0)
    assert_eq!(calculate_age(d(2022, 9, 29), d(2026, 12, 29)).unwrap().display, "4 tuổi");   // 51m (R=3)
    assert_eq!(calculate_age(d(2022, 8, 29), d(2026, 12, 29)).unwrap().display, "4.5 tuổi"); // 52m (R=4)
    assert_eq!(calculate_age(d(2022, 4, 29), d(2026, 12, 29)).unwrap().display, "4.5 tuổi"); // 56m (R=8)
    assert_eq!(calculate_age(d(2022, 3, 29), d(2026, 12, 29)).unwrap().display, "5 tuổi");   // 57m (R=9)
    // Năm nhuận 29/02 & ngày sinh tương lai
    assert_eq!(calculate_age(d(2020, 2, 29), d(2025, 2, 28)).unwrap().display, "5 tuổi");    // 59m (R=11)
    assert!(calculate_age(d(2027, 1, 1), d(2026, 12, 29)).is_err());
}

#[test]
fn vietnamese_normalization_nfc_nfd_and_d_stroke() {
    assert_eq!(normalize_vietnamese("Nguyễn Minh Anh"), "nguyen minh anh");
    assert_eq!(normalize_vietnamese("Nguye\u{0302}\u{0303}n Minh Anh"), "nguyen minh anh"); // NFD
    assert_eq!(normalize_vietnamese("  Đà   Nẵng - đồi  "), "da nang - doi");
}

#[test]
fn weight_and_followup_validation() {
    assert_eq!(parse_weight_kg(None).unwrap(), None);
    assert_eq!(parse_weight_kg(Some("  ")).unwrap(), None);
    assert_eq!(parse_weight_kg(Some("14,5")).unwrap(), Some(14.5));
    assert_eq!(parse_weight_kg(Some("3.2")).unwrap(), Some(3.2));
    assert!(parse_weight_kg(Some("0")).is_err());
    assert!(parse_weight_kg(Some("-2.5")).is_err());
    assert!(parse_weight_kg(Some("300.1")).is_err());
    assert!(parse_weight_kg(Some("abc")).is_err());

    let d = |y, m, day| NaiveDate::from_ymd_opt(y, m, day).unwrap();
    assert_eq!(compute_followup_date(d(2026, 12, 29), Some(5)).unwrap(), Some(d(2027, 1, 3)));
    assert_eq!(compute_followup_date(d(2026, 12, 29), None).unwrap(), None);
    assert!(compute_followup_date(d(2026, 12, 29), Some(0)).is_err());
    assert!(compute_followup_date(d(2026, 12, 29), Some(-3)).is_err());
    assert_eq!(validate_guardian_relation("Mẹ").unwrap(), "Mẹ");
    assert!(validate_guardian_relation("Chú").is_err());
}
```

- [ ] **Step 2: Chạy test xác nhận thất bại**

Run: `cargo test --manifest-path src-tauri/Cargo.toml domain::tests`
Expected: FAIL (hàm chưa được định nghĩa hoặc `todo!()`).

- [ ] **Step 3: Cài đặt `src-tauri/src/domain.rs`**

- `calculate_age`: kiểm tra `dob > reference` → lỗi; tính `total_days = (reference - dob).num_days()`, `total_months = (ref.year - dob.year) * 12 + (ref.month - dob.month) - (if ref.day < dob.day { 1 } else { 0 })`; áp dụng đúng nhánh `< 1`, `1..40`, `>= 40` với `R = total_months % 12`.
- `normalize_vietnamese`: chuyển `đ`/`Đ` → `d`, tách `nfd()`, lọc bỏ mọi combining mark (`\u{0300}..=\u{036F}` hoặc `char::is_ascii` / `unicode_normalization::char::is_combining_mark`), `.to_lowercase()`, gom nhiều khoảng trắng thành 1 dấu cách và `.trim()`.
- `parse_weight_kg` / `validate_weight_kg`: trim, rỗng → `Ok(None)`, thay `,` bằng `.`, parse `f64`, kiểm tra `is_finite() && w > 0.0 && w <= 300.0`.
- `compute_followup_date`: `None` → `Ok(None)`, `days <= 0` hoặc `days > 3650` → lỗi, ngược lại `visit_date + Duration::days(days as i64)`.
- `validate_guardian_relation`: đối chiếu chính xác trong `GUARDIAN_RELATIONS`.

- [ ] **Step 4: Chạy test xác nhận xanh hoàn toàn**

Run: `cargo test --manifest-path src-tauri/Cargo.toml domain::tests`
Expected: PASS (3/3 test passed, 0 failed).

- [ ] **Step 5: Commit**

```powershell
git add src-tauri/src/domain.rs src-tauri/src/lib.rs
git commit -m "feat: add core domain logic for age, Vietnamese normalization, weight and followup"
```

---

### Task 3: SQLite Migration & Lớp An toàn OneDrive (`db.rs`, `storage.rs`)

**Files:**
- Create: `d:\project\clinic-patient-manager\src-tauri\src\db.rs`
- Create: `d:\project\clinic-patient-manager\src-tauri\src\storage.rs`
- Modify: `d:\project\clinic-patient-manager\src-tauri\src\lib.rs` (khai báo `pub mod db; pub mod storage;`)
- Test: `#[cfg(test)] mod tests` trong `db.rs` và `storage.rs` (dùng `tempfile::TempDir`)

**Interfaces:**
- Consumes: `rusqlite`, `chrono`, `serde`.
- Produces (`db.rs`):
  - `pub const CURRENT_SCHEMA_VERSION: i32 = 1;`
  - `pub const DB_FILE_NAME: &str = "clinic_data.db";`
  - `pub fn open_and_migrate(db_path: &Path, read_only: bool, backups_dir: &Path) -> Result<Connection, String>`
  - `pub fn open_in_memory_for_test() -> Connection`
- Produces (`storage.rs`):
  - `pub struct AppConfig { pub data_dir: Option<String> }`
  - `pub struct LockInfo { pub computer_name: String, pub pid: u32, pub opened_at: String }`
  - `pub enum LockCheck { Free, Locked(LockInfo) }`
  - `pub fn load_config(config_dir: &Path) -> Result<AppConfig, String>`
  - `pub fn save_config(config_dir: &Path, cfg: &AppConfig) -> Result<(), String>`
  - `pub fn check_lock(data_dir: &Path) -> Result<LockCheck, String>`
  - `pub fn acquire_lock(data_dir: &Path, computer_name: &str, pid: u32, now_iso: &str) -> Result<LockInfo, String>`
  - `pub fn release_lock(data_dir: &Path, owned_lock: Option<&LockInfo>) -> Result<(), String>`
  - `pub fn detect_conflict_files(data_dir: &Path) -> Vec<String>`
  - `pub fn ensure_daily_backup(conn: &Connection, backups_dir: &Path, today: NaiveDate, max_keep: usize) -> Result<Option<PathBuf>, String>`
  - `pub fn create_pre_migration_backup(db_path: &Path, backups_dir: &Path, from_version: i32) -> Result<PathBuf, String>`

- [ ] **Step 1: Viết các test thất bại cho `db.rs` và `storage.rs` (gồm Review Focus #3)**

Trong `db.rs::tests`:
- `pragmas_and_schema_v1_applied`: mở DB mới trên `TempDir` → xác nhận `PRAGMA journal_mode` trả `"delete"`, `PRAGMA synchronous` trả `2` (`FULL`), `PRAGMA foreign_keys` trả `1`, `PRAGMA user_version` trả `1`, tồn tại 3 bảng `patients`, `visits`, `visit_medications`, cột `visits.weight_kg` có ràng buộc `CHECK (weight_kg IS NULL OR (weight_kg > 0 AND weight_kg <= 300))`, và KHÔNG có file `-wal`/`-shm` trên đĩa.
- `refuses_future_schema_version`: tạo DB đặt `PRAGMA user_version = 99` → gọi `open_and_migrate` trả `Err` chứa thông báo yêu cầu cập nhật app (áp dụng cho cả `read_only = true` và `false`).
- `detects_corrupt_db_file`: ghi byte rác vào `clinic_data.db` → `open_and_migrate` trả `Err` rõ ràng.

Trong `storage.rs::tests`:
- `lock_acquire_conflict_and_read_only_preserves_other_lock`:
  - `acquire_lock(dir, "PC-PHONGKHAM", 1234, "2026-12-29T08:00:00")` → `check_lock` trả `LockCheck::Locked` đúng `computer_name` & `pid`.
  - Gọi `release_lock(dir, None)` (mô phỏng phiên mở chỉ xem không sở hữu khóa) → file `.lock` PHẢI VẪN CÒN NGUYÊN với `"PC-PHONGKHAM"`.
  - Gọi `release_lock(dir, Some(&lock))` → file `.lock` bị xóa sạch.
- `detects_onedrive_conflict_files_only`: tạo `clinic_data.db`, `clinic_data-DESKTOP-ABC.db`, `clinic_data_conflict.db`, `notes.txt` → `detect_conflict_files` trả đúng 2 file xung đột, bỏ qua `clinic_data.db` và `notes.txt`.
- `daily_backup_creates_once_per_day_and_prunes_to_14`: tạo sẵn 16 file `clinic_data_2026-12-01.db`..`16.db`, gọi `ensure_daily_backup` cho `2026-12-29` → tạo file ngày 29 và giữ đúng 14 file mới nhất; gọi lần 2 cùng ngày trả `Ok(None)`.
- `config_roundtrip`: `save_config` rồi `load_config` giữ nguyên `data_dir`.

- [ ] **Step 2: Chạy test xác nhận thất bại**

Run: `cargo test --manifest-path src-tauri/Cargo.toml db::tests` và `cargo test --manifest-path src-tauri/Cargo.toml storage::tests`
Expected: FAIL.

- [ ] **Step 3: Cài đặt `src-tauri/src/storage.rs` và `src-tauri/src/db.rs`**

- `storage.rs`: đọc/ghi JSON cho `config.json` và `clinic_data.db.lock` (khi `release_lock` chỉ xóa khi `owned_lock.is_some()` và PID/opened_at khớp hoặc đúng phiên sở hữu); `ensure_daily_backup` dùng `rusqlite::backup::Backup::new(conn, &mut dst_conn)` rồi dọn thư mục giữ đúng `max_keep` file theo tên `clinic_data_YYYY-MM-DD.db` giảm dần.
- `db.rs`:
  - Kiểm tra `PRAGMA quick_check` (phải trả `"ok"`).
  - Đọc `PRAGMA user_version`: nếu `> CURRENT_SCHEMA_VERSION` trả `Err("Cơ sở dữ liệu thuộc phiên bản mới hơn. Vui lòng cập nhật file ứng dụng mới nhất.")`.
  - Nếu `read_only`: mở cờ `SQLITE_OPEN_READ_ONLY`, chỉ cho mở nếu `user_version == CURRENT_SCHEMA_VERSION`.
  - Nếu chế độ ghi: thiết lập `PRAGMA journal_mode = DELETE; PRAGMA synchronous = FULL; PRAGMA foreign_keys = ON;`. Khi `user_version < CURRENT_SCHEMA_VERSION`, nếu file cũ đã có bảng (`user_version > 0`) thì gọi `create_pre_migration_backup` trước khi chạy transaction migration v0→v1 và đặt `PRAGMA user_version = 1`.
  - Schema v1 gồm đúng 3 bảng `patients`, `visits` (có `weight_kg REAL CHECK (...)`), `visit_medications` và các chỉ mục: `idx_patients_name_norm`, `idx_patients_guardian_norm`, `idx_patients_address_norm`, `idx_visits_patient_date`, `idx_visits_followup`, `idx_meds_visit_order`, `idx_meds_name_norm`.

- [ ] **Step 4: Chạy test xác nhận xanh hoàn toàn**

Run: `cargo test --manifest-path src-tauri/Cargo.toml`
Expected: PASS toàn bộ `domain::tests`, `db::tests`, `storage::tests`.

- [ ] **Step 5: Commit**

```powershell
git add src-tauri/src/db.rs src-tauri/src/storage.rs src-tauri/src/lib.rs
git commit -m "feat: add SQLite single-file schema/migration and OneDrive safety layer"
```

---

### Task 4: Tầng Dữ liệu CRUD, Tìm kiếm, Lọc & Gợi ý (`src-tauri/src/repo.rs`)

**Files:**
- Create: `d:\project\clinic-patient-manager\src-tauri\src\repo.rs`
- Modify: `d:\project\clinic-patient-manager\src-tauri\src\lib.rs` (khai báo `pub mod repo;`)
- Test: `#[cfg(test)] mod tests` trong `src-tauri/src/repo.rs` (dùng `db::open_in_memory_for_test()`)

**Interfaces:**
- Consumes: `domain::{calculate_age, normalize_vietnamese, validate_guardian_relation, validate_weight_kg, compute_followup_date, parse_iso_date}`, `db::open_in_memory_for_test`.
- Produces (tất cả struct `#[derive(Debug, Clone, Serialize, Deserialize)]` với `#[serde(rename_all = "camelCase")]`):
  - `PatientInput { full_name: String, dob: String, address: String, guardian_name: String, guardian_relation: String, notes: String }`
  - `MedicationItem { drug_name: String, dosage: String }`
  - `VisitInput { patient_id: i64, visit_date: String, visit_type: String, weight_kg: Option<f64>, diagnosis: String, treatment_days: Option<i32>, followup_date: Option<String>, medications: Vec<MedicationItem> }`
  - `PatientFilter { search: Option<String>, followup_filter: Option<String>, visit_date_filter: Option<String>, specific_visit_date: Option<String>, has_notes_only: bool }`
    *(giá trị `followup_filter`: `"all" | "today" | "next_7_days" | "overdue_30d"`; `visit_date_filter`: `"all" | "today" | "last_7_days" | "this_month" | "specific"`)*
  - `PatientSummary { id, full_name, dob, age_display, address, guardian_name, guardian_relation, has_notes, latest_visit_date, latest_followup_date, latest_weight_kg }`
  - `VisitDetail { id, patient_id, visit_date, visit_type, age_at_visit, weight_kg, diagnosis, treatment_days, followup_date, medications: Vec<MedicationItem> }`
  - `PatientDetail { id, full_name, dob, age_display, address, guardian_name, guardian_relation, notes, latest_weight_kg, latest_weight_date, visits: Vec<VisitDetail> }`
  - Các hàm:
    - `create_patient(conn, input, today, now_iso) -> Result<i64, String>`
    - `update_patient(conn, id, input, today, now_iso) -> Result<(), String>`
    - `delete_patient(conn, id) -> Result<(), String>`
    - `get_patient_detail(conn, id, today) -> Result<PatientDetail, String>`
    - `list_patients(conn, filter, today) -> Result<Vec<PatientSummary>, String>`
    - `create_visit(conn, input, now_iso) -> Result<i64, String>`
    - `update_visit(conn, visit_id, input, now_iso) -> Result<(), String>`
    - `delete_visit(conn, visit_id) -> Result<(), String>`
    - `suggest_addresses(conn, query, limit) -> Result<Vec<String>, String>`
    - `suggest_drugs(conn, query, limit) -> Result<Vec<String>, String>`

- [ ] **Step 1: Viết các test thất bại bao phủ CRUD, cascade delete, gợi ý và Review Focus #4**

Viết 5 test trong `repo.rs::tests`:
- `patient_and_visit_crud_with_weight_and_cascade`: tạo bệnh nhân `Nguyễn Minh Anh` (`dob: 2023-08-15`), tạo 2 đợt khám (`2026-12-20` weight `14.2`, `2026-12-29` weight `None` rồi cập nhật `14.5`) với 2 dòng thuốc mỗi đợt → `get_patient_detail` trả `visits` mới nhất trước, `age_at_visit` đúng theo ngày khám, `latest_weight_kg == Some(14.5)` & `latest_weight_date == Some("2026-12-29")`; `update_visit` thay thế sạch danh sách thuốc cũ; `delete_patient` xóa cascade toàn bộ `visits` và `visit_medications` (count = 0).
- `search_accent_insensitive_across_name_guardian_address`: tìm `"nguyen minh"`, `"tran thi"`, `"binh thanh"` đều khớp bệnh nhân có dấu tương ứng.
- `followup_filter_uses_latest_visit_and_30_day_cap` *(Review Focus #4)*: với `today = 2026-12-29`:
  - Bệnh nhân A: đợt 1 `followup_date = 2026-12-20` (quá hạn), đợt 2 `visit_date = 2026-12-28`, `followup_date = None` → KHÔNG xuất hiện trong `"overdue_30d"`.
  - Bệnh nhân B: đợt duy nhất `followup_date = 2026-12-25` (quá hạn 4 ngày) → CÓ trong `"overdue_30d"`.
  - Bệnh nhân C: đợt duy nhất `followup_date = 2026-11-28` (quá hạn 31 ngày) → KHÔNG có trong `"overdue_30d"`.
  - Bệnh nhân D: `followup_date = 2026-12-29` → CÓ trong `"today"` và `"next_7_days"`.
  - Bệnh nhân E: `followup_date = 2027-01-05` (+7 ngày) → CÓ trong `"next_7_days"`, KHÔNG có trong `"today"`.
- `visit_date_and_notes_filters`: xác nhận lọc `"today"`, `"last_7_days"`, `"this_month"`, `"specific"`, và `has_notes_only: true`.
- `suggestions_sorted_by_frequency_and_typos_disappear`: thêm 2 bệnh nhân cùng địa chỉ A, 1 bệnh nhân địa chỉ B → `suggest_addresses` xếp A trước B, tìm không dấu hoạt động; sửa địa chỉ B thành C → B biến mất khỏi gợi ý. Tương tự kiểm tra `suggest_drugs` (không trả về liều lượng).

- [ ] **Step 2: Chạy test xác nhận thất bại**

Run: `cargo test --manifest-path src-tauri/Cargo.toml repo::tests`
Expected: FAIL.

- [ ] **Step 3: Cài đặt `src-tauri/src/repo.rs`**

- Validate đầu vào tại ranh giới (`full_name` không rỗng, `dob` hợp lệ không lớn hơn ngày hiện tại, `guardian_relation` thuộc 8 giá trị, `visit_type` thuộc `"new" | "followup"`, `weight_kg` qua `validate_weight_kg`, `visit_date >= patient.dob`, `treatment_days` nếu có thì `> 0`, bỏ qua các dòng thuốc có `drug_name.trim().is_empty()`).
- Dùng transaction SQLite cho `create_visit` và `update_visit` (xóa và chèn lại `visit_medications` theo `sort_order`).
- Truy vấn `list_patients`: dùng CTE lấy đợt khám mới nhất theo `(visit_date DESC, id DESC)` cho từng bệnh nhân (và cân nặng mới nhất khác NULL) để lọc `followup_filter` chính xác tuyệt đối, kết hợp `EXISTS` trên bảng `visits` cho `visit_date_filter`.
- `suggest_addresses` và `suggest_drugs`: `GROUP BY` giá trị gốc (trim), lọc theo `*_norm LIKE '%' || norm_q || '%'`, sắp theo `COUNT(*) DESC, MAX(...) DESC`, `LIMIT`.

- [ ] **Step 4: Chạy test xác nhận xanh hoàn toàn**

Run: `cargo test --manifest-path src-tauri/Cargo.toml`
Expected: PASS toàn bộ test Rust.

- [ ] **Step 5: Commit**

```powershell
git add src-tauri/src/repo.rs src-tauri/src/lib.rs
git commit -m "feat: implement SQLite repository for patients, visits, filters and autocomplete"
```

---

### Task 5: Tauri Command Bridge & Vòng đời Phiên làm việc (`commands.rs`, `lib.rs`)

**Files:**
- Create: `d:\project\clinic-patient-manager\src-tauri\src\commands.rs`
- Modify: `d:\project\clinic-patient-manager\src-tauri\src\lib.rs`
- Test: `#[cfg(test)] mod tests` trong `src-tauri/src/commands.rs`

**Interfaces:**
- Consumes: `domain`, `storage`, `db`, `repo`.
- Produces:
  - `pub struct AppState(pub Mutex<SessionState>)` quản lý `config_dir`, `data_dir`, `conn`, `read_only`, `owned_lock`, `conflict_files`.
  - `StorageStatus` (camelCase): `{ status: "needs_folder" | "locked" | "ready" | "error", data_dir: Option<String>, read_only: bool, lock_info: Option<LockInfo>, conflict_files: Vec<String>, error_message: Option<String> }`.
  - Các Tauri commands đăng ký trong `tauri::generate_handler!`:
    - `init_storage() -> Result<StorageStatus, String>`
    - `select_data_dir(dir_path: String, mode: String) -> Result<StorageStatus, String>` (`mode`: `"normal" | "read_only" | "force"`)
    - `get_storage_status() -> Result<StorageStatus, String>`
    - `list_patients(filter: PatientFilter) -> Result<Vec<PatientSummary>, String>`
    - `get_patient_detail(patient_id: i64) -> Result<PatientDetail, String>`
    - `create_patient(input: PatientInput) -> Result<i64, String>`
    - `update_patient(patient_id: i64, input: PatientInput) -> Result<(), String>`
    - `delete_patient(patient_id: i64) -> Result<(), String>`
    - `create_visit(input: VisitInput) -> Result<i64, String>`
    - `update_visit(visit_id: i64, input: VisitInput) -> Result<(), String>`
    - `delete_visit(visit_id: i64) -> Result<(), String>`
    - `suggest_addresses(query: String) -> Result<Vec<String>, String>`
    - `suggest_drugs(query: String) -> Result<Vec<String>, String>`
    - `preview_age(dob: String, reference_date: Option<String>) -> Result<AgeInfo, String>`
    - `close_storage_session(state: &AppState)` (gọi khi đóng cửa sổ / thoát app để nhả lock đúng phiên).

- [ ] **Step 1: Viết các test thất bại cho `SessionState` (đặc biệt Review Focus #3)**

Trong `commands.rs::tests`, test trực tiếp lõi `SessionState` (không cần khởi chạy cửa sổ GUI):
- `select_dir_detects_existing_lock_and_enforces_read_only`:
  - Tạo khóa giả của `"PC-KHAC"` trong thư mục dữ liệu đã có DB.
  - Gọi mở với `mode = "normal"` → trả `status == "locked"` kèm `lock_info.computer_name == "PC-KHAC"`, không ghi đè khóa.
  - Gọi mở với `mode = "read_only"` → trả `status == "ready"`, `read_only == true`; mọi lời gọi mutating (`create_patient`, `update_patient`, `delete_patient`, `create_visit`, `update_visit`, `delete_visit`) đều trả `Err` chứa `"chỉ xem"`.
  - Gọi `close_session()` → file `.lock` của `"PC-KHAC"` VẪN CÒN NGUYÊN.
- `force_open_replaces_lock_and_releases_on_close`: mở với `mode = "force"` → `read_only == false`, `create_patient` thành công, `close_session()` xóa file `.lock`.
- `switch_data_dir_releases_previous_lock`: mở thư mục A (ghi), sau đó đổi sang thư mục B → file `.lock` ở A được giải phóng và B có `.lock` mới.

- [ ] **Step 2: Chạy test xác nhận thất bại**

Run: `cargo test --manifest-path src-tauri/Cargo.toml commands::tests`
Expected: FAIL.

- [ ] **Step 3: Cài đặt `src-tauri/src/commands.rs` và đấu nối `src-tauri/src/lib.rs`**

- Trong `commands.rs`: tách logic quản lý phiên vào `SessionService` (pure Rust, nhận `config_dir` và `today` để test được), còn các `#[tauri::command]` chỉ khóa `Mutex` và ủy quyền xuống `SessionService`.
- Khi mở thành công ở chế độ ghi (`read_only == false`), tự chạy `storage::ensure_daily_backup(&conn, &data_dir.join("backups"), today, 14)` (lỗi backup không chặn mở dữ liệu mà trả cảnh báo/log rõ ràng).
- Trong `lib.rs`: đăng ký `tauri_plugin_dialog::init()`, quản lý `AppState`, gắn `.on_window_event` (khi `WindowEvent::Destroyed`) và `RunEvent::Exit` gọi `close_storage_session` để chắc chắn nhả `.lock` khi người dùng tắt app.

- [ ] **Step 4: Chạy toàn bộ test Rust & kiểm tra biên dịch**

Run: `cargo test --manifest-path src-tauri/Cargo.toml`
Expected: PASS toàn bộ test Rust, 0 warning nghiêm trọng.

- [ ] **Step 5: Commit**

```powershell
git add src-tauri/src/commands.rs src-tauri/src/lib.rs
git commit -m "feat: wire Tauri commands, session locking and read-only enforcement"
```

---

### Task 6: Tiện ích Ngày/Cân nặng Frontend, API Client & Component Nhập liệu Tái sử dụng

**Files:**
- Create: `d:\project\clinic-patient-manager\src\types.ts`
- Create: `d:\project\clinic-patient-manager\src\api.ts`
- Create: `d:\project\clinic-patient-manager\src\utils\date.ts`
- Create: `d:\project\clinic-patient-manager\src\utils\date.test.ts`
- Create: `d:\project\clinic-patient-manager\src\components\DateInput.tsx`
- Create: `d:\project\clinic-patient-manager\src\components\AutocompleteInput.tsx`

**Interfaces:**
- Consumes: Tauri commands từ Task 5 (`@tauri-apps/api/core`, `@tauri-apps/plugin-dialog`).
- Produces:
  - `src/types.ts`: `GUARDIAN_RELATIONS`, `GuardianRelation`, `StorageStatus`, `LockInfo`, `PatientInput`, `PatientSummary`, `PatientDetail`, `MedicationItem`, `VisitInput`, `VisitDetail`, `PatientFilter`, `AgeInfo`.
  - `src/api.ts`: object `api` với đủ các hàm async typed tương ứng 1-1 mọi command Task 5 + `pickDirectory()`.
  - `src/utils/date.ts`:
    - `parseDdMmYyyy(input: string): string | null`
    - `formatIsoToDdMmYyyy(iso: string): string`
    - `formatIsoWithWeekdayVi(iso: string): string`
    - `addDaysIso(iso: string, days: number): string | null`
    - `parseWeightInput(raw: string): { valid: boolean; value: number | null; error?: string }`
    - `resolveFollowupOnFieldChange(prev: { visitDate: string; treatmentDays: string; followupDate: string }, changed: "visitDate" | "treatmentDays" | "followupDate", nextValue: string): { visitDate: string; treatmentDays: string; followupDate: string }`
    - `todayIso(): string`
  - `DateInput`: props `{ valueIso: string; onChangeIso: (iso: string) => void; maxIso?: string; label?: string; required?: boolean; disabled?: boolean; error?: string }`.
  - `AutocompleteInput`: props `{ value: string; onChange: (v: string) => void; fetchSuggestions: (q: string) => Promise<string[]>; placeholder?: string; disabled?: boolean; ariaLabel?: string }`.

- [ ] **Step 1: Viết các test thất bại Vitest trong `src/utils/date.test.ts` (gồm Review Focus #5)**

```ts
import { describe, expect, it } from "vitest";
import {
  addDaysIso,
  formatIsoToDdMmYyyy,
  formatIsoWithWeekdayVi,
  parseDdMmYyyy,
  parseWeightInput,
  resolveFollowupOnFieldChange,
} from "./date";

describe("date and visit form helpers", () => {
  it("parses dd/mm/yyyy and compact ddmmyyyy and rejects invalid dates", () => {
    expect(parseDdMmYyyy("15/08/2023")).toBe("2023-08-15");
    expect(parseDdMmYyyy("15082023")).toBe("2023-08-15");
    expect(parseDdMmYyyy("29/02/2024")).toBe("2024-02-29");
    expect(parseDdMmYyyy("29/02/2023")).toBeNull();
    expect(parseDdMmYyyy("31/02/2024")).toBeNull();
    expect(parseDdMmYyyy("99/99/2024")).toBeNull();
  });

  it("formats Vietnamese weekday and adds days across year boundary", () => {
    expect(formatIsoToDdMmYyyy("2027-01-03")).toBe("03/01/2027");
    expect(addDaysIso("2026-12-29", 5)).toBe("2027-01-03");
    expect(formatIsoWithWeekdayVi("2027-01-03")).toBe("Chủ Nhật, 03/01/2027");
  });

  it("parses Vietnamese comma decimal weight and rejects out-of-range values", () => {
    expect(parseWeightInput("")).toEqual({ valid: true, value: null });
    expect(parseWeightInput("14,5")).toEqual({ valid: true, value: 14.5 });
    expect(parseWeightInput("3.2")).toEqual({ valid: true, value: 3.2 });
    expect(parseWeightInput("0").valid).toBe(false);
    expect(parseWeightInput("-1").valid).toBe(false);
    expect(parseWeightInput("301").valid).toBe(false);
  });

  it("recalculates followup on date/days change while allowing manual override", () => {
    const base = { visitDate: "2026-12-29", treatmentDays: "5", followupDate: "2027-01-04" }; // chỉnh tay tránh CN
    const manual = resolveFollowupOnFieldChange(base, "followupDate", "2027-01-05");
    expect(manual.followupDate).toBe("2027-01-05");
    const changedDays = resolveFollowupOnFieldChange(manual, "treatmentDays", "10");
    expect(changedDays.followupDate).toBe("2027-01-08"); // 29/12 + 10 = 08/01
    const changedDate = resolveFollowupOnFieldChange(changedDays, "visitDate", "2026-12-30");
    expect(changedDate.followupDate).toBe("2027-01-09");
  });
});
```

- [ ] **Step 2: Chạy test Vitest xác nhận thất bại**

Run: `npm.cmd test`
Expected: FAIL (chưa có `src/utils/date.ts`).

- [ ] **Step 3: Cài đặt `src/types.ts`, `src/api.ts`, `src/utils/date.ts`, `DateInput.tsx`, `AutocompleteInput.tsx`**

- `date.ts`: xử lý thuần bằng UTC date parts để tránh lệch múi giờ khi cộng ngày; tên thứ tiếng Việt: `Chủ Nhật`, `Thứ Hai`..`Thứ Bảy`.
- `DateInput.tsx`: ô text nhập `dd/mm/yyyy` hoặc `ddmmyyyy` tự định dạng khi blur + nút biểu tượng lịch ẩn `<input type="date">` đồng bộ 2 chiều.
- `AutocompleteInput.tsx`: debounce nhẹ (~120ms) gọi `fetchSuggestions`, điều hướng mũi tên lên/xuống/Enter/Esc, chuột `onMouseDown` chọn mục mà không mất focus sớm; chỉ gọi `onChange(selected)` cho đúng ô hiện tại.

- [ ] **Step 4: Chạy test và typecheck**

Run: `npm.cmd test; npm.cmd run build`
Expected: Vitest PASS (4/4), TypeScript + Vite build PASS.

- [ ] **Step 5: Commit**

```powershell
git add src/types.ts src/api.ts src/utils/date.ts src/utils/date.test.ts src/components/DateInput.tsx src/components/AutocompleteInput.tsx
git commit -m "feat: add frontend types, API client, date/weight helpers and reusable inputs"
```

---

### Task 7: Giao diện Desktop Hoàn chỉnh & Kiểm chứng Đóng gói Windows

**Files:**
- Create: `d:\project\clinic-patient-manager\src\components\StorageGate.tsx`
- Create: `d:\project\clinic-patient-manager\src\components\TopBar.tsx`
- Create: `d:\project\clinic-patient-manager\src\components\PatientSidebar.tsx`
- Create: `d:\project\clinic-patient-manager\src\components\PatientHeader.tsx`
- Create: `d:\project\clinic-patient-manager\src\components\VisitList.tsx`
- Create: `d:\project\clinic-patient-manager\src\components\VisitForm.tsx`
- Create: `d:\project\clinic-patient-manager\src\styles.css`
- Modify: `d:\project\clinic-patient-manager\src\App.tsx`
- Modify: `d:\project\clinic-patient-manager\src\main.tsx` (import `./styles.css`)

**Interfaces:**
- Consumes: `api`, `types`, `utils/date`, `DateInput`, `AutocompleteInput`.
- Produces: Ứng dụng desktop hoàn chỉnh đúng bố cục Mục 5.2–5.5 của spec và gói cài đặt Windows (`src-tauri/target/release/clinic-patient-manager.exe`).

- [ ] **Step 1: Cài đặt `StorageGate.tsx` và `TopBar.tsx`**

- `StorageGate`:
  - Trạng thái `"needs_folder"`: hướng dẫn ngắn gọn chọn thư mục OneDrive (vd `OneDrive\PhongKhamData`) + nút **Chọn thư mục dữ liệu**.
  - Trạng thái `"locked"`: hiện tên máy & thời điểm từ `lockInfo`, 2 nút **Mở chỉ xem (An toàn)** (`mode: "read_only"`) và **Tiếp tục mở chỉnh sửa** (`mode: "force"`), kèm nút **Chọn thư mục khác**.
  - Trạng thái `"error"`: hiện thông báo lỗi rõ ràng (DB phiên bản mới hơn hoặc hỏng cần khôi phục từ `backups/`) + nút chọn thư mục khác.
- `TopBar`: hiển thị đường dẫn thư mục hiện tại, nút **Đổi thư mục**, nhãn `CHỈ XEM` khi `readOnly`, và thanh cảnh báo màu vàng nổi bật nếu `conflictFiles.length > 0` (liệt kê tên file xung đột OneDrive).

- [ ] **Step 2: Cài đặt `PatientSidebar.tsx` và `PatientHeader.tsx`**

- `PatientSidebar`:
  - Ô tìm kiếm tức thì (debounce 150ms, placeholder `"Tìm tên, người giám hộ, địa chỉ..."`).
  - Lọc tái khám (`Tất cả`, `Tái khám hôm nay`, `Sắp tái khám (7 ngày)`, `Quá hạn tái khám (30 ngày)`), lọc ngày khám (`Tất cả`, `Khám hôm nay`, `7 ngày qua`, `Tháng này`, `Chọn ngày...` kèm `DateInput`), checkbox `Chỉ có lưu ý / bệnh nền`.
  - Nút `+ Thêm bệnh nhân mới` (vô hiệu khi `readOnly`).
  - Danh sách bệnh nhân hiển thị: Họ tên + `ageDisplay`, người giám hộ + quan hệ + địa chỉ tóm tắt, nhãn cảnh báo `[! Bệnh nền]` nếu `hasNotes`, nhãn `[Hẹn tái khám: dd/mm/yyyy]` nếu có.
- `PatientHeader`:
  - Chế độ xem: Họ tên, Ngày sinh `dd/mm/yyyy` + Tuổi tự tính ngay kế bên, Cân nặng gần nhất (nếu có kèm ngày cân), Người giám hộ + quan hệ, Địa chỉ, khung vàng nổi bật cho Lưu ý / Bệnh nền, nút `Sửa` và `Xóa` (hiện hộp thoại xác nhận rõ ràng sẽ xóa cả lịch sử khám).
  - Chế độ thêm/sửa: form đủ 5 mục; khi nhập `dob` hợp lệ tự gọi `api.previewAge(dob)` hiển thị tuổi kế bên theo thời gian thực; Địa chỉ dùng `AutocompleteInput` gọi `api.suggestAddresses`; Quan hệ dùng `<select>` đủ 8 giá trị `GUARDIAN_RELATIONS`.

- [ ] **Step 3: Cài đặt `VisitForm.tsx` và `VisitList.tsx`**

- `VisitForm`:
  - Hàng trên cùng: `Ngày khám` (`DateInput`, mặc định `todayIso()`), `Loại khám` (tạo mới mặc định `Khám mới` nếu `existingVisitCount === 0` ngược lại `Tái khám`, chỉnh tay được), `Cân nặng (kg)` (chấp nhận `.` và `,`, hiển thị lỗi ngay nếu ngoài `(0, 300]`).
  - Mục nhỏ 1: **Bệnh chẩn đoán** (`textarea`).
  - Mục nhỏ 2: **Phác đồ điều trị**: bảng các dòng thuốc động (mặc định 1 dòng trống khi tạo mới; nút `+ Thêm thuốc` và nút xóa từng dòng): cột 1 `AutocompleteInput` gọi `api.suggestDrugs` (CHỈ điền `drugName`), cột 2 `<input>` **Liều lượng sử dụng** tách biệt hoàn toàn.
  - Cuối phác đồ: ô **Số ngày uống thuốc** (số nguyên dương, để trống được) → dùng `resolveFollowupOnFieldChange` tự tính **Ngày tái khám** (`DateInput`) kèm hiển thị thứ trong tuần (`formatIsoWithWeekdayVi`), cho phép chỉnh tay ngày tái khám và giữ nguyên giá trị chỉnh tay khi sửa chẩn đoán/thuốc ở đợt khám cũ.
- `VisitList`:
  - Danh sách đợt khám mới nhất lên đầu; đợt mới nhất luôn mở rộng đầy đủ, các đợt cũ hơn hiển thị tóm tắt (ngày, loại khám, tuổi lúc khám, cân nặng, chẩn đoán, ngày tái khám) và bấm để mở rộng/thu gọn.
  - Nút `+ Thêm đợt khám`, `Sửa`, `Xóa` (có xác nhận, vô hiệu khi `readOnly`).

- [ ] **Step 4: Ghép `src/App.tsx` và hoàn thiện `src/styles.css`**

- Khởi động gọi `api.initStorage()`, quản lý bệnh nhân đang chọn, tự reload danh sách & chi tiết sau mọi thao tác tạo/sửa/xóa, giữ chọn bệnh nhân vừa tạo/sửa và hiện thông báo lỗi gọn nếu backend trả lỗi.
- `styles.css`: bố cục 2 cột cố định (cột trái ~340px cuộn độc lập, cột phải cuộn độc lập), bảng màu y tế sáng dịu (trắng/xám nhạt/xanh teal đậm dễ đọc cả ngày), chữ cỡ `14–15px`, khung lưu ý bệnh nền màu hổ phách nổi bật, hỗ trợ bàn phím focus rõ ràng.

- [ ] **Step 5: Chạy toàn bộ kiểm thử tự động & build bản phát hành Windows**

Run:
```powershell
cargo test --manifest-path src-tauri/Cargo.toml; npm.cmd test; npm.cmd run build; npx.cmd tauri build --no-bundle
```
Expected:
- Toàn bộ Rust tests (`domain`, `db`, `storage`, `repo`, `commands`) PASS.
- Toàn bộ Vitest tests (`date.test.ts`) PASS.
- `npm.cmd run build` PASS không lỗi TS.
- `npx.cmd tauri build --no-bundle` xuất thành công file chạy độc lập `src-tauri/target/release/clinic-patient-manager.exe` (copy trực tiếp sang các PC phòng khám chạy ngay không cần quyền cài đặt; có thể chạy thêm `npx.cmd tauri build` nếu cần bộ cài NSIS).

- [ ] **Step 6: Commit hoàn thiện**

```powershell
git add src src-tauri
git commit -m "feat: complete clinic patient manager desktop UI and verify Windows build"
```

---

## Checklist Kiểm tra Thủ công trên Windows (Sau khi Build)

1. Mở app lần đầu → chọn 1 thư mục thử nghiệm trong OneDrive → tạo bệnh nhân với ngày sinh ở mốc `39 tháng`, `40 tháng`, `45 tháng` → kiểm tra tuổi hiển thị đúng kế bên.
2. Thêm đợt khám có cân nặng `14,5`, 2 thuốc, số ngày uống `5` → kiểm tra ngày tái khám tự cộng đúng và có thứ tiếng Việt; thử thêm bệnh nhân thứ 2 để kiểm tra gợi ý Địa chỉ và Tên thuốc (xác nhận liều lượng KHÔNG tự điền).
3. Đóng app → kiểm tra trong thư mục chỉ có đúng `clinic_data.db` và `backups/clinic_data_YYYY-MM-DD.db`, KHÔNG còn `clinic_data.db.lock`, `-wal`, hay `-shm`.
4. Tạo giả 1 file `clinic_data.db.lock` và `clinic_data-PC2.db` → mở app kiểm tra cảnh báo khóa (chế độ chỉ xem chặn lưu) và thanh cảnh báo xung đột OneDrive.
