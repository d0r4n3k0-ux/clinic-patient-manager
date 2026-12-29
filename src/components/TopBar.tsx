import type { StorageStatus } from "../types";
import { formatOpenedAtVi } from "./StorageGate";

export interface TopBarProps {
  status: StorageStatus;
  switchingDir: boolean;
  onChangeDir: () => void;
}

function shortenPath(path: string, maxLen = 46): string {
  if (path.length <= maxLen) {
    return path;
  }
  const head = path.slice(0, 16);
  const tail = path.slice(-(maxLen - 19));
  return `${head}...${tail}`;
}

export function TopBar({ status, switchingDir, onChangeDir }: TopBarProps) {
  const dataDir = status.dataDir ?? "";
  const lockTooltip = status.lockInfo
    ? `Đang khóa bởi ${status.lockInfo.computerName} từ ${formatOpenedAtVi(status.lockInfo.openedAt)}`
    : "Đang mở ở chế độ chỉ xem";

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
            <span className="status-badge status-badge-live">
              Đang lưu trực tiếp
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
        <div className="conflict-banner" role="alert">
          <strong>Cảnh báo xung đột OneDrive:</strong> Phát hiện file bản sao{" "}
          {status.conflictFiles.map((file, idx) => (
            <span key={file}>
              {idx > 0 ? ", " : ""}
              <code>{file}</code>
            </span>
          ))}
          . Vui lòng kiểm tra và đối chiếu sớm để tránh mất dữ liệu.
        </div>
      )}
    </header>
  );
}
