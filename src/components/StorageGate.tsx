import { useState } from "react";
import { api } from "../api";
import type { StorageOpenMode, StorageStatus } from "../types";

export interface StorageGateProps {
  status: StorageStatus;
  onStatusChange: (next: StorageStatus) => void;
}

export function formatOpenedAtVi(raw: string): string {
  const match = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}:\d{2}(?::\d{2})?)/.exec(raw);
  if (!match) {
    return raw;
  }
  return `${match[3]}/${match[2]}/${match[1]} ${match[4]}`;
}

export function StorageGate({ status, onStatusChange }: StorageGateProps) {
  const [busy, setBusy] = useState(false);
  const [localError, setLocalError] = useState<string | null>(null);

  async function openDir(dirPath: string, mode: StorageOpenMode) {
    setBusy(true);
    setLocalError(null);
    try {
      const next = await api.selectDataDir(dirPath, mode);
      onStatusChange(next);
    } catch (err) {
      setLocalError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  }

  async function handlePickFolder() {
    setLocalError(null);
    try {
      const selected = await api.pickDirectory();
      if (!selected) {
        return;
      }
      await openDir(selected, "normal");
    } catch (err) {
      setLocalError(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleRetry() {
    if (status.dataDir) {
      await openDir(status.dataDir, "normal");
      return;
    }
    setBusy(true);
    setLocalError(null);
    try {
      const next = await api.initStorage();
      onStatusChange(next);
    } catch (err) {
      setLocalError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="gate-screen">
      <div className="gate-card">
        <div className="gate-brand">Quản lý Bệnh nhân Phòng khám</div>

        {status.status === "needs_folder" && (
          <>
            <h1 className="gate-title">Chọn thư mục dữ liệu</h1>
            <p className="gate-text">
              Chọn thư mục nằm trong <strong>Microsoft OneDrive</strong> để lưu
              file cơ sở dữ liệu duy nhất <code>clinic_data.db</code> (ví dụ:{" "}
              <code>OneDrive\PhongKhamData</code>). Nếu thư mục chưa có dữ liệu,
              ứng dụng sẽ tự tạo mới.
            </p>
            <p className="gate-note">
              Mẹo tránh mất kết nối khi rớt mạng: chuột phải vào thư mục dữ liệu
              trong OneDrive → chọn{" "}
              <strong>Always keep on this device (Luôn giữ trên thiết bị này)</strong>.
            </p>
            <div className="gate-actions">
              <button
                type="button"
                className="btn btn-primary"
                disabled={busy}
                onClick={handlePickFolder}
              >
                {busy ? "Đang mở..." : "Chọn thư mục dữ liệu"}
              </button>
            </div>
          </>
        )}

        {status.status === "locked" && (
          <>
            <h1 className="gate-title gate-title-warning">
              Phát hiện dữ liệu đang được mở ở phiên khác
            </h1>
            <div className="gate-callout gate-callout-warning">
              <div>
                <strong>Máy tính:</strong>{" "}
                {status.lockInfo?.computerName ?? "Không xác định"}
              </div>
              <div>
                <strong>Thời điểm mở:</strong>{" "}
                {status.lockInfo
                  ? formatOpenedAtVi(status.lockInfo.openedAt)
                  : "Không xác định"}
              </div>
              {status.dataDir && (
                <div className="gate-path" title={status.dataDir}>
                  <strong>Thư mục:</strong> {status.dataDir}
                </div>
              )}
            </div>
            {status.conflictFiles.length > 0 && (
              <div className="gate-callout gate-callout-warning">
                <strong>Cảnh báo file xung đột OneDrive:</strong>
                <ul className="compact-list">
                  {status.conflictFiles.map((file) => (
                    <li key={file}>
                      <code>{file}</code>
                    </li>
                  ))}
                </ul>
              </div>
            )}
            <p className="gate-text">
              Để tránh hỏng hoặc mất dữ liệu trên OneDrive, chỉ nên mở chỉnh sửa
              khi chắc chắn máy tính kia hoặc cửa sổ ứng dụng kia đã tắt hoàn
              toàn.
            </p>
            <div className="gate-actions gate-actions-stack">
              <button
                type="button"
                className="btn btn-primary"
                disabled={busy || !status.dataDir}
                onClick={() =>
                  status.dataDir && openDir(status.dataDir, "read_only")
                }
              >
                Mở chỉ xem (An toàn)
              </button>
              <button
                type="button"
                className="btn btn-warning"
                disabled={busy || !status.dataDir}
                onClick={() =>
                  status.dataDir && openDir(status.dataDir, "force")
                }
              >
                Tiếp tục mở chỉnh sửa
              </button>
              <button
                type="button"
                className="btn btn-secondary"
                disabled={busy}
                onClick={handlePickFolder}
              >
                Chọn thư mục khác
              </button>
            </div>
            <p className="gate-note">
              Chỉ chọn <strong>Tiếp tục mở chỉnh sửa</strong> khi bạn chắc chắn
              máy kia đã tắt và OneDrive đã đồng bộ xong.
            </p>
          </>
        )}

        {status.status === "error" && (
          <>
            <h1 className="gate-title gate-title-danger">
              Không thể mở dữ liệu phòng khám
            </h1>
            <div className="gate-callout gate-callout-danger">
              {status.errorMessage ?? "Đã xảy ra lỗi không xác định."}
            </div>
            {status.dataDir && (
              <p className="gate-path" title={status.dataDir}>
                <strong>Thư mục:</strong> {status.dataDir}
              </p>
            )}
            <p className="gate-text">
              Nếu thông báo nhắc phiên bản dữ liệu mới hơn, vui lòng cập nhật
              file thực thi <code>.exe</code> mới nhất. Nếu file dữ liệu bị lỗi,
              hãy kiểm tra và khôi phục từ thư mục <code>backups/</code> bên
              trong thư mục dữ liệu.
            </p>
            <div className="gate-actions">
              <button
                type="button"
                className="btn btn-primary"
                disabled={busy}
                onClick={handleRetry}
              >
                {busy ? "Đang thử lại..." : "Thử lại"}
              </button>
              <button
                type="button"
                className="btn btn-secondary"
                disabled={busy}
                onClick={handlePickFolder}
              >
                Chọn thư mục khác
              </button>
            </div>
          </>
        )}

        {localError && (
          <div className="field-error gate-local-error" role="alert">
            {localError}
          </div>
        )}
      </div>
    </div>
  );
}
