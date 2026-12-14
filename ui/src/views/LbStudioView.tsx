import { useEffect, useMemo, useRef, useState } from "react";
import {
  Box,
  ChevronDown,
  FileCode,
  FolderArchive,
  FolderDown,
  History,
  Layers,
  PackageCheck,
  RotateCcw,
  Sliders,
  Star,
} from "lucide-react";
import type { LbBundleSummary, LbFitMode, LbMeshData, LbStagedPreview } from "../types";
import * as api from "../api/tauri";
import { useAppStore } from "../store/appStore";
import { useI18n } from "../i18n";
import { useConfirm } from "../components/ConfirmDialog";
import { AtlasViewer } from "../components/lb/AtlasViewer";
import { InspectorPanel } from "../components/lb/InspectorPanel";
import { BatchExtractView } from "../components/lb/BatchExtractView";
import { MeshViewer3D } from "../components/lb/MeshViewer3D";
import { MaterialEditorView } from "../components/lb/MaterialEditorView";
import { TextAssetEditorView } from "../components/lb/TextAssetEditorView";

type ActiveSubView = "inspector" | "3d" | "materials" | "text" | "batch";

const LS_RECENT_FILES_KEY = "rok_lb_recent_files";
const LS_FAVORITE_FILES_KEY = "rok_lb_favorite_files";
const MAX_RECENT_FILES = 15;

function readPathList(key: string): string[] {
  try {
    const raw = localStorage.getItem(key);
    const parsed = raw ? JSON.parse(raw) : [];
    return Array.isArray(parsed) ? parsed.filter((x): x is string => typeof x === "string") : [];
  } catch {
    return [];
  }
}

function baseName(p: string): string {
  const parts = p.split(/[\\/]/);
  return parts[parts.length - 1] || p;
}

