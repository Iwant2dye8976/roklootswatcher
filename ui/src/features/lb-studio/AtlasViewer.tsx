import { memo, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { ChevronDown, Eye, EyeOff, Maximize2, Search, ZoomIn, ZoomOut } from "lucide-react";
import type { AppLanguage, LbSpriteMeta, LbTextureMeta } from "../../types";
import { useI18n } from "../../i18n";

interface AtlasViewerProps {
  language: AppLanguage;
  textures: LbTextureMeta[];
  selectedTexture: LbTextureMeta | null;
  atlasDataUrl: string | null;
  sprites: LbSpriteMeta[];
  selectedSpriteId: string | null;
  selectedSpriteIds: Set<string>;
  stagedIds: Set<string>;
  onSelectTexture: (textureId: string) => void;
  onSelectSprite: (spriteId: string | null, opts?: { toggle?: boolean }) => void;
}

interface AtlasSpriteBoxesProps {
  sprites: LbSpriteMeta[];
  selectedSpriteIds: Set<string>;
  stagedIds: Set<string>;
  zoom: number;
  onHoverSprite: (sp: LbSpriteMeta | null) => void;
  onSelectSprite: (spriteId: string | null, opts?: { toggle?: boolean }) => void;
}

const AtlasSpriteBoxes = memo(function AtlasSpriteBoxes({
  sprites,
  selectedSpriteIds,
  stagedIds,
  zoom,
  onHoverSprite,
  onSelectSprite,
}: AtlasSpriteBoxesProps) {
  const borderWidth = Math.max(1, Math.round(2 / zoom));
  return (
    <>
      {sprites.map((sp) => {
        const isSelected = selectedSpriteIds.has(sp.pathId);
        const isStaged = stagedIds.has(sp.pathId);
        const borderColor = isSelected
          ? "#fcd535"
          : isStaged
            ? "#0ecb81"
            : "rgba(148, 163, 184, 0.35)";
        return (
          <button
            key={sp.pathId}
            type="button"
            aria-label={`${sp.name} (${sp.width}x${sp.height})`}
            onMouseEnter={() => onHoverSprite(sp)}
            onMouseLeave={() => onHoverSprite(null)}
            onClick={(e) => {
              e.stopPropagation();
              onSelectSprite(sp.pathId, { toggle: e.ctrlKey || e.metaKey || e.shiftKey });
            }}
            className={
              isSelected || isStaged
                ? ""
                : "hover:!border-[#3b82f6] hover:!bg-blue-500/15"
            }
            style={{
              position: "absolute",
              left: sp.x,
              top: sp.y,
              width: sp.width,
              height: sp.height,
              padding: 0,
              border: `${borderWidth}px solid ${borderColor}`,
              background: isSelected
                ? "rgba(252, 213, 53, 0.2)"
                : isStaged
                  ? "rgba(14, 203, 129, 0.16)"
                  : "transparent",
              cursor: "pointer",
              outline: "none",
            }}
          />
        );
      })}
    </>
  );
});

export function AtlasViewer({
  language,
  textures,
  selectedTexture,
  atlasDataUrl,
  sprites,
  selectedSpriteId: _selectedSpriteId,
  selectedSpriteIds,
  stagedIds,
  onSelectTexture,
  onSelectSprite,
}: AtlasViewerProps) {
  const { t } = useI18n(language);
  const containerRef = useRef<HTMLDivElement>(null);
  const [zoom, setZoom] = useState(1);
  const [pan, setPan] = useState({ x: 24, y: 24 });
  const [dragging, setDragging] = useState(false);
  const dragStart = useRef({ x: 0, y: 0, panX: 0, panY: 0 });
  const [showBoxes, setShowBoxes] = useState(true);
  const [hoveredSprite, setHoveredSprite] = useState<LbSpriteMeta | null>(null);
  const [pickerOpen, setPickerOpen] = useState(false);
  const [texQuery, setTexQuery] = useState("");
  const pickerRef = useRef<HTMLDivElement>(null);
  const searchInputRef = useRef<HTMLInputElement>(null);

  const filteredTextures = useMemo(() => {
    const q = texQuery.trim().toLowerCase();
    if (!q) return textures;
    return textures.filter(
      (tex) => tex.name.toLowerCase().includes(q) || tex.pathId.includes(q)
    );
  }, [textures, texQuery]);

  useEffect(() => {
    if (!pickerOpen) return;
    searchInputRef.current?.focus();
    const onDocMouseDown = (e: MouseEvent) => {
      if (pickerRef.current && !pickerRef.current.contains(e.target as Node)) {
        setPickerOpen(false);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") setPickerOpen(false);
    };
    document.addEventListener("mousedown", onDocMouseDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("mousedown", onDocMouseDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [pickerOpen]);

  const fitToView = useCallback(() => {
    const el = containerRef.current;
    if (!el || !selectedTexture) return;
    const pad = 40;
    const availW = Math.max(100, el.clientWidth - pad);
    const availH = Math.max(100, el.clientHeight - pad);
    const s = Math.min(availW / selectedTexture.width, availH / selectedTexture.height, 1);
    const z = Math.max(0.1, Number(s.toFixed(2)));
    setZoom(z);
    setPan({
      x: Math.max(16, Math.floor((el.clientWidth - selectedTexture.width * z) / 2)),
      y: Math.max(16, Math.floor((el.clientHeight - selectedTexture.height * z) / 2)),
    });
  }, [selectedTexture]);

  useEffect(() => {
    fitToView();
  }, [selectedTexture?.pathId, fitToView]);

  const handleWheel = (e: React.WheelEvent) => {
    e.preventDefault();
    const factor = e.deltaY < 0 ? 1.15 : 0.87;
    setZoom((z) => Math.min(8, Math.max(0.1, Number((z * factor).toFixed(3)))));
  };

  const handleMouseDown = (e: React.MouseEvent) => {
    if (e.button !== 0) return;
    setDragging(true);
    dragStart.current = { x: e.clientX, y: e.clientY, panX: pan.x, panY: pan.y };
  };

  const handleMouseMove = (e: React.MouseEvent) => {
    if (!dragging) return;
    setPan({
      x: dragStart.current.panX + (e.clientX - dragStart.current.x),
      y: dragStart.current.panY + (e.clientY - dragStart.current.y),
    });
  };

  const handleMouseUp = () => setDragging(false);

  return (
    <div className="flex flex-col h-full min-h-0 min-w-0 overflow-hidden bg-binance-canvas border-r border-binance-hairline">
      {/* Top toolbar */}
      <div className="flex items-center justify-between gap-2.5 px-3 py-2 bg-binance-card border-b border-binance-hairline flex-wrap">
        <div ref={pickerRef} className="relative flex items-center gap-2 min-w-0">
          <span className="text-xs text-binance-muted shrink-0 font-medium">
            {t("lbTextureAtlas")}
          </span>
          <button
            type="button"
            aria-haspopup="listbox"
            aria-expanded={pickerOpen}
            disabled={textures.length === 0}
            onClick={() => {
              setPickerOpen((o) => !o);
              setTexQuery("");
            }}
            className="inline-flex items-center justify-between gap-2 min-w-[240px] max-w-[360px] px-2.5 py-1.5 rounded-md bg-binance-canvas border border-binance-hairline text-xs text-binance-body hover:border-binance-yellow/50 disabled:opacity-50 disabled:cursor-not-allowed transition text-left"
          >
            <span className="truncate">
              {selectedTexture
                ? `${selectedTexture.name} (${selectedTexture.width}×${selectedTexture.height}) — ${selectedTexture.spriteCount} sp`
                : t("lbNoTextures")}
            </span>
            <ChevronDown className="w-3.5 h-3.5 shrink-0 text-binance-muted" />
          </button>

          {pickerOpen && (
            <div
              role="listbox"
              aria-label="Texture and Atlas list"
              className="absolute top-[calc(100%+4px)] left-20 w-[380px] max-h-[360px] bg-binance-card border border-binance-hairline rounded-lg shadow-2xl z-50 flex flex-col overflow-hidden"
            >
              <div className="p-2 border-b border-binance-hairline relative">
                <Search className="w-3.5 h-3.5 absolute left-4 top-1/2 -translate-y-1/2 text-binance-muted pointer-events-none" />
                <input
                  ref={searchInputRef}
                  type="search"
                  aria-label={t("lbSearchTextures")}
                  placeholder={`${t("lbSearchTextures")} (${textures.length})`}
                  value={texQuery}
                  onChange={(e) => setTexQuery(e.target.value)}
                  className="w-full pl-8 pr-2.5 py-1.5 rounded-md bg-binance-canvas border border-binance-hairline text-xs text-binance-body placeholder:text-binance-muted focus:outline-none focus:border-binance-yellow"
                />
              </div>
              <div className="overflow-y-auto flex-1">
                {filteredTextures.length === 0 ? (
                  <div className="p-4 text-center text-xs text-binance-muted">
                    {t("lbNoTexturesMatch")} "{texQuery}"
                  </div>
                ) : (
                  filteredTextures.map((tex) => {
                    const isSelected = tex.pathId === selectedTexture?.pathId;
                    const isStaged = stagedIds.has(tex.pathId);
                    return (
                      <button
                        key={tex.pathId}
                        type="button"
                        role="option"
                        aria-selected={isSelected}
                        onClick={() => {
                          onSelectTexture(tex.pathId);
                          onSelectSprite(null);
                          setPickerOpen(false);
                        }}
                        className={`w-full flex items-center justify-between gap-2 px-3 py-2 border-b border-binance-hairline/50 text-xs text-left transition ${
                          isSelected
                            ? "bg-binance-yellow/15 text-binance-body font-semibold"
                            : "text-binance-body hover:bg-binance-elevated"
                        }`}
                      >
                        <span className="truncate" title={tex.name}>
                          {tex.name}
                        </span>
                        <span
                          className={`font-mono text-[11px] shrink-0 ${
                            isStaged ? "text-binance-green font-semibold" : "text-binance-muted"
                          }`}
                        >
                          {tex.width}×{tex.height} · {tex.spriteCount}sp{isStaged ? " · Mod" : ""}
                        </span>
                      </button>
                    );
                  })
                )}
              </div>
            </div>
          )}

          {selectedTexture && stagedIds.has(selectedTexture.pathId) && (
            <span className="text-[11px] px-1.5 py-0.5 rounded bg-binance-green/15 text-binance-green font-semibold border border-binance-green/30 shrink-0">
              {t("lbAtlasReplaced")}
            </span>
          )}
        </div>

        <div className="flex items-center gap-1.5">
          <button
            type="button"
            onClick={() => setShowBoxes((v) => !v)}
            title={t("lbToggleBoxesTitle")}
            className={`inline-flex items-center gap-1 px-2 py-1 rounded-md border text-xs font-medium transition ${
              showBoxes
                ? "bg-binance-yellow/15 border-binance-yellow/40 text-binance-yellow"
                : "bg-binance-elevated border-binance-hairline text-binance-muted hover:text-binance-body"
            }`}
          >
            {showBoxes ? <Eye className="w-3.5 h-3.5" /> : <EyeOff className="w-3.5 h-3.5" />}
            <span>{t("lbBoxes")}</span>
          </button>
          <button
            type="button"
            onClick={() => setZoom((z) => Math.max(0.1, Number((z / 1.25).toFixed(2))))}
            aria-label="Zoom out"
            className="p-1.5 rounded-md bg-binance-elevated hover:bg-binance-hairline border border-binance-hairline text-binance-body transition"
          >
            <ZoomOut className="w-3.5 h-3.5" />
          </button>
          <span className="font-mono min-w-[44px] text-center text-xs text-binance-body">
            {Math.round(zoom * 100)}%
          </span>
          <button
            type="button"
            onClick={() => setZoom((z) => Math.min(8, Number((z * 1.25).toFixed(2))))}
            aria-label="Zoom in"
            className="p-1.5 rounded-md bg-binance-elevated hover:bg-binance-hairline border border-binance-hairline text-binance-body transition"
          >
            <ZoomIn className="w-3.5 h-3.5" />
          </button>
          <button
            type="button"
            onClick={fitToView}
            title={t("lbFit")}
            className="inline-flex items-center gap-1 px-2 py-1 rounded-md bg-binance-elevated hover:bg-binance-hairline border border-binance-hairline text-xs text-binance-body transition"
          >
            <Maximize2 className="w-3.5 h-3.5" />
            <span>{t("lbFit")}</span>
          </button>
          <button
            type="button"
            onClick={() => setZoom(1)}
            title="100%"
            className="px-2 py-1 rounded-md bg-binance-elevated hover:bg-binance-hairline border border-binance-hairline text-xs font-mono text-binance-body transition"
          >
            1:1
          </button>
        </div>
      </div>

      {/* Interactive canvas viewport */}
      <div
        ref={containerRef}
        onWheel={handleWheel}
        onMouseDown={handleMouseDown}
        onMouseMove={handleMouseMove}
        onMouseUp={handleMouseUp}
        onMouseLeave={handleMouseUp}
        className={`relative flex-1 overflow-hidden bg-binance-canvas ${
          dragging ? "cursor-grabbing" : "cursor-grab"
        }`}
      >
        {selectedTexture && atlasDataUrl ? (
          <div
            style={{
              position: "absolute",
              left: 0,
              top: 0,
              transform: `translate(${pan.x}px, ${pan.y}px) scale(${zoom})`,
              transformOrigin: "0 0",
              width: selectedTexture.width,
              height: selectedTexture.height,
            }}
          >
            <img
              src={atlasDataUrl}
              alt={selectedTexture.name}
              draggable={false}
              className="lb-checkerboard block ring-1 ring-white/15"
              onClick={() => onSelectSprite(null)}
              style={{
                width: selectedTexture.width,
                height: selectedTexture.height,
                imageRendering: zoom >= 2 ? "pixelated" : "auto",
              }}
            />

            {showBoxes && (
              <AtlasSpriteBoxes
                sprites={sprites}
                selectedSpriteIds={selectedSpriteIds}
                stagedIds={stagedIds}
                zoom={zoom}
                onHoverSprite={setHoveredSprite}
                onSelectSprite={onSelectSprite}
              />
            )}
          </div>
        ) : (
          <div className="h-full flex items-center justify-center text-xs text-binance-muted px-6 text-center">
            {t("lbOpenHint")}
          </div>
        )}

        {/* Bottom hover status overlay */}
        {hoveredSprite && (
          <div className="font-mono absolute left-3 bottom-3 px-2.5 py-1.5 rounded-md bg-binance-card/95 border border-binance-hairline text-xs text-binance-body pointer-events-none shadow-lg">
            {hoveredSprite.name} — {hoveredSprite.width}×{hoveredSprite.height} @ (
            {hoveredSprite.x}, {hoveredSprite.y})
          </div>
        )}
      </div>
    </div>
  );
}
