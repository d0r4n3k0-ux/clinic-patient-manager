import { useEffect, useRef, useState } from "react";
import { api } from "../api";
import {
  MEDICATION_FORMS,
  type MedicationForm,
  type MedicationItem,
  type VisitDetail,
  type VisitInput,
  type VisitType,
} from "../types";
import {
  formatIsoWithWeekdayVi,
  parseTreatmentDays,
  parseWeightInput,
  resolveFollowupOnFieldChange,
  todayIso,
} from "../utils/date";
import { applyDrugEnterShortcut, type MedRow } from "../utils/medication";
import { AutocompleteInput } from "./AutocompleteInput";
import { DateInput } from "./DateInput";

export interface VisitFormProps {
  patientId: number;
  existingVisitCount: number;
  initialVisit?: VisitDetail;
  readOnly: boolean;
  onSave: (input: VisitInput) => Promise<void>;
  onCancel: () => void;
}

function makeInitialRows(
  medications: MedicationItem[] | undefined,
  nextKey: () => number,
): MedRow[] {
  if (medications && medications.length > 0) {
    return medications.map((m) => ({
      key: nextKey(),
      drugName: m.drugName,
      dosage: m.dosage,
      form: m.form ?? "TP",
    }));
  }
  return [{ key: nextKey(), drugName: "", dosage: "", form: "TP" }];
}