export function LbStudioView() {
  const { language, addToast } = useAppStore();
  const { t } = useI18n(language);
  const { confirm } = useConfirm();

  const [subView, setSubView] = useState<ActiveSubView>("inspector");
  const [bundle, setBundle] = useState<LbBundleSummary | null>(null);
  const [selectedTextureId, setSelectedTextureId] = useState<string | null>(null);
  const [selectedSpriteId, setSelectedSpriteId] = useState<string | null>(null);
  const [selectedSpriteIds, setSelectedSpriteIds] = useState<Set<string>>(() => new Set());
  const [selectedMeshId, setSelectedMeshId] = useState<string | null>(null);
  const [meshData, setMeshData] = useState<LbMeshData | null>(null);
  const [meshLoading, setMeshLoading] = useState(false);
  const [deletedMeshIds, setDeletedMeshIds] = useState<Set<string>>(() => new Set());
  const [stagedMaterialEdits, setStagedMaterialEdits] = useState<
    Record<string, Record<number, number[]>>
  >({});
  const [stagedTextIds, setStagedTextIds] = useState<Set<string>>(() => new Set());
  const [recentFiles, setRecentFiles] = useState<string[]>(() => readPathList(LS_RECENT_FILES_KEY));
  const [favoriteFiles, setFavoriteFiles] = useState<string[]>(() =>
    readPathList(LS_FAVORITE_FILES_KEY)
  );
  const [recentOpen, setRecentOpen] = useState(false);
  const recentMenuRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    return () => {
      void api.lbClose();
    };
  }, []);

  useEffect(() => {
    if (!recentOpen) return;
    const onDocDown = (e: MouseEvent) => {
      if (recentMenuRef.current && !recentMenuRef.current.contains(e.target as Node)) {
        setRecentOpen(false);
      }
    };
    document.addEventListener("mousedown", onDocDown);
    return () => document.removeEventListener("mousedown", onDocDown);
  }, [recentOpen]);

  const toggleFavoriteFile = (path: string) => {
    setFavoriteFiles((prev) => {
      const next = prev.includes(path) ? prev.filter((p) => p !== path) : [path, ...prev];
      try {
        localStorage.setItem(LS_FAVORITE_FILES_KEY, JSON.stringify(next));
      } catch {
        // ignore
      }
      return next;
    });
  };

  const recordRecentFile = (path: string) => {
    setRecentFiles((prev) => {
      const next = [path, ...prev.filter((p) => p !== path)].slice(0, MAX_RECENT_FILES);
      try {
        localStorage.setItem(LS_RECENT_FILES_KEY, JSON.stringify(next));
      } catch {
        // ignore
      }
      return next;
    });
  };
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

  const effectiveSelectedTexture = useMemo(() => {
    if (!selectedTexture) return null;
    const staged = stagedMap[selectedTexture.pathId];
    if (!staged) return selectedTexture;
    return {
      ...selectedTexture,
      width: staged.targetWidth,
      height: staged.targetHeight,
    };
  }, [selectedTexture, stagedMap]);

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
  const stagedMaterialCount = Object.values(stagedMaterialEdits).filter(
    (m) => Object.keys(m).length > 0
  ).length;
  const stagedCount =
    stagedIds.size + deletedMeshIds.size + stagedMaterialCount + stagedTextIds.size;

  const currentAtlasUrl = selectedTexture
    ? atlasUrls[selectedTexture.pathId] || selectedTexture.dataUrl || null
    : null;

  useEffect(() => {
    if (!selectedTexture) return;
    const tid = selectedTexture.pathId;
    if (atlasUrls[tid] || selectedTexture.dataUrl) return;
    let cancelled = false;
    api
      .lbGetTextureDataUrl(tid)
      .then((url) => {
        if (!cancelled) {
          setAtlasUrls((prev) => ({ ...prev, [tid]: url }));
        }
      })
      .catch((e) => {
        if (!cancelled) {
          setNotice({ kind: "error", text: String(e) });
        }
      });
    return () => {
      cancelled = true;
    };
  }, [selectedTexture, atlasUrls]);

  const loadMesh = async (pathId: string) => {
    setSelectedMeshId(pathId);
    setMeshLoading(true);
    try {
      const data = await api.lbGetMeshData(pathId);
      setMeshData(data);
    } catch (e) {
      setMeshData(null);
      setNotice({ kind: "error", text: String(e) });
    } finally {
      setMeshLoading(false);
    }
  };

  const loadLbBundle = async (file: string) => {
    const summary = await api.lbOpenFile(file);
    const bakExists = await api.lbHasBackup(file);
    setBundle(summary);
    setHasBackup(bakExists);
    setSelectedTextureId(summary.textures[0]?.pathId ?? null);
    setSelectedSpriteId(null);
    setSelectedSpriteIds(new Set());
    setAtlasUrls({});
    setStagedMap({});
    setStagedPaths({});
    const firstMesh = summary.meshes?.[0]?.pathId ?? null;
    setSelectedMeshId(firstMesh);
    setMeshData(null);
    setDeletedMeshIds(new Set());
    setStagedMaterialEdits({});
    setStagedTextIds(new Set());
    if (firstMesh) {
      void loadMesh(firstMesh);
    }
    recordRecentFile(file);
    return summary;
  };

  const openFilePath = async (file: string) => {
    setRecentOpen(false);
    setLoading(true);
    setNotice(null);
    try {
      const summary = await loadLbBundle(file);
      const meshCount = summary.meshes?.length ?? 0;
      setSubView(summary.textures.length === 0 && meshCount > 0 ? "3d" : "inspector");
      setNotice({
        kind: "info",
        text: `${summary.fileName} (${summary.textures.length} textures, ${summary.sprites.length} sprites${meshCount > 0 ? `, ${meshCount} meshes` : ""})`,
      });
    } catch (e) {
      const msg = String(e);
      setNotice({ kind: "error", text: msg });
      addToast({ type: "error", text: msg });
    } finally {
      setLoading(false);
    }
  };

  const handleOpenLb = async () => {
    const file = await api.lbPickFile();
    if (!file) return;
    await openFilePath(file);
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

  const handleSelectSprite = (
    spriteId: string | null,
    opts?: { toggle?: boolean; range?: boolean; orderedIds?: string[] }
  ) => {
    if (!spriteId) {
      setSelectedSpriteId(null);
      setSelectedSpriteIds(new Set());
      return;
    }
    if (opts?.range && opts.orderedIds && selectedSpriteId) {
      const a = opts.orderedIds.indexOf(selectedSpriteId);
      const b = opts.orderedIds.indexOf(spriteId);
      if (a !== -1 && b !== -1) {
        const [lo, hi] = a <= b ? [a, b] : [b, a];
        setSelectedSpriteIds((prev) => {
          const next = new Set(prev);
          for (let i = lo; i <= hi; i++) next.add(opts.orderedIds![i]);
          return next;
        });
        setSelectedSpriteId(spriteId);
        return;
      }
    }
    if (opts?.toggle) {
      setSelectedSpriteIds((prev) => {
        const next = new Set(prev);
        if (next.has(spriteId)) {
          next.delete(spriteId);
        } else {
          next.add(spriteId);
        }
        const firstRemaining = next.values().next().value ?? null;
        setSelectedSpriteId(next.has(spriteId) ? spriteId : firstRemaining);
        return next;
      });
      return;
    }
    setSelectedSpriteId(spriteId);
    setSelectedSpriteIds(new Set([spriteId]));
  };

  const handleSelectManySprites = (spriteIds: string[]) => {
    setSelectedSpriteIds(new Set(spriteIds));
    setSelectedSpriteId(spriteIds[0] ?? null);
  };

  const handleBatchDeleteSprites = async (spriteIds: string[]) => {
    if (spriteIds.length === 0) return;
    setNotice(null);
    setLoading(true);
    try {
      const nextStaged: Record<string, LbStagedPreview> = {};
      let latestUrl: { tid: string; url: string } | null = null;
      for (const id of spriteIds) {
        const preview = await api.lbStageDeleteSprite(id);
        nextStaged[id] = preview;
        latestUrl = { tid: preview.texturePathId, url: preview.updatedAtlasDataUrl };
      }
      setStagedMap((prev) => ({ ...prev, ...nextStaged }));
      setStagedPaths((prev) => {
        const next = { ...prev };
        for (const id of spriteIds) delete next[id];
        return next;
      });
      if (latestUrl) {
        setAtlasUrls((prev) => ({ ...prev, [latestUrl!.tid]: latestUrl!.url }));
      }
      setNotice({
        kind: "info",
        text: `Deleted ${spriteIds.length} sprites → transparent`,
      });
    } catch (e) {
      setNotice({ kind: "error", text: String(e) });
    } finally {
      setLoading(false);
    }
  };

  const handleBatchReplaceSprites = async (spriteIds: string[]) => {
    if (spriteIds.length === 0) return;
    const imgPath = await api.lbPickImage();
    if (!imgPath) return;
    setNotice(null);
    setLoading(true);
    try {
      const nextStaged: Record<string, LbStagedPreview> = {};
      const nextPaths: Record<string, { kind: "sprite" | "texture"; path: string }> = {};
      let latestUrl: { tid: string; url: string } | null = null;
      for (const id of spriteIds) {
        const preview = await api.lbStageSpriteReplacement(id, imgPath, fitMode);
        nextStaged[id] = preview;
        nextPaths[id] = { kind: "sprite", path: imgPath };
        latestUrl = { tid: preview.texturePathId, url: preview.updatedAtlasDataUrl };
      }
      setStagedMap((prev) => ({ ...prev, ...nextStaged }));
      setStagedPaths((prev) => ({ ...prev, ...nextPaths }));
      if (latestUrl) {
        setAtlasUrls((prev) => ({ ...prev, [latestUrl!.tid]: latestUrl!.url }));
      }
      setNotice({
        kind: "success",
        text: `Replaced ${spriteIds.length} sprites [${fitMode}]`,
      });
    } catch (e) {
      setNotice({ kind: "error", text: String(e) });
    } finally {
      setLoading(false);
    }
  };

  const handleBatchRevertSprites = async (spriteIds: string[], textureId: string) => {
    if (spriteIds.length === 0) return;
    setNotice(null);
    setLoading(true);
    try {
      let updatedUrl = "";
      for (const id of spriteIds) {
        updatedUrl = await api.lbRevertStaged(id, textureId);
      }
      setStagedMap((prev) => {
        const next = { ...prev };
        for (const id of spriteIds) delete next[id];
        return next;
      });
      setStagedPaths((prev) => {
        const next = { ...prev };
        for (const id of spriteIds) delete next[id];
        return next;
      });
      if (updatedUrl) {
        setAtlasUrls((prev) => ({ ...prev, [textureId]: updatedUrl }));
      }
      setNotice({ kind: "info", text: `${t("lbRevert")} (${spriteIds.length})` });
    } catch (e) {
      setNotice({ kind: "error", text: String(e) });
    } finally {
      setLoading(false);
    }
  };

  const handleDeleteMeshes = async (pathIds: string[]) => {
    if (pathIds.length === 0) return;
    setNotice(null);
    try {
      const deleted = await api.lbStageDeleteMeshes(pathIds);
      setDeletedMeshIds(new Set(deleted));
      setNotice({
        kind: "info",
        text: `Staged ${pathIds.length} mesh(es) for deletion (${deleted.length} total)`,
      });
    } catch (e) {
      setNotice({ kind: "error", text: String(e) });
    }
  };

  const handleRevertDeletedMeshes = async (pathIds: string[]) => {
    if (pathIds.length === 0) return;
    setNotice(null);
    try {
      const deleted = await api.lbRevertDeletedMeshes(pathIds);
      setDeletedMeshIds(new Set(deleted));
      setNotice({ kind: "info", text: `${t("lbRevert")} (${pathIds.length})` });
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

  const handleSliceTexture = async (
    textureId: string,
    mode: "islands" | "grid" | "clear",
    cols = 4,
    rows = 4
  ) => {
    setNotice(null);
    try {
      const nextSprites = await api.lbSliceTexture(textureId, mode, cols, rows);
      setBundle((prev) => {
        if (!prev) return prev;
        const counts: Record<string, number> = {};
        for (const sp of nextSprites) {
          counts[sp.texturePathId] = (counts[sp.texturePathId] ?? 0) + 1;
        }
        return {
          ...prev,
          sprites: nextSprites,
          textures: prev.textures.map((tx) => ({
            ...tx,
            spriteCount: counts[tx.pathId] ?? 0,
          })),
        };
      });
      setSelectedSpriteId((prevId) =>
        prevId && nextSprites.some((s) => s.pathId === prevId) ? prevId : null
      );
      setSelectedSpriteIds(new Set());
      const texCount = nextSprites.filter((s) => s.texturePathId === textureId).length;
      setNotice({
        kind: "info",
        text: mode === "clear" ? "Cleared virtual slices" : `Detected ${texCount} sprite rects`,
      });
    } catch (e) {
      setNotice({ kind: "error", text: String(e) });
    }
  };

  const handleRenameSprite = async (spriteId: string, newName: string) => {
    setNotice(null);
    try {
      const updated = await api.lbRenameSprite(spriteId, newName);
      setBundle((prev) =>
        prev
          ? {
              ...prev,
              sprites: prev.sprites.map((s) => (s.pathId === spriteId ? updated : s)),
            }
          : prev
      );
    } catch (e) {
      setNotice({ kind: "error", text: String(e) });
    }
  };

  const handleBatchExportSprites = async (spriteIds: string[]) => {
    if (spriteIds.length === 0) return;
    const outDir = await api.lbPickFolder();
    if (!outDir) return;
    setNotice(null);
    try {
      const count = await api.lbExportSelectedSprites(spriteIds, outDir);
      const msg =
        language === "vi"
          ? `Đã xuất ${count} PNG → ${outDir}`
          : `Exported ${count} PNG(s) → ${outDir}`;
      setNotice({ kind: "success", text: msg });
      addToast({ type: "success", text: msg });
    } catch (e) {
      setNotice({ kind: "error", text: String(e) });
    }
  };

  const handleStageMaterialProp = async (
    pathId: string,
    offset: number,
    values: number[]
  ) => {
    setNotice(null);
    try {
      await api.lbStageMaterialProp(pathId, offset, values);
      setStagedMaterialEdits((prev) => ({
        ...prev,
        [pathId]: {
          ...(prev[pathId] ?? {}),
          [offset]: values,
        },
      }));
    } catch (e) {
      setNotice({ kind: "error", text: String(e) });
    }
  };

  const handleRevertMaterial = async (pathId: string) => {
    setNotice(null);
    try {
      await api.lbRevertMaterial(pathId);
      setStagedMaterialEdits((prev) => {
        const next = { ...prev };
        delete next[pathId];
        return next;
      });
      setNotice({ kind: "info", text: t("lbRevert") });
    } catch (e) {
      setNotice({ kind: "error", text: String(e) });
    }
  };

  const handleStageTextAsset = async (pathId: string, text: string) => {
    setNotice(null);
    try {
      const len = await api.lbStageTextAsset(pathId, text);
      setStagedTextIds((prev) => new Set(prev).add(pathId));
      setNotice({ kind: "success", text: `Staged TextAsset (${len} B)` });
    } catch (e) {
      setNotice({ kind: "error", text: String(e) });
    }
  };

  const handleReplaceTextAssetFile = async (pathId: string) => {
    const file = await api.lbPickAnyFile();
    if (!file) return;
    setNotice(null);
    try {
      const len = await api.lbStageTextAssetFile(pathId, file);
      setStagedTextIds((prev) => new Set(prev).add(pathId));
      setNotice({ kind: "success", text: `Staged ${baseName(file)} (${len} B)` });
    } catch (e) {
      setNotice({ kind: "error", text: String(e) });
    }
  };

  const handleRevertTextAsset = async (pathId: string) => {
    setNotice(null);
    try {
      await api.lbRevertTextAsset(pathId);
      setStagedTextIds((prev) => {
        const next = new Set(prev);
        next.delete(pathId);
        return next;
      });
      setNotice({ kind: "info", text: t("lbRevert") });
    } catch (e) {
      setNotice({ kind: "error", text: String(e) });
    }
  };

  const handleExportTextAsset = async (pathId: string, defaultName: string) => {
    const safeDefault = defaultName.replace(/[<>:"/\\|?*\x00-\x1f]/g, "_");
    const outPath = await api.lbPickSaveAnyFile(safeDefault);
    if (!outPath) return;
    setNotice(null);
    try {
      await api.lbExportTextAsset(pathId, outPath);
      const msg = `Saved → ${outPath}`;
      setNotice({ kind: "success", text: msg });
      addToast({ type: "success", text: msg });
    } catch (e) {
      setNotice({ kind: "error", text: String(e) });
    }
  };

  const handleStageSkelEdits = async (pathId: string, edits: Array<[number, number]>) => {
    setNotice(null);
    try {
      const len = await api.lbStageSkelEdits(pathId, edits);
      setStagedTextIds((prev) => new Set(prev).add(pathId));
      setNotice({ kind: "success", text: `Staged .skel edits (${len} B)` });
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
              onClick={() => setSubView("3d")}
              className={`inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-md text-xs font-medium transition border ${
                subView === "3d"
                  ? "bg-binance-yellow/15 border-binance-yellow/40 text-binance-yellow font-semibold"
                  : "bg-binance-elevated border-binance-hairline text-binance-muted hover:text-binance-body"
              }`}
            >
              <Box className="w-3.5 h-3.5" />
              <span>
                {language === "vi" ? "Mô hình 3D" : "3D Models"}
                {(bundle?.meshes?.length ?? 0) > 0 ? ` (${bundle?.meshes?.length})` : ""}
              </span>
            </button>
            <button
              type="button"
              onClick={() => setSubView("materials")}
              className={`inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-md text-xs font-medium transition border ${
                subView === "materials"
                  ? "bg-binance-yellow/15 border-binance-yellow/40 text-binance-yellow font-semibold"
                  : "bg-binance-elevated border-binance-hairline text-binance-muted hover:text-binance-body"
              }`}
            >
              <Sliders className="w-3.5 h-3.5" />
              <span>
                {language === "vi" ? "Vật liệu / FX" : "Materials / FX"}
                {(bundle?.materials?.length ?? 0) > 0 ? ` (${bundle?.materials?.length})` : ""}
              </span>
            </button>
            <button
              type="button"
              onClick={() => setSubView("text")}
              className={`inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-md text-xs font-medium transition border ${
                subView === "text"
                  ? "bg-binance-yellow/15 border-binance-yellow/40 text-binance-yellow font-semibold"
                  : "bg-binance-elevated border-binance-hairline text-binance-muted hover:text-binance-body"
              }`}
            >
              <FileCode className="w-3.5 h-3.5" />
              <span>
                {language === "vi" ? "Text / Spine" : "Text / Spine"}
                {(bundle?.textAssets?.length ?? 0) > 0 ? ` (${bundle?.textAssets?.length})` : ""}
              </span>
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

          <div ref={recentMenuRef} className="relative">
            <button
              type="button"
              onClick={() => setRecentOpen((o) => !o)}
              disabled={loading}
              className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-md bg-binance-elevated hover:bg-binance-hairline border border-binance-hairline text-xs font-medium text-binance-body transition disabled:opacity-50"
              title={language === "vi" ? "Tệp gần đây & Yêu thích" : "Recent & Favorite files"}
            >
              <History className="w-3.5 h-3.5 text-binance-yellow" />
              <span>{language === "vi" ? "Gần đây" : "Recent"}</span>
              <ChevronDown className="w-3 h-3 text-binance-muted" />
            </button>

            {recentOpen && (
              <div className="absolute left-0 top-[calc(100%+4px)] w-80 max-w-[calc(100vw-2rem)] max-h-96 overflow-y-auto bg-binance-card border border-binance-hairline rounded-lg shadow-2xl z-50 p-1.5 flex flex-col gap-1">
                {favoriteFiles.length > 0 && (
                  <div className="pb-1 border-b border-binance-hairline">
                    <div className="px-2 py-1 text-[10px] font-mono uppercase tracking-wider text-binance-yellow font-semibold">
                      {language === "vi" ? "Yêu thích" : "Favorites"}
                    </div>
                    {favoriteFiles.map((fp) => (
                      <div
                        key={`fav-${fp}`}
                        className="flex items-center gap-1.5 px-2 py-1 rounded hover:bg-binance-elevated text-xs group"
                      >
                        <button
                          type="button"
                          onClick={() => toggleFavoriteFile(fp)}
                          className="text-binance-yellow shrink-0"
                          title={language === "vi" ? "Bỏ yêu thích" : "Unfavorite"}
                        >
                          <Star className="w-3.5 h-3.5 fill-current" />
                        </button>
                        <button
                          type="button"
                          onClick={() => void openFilePath(fp)}
                          title={fp}
                          className="flex-1 min-w-0 text-left truncate text-binance-body"
                        >
                          {baseName(fp)}
                        </button>
                      </div>
                    ))}
                  </div>
                )}

                <div>
                  <div className="flex items-center justify-between px-2 py-1">
                    <span className="text-[10px] font-mono uppercase tracking-wider text-binance-muted font-semibold">
                      {language === "vi" ? "Đã mở gần đây" : "Recent Files"}
                    </span>
                    {recentFiles.length > 0 && (
                      <button
                        type="button"
                        onClick={() => {
                          setRecentFiles([]);
                          try {
                            localStorage.removeItem(LS_RECENT_FILES_KEY);
                          } catch {
                            // ignore
                          }
                        }}
                        className="text-[10px] text-binance-muted hover:text-binance-body hover:underline"
                      >
                        {language === "vi" ? "Xóa" : "Clear"}
                      </button>
                    )}
                  </div>
                  {recentFiles.length === 0 ? (
                    <div className="px-2 py-3 text-center text-xs text-binance-muted">
                      {language === "vi" ? "Chưa có tệp nào." : "No recent files yet."}
                    </div>
                  ) : (
                    recentFiles.map((fp) => {
                      const isFav = favoriteFiles.includes(fp);
                      return (
                        <div
                          key={`rec-${fp}`}
                          className="flex items-center gap-1.5 px-2 py-1 rounded hover:bg-binance-elevated text-xs"
                        >
                          <button
                            type="button"
                            onClick={() => toggleFavoriteFile(fp)}
                            className={`shrink-0 ${
                              isFav
                                ? "text-binance-yellow"
                                : "text-binance-muted hover:text-binance-yellow"
                            }`}
                            title={
                              isFav
                                ? language === "vi"
                                  ? "Bỏ yêu thích"
                                  : "Unfavorite"
                                : language === "vi"
                                  ? "Thêm yêu thích"
                                  : "Favorite"
                            }
                          >
                            <Star className={`w-3.5 h-3.5 ${isFav ? "fill-current" : ""}`} />
                          </button>
                          <button
                            type="button"
                            onClick={() => void openFilePath(fp)}
                            title={fp}
                            className="flex-1 min-w-0 text-left truncate text-binance-body"
                          >
                            {baseName(fp)}
                          </button>
                        </div>
                      );
                    })
                  )}
                </div>
              </div>
            )}
          </div>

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
              selectedTexture={effectiveSelectedTexture}
              atlasDataUrl={currentAtlasUrl}
              sprites={textureSprites}
              selectedSpriteId={selectedSpriteId}
              selectedSpriteIds={selectedSpriteIds}
              stagedIds={stagedIds}
              onSelectTexture={(tid) => {
                setSelectedTextureId(tid);
                handleSelectSprite(null);
              }}
              onSelectSprite={handleSelectSprite}
            />
            <InspectorPanel
              language={language}
              selectedTexture={effectiveSelectedTexture}
              atlasDataUrl={currentAtlasUrl}
              sprites={textureSprites}
              selectedSprite={selectedSprite}
              selectedSpriteIds={selectedSpriteIds}
              stagedMap={stagedMap}
              fitMode={fitMode}
              onChangeFitMode={handleChangeFitMode}
              onSelectSprite={handleSelectSprite}
              onSelectManySprites={handleSelectManySprites}
              onReplaceTarget={handleReplaceTarget}
              onDeleteSprite={handleDeleteSprite}
              onRevertTarget={handleRevertTarget}
              onBatchReplaceSprites={handleBatchReplaceSprites}
              onBatchDeleteSprites={handleBatchDeleteSprites}
              onBatchRevertSprites={handleBatchRevertSprites}
              onBatchExportSprites={(ids) => void handleBatchExportSprites(ids)}
              onRenameSprite={(sid, name) => void handleRenameSprite(sid, name)}
              onSliceTexture={(tid, mode, cols, rows) =>
                void handleSliceTexture(tid, mode, cols, rows)
              }
              onExportPng={handleExportPng}
            />
          </div>
        ) : subView === "3d" ? (
          <MeshViewer3D
            language={language}
            meshes={bundle?.meshes ?? []}
            selectedMeshId={selectedMeshId}
            meshData={meshData}
            deletedMeshIds={deletedMeshIds}
            loading={meshLoading}
            onSelectMesh={(pid) => void loadMesh(pid)}
            onDeleteMeshes={(ids) => void handleDeleteMeshes(ids)}
            onRevertDeletedMeshes={(ids) => void handleRevertDeletedMeshes(ids)}
          />
        ) : subView === "materials" ? (
          <MaterialEditorView
            language={language}
            materials={bundle?.materials ?? []}
            atlasUrls={atlasUrls}
            onRequestTextureUrl={async (tid) => {
              if (atlasUrls[tid]) return atlasUrls[tid];
              const url = await api.lbGetTextureDataUrl(tid);
              setAtlasUrls((prev) => ({ ...prev, [tid]: url }));
              return url;
            }}
            stagedMaterialEdits={stagedMaterialEdits}
            onStageProp={(pid, off, vals) => void handleStageMaterialProp(pid, off, vals)}
            onRevertMaterial={(pid) => void handleRevertMaterial(pid)}
          />
        ) : subView === "text" ? (
          <TextAssetEditorView
            language={language}
            textAssets={bundle?.textAssets ?? []}
            stagedTextIds={stagedTextIds}
            onStageText={handleStageTextAsset}
            onStageSkelEdits={handleStageSkelEdits}
            onReplaceFile={handleReplaceTextAssetFile}
            onRevertText={handleRevertTextAsset}
            onExportFile={handleExportTextAsset}
          />
        ) : (
          <BatchExtractView language={language} />
        )}
      </main>
    </div>
  );
}
