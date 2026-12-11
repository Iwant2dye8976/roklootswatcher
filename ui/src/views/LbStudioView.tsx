import { useMemo, useState } from "react";
import { FolderArchive, FolderDown, Layers, PackageCheck, RotateCcw } from "lucide-react";
import type { LbBundleSummary, LbFitMode, LbStagedPreview } from "../types";
import * as api from "../api/tauri";
import { useAppStore } from "../store/appStore";
import { useI18n } from "../i18n";
import { useConfirm } from "../components/ConfirmDialog";
import { AtlasViewer } from "../components/lb/AtlasViewer";
import { InspectorPanel } from "../components/lb/InspectorPanel";
import { BatchExtractView } from "../components/lb/BatchExtractView";

type ActiveSubView = "inspector" | "batch";

export function LbStudioView() {
  const { language, addToast } = useAppStore();
  const { t } = useI18n(language);
  const { confirm } = useConfirm();

  const [subView, setSubView] = useState<ActiveSubView>("inspector");
  const [bundle, setBundle] = useState<LbBundleSummary | null>(null);
  const [selectedTextureId, setSelectedTextureId] = useState<string | null>(null);
  const [selectedSpriteId, setSelectedSpriteId] = useState<string | null>(null);
  const [atlasUrls, setAtlasUrls] = useState<Record<string, string>>({});
  const [stagedMap, setStagedMap] = useState<Record<string, LbStagedPreview>>({});
  const [stagedPaths, setStagedPaths] = useState<
    Record<string, { kind: "sprite" | "texture"; path: string }>
  >({});
  const [fitMode, setFitMode] = useState<LbFitMode>("stretch");
  const [backupOriginal, setBackupOriginal] = useState(true);
  const [hasBackup, setHasBackup] = useState(false);
  const [loading, setLoading] = useState(false);
  const [notice, setNotice] = useState<{
    kind: "info" | "error" | "success";
    text: string;
  } | null>(null);

  const selectedTexture = useMemo(
    () => bundle?.textures.find((tex) => tex.pathId === selectedTextureId) ?? null,
    [bundle, selectedTextureId]
  );

  const textureSprites = useMemo(
    () =>
      bundle && selectedTextureId
        ? bundle.sprites.filter((s) => s.texturePathId === selectedTextureId)
        : [],
    [bundle, selectedTextureId]
  );

  const selectedSprite = useMemo(
    () => textureSprites.find((s) => s.pathId === selectedSpriteId) ?? null,
    [textureSprites, selectedSpriteId]
  );

  const stagedIds = useMemo(() => new Set(Object.keys(stagedMap)), [stagedMap]);
  const stagedCount = stagedIds.size;

  const currentAtlasUrl = selectedTexture
    ? atlasUrls[selectedTexture.pathId] ?? selectedTexture.dataUrl
    : null;

  const loadLbBundle = async (file: string) => {
    const summary = await api.lbOpenFile(file);
    const bakExists = await api.lbHasBackup(file);
    setBundle(summary);
    setHasBackup(bakExists);
    setSelectedTextureId(summary.textures[0]?.pathId ?? null);
    setSelectedSpriteId(null);
    setAtlasUrls({});
    setStagedMap({});
    setStagedPaths({});
    return summary;
  };

  const handleOpenLb = async () => {
    const file = await api.lbPickFile();
    if (!file) return;

    setLoading(true);
    setNotice(null);
    try {
      const summary = await loadLbBundle(file);
      setSubView("inspector");
      setNotice({
        kind: "info",
        text: `${summary.fileName} (${summary.textures.length} textures, ${summary.sprites.length} sprites)`,
      });
    } catch (e) {
      const msg = String(e);
      setNotice({ kind: "error", text: msg });
      addToast({ type: "error", text: msg });
    } finally {
      setLoading(false);
    }
  };

  const applyStage = async (
    kind: "sprite" | "texture",
    id: string,
    imgPath: string,
    mode: LbFitMode
  ) => {
    setNotice(null);
    try {
      const preview =
        kind === "sprite"
          ? await api.lbStageSpriteReplacement(id, imgPath, mode)
          : await api.lbStageTextureReplacement(id, imgPath, mode);
      setStagedMap((prev) => ({ ...prev, [id]: preview }));
      setStagedPaths((prev) => ({ ...prev, [id]: { kind, path: imgPath } }));
      setAtlasUrls((prev) => ({
        ...prev,
        [preview.texturePathId]: preview.updatedAtlasDataUrl,
      }));
      setNotice({
        kind: "success",
        text: `${preview.customWidth}×${preview.customHeight} → ${preview.targetWidth}×${preview.targetHeight} [${mode}]`,
      });
    } catch (e) {
      setNotice({ kind: "error", text: String(e) });
    }
  };

  const handleReplaceTarget = async (kind: "sprite" | "texture", id: string) => {
    const imgPath = await api.lbPickImage();
    if (!imgPath) return;
    await applyStage(kind, id, imgPath, fitMode);
  };

  const handleChangeFitMode = async (mode: LbFitMode) => {
    setFitMode(mode);
    const activeId = selectedSpriteId ?? selectedTextureId;
    if (activeId && stagedPaths[activeId]) {
      const { kind, path } = stagedPaths[activeId];
      await applyStage(kind, activeId, path, mode);
    }
  };

  const handleDeleteSprite = async (spriteId: string) => {
    setNotice(null);
    try {
      const preview = await api.lbStageDeleteSprite(spriteId);
      setStagedMap((prev) => ({ ...prev, [spriteId]: preview }));
      setStagedPaths((prev) => {
        const next = { ...prev };
        delete next[spriteId];
        return next;
      });
      setAtlasUrls((prev) => ({
        ...prev,
        [preview.texturePathId]: preview.updatedAtlasDataUrl,
      }));
      setNotice({
        kind: "info",
        text: `${preview.targetWidth}×${preview.targetHeight} → transparent`,
      });
    } catch (e) {
      setNotice({ kind: "error", text: String(e) });
    }
  };

  const handleRevertTarget = async (id: string, textureId: string) => {
    setNotice(null);
    try {
      const updatedUrl = await api.lbRevertStaged(id, textureId);
      setStagedMap((prev) => {
        const next = { ...prev };
        delete next[id];
        return next;
      });
      setStagedPaths((prev) => {
        const next = { ...prev };
        delete next[id];
        return next;
      });
      setAtlasUrls((prev) => ({ ...prev, [textureId]: updatedUrl }));
      setNotice({ kind: "info", text: t("lbRevert") });
    } catch (e) {
      setNotice({ kind: "error", text: String(e) });
    }
  };

  const handleExportPng = async (
    kind: "sprite" | "texture",
    id: string,
    defaultName: string
  ) => {
    const outPath = await api.lbPickSavePng(defaultName);
    if (!outPath) return;
    try {
      await api.lbExportPng(kind, id, outPath);
      const msg = `PNG → ${outPath}`;
      setNotice({ kind: "success", text: msg });
      addToast({ type: "success", text: msg });
    } catch (e) {
      setNotice({ kind: "error", text: String(e) });
    }
  };

  const handleRepackLb = async () => {
    if (!bundle || stagedCount === 0) return;
    const outPath = await api.lbPickSaveLb(bundle.fileName);
    if (!outPath) return;

    setLoading(true);
    setNotice(null);
    try {
      const res = await api.lbRepack(outPath, backupOriginal);
      const bakExists = await api.lbHasBackup(bundle.filePath);
      setHasBackup(bakExists);
      const msg = `Repacked ${res.replacedCount} Texture2D(s) → ${res.outPath} (${(
        res.bytesWritten / 1024
      ).toFixed(1)} KB)`;
      setNotice({ kind: "success", text: msg });
      addToast({ type: "success", text: msg });
    } catch (e) {
      const msg = String(e);
      setNotice({ kind: "error", text: msg });
      addToast({ type: "error", text: msg });
    } finally {
      setLoading(false);
    }
  };

  const handleRestoreBackup = async () => {
    if (!bundle) return;
    const ok = await confirm({
      title: t("lbRestoreBakTitle"),
      message: `${t("lbRestoreBakConfirm")}\n(${bundle.fileName}.bak)`,
      isDestructive: true,
    });
    if (!ok) return;

    setLoading(true);
    setNotice(null);
    try {
      const msg = await api.lbRestoreBackup(bundle.filePath);
      await loadLbBundle(bundle.filePath);
      setNotice({ kind: "success", text: msg });
      addToast({ type: "success", text: msg });
    } catch (e) {
      setNotice({ kind: "error", text: String(e) });
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="flex flex-col flex-1 min-h-0 overflow-hidden bg-binance-canvas text-binance-body">
      {/* Studio Sub-Header Bar */}
      <header className="flex items-center justify-between gap-3 px-4 py-2.5 bg-binance-card border-b border-binance-hairline flex-wrap shrink-0">
        <div className="flex items-center gap-3 flex-wrap">
          <div className="flex items-center gap-2">
            <Layers className="w-4 h-4 text-binance-yellow" />
            <span className="text-sm font-bold tracking-tight font-mono text-binance-body">
              {t("lbStudioTitle")}
            </span>
          </div>

          <nav aria-label="LB Studio views" className="flex gap-1">
            <button
              type="button"
              onClick={() => setSubView("inspector")}
              className={`inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-md text-xs font-medium transition border ${
                subView === "inspector"
                  ? "bg-binance-yellow/15 border-binance-yellow/40 text-binance-yellow font-semibold"
                  : "bg-binance-elevated border-binance-hairline text-binance-muted hover:text-binance-body"
              }`}
            >
              <Layers className="w-3.5 h-3.5" />
              <span>{t("lbTabInspector")}</span>
            </button>
            <button
              type="button"
              onClick={() => setSubView("batch")}
              className={`inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-md text-xs font-medium transition border ${
                subView === "batch"
                  ? "bg-binance-yellow/15 border-binance-yellow/40 text-binance-yellow font-semibold"
                  : "bg-binance-elevated border-binance-hairline text-binance-muted hover:text-binance-body"
              }`}
            >
              <FolderDown className="w-3.5 h-3.5" />
              <span>{t("lbTabBatch")}</span>
            </button>
          </nav>
        </div>

        <div className="flex items-center gap-2.5 flex-wrap">
          {bundle && (
            <div className="font-mono text-xs text-binance-muted">
              {bundle.fileName} · Unity {bundle.engineVersion || "?"}
            </div>
          )}

          <button
            type="button"
            onClick={handleOpenLb}
            disabled={loading}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-binance-elevated hover:bg-binance-hairline border border-binance-hairline text-xs font-medium text-binance-body transition disabled:opacity-50"
          >
            <FolderArchive className="w-3.5 h-3.5 text-binance-yellow" />
            <span>{loading ? t("lbLoading") : t("lbOpenFile")}</span>
          </button>

          <label
            className="inline-flex items-center gap-1.5 text-xs text-binance-muted cursor-pointer hover:text-binance-body"
            title={t("lbBackupBak")}
          >
            <input
              type="checkbox"
              checked={backupOriginal}
              onChange={(e) => setBackupOriginal(e.target.checked)}
              className="accent-binance-yellowSolid rounded"
            />
            <span>{t("lbBackupBak")}</span>
          </label>

          {bundle && hasBackup && (
            <button
              type="button"
              onClick={handleRestoreBackup}
              disabled={loading}
              title={t("lbRestoreBakTitle")}
              className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-md bg-binance-elevated hover:bg-binance-hairline border border-binance-hairline text-xs font-medium text-binance-body transition disabled:opacity-50"
            >
              <RotateCcw className="w-3.5 h-3.5 text-binance-yellow" />
              <span>{t("lbRestoreBak")}</span>
            </button>
          )}

          <button
            type="button"
            onClick={handleRepackLb}
            disabled={loading || !bundle || stagedCount === 0}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-binance-green hover:opacity-90 text-white font-semibold text-xs transition disabled:opacity-40 disabled:cursor-not-allowed"
          >
            <PackageCheck className="w-3.5 h-3.5" />
            <span>
              {t("lbRepackBtn")} {stagedCount > 0 ? `(${stagedCount})` : ""}
            </span>
          </button>
        </div>
      </header>

      {/* Notice / Status Banner */}
      {notice && (
        <div
          role="status"
          className={`px-4 py-1.5 text-xs border-b border-binance-hairline flex justify-between items-center shrink-0 ${
            notice.kind === "error"
              ? "bg-binance-red/15 text-binance-red"
              : notice.kind === "success"
                ? "bg-binance-green/15 text-binance-green"
                : "bg-binance-info/15 text-binance-info"
          }`}
        >
          <span className="truncate">{notice.text}</span>
          <button
            type="button"
            onClick={() => setNotice(null)}
            className="ml-3 font-semibold hover:underline shrink-0"
          >
            {t("lbDismiss")}
          </button>
        </div>
      )}

      {/* Main Studio Workspace */}
      <main className="flex-1 min-h-0 overflow-hidden">
        {subView === "inspector" ? (
          <div className="grid grid-cols-[1.25fr_1fr] h-full w-full">
            <AtlasViewer
              language={language}
              textures={bundle?.textures ?? []}
              selectedTexture={selectedTexture}
              atlasDataUrl={currentAtlasUrl}
              sprites={textureSprites}
              selectedSpriteId={selectedSpriteId}
              stagedIds={stagedIds}
              onSelectTexture={(tid) => setSelectedTextureId(tid)}
              onSelectSprite={(sid) => setSelectedSpriteId(sid)}
            />
            <InspectorPanel
              language={language}
              selectedTexture={selectedTexture}
              atlasDataUrl={currentAtlasUrl}
              sprites={textureSprites}
              selectedSprite={selectedSprite}
              stagedMap={stagedMap}
              fitMode={fitMode}
              onChangeFitMode={handleChangeFitMode}
              onSelectSprite={(sid) => setSelectedSpriteId(sid)}
              onReplaceTarget={handleReplaceTarget}
              onDeleteSprite={handleDeleteSprite}
              onRevertTarget={handleRevertTarget}
              onExportPng={handleExportPng}
            />
          </div>
        ) : (
          <BatchExtractView language={language} />
        )}
      </main>
    </div>
  );
}
