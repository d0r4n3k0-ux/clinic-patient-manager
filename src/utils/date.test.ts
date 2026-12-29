import { describe, expect, it } from "vitest";
import {
  addDaysIso,
  formatIsoToDdMmYyyy,
  formatIsoWithWeekdayVi,
  formatWeightVi,
  parseDdMmYyyy,
  parseWeightInput,
  resolveFollowupOnFieldChange,
  todayIso,
} from "./date";

describe("parseDdMmYyyy", () => {
  it("parses valid dd/mm/yyyy and ddmmyyyy strings", () => {
    expect(parseDdMmYyyy("15/08/2023")).toBe("2023-08-15");
    expect(parseDdMmYyyy("15082023")).toBe("2023-08-15");
    expect(parseDdMmYyyy(" 29/02/2024 ")).toBe("2024-02-29");
    expect(parseDdMmYyyy("01012026")).toBe("2026-01-01");
  });

  it("rejects invalid calendar dates and malformed inputs", () => {
    expect(parseDdMmYyyy("29/02/2023")).toBeNull();
    expect(parseDdMmYyyy("31/02/2024")).toBeNull();
    expect(parseDdMmYyyy("31/04/2024")).toBeNull();
    expect(parseDdMmYyyy("99/99/2024")).toBeNull();
    expect(parseDdMmYyyy("")).toBeNull();
    expect(parseDdMmYyyy("15/8/2023")).toBeNull();
    expect(parseDdMmYyyy("2023-08-15")).toBeNull();
  });
});

describe("formatIsoToDdMmYyyy & addDaysIso & formatIsoWithWeekdayVi", () => {
  it("formats ISO dates to dd/mm/yyyy and rejects invalid ISO", () => {
    expect(formatIsoToDdMmYyyy("2023-08-15")).toBe("15/08/2023");
    expect(formatIsoToDdMmYyyy("")).toBe("");
    expect(formatIsoToDdMmYyyy("2023-02-29")).toBe("");
    expect(formatIsoToDdMmYyyy("invalid")).toBe("");
  });

  it("adds days in UTC without timezone drift", () => {
    expect(addDaysIso("2026-12-29", 5)).toBe("2027-01-03");
    expect(addDaysIso("2024-02-28", 1)).toBe("2024-02-29");
    expect(addDaysIso("2026-12-29", 0)).toBe("2026-12-29");
    expect(addDaysIso("invalid", 5)).toBeNull();
  });

  it("formats ISO date with Vietnamese weekday", () => {
    expect(formatIsoWithWeekdayVi("2027-01-03")).toBe("Chủ Nhật, 03/01/2027");
    expect(formatIsoWithWeekdayVi("2026-12-29")).toBe("Thứ Ba, 29/12/2026");
    expect(formatIsoWithWeekdayVi("2026-12-28")).toBe("Thứ Hai, 28/12/2026");
    expect(formatIsoWithWeekdayVi("2027-01-02")).toBe("Thứ Bảy, 02/01/2027");
    expect(formatIsoWithWeekdayVi("")).toBe("");
    expect(formatIsoWithWeekdayVi("2023-02-29")).toBe("");
  });

  it("returns local todayIso in YYYY-MM-DD format", () => {
    expect(todayIso()).toMatch(/^\d{4}-\d{2}-\d{2}$/);
  });
});

describe("parseWeightInput & formatWeightVi", () => {
  it("accepts empty input as null and decimal comma or dot within (0, 300]", () => {
    expect(parseWeightInput("")).toEqual({ valid: true, value: null });
    expect(parseWeightInput("   ")).toEqual({ valid: true, value: null });
    expect(parseWeightInput("14,5")).toEqual({ valid: true, value: 14.5 });
    expect(parseWeightInput("3.2")).toEqual({ valid: true, value: 3.2 });
    expect(parseWeightInput("300")).toEqual({ valid: true, value: 300 });
  });

  it("rejects out-of-range or non-numeric weights", () => {
    expect(parseWeightInput("0").valid).toBe(false);
    expect(parseWeightInput("-1").valid).toBe(false);
    expect(parseWeightInput("301").valid).toBe(false);
    expect(parseWeightInput("14,5,2").valid).toBe(false);
    expect(parseWeightInput("12kg").valid).toBe(false);
    expect(parseWeightInput("14.5kg").valid).toBe(false);
    expect(parseWeightInput("NaN").valid).toBe(false);
    expect(parseWeightInput("Infinity").valid).toBe(false);
  });

  it("formats weight in kg or empty string for null", () => {
    expect(formatWeightVi(14.5)).toBe("14.5 kg");
    expect(formatWeightVi(null)).toBe("");
  });
});

describe("resolveFollowupOnFieldChange", () => {
  it("preserves manual followupDate edits", () => {
    const start = {
      visitDate: "2026-12-29",
      treatmentDays: "5",
      followupDate: "2027-01-03",
    };
    expect(
      resolveFollowupOnFieldChange(start, "followupDate", "2027-01-05"),
    ).toEqual({
      visitDate: "2026-12-29",
      treatmentDays: "5",
      followupDate: "2027-01-05",
    });
  });

  it("recomputes followupDate when treatmentDays or visitDate changes", () => {
    const withManualFollowup = {
      visitDate: "2026-12-29",
      treatmentDays: "5",
      followupDate: "2027-01-05",
    };

    const afterDaysChange = resolveFollowupOnFieldChange(
      withManualFollowup,
      "treatmentDays",
      "10",
    );
    expect(afterDaysChange).toEqual({
      visitDate: "2026-12-29",
      treatmentDays: "10",
      followupDate: "2027-01-08",
    });

    const afterVisitDateChange = resolveFollowupOnFieldChange(
      afterDaysChange,
      "visitDate",
      "2026-12-30",
    );
    expect(afterVisitDateChange).toEqual({
      visitDate: "2026-12-30",
      treatmentDays: "10",
      followupDate: "2027-01-09",
    });
  });

  it("clears followupDate when treatmentDays becomes empty", () => {
    const start = {
      visitDate: "2026-12-29",
      treatmentDays: "10",
      followupDate: "2027-01-08",
    };
    expect(resolveFollowupOnFieldChange(start, "treatmentDays", "")).toEqual({
      visitDate: "2026-12-29",
      treatmentDays: "",
      followupDate: "",
    });
  });

  it("caps treatmentDays auto-calculation to 1..3650", () => {
    const start = {
      visitDate: "2026-12-29",
      treatmentDays: "",
      followupDate: "",
    };
    expect(
      resolveFollowupOnFieldChange(start, "treatmentDays", "3650")
        .followupDate,
    ).toBe("2036-12-26");
    for (const invalid of ["0", "3651", "99999999999999999999"]) {
      expect(
        resolveFollowupOnFieldChange(start, "treatmentDays", invalid)
          .followupDate,
      ).toBe("");
    }
  });
});
