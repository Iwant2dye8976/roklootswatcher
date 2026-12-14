import { useEffect, useMemo, useState } from "react";
import { Download, Grid, ImagePlus, RotateCcw, Scan, Search, Trash2 } from "lucide-react";
import type {
  AppLanguage,
  LbFitMode,
  LbSpriteMeta,
  LbStagedPreview,
  LbTextureMeta,
} from "../../types";
import { useI18n } from "../../i18n";
import { SpriteThumbnail } from "./SpriteThumbnail";

interface InspectorPanelProps {
  language: AppLanguage;
  selectedTexture: LbTextureMeta | null;
  atlasDataUrl: string | null;
  sprites: LbSpriteMeta[];
  selectedSprite: LbSpriteMeta | null;
  selectedSpriteIds: Set<string>;
  stagedMap: Record<string, LbStagedPreview>;
  fitMode: LbFitMode;
  onChangeFitMode: (mode: LbFitMode) => void;
  onSelectSprite: (
    spriteId: string | null,
    opts?: { toggle?: boolean; range?: boolean; orderedIds?: string[] }
  ) => void;
  onSelectManySprites: (spriteIds: string[]) => void;
  onReplaceTarget: (kind: "sprite" | "texture", id: string) => void;
  onDeleteSprite: (spriteId: string) => void;
  onRevertTarget: (id: string, textureId: string) => void;
  onBatchReplaceSprites: (spriteIds: string[]) => void;
  onBatchDeleteSprites: (spriteIds: string[]) => void;
  onBatchRevertSprites: (spriteIds: string[], textureId: string) => void;
  onBatchExportSprites: (spriteIds: string[]) => void;
  onRenameSprite: (spriteId: string, newName: string) => void;
  onSliceTexture: (
    textureId: string,
    mode: "islands" | "grid" | "clear",
    cols?: number,
    rows?: number
  ) => void;
  onExportPng: (kind: "sprite" | "texture", id: string, defaultName: string) => void;
}

