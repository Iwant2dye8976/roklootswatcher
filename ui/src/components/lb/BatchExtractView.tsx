import { useEffect, useMemo, useState } from "react";
import { FolderOpen, Play, Search } from "lucide-react";
import type {
  AppLanguage,
  LbBatchProgress,
  LbBatchResult,
  LbFileEntry,
} from "../../types";
import * as api from "../../api/tauri";
import { useI18n } from "../../i18n";
import { useAppStore } from "../../store/appStore";

interface BatchExtractViewProps {
  language: AppLanguage;
}

const LS_BATCH_INPUT_KEY = "rok_lb_batch_input_dir";
const LS_BATCH_OUTPUT_KEY = "rok_lb_batch_output_dir";

export function BatchExtractView({ language }: BatchExtractViewProps) {
  const { t } = useI18n(language);
  const { addToast } = useAppStore();

  const [inputFolder, setInputFolder] = useState(() => {
    try {
      return localStorage.getItem(LS_BATCH_INPUT_KEY) ?? "";
    } catch {
      return "";
    }
  });
  const [outputFolder, setOutputFolder] = useState(() => {
    try {
      return localStorage.getItem(LS_BATCH_OUTPUT_KEY) ?? "";
    } catch {
      return "";
    }
  });
  const [jobs, setJobs] = useState(8);
  const [cleanRaw, setCleanRaw] = useState(true);
  const [files, setFiles] = useState<LbFileEntry[]>([]);
  const [selectedPaths, setSelectedPaths] = useState<Set<string>>(new Set());
  const [search, setSearch] = useState("");
  const [scanning, setScanning] = useState(false);
  const [running, setRunning] = useState(false);
  const [progress, setProgress] = useState<LbBatchProgress | null>(null);
  const [result, setResult] = useState<LbBatchResult | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    try {
      if (inputFolder) localStorage.setItem(LS_BATCH_INPUT_KEY, inputFolder);
    } catch {
      // ignore storage quota/availability errors
    }
  }, [inputFolder]);

  useEffect(() => {
    try {
      if (outputFolder) localStorage.setItem(LS_BATCH_OUTPUT_KEY, outputFolder);
    } catch {
      // ignore storage quota/availability errors
    }
  }, [outputFolder]);

  useEffect(() => {
    if (inputFolder && files.length === 0) {
      void scanFolder(inputFolder);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    api.onLbBatchProgress((p) => setProgress(p)).then((u) => {
      unlisten = u;
    });
    return () => {
      unlisten?.();
    };
  }, []);

  const filteredFiles = useMemo(() => {
    const q = search.trim().toLowerCase();
    if (!q) return files;
    return files.filter((f) => f.name.toLowerCase().includes(q));
  }, [files, search]);

  const scanFolder = async (folder: string) => {
    setError(null);
    setScanning(true);
    try {
      const list = await api.lbScanFolder(folder);
      setFiles(list);
      setSelectedPaths(new Set(list.map((f) => f.path)));
    } catch (e) {
      setError(String(e));
    } finally {
      setScanning(false);
    }
  };

  const handleBrowseInput = async () => {
    const folder = await api.lbPickFolder();
    if (!folder) return;
    setInputFolder(folder);
    await scanFolder(folder);
  };

  const handleBrowseOutput = async () => {
    const folder = await api.lbPickFolder();
    if (folder) setOutputFolder(folder);
  };

  const toggleFile = (path: string) => {
    setSelectedPaths((prev) => {
      const next = new Set(prev);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      return next;
    });
  };

  const selectFiltered = (checked: boolean) => {
    setSelectedPaths((prev) => {
      const next = new Set(prev);
      for (const f of filteredFiles) {
        if (checked) next.add(f.path);
        else next.delete(f.path);
      }
      return next;
    });
  };

  const handleRun = async () => {
    if (selectedPaths.size === 0 || !outputFolder.trim()) return;
    setRunning(true);
    setError(null);
    setResult(null);
    setProgress({ completed: 0, total: selectedPaths.size, currentFile: "", pngsSaved: 0 });
    try {
      const res = await api.lbBatchExtract(
        Array.from(selectedPaths),
        outputFolder.trim(),
        jobs,
        cleanRaw
      );
      setResult(res);
      addToast({
        type: "success",
        text: `${t("lbBatchCompleted")}: ${res.pngsSaved} PNG (${res.filesProcessed} .lb)`,
      });
    } catch (e) {
      const msg = String(e);
      setError(msg);
      addToast({ type: "error", text: msg });
    } finally {
      setRunning(false);
    }
  };

  const pct =
    progress && progress.total > 0
      ? Math.round((progress.completed / progress.total) * 100)
      : 0;

  return (
    <div className="h-full p-4 flex flex-col gap-3 max-w-[1100px] mx-auto w-full overflow-hidden">
      {/* Config Card */}
      <div className="bg-binance-card border border-binance-hairline rounded-lg p-3.5 flex flex-col gap-2.5">
        <div className="grid grid-cols-[120px_1fr_auto] gap-2 items-center">
          <label htmlFor="lb-batch-in" className="text-xs text-binance-muted font-medium">
            {t("lbInputFolder")}
          </label>
          <input
            id="lb-batch-in"
            value={inputFolder}
            onChange={(e) => setInputFolder(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && inputFolder.trim() && !scanning && !running) {
                scanFolder(inputFolder.trim());
              }
            }}
            placeholder={t("lbInputPlaceholder")}
            className="px-2.5 py-1.5 rounded-md bg-binance-canvas border border-binance-hairline text-xs text-binance-body placeholder:text-binance-muted focus:outline-none focus:border-binance-yellow"
          />
          <button
            type="button"
            onClick={handleBrowseInput}
            disabled={scanning || running}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-binance-elevated hover:bg-binance-hairline border border-binance-hairline text-xs text-binance-body font-medium transition disabled:opacity-50"
          >
            <FolderOpen className="w-3.5 h-3.5 text-binance-yellow" />
            <span>{scanning ? t("lbScanning") : t("lbBrowse")}</span>
          </button>

          <label htmlFor="lb-batch-out" className="text-xs text-binance-muted font-medium">
            {t("lbOutputFolder")}
          </label>
          <input
            id="lb-batch-out"
            value={outputFolder}
            onChange={(e) => setOutputFolder(e.target.value)}
            placeholder={t("lbOutputPlaceholder")}
            className="px-2.5 py-1.5 rounded-md bg-binance-canvas border border-binance-hairline text-xs text-binance-body placeholder:text-binance-muted focus:outline-none focus:border-binance-yellow"
          />
          <button
            type="button"
            onClick={handleBrowseOutput}
            disabled={running}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-binance-elevated hover:bg-binance-hairline border border-binance-hairline text-xs text-binance-body font-medium transition disabled:opacity-50"
          >
            <FolderOpen className="w-3.5 h-3.5 text-binance-yellow" />
            <span>{t("lbBrowse")}</span>
          </button>
        </div>

        <div className="flex items-center justify-between flex-wrap gap-3 pt-1">
          <div className="flex items-center gap-4">
            <label className="inline-flex items-center gap-1.5 text-xs">
              <span className="text-binance-muted">{t("lbThreads")}</span>
              <input
                type="number"
                min={1}
                max={32}
                value={jobs}
                onChange={(e) => setJobs(Math.max(1, Number(e.target.value) || 1))}
                className="w-16 px-2 py-1 rounded-md bg-binance-canvas border border-binance-hairline text-xs font-mono text-binance-body focus:outline-none focus:border-binance-yellow"
              />
            </label>
            <label className="inline-flex items-center gap-1.5 text-xs text-binance-body cursor-pointer">
              <input
                type="checkbox"
                checked={cleanRaw}
                onChange={(e) => setCleanRaw(e.target.checked)}
                className="accent-binance-yellowSolid rounded"
              />
              <span>{t("lbCleanRaw")}</span>
            </label>
          </div>

          <button
            type="button"
            onClick={handleRun}
            disabled={running || selectedPaths.size === 0 || !outputFolder.trim()}
            className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-md bg-binance-yellowSolid hover:bg-binance-yellowHover text-binance-ink font-semibold text-xs transition disabled:opacity-45 disabled:cursor-not-allowed"
          >
            <Play className="w-3.5 h-3.5" />
            <span>
              {running
                ? t("lbExtracting")
                : `${t("lbExtractSelected")} (${selectedPaths.size})`}
            </span>
          </button>
        </div>
      </div>

      {/* Progress Bar */}
      {(running || progress) && (
        <div className="bg-binance-card border border-binance-hairline rounded-lg p-3 flex flex-col gap-1.5">
          <div className="flex justify-between text-xs">
            <span className="font-mono text-binance-body">
              {progress?.completed ?? 0} / {progress?.total ?? 0} ({pct}%) —{" "}
              {progress?.currentFile || t("lbDone")}
            </span>
            <span className="font-mono text-binance-green font-semibold">
              {progress?.pngsSaved ?? 0} {t("lbPngsSaved")}
            </span>
          </div>
          <div className="h-2 rounded bg-binance-canvas overflow-hidden border border-binance-hairline">
            <div
              className={`h-full transition-all duration-150 ${
                result ? "bg-binance-green" : "bg-binance-yellowSolid"
              }`}
              style={{ width: `${pct}%` }}
            />
          </div>
          {result && (
            <div className="text-xs text-binance-green">
              {t("lbBatchCompleted")}: {result.pngsSaved} PNG / {result.filesProcessed} .lb →{" "}
              <span className="font-mono">{result.outDir}</span>
            </div>
          )}
        </div>
      )}

      {error && (
        <div className="px-3 py-2 rounded-md bg-binance-red/15 text-binance-red border border-binance-red/35 text-xs">
          {error}
        </div>
      )}

      {/* File List */}
      <div className="flex-1 min-h-0 bg-binance-card border border-binance-hairline rounded-lg flex flex-col overflow-hidden">
        <div className="px-3 py-2 border-b border-binance-hairline flex items-center justify-between gap-2">
          <div className="relative flex-1 max-w-[360px]">
            <Search className="w-3.5 h-3.5 absolute left-2.5 top-1/2 -translate-y-1/2 text-binance-muted pointer-events-none" />
            <input
              type="search"
              placeholder={t("lbSearchLbPlaceholder")}
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              className="w-full pl-8 pr-2.5 py-1.5 rounded-md bg-binance-canvas border border-binance-hairline text-xs text-binance-body placeholder:text-binance-muted focus:outline-none focus:border-binance-yellow"
            />
          </div>
          <div className="flex gap-1.5">
            <button
              type="button"
              onClick={() => selectFiltered(true)}
              className="px-2.5 py-1 rounded-md bg-binance-elevated hover:bg-binance-hairline border border-binance-hairline text-xs text-binance-body transition"
            >
              {t("lbSelectFiltered")} ({filteredFiles.length})
            </button>
            <button
              type="button"
              onClick={() => selectFiltered(false)}
              className="px-2.5 py-1 rounded-md bg-binance-elevated hover:bg-binance-hairline border border-binance-hairline text-xs text-binance-body transition"
            >
              {t("lbDeselectFiltered")}
            </button>
          </div>
        </div>

        <div className="flex-1 overflow-y-auto">
          {filteredFiles.length === 0 ? (
            <div className="p-6 text-center text-xs text-binance-muted">
              {files.length === 0 ? t("lbBrowseFolderHint") : t("lbNoLbMatch")}
            </div>
          ) : (
            filteredFiles.map((f) => (
              <label
                key={f.path}
                className="flex items-center justify-between px-3 py-1.5 border-b border-binance-hairline/50 cursor-pointer hover:bg-binance-elevated/50 text-xs transition"
              >
                <span className="inline-flex items-center gap-2 min-w-0">
                  <input
                    type="checkbox"
                    checked={selectedPaths.has(f.path)}
                    onChange={() => toggleFile(f.path)}
                    className="accent-binance-yellowSolid rounded shrink-0"
                  />
                  <span className="truncate text-binance-body">{f.name}</span>
                </span>
                <span className="font-mono text-[11px] text-binance-muted shrink-0 ml-2">
                  {(f.sizeBytes / (1024 * 1024)).toFixed(2)} MB
                </span>
              </label>
            ))
          )}
        </div>
      </div>
    </div>
  );
}
