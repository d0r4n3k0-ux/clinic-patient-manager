# Thiết kế Ứng dụng Quản lý Bệnh nhân Phòng khám

**Ngày:** 2026-12-29  
**Trạng thái:** Sẵn sàng phê duyệt (đã qua bước rà soát kỹ thuật)  
**Thư mục dự án dự kiến:** `d:\project\clinic-patient-manager`

---

## 1. Mục đích & Bối cảnh

Xây dựng ứng dụng desktop thuần chạy trên máy tính Windows cho phòng khám (có khám trẻ em và người lớn) để lưu hồ sơ bệnh nhân, theo dõi lịch sử các đợt khám và kê phác đồ điều trị nhanh gọn.

Phòng khám sử dụng nhiều máy tính khác nhau **lần lượt từng máy một** (ví dụ máy phòng khám và máy cá nhân/máy khác). Dữ liệu được đặt trong thư mục **Microsoft OneDrive** để tự động đồng bộ hoặc chép tay sang máy khác chỉnh sửa tiếp mà không cần máy chủ hay tài khoản trực tuyến riêng.

---

## 2. Mục tiêu, Ngoài phạm vi & Điều tuyệt đối tránh

### Mục tiêu (Goals)
- Nhập mới và tra cứu hồ sơ bệnh nhân nhanh, rõ ràng, phù hợp thao tác bàn phím hàng ngày ở phòng khám.
- Tự động tính tuổi đúng theo quy ước chuyên môn của phòng khám (theo tháng dưới 40 tháng, làm tròn 0.5 năm từ 40 tháng trở lên).
- Tự ghi nhớ địa chỉ và tên thuốc đã nhập để gợi ý nhanh ở các lần sau.
- Lưu đầy đủ lịch sử các đợt khám (khám mới / tái khám), cân nặng theo từng đợt, chẩn đoán, phác đồ thuốc và tự động tính ngày tái khám.
- Tìm kiếm nhanh tiếng Việt (hỗ trợ gõ không dấu) và lọc danh sách bệnh nhân theo lịch tái khám, ngày khám, bệnh nền.
- Dữ liệu nằm gọn trong 1 file duy nhất trong thư mục OneDrive, an toàn khi đồng bộ giữa nhiều PC dùng lần lượt.
- Kiến trúc rõ ràng, dễ chỉnh sửa giao diện và nâng cấp thêm tính năng (in đơn, chỉ số sinh hiệu, thống kê...) mà không mất dữ liệu cũ.

### Ngoài phạm vi ở bản đầu tiên (Non-goals)
- Không có màn hình đăng nhập, mật khẩu hay phân quyền người dùng.
- Không in đơn thuốc, không xuất PDF/Excel.
- Không hỗ trợ 2 máy tính mở và ghi dữ liệu **cùng một thời điểm**.
- Không quản lý thu chi, tồn kho thuốc hay lịch hẹn theo khung giờ.

### Điều tuyệt đối tránh (Anti-goals)
- **An toàn lâm sàng:** KHÔNG tự động điền sẵn liều lượng thuốc từ bệnh nhân khác khi chọn tên thuốc gợi ý (liều lượng phụ thuộc tuổi/cân nặng từng bệnh nhân; tự điền nhầm gây nguy hiểm).
- **An toàn dữ liệu OneDrive:** KHÔNG dùng chế độ `WAL` của SQLite (tạo thêm file `-wal`/`-shm` khiến OneDrive đồng bộ lệch và hỏng DB). KHÔNG âm thầm ghi đè khi phát hiện máy khác đang mở hoặc file DB thuộc phiên bản app mới hơn.

---

## 3. Ràng buộc kỹ thuật

- **Hệ điều hành:** Windows 10/11 (có sẵn Microsoft Edge WebView2).
- **Môi trường phát triển sẵn có trên máy:** Node `v26.13.0`, Rust `1.100.1`, Git.
- **Triển khai sang PC khác:** Đóng gói ra file thực thi Windows gọn nhẹ, copy sang máy phòng khám chạy trực tiếp không phải cài thêm runtime hay database server.
- **Đường dẫn OneDrive khác nhau giữa các máy:** Mỗi PC lưu đường dẫn thư mục dữ liệu riêng ở cấu hình cục bộ của máy đó (`%APPDATA%`), không lưu cứng trong file dữ liệu.

