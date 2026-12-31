import type { StorageStatus } from "../types";
import { formatOpenedAtVi } from "./StorageGate";

export interface TopBarProps {
  status: StorageStatus;
  switchingDir: boolean;
  lastSavedAt: string | null;
  onChangeDir: () => void;
  onInspectConflict: (filename: string) => void;
}

function shortenPath(path: string, maxLen = 46): string {
  if (path.length <= maxLen) {
    return path;
  }
  const head = path.slice(0, 16);
  const tail = path.slice(-(maxLen - 19));
  return `${head}...${tail}`;
}

export function TopBar({
  status,
  switchingDir,
  lastSavedAt,
  onChangeDir,
  onInspectConflict,
}: TopBarProps) {
  const dataDir = status.dataDir ?? "";
  const lockTooltip = status.lockInfo
    ? `Đang khóa bởi ${status.lockInfo.computerName} từ ${formatOpenedAtVi(status.lockInfo.openedAt)}`
    : "Đang mở ở chế độ chỉ xem";
  const liveTooltip =
    "Dữ liệu lưu trực tiếp vào clinic_data.db. Hãy đóng ứng dụng và chờ OneDrive đồng bộ dấu tích xanh trước khi mở trên máy tính khác.";

  return (
    <header className="topbar-shell">
      <div className="topbar">
        <div className="topbar-brand">
          <span className="topbar-dot" aria-hidden="true" />
          <h1 className="topbar-title">Quản lý Bệnh nhân Phòng khám</h1>
        </div>

        <div className="topbar-controls">
          <div className="topbar-folder" title={dataDir}>
            <span className="topbar-folder-label">Thư mục:</span>
            <span className="topbar-folder-path">{shortenPath(dataDir)}</span>
          </div>

          <button
            type="button"
            className="btn btn-secondary btn-sm"
            disabled={switchingDir}
            onClick={onChangeDir}
          >
            {switchingDir ? "Đang đổi..." : "Đổi thư mục"}
          </button>

          {status.readOnly ? (
            <span
              className="status-badge status-badge-readonly"
              title={lockTooltip}
            >
              CHỈ XEM
            </span>
          ) : (
            <span
              className="status-badge status-badge-live"
              title={liveTooltip}
            >
              {lastSavedAt ? `Đã lưu lúc ${lastSavedAt}` : "Đang lưu trực tiếp"}
            </span>
          )}
        </div>
      </div>

      {status.backupWarning && (
        <div className="conflict-banner" role="alert">
          <strong>Cảnh báo sao lưu:</strong> {status.backupWarning}
        </div>
      )}

      {status.conflictFiles.length > 0 && (
        <div className="conflict-banner conflict-banner-row" role="alert">
          <div className="conflict-banner-text">
            <strong>Cảnh báo xung đột OneDrive:</strong> Phát hiện{" "}
            {status.conflictFiles.length} file bản sao.
            {status.readOnly &&
              " (Mở chế độ chỉnh sửa để kiểm tra và gộp dữ liệu.)"}
          </div>
          <div className="conflict-banner-actions">
            {status.conflictFiles.map((file) => (
              <button
                key={file}
                type="button"
                className="btn btn-warning btn-sm"
                title={`Kiểm tra và gộp ${file}`}
                disabled={status.readOnly}
                onClick={() => onInspectConflict(file)}
              >
                Kiểm tra &amp; Gộp: {file}
              </button>
            ))}
          </div>
        </div>
      )}
    </header>
  );
}
