import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import {
  getMockSnapshot,
  getMockDashboard,
  getMockBattles,
  getMockInventory,
  getMockOverlay,
} from "./mockData";
import {
  AppSnapshotDto,
  DashboardDto,
  BattleRecord,
  ItemStatDto,
  ResourceSummaryDto,
  MaterialsSummaryDto,
  ApBottlesSummaryDto,
  OverlayPayloadDto,
  OverlayConfig,
  CloudStatusDto,
  FilterMode,
  DateFilterPreset,
  SpeedupUnit,
  AppLanguage,
  AppTheme,
  CloseBehavior,
  LbFitMode,
  LbBundleSummary,
  LbSpriteMeta,
  LbTextAssetContent,
  LbMeshData,
  LbStagedPreview,
  LbRepackResult,
  LbFileEntry,
  LbBatchProgress,
  LbBatchResult,
} from "../types";

export const isTauri = () => {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
};

export async function getInitialState(): Promise<AppSnapshotDto> {
  if (!isTauri()) {
    return getMockSnapshot();
  }
  return await invoke<AppSnapshotDto>("get_initial_state");
}

export async function setFilterState(
  mode: FilterMode,
  datePreset: DateFilterPreset,
  dateFrom: string,
  dateTo: string,
  accountUid?: string,
  speedupUnit?: SpeedupUnit
): Promise<DashboardDto> {
  if (!isTauri()) return getMockDashboard();
  return await invoke<DashboardDto>("set_filter_state", {
    mode,
    datePreset,
    dateFrom,
    dateTo,
    accountUid: accountUid || null,
    speedupUnit: speedupUnit || null,
  });
}

export async function setPreferences(
  theme: AppTheme,
  language: AppLanguage,
  closeBehavior: CloseBehavior
): Promise<void> {
  if (!isTauri()) return;
  await invoke("set_preferences", { theme, language, closeBehavior });
}

export async function getDashboardData(): Promise<DashboardDto> {
  if (!isTauri()) return getMockDashboard();
  return await invoke<DashboardDto>("get_dashboard_data");
}

export async function queryBattles(
  search: string,
  sortCol?: string,
  sortDir?: "asc" | "desc"
): Promise<BattleRecord[]> {
  if (!isTauri()) return getMockBattles();
  return await invoke<BattleRecord[]>("query_battles", {
    search,
    sortCol: sortCol || null,
    sortDir: sortDir || null,
  });
}

export async function queryInventory(
  search: string,
  category: string,
  sortCol?: string,
  sortDir?: "asc" | "desc"
): Promise<{
  items: ItemStatDto[];
  resources: ResourceSummaryDto;
  materials: MaterialsSummaryDto;
  apBottles: ApBottlesSummaryDto;
}> {
  if (!isTauri()) return getMockInventory();
  return await invoke<{
    items: ItemStatDto[];
    resources: ResourceSummaryDto;
    materials: MaterialsSummaryDto;
    apBottles: ApBottlesSummaryDto;
  }>("query_inventory", {
    search,
    category,
    sortCol: sortCol || null,
    sortDir: sortDir || null,
  });
}

export async function triggerRescan(): Promise<void> {
  if (!isTauri()) return;
  await invoke("trigger_rescan");
}

export async function triggerForceRescan(): Promise<void> {
  if (!isTauri()) return;
  await invoke("trigger_force_rescan");
}

export async function setAutoScan(enabled: boolean): Promise<boolean> {
  if (!isTauri()) return enabled;
  return await invoke<boolean>("set_auto_scan", { enabled });
}

export async function toggleWatcherPause(): Promise<boolean> {
  if (!isTauri()) return true;
  return await invoke<boolean>("toggle_watcher_pause");
}

export async function pickMailDirectory(): Promise<string | null> {
  if (!isTauri()) return null;
  return await invoke<string | null>("pick_mail_directory");
}

export async function setMailDirectory(path: string): Promise<void> {
  if (!isTauri()) return;
  await invoke("set_mail_directory", { path });
}

export async function resetDefaultMailDirectory(): Promise<string> {
  if (!isTauri()) return "C:\\Program Files (x86)\\Rise of Kingdoms\\Rise of Kingdoms Game\\save\\mailcache";
  return await invoke<string>("reset_default_mail_directory");
}

