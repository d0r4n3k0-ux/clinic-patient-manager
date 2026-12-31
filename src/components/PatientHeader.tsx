import { useEffect, useRef, useState } from "react";
import { api } from "../api";
import {
  GUARDIAN_RELATIONS,
  type GuardianRelation,
  type PatientDetail,
  type PatientInput,
} from "../types";
import {
  formatIsoToDdMmYyyy,
  formatWeightVi,
  todayIso,
} from "../utils/date";
import { AutocompleteInput } from "./AutocompleteInput";
import { DateInput } from "./DateInput";

export interface PatientHeaderProps {
  mode: "view" | "create" | "edit";
  patient: PatientDetail | null;
  readOnly: boolean;
  onStartEdit: () => void;
  onCancelForm: () => void;
  onSave: (input: PatientInput, editPatientId?: number) => Promise<void>;
  onDelete: (patientId: number) => Promise<void>;
}

interface PhoneRow {
  key: number;
  value: string;
}

function normalizeRelation(raw: string | undefined): GuardianRelation {
  if (raw && (GUARDIAN_RELATIONS as readonly string[]).includes(raw)) {
    return raw as GuardianRelation;
  }
  return "Chưa xác định";
}

export function PatientHeader({
  mode,
  patient,
  readOnly,
  onStartEdit,
  onCancelForm,
  onSave,
  onDelete,
}: PatientHeaderProps) {
  const [fullName, setFullName] = useState("");
  const [dob, setDob] = useState("");
  const [dobError, setDobError] = useState<string | null>(null);
  const [agePreview, setAgePreview] = useState<string | null>(null);
  const [address, setAddress] = useState("");
  const [guardianName, setGuardianName] = useState("");
  const [guardianRelation, setGuardianRelation] =
    useState<GuardianRelation>("Chưa xác định");
  const phoneKeyRef = useRef(1);
  const [phoneRows, setPhoneRows] = useState<PhoneRow[]>([{ key: 0, value: "" }]);
  const [notes, setNotes] = useState("");

  function nextPhoneKey() {
    phoneKeyRef.current += 1;
    return phoneKeyRef.current;
  }

  const [saving, setSaving] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);
  const [confirmDeleteOpen, setConfirmDeleteOpen] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [deleteError, setDeleteError] = useState<string | null>(null);

  useEffect(() => {
    setFormError(null);
    setDobError(null);
    setConfirmDeleteOpen(false);
    setDeleteError(null);
    if (mode === "edit" && patient) {
      setFullName(patient.fullName);
      setDob(patient.dob);
      setAgePreview(patient.ageDisplay);
      setAddress(patient.address);
      setGuardianName(patient.guardianName);
      setGuardianRelation(normalizeRelation(patient.guardianRelation));
      setPhoneRows(
        patient.phones.length > 0
          ? patient.phones.map((value) => ({ key: nextPhoneKey(), value }))
          : [{ key: nextPhoneKey(), value: "" }],
      );
      setNotes(patient.notes);
    } else if (mode === "create") {
      setFullName("");
      setDob("");
      setAgePreview(null);
      setAddress("");
      setGuardianName("");
      setGuardianRelation("Chưa xác định");
      setPhoneRows([{ key: nextPhoneKey(), value: "" }]);
      setNotes("");
    }
  }, [mode, patient]);

  useEffect(() => {
    if (mode === "view" || !dob || dobError !== null) {
      setAgePreview(null);
      return;
    }
    let cancelled = false;
    api
      .previewAge(dob, null)
      .then((info) => {
        if (!cancelled) {
          setAgePreview(info.display);
        }
      })
      .catch(() => {
        if (!cancelled) {
          setAgePreview(null);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [mode, dob, dobError]);

  useEffect(() => {
    if (!confirmDeleteOpen) {
      return;
    }
    function handleKeyDown(e: KeyboardEvent) {
      if (e.key === "Escape" && !deleting) {
        setConfirmDeleteOpen(false);
      }
    }
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [confirmDeleteOpen, deleting]);

  const invalidPhone = phoneRows.some((row) => {
    const trimmed = row.value.trim();
    return trimmed !== "" && trimmed.replace(/\D/g, "").length < 3;
  });

  function handleAddPhoneRow() {
    setPhoneRows((prev) => [...prev, { key: nextPhoneKey(), value: "" }]);
  }

  function handlePhoneChange(rowKey: number, nextValue: string) {
    setPhoneRows((prev) =>
      prev.map((row) =>
        row.key === rowKey ? { ...row, value: nextValue } : row,
      ),
    );
  }

  function handleRemovePhoneRow(rowKey: number) {
    setPhoneRows((prev) =>
      prev.length <= 1
        ? [{ key: nextPhoneKey(), value: "" }]
        : prev.filter((row) => row.key !== rowKey),
    );
  }

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    if (readOnly || saving) {
      return;
    }
    setFormError(null);
    const trimmedName = fullName.trim();
    if (!trimmedName) {
      setFormError("Vui lòng nhập họ tên bệnh nhân.");
      return;
    }
    if (dobError !== null) {
      setFormError(dobError);
      return;
    }
    if (!dob) {
      setFormError("Vui lòng nhập ngày sinh hợp lệ (dd/mm/yyyy).");
      return;
    }
    if (invalidPhone) {
      setFormError("Số điện thoại không hợp lệ (cần ít nhất 3 chữ số).");
      return;
    }

    const phones = phoneRows
      .map((row) => row.value.trim())
      .filter((p) => p !== "");

    setSaving(true);
    try {
      await onSave(
        {
          fullName: trimmedName,
          dob,
          address: address.trim(),
          guardianName: guardianName.trim(),
          guardianRelation,
          phones,
          notes: notes.trim(),
        },
        mode === "edit" ? patient?.id : undefined,
      );
    } catch (err) {
      setFormError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  }

  async function handleConfirmDelete() {
    if (!patient || readOnly || deleting) {
      return;
    }
    setDeleting(true);
    setDeleteError(null);
    try {
      await onDelete(patient.id);
      setConfirmDeleteOpen(false);
    } catch (err) {
      setDeleteError(err instanceof Error ? err.message : String(err));
    } finally {
      setDeleting(false);
    }
  }

  if (mode === "create" || mode === "edit") {
    const maxDobIso = todayIso();
    return (
      <section className="card patient-card">
        <h2 className="section-title">
          {mode === "create" ? "Thêm bệnh nhân mới" : "Sửa hồ sơ bệnh nhân"}
        </h2>
        <form className="form-grid" onSubmit={handleSubmit} noValidate>
          <div className="form-row-2">
            <label className="form-field">
              <span className="form-label">
                1. Họ tên bệnh nhân <span className="required-mark">*</span>
              </span>
              <input
                type="text"
                value={fullName}
                placeholder="vd: Nguyễn Minh Anh"
                disabled={readOnly || saving}
                required
                onChange={(e) => setFullName(e.target.value)}
              />
            </label>

            <div className="form-field">
              <label className="form-label" htmlFor="patient-dob-input">
                2. Ngày sinh <span className="required-mark">*</span>
              </label>
              <div className="dob-preview-row">
                <DateInput
                  id="patient-dob-input"
                  valueIso={dob}
                  maxIso={maxDobIso}
                  allowAgeShorthand
                  placeholder="dd/mm/yyyy hoặc 18m / 5y"
                  required
                  disabled={readOnly || saving}
                  ariaLabel="Ngày sinh bệnh nhân"
                  onChangeIso={setDob}
                  onValidationError={setDobError}
                />
                {agePreview && (
                  <span className="age-preview-badge">{agePreview}</span>
                )}
              </div>
            </div>
          </div>

          <div className="form-field">
            <label className="form-label" htmlFor="patient-address-input">
              3. Địa chỉ
            </label>
            <AutocompleteInput
              id="patient-address-input"
              value={address}
              placeholder="Nhập hoặc chọn địa chỉ đã lưu..."
              disabled={readOnly || saving}
              ariaLabel="Địa chỉ bệnh nhân"
              fetchSuggestions={api.suggestAddresses}
              onChange={setAddress}
            />
          </div>

          <div className="form-row-2">
            <label className="form-field">
              <span className="form-label">4. Tên người giám hộ</span>
              <input
                type="text"
                value={guardianName}
                placeholder="vd: Trần Thị Hoa"
                disabled={readOnly || saving}
                onChange={(e) => setGuardianName(e.target.value)}
              />
            </label>

            <label className="form-field">
              <span className="form-label">Quan hệ người giám hộ</span>
              <select
                value={guardianRelation}
                disabled={readOnly || saving}
                onChange={(e) =>
                  setGuardianRelation(e.target.value as GuardianRelation)
                }
              >
                {GUARDIAN_RELATIONS.map((rel) => (
                  <option key={rel} value={rel}>
                    {rel}
                  </option>
                ))}
              </select>
            </label>
          </div>

          <div className="form-field">
            <div className="phone-section-header">
              <span className="form-label">Số điện thoại theo dõi</span>
              <button
                type="button"
                className="btn btn-secondary btn-sm"
                title="Thêm số điện thoại khác"
                disabled={readOnly || saving}
                onClick={handleAddPhoneRow}
              >
                + Thêm SĐT
              </button>
            </div>
            <div className="phone-rows">
              {phoneRows.map((row, idx) => {
                const rowTrimmed = row.value.trim();
                const rowInvalid =
                  rowTrimmed !== "" && rowTrimmed.replace(/\D/g, "").length < 3;
                return (
                  <div key={row.key} className="phone-row-wrap">
                    <div className="phone-row">
                      <input
                        type="tel"
                        value={row.value}
                        placeholder="vd: 0901 234 567"
                        disabled={readOnly || saving}
                        aria-label={`Số điện thoại theo dõi ${idx + 1}`}
                        aria-invalid={rowInvalid}
                        onChange={(e) =>
                          handlePhoneChange(row.key, e.target.value)
                        }
                      />
                      {phoneRows.length > 1 && (
                        <button
                          type="button"
                          className="btn-icon-danger"
                          title="Xóa số điện thoại"
                          aria-label={`Xóa số điện thoại ${idx + 1}`}
                          disabled={readOnly || saving}
                          onClick={() => handleRemovePhoneRow(row.key)}
                        >
                          ×
                        </button>
                      )}
                    </div>
                    {rowInvalid && (
                      <div className="field-error" role="alert">
                        Số điện thoại không hợp lệ (cần ít nhất 3 chữ số)
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          </div>

          <label className="form-field">
            <span className="form-label">5. Lưu ý / Bệnh nền</span>
            <textarea
              rows={3}
              value={notes}
              placeholder="Dị ứng thuốc, bệnh nền, tiền sử cần chú ý..."
              disabled={readOnly || saving}
              onChange={(e) => setNotes(e.target.value)}
            />
          </label>

          {formError && (
            <div className="form-error-banner" role="alert">
              {formError}
            </div>
          )}

          <div className="form-actions">
            <button
              type="submit"
              className="btn btn-primary"
              disabled={readOnly || saving || dobError !== null || invalidPhone}
            >
              {saving ? "Đang lưu..." : "Lưu"}
            </button>
            <button
              type="button"
              className="btn btn-secondary"
              disabled={saving}
              onClick={onCancelForm}
            >
              Hủy
            </button>
          </div>
        </form>
      </section>
    );
  }

  if (!patient) {
    return null;
  }

  const hasNotes = patient.notes.trim() !== "";

  return (
    <section className="card patient-card">
      <div className="patient-header-top">
        <div className="patient-header-main">
          <div className="patient-title-row">
            <h2 className="patient-name">{patient.fullName}</h2>
            <span className="patient-dob-text">
              Sinh: {formatIsoToDdMmYyyy(patient.dob)}
            </span>
            <span className="age-badge">{patient.ageDisplay}</span>
          </div>

          {patient.latestWeightKg !== null && (
            <div className="patient-weight-summary">
              Cân nặng gần nhất:{" "}
              <strong>{formatWeightVi(patient.latestWeightKg)}</strong>
              {patient.latestWeightDate && (
                <span>
                  {" "}
                  (ngày {formatIsoToDdMmYyyy(patient.latestWeightDate)})
                </span>
              )}
            </div>
          )}
        </div>

        <div className="patient-header-actions">
          <button
            type="button"
            className="btn btn-secondary btn-sm"
            disabled={readOnly}
            onClick={onStartEdit}
          >
            Sửa
          </button>
          <button
            type="button"
            className="btn btn-danger btn-sm"
            disabled={readOnly}
            onClick={() => {
              setDeleteError(null);
              setConfirmDeleteOpen(true);
            }}
          >
            Xóa
          </button>
        </div>
      </div>

      <div className="patient-info-grid">
        <div>
          <span className="info-label">Người giám hộ: </span>
          <span>
            {patient.guardianName || "Chưa nhập"} ({patient.guardianRelation})
          </span>
        </div>
        <div>
          <span className="info-label">SĐT theo dõi: </span>
          <span>
            {patient.phones.length > 0
              ? patient.phones.join(" • ")
              : "Chưa nhập"}
          </span>
        </div>
        <div>
          <span className="info-label">Địa chỉ: </span>
          <span>{patient.address || "Chưa nhập"}</span>
        </div>
      </div>

      {hasNotes && (
        <div className="notes-callout" role="note">
          <div className="notes-callout-title">! Lưu ý / Bệnh nền</div>
          <div className="notes-callout-body">{patient.notes}</div>
        </div>
      )}

      {confirmDeleteOpen && (
        <div
          className="modal-backdrop"
          onClick={() => !deleting && setConfirmDeleteOpen(false)}
        >
          <div
            className="modal-card"
            role="alertdialog"
            aria-modal="true"
            aria-labelledby="delete-patient-title"
            onClick={(e) => e.stopPropagation()}
          >
            <h3 id="delete-patient-title" className="modal-title">
              Xác nhận xóa hồ sơ bệnh nhân
            </h3>
            <p className="modal-text">
              Bạn có chắc chắn muốn xóa hồ sơ của{" "}
              <strong>{patient.fullName}</strong>? Toàn bộ lịch sử các đợt khám
              ({patient.visits.length} đợt khám) của bệnh nhân này sẽ bị xóa
              vĩnh viễn và không thể khôi phục.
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
                onClick={() => setConfirmDeleteOpen(false)}
              >
                Hủy
              </button>
              <button
                type="button"
                className="btn btn-danger"
                disabled={deleting}
                onClick={handleConfirmDelete}
              >
                {deleting ? "Đang xóa..." : "Xóa vĩnh viễn"}
              </button>
            </div>
          </div>
        </div>
      )}
    </section>
  );
}
