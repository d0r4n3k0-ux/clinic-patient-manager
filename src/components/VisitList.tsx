import { useEffect, useState } from "react";
import type { VisitDetail, VisitInput } from "../types";
import {
  formatIsoToDdMmYyyy,
  formatIsoWithWeekdayVi,
  formatWeightVi,
} from "../utils/date";
import { VisitForm } from "./VisitForm";

export interface VisitListProps {
  patientId: number;
  visits: VisitDetail[];
  readOnly: boolean;
  onCreateVisit: (input: VisitInput) => Promise<number>;
  onUpdateVisit: (visitId: number, input: VisitInput) => Promise<void>;
  onDeleteVisit: (visitId: number) => Promise<void>;
}

export function VisitList({
  patientId,
  visits,
  readOnly,
  onCreateVisit,
  onUpdateVisit,
  onDeleteVisit,
}: VisitListProps) {
  const [creating, setCreating] = useState(false);
  const [editingVisitId, setEditingVisitId] = useState<number | null>(null);
  const [expandedIds, setExpandedIds] = useState<Record<number, boolean>>(() =>
    visits.length > 0 ? { [visits[0].id]: true } : {},
  );
  const [confirmDeleteVisit, setConfirmDeleteVisit] =
    useState<VisitDetail | null>(null);
  const [deleting, setDeleting] = useState(false);
  const [deleteError, setDeleteError] = useState<string | null>(null);

  useEffect(() => {
    if (!confirmDeleteVisit) {
      return;
    }
    function handleKeyDown(e: KeyboardEvent) {
      if (e.key === "Escape" && !deleting) {
        setConfirmDeleteVisit(null);
      }
    }
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [confirmDeleteVisit, deleting]);

  function toggleExpand(visitId: number) {
    setExpandedIds((prev) => ({ ...prev, [visitId]: !prev[visitId] }));
  }

  async function handleSaveNew(input: VisitInput) {
    const newId = await onCreateVisit(input);
    setCreating(false);
    setExpandedIds((prev) => ({ ...prev, [newId]: true }));
  }

  async function handleSaveEdit(visitId: number, input: VisitInput) {
    await onUpdateVisit(visitId, input);
    setEditingVisitId(null);
    setExpandedIds((prev) => ({ ...prev, [visitId]: true }));
  }

  async function handleConfirmDelete() {
    if (!confirmDeleteVisit || readOnly || deleting) {
      return;
    }
    setDeleting(true);
    setDeleteError(null);
    try {
      await onDeleteVisit(confirmDeleteVisit.id);
      setConfirmDeleteVisit(null);
    } catch (err) {
      setDeleteError(err instanceof Error ? err.message : String(err));
    } finally {
      setDeleting(false);
    }
  }

  return (
    <section className="card visit-list-card">
      <div className="visit-list-header">
        <h2 className="section-title">
          Danh sách các đợt khám ({visits.length})
        </h2>
        <button
          type="button"
          className="btn btn-primary btn-sm"
          disabled={readOnly || creating}
          onClick={() => {
            setEditingVisitId(null);
            setCreating(true);
          }}
        >
          + Thêm đợt khám
        </button>
      </div>

      {creating && (
        <VisitForm
          patientId={patientId}
          existingVisitCount={visits.length}
          readOnly={readOnly}
          onSave={handleSaveNew}
          onCancel={() => setCreating(false)}
        />
      )}

      {visits.length === 0 && !creating ? (
        <div className="visit-empty">
          Bệnh nhân chưa có đợt khám nào. Bấm{" "}
          <strong>+ Thêm đợt khám</strong> để ghi nhận lần khám đầu tiên.
        </div>
      ) : (
        <div className="visit-cards">
          {visits.map((visit) => {
            if (editingVisitId === visit.id) {
              return (
                <div key={visit.id} className="visit-card visit-card-editing">
                  <VisitForm
                    patientId={patientId}
                    existingVisitCount={visits.length}
                    initialVisit={visit}
                    readOnly={readOnly}
                    onSave={(input) => handleSaveEdit(visit.id, input)}
                    onCancel={() => setEditingVisitId(null)}
                  />
                </div>
              );
            }

            const isExpanded = Boolean(expandedIds[visit.id]);
            const diagnosisSummary = visit.diagnosis.trim().split("\n")[0];
            const isNew = visit.visitType === "new";

            return (
              <article key={visit.id} className="visit-card">
                <button
                  type="button"
                  className="visit-card-header"
                  aria-expanded={isExpanded}
                  onClick={() => toggleExpand(visit.id)}
                >
                  <div className="visit-header-left">
                    <span className="visit-chevron" aria-hidden="true">
                      {isExpanded ? "▾" : "▸"}
                    </span>
                    <span className="visit-date">
                      {formatIsoToDdMmYyyy(visit.visitDate)}
                    </span>
                    <span
                      className={
                        isNew
                          ? "visit-type-badge visit-type-new"
                          : "visit-type-badge visit-type-followup"
                      }
                    >
                      {isNew ? "Khám mới" : "Tái khám"}
                    </span>
                    <span className="visit-submeta">
                      {visit.ageAtVisit}
                      {visit.weightKg !== null
                        ? ` • ${formatWeightVi(visit.weightKg)}`
                        : ""}
                    </span>
                  </div>

                  <div className="visit-header-right">
                    {!isExpanded && diagnosisSummary && (
                      <span className="visit-diag-preview">
                        {diagnosisSummary}
                      </span>
                    )}
                    {visit.followupDate && (
                      <span className="mini-badge mini-badge-teal">
                        Tái khám: {formatIsoToDdMmYyyy(visit.followupDate)}
                      </span>
                    )}
                  </div>
                </button>

                {isExpanded && (
                  <div className="visit-card-body">
                    <div className="visit-section">
                      <div className="visit-section-label">Chẩn đoán</div>
                      <div className="visit-diagnosis-text">
                        {visit.diagnosis.trim() || "Chưa ghi chẩn đoán"}
                      </div>
                    </div>

                    <div className="visit-section">
                      <div className="visit-section-label">
                        Phác đồ điều trị
                      </div>
                      {visit.medications.length === 0 ? (
                        <div className="visit-muted">
                          Không có thuốc kê trong đợt khám này.
                        </div>
                      ) : (
                        <table className="med-table">
                          <thead>
                            <tr>
                              <th className="col-stt">STT</th>
                              <th className="col-drug">Tên thuốc</th>
                              <th className="col-dosage">Liều lượng sử dụng</th>
                              <th className="col-form">Dạng thuốc</th>
                            </tr>
                          </thead>
                          <tbody>
                            {visit.medications.map((med, medIdx) => (
                              <tr key={`${visit.id}-med-${medIdx}`}>
                                <td className="col-stt">{medIdx + 1}</td>
                                <td className="col-drug">{med.drugName}</td>
                                <td className="col-dosage">
                                  {med.dosage || "—"}
                                </td>
                                <td className="col-form">{med.form || "TP"}</td>
                              </tr>
                            ))}
                          </tbody>
                        </table>
                      )}
                    </div>

                    <div className="visit-footer">
                      <div className="visit-followup-summary">
                        {visit.treatmentDays !== null && (
                          <span>
                            Số ngày uống:{" "}
                            <strong>{visit.treatmentDays} ngày</strong>
                          </span>
                        )}
                        {visit.treatmentDays !== null && visit.followupDate && (
                          <span aria-hidden="true"> → </span>
                        )}
                        {visit.followupDate && (
                          <span>
                            Tái khám:{" "}
                            <strong>
                              {formatIsoWithWeekdayVi(visit.followupDate)}
                            </strong>
                          </span>
                        )}
                      </div>

                      <div className="visit-card-actions">
                        <button
                          type="button"
                          className="btn btn-secondary btn-sm"
                          disabled={readOnly}
                          onClick={() => {
                            setCreating(false);
                            setEditingVisitId(visit.id);
                          }}
                        >
                          Sửa
                        </button>
                        <button
                          type="button"
                          className="btn btn-danger btn-sm"
                          disabled={readOnly}
                          onClick={() => {
                            setDeleteError(null);
                            setConfirmDeleteVisit(visit);
                          }}
                        >
                          Xóa
                        </button>
                      </div>
                    </div>
                  </div>
                )}
              </article>
            );
          })}
        </div>
      )}

      {confirmDeleteVisit && (
        <div
          className="modal-backdrop"
          onClick={() => !deleting && setConfirmDeleteVisit(null)}
        >
          <div
            className="modal-card"
            role="alertdialog"
            aria-modal="true"
            aria-labelledby="delete-visit-title"
            onClick={(e) => e.stopPropagation()}
          >
            <h3 id="delete-visit-title" className="modal-title">
              Xác nhận xóa đợt khám
            </h3>
            <p className="modal-text">
              Bạn có chắc chắn muốn xóa đợt khám ngày{" "}
              <strong>
                {formatIsoToDdMmYyyy(confirmDeleteVisit.visitDate)}
              </strong>{" "}
              cùng toàn bộ phác đồ thuốc của đợt khám này không?
            </p>
            {deleteError && (
              <div className="form-error-banner" role="alert">
                {deleteError}
              </div>
            )}
            <div className="modal-actions">
              <button
                type="button"
                className="btn btn-secondary"
                disabled={deleting}
                onClick={() => setConfirmDeleteVisit(null)}
              >
                Hủy
              </button>
              <button
                type="button"
                className="btn btn-danger"
                disabled={deleting}
                onClick={handleConfirmDelete}
              >
                {deleting ? "Đang xóa..." : "Xóa đợt khám"}
              </button>
            </div>
          </div>
        </div>
      )}
    </section>
  );
}