export async function openDirectory(kind: "mailcache" | "vault" | "exe"): Promise<void> {
  if (!isTauri()) return;
  await invoke("open_directory", { kind });
}

export async function setMainAccounts(uids: string[]): Promise<void> {
  if (!isTauri()) return;
  await invoke("set_main_accounts", { uids });
}

export async function setIgnoreNonMainReports(enabled: boolean): Promise<boolean> {
  if (!isTauri()) return enabled;
  return await invoke<boolean>("set_ignore_non_main_reports", { enabled });
}

export async function deleteSecondaryRecords(): Promise<number> {
  if (!isTauri()) return 0;
  return await invoke<number>("delete_secondary_records");
}

export async function exportActiveData(format: "csv" | "json"): Promise<string | null> {
  if (!isTauri()) return "test_export." + format;
  return await invoke<string | null>("export_active_data", { format });
}

export async function getClipboardSummary(): Promise<string> {
  if (!isTauri()) return "RoK Loot Summary";
  return await invoke<string>("get_clipboard_summary");
}

export async function exportVaultBackup(): Promise<string | null> {
  if (!isTauri()) return "rok_vault_backup.json";
  return await invoke<string | null>("export_vault_backup");
}

export async function importVaultBackup(): Promise<number | null> {
  if (!isTauri()) return 0;
  return await invoke<number | null>("import_vault_backup");
}

export async function cleanBinaryVault(): Promise<{ deleted_files: number; freed_bytes: number }> {
  if (!isTauri()) return { deleted_files: 0, freed_bytes: 0 };
  return await invoke<{ deleted_files: number; freed_bytes: number }>("clean_binary_vault");
}

export async function getOverlayState(): Promise<OverlayPayloadDto> {
  if (!isTauri()) return getMockOverlay();
  return await invoke<OverlayPayloadDto>("get_overlay_state");
}

export async function updateOverlayConfig(config: Partial<OverlayConfig>): Promise<void> {
  if (!isTauri()) return;
  await invoke("update_overlay_config", { config });
}

export async function getCloudStatus(): Promise<CloudStatusDto> {
  if (!isTauri()) {
    return {
      logged_in: false,
      pending_count: 0,
      is_syncing: false,
      is_restoring: false,
      auto_sync: true,
      backup_interval_minutes: 30,
      backup_on_exit: true,
      stay_login: true,
      login_in_progress: false,
    };
  }
  return await invoke<CloudStatusDto>("get_cloud_status");
}

export async function startGoogleLogin(): Promise<void> {
  if (!isTauri()) return;
  await invoke("start_google_login");
}

export async function cancelGoogleLogin(): Promise<void> {
  if (!isTauri()) return;
  await invoke("cancel_google_login");
}

export async function cloudLogout(): Promise<void> {
  if (!isTauri()) return;
  await invoke("cloud_logout");
}

export async function triggerCloudPush(): Promise<void> {
  if (!isTauri()) return;
  await invoke("trigger_cloud_push");
}

export async function triggerCloudPull(): Promise<void> {
  if (!isTauri()) return;
  await invoke("trigger_cloud_pull");
}

export async function setCloudAutoSync(enabled: boolean): Promise<void> {
  if (!isTauri()) return;
  await invoke("set_cloud_auto_sync", { enabled });
}

export async function setCloudConfig(opts: {
  autoBackup?: boolean;
  backupIntervalMinutes?: number;
  backupOnExit?: boolean;
  stayLogin?: boolean;
}): Promise<void> {
  if (!isTauri()) return;
  await invoke("set_cloud_config", {
    autoBackup: opts.autoBackup ?? null,
    backupIntervalMinutes: opts.backupIntervalMinutes ?? null,
    backupOnExit: opts.backupOnExit ?? null,
    stayLogin: opts.stayLogin ?? null,
  });
}

export async function setAutostart(enabled: boolean, minimized?: boolean): Promise<boolean> {
  if (!isTauri()) return enabled;
  return await invoke<boolean>("set_autostart", {
    enabled,
    minimized: minimized ?? null,
  });
}

export async function windowMinimizeToTray(): Promise<void> {
  if (!isTauri()) return;
  await invoke("window_minimize_to_tray");
}

export async function windowMinimize(): Promise<void> {
  if (!isTauri()) return;
  await invoke("window_minimize");
}

export async function windowMaximize(): Promise<void> {
  if (!isTauri()) return;
  await invoke("window_maximize");
}

