import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "./api";
import { PatientHeader } from "./components/PatientHeader";
import { PatientSidebar } from "./components/PatientSidebar";
import { StorageGate } from "./components/StorageGate";
import { TopBar } from "./components/TopBar";
import { VisitList } from "./components/VisitList";
import type {
  PatientDetail,
  PatientFilter,
  PatientInput,
  PatientSummary,
  StorageStatus,
  VisitInput,
} from "./types";

const DEFAULT_FILTER: PatientFilter = {
  search: null,
  followupFilter: "all",
  visitDateFilter: "all",
  specificVisitDate: null,
  hasNotesOnly: false,
};

export default function App() {
  const [booting, setBooting] = useState(true);
  const [bootError, setBootError] = useState<string | null>(null);
  const [storageStatus, setStorageStatus] = useState<StorageStatus | null>(
    null,
  );
  const [switchingDir, setSwitchingDir] = useState(false);
  const [appBannerError, setAppBannerError] = useState<string | null>(null);

  const [filter, setFilter] = useState<PatientFilter>(DEFAULT_FILTER);
  const [patients, setPatients] = useState<PatientSummary[]>([]);
  const [listLoading, setListLoading] = useState(false);
  const [listError, setListError] = useState<string | null>(null);

  const [selectedPatientId, setSelectedPatientId] = useState<number | null>(
    null,
  );
  const [patientDetail, setPatientDetail] = useState<PatientDetail | null>(
    null,
  );
  const [detailLoading, setDetailLoading] = useState(false);
  const [detailError, setDetailError] = useState<string | null>(null);
  const [patientMode, setPatientMode] = useState<"view" | "create" | "edit">(
    "view",
  );

  const listSeqRef = useRef(0);
  const detailSeqRef = useRef(0);

  const isReady = storageStatus?.status === "ready";
  const readOnly = storageStatus?.readOnly ?? false;
  const activeDataDir = isReady ? storageStatus.dataDir : null;

  const loadPatients = useCallback(async (activeFilter: PatientFilter) => {
    const seq = ++listSeqRef.current;
    setListLoading(true);
    setListError(null);
    try {
      const rows = await api.listPatients(activeFilter);
      if (seq === listSeqRef.current) {
        setPatients(rows);
      }
      return rows;
    } catch (err) {
      if (seq === listSeqRef.current) {
        setListError(err instanceof Error ? err.message : String(err));
      }
      return null;
    } finally {
      if (seq === listSeqRef.current) {
        setListLoading(false);
      }
    }
  }, []);

  const loadPatientDetail = useCallback(async (patientId: number) => {
    const seq = ++detailSeqRef.current;
    setDetailLoading(true);
    setDetailError(null);
    try {
      const detail = await api.getPatientDetail(patientId);
      if (seq === detailSeqRef.current) {
        setPatientDetail(detail);
      }
      return detail;
    } catch (err) {
      if (seq === detailSeqRef.current) {
        setPatientDetail(null);
        setDetailError(err instanceof Error ? err.message : String(err));
      }
      return null;
    } finally {
      if (seq === detailSeqRef.current) {
        setDetailLoading(false);
      }
    }
  }, []);

  const resetWorkspaceState = useCallback(() => {
    listSeqRef.current += 1;
    detailSeqRef.current += 1;
    setFilter(DEFAULT_FILTER);
    setPatients([]);
    setListError(null);
    setSelectedPatientId(null);
    setPatientDetail(null);
    setDetailError(null);
    setPatientMode("view");
    setAppBannerError(null);
  }, []);

  const applyStorageStatus = useCallback(
    (next: StorageStatus) => {
      const prevDir = storageStatus?.status === "ready" ? storageStatus.dataDir : null;
      const prevReadOnly = storageStatus?.readOnly ?? false;
      setStorageStatus(next);
      setBootError(null);
      if (
        next.status !== "ready" ||
        next.dataDir !== prevDir ||
        next.readOnly !== prevReadOnly
      ) {
        resetWorkspaceState();
      }
    },
    [storageStatus, resetWorkspaceState],
  );

  useEffect(() => {
    let cancelled = false;
    api
      .initStorage()
      .then((status) => {
        if (!cancelled) {
          setStorageStatus(status);
        }
      })
      .catch((err) => {
        if (!cancelled) {
          setBootError(err instanceof Error ? err.message : String(err));
        }
      })
      .finally(() => {
        if (!cancelled) {
          setBooting(false);
        }
      });
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    if (!isReady) {
      return;
    }
    void loadPatients(filter);
  }, [isReady, activeDataDir, readOnly, filter, loadPatients]);

  async function handleChangeDir() {
    setSwitchingDir(true);
    setAppBannerError(null);
    try {
      const selected = await api.pickDirectory();
      if (!selected) {
        return;
      }
      const next = await api.selectDataDir(selected, "normal");
      applyStorageStatus(next);
    } catch (err) {
      setAppBannerError(err instanceof Error ? err.message : String(err));
    } finally {
      setSwitchingDir(false);
    }
  }

  function handleSelectPatient(patientId: number) {
    setSelectedPatientId(patientId);
    if (patientDetail?.id !== patientId) {
      setPatientDetail(null);
    }
    setDetailError(null);
    setPatientMode("view");
    setAppBannerError(null);
    void loadPatientDetail(patientId);
  }

  function handleStartNewPatient() {
    if (readOnly) {
      return;
    }
    setPatientMode("create");
    setAppBannerError(null);
  }

  async function handleSavePatient(input: PatientInput, editPatientId?: number) {
    if (patientMode === "create") {
      const newId = await api.createPatient(input);
      setPatientDetail(null);
      setDetailError(null);
      setSelectedPatientId(newId);
      setPatientMode("view");
      await Promise.all([loadPatients(filter), loadPatientDetail(newId)]);
      return;
    }
    const targetId = editPatientId ?? selectedPatientId;
    if (patientMode === "edit" && targetId !== null) {
      await api.updatePatient(targetId, input);
      setPatientMode("view");
      await Promise.all([loadPatients(filter), loadPatientDetail(targetId)]);
    }
  }

  async function handleDeletePatient(deletedId: number) {
    const prevIdx = patients.findIndex((p) => p.id === deletedId);
    await api.deletePatient(deletedId);

    const updated = await loadPatients(filter);
    const remaining = updated ?? patients.filter((p) => p.id !== deletedId);
    if (selectedPatientId !== deletedId) {
      return;
    }
    setPatientMode("view");

    if (remaining.length === 0) {
      detailSeqRef.current += 1;
      setSelectedPatientId(null);
      setPatientDetail(null);
      setDetailError(null);
      return;
    }

    const nextIdx =
      prevIdx >= 0 ? Math.min(prevIdx, remaining.length - 1) : 0;
    const nextId = remaining[nextIdx].id;
    setPatientDetail(null);
    setDetailError(null);
    setSelectedPatientId(nextId);
    await loadPatientDetail(nextId);
  }

  async function handleCreateVisit(input: VisitInput): Promise<number> {
    const newId = await api.createVisit(input);
    await Promise.all([
      loadPatientDetail(input.patientId),
      loadPatients(filter),
    ]);
    return newId;
  }

  async function handleUpdateVisit(visitId: number, input: VisitInput) {
    await api.updateVisit(visitId, input);
    await Promise.all([
      loadPatientDetail(input.patientId),
      loadPatients(filter),
    ]);
  }

  async function handleDeleteVisit(visitId: number) {
    if (selectedPatientId === null) {
      return;
    }
    await api.deleteVisit(visitId);
    await Promise.all([
      loadPatientDetail(selectedPatientId),
      loadPatients(filter),
    ]);
  }

  if (booting) {
    return (
      <div className="gate-screen">
        <div className="gate-card gate-loading">
          Đang khởi động Quản lý Bệnh nhân Phòng khám...
        </div>
      </div>
    );
  }

  if (bootError) {
    return (
      <StorageGate
        status={{
          status: "error",
          dataDir: null,
          readOnly: false,
          lockInfo: null,
          conflictFiles: [],
          backupWarning: null,
          errorMessage: bootError,
        }}
        onStatusChange={applyStorageStatus}
      />
    );
  }

  if (!storageStatus || storageStatus.status !== "ready") {
    return (
      <StorageGate
        status={
          storageStatus ?? {
            status: "needs_folder",
            dataDir: null,
            readOnly: false,
            lockInfo: null,
            conflictFiles: [],
            backupWarning: null,
            errorMessage: null,
          }
        }
        onStatusChange={applyStorageStatus}
      />
    );
  }

  const visiblePatientDetail =
    patientDetail && patientDetail.id === selectedPatientId
      ? patientDetail
      : null;

  return (
    <div className="app-shell">
      <TopBar
        status={storageStatus}
        switchingDir={switchingDir}
        onChangeDir={handleChangeDir}
      />

      {appBannerError && (
        <div className="app-error-banner" role="alert">
          <span>{appBannerError}</span>
          <button
            type="button"
            className="banner-dismiss-btn"
            aria-label="Đóng thông báo lỗi"
            onClick={() => setAppBannerError(null)}
          >
            ×
          </button>
        </div>
      )}

      <div className="workspace">
        <PatientSidebar
          patients={patients}
          selectedPatientId={selectedPatientId}
          filter={filter}
          readOnly={readOnly}
          loading={listLoading}
          error={listError}
          onFilterChange={setFilter}
          onSelectPatient={handleSelectPatient}
          onStartNewPatient={handleStartNewPatient}
        />

        <main className="detail-pane">
          {patientMode === "create" ? (
            <PatientHeader
              mode="create"
              patient={null}
              readOnly={readOnly}
              onStartEdit={() => undefined}
              onCancelForm={() => setPatientMode("view")}
              onSave={handleSavePatient}
              onDelete={handleDeletePatient}
            />
          ) : selectedPatientId === null ? (
            <div className="empty-workspace">
              <h2>Chào mừng đến với Quản lý Bệnh nhân Phòng khám</h2>
              <p>
                Chọn một bệnh nhân ở danh sách bên trái để xem hồ sơ và lịch sử
                các đợt khám, hoặc bấm{" "}
                <strong>+ Thêm bệnh nhân mới</strong> để tạo hồ sơ.
              </p>
            </div>
          ) : detailLoading && !visiblePatientDetail ? (
            <div className="card detail-loading">Đang tải hồ sơ bệnh nhân...</div>
          ) : detailError ? (
            <div className="card form-error-banner" role="alert">
              Không thể tải hồ sơ bệnh nhân: {detailError}
            </div>
          ) : visiblePatientDetail ? (
            <>
              <PatientHeader
                mode={patientMode}
                patient={visiblePatientDetail}
                readOnly={readOnly}
                onStartEdit={() => setPatientMode("edit")}
                onCancelForm={() => setPatientMode("view")}
                onSave={handleSavePatient}
                onDelete={handleDeletePatient}
              />
              <VisitList
                key={visiblePatientDetail.id}
                patientId={visiblePatientDetail.id}
                visits={visiblePatientDetail.visits}
                readOnly={readOnly}
                onCreateVisit={handleCreateVisit}
                onUpdateVisit={handleUpdateVisit}
                onDeleteVisit={handleDeleteVisit}
              />
            </>
          ) : null}
        </main>
      </div>
    </div>
  );
}
