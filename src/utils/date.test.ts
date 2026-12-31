import { describe, expect, it } from "vitest";
import {
  addDaysIso,
  autoPadDateTyping,
  formatIsoToDdMmYyyy,
  formatIsoWithWeekdayVi,
  formatWeightVi,
  isFullFourDigitYearDate,
  parseAgeShorthandToDob,
  parseDdMmYyyy,
  parseTreatmentDays,
  parseWeightInput,
  resolveFollowupOnFieldChange,
  todayIso,
} from "./date";

describe("parseDdMmYyyy & date autofill", () => {
  it("parses full dd/mm/yyyy, ddmmyyyy, and shorthand dates with month zero-padding and 2-digit year expansion", () => {
    expect(parseDdMmYyyy("15/08/2023")).toBe("2023-08-15");
    expect(parseDdMmYyyy("15082023")).toBe("2023-08-15");
    expect(parseDdMmYyyy(" 29/02/2024 ")).toBe("2024-02-29");
    expect(parseDdMmYyyy("01012026")).toBe("2026-01-01");
    // Single-digit day/month padding
    expect(parseDdMmYyyy("15/8/2023")).toBe("2023-08-15");
    expect(parseDdMmYyyy("5/8/2023")).toBe("2023-08-05");
    expect(parseDdMmYyyy("5/08/2023")).toBe("2023-08-05");
    // 2-digit year expansion: <40 -> 20xx, 40..99 (incl. 41..99) -> 19xx
    expect(parseDdMmYyyy("5/8/00")).toBe("2000-08-05");
    expect(parseDdMmYyyy("5/8/23")).toBe("2023-08-05");
    expect(parseDdMmYyyy("15/8/39")).toBe("2039-08-15");
    expect(parseDdMmYyyy("15/8/40")).toBe("1940-08-15");
    expect(parseDdMmYyyy("15/8/41")).toBe("1941-08-15");
    expect(parseDdMmYyyy("15/8/99")).toBe("1999-08-15");
    expect(parseDdMmYyyy("29/2/24")).toBe("2024-02-29");
    // Compact 6-digit ddmmyy
    expect(parseDdMmYyyy("150823")).toBe("2023-08-15");
    expect(parseDdMmYyyy("050895")).toBe("1995-08-05");
  });

  it("rejects invalid calendar dates and malformed inputs", () => {
    expect(parseDdMmYyyy("29/02/2023")).toBeNull();
    expect(parseDdMmYyyy("29/2/23")).toBeNull();
    expect(parseDdMmYyyy("31/02/2024")).toBeNull();
    expect(parseDdMmYyyy("31/04/2024")).toBeNull();
    expect(parseDdMmYyyy("99/99/2024")).toBeNull();
    expect(parseDdMmYyyy("0/8/23")).toBeNull();
    expect(parseDdMmYyyy("15/0/23")).toBeNull();
    expect(parseDdMmYyyy("")).toBeNull();
    expect(parseDdMmYyyy("2023-08-15")).toBeNull();
  });

  it("auto-pads single-digit day and month on slash typing without fighting backspace", () => {
    expect(autoPadDateTyping("5", "5/")).toBe("05/");
    expect(autoPadDateTyping("05/8", "05/8/")).toBe("05/08/");
    expect(autoPadDateTyping("15/8", "15/8/")).toBe("15/08/");
    // Backspace should not re-pad
    expect(autoPadDateTyping("05/08/", "05/8/")).toBe("05/8/");
    expect(autoPadDateTyping("15/08", "15/0")).toBe("15/0");
    // Full 4-digit year detection
    expect(isFullFourDigitYearDate("15/8/2023")).toBe(true);
    expect(isFullFourDigitYearDate("15082023")).toBe(true);
    expect(isFullFourDigitYearDate("15/8/23")).toBe(false);
    expect(isFullFourDigitYearDate("150823")).toBe(false);
  });

  it("converts XXm and XXy age shorthands to normalized DOB (day 1 / month 1)", () => {
    // Months shorthand: subtract XX months from reference month, normalize day to 01
    expect(parseAgeShorthandToDob("6m", "2026-12-31")).toBe("2026-06-01");
    expect(parseAgeShorthandToDob("18M", "2026-12-31")).toBe("2025-06-01");
    expect(parseAgeShorthandToDob("6m", "2026-03-15")).toBe("2025-09-01");
    expect(parseAgeShorthandToDob("1m", "2026-01-10")).toBe("2025-12-01");
    expect(parseAgeShorthandToDob("12 m", "2026-12-31")).toBe("2025-12-01");

    // Years shorthand: subtract XX years from reference year, normalize month & day to 01/01
    expect(parseAgeShorthandToDob("5y", "2026-12-31")).toBe("2021-01-01");
    expect(parseAgeShorthandToDob("12Y", "2026-03-15")).toBe("2014-01-01");
    expect(parseAgeShorthandToDob("1 y", "2026-12-31")).toBe("2025-01-01");

    // Invalid bounds & non-shorthand inputs
    expect(parseAgeShorthandToDob("0m", "2026-12-31")).toBeNull();
    expect(parseAgeShorthandToDob("0y", "2026-12-31")).toBeNull();
    expect(parseAgeShorthandToDob("1801m", "2026-12-31")).toBeNull();
    expect(parseAgeShorthandToDob("151y", "2026-12-31")).toBeNull();
    expect(parseAgeShorthandToDob("5d", "2026-12-31")).toBeNull();
    expect(parseAgeShorthandToDob("15/08/2023", "2026-12-31")).toBeNull();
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

  it("rounds x.5 (and x,5) treatmentDays up to x+1 days", () => {
    expect(parseTreatmentDays("")).toEqual({ valid: true, days: null });
    expect(parseTreatmentDays("5")).toEqual({ valid: true, days: 5 });
    expect(parseTreatmentDays("0.5")).toEqual({ valid: true, days: 1 });
    expect(parseTreatmentDays("0,5")).toEqual({ valid: true, days: 1 });
    expect(parseTreatmentDays("2.5")).toEqual({ valid: true, days: 3 });
    expect(parseTreatmentDays("2,5")).toEqual({ valid: true, days: 3 });
    expect(parseTreatmentDays("3649.5")).toEqual({ valid: true, days: 3650 });

    for (const bad of ["0", "2.3", "2.7", "2.", "-1.5", "3650.5", "abc"]) {
      expect(parseTreatmentDays(bad).valid).toBe(false);
    }

    const start = {
      visitDate: "2026-12-29",
      treatmentDays: "",
      followupDate: "",
    };
    expect(
      resolveFollowupOnFieldChange(start, "treatmentDays", "2.5").followupDate,
    ).toBe("2027-01-01");
    expect(
      resolveFollowupOnFieldChange(start, "treatmentDays", "0,5").followupDate,
    ).toBe("2026-12-30");
  });
});