export async function windowClose(): Promise<void> {
  if (!isTauri()) return;
  await invoke("window_close");
}

export function onWatcherUpdated(callback: () => void): Promise<UnlistenFn> {
  if (!isTauri()) return Promise.resolve(() => {});
  return listen("watcher://updated", callback);
}

export function onWatcherStatus(
  callback: (payload: { status: string; is_watching: boolean; is_scanning?: boolean }) => void
): Promise<UnlistenFn> {
  if (!isTauri()) return Promise.resolve(() => {});
  return listen<{ status: string; is_watching: boolean; is_scanning?: boolean }>(
    "watcher://status",
    (e) => callback(e.payload)
  );
}

export function onWatcherLog(callback: (logLine: string) => void): Promise<UnlistenFn> {
  if (!isTauri()) return Promise.resolve(() => {});
  return listen<string>("watcher://log", (e) => callback(e.payload));
}

export function onCloudUpdated(callback: (status: CloudStatusDto) => void): Promise<UnlistenFn> {
  if (!isTauri()) return Promise.resolve(() => {});
  return listen<CloudStatusDto>("cloud://updated", (e) => callback(e.payload));
}

export interface CloudOperationResult {
  success: boolean;
  count: number;
  error?: string | null;
}

export function onCloudPushResult(callback: (res: CloudOperationResult) => void): Promise<UnlistenFn> {
  if (!isTauri()) return Promise.resolve(() => {});
  return listen<CloudOperationResult>("cloud://push-result", (e) => callback(e.payload));
}

export function onCloudPullResult(callback: (res: CloudOperationResult) => void): Promise<UnlistenFn> {
  if (!isTauri()) return Promise.resolve(() => {});
  return listen<CloudOperationResult>("cloud://pull-result", (e) => callback(e.payload));
}

export function onOverlayUpdated(callback: (payload: OverlayPayloadDto) => void): Promise<UnlistenFn> {
  if (!isTauri()) return Promise.resolve(() => {});
  return listen<OverlayPayloadDto>("overlay://updated", (e) => callback(e.payload));
}

export async function updateHealingConfig(
  healingSpeedBonus?: number,
  allianceHelpsCount?: number,
  vipLevel?: number
): Promise<AppSnapshotDto> {
  if (!isTauri()) return getMockSnapshot();
  return await invoke<AppSnapshotDto>("update_healing_config", {
    healingSpeedBonus: healingSpeedBonus !== undefined ? healingSpeedBonus : null,
    allianceHelpsCount: allianceHelpsCount !== undefined ? allianceHelpsCount : null,
    vipLevel: vipLevel !== undefined ? vipLevel : null,
  });
}

export async function checkForUpdates(): Promise<import("../types").UpdateInfo> {
  if (!isTauri()) {
    return {
      current_version: "2.21.0",
      latest_version: "2.21.0",
      has_update: false,
      release_notes: "Mock release notes",
      release_name: "v2.21.0",
      published_at: "2026-11-23",
      is_installer: false,
    };
  }
  return await invoke<import("../types").UpdateInfo>("check_for_updates");
}

export async function downloadAndInstallUpdate(
  downloadUrl: string,
  isInstaller: boolean,
  sha256Url?: string | null,
  assetName?: string | null
): Promise<void> {
  if (!isTauri()) return;
  await invoke("download_and_install_update", {
    downloadUrl,
    isInstaller,
    sha256Url,
    assetName,
  });
}

export function onUpdateProgress(
  callback: (progress: import("../types").UpdateProgress) => void
): Promise<UnlistenFn> {
  if (!isTauri()) return Promise.resolve(() => {});
  return listen<import("../types").UpdateProgress>("updater://progress", (e) =>
    callback(e.payload)
  );
}

// ============================================================================
// LB Studio IPC API
// ============================================================================

export async function lbPickFile(): Promise<string | null> {
  if (!isTauri()) return null;
  return await invoke<string | null>("lb_pick_file");
}

export async function lbPickImage(): Promise<string | null> {
  if (!isTauri()) return null;
  return await invoke<string | null>("lb_pick_image");
}

export async function lbPickSavePng(defaultName: string): Promise<string | null> {
  if (!isTauri()) return null;
  return await invoke<string | null>("lb_pick_save_png", { defaultName });
}