export function VisitForm({
  patientId,
  existingVisitCount,
  initialVisit,
  readOnly,
  onSave,
  onCancel,
}: VisitFormProps) {
  const formRef = useRef<HTMLFormElement | null>(null);
  const keySeqRef = useRef(
    (initialVisit ? Math.max(initialVisit.medications.length, 1) : 1) + 1,
  );
  const medInputRefs = useRef<Map<number, HTMLInputElement>>(new Map());
  const pendingFocusKeyRef = useRef<number | null>(null);

  function nextRowKey() {
    const key = keySeqRef.current;
    keySeqRef.current += 1;
    return key;
  }
  const [followupState, setFollowupState] = useState(() => ({
    visitDate: initialVisit?.visitDate ?? todayIso(),
    treatmentDays:
      initialVisit && initialVisit.treatmentDays !== null
        ? String(initialVisit.treatmentDays)
        : "",
    followupDate: initialVisit?.followupDate ?? "",
  }));
  const [visitDateError, setVisitDateError] = useState<string | null>(null);
  const [followupDateError, setFollowupDateError] = useState<string | null>(
    null,
  );
  const [visitType, setVisitType] = useState<VisitType>(
    initialVisit?.visitType ?? (existingVisitCount === 0 ? "new" : "followup"),
  );
  const [weightRaw, setWeightRaw] = useState(
    initialVisit && initialVisit.weightKg !== null
      ? String(initialVisit.weightKg)
      : "",
  );
  const [diagnosis, setDiagnosis] = useState(initialVisit?.diagnosis ?? "");
  const [medRows, setMedRows] = useState<MedRow[]>(() => {
    let idx = 1;
    return makeInitialRows(initialVisit?.medications, () => idx++);
  });
  const [saving, setSaving] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);

  useEffect(() => {
    const focusKey = pendingFocusKeyRef.current;
    if (focusKey === null) {
      return;
    }
    const targetInput = medInputRefs.current.get(focusKey);
    if (targetInput) {
      targetInput.focus();
      pendingFocusKeyRef.current = null;
    }
  }, [medRows]);

  const weightCheck = parseWeightInput(weightRaw);
  const daysCheck = parseTreatmentDays(followupState.treatmentDays);
  const daysValid = daysCheck.valid;
  const daysError = daysCheck.error ?? null;
  const followupBeforeVisitError =
    visitDateError === null &&
    followupDateError === null &&
    followupState.visitDate !== "" &&
    followupState.followupDate !== "" &&
    followupState.followupDate < followupState.visitDate
      ? "Ngày tái khám không thể nhỏ hơn ngày khám"
      : null;
  const followupWeekday = followupState.followupDate
    ? formatIsoWithWeekdayVi(followupState.followupDate)
    : "";

  function handleAddMedRow() {
    const newKey = nextRowKey();
    pendingFocusKeyRef.current = newKey;
    setMedRows((prev) => [
      ...prev,
      { key: newKey, drugName: "", dosage: "", form: "TP" },
    ]);
  }

  function handleDrugEnterShortcut(rowKey: number) {
    if (readOnly || saving) {
      return;
    }
    const newKey = nextRowKey();
    setMedRows((prev) => {
      const { rows, focusedKey } = applyDrugEnterShortcut(prev, rowKey, newKey);
      if (focusedKey !== null) {
        pendingFocusKeyRef.current = focusedKey;
      }
      return rows;
    });
  }

  function handleFormKeyDown(e: React.KeyboardEvent<HTMLFormElement>) {
    if (e.key !== "Enter") {
      return;
    }
    if (e.shiftKey) {
      e.preventDefault();
      formRef.current?.requestSubmit();
      return;
    }
    // Keep plain Enter from prematurely submitting the prescription when typing in inputs
    // (textarea keeps newline, buttons keep click, drug name handles quick-add via onEnterCommit).
    const tag = (e.target as HTMLElement | null)?.tagName;
    if (tag === "INPUT" || tag === "SELECT") {
      e.preventDefault();
    }
  }

  function handleRemoveMedRow(rowKey: number) {
    setMedRows((prev) => prev.filter((row) => row.key !== rowKey));
  }

  function handleDrugNameChange(rowKey: number, nextDrugName: string) {
    // Clinical safety: selecting a drug suggestion ONLY updates drugName, never dosage or form.
    setMedRows((prev) =>
      prev.map((row) =>
        row.key === rowKey ? { ...row, drugName: nextDrugName } : row,
      ),
    );
  }

  function handleDosageChange(rowKey: number, nextDosage: string) {
    setMedRows((prev) =>
      prev.map((row) =>
        row.key === rowKey ? { ...row, dosage: nextDosage } : row,
      ),
    );
  }

  function handleFormChange(rowKey: number, nextForm: MedicationForm) {
    setMedRows((prev) =>
      prev.map((row) =>
        row.key === rowKey ? { ...row, form: nextForm } : row,
      ),
    );
  }

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    if (readOnly || saving) {
      return;
    }
    setFormError(null);

    if (visitDateError !== null) {
      setFormError(visitDateError);
      return;
    }
    if (!followupState.visitDate) {
      setFormError("Vui lòng nhập ngày khám hợp lệ (dd/mm/yyyy).");
      return;
    }
    if (!weightCheck.valid) {
      setFormError(weightCheck.error ?? "Cân nặng không hợp lệ.");
      return;
    }
    if (!daysValid) {
      setFormError(daysError ?? "Số ngày uống thuốc không hợp lệ.");
      return;
    }
    if (followupDateError !== null) {
      setFormError(followupDateError);
      return;
    }
    if (followupBeforeVisitError !== null) {
      setFormError(followupBeforeVisitError);
      return;
    }

    const dosageWithoutDrug = medRows.some(
      (row) => row.drugName.trim() === "" && row.dosage.trim() !== "",
    );
    if (dosageWithoutDrug) {
      setFormError(
        "Có dòng thuốc đã nhập liều lượng nhưng chưa có tên thuốc. Vui lòng kiểm tra lại.",
      );
      return;
    }

    const medications: MedicationItem[] = medRows
      .filter((row) => row.drugName.trim() !== "")
      .map((row) => ({
        drugName: row.drugName.trim(),
        dosage: row.dosage.trim(),
        form: row.form,
      }));

    setSaving(true);
    try {
      await onSave({
        patientId,
        visitDate: followupState.visitDate,
        visitType,
        weightKg: weightCheck.value,
        diagnosis: diagnosis.trim(),
        treatmentDays: daysCheck.days,
        followupDate:
          followupState.followupDate.trim() === ""
            ? null
            : followupState.followupDate,
        medications,
      });
    } catch (err) {
      setFormError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  }

  return (
    <form
      ref={formRef}
      className="visit-form"
      onSubmit={handleSubmit}
      onKeyDown={handleFormKeyDown}
      noValidate
    >
      <div className="visit-form-heading">
        {initialVisit ? "Sửa đợt khám" : "Thêm đợt khám mới"}
      </div>

      <div className="visit-top-row">
        <div className="form-field">
          <label
            className="form-label"
            htmlFor={`visit-date-${initialVisit?.id ?? "new"}`}
          >
            Ngày khám <span className="required-mark">*</span>
          </label>
          <DateInput
            id={`visit-date-${initialVisit?.id ?? "new"}`}
            valueIso={followupState.visitDate}
            required
            disabled={readOnly || saving}
            ariaLabel="Ngày khám"
            onChangeIso={(iso) =>
              setFollowupState((prev) =>
                resolveFollowupOnFieldChange(prev, "visitDate", iso),
              )
            }
            onValidationError={setVisitDateError}
          />
        </div>

        <label className="form-field">
          <span className="form-label">Loại khám</span>
          <select
            value={visitType}
            disabled={readOnly || saving}
            onChange={(e) => setVisitType(e.target.value as VisitType)}
          >
            <option value="new">Khám mới</option>
            <option value="followup">Tái khám</option>
          </select>
        </label>

        <label className="form-field">
          <span className="form-label">Cân nặng (kg)</span>
          <input
            type="text"
            inputMode="decimal"
            value={weightRaw}
            placeholder="vd: 14,5"
            disabled={readOnly || saving}
            aria-invalid={!weightCheck.valid}
            onChange={(e) => setWeightRaw(e.target.value)}
          />
          {!weightCheck.valid && weightCheck.error && (
            <div className="field-error" role="alert">
              {weightCheck.error}
            </div>
          )}
        </label>
      </div>

      <label className="form-field">
        <span className="form-label">1. Bệnh chẩn đoán</span>
        <textarea
          rows={2}
          value={diagnosis}
          placeholder="Nhập chẩn đoán (có thể xuống dòng nếu nhiều bệnh)..."
          disabled={readOnly || saving}
          onChange={(e) => setDiagnosis(e.target.value)}
        />
      </label>

      <div className="form-field">
        <div className="med-section-header">
          <span className="form-label">2. Phác đồ điều trị</span>
          <button
            type="button"
            className="btn btn-secondary btn-sm"
            disabled={readOnly || saving}
            onClick={handleAddMedRow}
          >
            + Thêm thuốc
          </button>
        </div>

        {medRows.length === 0 ? (
          <div className="med-empty-hint">Chưa có dòng thuốc nào.</div>
        ) : (
          <div className="med-rows">
            <div className="med-rows-head">
              <span>Tên thuốc</span>
              <span>Liều lượng sử dụng</span>
              <span>Dạng thuốc</span>
              <span aria-hidden="true" />
            </div>
            {medRows.map((row, idx) => (
              <div key={row.key} className="med-row">
                <AutocompleteInput
                  value={row.drugName}
                  placeholder="Tên thuốc (Enter: liều 2 & thêm dòng)..."
                  disabled={readOnly || saving}
                  ariaLabel={`Tên thuốc dòng ${idx + 1}`}
                  fetchSuggestions={api.suggestDrugs}
                  inputRef={(el) => {
                    if (el) {
                      medInputRefs.current.set(row.key, el);
                    } else {
                      medInputRefs.current.delete(row.key);
                    }
                  }}
                  onEnterCommit={() => handleDrugEnterShortcut(row.key)}
                  onChange={(val) => handleDrugNameChange(row.key, val)}
                />
                <input
                  type="text"
                  value={row.dosage}
                  placeholder="vd: Sáng 1/2, chiều 1/2 sau ăn"
                  disabled={readOnly || saving}
                  aria-label={`Liều lượng dòng ${idx + 1}`}
                  onChange={(e) => handleDosageChange(row.key, e.target.value)}
                />
                <select
                  value={row.form}
                  disabled={readOnly || saving}
                  aria-label={`Dạng thuốc dòng ${idx + 1}`}
                  onChange={(e) =>
                    handleFormChange(row.key, e.target.value as MedicationForm)
                  }
                >
                  {MEDICATION_FORMS.map((f) => (
                    <option key={f} value={f}>
                      {f}
                    </option>
                  ))}
                </select>
                <button
                  type="button"
                  className="btn-icon-danger"
                  title="Xóa dòng thuốc"
                  aria-label={`Xóa dòng thuốc ${idx + 1}`}
                  disabled={readOnly || saving}
                  onClick={() => handleRemoveMedRow(row.key)}
                >
                  ×
                </button>
              </div>
            ))}
          </div>
        )}
      </div>

      <div className="followup-row">
        <label className="form-field followup-days-field">
          <span className="form-label">Số ngày uống thuốc</span>
          <input
            type="text"
            inputMode="decimal"
            value={followupState.treatmentDays}
            placeholder="vd: 5 hoặc 2.5"
            disabled={readOnly || saving}
            aria-invalid={!daysValid}
            onChange={(e) =>
              setFollowupState((prev) =>
                resolveFollowupOnFieldChange(
                  prev,
                  "treatmentDays",
                  e.target.value,
                ),
              )
            }
            onBlur={() => {
              if (
                daysCheck.valid &&
                daysCheck.days !== null &&
                followupState.treatmentDays.trim() !== String(daysCheck.days)
              ) {
                setFollowupState((prev) => ({
                  ...prev,
                  treatmentDays: String(daysCheck.days),
                }));
              }
            }}
          />
          {daysError && (
            <div className="field-error" role="alert">
              {daysError}
            </div>
          )}
        </label>

        <div className="form-field followup-date-field">
          <label
            className="form-label"
            htmlFor={`followup-date-${initialVisit?.id ?? "new"}`}
          >
            Ngày tái khám
          </label>
          <div className="followup-date-inline">
            <DateInput
              id={`followup-date-${initialVisit?.id ?? "new"}`}
              valueIso={followupState.followupDate}
              disabled={readOnly || saving}
              ariaLabel="Ngày tái khám"
              onChangeIso={(iso) =>
                setFollowupState((prev) =>
                  resolveFollowupOnFieldChange(prev, "followupDate", iso),
                )
              }
              onValidationError={setFollowupDateError}
            />
            {followupWeekday && (
              <span className="followup-weekday">{followupWeekday}</span>
            )}
          </div>
          {followupBeforeVisitError && (
            <div className="field-error" role="alert">
              {followupBeforeVisitError}
            </div>
          )}
        </div>
      </div>

      {formError && (
        <div className="form-error-banner" role="alert">
          {formError}
        </div>
      )}

      <div className="form-actions">
        <button
          type="submit"
          className="btn btn-primary"
          disabled={
            readOnly ||
            saving ||
            visitDateError !== null ||
            followupDateError !== null ||
            followupBeforeVisitError !== null ||
            !weightCheck.valid ||
            !daysValid
          }
        >
          {saving ? "Đang lưu..." : "Lưu đợt khám"}
        </button>
        <button
          type="button"
          className="btn btn-secondary"
          disabled={saving}
          onClick={onCancel}
        >
          Hủy
        </button>
        <span className="shortcut-hint">
          Enter ở Tên thuốc: liều 2 &amp; thêm dòng • Shift+Enter: Lưu đợt khám
        </span>
      </div>
    </form>
  );
}
