const WEEKDAYS_VI = [
  "Chủ Nhật",
  "Thứ Hai",
  "Thứ Ba",
  "Thứ Tư",
  "Thứ Năm",
  "Thứ Sáu",
  "Thứ Bảy",
] as const;

function pad2(n: number): string {
  return String(n).padStart(2, "0");
}

function pad4(n: number): string {
  return String(n).padStart(4, "0");
}

function makeUtcDate(year: number, month: number, day: number): Date {
  const date = new Date(0);
  date.setUTCFullYear(year, month - 1, day);
  return date;
}

function isValidCalendarYmd(year: number, month: number, day: number): boolean {
  if (month < 1 || month > 12 || day < 1 || day > 31) {
    return false;
  }
  const date = makeUtcDate(year, month, day);
  return (
    date.getUTCFullYear() === year &&
    date.getUTCMonth() === month - 1 &&
    date.getUTCDate() === day
  );
}

function parseIsoParts(
  iso: string,
): { year: number; month: number; day: number } | null {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso.trim());
  if (!match) {
    return null;
  }
  const year = Number(match[1]);
  const month = Number(match[2]);
  const day = Number(match[3]);
  if (!isValidCalendarYmd(year, month, day)) {
    return null;
  }
  return { year, month, day };
}

export function parseDdMmYyyy(input: string): string | null {
  const trimmed = input.trim();
  const match =
    /^(\d{2})\/(\d{2})\/(\d{4})$/.exec(trimmed) ??
    /^(\d{2})(\d{2})(\d{4})$/.exec(trimmed);
  if (!match) {
    return null;
  }
  const day = Number(match[1]);
  const month = Number(match[2]);
  const year = Number(match[3]);
  if (!isValidCalendarYmd(year, month, day)) {
    return null;
  }
  return `${pad4(year)}-${pad2(month)}-${pad2(day)}`;
}

export function formatIsoToDdMmYyyy(iso: string): string {
  const parts = parseIsoParts(iso);
  if (!parts) {
    return "";
  }
  return `${pad2(parts.day)}/${pad2(parts.month)}/${pad4(parts.year)}`;
}

export function formatIsoWithWeekdayVi(iso: string): string {
  const parts = parseIsoParts(iso);
  if (!parts) {
    return "";
  }
  const utc = makeUtcDate(parts.year, parts.month, parts.day);
  const weekday = WEEKDAYS_VI[utc.getUTCDay()];
  return `${weekday}, ${pad2(parts.day)}/${pad2(parts.month)}/${pad4(parts.year)}`;
}

export function addDaysIso(iso: string, days: number): string | null {
  const parts = parseIsoParts(iso);
  if (!parts || !Number.isInteger(days)) {
    return null;
  }
  // Use UTC calendar arithmetic to avoid DST / local timezone off-by-one drift.
  const utc = makeUtcDate(parts.year, parts.month, parts.day + days);
  return `${pad4(utc.getUTCFullYear())}-${pad2(utc.getUTCMonth() + 1)}-${pad2(utc.getUTCDate())}`;
}

export function parseWeightInput(raw: string): {
  valid: boolean;
  value: number | null;
  error?: string;
} {
  const trimmed = raw.trim();
  if (trimmed === "") {
    return { valid: true, value: null };
  }

  const normalized = trimmed.replace(/,/g, ".");
  if (!/^[+-]?(\d+(\.\d+)?|\.\d+)$/.test(normalized)) {
    return {
      valid: false,
      value: null,
      error: "Cân nặng không hợp lệ (ví dụ: 14.5 hoặc 14,5)",
    };
  }

  const parsed = Number(normalized);
  if (!Number.isFinite(parsed) || parsed <= 0 || parsed > 300) {
    return {
      valid: false,
      value: null,
      error: "Cân nặng phải lớn hơn 0 và không quá 300 kg",
    };
  }

  return { valid: true, value: parsed };
}

export function formatWeightVi(weightKg: number | null): string {
  if (weightKg === null || !Number.isFinite(weightKg)) {
    return "";
  }
  return `${weightKg} kg`;
}

export interface FollowupFormState {
  visitDate: string;
  treatmentDays: string;
  followupDate: string;
}

function parsePositiveInt(raw: string): number | null {
  const trimmed = raw.trim();
  if (!/^\d+$/.test(trimmed)) {
    return null;
  }
  const n = Number(trimmed);
  return Number.isSafeInteger(n) && n >= 1 && n <= 3650 ? n : null;
}

export function resolveFollowupOnFieldChange(
  prev: FollowupFormState,
  changed: "visitDate" | "treatmentDays" | "followupDate",
  nextValue: string,
): FollowupFormState {
  if (changed === "followupDate") {
    return { ...prev, followupDate: nextValue };
  }

  if (changed === "treatmentDays") {
    if (nextValue.trim() === "") {
      return { ...prev, treatmentDays: nextValue, followupDate: "" };
    }
    const days = parsePositiveInt(nextValue);
    const computed = days !== null ? addDaysIso(prev.visitDate, days) : null;
    if (computed !== null) {
      return { ...prev, treatmentDays: nextValue, followupDate: computed };
    }
    return { ...prev, treatmentDays: nextValue };
  }

  const days = parsePositiveInt(prev.treatmentDays);
  const computed = days !== null ? addDaysIso(nextValue, days) : null;
  if (computed !== null) {
    return { ...prev, visitDate: nextValue, followupDate: computed };
  }
  return { ...prev, visitDate: nextValue };
}

export function todayIso(): string {
  const now = new Date();
  return `${pad4(now.getFullYear())}-${pad2(now.getMonth() + 1)}-${pad2(now.getDate())}`;
}
