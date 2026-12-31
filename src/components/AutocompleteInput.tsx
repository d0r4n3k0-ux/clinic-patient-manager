import { useEffect, useId, useRef, useState } from "react";

export interface AutocompleteInputProps {
  value: string;
  onChange: (value: string) => void;
  fetchSuggestions: (query: string) => Promise<string[]>;
  id?: string;
  placeholder?: string;
  disabled?: boolean;
  ariaLabel?: string;
  className?: string;
  inputRef?: (el: HTMLInputElement | null) => void;
  onEnterCommit?: () => void;
}

const DEBOUNCE_MS = 120;

export function AutocompleteInput({
  value,
  onChange,
  fetchSuggestions,
  id,
  placeholder,
  disabled = false,
  ariaLabel,
  className,
  inputRef,
  onEnterCommit,
}: AutocompleteInputProps) {
  const generatedId = useId();
  const inputId = id ?? generatedId;
  const listboxId = `${inputId}-listbox`;

  const [suggestions, setSuggestions] = useState<string[]>([]);
  const [isOpen, setIsOpen] = useState(false);
  const [activeIndex, setActiveIndex] = useState(-1);

  const isFocusedRef = useRef(false);
  const requestSeqRef = useRef(0);
  const timerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const fetchRef = useRef(fetchSuggestions);
  fetchRef.current = fetchSuggestions;

  function clearPendingTimer() {
    if (timerRef.current !== null) {
      clearTimeout(timerRef.current);
      timerRef.current = null;
    }
  }

  useEffect(() => {
    return () => {
      clearPendingTimer();
      requestSeqRef.current += 1;
    };
  }, []);

  function scheduleFetch(query: string) {
    clearPendingTimer();
    const seq = ++requestSeqRef.current;

    timerRef.current = setTimeout(async () => {
      try {
        const results = await fetchRef.current(query);
        if (seq !== requestSeqRef.current || !isFocusedRef.current) {
          return;
        }
        setSuggestions(results);
        setActiveIndex(-1);
        setIsOpen(results.length > 0);
      } catch {
        if (seq !== requestSeqRef.current) {
          return;
        }
        setSuggestions([]);
        setActiveIndex(-1);
        setIsOpen(false);
      }
    }, DEBOUNCE_MS);
  }

  function selectItem(selected: string) {
    clearPendingTimer();
    requestSeqRef.current += 1;
    // Clinical safety: only update this input's own value, never other fields.
    onChange(selected);
    setSuggestions([]);
    setActiveIndex(-1);
    setIsOpen(false);
  }

  function handleKeyDown(e: React.KeyboardEvent<HTMLInputElement>) {
    if (e.key === "Enter" && e.shiftKey) {
      // Let Shift+Enter bubble up to form-level save shortcut.
      setIsOpen(false);
      setActiveIndex(-1);
      return;
    }

    if (!isOpen || suggestions.length === 0) {
      if (e.key === "ArrowDown" && suggestions.length > 0) {
        e.preventDefault();
        setIsOpen(true);
        setActiveIndex(0);
      } else if (
        e.key === "Enter" &&
        !e.ctrlKey &&
        !e.altKey &&
        !e.metaKey &&
        onEnterCommit
      ) {
        e.preventDefault();
        clearPendingTimer();
        requestSeqRef.current += 1;
        onEnterCommit();
      }
      return;
    }

    switch (e.key) {
      case "ArrowDown":
        e.preventDefault();
        setActiveIndex((prev) =>
          prev < suggestions.length - 1 ? prev + 1 : 0,
        );
        break;
      case "ArrowUp":
        e.preventDefault();
        setActiveIndex((prev) =>
          prev > 0 ? prev - 1 : suggestions.length - 1,
        );
        break;
      case "Enter":
        if (activeIndex >= 0 && activeIndex < suggestions.length) {
          e.preventDefault();
          selectItem(suggestions[activeIndex]);
        } else if (!e.ctrlKey && !e.altKey && !e.metaKey && onEnterCommit) {
          e.preventDefault();
          clearPendingTimer();
          requestSeqRef.current += 1;
          setIsOpen(false);
          setActiveIndex(-1);
          onEnterCommit();
        }
        break;
      case "Escape":
        e.preventDefault();
        setIsOpen(false);
        setActiveIndex(-1);
        break;
    }
  }

  return (
    <div className="autocomplete-wrapper">
      <input
        ref={inputRef}
        id={inputId}
        type="text"
        className={className}
        value={value}
        placeholder={placeholder}
        disabled={disabled}
        aria-label={ariaLabel}
        role="combobox"
        aria-autocomplete="list"
        aria-expanded={isOpen}
        aria-controls={isOpen ? listboxId : undefined}
        aria-activedescendant={
          isOpen && activeIndex >= 0
            ? `${listboxId}-option-${activeIndex}`
            : undefined
        }
        onFocus={() => {
          isFocusedRef.current = true;
          scheduleFetch(value);
        }}
        onChange={(e) => {
          const next = e.target.value;
          onChange(next);
          if (isFocusedRef.current) {
            scheduleFetch(next);
          }
        }}
        onBlur={() => {
          isFocusedRef.current = false;
          clearPendingTimer();
          requestSeqRef.current += 1;
          setIsOpen(false);
          setActiveIndex(-1);
        }}
        onKeyDown={handleKeyDown}
      />
      {isOpen && suggestions.length > 0 && (
        <ul id={listboxId} role="listbox" className="autocomplete-list">
          {suggestions.map((item, idx) => (
            <li
              key={item}
              id={`${listboxId}-option-${idx}`}
              role="option"
              aria-selected={idx === activeIndex}
              className={
                idx === activeIndex
                  ? "autocomplete-item active"
                  : "autocomplete-item"
              }
              onMouseDown={(e) => {
                e.preventDefault();
                selectItem(item);
              }}
            >
              {item}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
