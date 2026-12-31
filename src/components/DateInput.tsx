import { useEffect, useRef, useState } from "react";
import {
  autoPadDateTyping,
  formatIsoToDdMmYyyy,
  isFullFourDigitYearDate,
  parseAgeShorthandToDob,
  parseDdMmYyyy,
} from "../utils/date";

export interface DateInputProps {
  valueIso: string;
  onChangeIso: (iso: string) => void;
  maxIso?: string;
  allowAgeShorthand?: boolean;
  id?: string;
  placeholder?: string;
  required?: boolean;
  disabled?: boolean;
  ariaLabel?: string;
  onValidationError?: (msg: string | null) => void;
}

export function DateInput({
  valueIso,
  onChangeIso,
  maxIso,
  allowAgeShorthand = false,
  id,
  placeholder = "dd/mm/yyyy",
  required = false,
  disabled = false,
  ariaLabel,
  onValidationError,
}: DateInputProps) {
  const [text, setText] = useState<string>(() =>
    formatIsoToDdMmYyyy(valueIso),
  );
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const pickerRef = useRef<HTMLInputElement | null>(null);
  const lastCommittedIsoRef = useRef<string>(valueIso);
  const onValidationErrorRef = useRef(onValidationError);
  onValidationErrorRef.current = onValidationError;

  function reportError(msg: string | null) {
    setErrorMsg(msg);
    onValidationErrorRef.current?.(msg);
  }

  useEffect(() => {
    if (valueIso !== lastCommittedIsoRef.current) {
      lastCommittedIsoRef.current = valueIso;
      setText(formatIsoToDdMmYyyy(valueIso));
    }
    if (valueIso && maxIso && valueIso > maxIso) {
      const msg = `Ngày không được vượt quá ${formatIsoToDdMmYyyy(maxIso)}`;
      setErrorMsg(msg);
      onValidationErrorRef.current?.(msg);
    } else {
      setErrorMsg(null);
      onValidationErrorRef.current?.(null);
    }
  }, [valueIso, maxIso]);

  function validateAndCommit(rawText: string, isBlur: boolean) {
    const trimmed = rawText.trim();
    if (trimmed === "") {
      if (isBlur && required) {
        reportError("Vui lòng nhập ngày");
      } else {
        reportError(null);
      }
      if (valueIso !== "") {
        lastCommittedIsoRef.current = "";
        onChangeIso("");
      }
      return;
    }

    const ageShorthandIso = allowAgeShorthand
      ? parseAgeShorthandToDob(trimmed)
      : null;
    const parsed = ageShorthandIso ?? parseDdMmYyyy(trimmed);
    const invalidFormatMsg = allowAgeShorthand
      ? "Ngày không hợp lệ (vd: 5/8/23, 05/08/2023, 18m hoặc 5y)"
      : "Ngày không hợp lệ (vd: 5/8/23 hoặc 05/08/2023)";
    if (!parsed) {
      if (isBlur) {
        reportError(invalidFormatMsg);
      } else if (isFullFourDigitYearDate(trimmed)) {
        reportError("Ngày không tồn tại trên lịch");
      } else {
        setErrorMsg(null);
        onValidationErrorRef.current?.(invalidFormatMsg);
      }
      return;
    }

    if (maxIso && parsed > maxIso) {
      reportError(`Ngày không được vượt quá ${formatIsoToDdMmYyyy(maxIso)}`);
      return;
    }

    reportError(null);
    // Autofill full dd/mm/yyyy immediately when a 4-digit year or XXm/XXy suffix is complete,
    // or on blur/Enter for 2-digit years so typing digits 3–4 of a year isn't hijacked.
    if (isBlur || ageShorthandIso !== null || isFullFourDigitYearDate(trimmed)) {
      setText(formatIsoToDdMmYyyy(parsed));
    }
    lastCommittedIsoRef.current = parsed;
    if (parsed !== valueIso) {
      onChangeIso(parsed);
    }
  }

  function handleTextChange(rawNextText: string) {
    const nextText = autoPadDateTyping(text, rawNextText);
    setText(nextText);
    validateAndCommit(nextText, false);
  }

  function handleNativeDateChange(nextIso: string) {
    if (!nextIso) {
      setText("");
      reportError(required ? "Vui lòng nhập ngày" : null);
      if (valueIso !== "") {
        lastCommittedIsoRef.current = "";
        onChangeIso("");
      }
      return;
    }
    if (maxIso && nextIso > maxIso) {
      reportError(`Ngày không được vượt quá ${formatIsoToDdMmYyyy(maxIso)}`);
      return;
    }
    reportError(null);
    setText(formatIsoToDdMmYyyy(nextIso));
    lastCommittedIsoRef.current = nextIso;
    if (nextIso !== valueIso) {
      onChangeIso(nextIso);
    }
  }

  function openNativePicker() {
    if (disabled) {
      return;
    }
    const input = pickerRef.current;
    if (!input) {
      return;
    }
    if (typeof input.showPicker === "function") {
      input.showPicker();
    } else {
      input.focus();
      input.click();
    }
  }

  return (
    <div className="date-input-group">
      <div className="date-input-row">
        <input
          id={id}
          type="text"
          inputMode={allowAgeShorthand ? "text" : "numeric"}
          value={text}
          placeholder={placeholder}
          required={required}
          disabled={disabled}
          aria-label={ariaLabel}
          aria-invalid={errorMsg !== null}
          onChange={(e) => handleTextChange(e.target.value)}
          onBlur={() => validateAndCommit(text, true)}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              validateAndCommit(text, true);
            }
          }}
        />
        <button
          type="button"
          className="date-picker-btn"
          disabled={disabled}
          aria-label={ariaLabel ? `Chọn lịch ${ariaLabel}` : "Chọn ngày từ lịch"}
          onClick={openNativePicker}
        >
          📅
        </button>
        <input
          ref={pickerRef}
          type="date"
          tabIndex={-1}
          aria-hidden="true"
          className="date-native-hidden"
          value={valueIso}
          max={maxIso}
          disabled={disabled}
          onChange={(e) => handleNativeDateChange(e.target.value)}
        />
      </div>
      {errorMsg && (
        <div className="field-error" role="alert">
          {errorMsg}
        </div>
      )}
    </div>
  );
}
