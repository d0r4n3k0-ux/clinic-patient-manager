import { useEffect, useState } from "react";
import { api } from "../api";
import type { ConflictMergePreview, ConflictMergeResult } from "../types";
import { formatIsoToDdMmYyyy } from "../utils/date";
import { formatOpenedAtVi } from "./StorageGate";

export interface ConflictMergeModalProps {
  conflictFilename: string;
  readOnly: boolean;
  onClose: () => void;
  onMerged: (result: ConflictMergeResult) => Promise<void>;
}

export function ConflictMergeModal({
  conflictFilename,
  readOnly,
  onClose,
  onMerged,
}: ConflictMergeModalProps) {
  const [loading, setLoading] = useState(true);
  const [preview, setPreview] = useState<ConflictMergePreview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [merging, setMerging] = useState(false);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    api
      .previewConflictMerge(conflictFilename)
      .then((data) => {
        if (!cancelled) {
          setPreview(data);
        }
      })
      .catch((err) => {
        if (!cancelled) {
          setError(err instanceof Error ? err.message : String(err));
        }
      })
      .finally(() => {
        if (!cancelled) {
          setLoading(false);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [conflictFilename]);

  useEffect(() => {
    function handleKeyDown(e: KeyboardEvent) {
      if (e.key === "Escape" && !merging) {
        onClose();
      }
    }
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [merging, onClose]);

  const totalChanges = preview
    ? preview.newPatients.length +
      preview.updatedPatients.length +
      preview.newVisits.length +
      preview.updatedVisits.length
    : 0;

  async function handleConfirmMerge() {
    if (readOnly || merging) {
      return;
    }
    setMerging(true);
    setError(null);
    try {
      const result = await api.applyConflictMerge(conflictFilename);
      await onMerged(result);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setMerging(false);
    }
  }

  return (
    <div className="modal-backdrop" onClick={() => !merging && onClose()}>
      <div
        className="modal-card modal-card-wide"
        role="dialog"
        aria-modal="true"
        aria-labelledby="conflict-merge-title"
        onClick={(e) => e.stopPropagation()}
      >
        <h3 id="conflict-merge-title" className="modal-title">
          Kiểm tra &amp; Gộp file xung đột OneDrive
        </h3>
        <p className="modal-text">
          File đối chiếu: <code>{conflictFilename}</code>
        </p>

        {loading && (
          <div className="merge-status-box">
            Đang so sánh dữ liệu với file chính <code>clinic_data.db</code>...
          </div>
        )}

        {error && (
          <div className="form-error-banner" role="alert">
            {error}
          </div>
        )}

        {!loading && preview && (
          <div className="merge-preview-body">
            {totalChanges === 0 ? (
              <div className="merge-empty-box">
                File xung đột này <strong>không có dữ liệu nào mới hơn</strong>{" "}
                file chính (<code>{preview.unchangedOrOlderCount}</code> bản ghi
                trùng hoặc cũ hơn). Bạn có thể chuyển file này vào{" "}
                <code>backups/</code> để xóa cảnh báo.
              </div>
            ) : (
              <>
                <div className="merge-summary-grid">
                  <div className="merge-stat">
                    <span className="merge-stat-num">
                      +{preview.newPatients.length}
                    </span>
                    <span className="merge-stat-label">Bệnh nhân mới</span>
                  </div>
                  <div className="merge-stat">
                    <span className="merge-stat-num">
                      {preview.updatedPatients.length}
                    </span>
                    <span className="merge-stat-label">Hồ sơ mới hơn</span>
                  </div>
                  <div className="merge-stat">
                    <span className="merge-stat-num">
                      +{preview.newVisits.length}
                    </span>
                    <span className="merge-stat-label">Đợt khám mới</span>
                  </div>
                  <div className="merge-stat">
                    <span className="merge-stat-num">
                      {preview.updatedVisits.length}
                    </span>
                    <span className="merge-stat-label">Đợt khám mới hơn</span>
                  </div>
                </div>

                <div className="merge-detail-scroll">
                  {preview.newPatients.length > 0 && (
                    <div className="merge-group">
                      <div className="merge-group-title">
                        Bệnh nhân mới sẽ thêm ({preview.newPatients.length})
                      </div>
                      <ul className="compact-list">
                        {preview.newPatients.map((p, i) => (
                          <li key={`np-${i}`}>
                            <strong>{p.fullName}</strong> (sinh{" "}
                            {formatIsoToDdMmYyyy(p.dob)})
                            {p.visitCount > 0
                              ? ` — kèm ${p.visitCount} đợt khám`
                              : ""}
                          </li>
                        ))}
                      </ul>
                    </div>
                  )}

                  {preview.updatedPatients.length > 0 && (
                    <div className="merge-group">
                      <div className="merge-group-title">
                        Hồ sơ cập nhật theo bản mới hơn (
                        {preview.updatedPatients.length})
                      </div>
                      <ul className="compact-list">
                        {preview.updatedPatients.map((p, i) => (
                          <li key={`up-${i}`}>
                            <strong>{p.fullName}</strong> (sửa lúc{" "}
                            {formatOpenedAtVi(p.conflictUpdatedAt)} mới hơn{" "}
                            {formatOpenedAtVi(p.mainUpdatedAt)})
                          </li>
                        ))}
                      </ul>
                    </div>
                  )}

                  {preview.newVisits.length > 0 && (
                    <div className="merge-group">
                      <div className="merge-group-title">
                        Đợt khám mới sẽ ghép thêm ({preview.newVisits.length})
                      </div>
                      <ul className="compact-list">
                        {preview.newVisits.map((v, i) => (
                          <li key={`nv-${i}`}>
                            <strong>{v.patientName}</strong> — ngày{" "}
                            {formatIsoToDdMmYyyy(v.visitDate)}
                            {v.diagnosis ? `: ${v.diagnosis}` : ""}
                          </li>
                        ))}
                      </ul>
                    </div>
                  )}

                  {preview.updatedVisits.length > 0 && (
                    <div className="merge-group">
                      <div className="merge-group-title">
                        Đợt khám cập nhật theo bản mới hơn (
                        {preview.updatedVisits.length})
                      </div>
                      <ul className="compact-list">
                        {preview.updatedVisits.map((v, i) => (
                          <li key={`uv-${i}`}>
                            <strong>{v.patientName}</strong> — ngày{" "}
                            {formatIsoToDdMmYyyy(v.visitDate)} (sửa lúc{" "}
                            {formatOpenedAtVi(v.conflictUpdatedAt)})
                          </li>
                        ))}
                      </ul>
                    </div>
                  )}
                </div>
              </>
            )}

            <p className="merge-safety-note">
              An toàn: trước khi gộp, ứng dụng tự sao lưu file chính vào{" "}
              <code>backups/</code> và chuyển file xung đột sang{" "}
              <code>backups/</code> (không xóa vĩnh viễn).
            </p>
          </div>
        )}

        <div className="modal-actions">
          <button
            type="button"
            className="btn btn-secondary"
            disabled={merging}
            onClick={onClose}
          >
            Đóng
          </button>
          {!loading && preview && (
            <button
              type="button"
              className="btn btn-primary"
              disabled={readOnly || merging}
              onClick={handleConfirmMerge}
            >
              {merging
                ? "Đang gộp..."
                : totalChanges === 0
                  ? "Chuyển file xung đột vào backups/"
                  : "Xác nhận gộp dữ liệu"}
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
