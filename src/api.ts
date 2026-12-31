import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  AgeInfo,
  ConflictMergePreview,
  ConflictMergeResult,
  PatientDetail,
  PatientFilter,
  PatientInput,
  PatientSummary,
  StorageOpenMode,
  StorageStatus,
  VisitInput,
} from "./types";

async function pickDirectory(): Promise<string | null> {
  const selected = await open({
    directory: true,
    multiple: false,
    title: "Chọn thư mục dữ liệu phòng khám (OneDrive)",
  });
  return typeof selected === "string" ? selected : null;
}

function initStorage(): Promise<StorageStatus> {
  return invoke<StorageStatus>("init_storage");
}

function selectDataDir(
  dirPath: string,
  mode: StorageOpenMode,
): Promise<StorageStatus> {
  return invoke<StorageStatus>("select_data_dir", { dirPath, mode });
}

function getStorageStatus(): Promise<StorageStatus> {
  return invoke<StorageStatus>("get_storage_status");
}

function listPatients(filter: PatientFilter): Promise<PatientSummary[]> {
  return invoke<PatientSummary[]>("list_patients", { filter });
}

function getPatientDetail(patientId: number): Promise<PatientDetail> {
  return invoke<PatientDetail>("get_patient_detail", { patientId });
}

function createPatient(input: PatientInput): Promise<number> {
  return invoke<number>("create_patient", { input });
}

function updatePatient(patientId: number, input: PatientInput): Promise<void> {
  return invoke<void>("update_patient", { patientId, input });
}

function deletePatient(patientId: number): Promise<void> {
  return invoke<void>("delete_patient", { patientId });
}

function createVisit(input: VisitInput): Promise<number> {
  return invoke<number>("create_visit", { input });
}

function updateVisit(visitId: number, input: VisitInput): Promise<void> {
  return invoke<void>("update_visit", { visitId, input });
}

function deleteVisit(visitId: number): Promise<void> {
  return invoke<void>("delete_visit", { visitId });
}

function suggestAddresses(query: string): Promise<string[]> {
  return invoke<string[]>("suggest_addresses", { query });
}

function suggestDrugs(query: string): Promise<string[]> {
  return invoke<string[]>("suggest_drugs", { query });
}

function previewAge(
  dob: string,
  referenceDate: string | null = null,
): Promise<AgeInfo> {
  return invoke<AgeInfo>("preview_age", { dob, referenceDate });
}

function previewConflictMerge(
  conflictFilename: string,
): Promise<ConflictMergePreview> {
  return invoke<ConflictMergePreview>("preview_conflict_merge", {
    conflictFilename,
  });
}

function applyConflictMerge(
  conflictFilename: string,
): Promise<ConflictMergeResult> {
  return invoke<ConflictMergeResult>("apply_conflict_merge", {
    conflictFilename,
  });
}

export const api = {
  pickDirectory,
  initStorage,
  selectDataDir,
  getStorageStatus,
  listPatients,
  getPatientDetail,
  createPatient,
  updatePatient,
  deletePatient,
  createVisit,
  updateVisit,
  deleteVisit,
  suggestAddresses,
  suggestDrugs,
  previewAge,
  previewConflictMerge,
  applyConflictMerge,
};
