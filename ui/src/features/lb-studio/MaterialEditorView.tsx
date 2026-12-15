import { useEffect, useMemo, useRef, useState } from "react";
import { RotateCcw, Search, Sliders } from "lucide-react";
import type { AppLanguage, LbMaterialMeta } from "../../types";

interface MaterialEditorViewProps {
  language: AppLanguage;
  materials: LbMaterialMeta[];
  atlasUrls: Record<string, string>;
  onRequestTextureUrl: (textureId: string) => Promise<string>;
  stagedMaterialEdits: Record<string, Record<number, number[]>>;
  onStageProp: (pathId: string, offset: number, values: number[]) => void;
  onRevertMaterial: (pathId: string) => void;
}

function toHexColor(rgba: number[]): string {
  const clamp = (v: number) => Math.max(0, Math.min(255, Math.round(v * 255)));
  const r = clamp(rgba[0] ?? 1).toString(16).padStart(2, "0");
  const g = clamp(rgba[1] ?? 1).toString(16).padStart(2, "0");
  const b = clamp(rgba[2] ?? 1).toString(16).padStart(2, "0");
  return `#${r}${g}${b}`;
}

function fromHexColor(hex: string, alpha: number): number[] {
  const clean = hex.replace("#", "");
  if (clean.length !== 6) return [1, 1, 1, alpha];
  const r = parseInt(clean.slice(0, 2), 16) / 255;
  const g = parseInt(clean.slice(2, 4), 16) / 255;
  const b = parseInt(clean.slice(4, 6), 16) / 255;
  return [r, g, b, alpha];
}

