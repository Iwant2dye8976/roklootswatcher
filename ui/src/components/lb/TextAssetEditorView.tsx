import { useEffect, useMemo, useState } from "react";
import { Check, Download, FileCode, RotateCcw, Search, Upload } from "lucide-react";
import type { AppLanguage, LbTextAssetContent, LbTextAssetMeta } from "../../types";
import * as api from "../../api/tauri";

interface TextAssetEditorViewProps {
  language: AppLanguage;
  textAssets: LbTextAssetMeta[];
  stagedTextIds: Set<string>;
  onStageText: (pathId: string, text: string) => Promise<void>;
  onStageSkelEdits: (pathId: string, edits: Array<[number, number]>) => Promise<void>;
  onReplaceFile: (pathId: string) => Promise<void>;
  onRevertText: (pathId: string) => Promise<void>;
  onExportFile: (pathId: string, defaultName: string) => Promise<void>;
}

export function TextAssetEditorView({
  language,
  textAssets,
  stagedTextIds,
  onStageText,
  onStageSkelEdits,
  onReplaceFile,
  onRevertText,
  onExportFile,
}: TextAssetEditorViewProps) {
  const [query, setQuery] = useState("");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [content, setContent] = useState<LbTextAssetContent | null>(null);
  const [draft, setDraft] = useState("");
  const [skelEdits, setSkelEdits] = useState<Record<number, number>>({});
  const [loading, setLoading] = useState(false);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return q ? textAssets.filter((t) => t.name.toLowerCase().includes(q)) : textAssets;
  }, [textAssets, query]);

  const selected = useMemo(
    () =>
      textAssets.find((t) => t.pathId === selectedId) ??
      (filtered.length > 0 ? filtered[0] : null),
    [textAssets, filtered, selectedId]
  );

  useEffect(() => {
    let cancelled = false;
    if (!selected) {
      setContent(null);
      setDraft("");
      setSkelEdits({});
      return;
    }
    setLoading(true);
    void api
      .lbGetTextAssetContent(selected.pathId)
      .then((res) => {
        if (!cancelled) {
          setContent(res);
          setDraft(res.text ?? "");
          setSkelEdits({});
        }
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [selected?.pathId, stagedTextIds]);

  const isDirty = selected ? stagedTextIds.has(selected.pathId) : false;
  const hasUnsavedDraft = Boolean(content?.isText && draft !== (content.text ?? ""));
  const pendingSkelEdits = Object.entries(skelEdits).map(
    ([off, val]) => [Number(off), val] as [number, number]
  );

  const setSkelFloat = (offset: number, rawVal: string) => {
    const v = parseFloat(rawVal);
    if (!Number.isNaN(v)) {
      setSkelEdits((prev) => ({ ...prev, [offset]: v }));
    }
  };

  return (
    <div className="grid grid-cols-[320px_1fr] h-full w-full">
      <aside className="border-r border-binance-hairline bg-binance-elevated/40 flex flex-col min-h-0">
        <div className="p-2.5 border-b border-binance-hairline flex flex-col gap-2">
          <div className="text-[11px] font-semibold text-binance-body uppercase tracking-wider font-mono">
            {language === "vi" ? "Text / Spine (.skel, .atlas)" : "Text / Spine"} ({filtered.length})
          </div>
          <div className="relative">
            <Search className="w-3.5 h-3.5 text-binance-muted absolute left-2.5 top-1/2 -translate-y-1/2 pointer-events-none" />
            <input
              type="search"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={language === "vi" ? "Tìm .skel, .atlas..." : "Filter .skel, .atlas..."}
              className="w-full pl-7 pr-2.5 py-1.5 rounded-md bg-binance-canvas border border-binance-hairline text-xs text-binance-body placeholder:text-binance-muted focus:outline-none focus:border-binance-yellow"
            />
          </div>
        </div>
        <div className="flex-1 overflow-y-auto p-1.5 flex flex-col gap-1">
          {filtered.length === 0 ? (
            <div className="p-4 text-center text-xs text-binance-muted">
              {language === "vi" ? "Không có TextAsset nào" : "No TextAssets found"}
            </div>
          ) : (
            filtered.map((ta) => {
              const isActive = selected?.pathId === ta.pathId;
              const isMod = stagedTextIds.has(ta.pathId);
              const badge = ta.name.toLowerCase().endsWith(".skel")
                ? "SKEL"
                : ta.isText
                  ? "TEXT"
                  : "BIN";
              return (
                <button
                  key={ta.pathId}
                  type="button"
                  onClick={() => setSelectedId(ta.pathId)}
                  className={`w-full text-left px-2.5 py-2 rounded-md border text-xs transition flex items-center justify-between gap-2 ${
                    isActive
                      ? "bg-binance-yellow/10 border-binance-yellow/40 text-binance-body"
                      : "bg-binance-card/60 border-binance-hairline text-binance-body hover:bg-binance-elevated"
                  }`}
                >
                  <div className="min-w-0">
                    <div className="font-medium truncate">{ta.name}</div>
                    <div className="font-mono text-[10px] text-binance-muted">
                      {ta.sizeBytes} B · {badge} · ID {ta.pathId}
                    </div>
                  </div>
                  {isMod && (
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

      <section className="flex flex-col min-h-0 p-4 gap-3 bg-binance-canvas overflow-y-auto">
        {selected && content ? (
          <>
            <div className="flex items-center justify-between gap-3 border-b border-binance-hairline pb-3 flex-wrap">
              <div className="min-w-0">
                <div className="flex items-center gap-2">
                  <FileCode className="w-4 h-4 text-binance-yellow shrink-0" />
                  <h2 className="text-sm font-semibold text-binance-body truncate">
                    {content.name}
                  </h2>
                </div>
                <div className="font-mono text-[11px] text-binance-muted mt-0.5">
                  ID {content.pathId} · {content.sizeBytes} bytes ·{" "}
                  {content.skel
                    ? `Spine ${content.skel.version}`
                    : content.isText
                      ? "UTF-8 Text"
                      : "Binary"}
                </div>
              </div>

              <div className="flex items-center gap-2 flex-wrap">
                {content.isText && (
                  <button
                    type="button"
                    disabled={!hasUnsavedDraft || loading}
                    onClick={() => void onStageText(content.pathId, draft)}
                    className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-md bg-binance-yellowSolid hover:bg-binance-yellowHover text-binance-ink font-semibold text-xs transition disabled:opacity-40"
                  >
                    <Check className="w-3.5 h-3.5" />
                    <span>{language === "vi" ? "Lưu sửa đổi" : "Apply Text"}</span>
                  </button>
                )}
                {content.skel && (
                  <button
                    type="button"
                    disabled={pendingSkelEdits.length === 0 || loading}
                    onClick={() => void onStageSkelEdits(content.pathId, pendingSkelEdits)}
                    className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-md bg-binance-yellowSolid hover:bg-binance-yellowHover text-binance-ink font-semibold text-xs transition disabled:opacity-40"
                  >
                    <Check className="w-3.5 h-3.5" />
                    <span>
                      {language === "vi"
                        ? `Áp dụng .skel (${pendingSkelEdits.length})`
                        : `Apply .skel (${pendingSkelEdits.length})`}
                    </span>
                  </button>
                )}
                <button
                  type="button"
                  onClick={() => void onReplaceFile(content.pathId)}
                  className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-md bg-binance-card hover:bg-binance-hairline border border-binance-hairline text-xs text-binance-body font-medium transition"
                >
                  <Upload className="w-3.5 h-3.5" />
                  <span>{language === "vi" ? "Thay tệp..." : "Replace File..."}</span>
                </button>
                <button
                  type="button"
                  onClick={() => void onExportFile(content.pathId, content.name)}
                  className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-md bg-binance-card hover:bg-binance-hairline border border-binance-hairline text-xs text-binance-body font-medium transition"
                >
                  <Download className="w-3.5 h-3.5" />
                  <span>{language === "vi" ? "Xuất tệp..." : "Export File..."}</span>
                </button>
                {isDirty && (
                  <button
                    type="button"
                    onClick={() => void onRevertText(content.pathId)}
                    className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-md bg-binance-red/15 hover:bg-binance-red/25 border border-binance-red/40 text-binance-red text-xs font-medium transition"
                  >
                    <RotateCcw className="w-3.5 h-3.5" />
                    <span>{language === "vi" ? "Hoàn tác" : "Revert"}</span>
                  </button>
                )}
              </div>
            </div>

            {content.isText ? (
              <textarea
                value={draft}
                onChange={(e) => setDraft(e.target.value)}
                spellCheck={false}
                className="flex-1 min-h-[320px] w-full p-3 rounded-lg bg-binance-elevated/60 border border-binance-hairline font-mono text-xs text-binance-body leading-relaxed focus:outline-none focus:border-binance-yellow resize-none"
              />
            ) : content.skel ? (
              <div className="flex flex-col gap-3">
                {/* Header Metadata */}
                <div className="grid grid-cols-2 md:grid-cols-4 gap-2 p-3 rounded-lg border border-binance-hairline bg-binance-elevated/40 text-xs">
                  <div>
                    <div className="text-[10px] font-mono text-binance-muted uppercase">Version</div>
                    <div className="font-mono font-semibold text-binance-body">
                      {content.skel.version}
                    </div>
                  </div>
                  <label className="flex flex-col gap-0.5">
                    <span className="text-[10px] font-mono text-binance-muted uppercase">Width</span>
                    <input
                      type="number"
                      step="1"
                      value={skelEdits[content.skel.widthOffset] ?? Number(content.skel.width.toFixed(2))}
                      onChange={(e) => setSkelFloat(content.skel!.widthOffset, e.target.value)}
                      className="px-2 py-1 rounded bg-binance-canvas border border-binance-hairline font-mono text-xs text-binance-body"
                    />
                  </label>
                  <label className="flex flex-col gap-0.5">
                    <span className="text-[10px] font-mono text-binance-muted uppercase">Height</span>
                    <input
                      type="number"
                      step="1"
                      value={
                        skelEdits[content.skel.widthOffset + 4] ??
                        Number(content.skel.height.toFixed(2))
                      }
                      onChange={(e) => setSkelFloat(content.skel!.widthOffset + 4, e.target.value)}
                      className="px-2 py-1 rounded bg-binance-canvas border border-binance-hairline font-mono text-xs text-binance-body"
                    />
                  </label>
                  {content.skel.fpsOffset != null && content.skel.fps != null && (
                    <label className="flex flex-col gap-0.5">
                      <span className="text-[10px] font-mono text-binance-muted uppercase">FPS</span>
                      <input
                        type="number"
                        step="1"
                        value={
                          skelEdits[content.skel.fpsOffset] ?? Number(content.skel.fps.toFixed(2))
                        }
                        onChange={(e) => setSkelFloat(content.skel!.fpsOffset!, e.target.value)}
                        className="px-2 py-1 rounded bg-binance-canvas border border-binance-hairline font-mono text-xs text-binance-body"
                      />
                    </label>
                  )}
                </div>

                {/* Bones Table */}
                <div className="rounded-lg border border-binance-hairline overflow-x-auto">
                  <table className="w-full text-xs">
                    <thead className="bg-binance-elevated/70 text-[10px] font-mono uppercase text-binance-muted">
                      <tr>
                        <th className="text-left px-2.5 py-2">Bone</th>
                        <th className="text-left px-2 py-2">Rot</th>
                        <th className="text-left px-2 py-2">X</th>
                        <th className="text-left px-2 py-2">Y</th>
                        <th className="text-left px-2 py-2">Scale X</th>
                        <th className="text-left px-2 py-2">Scale Y</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-binance-hairline">
                      {content.skel.bones.map((b) => (
                        <tr key={b.index} className="hover:bg-binance-elevated/30">
                          <td className="px-2.5 py-1.5 font-mono text-binance-body">
                            {b.name}
                            <span className="ml-1.5 text-[10px] text-binance-muted">
                              #{b.index}
                            </span>
                          </td>
                          {(
                            [
                              [0, b.rotation],
                              [4, b.x],
                              [8, b.y],
                              [12, b.scaleX],
                              [16, b.scaleY],
                            ] as Array<[number, number]>
                          ).map(([delta, orig]) => {
                            const off = b.floatOffset + delta;
                            const val = skelEdits[off] ?? Number(orig.toFixed(3));
                            return (
                              <td key={delta} className="px-1.5 py-1">
                                <input
                                  type="number"
                                  step={delta >= 12 ? "0.05" : "1"}
                                  value={val}
                                  onChange={(e) => setSkelFloat(off, e.target.value)}
                                  className="w-20 px-1.5 py-0.5 rounded bg-binance-canvas border border-binance-hairline font-mono text-xs text-binance-body focus:outline-none focus:border-binance-yellow"
                                />
                              </td>
                            );
                          })}
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </div>
            ) : (
              <div className="flex-1 flex flex-col gap-3 min-h-0">
                <div className="p-3 rounded-lg border border-binance-hairline bg-binance-elevated/40 text-xs text-binance-muted">
                  {language === "vi"
                    ? "Tệp nhị phân. Hãy nhấn Xuất tệp để chỉnh sửa, rồi nhấn Thay tệp để nạp lại và Repack .lb."
                    : "Binary asset. Use Export File to edit externally, then Replace File and Repack .lb."}
                </div>
                <pre className="flex-1 overflow-auto p-3 rounded-lg bg-binance-elevated/60 border border-binance-hairline font-mono text-[11px] text-binance-muted leading-relaxed">
                  {content.hexPreview}
                </pre>
              </div>
            )}
          </>
        ) : (
          <div className="m-auto text-xs text-binance-muted">
            {language === "vi"
              ? "Chọn một TextAsset (.skel, .atlas, .txt) để xem hoặc chỉnh sửa."
              : "Select a TextAsset (.skel, .atlas, .txt) to inspect or edit."}
          </div>
        )}
      </section>
    </div>
  );
}
