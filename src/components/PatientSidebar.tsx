import { useEffect, useState } from "react";
import type {
  FollowupFilter,
  PatientFilter,
  PatientSummary,
  VisitDateFilter,
} from "../types";
import { formatIsoToDdMmYyyy } from "../utils/date";
import { DateInput } from "./DateInput";

export interface PatientSidebarProps {
  patients: PatientSummary[];
  selectedPatientId: number | null;
  filter: PatientFilter;
  readOnly: boolean;
  loading: boolean;
  error: string | null;
  onFilterChange: (next: PatientFilter) => void;
  onSelectPatient: (patientId: number) => void;
  onStartNewPatient: () => void;
}

const SEARCH_DEBOUNCE_MS = 150;

export function PatientSidebar({
  patients,
  selectedPatientId,
  filter,
  readOnly,
  loading,
  error,
  onFilterChange,
  onSelectPatient,
  onStartNewPatient,
}: PatientSidebarProps) {
  const [searchText, setSearchText] = useState(filter.search ?? "");
  const [specificDateError, setSpecificDateError] = useState<string | null>(
    null,
  );

  useEffect(() => {
    setSearchText(filter.search ?? "");
  }, [filter.search]);

  useEffect(() => {
    const normalized = searchText.trim() === "" ? null : searchText;
    if (normalized === (filter.search ?? null)) {
      return;
    }
    const timer = setTimeout(() => {
      onFilterChange({
        ...filter,
        search: normalized,
      });
    }, SEARCH_DEBOUNCE_MS);
    return () => clearTimeout(timer);
  }, [searchText, filter, onFilterChange]);

  const hasActiveFilter =
    Boolean(filter.search?.trim()) ||
    (filter.followupFilter !== null && filter.followupFilter !== "all") ||
    (filter.visitDateFilter !== null && filter.visitDateFilter !== "all") ||
    filter.hasNotesOnly;

  function handleClearSearch() {
    setSearchText("");
    onFilterChange({ ...filter, search: null });
  }

  function handleFollowupChange(next: FollowupFilter) {
    onFilterChange({ ...filter, followupFilter: next });
  }

  function handleVisitDateFilterChange(next: VisitDateFilter) {
    setSpecificDateError(null);
    onFilterChange({
      ...filter,
      visitDateFilter: next,
      specificVisitDate: next === "specific" ? filter.specificVisitDate : null,
    });
  }

  return (
    <aside className="sidebar">
      <div className="sidebar-controls">
        <div className="search-box">
          <input
            type="text"
            value={searchText}
            placeholder="Tìm họ tên hoặc số điện thoại..."
            aria-label="Tìm kiếm theo họ tên bệnh nhân hoặc số điện thoại"
            onChange={(e) => setSearchText(e.target.value)}
          />
          {searchText !== "" && (
            <button
              type="button"
              className="search-clear-btn"
              aria-label="Xóa từ khóa tìm kiếm"
              onClick={handleClearSearch}
            >
              ×
            </button>
          )}
        </div>

        <div className="filter-grid">
          <label className="filter-field">
            <span className="filter-label">Lịch tái khám</span>
            <select
              value={filter.followupFilter ?? "all"}
              onChange={(e) =>
                handleFollowupChange(e.target.value as FollowupFilter)
              }
            >
              <option value="all">Tất cả</option>
              <option value="today">Tái khám hôm nay</option>
              <option value="next_7_days">Sắp tái khám (7 ngày)</option>
              <option value="overdue_30d">Quá hạn tái khám (30 ngày)</option>
            </select>
          </label>

          <label className="filter-field">
            <span className="filter-label">Ngày khám</span>
            <select
              value={filter.visitDateFilter ?? "all"}
              onChange={(e) =>
                handleVisitDateFilterChange(e.target.value as VisitDateFilter)
              }
            >
              <option value="all">Tất cả</option>
              <option value="today">Khám hôm nay</option>
              <option value="last_7_days">7 ngày qua</option>
              <option value="this_month">Tháng này</option>
              <option value="specific">Chọn ngày...</option>
            </select>
          </label>
        </div>

        {filter.visitDateFilter === "specific" && (
          <div className="filter-specific-date">
            <DateInput
              valueIso={filter.specificVisitDate ?? ""}
              ariaLabel="Chọn ngày khám cần lọc"
              onChangeIso={(iso) =>
                onFilterChange({
                  ...filter,
                  specificVisitDate: iso === "" ? null : iso,
                })
              }
              onValidationError={setSpecificDateError}
            />
            {specificDateError && (
              <span className="sr-only">{specificDateError}</span>
            )}
          </div>
        )}

        <label className="checkbox-row">
          <input
            type="checkbox"
            checked={filter.hasNotesOnly}
            onChange={(e) =>
              onFilterChange({ ...filter, hasNotesOnly: e.target.checked })
            }
          />
          <span>Chỉ có lưu ý / bệnh nền</span>
        </label>

        <button
          type="button"
          className="btn btn-primary btn-block"
          disabled={readOnly}
          onClick={onStartNewPatient}
        >
          + Thêm bệnh nhân mới
        </button>

        <div className="sidebar-count">
          {loading
            ? "Đang tải danh sách..."
            : `${patients.length} bệnh nhân`}
        </div>
      </div>

      {error && (
        <div className="sidebar-error" role="alert">
          {error}
        </div>
      )}

      <div className="patient-list" role="list">
        {!loading && patients.length === 0 ? (
          <div className="sidebar-empty">
            {hasActiveFilter
              ? "Không tìm thấy bệnh nhân phù hợp với bộ lọc hiện tại."
              : "Chưa có hồ sơ bệnh nhân nào. Hãy bấm \"+ Thêm bệnh nhân mới\" để bắt đầu."}
          </div>
        ) : (
          patients.map((p) => {
            const isSelected = p.id === selectedPatientId;
            const guardianText = p.guardianName
              ? `${p.guardianRelation}: ${p.guardianName}`
              : p.guardianRelation;
            return (
              <button
                key={p.id}
                type="button"
                role="listitem"
                className={
                  isSelected ? "patient-item selected" : "patient-item"
                }
                aria-current={isSelected ? "true" : undefined}
                onClick={() => onSelectPatient(p.id)}
              >
                <div className="patient-item-top">
                  <span className="patient-item-name">{p.fullName}</span>
                  <span className="patient-item-age">{p.ageDisplay}</span>
                </div>
                <div className="patient-item-meta">
                  <span>{guardianText}</span>
                  {p.address && (
                    <>
                      <span aria-hidden="true"> • </span>
                      <span className="patient-item-address">{p.address}</span>
                    </>
                  )}
                </div>
                {p.phones.length > 0 && (
                  <div className="patient-item-meta patient-item-phones">
                    SĐT: {p.phones.join(", ")}
                  </div>
                )}
                {(p.hasNotes || p.latestFollowupDate) && (
                  <div className="patient-item-badges">
                    {p.hasNotes && (
                      <span className="mini-badge mini-badge-amber">
                        ! Bệnh nền
                      </span>
                    )}
                    {p.latestFollowupDate && (
                      <span className="mini-badge mini-badge-teal">
                        Hẹn tái khám:{" "}
                        {formatIsoToDdMmYyyy(p.latestFollowupDate)}
                      </span>
                    )}
                  </div>
                )}
              </button>
            );
          })
        )}
      </div>
    </aside>
  );
}
