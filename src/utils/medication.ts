import type { MedicationForm } from "../types";

export interface MedRow {
  key: number;
  drugName: string;
  dosage: string;
  form: MedicationForm;
}

export function applyDrugEnterShortcut(
  rows: MedRow[],
  rowKey: number,
  newKey: number,
): { rows: MedRow[]; focusedKey: number | null } {
  const idx = rows.findIndex((row) => row.key === rowKey);
  if (idx === -1) {
    return { rows, focusedKey: null };
  }
  const current = rows[idx];
  if (current.drugName.trim() === "") {
    return { rows, focusedKey: null };
  }

  const updatedCurrent: MedRow =
    current.dosage.trim() === "" ? { ...current, dosage: "2" } : current;
  const insertedRow: MedRow = {
    key: newKey,
    drugName: "",
    dosage: "",
    form: "TP",
  };

  const nextRows = [
    ...rows.slice(0, idx),
    updatedCurrent,
    insertedRow,
    ...rows.slice(idx + 1),
  ];
  return { rows: nextRows, focusedKey: newKey };
}
