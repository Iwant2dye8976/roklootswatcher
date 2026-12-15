import React, { useState, useEffect, useRef } from "react";
import {
  Folder,
  FolderOpen,
  RotateCcw,
  RefreshCw,
  Sliders,
  Cloud,
  Terminal,
  Trash2,
  LogIn,
  LogOut,
  Loader2,
  ArrowUpCircle,
  ArrowDownCircle,
  Power,
  Users,
  Plus,
  X,
  Database,
  Download,
  Upload,
  Sparkles,
  Check,
  AlertCircle,
  Activity,
  ChevronDown,
  ChevronRight,
} from "lucide-react";
import { useAppStore } from "../../store/appStore";
import { useConfirm } from "../../components/ConfirmDialog";
import { useI18n } from "../../i18n";
import { FilterMode } from "../../types";
import * as api from "../../api/tauri";
import { normalizeUid } from "./overlaySettingsHelpers";
import { OverlaySettingsSection } from "./OverlaySettingsSection";

export const SettingsView: React.FC = () => {
  const {
    snapshot,
    language,
    closeBehavior,
    setCloseBehaviorPref,
    consoleLogs,
    clearLogs,
    addToast,
    refreshSnapshot,
    refreshDashboard,
    checkingUpdate,
    isUpdating,
    checkForUpdates,
  } = useAppStore();
  const { t } = useI18n(language);
  const { confirm } = useConfirm();

  const [mailPath, setMailPath] = useState(snapshot?.mail_dir || "");
  const [autoScan, setAutoScan] = useState(snapshot?.auto_scan ?? true);
  const [autostart, setAutostart] = useState(snapshot?.autostart ?? false);
  const [autostartMinimized, setAutostartMinimized] = useState(
    snapshot?.autostart_minimized ?? true
  );
  const [mainUids, setMainUids] = useState<string[]>(
    snapshot?.main_account_uids || []
  );
  const [newUidInput, setNewUidInput] = useState("");
  const [isDeleting, setIsDeleting] = useState(false);
  const [vaultBusy, setVaultBusy] = useState(false);

  const [cloudInterval, setCloudInterval] = useState<number>(
    snapshot?.cloud_status?.backup_interval_minutes ?? 30
  );

  const [healingSpeedBonusPct, setHealingSpeedBonusPct] = useState<number>(
    Math.round((snapshot?.healing_speed_bonus ?? 0.85) * 100)
  );
  const [allianceHelps, setAllianceHelps] = useState<number>(
    snapshot?.alliance_helps_count ?? 30
  );
  const [vipLevel, setVipLevel] = useState<number>(
    snapshot?.vip_level ?? 0
  );

  const [autoScroll, setAutoScroll] = useState(true);
  const logContainerRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (snapshot?.mail_dir !== undefined) {
      setMailPath(snapshot.mail_dir);
    }
  }, [snapshot?.mail_dir]);

  useEffect(() => {
    if (!snapshot) return;
    setAutoScan(snapshot.auto_scan);
    setAutostart(snapshot.autostart);
    setAutostartMinimized(snapshot.autostart_minimized);
    setMainUids(snapshot.main_account_uids || []);
    if (snapshot.cloud_status) {
      setCloudInterval(snapshot.cloud_status.backup_interval_minutes);
    }
    if (snapshot.healing_speed_bonus !== undefined) {
      setHealingSpeedBonusPct(Math.round(snapshot.healing_speed_bonus * 100));
    }
    if (snapshot.alliance_helps_count !== undefined) {
      setAllianceHelps(snapshot.alliance_helps_count);
    }
    if (snapshot.vip_level !== undefined) {
      setVipLevel(snapshot.vip_level);
    }
  }, [snapshot]);

  const saveHealingConfig = async () => {
    try {
      await api.updateHealingConfig(
        healingSpeedBonusPct / 100,
        allianceHelps,
        vipLevel
      );
      await refreshSnapshot();
    } catch (e) {
      console.error("Failed to save healing config:", e);
    }
  };

  useEffect(() => {
    if (autoScroll && logContainerRef.current) {
      logContainerRef.current.scrollTop = logContainerRef.current.scrollHeight;
    }
  }, [consoleLogs, autoScroll]);

  const mailDirty =
    mailPath.trim().length > 0 &&
    mailPath.trim() !== (snapshot?.mail_dir ?? "");

  const handleApplyMailDir = async () => {
    const trimmed = mailPath.trim();
    if (!trimmed || trimmed === snapshot?.mail_dir) return;
    try {
      await api.setMailDirectory(trimmed);
      await refreshSnapshot();
      await refreshDashboard();
      addToast({
        type: "success",
        text:
          language === "vi"
            ? `Đã cập nhật thư mục mail: ${trimmed}`
            : `Updated mail directory to ${trimmed}`,
      });
    } catch (e) {
      addToast({ type: "error", text: String(e) });
    }
  };

  const handleBrowseMailDir = async () => {
    try {
      const picked = await api.pickMailDirectory();
      if (picked) {
        setMailPath(picked);
        await api.setMailDirectory(picked);
        await refreshSnapshot();
        await refreshDashboard();
        addToast({
          type: "success",
          text:
            language === "vi"
              ? `Đã chọn thư mục: ${picked}`
              : `Updated mail directory to ${picked}`,
        });
      }
    } catch (e) {
      addToast({ type: "error", text: String(e) });
    }
  };

  const handleResetDefault = async () => {
    try {
      const def = await api.resetDefaultMailDirectory();
      setMailPath(def);
      await refreshSnapshot();
      addToast({
        type: "info",
        text:
          language === "vi"
            ? "Đã khôi phục đường dẫn mặc định"
            : "Reset mail directory to default",
      });
    } catch (e) {
      addToast({ type: "error", text: String(e) });
    }
  };

  const handleForceRescan = async () => {
    try {
      await api.triggerForceRescan();
      addToast({
        type: "info",
        text:
          language === "vi"
            ? "Đang quét lại toàn bộ tệp mailcache..."
            : "Running full mailcache rescan...",
      });
    } catch (e) {
      addToast({ type: "error", text: String(e) });
    }
  };

  const handleToggleAutoScan = async (nextVal: boolean) => {
    setAutoScan(nextVal);
    try {
      await api.setAutoScan(nextVal);
      await refreshSnapshot();
    } catch (e) {
      addToast({ type: "error", text: String(e) });
    }
  };

  const handleUpdateAutostart = async (
    nextEnabled: boolean,
    nextMinimized: boolean
  ) => {
    try {
      const res = await api.setAutostart(nextEnabled, nextMinimized);
      setAutostart(res);
      setAutostartMinimized(nextMinimized);
      await refreshSnapshot();
      addToast({
        type: "success",
        text: res
          ? language === "vi"
            ? "Đã cập nhật khởi động cùng Windows"
            : "Updated Windows startup settings"
          : language === "vi"
          ? "Đã tắt khởi động cùng Windows"
          : "Disabled Windows autostart",
      });
    } catch (e) {
      addToast({ type: "error", text: String(e) });
    }
  };

  const handleAddMainUid = async (rawUid?: string) => {
    const trimmed = normalizeUid(rawUid ?? newUidInput);
    if (!trimmed) return;
    if (mainUids.some((u) => normalizeUid(u) === trimmed)) {
      addToast({
        type: "info",
        text:
          language === "vi"
            ? "UID này đã có trong danh sách chính"
            : "Account UID already in primary list",
      });
      return;
    }
    const updated = [...mainUids, trimmed];
    setMainUids(updated);
    if (!rawUid) setNewUidInput("");
    try {
      await api.setMainAccounts(updated);
      await refreshSnapshot();
      await refreshDashboard();
      addToast({
        type: "success",
        text:
          language === "vi"
            ? `Đã thêm UID chính: ${trimmed}`
            : `Added UID ${trimmed} to primary list`,
      });
    } catch (e) {
      addToast({ type: "error", text: String(e) });
    }
  };

  const handleRemoveMainUid = async (uidToRemove: string) => {
    const updated = mainUids.filter((u) => u !== uidToRemove);
    setMainUids(updated);
    try {
      await api.setMainAccounts(updated);
      await refreshSnapshot();
      await refreshDashboard();
      addToast({
        type: "info",
        text:
          language === "vi"
            ? `Đã gỡ UID ${uidToRemove}`
            : `Removed UID ${uidToRemove} from primary list`,
      });
    } catch (e) {
      addToast({ type: "error", text: String(e) });
    }
  };

  const handleDeleteSecondary = async () => {
    const nonMainCount = snapshot?.non_main_records_count ?? 0;
    const ok = await confirm({
      title: language === "vi" ? "Xác nhận xóa chiến báo phụ" : "Delete Secondary Records",
      message:
        language === "vi"
          ? `Xóa vĩnh viễn ${nonMainCount} chiến báo không thuộc UID chính? Thao tác này không thể hoàn tác.`
          : `Permanently delete ${nonMainCount} non-primary account records? This cannot be undone.`,
      confirmLabel: language === "vi" ? "Xóa vĩnh viễn" : "Delete Records",
      cancelLabel: language === "vi" ? "Hủy" : "Cancel",
      isDestructive: true,
    });
    if (!ok) {
      return;
    }
    setIsDeleting(true);
    try {
      const count = await api.deleteSecondaryRecords();
      await refreshSnapshot();
      await refreshDashboard();
      addToast({
        type: "success",
        text:
          language === "vi"
            ? `Đã xóa ${count} chiến báo phụ`
            : `Deleted ${count} non-primary records`,
      });
    } catch (e) {
      addToast({ type: "error", text: String(e) });
    } finally {
      setIsDeleting(false);
    }
  };

  const handleExportVault = async () => {
    setVaultBusy(true);
    try {
      const saved = await api.exportVaultBackup();
      if (saved) {
        addToast({
          type: "success",
          text:
            language === "vi"
              ? `Đã sao lưu Vault: ${saved}`
              : `Exported Vault backup: ${saved}`,
        });
      }
    } catch (e) {
      addToast({ type: "error", text: String(e) });
    } finally {
      setVaultBusy(false);
    }
  };

  const handleImportVault = async () => {
    setVaultBusy(true);
    try {
      const imported = await api.importVaultBackup();
      if (imported !== null && imported !== undefined) {
        await refreshSnapshot();
        await refreshDashboard();
        addToast({
          type: "success",
          text:
            language === "vi"
              ? `Đã nhập ${imported} chiến báo vào Vault`
              : `Imported ${imported} records into Vault`,
        });
      }
    } catch (e) {
      addToast({ type: "error", text: String(e) });
    } finally {
      setVaultBusy(false);
    }
  };

  const handleCleanBinaries = async () => {
    setVaultBusy(true);
    try {
      const res = await api.cleanBinaryVault();
      const kb = (res.freed_bytes / 1024).toFixed(1);
      addToast({
        type: "success",
        text:
          language === "vi"
            ? `Đã dọn ${res.deleted_files} file rác (${kb} KB)`
            : `Cleaned ${res.deleted_files} orphan files (${kb} KB freed)`,
      });
    } catch (e) {
      addToast({ type: "error", text: String(e) });
    } finally {
      setVaultBusy(false);
    }
  };

  const handleCloudConfigUpdate = async (opts: {
    autoBackup?: boolean;
    backupIntervalMinutes?: number;
    backupOnExit?: boolean;
    stayLogin?: boolean;
  }) => {
    try {
      await api.setCloudConfig(opts);
      await refreshSnapshot();
    } catch (e) {
      addToast({ type: "error", text: String(e) });
    }
  };

  const handleGoogleLogin = async () => {
    try {
      await api.startGoogleLogin();
      addToast({
        type: "info",
        text:
          language === "vi"
            ? "Đã mở trình duyệt đăng nhập Google OAuth..."
            : "Opened Google OAuth sign-in in browser...",
      });
    } catch (e) {
      addToast({ type: "error", text: String(e) });
    }
  };

  const handleCancelLogin = async () => {
    try {
      await api.cancelGoogleLogin();
      addToast({
        type: "info",
        text: language === "vi" ? "Đã hủy đăng nhập" : "Login cancelled",
      });
    } catch (e) {
      addToast({ type: "error", text: String(e) });
    }
  };

  const handleCloudPush = async () => {
    try {
      await api.triggerCloudPush();
      addToast({
        type: "info",
        text:
          language === "vi"
            ? "Đang sao lưu dữ liệu lên Supabase..."
            : "Pushing vault backup to Supabase...",
      });
    } catch (e) {
      addToast({ type: "error", text: String(e) });
    }
  };

  const handleCloudPull = async () => {
    try {
      await api.triggerCloudPull();
      addToast({
        type: "info",
        text:
          language === "vi"
            ? "Đang tải dữ liệu từ Supabase..."
            : "Restoring records from Supabase...",
      });
    } catch (e) {
      addToast({ type: "error", text: String(e) });
    }
  };

  const handleCloudLogout = async () => {
    try {
      await api.cloudLogout();
      await refreshSnapshot();
      addToast({
        type: "info",
        text:
          language === "vi"
            ? "Đã đăng xuất tài khoản Cloud"
            : "Signed out of Cloud Sync",
      });
    } catch (e) {
      addToast({ type: "error", text: String(e) });
    }
  };

  const cloud = snapshot?.cloud_status;
  const unaddedDetectedAccounts = (snapshot?.detected_accounts || []).filter(
    (acc) => !mainUids.some((u) => normalizeUid(u) === normalizeUid(acc.uid))
  );

  const filterOptions: Array<{ value: FilterMode; label: string }> = [
    { value: "all-rewards", label: t("modeAllRewards") },
    { value: "all-targets", label: t("modeAll") },
    { value: "motte", label: t("modeMotte") },
    { value: "fort", label: t("modeFort") },
    { value: "all-forts", label: t("modeAllForts") },
    { value: "barbarian", label: t("modeBarbarian") },
    { value: "gathering", label: t("modeGathering") },
    { value: "pvp", label: t("modePvp") },
  ];

  const [openGroups, setOpenGroups] = useState<{
    dataCloud: boolean;
    overlay: boolean;
    diagnostics: boolean;
  }>({
    dataCloud: true,
    overlay: false,
    diagnostics: false,
  });

  const toggleGroup = (key: keyof typeof openGroups) =>
    setOpenGroups((prev) => ({ ...prev, [key]: !prev[key] }));

  const allExpanded = Object.values(openGroups).every(Boolean);
  const setAllGroups = (expanded: boolean) =>
    setOpenGroups({
      dataCloud: expanded,
      overlay: expanded,
      diagnostics: expanded,
    });

  return (
    <div className="flex-1 overflow-y-auto p-5 select-none space-y-4">
      {/* Top Controls: Expand / Collapse All */}
      <div className="flex items-center justify-between border-b border-binance-hairline pb-3">
        <div className="flex items-center gap-2">
          <Sliders className="w-4 h-4 text-binance-yellow" />
          <h2 className="text-xs sm:text-sm font-bold tracking-wider uppercase font-mono text-binance-body">
            {t("navSettings")}
          </h2>
        </div>
        <button
          type="button"
          onClick={() => setAllGroups(!allExpanded)}
          className="px-2.5 py-1 rounded bg-binance-card hover:bg-binance-elevated border border-binance-hairline text-[11px] font-mono text-binance-muted hover:text-binance-body transition"
        >
          {allExpanded
            ? language === "vi"
              ? "Thu gọn tất cả"
              : "Collapse All"
            : language === "vi"
            ? "Mở rộng tất cả"
            : "Expand All"}
        </button>
      </div>

      {/* Group 1: Data, Accounts & Cloud */}
      <div className="rounded-lg bg-binance-card/40 border border-binance-hairline overflow-hidden">
        <button
          type="button"
          aria-expanded={openGroups.dataCloud}
          onClick={() => toggleGroup("dataCloud")}
          className="w-full px-4 py-3 flex items-center justify-between bg-binance-card hover:bg-binance-elevated/60 transition text-left"
        >
          <div className="flex items-center gap-2.5">
            <Database className="w-4 h-4 text-binance-turquoise" />
            <span className="text-xs font-bold uppercase font-mono tracking-wider text-binance-body">
              {language === "vi" ? "Dữ liệu, Tài khoản & Cloud" : "Data, Accounts & Cloud"}
            </span>
          </div>
          {openGroups.dataCloud ? (
            <ChevronDown className="w-4 h-4 text-binance-muted" />
          ) : (
            <ChevronRight className="w-4 h-4 text-binance-muted" />
          )}
        </button>

        {openGroups.dataCloud && (
          <div className="p-4 border-t border-binance-hairline grid grid-cols-1 lg:grid-cols-2 gap-4">
        {/* Card 1: Mailcache Directory */}
        <div className="p-4 rounded-lg bg-binance-card border border-binance-hairline space-y-3">
          <div className="flex items-center justify-between border-b border-binance-hairline pb-2">
            <div className="flex items-center gap-2">
              <Folder className="w-4 h-4 text-binance-turquoise" />
              <h3 className="text-xs font-semibold uppercase font-mono text-binance-body">
                {t("settingsMailTitle")}
              </h3>
            </div>
            <button
              onClick={() =>
                api
                  .openDirectory("mailcache")
                  .catch((e) => addToast({ type: "error", text: String(e) }))
              }
              className="flex items-center gap-1 px-2 py-1 rounded bg-binance-elevated hover:opacity-90 border border-binance-hairline text-[11px] font-mono text-binance-muted hover:text-binance-body transition"
              title={t("btnOpenFolder")}
            >
              <FolderOpen className="w-3.5 h-3.5" />
              <span>{t("btnOpenFolder")}</span>
            </button>
          </div>

          <p className="text-[11px] text-binance-muted">{t("settingsMailDesc")}</p>

          <div className="flex items-center gap-2">
            <input
              type="text"
              value={mailPath}
              onChange={(e) => setMailPath(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && !e.nativeEvent.isComposing && e.keyCode !== 229) {
                  e.preventDefault();
                  handleApplyMailDir();
                }
              }}
              className="flex-1 bg-binance-canvas border border-binance-hairline rounded px-3 py-1.5 text-xs text-binance-body font-mono outline-none focus:border-binance-yellow"
            />
            {mailDirty && (
              <button
                onClick={handleApplyMailDir}
                className="flex items-center gap-1 px-2.5 py-1.5 rounded bg-binance-yellowSolid hover:bg-binance-yellowHover text-binance-ink text-xs font-semibold transition"
              >
                <Check className="w-3.5 h-3.5" />
                <span>{t("btnApply")}</span>
              </button>
            )}
            <button
              onClick={handleBrowseMailDir}
              className="px-3 py-1.5 rounded bg-binance-elevated hover:opacity-90 border border-binance-hairline text-binance-body text-xs font-medium transition"
            >
              {t("btnBrowse")}
            </button>
            <button
              onClick={handleResetDefault}
              title={t("btnResetDefault")}
              className="p-1.5 rounded bg-binance-elevated hover:opacity-90 border border-binance-hairline text-binance-muted hover:text-binance-body transition"
            >
              <RotateCcw className="w-4 h-4" />
            </button>
          </div>

          <div className="flex items-center justify-between pt-1">
            <label className="flex items-center gap-2 cursor-pointer text-xs text-binance-body">
              <input
                type="checkbox"
                checked={autoScan}
                onChange={(e) => handleToggleAutoScan(e.target.checked)}
                className="rounded accent-amber-500"
              />
              <span>{t("autoScanStartup")}</span>
            </label>

            <button
              onClick={handleForceRescan}
              disabled={snapshot?.is_scanning}
              className="flex items-center gap-1.5 px-2.5 py-1 rounded bg-binance-elevated hover:opacity-90 border border-binance-hairline text-xs font-mono text-binance-body disabled:opacity-50 transition"
            >
              <RefreshCw
                className={`w-3.5 h-3.5 text-binance-yellow ${
                  snapshot?.is_scanning ? "animate-spin" : ""
                }`}
              />
              <span>{t("btnForceScan")}</span>
            </button>
          </div>
        </div>

        {/* Card 2: Cloud Sync (Supabase) */}
        <div className="p-4 rounded-lg bg-binance-card border border-binance-hairline space-y-3">
          <div className="flex items-center justify-between border-b border-binance-hairline pb-2">
            <div className="flex items-center gap-2">
              <Cloud className="w-4 h-4 text-binance-info" />
              <h3 className="text-xs font-semibold uppercase font-mono text-binance-body">
                {t("settingsCloudTitle")}
              </h3>
            </div>
            {cloud?.is_syncing || cloud?.is_restoring ? (
              <span className="text-[10px] font-mono text-binance-yellow bg-binance-yellow/10 px-2 py-0.5 rounded border border-binance-yellow/30">
                {cloud.is_restoring ? "RESTORING" : "SYNCING"}
              </span>
            ) : cloud?.logged_in ? (
              <span className="text-[10px] font-mono text-binance-green bg-binance-green/10 px-2 py-0.5 rounded border border-binance-green/30">
                ONLINE
              </span>
            ) : (
              <span className="text-[10px] font-mono text-binance-muted bg-binance-elevated px-2 py-0.5 rounded border border-binance-hairline">
                OFFLINE
              </span>
            )}
          </div>

          {cloud?.sync_error && (
            <div className="flex items-start gap-2 p-2 rounded bg-binance-red/10 border border-binance-red/30 text-[11px] text-binance-red font-mono">
              <AlertCircle className="w-3.5 h-3.5 shrink-0 mt-0.5" />
              <span className="break-all">{cloud.sync_error}</span>
            </div>
          )}

          {cloud?.logged_in ? (
            <div className="space-y-2.5">
              <div className="grid grid-cols-2 gap-2 text-[11px] font-mono">
                <div className="truncate text-binance-muted">
                  Account:{" "}
                  <span className="text-binance-body font-semibold">
                    {cloud.email || "Connected"}
                  </span>
                </div>
                <div className="text-right text-binance-muted">
                  {t("cloudPending")}{" "}
                  <span className="text-binance-yellow font-semibold">
                    {cloud.pending_count}
                  </span>
                </div>
              </div>
              {cloud.last_sync_time && (
                <div className="text-[11px] font-mono text-binance-muted">
                  {t("cloudLastSync")}{" "}
                  <span className="text-binance-body">{cloud.last_sync_time}</span>
                </div>
              )}

              <div className="flex items-center gap-2">
                <button
                  onClick={handleCloudPush}
                  disabled={cloud.is_syncing || cloud.is_restoring}
                  className="flex-1 flex items-center justify-center gap-1.5 py-1.5 rounded bg-binance-elevated hover:opacity-90 text-xs text-binance-body border border-binance-hairline font-medium disabled:opacity-50"
                >
                  <ArrowUpCircle className="w-3.5 h-3.5 text-binance-green" />
                  <span>{t("cloudPush")}</span>
                </button>
                <button
                  onClick={handleCloudPull}
                  disabled={cloud.is_syncing || cloud.is_restoring}
                  className="flex-1 flex items-center justify-center gap-1.5 py-1.5 rounded bg-binance-elevated hover:opacity-90 text-xs text-binance-body border border-binance-hairline font-medium disabled:opacity-50"
                >
                  <ArrowDownCircle className="w-3.5 h-3.5 text-binance-info" />
                  <span>{t("cloudPull")}</span>
                </button>
                <button
                  onClick={handleCloudLogout}
                  className="p-1.5 rounded bg-binance-red/10 hover:bg-binance-red/20 text-binance-red border border-binance-red/30"
                  title={t("cloudLogout")}
                >
                  <LogOut className="w-4 h-4" />
                </button>
              </div>
            </div>
          ) : (
            <div className="space-y-2.5">
              {cloud?.login_in_progress ? (
                <div className="flex items-center gap-2">
                  <div className="flex-1 flex items-center justify-center gap-2 py-2 rounded bg-binance-yellowSolid/40 text-binance-ink font-semibold text-xs">
                    <Loader2 className="w-4 h-4 animate-spin" />
                    <span>{t("cloudLoggingIn")}</span>
                  </div>
                  <button
                    onClick={handleCancelLogin}
                    className="px-3 py-2 rounded bg-binance-red/20 hover:bg-binance-red/30 text-binance-red border border-binance-red/40 text-xs font-semibold transition"
                    title={t("cloudCancelLogin")}
                  >
                    {t("cloudCancelLogin")}
                  </button>
                </div>
              ) : (
                <button
                  onClick={handleGoogleLogin}
                  className="w-full flex items-center justify-center gap-2 py-2 rounded bg-binance-yellowSolid hover:bg-binance-yellowHover text-binance-ink font-semibold text-xs transition"
                >
                  <LogIn className="w-4 h-4" />
                  <span>{t("cloudLogin")}</span>
                </button>
              )}
            </div>
          )}

          {/* Cloud Preferences */}
          <div className="pt-2 border-t border-binance-hairline grid grid-cols-1 sm:grid-cols-2 gap-2 text-[11px] text-binance-body">
            <label className="flex items-center gap-2 cursor-pointer">
              <input
                type="checkbox"
                checked={cloud?.auto_sync ?? true}
                onChange={(e) =>
                  handleCloudConfigUpdate({ autoBackup: e.target.checked })
                }
                className="rounded accent-amber-500"
              />
              <span>{t("cloudAutoBackup")}</span>
            </label>
            <label className="flex items-center gap-2 cursor-pointer">
              <input
                type="checkbox"
                checked={cloud?.backup_on_exit ?? true}
                onChange={(e) =>
                  handleCloudConfigUpdate({ backupOnExit: e.target.checked })
                }
                className="rounded accent-amber-500"
              />
              <span>{t("cloudBackupOnExit")}</span>
            </label>
            <label className="flex items-center gap-2 cursor-pointer">
              <input
                type="checkbox"
                checked={cloud?.stay_login ?? true}
                onChange={(e) =>
                  handleCloudConfigUpdate({ stayLogin: e.target.checked })
                }
                className="rounded accent-amber-500"
              />
              <span>{t("cloudStayLogin")}</span>
            </label>
            <div className="flex items-center gap-1.5 font-mono">
              <span className="text-binance-muted">{t("cloudIntervalLabel")}</span>
              <input
                type="number"
                min={5}
                max={1440}
                value={cloudInterval}
                onChange={(e) =>
                  setCloudInterval(Math.max(5, Number(e.target.value) || 5))
                }
                onBlur={() =>
                  handleCloudConfigUpdate({
                    backupIntervalMinutes: Math.min(
                      1440,
                      Math.max(5, cloudInterval)
                    ),
                  })
                }
                className="w-16 bg-binance-canvas border border-binance-hairline rounded px-1.5 py-0.5 text-xs text-binance-body text-center outline-none"
              />
            </div>
          </div>
        </div>

        {/* Card 3: Windows Startup & Window Behavior */}
        <div className="p-4 rounded-lg bg-binance-card border border-binance-hairline space-y-3">
          <div className="flex items-center gap-2 border-b border-binance-hairline pb-2">
            <Power className="w-4 h-4 text-binance-green" />
            <h3 className="text-xs font-semibold uppercase font-mono text-binance-body">
              {t("settingsWindowStartupTitle")}
            </h3>
          </div>

          <div className="space-y-2 text-xs text-binance-body">
            <label className="flex items-center justify-between cursor-pointer">
              <span>{t("autostartEnable")}</span>
              <input
                type="checkbox"
                checked={autostart}
                onChange={(e) =>
                  handleUpdateAutostart(e.target.checked, autostartMinimized)
                }
                className="rounded accent-amber-500"
              />
            </label>

            <label
              className={`flex items-center justify-between cursor-pointer ${
                !autostart ? "opacity-50" : ""
              }`}
            >
              <span>{t("autostartMinimized")}</span>
              <input
                type="checkbox"
                checked={autostartMinimized}
                disabled={!autostart}
                onChange={(e) =>
                  handleUpdateAutostart(autostart, e.target.checked)
                }
                className="rounded accent-amber-500"
              />
            </label>
          </div>

          <div className="pt-2 border-t border-binance-hairline space-y-1.5">
            <div className="text-[11px] text-binance-muted">
              {t("closeBehaviorLabel")}
            </div>
            <div className="grid grid-cols-2 gap-1.5 text-xs">
              <button
                onClick={() => setCloseBehaviorPref("tray")}
                className={`py-1.5 px-2 rounded border font-medium transition ${
                  closeBehavior === "tray"
                    ? "bg-binance-yellow/15 border-binance-yellow/50 text-binance-yellow"
                    : "bg-binance-canvas border-binance-hairline text-binance-muted hover:text-binance-body"
                }`}
              >
                {t("closeToTray")}
              </button>
              <button
                onClick={() => setCloseBehaviorPref("close")}
                className={`py-1.5 px-2 rounded border font-medium transition ${
                  closeBehavior === "close"
                    ? "bg-binance-yellow/15 border-binance-yellow/50 text-binance-yellow"
                    : "bg-binance-canvas border-binance-hairline text-binance-muted hover:text-binance-body"
                }`}
              >
                {t("closeExitApp")}
              </button>
            </div>
          </div>
        </div>

        {/* Card 4: Primary Account UIDs & Isolation */}
        <div className="p-4 rounded-lg bg-binance-card border border-binance-hairline space-y-3">
          <div className="flex items-center justify-between border-b border-binance-hairline pb-2">
            <div className="flex items-center gap-2">
              <Users className="w-4 h-4 text-binance-yellow" />
              <h3 className="text-xs font-semibold uppercase font-mono text-binance-body">
                {t("settingsAccountsTitle")}
              </h3>
            </div>
            <button
              onClick={handleDeleteSecondary}
              disabled={
                isDeleting ||
                mainUids.length === 0 ||
                (snapshot?.non_main_records_count ?? 0) === 0
              }
              className="flex items-center gap-1 px-2 py-1 rounded bg-binance-red/10 hover:bg-binance-red/20 text-binance-red border border-binance-red/30 text-[10px] font-mono transition disabled:opacity-40"
            >
              <Trash2 className="w-3 h-3" />
              <span>
                {t("pruneNonMain")} ({snapshot?.non_main_records_count ?? 0})
              </span>
            </button>
          </div>

          <div className="flex items-center gap-1.5 flex-wrap min-h-[26px]">
            {mainUids.length === 0 ? (
              <span className="text-[11px] text-binance-muted italic">
                {t("noMainAccounts")}
              </span>
            ) : (
              mainUids.map((uid) => {
                const known = snapshot?.detected_accounts?.find(
                  (a) => normalizeUid(a.uid) === normalizeUid(uid)
                );
                return (
                  <span
                    key={uid}
                    className="flex items-center gap-1.5 px-2 py-0.5 rounded bg-binance-elevated text-binance-body font-mono text-xs border border-binance-hairline"
                  >
                    <span>
                      {known?.name ? `${known.name} (${uid})` : uid}
                    </span>
                    <button
                      onClick={() => handleRemoveMainUid(uid)}
                      className="text-binance-muted hover:text-binance-red"
                    >
                      <X className="w-3 h-3" />
                    </button>
                  </span>
                );
              })
            )}
          </div>

          {unaddedDetectedAccounts.length > 0 && (
            <div className="space-y-1">
              <div className="text-[10px] text-binance-muted font-mono">
                {t("detectedAccountsHint")}
              </div>
              <div className="flex items-center gap-1.5 flex-wrap">
                {unaddedDetectedAccounts.map((acc) => (
                  <button
                    key={acc.uid}
                    onClick={() => handleAddMainUid(acc.uid)}
                    className="flex items-center gap-1 px-2 py-0.5 rounded bg-binance-canvas hover:bg-binance-elevated border border-binance-hairline text-[11px] font-mono text-binance-muted hover:text-binance-body transition"
                  >
                    <Plus className="w-3 h-3 text-binance-yellow" />
                    <span>
                      {acc.name
                        ? `${acc.name} (${normalizeUid(acc.uid)})`
                        : normalizeUid(acc.uid)}
                    </span>
                  </button>
                ))}
              </div>
            </div>
          )}

          <div className="flex items-center gap-2 pt-1">
            <input
              type="text"
              placeholder={t("uidPlaceholder")}
              value={newUidInput}
              onChange={(e) => setNewUidInput(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && !e.nativeEvent.isComposing && e.keyCode !== 229) {
                  e.preventDefault();
                  handleAddMainUid();
                }
              }}
              className="flex-1 bg-binance-canvas border border-binance-hairline rounded px-3 py-1.5 text-xs text-binance-body font-mono outline-none focus:border-binance-yellow"
            />
            <button
              onClick={() => handleAddMainUid()}
              className="flex items-center gap-1 px-3 py-1.5 rounded bg-binance-yellow/15 hover:bg-binance-yellow/25 border border-binance-yellow/40 text-binance-yellow text-xs font-medium transition"
            >
              <Plus className="w-3.5 h-3.5" />
              <span>{t("btnAdd")}</span>
            </button>
          </div>

          {/* Ignore non-main reports toggle */}
          <div className="pt-2 border-t border-binance-hairline">
            <label className="flex items-center gap-2 cursor-pointer text-[11px] text-binance-body select-none">
              <input
                type="checkbox"
                checked={snapshot?.ignore_non_main_reports ?? true}
                onChange={async (e) => {
                  try {
                    await api.setIgnoreNonMainReports(e.target.checked);
                    await refreshSnapshot();
                  } catch (err) {
                    addToast({ type: "error", text: String(err) });
                  }
                }}
                className="rounded accent-amber-500"
              />
              <span>{t("ignoreNonMainReports")}</span>
            </label>
          </div>
        </div>

        {/* Card 5: SQLite Vault & Backup Maintenance */}
        <div className="p-4 rounded-lg bg-binance-card border border-binance-hairline space-y-3 lg:col-span-2">
          <div className="flex items-center justify-between border-b border-binance-hairline pb-2">
            <div className="flex items-center gap-2">
              <Database className="w-4 h-4 text-binance-turquoise" />
              <h3 className="text-xs font-semibold uppercase font-mono text-binance-body">
                {t("settingsVaultTitle")}
              </h3>
            </div>
            <span className="text-[11px] font-mono text-binance-muted">
              {t("statusVault")}:{" "}
              <strong className="text-binance-body">
                {(snapshot?.vault_count ?? 0).toLocaleString()}
              </strong>{" "}
              {t("recordsCount")}
            </span>
          </div>

          <p className="text-[11px] text-binance-muted">{t("vaultDesc")}</p>

          <div className="grid grid-cols-2 sm:grid-cols-4 gap-2 text-xs">
            <button
              onClick={() =>
                api
                  .openDirectory("vault")
                  .catch((e) => addToast({ type: "error", text: String(e) }))
              }
              className="flex items-center justify-center gap-1.5 py-2 px-3 rounded bg-binance-elevated hover:opacity-90 border border-binance-hairline text-binance-body font-medium transition"
            >
              <FolderOpen className="w-3.5 h-3.5 text-binance-turquoise" />
              <span>{t("btnOpenVault")}</span>
            </button>
            <button
              onClick={handleExportVault}
              disabled={vaultBusy}
              className="flex items-center justify-center gap-1.5 py-2 px-3 rounded bg-binance-elevated hover:opacity-90 border border-binance-hairline text-binance-body font-medium transition disabled:opacity-50"
            >
              <Download className="w-3.5 h-3.5 text-binance-green" />
              <span>{t("btnExportVault")}</span>
            </button>
            <button
              onClick={handleImportVault}
              disabled={vaultBusy}
              className="flex items-center justify-center gap-1.5 py-2 px-3 rounded bg-binance-elevated hover:opacity-90 border border-binance-hairline text-binance-body font-medium transition disabled:opacity-50"
            >
              <Upload className="w-3.5 h-3.5 text-binance-info" />
              <span>{t("btnImportVault")}</span>
            </button>
            <button
              onClick={handleCleanBinaries}
              disabled={vaultBusy}
              className="flex items-center justify-center gap-1.5 py-2 px-3 rounded bg-binance-elevated hover:opacity-90 border border-binance-hairline text-binance-body font-medium transition disabled:opacity-50"
            >
              <Sparkles className="w-3.5 h-3.5 text-binance-yellow" />
              <span>{t("btnCleanBinaries")}</span>
            </button>
          </div>
        </div>

        {/* Card 5.5: Hospital Healing Configuration */}
        <div className="col-span-full p-4 rounded-lg bg-binance-card border border-binance-hairline space-y-4">
          <div className="flex items-center justify-between border-b border-binance-hairline pb-2">
            <div className="flex items-center gap-2">
              <Activity className="w-4 h-4 text-rose-400" />
              <h3 className="text-xs font-semibold uppercase font-mono text-binance-body">
                {t("hospitalSettingsTitle")}
              </h3>
            </div>
          </div>
          <p className="text-xs text-binance-muted">
            {t("hospitalSettingsDesc")}
          </p>

          <div className="space-y-3 text-xs">
            {/* Healing Speed Bonus */}
            <div>
              <label className="block text-binance-muted mb-1 font-medium">
                {t("hospitalSpeedBonus")} (%):
              </label>
              <div className="flex items-center gap-2">
                <input
                  type="number"
                  min="0"
                  max="1000"
                  step="5"
                  value={healingSpeedBonusPct}
                  onChange={(e) => setHealingSpeedBonusPct(Number(e.target.value))}
                  onBlur={saveHealingConfig}
                  className="w-24 px-2.5 py-1.5 rounded bg-binance-elevated border border-binance-hairline text-binance-body font-mono text-xs focus:border-binance-yellow outline-hidden"
                />
                <span className="text-binance-muted font-mono">%</span>
              </div>
            </div>

            {/* Alliance Helps Count */}
            <div>
              <label className="block text-binance-muted mb-1 font-medium" title={t("hospitalHelpTooltip")}>
                {t("hospitalAllianceHelps")} (0 - 30):
              </label>
              <div className="flex items-center gap-2">
                <input
                  type="number"
                  min="0"
                  max="30"
                  value={allianceHelps}
                  onChange={(e) => setAllianceHelps(Math.min(30, Math.max(0, Number(e.target.value))))}
                  onBlur={saveHealingConfig}
                  className="w-24 px-2.5 py-1.5 rounded bg-binance-elevated border border-binance-hairline text-binance-body font-mono text-xs focus:border-binance-yellow outline-hidden"
                />
                <span className="text-binance-muted font-mono">helps</span>
              </div>
            </div>

            {/* VIP Level */}
            <div>
              <label className="block text-binance-muted mb-1 font-medium" title={t("hospitalVipTooltip")}>
                {t("hospitalVipDiscount")}:
              </label>
              <select
                value={vipLevel >= 18 ? 18 : vipLevel >= 16 ? 16 : 0}
                onChange={(e) => {
                  const val = Number(e.target.value);
                  setVipLevel(val);
                  api.updateHealingConfig(undefined, undefined, val).then(refreshSnapshot);
                }}
                className="w-full px-2.5 py-1.5 rounded bg-binance-elevated border border-binance-hairline text-binance-body font-mono text-xs focus:border-binance-yellow outline-hidden cursor-pointer"
              >
                <option value={0}>VIP &lt; 16 (0% discount)</option>
                <option value={16}>VIP 16 - 17 (10% resource discount)</option>
                <option value={18}>VIP 18+ (15% resource discount)</option>
              </select>
            </div>
          </div>
        </div>

        {/* Card 6: HUD Overlay Configuration & D-Pad */}
          </div>
        )}
      </div>

      <OverlaySettingsSection
        isOpen={openGroups.overlay}
        onToggle={() => toggleGroup("overlay")}
        filterOptions={filterOptions}
      />
      {/* Group 3: Diagnostics & Updates */}
      <div className="rounded-lg bg-binance-card/40 border border-binance-hairline overflow-hidden">
        <button
          type="button"
          aria-expanded={openGroups.diagnostics}
          onClick={() => toggleGroup("diagnostics")}
          className="w-full px-4 py-3 flex items-center justify-between bg-binance-card hover:bg-binance-elevated/60 transition text-left"
        >
          <div className="flex items-center gap-2.5">
            <Terminal className="w-4 h-4 text-binance-muted" />
            <span className="text-xs font-bold uppercase font-mono tracking-wider text-binance-body">
              {language === "vi" ? "Nhật ký & Cập nhật" : "Diagnostics & Updates"}
            </span>
          </div>
          {openGroups.diagnostics ? (
            <ChevronDown className="w-4 h-4 text-binance-muted" />
          ) : (
            <ChevronRight className="w-4 h-4 text-binance-muted" />
          )}
        </button>

        {openGroups.diagnostics && (
          <div className="p-4 border-t border-binance-hairline space-y-4">
      {/* Console Logs Terminal Card */}
      <div className="p-4 rounded-lg bg-binance-card border border-binance-hairline space-y-2">
        <div className="flex items-center justify-between border-b border-binance-hairline pb-2">
          <div className="flex items-center gap-2">
            <Terminal className="w-4 h-4 text-binance-turquoise" />
            <h3 className="text-xs font-semibold uppercase font-mono text-binance-body">
              {t("settingsConsoleTitle")} ({consoleLogs.length})
            </h3>
          </div>

          <div className="flex items-center gap-3 text-xs">
            <label className="flex items-center gap-1.5 cursor-pointer text-binance-muted hover:text-binance-body">
              <input
                type="checkbox"
                checked={autoScroll}
                onChange={(e) => setAutoScroll(e.target.checked)}
                className="rounded accent-amber-500"
              />
              <span className="text-[11px] font-mono">{t("autoScroll")}</span>
            </label>

            <button
              onClick={clearLogs}
              className="flex items-center gap-1 px-2 py-1 rounded bg-binance-elevated hover:opacity-90 border border-binance-hairline text-binance-body text-[11px] font-mono"
            >
              <Trash2 className="w-3 h-3 text-binance-red" />
              <span>{t("btnClearLogs")}</span>
            </button>
          </div>
        </div>

        {/* Terminal Output Box */}
        <div
          ref={logContainerRef}
          className="h-44 bg-binance-canvas border border-binance-hairline rounded p-2.5 font-mono text-[11px] overflow-y-auto space-y-1"
        >
          {consoleLogs.length === 0 ? (
            <div className="text-binance-muted italic">No console logs yet.</div>
          ) : (
            consoleLogs.map((line, idx) => {
              const isSuccess = line.includes("[SUCCESS]");
              const isError = line.includes("[ERROR]");
              const isWarn = line.includes("[WARN]");
              const isInfo = line.includes("[INFO]");

              const textColor = isSuccess
                ? "text-binance-green"
                : isError
                ? "text-binance-red font-semibold"
                : isWarn
                ? "text-binance-yellow"
                : isInfo
                ? "text-binance-info"
                : "text-binance-muted";

              return (
                <div key={idx} className={`${textColor} leading-tight`}>
                  {line}
                </div>
              );
            })
          )}
        </div>
      </div>

      {/* App Version & Auto Update Section */}
      <div className="p-4 rounded-lg bg-binance-card border border-binance-hairline flex flex-col sm:flex-row items-start sm:items-center justify-between gap-3">
        <div className="flex items-center gap-3">
          <img
            src="./app_icon.png"
            alt="Rise of Kingdoms - Loot Watcher"
            className="w-9 h-9 rounded-lg object-cover border border-binance-hairline shrink-0"
            draggable={false}
          />
          <div>
            <div className="flex items-center gap-2">
              <span className="text-xs font-semibold text-binance-body">Rise of Kingdoms - Loot Watcher</span>
              <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-binance-elevated text-binance-muted border border-binance-hairline">
                v{snapshot?.version || "2.21.0"}
              </span>
            </div>
            <p className="text-[11px] text-binance-muted">
              {language === "vi"
                ? "Tự động kiểm tra và cập nhật ứng dụng từ GitHub Releases"
                : "Automatic update checking and delivery via GitHub Releases"}
            </p>
          </div>
        </div>

        <div className="flex items-center gap-2">
          <button
            onClick={() => checkForUpdates(false)}
            disabled={checkingUpdate || isUpdating}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded bg-binance-elevated hover:bg-binance-hairline/80 border border-binance-hairline text-xs font-medium text-binance-body transition disabled:opacity-50"
          >
            <RefreshCw className={`w-3.5 h-3.5 text-binance-primary ${checkingUpdate ? "animate-spin" : ""}`} />
            <span>
              {checkingUpdate
                ? (language === "vi" ? "Đang kiểm tra..." : "Checking...")
                : (language === "vi" ? "Kiểm tra cập nhật" : "Check for Updates")}
            </span>
          </button>
        </div>
      </div>
          </div>
        )}
      </div>
    </div>
  );
};