export async function lbPickSaveLb(defaultName: string): Promise<string | null> {
  if (!isTauri()) return null;
  return await invoke<string | null>("lb_pick_save_lb", { defaultName });
}

export async function lbPickFolder(): Promise<string | null> {
  if (!isTauri()) return null;
  return await invoke<string | null>("lb_pick_folder");
}

export async function lbClose(): Promise<void> {
  if (!isTauri()) return;
  await invoke<void>("lb_close");
}

export async function lbOpenFile(path: string): Promise<LbBundleSummary> {
  if (!isTauri()) {
    throw new Error("LB Studio requires the desktop Tauri runtime.");
  }
  return await invoke<LbBundleSummary>("lb_open_file", { path });
}

export async function lbGetTextureDataUrl(pathId: string): Promise<string> {
  if (!isTauri()) {
    throw new Error("LB Studio requires the desktop Tauri runtime.");
  }
  return await invoke<string>("lb_get_texture_data_url", { pathId });
}

export async function lbGetMeshData(pathId: string): Promise<LbMeshData> {
  if (!isTauri()) {
    throw new Error("LB Studio requires the desktop Tauri runtime.");
  }
  return await invoke<LbMeshData>("lb_get_mesh_data", { pathId });
}

export async function lbStageDeleteMeshes(pathIds: string[]): Promise<string[]> {
  if (!isTauri()) {
    throw new Error("LB Studio requires the desktop Tauri runtime.");
  }
  return await invoke<string[]>("lb_stage_delete_meshes", { pathIds });
}

export async function lbRevertDeletedMeshes(pathIds: string[]): Promise<string[]> {
  if (!isTauri()) {
    throw new Error("LB Studio requires the desktop Tauri runtime.");
  }
  return await invoke<string[]>("lb_revert_deleted_meshes", { pathIds });
}

export async function lbHasBackup(path: string): Promise<boolean> {
  if (!isTauri()) return false;
  return await invoke<boolean>("lb_has_backup", { path });
}

export async function lbRestoreBackup(path: string): Promise<string> {
  if (!isTauri()) {
    throw new Error("LB Studio requires the desktop Tauri runtime.");
  }
  return await invoke<string>("lb_restore_backup", { path });
}

export async function lbStageSpriteReplacement(
  spriteId: string,
  customImagePath: string,
  fitMode: LbFitMode
): Promise<LbStagedPreview> {
  if (!isTauri()) {
    throw new Error("LB Studio requires the desktop Tauri runtime.");
  }
  return await invoke<LbStagedPreview>("lb_stage_sprite_replacement", {
    spriteId,
    customImagePath,
    fitMode,
  });
}

export async function lbStageTextureReplacement(
  textureId: string,
  customImagePath: string,
  fitMode: LbFitMode
): Promise<LbStagedPreview> {
  if (!isTauri()) {
    throw new Error("LB Studio requires the desktop Tauri runtime.");
  }
  return await invoke<LbStagedPreview>("lb_stage_texture_replacement", {
    textureId,
    customImagePath,
    fitMode,
  });
}

export async function lbStageDeleteSprite(spriteId: string): Promise<LbStagedPreview> {
  if (!isTauri()) {
    throw new Error("LB Studio requires the desktop Tauri runtime.");
  }
  return await invoke<LbStagedPreview>("lb_stage_delete_sprite", { spriteId });
}

export async function lbRevertStaged(id: string, textureId: string): Promise<string> {
  if (!isTauri()) {
    throw new Error("LB Studio requires the desktop Tauri runtime.");
  }
  return await invoke<string>("lb_revert_staged", { id, textureId });
}

export async function lbSliceTexture(
  textureId: string,
  mode: "islands" | "grid" | "clear",
  cols = 4,
  rows = 4
): Promise<LbSpriteMeta[]> {
  if (!isTauri()) {
    throw new Error("LB Studio requires the desktop Tauri runtime.");
  }
  return await invoke<LbSpriteMeta[]>("lb_slice_texture", {
    textureId,
    mode,
    cols,
    rows,
  });
}

export async function lbRenameSprite(
  spriteId: string,
  newName: string
): Promise<LbSpriteMeta> {
  if (!isTauri()) {
    throw new Error("LB Studio requires the desktop Tauri runtime.");
  }
  return await invoke<LbSpriteMeta>("lb_rename_sprite", { spriteId, newName });
}