export function InspectorPanel({
  language,
  selectedTexture,
  atlasDataUrl,
  sprites,
  selectedSprite,
  selectedSpriteIds,
  stagedMap,
  fitMode,
  onChangeFitMode,
  onSelectSprite,
  onSelectManySprites,
  onReplaceTarget,
  onDeleteSprite,
  onRevertTarget,
  onBatchReplaceSprites,
  onBatchDeleteSprites,
  onBatchRevertSprites,
  onBatchExportSprites,
  onRenameSprite,
  onSliceTexture,
  onExportPng,
}: InspectorPanelProps) {
  const { t } = useI18n(language);
  const [query, setQuery] = useState("");
  const [stagedOnly, setStagedOnly] = useState(false);
  const [atlasImg, setAtlasImg] = useState<HTMLImageElement | null>(null);
  const [sliceCols, setSliceCols] = useState(4);
  const [sliceRows, setSliceRows] = useState(4);
  const [editingName, setEditingName] = useState("");

  useEffect(() => {
    setEditingName(selectedSprite?.name ?? "");
  }, [selectedSprite?.pathId, selectedSprite?.name]);

  const sanitizeFilename = (raw: string) =>
    raw.replace(/[<>:"/\\|?*\x00-\x1f]/g, "_").trim() || "sprite";

  useEffect(() => {
    if (!atlasDataUrl) {
      setAtlasImg(null);
      return;
    }
    const img = new Image();
    img.onload = () => setAtlasImg(img);
    img.src = atlasDataUrl;
  }, [atlasDataUrl]);

  const filteredSprites = useMemo(() => {
    const q = query.trim().toLowerCase();
    return sprites.filter((sp) => {
      if (stagedOnly && !stagedMap[sp.pathId]) return false;
      if (q && !sp.name.toLowerCase().includes(q) && !sp.pathId.includes(q)) return false;
      return true;
    });
  }, [sprites, query, stagedOnly, stagedMap]);

  const multiSelectedIds = useMemo(() => Array.from(selectedSpriteIds), [selectedSpriteIds]);
  const multiStagedIds = useMemo(
    () => multiSelectedIds.filter((id) => Boolean(stagedMap[id])),
    [multiSelectedIds, stagedMap]
  );

  const activeTarget = selectedSprite
    ? {
        kind: "sprite" as const,
        id: selectedSprite.pathId,
        name: selectedSprite.name,
        width: selectedSprite.width,
        height: selectedSprite.height,
        coords: `(${selectedSprite.x}, ${selectedSprite.y})`,
        textureId: selectedSprite.texturePathId,
      }
    : selectedTexture
      ? {
          kind: "texture" as const,
          id: selectedTexture.pathId,
          name: selectedTexture.name,
          width: selectedTexture.width,
          height: selectedTexture.height,
          coords: "Full Texture2D",
          textureId: selectedTexture.pathId,
        }
      : null;

  const staged = activeTarget ? stagedMap[activeTarget.id] : undefined;

  return (
    <aside className="flex flex-col h-full min-h-0 min-w-0 overflow-hidden bg-binance-card">
      {/* Search & filter header */}
      <div className="px-3 py-2.5 border-b border-binance-hairline flex flex-col gap-2">
        <div className="flex items-center justify-between gap-2 flex-wrap">
          <h2 className="text-xs font-semibold text-binance-body uppercase tracking-wide font-mono">
            {t("lbSpritesHeader")} ({filteredSprites.length} / {sprites.length})
          </h2>
          <div className="flex items-center gap-2.5">
            {filteredSprites.length > 0 && (
              <div className="flex items-center gap-1.5 text-[11px]">
                <button
                  type="button"
                  onClick={() => onSelectManySprites(filteredSprites.map((s) => s.pathId))}
                  className="text-binance-yellow hover:underline font-medium"
                >
                  {language === "vi" ? "Chọn tất cả" : "Select all"}
                </button>
                {selectedSpriteIds.size > 0 && (
                  <>
                    <span className="text-binance-hairline">|</span>
                    <button
                      type="button"
                      onClick={() => onSelectSprite(null)}
                      className="text-binance-muted hover:text-binance-body hover:underline"
                    >
                      {language === "vi" ? `Bỏ chọn (${selectedSpriteIds.size})` : `Clear (${selectedSpriteIds.size})`}
                    </button>
                  </>
                )}
              </div>
            )}
            <label className="inline-flex items-center gap-1.5 text-xs text-binance-muted cursor-pointer hover:text-binance-body transition">
              <input
                type="checkbox"
                checked={stagedOnly}
                onChange={(e) => setStagedOnly(e.target.checked)}
                className="accent-binance-yellowSolid rounded"
              />
              <span>{t("lbModifiedOnly")}</span>
            </label>
          </div>
        </div>
        <div className="relative">
          <Search className="w-3.5 h-3.5 absolute left-2.5 top-1/2 -translate-y-1/2 text-binance-muted pointer-events-none" />
          <input
            type="search"
            aria-label={t("lbFilterSpritesPlaceholder")}
            placeholder={t("lbFilterSpritesPlaceholder")}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            className="w-full pl-8 pr-2.5 py-1.5 rounded-md bg-binance-canvas border border-binance-hairline text-xs text-binance-body placeholder:text-binance-muted focus:outline-none focus:border-binance-yellow"
          />
        </div>
      </div>

      {/* Scrollable Sprite Grid */}
      <div className="flex-1 overflow-y-auto p-2.5 grid grid-cols-[repeat(auto-fill,minmax(175px,1fr))] gap-2 content-start">
        {sprites.length === 0 ? (
          <div className="col-span-full p-5 text-center text-xs text-binance-muted">
            {selectedTexture ? t("lbNoSpritesOnTex") : t("lbNoBundleLoaded")}
          </div>
        ) : filteredSprites.length === 0 ? (
          <div className="col-span-full p-5 text-center text-xs text-binance-muted">
            {t("lbNoSpritesMatch")} "{query}".
          </div>
        ) : (
          filteredSprites.map((sp) => {
            const isSelected = selectedSpriteIds.has(sp.pathId);
            const isStaged = Boolean(stagedMap[sp.pathId]);
            return (
              <div
                key={sp.pathId}
                role="button"
                tabIndex={0}
                onClick={(e) => {
                  const orderedIds = filteredSprites.map((s) => s.pathId);
                  if (e.shiftKey) {
                    onSelectSprite(sp.pathId, { range: true, orderedIds });
                  } else if (e.ctrlKey || e.metaKey) {
                    onSelectSprite(sp.pathId, { toggle: true });
                  } else {
                    onSelectSprite(
                      isSelected && selectedSpriteIds.size === 1 ? null : sp.pathId
                    );
                  }
                }}
                onKeyDown={(e) => {
                  if (e.key === "Enter" || e.key === " ") {
                    e.preventDefault();
                    onSelectSprite(
                      isSelected && selectedSpriteIds.size === 1 ? null : sp.pathId
                    );
                  }
                }}
                style={{ contentVisibility: "auto", containIntrinsicSize: "auto 62px" }}
                className={`flex items-center gap-2 p-2 rounded-md border text-left min-w-0 transition cursor-pointer ${
                  isSelected
                    ? "border-binance-yellow bg-binance-yellow/15"
                    : isStaged
                      ? "border-binance-green/60 bg-binance-green/10"
                      : "border-binance-hairline bg-binance-elevated/60 hover:bg-binance-elevated"
                }`}
              >
                <input
                  type="checkbox"
                  aria-label={`Select ${sp.name}`}
                  checked={isSelected}
                  onClick={(e) => e.stopPropagation()}
                  onChange={() => onSelectSprite(sp.pathId, { toggle: true })}
                  className="accent-binance-yellowSolid rounded shrink-0 cursor-pointer"
                />
                <SpriteThumbnail atlasImg={atlasImg} sprite={sp} size={44} />
                <div className="min-w-0 flex-1">
                  <div
                    title={sp.name}
                    className="text-xs font-medium text-binance-body truncate"
                  >
                    {sp.name}
                  </div>
                  <div className="font-mono text-[11px] text-binance-muted">
                    {sp.width}×{sp.height}
                  </div>
                  {isStaged && (
                    <div className="text-[10px] font-semibold text-binance-green">
                      {t("lbModifiedBadge")}
                    </div>
                  )}
                </div>
              </div>
            );
          })
        )}
      </div>

      {/* Bottom Inspector */}
      <div className="border-t border-binance-hairline bg-binance-elevated/70 p-3 flex flex-col gap-2.5">
        {selectedSpriteIds.size > 1 && selectedTexture ? (
          <div className="flex flex-col gap-2.5">
            <div className="flex items-center justify-between gap-2">
              <div>
                <div className="text-[10px] text-binance-yellow uppercase tracking-wider font-mono font-semibold">
                  {language === "vi" ? "Chọn nhiều Sprite" : "Multi-Select Sprites"}
                </div>
                <div className="text-sm font-semibold text-binance-body">
                  {selectedSpriteIds.size}{" "}
                  {language === "vi" ? "sprite đã chọn" : "sprites selected"}
                </div>
              </div>
              <button
                type="button"
                onClick={() => onSelectSprite(null)}
                className="px-2 py-1 rounded-md bg-binance-card hover:bg-binance-hairline border border-binance-hairline text-xs text-binance-body transition shrink-0"
              >
                {language === "vi" ? "Bỏ chọn" : "Clear"}
              </button>
            </div>

            <div className="flex items-center gap-2 flex-wrap">
              <label htmlFor="lb-fit-mode-batch" className="text-xs text-binance-muted">
                {t("lbFitModeLabel")}
              </label>
              <select
                id="lb-fit-mode-batch"
                value={fitMode}
                onChange={(e) => onChangeFitMode(e.target.value as LbFitMode)}
                className="px-2 py-1 rounded-md bg-binance-canvas border border-binance-hairline text-xs text-binance-body focus:outline-none focus:border-binance-yellow"
              >
                <option value="stretch">{t("lbFitStretch")}</option>
                <option value="contain">{t("lbFitContain")}</option>
                <option value="cover">{t("lbFitCover")}</option>
                <option value="strict">{t("lbFitStrict")}</option>
                <option value="replace">{t("lbFitReplace")}</option>
              </select>

              <button
                type="button"
                onClick={() => onBatchReplaceSprites(multiSelectedIds)}
                className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-md bg-binance-yellowSolid hover:bg-binance-yellowHover text-binance-ink font-semibold text-xs transition"
              >
                <ImagePlus className="w-3.5 h-3.5" />
                <span>
                  {language === "vi"
                    ? `Thay thế (${selectedSpriteIds.size})`
                    : `Replace All (${selectedSpriteIds.size})`}
                </span>
              </button>

              <button
                type="button"
                onClick={() => onBatchDeleteSprites(multiSelectedIds)}
                className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-md bg-binance-red/15 hover:bg-binance-red/25 border border-binance-red/40 text-binance-red font-medium text-xs transition"
              >
                <Trash2 className="w-3.5 h-3.5" />
                <span>
                  {language === "vi"
                    ? `Xóa (${selectedSpriteIds.size})`
                    : `Delete All (${selectedSpriteIds.size})`}
                </span>
              </button>

              {multiStagedIds.length > 0 && (
                <button
                  type="button"
                  onClick={() => onBatchRevertSprites(multiStagedIds, selectedTexture.pathId)}
                  className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-md bg-binance-card hover:bg-binance-hairline border border-binance-hairline text-binance-body font-medium text-xs transition"
                >
                  <RotateCcw className="w-3.5 h-3.5" />
                  <span>
                    {t("lbRevert")} ({multiStagedIds.length})
                  </span>
                </button>
              )}

              <button
                type="button"
                onClick={() => onBatchExportSprites(multiSelectedIds)}
                className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-md bg-binance-card hover:bg-binance-hairline border border-binance-hairline text-binance-body font-medium text-xs transition"
              >
                <Download className="w-3.5 h-3.5" />
                <span>
                  {language === "vi"
                    ? `Xuất PNG (${selectedSpriteIds.size})`
                    : `Export Selected (${selectedSpriteIds.size})`}
                </span>
              </button>
            </div>
          </div>
        ) : activeTarget ? (
          <>
            <div className="flex justify-between items-start gap-2">
              <div className="min-w-0 flex-1">
                <div className="text-[10px] text-binance-muted uppercase tracking-wider font-mono">
                  {activeTarget.kind === "sprite"
                    ? t("lbSelectedSprite")
                    : t("lbSelectedTexture")}
                </div>
                {selectedSprite ? (
                  <input
                    type="text"
                    value={editingName}
                    onChange={(e) => setEditingName(e.target.value)}
                    onBlur={() => {
                      const trimmed = editingName.trim();
                      if (trimmed && trimmed !== selectedSprite.name) {
                        onRenameSprite(selectedSprite.pathId, trimmed);
                      } else {
                        setEditingName(selectedSprite.name);
                      }
                    }}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") {
                        e.currentTarget.blur();
                      }
                    }}
                    aria-label="Sprite name"
                    title="Rename sprite (used for PNG export)"
                    className="w-full px-1.5 py-0.5 rounded bg-binance-canvas border border-binance-hairline focus:border-binance-yellow focus:outline-none font-semibold text-sm text-binance-body"
                  />
                ) : (
                  <div
                    title={activeTarget.name}
                    className="font-semibold text-sm text-binance-body truncate"
                  >
                    {activeTarget.name}
                  </div>
                )}
                <div className="font-mono text-[11px] text-binance-muted">
                  {activeTarget.width}×{activeTarget.height} · {activeTarget.coords} · ID{" "}
                  {activeTarget.id}
                </div>
              </div>
              {selectedSprite && (
                <button
                  type="button"
                  onClick={() => onSelectSprite(null)}
                  className="px-2 py-1 rounded-md bg-binance-card hover:bg-binance-hairline border border-binance-hairline text-xs text-binance-body transition shrink-0"
                >
                  {t("lbSelectFullAtlas")}
                </button>
              )}
            </div>

            {/* Before / After comparison */}
            <div className="grid grid-cols-2 gap-2">
              <div className="border border-binance-hairline rounded-md p-1.5 bg-binance-canvas text-center">
                <div className="text-[11px] text-binance-muted mb-1">
                  {t("lbCurrentInAtlas")}
                </div>
                <div className="h-[84px] flex items-center justify-center">
                  {selectedSprite ? (
                    <SpriteThumbnail atlasImg={atlasImg} sprite={selectedSprite} size={78} />
                  ) : atlasDataUrl ? (
                    <img
                      src={atlasDataUrl}
                      alt={activeTarget.name}
                      className="lb-checkerboard max-w-full max-h-[78px] rounded border border-binance-hairline"
                    />
                  ) : null}
                </div>
              </div>

              <div
                className={`border rounded-md p-1.5 bg-binance-canvas text-center ${
                  staged ? "border-binance-green/70" : "border-binance-hairline"
                }`}
              >
                <div
                  className={`text-[11px] mb-1 ${
                    staged ? "text-binance-green font-medium" : "text-binance-muted"
                  }`}
                >
                  {staged
                    ? `${t("lbStagedSizeLabel")} (${staged.customWidth}×${staged.customHeight} → ${staged.targetWidth}×${staged.targetHeight})`
                    : t("lbReplacementPreview")}
                </div>
                <div className="h-[84px] flex items-center justify-center text-[11px] text-binance-muted">
                  {staged ? (
                    <img
                      src={staged.previewDataUrl}
                      alt="Staged replacement"
                      className="lb-checkerboard max-w-full max-h-[78px] rounded border border-binance-hairline"
                    />
                  ) : (
                    t("lbNoImageStaged")
                  )}
                </div>
              </div>
            </div>

            {/* Fit mode + Actions */}
            <div className="flex items-center gap-2 flex-wrap">
              <label htmlFor="lb-fit-mode" className="text-xs text-binance-muted">
                {t("lbFitModeLabel")}
              </label>
              <select
                id="lb-fit-mode"
                value={fitMode}
                onChange={(e) => onChangeFitMode(e.target.value as LbFitMode)}
                className="px-2 py-1 rounded-md bg-binance-canvas border border-binance-hairline text-xs text-binance-body focus:outline-none focus:border-binance-yellow"
              >
                <option value="stretch">{t("lbFitStretch")}</option>
                <option value="contain">{t("lbFitContain")}</option>
                <option value="cover">{t("lbFitCover")}</option>
                <option value="strict">{t("lbFitStrict")}</option>
                <option value="replace">{t("lbFitReplace")}</option>
              </select>

              <button
                type="button"
                onClick={() => onReplaceTarget(activeTarget.kind, activeTarget.id)}
                className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-md bg-binance-yellowSolid hover:bg-binance-yellowHover text-binance-ink font-semibold text-xs transition"
              >
                <ImagePlus className="w-3.5 h-3.5" />
                <span>{t("lbReplaceImage")}</span>
              </button>

              {activeTarget.kind === "sprite" && (
                <button
                  type="button"
                  onClick={() => onDeleteSprite(activeTarget.id)}
                  title={t("lbDeleteSpriteTitle")}
                  className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-md bg-binance-red/15 hover:bg-binance-red/25 border border-binance-red/40 text-binance-red font-medium text-xs transition"
                >
                  <Trash2 className="w-3.5 h-3.5" />
                  <span>{t("lbDeleteSprite")}</span>
                </button>
              )}

              {staged && (
                <button
                  type="button"
                  onClick={() => onRevertTarget(activeTarget.id, activeTarget.textureId)}
                  className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-md bg-binance-red/15 hover:bg-binance-red/25 border border-binance-red/40 text-binance-red font-medium text-xs transition"
                >
                  <RotateCcw className="w-3.5 h-3.5" />
                  <span>{t("lbRevert")}</span>
                </button>
              )}

              <button
                type="button"
                onClick={() =>
                  onExportPng(
                    activeTarget.kind,
                    activeTarget.id,
                    `${sanitizeFilename(activeTarget.name)}_${sanitizeFilename(activeTarget.id)}.png`
                  )
                }
                className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-md bg-binance-card hover:bg-binance-hairline border border-binance-hairline text-binance-body font-medium text-xs transition"
              >
                <Download className="w-3.5 h-3.5" />
                <span>{t("lbExportPng")}</span>
              </button>
            </div>

            {activeTarget.kind === "texture" && (
              <div className="flex items-center gap-2 flex-wrap pt-1 border-t border-binance-hairline">
                <button
                  type="button"
                  onClick={() => onSliceTexture(activeTarget.id, "islands")}
                  className="inline-flex items-center gap-1 px-2 py-1 rounded-md bg-binance-card hover:bg-binance-hairline border border-binance-hairline text-xs text-binance-body transition"
                  title="Auto-detect opaque island bounding rects"
                >
                  <Scan className="w-3.5 h-3.5" />
                  <span>Auto Islands</span>
                </button>
                <div className="inline-flex items-center gap-1 text-xs text-binance-muted">
                  <input
                    type="number"
                    min={1}
                    max={64}
                    value={sliceCols}
                    onChange={(e) =>
                      setSliceCols(Math.max(1, Math.min(64, Number(e.target.value) || 1)))
                    }
                    aria-label="Grid columns"
                    className="w-12 px-1.5 py-1 rounded bg-binance-canvas border border-binance-hairline text-xs text-binance-body text-center"
                  />
                  <span>×</span>
                  <input
                    type="number"
                    min={1}
                    max={64}
                    value={sliceRows}
                    onChange={(e) =>
                      setSliceRows(Math.max(1, Math.min(64, Number(e.target.value) || 1)))
                    }
                    aria-label="Grid rows"
                    className="w-12 px-1.5 py-1 rounded bg-binance-canvas border border-binance-hairline text-xs text-binance-body text-center"
                  />
                  <button
                    type="button"
                    onClick={() => onSliceTexture(activeTarget.id, "grid", sliceCols, sliceRows)}
                    className="inline-flex items-center gap-1 px-2 py-1 rounded-md bg-binance-card hover:bg-binance-hairline border border-binance-hairline text-xs text-binance-body transition"
                    title="Slice texture into a uniform grid"
                  >
                    <Grid className="w-3.5 h-3.5" />
                    <span>Slice Grid</span>
                  </button>
                </div>
                {sprites.some((s) => s.pathId.startsWith("virt:")) && (
                  <button
                    type="button"
                    onClick={() => onSliceTexture(activeTarget.id, "clear")}
                    className="px-2 py-1 rounded-md bg-binance-card hover:bg-binance-hairline border border-binance-hairline text-xs text-binance-muted hover:text-binance-body transition"
                  >
                    Clear Slices
                  </button>
                )}
              </div>
            )}
          </>
        ) : (
          <div className="text-xs text-binance-muted">{t("lbSelectTargetHint")}</div>
        )}
      </div>
    </aside>
  );
}
