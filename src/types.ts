export const GUARDIAN_RELATIONS = [
  "Ba",
  "Mẹ",
  "Anh",
  "Chị",
  "Ông",
  "Bà",
  "Cô",
  "Chưa xác định",
] as const;

export type GuardianRelation = (typeof GUARDIAN_RELATIONS)[number];

export type StorageOpenMode = "normal" | "read_only" | "force";
export type FollowupFilter = "all" | "today" | "next_7_days" | "overdue_30d";
export type VisitDateFilter =
  | "all"
  | "today"
  | "last_7_days"
  | "this_month"
  | "specific";
export type VisitType = "new" | "followup";

export interface LockInfo {
  computerName: string;
  pid: number;
  openedAt: string;
}

export interface StorageStatus {
  status: "needs_folder" | "locked" | "ready" | "error";
  dataDir: string | null;
  readOnly: boolean;
  lockInfo: LockInfo | null;
  conflictFiles: string[];
  backupWarning: string | null;
  errorMessage: string | null;
}

export interface AgeInfo {
  display: string;
  totalMonths: number;
  totalDays: number;
}

export interface PatientInput {
  fullName: string;
  dob: string;
  address: string;
  guardianName: string;
  guardianRelation: GuardianRelation;
  phones: string[];
  notes: string;
}

export const MEDICATION_FORMS = ["TP", "gói", "viên", "ống", "siro"] as const;
export type MedicationForm = (typeof MEDICATION_FORMS)[number];

export interface MedicationItem {
  drugName: string;
  dosage: string;
  form: MedicationForm;
}

export interface VisitInput {
  patientId: number;
  visitDate: string;
  visitType: VisitType;
  weightKg: number | null;
  diagnosis: string;
  treatmentDays: number | null;
  followupDate: string | null;
  medications: MedicationItem[];
}

export interface PatientFilter {
  search: string | null;
  followupFilter: FollowupFilter | null;
  visitDateFilter: VisitDateFilter | null;
  specificVisitDate: string | null;
  hasNotesOnly: boolean;
}

export interface PatientSummary {
  id: number;
  fullName: string;
  dob: string;
  ageDisplay: string;
  address: string;
  guardianName: string;
  guardianRelation: string;
  phones: string[];
  hasNotes: boolean;
  latestVisitDate: string | null;
  latestFollowupDate: string | null;
  latestWeightKg: number | null;
}

export interface VisitDetail {
  id: number;
  patientId: number;
  visitDate: string;
  visitType: VisitType;
  ageAtVisit: string;
  weightKg: number | null;
  diagnosis: string;
  treatmentDays: number | null;
  followupDate: string | null;
  medications: MedicationItem[];
}

export interface PatientDetail {
  id: number;
  fullName: string;
  dob: string;
  ageDisplay: string;
  address: string;
  guardianName: string;
  guardianRelation: string;
  phones: string[];
  notes: string;
  latestWeightKg: number | null;
  latestWeightDate: string | null;
  visits: VisitDetail[];
}

export interface MergePatientItem {
  fullName: string;
  dob: string;
  visitCount: number;
}

export interface MergePatientUpdate {
  fullName: string;
  dob: string;
  conflictUpdatedAt: string;
  mainUpdatedAt: string;
}

export interface MergeVisitItem {
  patientName: string;
  visitDate: string;
  diagnosis: string;
}

export interface MergeVisitUpdate {
  patientName: string;
  visitDate: string;
  diagnosis: string;
  conflictUpdatedAt: string;
  mainUpdatedAt: string;
}

export interface ConflictMergePreview {
  conflictFilename: string;
  newPatients: MergePatientItem[];
  updatedPatients: MergePatientUpdate[];
  newVisits: MergeVisitItem[];
  updatedVisits: MergeVisitUpdate[];
  unchangedOrOlderCount: number;
}

export interface ConflictMergeResult {
  conflictFilename: string;
  addedPatients: number;
  updatedPatients: number;
  addedVisits: number;
  updatedVisits: number;
  backupFile: string;
  archivedConflictFile: string;
  remainingConflicts: string[];
}