export async function lbExportSelectedSprites(
  spriteIds: string[],
  outDir: string
): Promise<number> {
  if (!isTauri()) {
    throw new Error("LB Studio requires the desktop Tauri runtime.");
  }
  return await invoke<number>("lb_export_selected_sprites", { spriteIds, outDir });
}

export async function lbStageMaterialProp(
  pathId: string,
  offset: number,
  values: number[]
): Promise<void> {
  if (!isTauri()) {
    throw new Error("LB Studio requires the desktop Tauri runtime.");
  }
  await invoke("lb_stage_material_prop", { pathId, offset, values });
}

export async function lbRevertMaterial(pathId: string): Promise<void> {
  if (!isTauri()) {
    throw new Error("LB Studio requires the desktop Tauri runtime.");
  }
  await invoke("lb_revert_material", { pathId });
}

export async function lbPickAnyFile(): Promise<string | null> {
  if (!isTauri()) return null;
  return await invoke<string | null>("lb_pick_any_file");
}

export async function lbPickSaveAnyFile(defaultName: string): Promise<string | null> {
  if (!isTauri()) return null;
  return await invoke<string | null>("lb_pick_save_any_file", { defaultName });
}

export async function lbGetTextAssetContent(pathId: string): Promise<LbTextAssetContent> {
  if (!isTauri()) {
    throw new Error("LB Studio requires the desktop Tauri runtime.");
  }
  return await invoke<LbTextAssetContent>("lb_get_text_asset_content", { pathId });
}

export async function lbStageTextAsset(pathId: string, text: string): Promise<number> {
  if (!isTauri()) {
    throw new Error("LB Studio requires the desktop Tauri runtime.");
  }
  return await invoke<number>("lb_stage_text_asset", { pathId, text });
}

export async function lbStageTextAssetFile(pathId: string, filePath: string): Promise<number> {
  if (!isTauri()) {
    throw new Error("LB Studio requires the desktop Tauri runtime.");
  }
  return await invoke<number>("lb_stage_text_asset_file", { pathId, filePath });
}

export async function lbRevertTextAsset(pathId: string): Promise<void> {
  if (!isTauri()) {
    throw new Error("LB Studio requires the desktop Tauri runtime.");
  }
  await invoke("lb_revert_text_asset", { pathId });
}

export async function lbExportTextAsset(pathId: string, outPath: string): Promise<void> {
  if (!isTauri()) {
    throw new Error("LB Studio requires the desktop Tauri runtime.");
  }
  await invoke("lb_export_text_asset", { pathId, outPath });
}

export async function lbStageSkelEdits(
  pathId: string,
  edits: Array<[number, number]>
): Promise<number> {
  if (!isTauri()) {
    throw new Error("LB Studio requires the desktop Tauri runtime.");
  }
  return await invoke<number>("lb_stage_skel_edits", { pathId, edits });
}

export async function lbExportPng(
  kind: "sprite" | "texture",
  id: string,
  outPath: string
): Promise<void> {
  if (!isTauri()) {
    throw new Error("LB Studio requires the desktop Tauri runtime.");
  }
  await invoke("lb_export_png", { kind, id, outPath });
}

export async function lbRepack(outPath: string, backup: boolean): Promise<LbRepackResult> {
  if (!isTauri()) {
    throw new Error("LB Studio requires the desktop Tauri runtime.");
  }
  return await invoke<LbRepackResult>("lb_repack", { outPath, backup });
}

export async function lbScanFolder(folder: string): Promise<LbFileEntry[]> {
  if (!isTauri()) return [];
  return await invoke<LbFileEntry[]>("lb_scan_folder", { folder });
}

export async function lbBatchExtract(
  files: string[],
  outDir: string,
  jobs: number,
  cleanRaw: boolean
): Promise<LbBatchResult> {
  if (!isTauri()) {
    throw new Error("LB Studio requires the desktop Tauri runtime.");
  }
  return await invoke<LbBatchResult>("lb_batch_extract", {
    files,
    outDir,
    jobs,
    cleanRaw,
  });
}

export function onLbBatchProgress(
  callback: (progress: LbBatchProgress) => void
): Promise<UnlistenFn> {
  if (!isTauri()) return Promise.resolve(() => {});
  return listen<LbBatchProgress>("lb-batch-progress", (e) => callback(e.payload));
}


