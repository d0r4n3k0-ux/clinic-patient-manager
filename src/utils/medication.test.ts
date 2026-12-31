import { describe, expect, it } from "vitest";
import { applyDrugEnterShortcut, type MedRow } from "./medication";

describe("applyDrugEnterShortcut", () => {
  it("sets dosage to '2', inserts blank TP row below, and targets new row for focus", () => {
    const initial: MedRow[] = [
      { key: 1, drugName: "Augmentin 1g", dosage: "", form: "gói" },
    ];
    const result = applyDrugEnterShortcut(initial, 1, 2);
    expect(result.focusedKey).toBe(2);
    expect(result.rows).toEqual([
      { key: 1, drugName: "Augmentin 1g", dosage: "2", form: "gói" },
      { key: 2, drugName: "", dosage: "", form: "TP" },
    ]);
  });

  it("preserves existing custom dosage and inserts right below middle row", () => {
    const initial: MedRow[] = [
      { key: 1, drugName: "Prospan", dosage: "2.5ml x 3", form: "siro" },
      { key: 2, drugName: "Hapacol", dosage: "2", form: "gói" },
    ];
    const result = applyDrugEnterShortcut(initial, 1, 3);
    expect(result.focusedKey).toBe(3);
    expect(result.rows.map((r) => [r.key, r.drugName, r.dosage])).toEqual([
      [1, "Prospan", "2.5ml x 3"],
      [3, "", ""],
      [2, "Hapacol", "2"],
    ]);
  });

  it("does nothing when current drug name is empty", () => {
    const initial: MedRow[] = [{ key: 1, drugName: "   ", dosage: "", form: "TP" }];
    const result = applyDrugEnterShortcut(initial, 1, 2);
    expect(result.focusedKey).toBeNull();
    expect(result.rows).toBe(initial);
  });
});
