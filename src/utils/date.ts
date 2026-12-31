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

function expandTwoDigitYear(yy: number): number {
  return yy < 40 ? 2000 + yy : 1900 + yy;
}

export function isFullFourDigitYearDate(raw: string): boolean {
  const trimmed = raw.trim();
  return (
    /^\d{1,2}\/\d{1,2}\/\d{4}$/.test(trimmed) || /^\d{8}$/.test(trimmed)
  );
}

export function autoPadDateTyping(prevText: string, nextText: string): string {
  // Never fight Backspace/Delete or mid-string edits.
  if (nextText.length <= prevText.length) {
    return nextText;
  }
  if (/^[1-9]\/$/.test(nextText)) {
    return `0${nextText}`;
  }
  const monthSlash = /^(\d{2})\/([1-9])\/$/.exec(nextText);
  if (monthSlash) {
    return `${monthSlash[1]}/0${monthSlash[2]}/`;
  }
  return nextText;
}

export function parseAgeShorthandToDob(
  input: string,
  referenceIso?: string,
): string | null {
  const match = /^(\d+)\s*([mMyY])$/.exec(input.trim());
  if (!match) {
    return null;
  }
  const amount = Number(match[1]);
  const unit = match[2].toLowerCase();
  const ref = parseIsoParts(referenceIso ?? todayIso());
  if (!ref || !Number.isSafeInteger(amount) || amount < 1) {
    return null;
  }

  if (unit === "m") {
    if (amount > 1800) {
      return null;
    }
    const totalMonths = ref.year * 12 + (ref.month - 1) - amount;
    const year = Math.floor(totalMonths / 12);
    const month = (totalMonths % 12) + 1;
    if (year < 1800) {
      return null;
    }
    return `${pad4(year)}-${pad2(month)}-01`;
  }

  if (amount > 150) {
    return null;
  }
  const year = ref.year - amount;
  if (year < 1800) {
    return null;
  }
  return `${pad4(year)}-01-01`;
}

export function parseDdMmYyyy(input: string): string | null {
  const trimmed = input.trim();
  let day: number;
  let month: number;
  let year: number;

  const slashMatch = /^(\d{1,2})\/(\d{1,2})\/(\d{2}|\d{4})$/.exec(trimmed);
  if (slashMatch) {
    day = Number(slashMatch[1]);
    month = Number(slashMatch[2]);
    const rawYear = slashMatch[3];
    year =
      rawYear.length === 2
        ? expandTwoDigitYear(Number(rawYear))
        : Number(rawYear);
  } else {
    const compact8 = /^(\d{2})(\d{2})(\d{4})$/.exec(trimmed);
    const compact6 = !compact8 ? /^(\d{2})(\d{2})(\d{2})$/.exec(trimmed) : null;
    if (compact8) {
      day = Number(compact8[1]);
      month = Number(compact8[2]);
      year = Number(compact8[3]);
    } else if (compact6) {
      day = Number(compact6[1]);
      month = Number(compact6[2]);
      year = expandTwoDigitYear(Number(compact6[3]));
    } else {
      return null;
    }
  }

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

export function parseTreatmentDays(raw: string): {
  valid: boolean;
  days: number | null;
  error?: string;
} {
  const trimmed = raw.trim();
  if (trimmed === "") {
    return { valid: true, days: null };
  }
  const match = /^(\d+)([.,]5)?$/.exec(trimmed);
  if (!match) {
    return {
      valid: false,
      days: null,
      error: "Số ngày uống thuốc phải là số nguyên hoặc x.5 (vd: 5 hoặc 2.5)",
    };
  }
  const base = Number(match[1]);
  const rounded = match[2] ? base + 1 : base;
  if (!Number.isSafeInteger(rounded) || rounded < 1 || rounded > 3650) {
    return {
      valid: false,
      days: null,
      error: "Số ngày uống thuốc sau làm tròn phải từ 1 đến 3650 ngày",
    };
  }
  return { valid: true, days: rounded };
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
    const { days } = parseTreatmentDays(nextValue);
    const computed = days !== null ? addDaysIso(prev.visitDate, days) : null;
    if (computed !== null) {
      return { ...prev, treatmentDays: nextValue, followupDate: computed };
    }
    return { ...prev, treatmentDays: nextValue };
  }

  const { days } = parseTreatmentDays(prev.treatmentDays);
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