---

## 4. Các phương án đã cân nhắc & Lựa chọn

| Phương án | Đặc điểm chính | Đánh đổi | Kết quả |
|---|---|---|---|
| **1. Tauri v2 (Rust + HTML/CSS/TS) + SQLite 1 file** | File cài/chạy nhỏ (~8–12 MB), mở tức thì, giao diện web hiện đại dễ tùy biến/mở rộng, SQLite nhúng sẵn trong Rust không cần DLL ngoài. | Code gồm 2 phần (Rust + TypeScript); lần biên dịch Rust đầu mất vài phút. | **Được chọn** |
| **2. Python (PySide6/Qt6) + SQLite** | Thuần 1 ngôn ngữ Python dễ tự đọc, giao diện desktop cổ điển. | File đóng gói nặng (~50–70 MB), khởi động chậm hơn, tùy biến form nhập thuốc & timeline khám tốn công hơn. | Không chọn |
| **3. Electron (TypeScript) + SQLite** | Giao diện mượt tương đương Tauri, thuần 1 ngôn ngữ JS/TS. | Nặng (~130–180 MB) và tốn RAM gấp nhiều lần Tauri cho cùng giao diện. | Không chọn |

*(Bỏ qua C#/WPF do máy chưa cài `.NET SDK`.)*

**Lý do chốt Phương án 1:** Đáp ứng đúng yêu cầu app desktop thuần gọn nhẹ để copy sang nhiều PC phòng khám, tận dụng công cụ đã cài sẵn trên máy, và rất thuận tiện khi cần đổi giao diện hoặc thêm tính năng sau này.

---

## 5. Thiết kế chức năng & Giao diện

### 5.1. Mở app & Chọn thư mục dữ liệu (OneDrive)
- **Lần đầu mở trên một PC:** Hiện hộp thoại chọn thư mục dữ liệu (gợi ý trỏ vào thư mục trong OneDrive, vd `OneDrive\PhongKhamData`).
  - Nếu thư mục đã có `clinic_data.db` → mở dữ liệu sẵn có.
  - Nếu chưa có → tạo mới `clinic_data.db`.
- Đường dẫn thư mục này được lưu cục bộ trên PC đó (có nút **Đổi thư mục dữ liệu** trên thanh tiêu đề để chuyển sang bản copy/thư mục khác bất cứ lúc nào).
- **Thanh trạng thái gọn ở đầu app** hiển thị: tên thư mục dữ liệu đang dùng + cảnh báo màu vàng/đỏ nếu phát hiện khóa từ máy khác hoặc file xung đột OneDrive.

### 5.2. Bố cục màn hình chính (2 cột)

```text
+-----------------------------------------------------------------------------------+
| Quản lý Bệnh nhân    [Thư mục: ...\OneDrive\PhongKham] [Đổi thư mục]   [Trạng thái]|
+-------------------------------+---------------------------------------------------+
| [ Tìm tên / giám hộ / địa chỉ]|  HỒ SƠ BỆNH NHÂN                      [Sửa] [Xóa] |
| Lọc: [Tất cả v] [Ngày khám v] |  Nguyễn Minh Anh        | Sinh: 15/08/2023 (40 th |
| [ ] Chỉ có lưu ý/bệnh nền     |                         | -> 3.5 tuổi)            |
|                               |  Giám hộ: Trần Thị Hoa (Mẹ)                       |
| [+ Thêm bệnh nhân mới]        |  Địa chỉ: 12 Lê Lợi, P.3, Q.Bình Thạnh            |
| ----------------------------- |  ! Lưu ý / Bệnh nền: Dị ứng Amoxicillin, hen nhẹ  |
| > Nguyễn Minh Anh (3.5 tuổi)  +---------------------------------------------------+
|   Mẹ: Trần Thị Hoa • Lê Lợi   |  DANH SÁCH CÁC ĐỢT KHÁM         [+ Thêm đợt khám] |
|   [Hẹn tái khám: 03/01/2027]  |  ------------------------------------------------ |
| ----------------------------- |  # 29/12/2026 [Tái khám]  (3.5 tuổi • 14.5 kg)    |
|   Lê Hoàng Nam (18 tháng)     |  Chẩn đoán: Viêm phế quản cấp                     |
|   Ba: Lê Văn Hùng • Quang Tr. |  Phác đồ điều trị:                                |
|   [! Bệnh nền]                |   1. Augmentin 250mg  | Sáng 1 gói, chiều 1 gói   |
| ----------------------------- |   2. Prospan siro     | 2.5ml x 3 lần/ngày        |
|   Phạm Gia Hân (5 tuổi)       |  Số ngày uống: 5 ngày -> Tái khám: CN 03/01/2027  |
|   Bà: Nguyễn Thị Mai          |                                      [Sửa] [Xóa]  |
|                               |  ------------------------------------------------ |
|                               |  # 20/12/2026 [Khám mới]  (3.5 tuổi • 14.2 kg)    |
|                               |  ... (thu gọn / mở rộng xem chi tiết)             |
+-------------------------------+---------------------------------------------------+
```

### 5.3. Thông tin bệnh nhân (Mục 1–5)
1. **Họ tên bệnh nhân:** Bắt buộc nhập.
2. **Ngày tháng năm sinh & Tự động tính tuổi:**
   - Nhập định dạng `dd/mm/yyyy` (hỗ trợ gõ trực tiếp `15082023` hoặc `15/08/2023` và có bộ chọn lịch đi kèm; chặn ngày ở tương lai hoặc ngày không hợp lệ như `31/02/2024`).
   - Hiển thị tuổi tự động ngay kế bên (tính theo **ngày hiện tại** ở hồ sơ bệnh nhân; và tính theo **ngày khám** trong từng đợt khám lịch sử).
   - **Quy tắc tính tuổi chính xác:**
     - Tính tổng số tháng nguyên `M` giữa ngày sinh (`dob`) và ngày mốc (`ref`):
       `M = (ref.year - dob.year) * 12 + (ref.month - dob.month) - (1 nếu ref.day < dob.day ngược lại 0)`.
     - Nếu `M < 1`: hiển thị theo số ngày tuổi (vd `12 ngày tuổi` — *đề xuất cho trẻ sơ sinh dưới 1 tháng*).
     - Nếu `1 <= M < 40`: hiển thị `<M> tháng` (vd `1 tháng`, `18 tháng`, `39 tháng`).
     - Nếu `M >= 40` (*đề xuất chốt mốc `40 tháng` thuộc nhóm tuổi để chuyển mượt từ `39 tháng` sang `3.5 tuổi`*):
       - `Y = floor(M / 12)`, số tháng lẻ `R = M % 12` (`0..11`).
       - `R` từ `0` đến `3` → `Y tuổi` (làm tròn xuống).
       - `R` từ `4` đến `8` → `Y.5 tuổi` (`Y + 0.5 năm`).
       - `R` từ `9` đến `11` → `(Y + 1) tuổi` (làm tròn lên 1 tuổi).
     - *Ví dụ kiểm chứng:* `39 tháng` → `39 tháng`; `40 tháng` (3 năm 4 tháng) → `3.5 tuổi`; `44 tháng` (3 năm 8 tháng) → `3.5 tuổi`; `45 tháng` (3 năm 9 tháng) → `4 tuổi`; `48 tháng` (4 năm 0 tháng) → `4 tuổi`; `51 tháng` (4 năm 3 tháng) → `4 tuổi`; `52 tháng` (4 năm 4 tháng) → `4.5 tuổi`.
3. **Địa chỉ (có ghi nhớ):**
   - Ô nhập tự do kèm danh sách gợi ý xổ xuống từ các địa chỉ đã từng lưu trong dữ liệu (lọc theo chuỗi gõ không phân biệt dấu, ưu tiên địa chỉ hay dùng và mới dùng gần đây).
4. **Người giám hộ:**
   - Tên người giám hộ (text tự do).
   - Mục chọn quan hệ gồm đúng 8 lựa chọn: `Ba`, `Mẹ`, `Anh`, `Chị`, `Ông`, `Bà`, `Cô`, `Chưa xác định` (mặc định `Chưa xác định`).
5. **Thông tin lưu ý, bệnh nền:**
   - Ô văn bản nhiều dòng (vd dị ứng thuốc, bệnh nền, tiền sử).
   - Khi có nội dung sẽ tô khung nổi bật (vàng nhạt/viền cảnh báo) ngay đầu hồ sơ và hiện nhãn cảnh báo nhỏ ở danh sách bên trái.

### 5.4. Danh sách khám & Phác đồ điều trị (Mục 6)
- Mỗi bệnh nhân lưu không giới hạn số đợt khám, sắp xếp **mới nhất lên đầu**.
- Thông tin mỗi đợt khám:
  - **Ngày khám:** Mặc định là ngày hôm nay (`dd/mm/yyyy`), cho phép sửa khi nhập bù.
  - **Loại khám:** `Khám mới` hoặc `Tái khám` (*đề xuất: tự chọn `Khám mới` cho đợt đầu tiên của bệnh nhân và tự chọn `Tái khám` từ đợt thứ 2 trở đi, người dùng vẫn đổi tay được*).
  - **Cân nặng (kg):** Ô nhập số thập phân (không bắt buộc — cho phép để trống nếu đợt khám không cân; chấp nhận cả dấu chấm `.` lẫn dấu phẩy `,` như `14,5` hay `14.5`, kiểm tra hợp lệ `> 0` đến `300 kg`). Hiển thị ngay trên đầu mỗi thẻ đợt khám cạnh tuổi lúc khám để bác sĩ đối chiếu tăng trưởng và tính liều thuốc. *(Cân nặng gần nhất được hiển thị tóm tắt trên hồ sơ bệnh nhân lấy tự động từ đợt khám mới nhất có ghi cân nặng.)*
  - **Mục nhỏ 1 — Bệnh chẩn đoán:** Ô văn bản (cho phép nhiều dòng nếu có nhiều chẩn đoán).
  - **Mục nhỏ 2 — Phác đồ điều trị:**
    - Danh sách các dòng thuốc (nút `+ Thêm thuốc`, xóa từng dòng, nhấn `Enter`/`Tab` thao tác nhanh):
      - **Tên thuốc:** Ô nhập có gợi ý xổ xuống từ tất cả tên thuốc đã từng kê (lọc không phân biệt dấu, xếp theo tần suất dùng nhiều nhất + gần đây nhất). Mọi tên thuốc mới nhập tự động được nhớ cho các lần sau.
      - **Liều lượng sử dụng:** Ô văn bản tự do (vd `Sáng 1 gói, chiều 1 gói sau ăn`). Tuyệt đối không tự điền từ bệnh nhân cũ.
    - **Số ngày uống thuốc:** Nhập số nguyên dương (vd `3`, `5`, `7`; cho phép để trống nếu không hẹn uống thuốc).
    - **Ngày tái khám:** Tự động tính `= Ngày khám + Số ngày uống thuốc` và hiển thị kèm thứ trong tuần (vd `Thứ Năm, 03/01/2027`). Cho phép chỉnh tay ngày tái khám nếu cần (ví dụ rơi vào ngày nghỉ của phòng khám), nhưng khi đổi `Ngày khám` hoặc `Số ngày uống thuốc` thì tự tính lại theo giá trị mới.

### 5.5. Tìm kiếm & Lọc bệnh nhân
- **Ô tìm kiếm tức thì:** Gõ không dấu hay có dấu đều khớp (vd gõ `nguyen minh` tìm ra `Nguyễn Minh Anh`; chuẩn hóa cả chữ `đ/Đ` → `d`). Tìm đồng thời trên **Họ tên bệnh nhân**, **Tên người giám hộ**, và **Địa chỉ**.
- **Hiển thị chống nhầm bệnh nhân trùng tên:** Mỗi mục trong danh sách trái hiển thị Họ tên + Tuổi + Người giám hộ + Địa chỉ tóm tắt.
- **Các bộ lọc:**
  - *Lịch tái khám:* Tất cả / Hẹn tái khám hôm nay / Sắp tái khám (7 ngày tới) / Quá hạn tái khám *(tính dựa trên ngày tái khám của đợt khám mới nhất; chỉ hiện quá hạn trong 30 ngày gần nhất để bệnh nhân đã khỏi từ lâu không làm rác danh sách)*.
  - *Ngày khám:* Tất cả / Khám hôm nay / 7 ngày qua / Tháng này / Chọn ngày cụ thể.
  - *Lưu ý / Bệnh nền:* Checkbox lọc riêng các bệnh nhân có ghi chú bệnh nền.
- **Xóa dữ liệu:** Luôn yêu cầu hộp thoại xác nhận rõ ràng trước khi xóa đợt khám hoặc xóa bệnh nhân (xóa bệnh nhân sẽ xóa toàn bộ đợt khám của người đó).

---

## 6. Kiến trúc dữ liệu & An toàn đồng bộ OneDrive

### 6.1. Cơ sở dữ liệu SQLite đơn file
File duy nhất: `<thu_muc_onedrive>\clinic_data.db`.

Cấu hình bắt buộc khi mở kết nối:
- `PRAGMA journal_mode = DELETE;` — đảm bảo khi ghi xong không còn file phụ `-wal`/`-shm`, 100% dữ liệu nằm gọn trong `clinic_data.db`.
- `PRAGMA synchronous = FULL;` — ghi chắc chắn xuống đĩa trước khi báo thành công.
- `PRAGMA foreign_keys = ON;` — toàn vẹn khóa ngoại giữa bệnh nhân, đợt khám và dòng thuốc.
- `PRAGMA user_version` — theo dõi phiên bản cấu trúc DB để chạy nâng cấp (migration) tự động cho các bản app tương lai.

### 6.2. Cấu trúc bảng dữ liệu (3 bảng cốt lõi, 1 nguồn sự thật)

1. **`patients`**
   - `id` (INTEGER PRIMARY KEY)
   - `full_name` (TEXT NOT NULL), `full_name_norm` (TEXT NOT NULL — chữ thường không dấu để tìm nhanh)
   - `dob` (TEXT NOT NULL — chuẩn ISO `YYYY-MM-DD`)
   - `address` (TEXT NOT NULL DEFAULT `''`), `address_norm` (TEXT NOT NULL DEFAULT `''`)
   - `guardian_name` (TEXT NOT NULL DEFAULT `''`), `guardian_name_norm` (TEXT NOT NULL DEFAULT `''`)
   - `guardian_relation` (TEXT NOT NULL DEFAULT `'Chưa xác định'`)
   - `notes` (TEXT NOT NULL DEFAULT `''`)
   - `created_at` (TEXT NOT NULL), `updated_at` (TEXT NOT NULL)

2. **`visits`**
   - `id` (INTEGER PRIMARY KEY)
   - `patient_id` (INTEGER NOT NULL REFERENCES `patients(id)` ON DELETE CASCADE)
   - `visit_date` (TEXT NOT NULL — `YYYY-MM-DD`)
   - `visit_type` (TEXT NOT NULL — `'new'` hoặc `'followup'`)
   - `weight_kg` (REAL NULL — đơn vị kg, `CHECK (weight_kg IS NULL OR (weight_kg > 0 AND weight_kg <= 300))`)
   - `diagnosis` (TEXT NOT NULL DEFAULT `''`)
   - `treatment_days` (INTEGER NULL)
   - `followup_date` (TEXT NULL — `YYYY-MM-DD`)
   - `created_at` (TEXT NOT NULL), `updated_at` (TEXT NOT NULL)

3. **`visit_medications`**
   - `id` (INTEGER PRIMARY KEY)
   - `visit_id` (INTEGER NOT NULL REFERENCES `visits(id)` ON DELETE CASCADE)
   - `sort_order` (INTEGER NOT NULL)
   - `drug_name` (TEXT NOT NULL), `drug_name_norm` (TEXT NOT NULL)
   - `dosage` (TEXT NOT NULL DEFAULT `''`)

*Ghi chú thiết kế (giảm dư thừa):* Danh sách gợi ý **Địa chỉ** và **Tên thuốc** truy vấn tổng hợp trực tiếp (`GROUP BY` theo tần suất & mới dùng gần nhất) từ `patients.address` và `visit_medications.drug_name` kèm chỉ mục trên các cột `*_norm`. Không cần tạo bảng từ điển tách rời — khi bác sĩ sửa lỗi chính tả trên hồ sơ/đơn thuốc, gợi ý sai cũng tự biến mất.

### 6.3. Cơ chế bảo vệ dữ liệu trên OneDrive
1. **Kiểm tra phiên bản DB khi mở:** Nếu `user_version` của `clinic_data.db` lớn hơn phiên bản app hỗ trợ → chặn mở DB và hiện thông báo yêu cầu cập nhật file `.exe` mới nhất (tránh bản app cũ đọc/ghi lệch cấu trúc bảng mới).
2. **Kiểm tra toàn vẹn (`PRAGMA quick_check`):** Chạy ngay khi mở DB; nếu phát hiện lỗi file thì thông báo và chỉ dẫn khôi phục từ thư mục `backups/`.
3. **File khóa phiên làm việc (`clinic_data.db.lock`):**
   - Khi mở app thành công ở chế độ chỉnh sửa, tạo file `clinic_data.db.lock` ghi tên máy tính (`COMPUTERNAME`), mã tiến trình (PID) và thời điểm mở; xóa file này khi đóng app (chặn luôn trường hợp lỡ mở trùng 2 cửa sổ app trên cùng 1 PC).
   - Nếu khi mở thấy file `.lock` đã tồn tại (máy khác đang mở, mở trùng cửa sổ hoặc máy trước tắt đột ngột/chưa sync xong), hiện cảnh báo ghi rõ tên máy & thời gian khóa, cho 2 lựa chọn: **Mở chỉ xem** (an toàn) hoặc **Tiếp tục mở chỉnh sửa** (nếu chắc chắn không còn phiên nào khác đang mở).
4. **Phát hiện file xung đột OneDrive:** Khi mở app, quét thư mục dữ liệu xem có file cùng tiền tố `clinic_data-*.db` do OneDrive sinh ra khi xung đột hay không; nếu có thì hiển thị cảnh báo nổi bật để người dùng xử lý kịp thời.
5. **Sao lưu tự động (`<thu_muc_onedrive>\backups\`):**
   - Tự động tạo 1 bản sao lưu mỗi ngày (`<thu_muc_onedrive>\backups\clinic_data_YYYY-MM-DD.db`, dùng API backup của SQLite để bản sao luôn nhất quán) khi mở app nếu hôm nay chưa có, giữ tối đa 14 bản gần nhất.
   - Luôn tự sao lưu thêm 1 bản trước khi chạy migration nâng cấp DB.

---

## 7. Phần để người triển khai quyết định

- Lựa chọn thư viện frontend tối giản trên Vite + TypeScript (ví dụ React + CSS thuần, không cài thêm UI framework nặng) và chi tiết bố cục màu sắc/phông chữ dễ đọc.
- Phiên bản cụ thể của các crate Rust (`tauri`, `rusqlite` bật feature `bundled`, `chrono`, `serde`) và cấu trúc tổ chức module lệnh Tauri (`commands`).
- Các ca kiểm thử tự động (unit test) cho hàm tính tuổi (đầy đủ mốc biên & năm nhuận), kiểm tra/chuẩn hóa cân nặng, chuẩn hóa tiếng Việt không dấu, migration SQLite, tìm kiếm/lọc và cơ chế lock/backup.