export function MaterialEditorView({
  language,
  materials,
  atlasUrls,
  onRequestTextureUrl,
  stagedMaterialEdits,
  onStageProp,
  onRevertMaterial,
}: MaterialEditorViewProps) {
  const [query, setQuery] = useState("");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [texImg, setTexImg] = useState<HTMLImageElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return q ? materials.filter((m) => m.name.toLowerCase().includes(q)) : materials;
  }, [materials, query]);

  const selected = useMemo(
    () =>
      materials.find((m) => m.pathId === selectedId) ??
      (filtered.length > 0 ? filtered[0] : null),
    [materials, filtered, selectedId]
  );

  const matEdits = useMemo(
    () => (selected ? stagedMaterialEdits[selected.pathId] ?? {} : {}),
    [selected, stagedMaterialEdits]
  );
  const hasEdits = Object.keys(matEdits).length > 0;

  // Load texture image for preview when selected material changes
  useEffect(() => {
    let cancelled = false;
    const tid = selected?.texturePathId;
    if (!tid) {
      setTexImg(null);
      return;
    }
    const load = async () => {
      try {
        const url = atlasUrls[tid] ?? (await onRequestTextureUrl(tid));
        if (cancelled || !url) return;
        const img = new Image();
        img.onload = () => {
          if (!cancelled) setTexImg(img);
        };
        img.src = url;
      } catch {
        if (!cancelled) setTexImg(null);
      }
    };
    void load();
    return () => {
      cancelled = true;
    };
  }, [selected?.texturePathId, atlasUrls, onRequestTextureUrl]);

  // Render live shader preview (UV scale/offset, color tint, alpha cutoff)
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || !selected || !texImg) return;
    const size = 220;
    canvas.width = size;
    canvas.height = size;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const getProp = (match: (name: string, kind: string) => boolean) => {
      const p = selected.props.find((pr) => match(pr.name, pr.kind));
      return p ? matEdits[p.offset] ?? p.values : null;
    };

    const scale = getProp((n, k) => k === "tex_scale" && n.startsWith("_MainTex")) ?? [1, 1];
    const offset = getProp((n, k) => k === "tex_offset" && n.startsWith("_MainTex")) ?? [0, 0];
    const cutoff = (getProp((n, k) => k === "float" && n === "_Cutoff") ?? [0])[0];
    const tint =
      getProp((n, k) => k === "color" && (n === "_Color" || n === "_TintColor")) ?? [1, 1, 1, 1];

    // Draw source image into offscreen canvas to read pixels
    const off = document.createElement("canvas");
    off.width = size;
    off.height = size;
    const octx = off.getContext("2d");
    if (!octx) return;

    const sx = Math.abs(scale[0] ?? 1) < 1e-4 ? 1 : scale[0];
    const sy = Math.abs(scale[1] ?? 1) < 1e-4 ? 1 : scale[1];
    const ox = offset[0] ?? 0;
    const oy = offset[1] ?? 0;

    // Sample with UV transform
    octx.clearRect(0, 0, size, size);
    const pat = octx.createPattern(texImg, "repeat");
    if (pat) {
      octx.save();
      octx.scale(size / texImg.width / sx, size / texImg.height / sy);
      octx.translate(-ox * texImg.width, oy * texImg.height);
      octx.fillStyle = pat;
      octx.fillRect(
        ox * texImg.width,
        -oy * texImg.height,
        texImg.width * sx,
        texImg.height * sy
      );
      octx.restore();
    } else {
      octx.drawImage(texImg, 0, 0, size, size);
    }

    const imgData = octx.getImageData(0, 0, size, size);
    const d = imgData.data;
    const tr = tint[0] ?? 1;
    const tg = tint[1] ?? 1;
    const tb = tint[2] ?? 1;
    const ta = tint[3] ?? 1;

    for (let i = 0; i < d.length; i += 4) {
      const aNorm = (d[i + 3] / 255) * ta;
      if (aNorm < cutoff) {
        d[i + 3] = 0;
        continue;
      }
      d[i] = Math.min(255, Math.round(d[i] * tr));
      d[i + 1] = Math.min(255, Math.round(d[i + 1] * tg));
      d[i + 2] = Math.min(255, Math.round(d[i + 2] * tb));
      d[i + 3] = Math.min(255, Math.round(aNorm * 255));
    }

    ctx.clearRect(0, 0, size, size);
    ctx.putImageData(imgData, 0, 0);
  }, [selected, texImg, matEdits]);

  return (
    <div className="grid grid-cols-[320px_1fr] h-full w-full">
      {/* Left Material List */}
      <aside className="border-r border-binance-hairline bg-binance-elevated/40 flex flex-col min-h-0">
        <div className="p-2.5 border-b border-binance-hairline flex flex-col gap-2">
          <div className="text-[11px] font-semibold text-binance-body uppercase tracking-wider font-mono">
            {language === "vi" ? "Vật liệu & Shader" : "Materials / FX"} ({filtered.length})
          </div>
          <div className="relative">
            <Search className="w-3.5 h-3.5 text-binance-muted absolute left-2.5 top-1/2 -translate-y-1/2 pointer-events-none" />
            <input
              type="search"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={language === "vi" ? "Tìm material..." : "Filter materials..."}
              className="w-full pl-7 pr-2.5 py-1.5 rounded-md bg-binance-canvas border border-binance-hairline text-xs text-binance-body placeholder:text-binance-muted focus:outline-none focus:border-binance-yellow"
            />
          </div>
        </div>
        <div className="flex-1 overflow-y-auto p-1.5 flex flex-col gap-1">
          {filtered.length === 0 ? (
            <div className="p-4 text-center text-xs text-binance-muted">
              {language === "vi" ? "Không có Material nào" : "No materials found"}
            </div>
          ) : (
            filtered.map((m) => {
              const isActive = selected?.pathId === m.pathId;
              const isDirty = Boolean(
                stagedMaterialEdits[m.pathId] &&
                  Object.keys(stagedMaterialEdits[m.pathId]).length > 0
              );
              return (
                <button
                  key={m.pathId}
                  type="button"
                  onClick={() => setSelectedId(m.pathId)}
                  className={`w-full text-left px-2.5 py-2 rounded-md border text-xs transition flex items-center justify-between gap-2 ${
                    isActive
                      ? "bg-binance-yellow/10 border-binance-yellow/40 text-binance-body"
                      : "bg-binance-card/60 border-binance-hairline text-binance-body hover:bg-binance-elevated"
                  }`}
                >
                  <div className="min-w-0">
                    <div className="font-medium truncate">{m.name}</div>
                    <div className="font-mono text-[10px] text-binance-muted">
                      {m.props.length} props · ID {m.pathId}
                    </div>
                  </div>
                  {isDirty && (
                    <span className="px-1.5 py-0.5 rounded bg-binance-green/20 text-binance-green text-[10px] font-mono shrink-0">
                      MOD
                    </span>
                  )}
                </button>
              );
            })
          )}
        </div>
      </aside>

      {/* Right Property Editor + Live Preview */}
      <section className="flex flex-col min-h-0 overflow-y-auto p-4 gap-4 bg-binance-canvas">
        {selected ? (
          <>
            <div className="flex items-center justify-between gap-3 border-b border-binance-hairline pb-3">
              <div className="min-w-0">
                <div className="flex items-center gap-2">
                  <Sliders className="w-4 h-4 text-binance-yellow shrink-0" />
                  <h2 className="text-sm font-semibold text-binance-body truncate">
                    {selected.name}
                  </h2>
                </div>
                <div className="font-mono text-[11px] text-binance-muted mt-0.5">
                  ID {selected.pathId} · {selected.props.length}{" "}
                  {language === "vi" ? "thuộc tính" : "properties"}
                  {selected.texturePathId ? ` · Tex ${selected.texturePathId}` : ""}
                </div>
              </div>
              {hasEdits && (
                <button
                  type="button"
                  onClick={() => onRevertMaterial(selected.pathId)}
                  className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-md bg-binance-red/15 hover:bg-binance-red/25 border border-binance-red/40 text-binance-red text-xs font-medium transition shrink-0"
                >
                  <RotateCcw className="w-3.5 h-3.5" />
                  <span>{language === "vi" ? "Hoàn tác" : "Revert"}</span>
                </button>
              )}
            </div>

            {selected.texturePathId && (
              <div className="flex items-center gap-4 p-3 rounded-lg border border-binance-hairline bg-binance-elevated/40">
                <canvas
                  ref={canvasRef}
                  className="w-[160px] h-[160px] rounded border border-binance-hairline lb-checkerboard shrink-0"
                />
                <div className="text-xs text-binance-muted flex flex-col gap-1">
                  <div className="font-semibold text-binance-body">
                    {language === "vi" ? "Xem trước Material" : "Live Material Preview"}
                  </div>
                  <div>
                    {language === "vi"
                      ? "Hiển thị Texture với Tint Color, Alpha Cutoff và UV Scale/Offset hiện tại."
                      : "Renders the linked Texture2D with current Tint Color, Alpha Cutoff, and UV Scale/Offset."}
                  </div>
                </div>
              </div>
            )}

            <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
              {selected.props.map((prop) => {
                const current = matEdits[prop.offset] ?? prop.values;
                const isModified = Boolean(matEdits[prop.offset]);
                return (
                  <div
                    key={`${selected.pathId}-${prop.offset}`}
                    className={`p-3 rounded-lg border flex flex-col gap-2 ${
                      isModified
                        ? "border-binance-green/50 bg-binance-elevated"
                        : "border-binance-hairline bg-binance-card/50"
                    }`}
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="font-mono text-xs font-medium text-binance-body truncate">
                        {prop.name}
                      </span>
                      <span className="text-[10px] font-mono uppercase text-binance-muted">
                        {prop.kind}
                      </span>
                    </div>

                    {prop.kind === "float" && (
                      <input
                        type="number"
                        step="0.05"
                        value={current[0] ?? 0}
                        onChange={(e) => {
                          const v = parseFloat(e.target.value);
                          if (!Number.isNaN(v)) onStageProp(selected.pathId, prop.offset, [v]);
                        }}
                        className="w-full px-2 py-1 rounded bg-binance-canvas border border-binance-hairline text-xs font-mono text-binance-body focus:outline-none focus:border-binance-yellow"
                      />
                    )}

                    {(prop.kind === "tex_scale" || prop.kind === "tex_offset") && (
                      <div className="grid grid-cols-2 gap-2">
                        {["X", "Y"].map((axis, idx) => (
                          <label key={axis} className="flex items-center gap-1.5 text-xs">
                            <span className="text-binance-muted font-mono">{axis}</span>
                            <input
                              type="number"
                              step="0.05"
                              value={current[idx] ?? 0}
                              onChange={(e) => {
                                const v = parseFloat(e.target.value);
                                if (!Number.isNaN(v)) {
                                  const next = [...current];
                                  next[idx] = v;
                                  onStageProp(selected.pathId, prop.offset, next);
                                }
                              }}
                              className="w-full px-2 py-1 rounded bg-binance-canvas border border-binance-hairline text-xs font-mono text-binance-body focus:outline-none focus:border-binance-yellow"
                            />
                          </label>
                        ))}
                      </div>
                    )}

                    {prop.kind === "color" && (
                      <div className="flex items-center gap-2">
                        <input
                          type="color"
                          value={toHexColor(current)}
                          onChange={(e) =>
                            onStageProp(
                              selected.pathId,
                              prop.offset,
                              fromHexColor(e.target.value, current[3] ?? 1)
                            )
                          }
                          className="w-9 h-7 rounded border border-binance-hairline bg-transparent cursor-pointer"
                        />
                        <label className="flex items-center gap-1.5 text-xs flex-1">
                          <span className="text-binance-muted font-mono">Alpha</span>
                          <input
                            type="number"
                            min={0}
                            max={1}
                            step="0.05"
                            value={Number((current[3] ?? 1).toFixed(3))}
                            onChange={(e) => {
                              const v = parseFloat(e.target.value);
                              if (!Number.isNaN(v)) {
                                const next = [...current];
                                next[3] = Math.max(0, Math.min(1, v));
                                onStageProp(selected.pathId, prop.offset, next);
                              }
                            }}
                            className="w-full px-2 py-1 rounded bg-binance-canvas border border-binance-hairline text-xs font-mono text-binance-body focus:outline-none focus:border-binance-yellow"
                          />
                        </label>
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          </>
        ) : (
          <div className="m-auto text-xs text-binance-muted">
            {language === "vi"
              ? "Chọn một Material để chỉnh sửa thuộc tính."
              : "Select a Material to inspect and edit its shader properties."}
          </div>
        )}
      </section>
    </div>
  );
}
