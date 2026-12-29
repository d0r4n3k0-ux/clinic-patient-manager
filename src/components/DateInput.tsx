import { useEffect, useRef, useState } from "react";
import { formatIsoToDdMmYyyy, parseDdMmYyyy } from "../utils/date";

export interface DateInputProps {
  valueIso: string;
  onChangeIso: (iso: string) => void;
  maxIso?: string;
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
  const onValidationErrorRef = useRef(onValidationError);
  onValidationErrorRef.current = onValidationError;

  function reportError(msg: string | null) {
    setErrorMsg(msg);
    onValidationErrorRef.current?.(msg);
  }

  useEffect(() => {
    setText(formatIsoToDdMmYyyy(valueIso));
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
        onChangeIso("");
      }
      return;
    }

    const parsed = parseDdMmYyyy(trimmed);
    if (!parsed) {
      if (isBlur) {
        reportError("Ngày không hợp lệ (định dạng dd/mm/yyyy)");
      } else if (/^\d{8}$/.test(trimmed) || /^\d{2}\/\d{2}\/\d{4}$/.test(trimmed)) {
        reportError("Ngày không tồn tại trên lịch");
      } else {
        setErrorMsg(null);
        onValidationErrorRef.current?.("Ngày không hợp lệ (định dạng dd/mm/yyyy)");
      }
      return;
    }

    if (maxIso && parsed > maxIso) {
      reportError(`Ngày không được vượt quá ${formatIsoToDdMmYyyy(maxIso)}`);
      return;
    }

    reportError(null);
    setText(formatIsoToDdMmYyyy(parsed));
    if (parsed !== valueIso) {
      onChangeIso(parsed);
    }
  }

  function handleTextChange(nextText: string) {
    setText(nextText);
    validateAndCommit(nextText, false);
  }

  function handleNativeDateChange(nextIso: string) {
    if (!nextIso) {
      setText("");
      reportError(required ? "Vui lòng nhập ngày" : null);
      if (valueIso !== "") {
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
          inputMode="numeric"
          value={text}
          placeholder={placeholder}
          required={required}
          disabled={disabled}
          aria-label={ariaLabel}
          aria-invalid={errorMsg !== null}
          onChange={(e) => handleTextChange(e.target.value)}
          onBlur={() => validateAndCommit(text, true)}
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
