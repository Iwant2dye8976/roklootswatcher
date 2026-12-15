import React, { useState, useMemo, useCallback } from "react";
import {
  Activity,
  ArrowDownRight,
  ArrowUpRight,
  Sparkles,
  Clock,
  TrendingUp,
  ChevronRight,
  BarChart2,
  ArrowUpDown,
  ArrowUp,
  ArrowDown,
  Crosshair,
  Search,
  Shield,
  Zap,
  X,
} from "lucide-react";
import * as api from "../../api/tauri";
import { useAppStore } from "../../store/appStore";
import { useI18n, formatSpeedupMinutes } from "../../i18n";
import { BattleRecord } from "../../types";
import { ResourceIcon } from "../../components/ResourceIcon";
import { ChartZoomControls, useChartZoom } from "../../components/ChartZoomControls";
import { GatheringDashboardSection } from "./GatheringDashboardSection";
import { HospitalHealingCard } from "./HospitalHealingCard";
import { PvpDashboardSection } from "./PvpDashboardSection";
import {
  BenchmarkSortKey,
  getPvpChartRange,
  getTargetLevel,
  getTargetType,
  PvpChartNode,
  ResponsiveChartSvg,
} from "./chartUtils";

export { getPvpChartRange, PvpChartNode, ResponsiveChartSvg };

export const DashboardView: React.FC = () => {
  const {
    dashboard,
    language,
    setTab,
    setSelectedBattle,
    speedupUnit,
    mode,
    updateFilter,
    refreshDashboard,
  } = useAppStore();
  const { t } = useI18n(language);
  const isPvpMode = mode === "pvp";
  const isGatheringMode = mode === "gathering";
  const isPveCombatMode = !isPvpMode && !isGatheringMode;

  const [hoveredDayIdx, setHoveredDayIdx] = useState<number | null>(null);
  const [apViewMode, setApViewMode] = useState<"daily" | "weekly">("daily");
  const [hoveredLvlIdx, setHoveredLvlIdx] = useState<number | null>(null);
  const clearDayHover = useCallback(() => setHoveredDayIdx(null), []);
  const clearLvlHover = useCallback(() => setHoveredLvlIdx(null), []);
  const [bmSearch, setBmSearch] = useState("");
  const [bmSortKey, setBmSortKey] = useState<BenchmarkSortKey>("yield");
  const [bmSortDir, setBmSortDir] = useState<"asc" | "desc">("desc");

  const ap = dashboard?.ap_economics || {
    total_ap_consumed: 0,
    total_ap_recovered: 0,
    net_ap_spent: 0,
    rebate_pct: 0,
    speedup_mins_per_1k_ap: 0,
    gems_per_1k_ap: 0,
    daily_timeline: [],
    target_benchmarks: [],
  };

  const handleUpdateHealingConfig = async (
    bonus?: number,
    helps?: number,
    vip?: number
  ) => {
    try {
      await api.updateHealingConfig(bonus, helps, vip);
      await refreshDashboard();
    } catch (e) {
      console.error("Failed to update healing config:", e);
    }
  };

  const handleBenchmarkSort = (key: BenchmarkSortKey) => {
    if (bmSortKey === key) {
      setBmSortDir(bmSortDir === "desc" ? "asc" : "desc");
    } else {
      setBmSortKey(key);
      setBmSortDir("desc");
    }
  };

  const maxBenchmarkYield = useMemo(() => {
    const list = ap.target_benchmarks || [];
    if (list.length === 0) return 1;
    return Math.max(
      1,
      ...list.map((b) => b.speedup_mins_per_1k_ap || 0)
    );
  }, [ap.target_benchmarks]);

  const filteredBenchmarks = useMemo(() => {
    let list = ap.target_benchmarks || [];
    if (bmSearch.trim()) {
      const q = bmSearch.toLowerCase().trim();
      list = list.filter((b) => {
        const lvl = getTargetLevel(b);
        return (
          (b.target_name || "").toLowerCase().includes(q) ||
          (lvl > 0 && String(lvl).includes(q))
        );
      });
    }

    return list.toSorted((a, b) => {
      let cmp = 0;
      switch (bmSortKey) {
        case "target":
          cmp = (a.target_name || "").localeCompare(b.target_name || "");
          break;
        case "level":
          cmp = getTargetLevel(a) - getTargetLevel(b);
          break;
        case "ap":
          cmp = (a.unit_ap_cost || 0) - (b.unit_ap_cost || 0);
          break;
        case "runs":
          cmp = (a.battle_count || 0) - (b.battle_count || 0);
          break;
        case "yield":
          cmp =
            (a.speedup_mins_per_1k_ap || 0) -
            (b.speedup_mins_per_1k_ap || 0);
          break;
        case "wounded":
          cmp =
            (a.avg_severely_wounded || 0) -
            (b.avg_severely_wounded || 0);
          break;
        case "covenant":
          cmp = (a.covenant_drop_rate || 0) - (b.covenant_drop_rate || 0);
          break;
        case "rating": {
          const rankVal = (badge?: string) => {
            if (!badge) return 1;
            const b = String(badge);
            if (b.includes("S+")) return 4;
            if (b.includes("S")) return 3;
            if (b.includes("A")) return 2;
            return 1;
          };
          cmp = rankVal(a.tier_badge) - rankVal(b.tier_badge);
          break;
        }
      }
      return bmSortDir === "desc" ? -cmp : cmp;
    });
  }, [ap.target_benchmarks, bmSearch, bmSortKey, bmSortDir]);

  const dailyTimeline = ap.daily_timeline || [];

  // Transform AP timeline according to view mode
  const processedApTimeline = useMemo(() => {
    if (dailyTimeline.length === 0) return [];

    if (apViewMode === "weekly") {
      const chunks: typeof dailyTimeline = [];
      for (let i = 0; i < dailyTimeline.length; i += 7) {
        const slice = dailyTimeline.slice(i, i + 7);
        const startLabel = slice[0].date_label;
        const endLabel = slice[slice.length - 1].date_label;
        chunks.push({
          date_label:
            startLabel === endLabel ? startLabel : `${startLabel} - ${endLabel}`,
          ap_consumed: slice.reduce((sum, p) => sum + (p.ap_consumed || 0), 0),
          speedup_hours:
            Math.round(
              slice.reduce((sum, p) => sum + (p.speedup_hours || 0), 0) * 10
            ) / 10,
        });
      }
      return chunks;
    }

    return dailyTimeline;
  }, [dailyTimeline, apViewMode]);

  const apZoomState = useChartZoom(processedApTimeline.length, clearDayHover);
  const apRange = apZoomState.range;

  const visibleApTimeline = useMemo(
    () => processedApTimeline.slice(apRange.start, apRange.end),
    [processedApTimeline, apRange.start, apRange.end]
  );

  const maxApDaily = useMemo(() => {
    if (visibleApTimeline.length === 0) return 1000;
    return Math.max(
      1000,
      ...visibleApTimeline.map((p) => p.ap_consumed || 0)
    );
  }, [visibleApTimeline]);

  const maxSpdDaily = useMemo(() => {
    if (visibleApTimeline.length === 0) return 1;
    return Math.max(
      1,
      ...visibleApTimeline.map((p) => p.speedup_hours || 0)
    );
  }, [visibleApTimeline]);

  // SVG dimensions for Dual-Axis Combo Chart
  const svgViewWidth = 700;
  const svgViewHeight = 180;
  const chartPadLeft = 46;
  const chartPadRight = 46;
  const chartBaselineY = 152;
  const chartTopY = 16;
  const chartAvailH = chartBaselineY - chartTopY;
  const chartPlotWidth = svgViewWidth - chartPadLeft - chartPadRight;

  const comboChartPoints = useMemo(() => {
    if (visibleApTimeline.length === 0) return [];
    const count = visibleApTimeline.length;
    const stepX = count > 1 ? chartPlotWidth / (count - 1) : chartPlotWidth / 2;

    return visibleApTimeline.map((item, idx) => {
      const x = count > 1 ? chartPadLeft + idx * stepX : svgViewWidth / 2;
      const spd = item.speedup_hours || 0;
      const apConsumed = item.ap_consumed || 0;
      const lineY = chartBaselineY - (spd / maxSpdDaily) * chartAvailH;
      const barH = Math.max(3, (apConsumed / maxApDaily) * chartAvailH);
      const barY = chartBaselineY - barH;
      const barWidth = Math.max(10, Math.min(32, (chartPlotWidth / count) * 0.52));
      const yieldMinPer1k = apConsumed > 0 ? (spd * 60) / (apConsumed / 1000) : 0;

      return {
        idx,
        item,
        x,
        lineY,
        barY,
        barH,
        barWidth,
        spd,
        apConsumed,
        yieldMinPer1k,
      };
    });
  }, [visibleApTimeline, maxApDaily, maxSpdDaily, chartPlotWidth, chartAvailH]);

  const comboLinePath = useMemo(() => {
    if (comboChartPoints.length === 0) return "";
    if (comboChartPoints.length === 1) {
      const p = comboChartPoints[0];
      return `M ${p.x - 20} ${p.lineY} L ${p.x + 20} ${p.lineY}`;
    }
    let d = `M ${comboChartPoints[0].x} ${comboChartPoints[0].lineY}`;
    for (let i = 0; i < comboChartPoints.length - 1; i++) {
      const p0 = comboChartPoints[i];
      const p1 = comboChartPoints[i + 1];
      const mx = (p0.x + p1.x) / 2;
      d += ` C ${mx} ${p0.lineY}, ${mx} ${p1.lineY}, ${p1.x} ${p1.lineY}`;
    }
    return d;
  }, [comboChartPoints]);

  const comboAreaPath = useMemo(() => {
    if (comboChartPoints.length === 0) return "";
    if (comboChartPoints.length === 1) return "";
    const first = comboChartPoints[0];
    const last = comboChartPoints[comboChartPoints.length - 1];
    return `${comboLinePath} L ${last.x} ${chartBaselineY} L ${first.x} ${chartBaselineY} Z`;
  }, [comboLinePath, comboChartPoints]);

  // Aggregated level breakdown for speedups by target level (respects global filter)
  const speedupsByLevelData = useMemo(() => {
    const list = ap.target_benchmarks || [];
    type TargetTypeKey = "fort" | "motte" | "barbarian" | "other";

    const levelMap = new Map<
      number,
      {
        level: number;
        levelLabel: string;
        totalMins: number;
        totalBattles: number;
        targetNames: string[];
        byType: Map<TargetTypeKey, { mins: number; battles: number }>;
      }
    >();

    for (const b of list) {
      const lvl = getTargetLevel(b);
      const tType = getTargetType(b);
      const totalMins =
        b.total_speedup_mins !== undefined && b.total_speedup_mins !== null
          ? b.total_speedup_mins
          : Math.round((b.avg_speedup_mins || 0) * (b.battle_count || 0));
      const battles = b.battle_count || 0;
      const name = b.target_name || (lvl > 0 ? `Lvl ${lvl}` : "-");

      const existing = levelMap.get(lvl);
      if (existing) {
        existing.totalMins += totalMins;
        existing.totalBattles += battles;
        if (!existing.targetNames.includes(name)) {
          existing.targetNames.push(name);
        }
        const prevType = existing.byType.get(tType) || { mins: 0, battles: 0 };
        existing.byType.set(tType, {
          mins: prevType.mins + totalMins,
          battles: prevType.battles + battles,
        });
      } else {
        const byType = new Map<TargetTypeKey, { mins: number; battles: number }>();
        byType.set(tType, { mins: totalMins, battles });
        levelMap.set(lvl, {
          level: lvl,
          levelLabel: lvl > 0 ? `Lvl ${lvl}` : t("typeAll"),
          totalMins,
          totalBattles: battles,
          targetNames: [name],
          byType,
        });
      }
    }

    return Array.from(levelMap.values())
      .map((entry) => ({
        ...entry,
        typeBreakdown: Array.from(entry.byType.entries())
          .map(([type, stats]) => ({ type, ...stats }))
          .sort((a, b) => b.mins - a.mins),
      }))
      .sort((a, b) => a.level - b.level);
  }, [ap.target_benchmarks, t]);

  const lvlZoomState = useChartZoom(speedupsByLevelData.length, clearLvlHover);
  const lvlRange = lvlZoomState.range;

  const visibleSpeedupsByLevel = useMemo(
    () => speedupsByLevelData.slice(lvlRange.start, lvlRange.end),
    [speedupsByLevelData, lvlRange.start, lvlRange.end]
  );

  const maxLvlSpeedupMins = useMemo(() => {
    if (visibleSpeedupsByLevel.length === 0) return 60;
    return Math.max(1, ...visibleSpeedupsByLevel.map((d) => d.totalMins));
  }, [visibleSpeedupsByLevel]);

  const lvlSvgViewWidth = 700;
  const lvlSvgViewHeight = 160;
  const lvlPadLeft = 46;
  const lvlPadRight = 46;
  const lvlBaselineY = 132;
  const lvlTopY = 16;
  const lvlAvailH = lvlBaselineY - lvlTopY;
  const lvlPlotWidth = lvlSvgViewWidth - lvlPadLeft - lvlPadRight;

  const lvlChartPoints = useMemo(() => {
    if (visibleSpeedupsByLevel.length === 0) return [];
    const count = visibleSpeedupsByLevel.length;
    // When there are few levels (e.g. 2 levels), cap the max distance between bars
    // and center the group in the plot area so bars don't stretch to the far edges.
    const maxSpacing = 100;
    const naturalStep = count > 1 ? lvlPlotWidth / (count - 1) : 0;
    const actualStep = count > 1 ? Math.min(maxSpacing, naturalStep) : 0;
    const groupWidth = (count - 1) * actualStep;
    const groupStartX = (lvlSvgViewWidth - groupWidth) / 2;

    return visibleSpeedupsByLevel.map((item, idx) => {
      const x = count > 1 ? groupStartX + idx * actualStep : lvlSvgViewWidth / 2;
      const barH = Math.max(
        4,
        (item.totalMins / maxLvlSpeedupMins) * lvlAvailH
      );
      const barY = lvlBaselineY - barH;
      const barWidth = Math.max(
        18,
        Math.min(36, (lvlPlotWidth / Math.max(count, 4)) * 0.45)
      );
      const avgMins =
        item.totalBattles > 0 ? item.totalMins / item.totalBattles : 0;

      return {
        idx,
        item,
        x,
        barY,
        barH,
        barWidth,
        avgMins,
      };
    });
  }, [
    visibleSpeedupsByLevel,
    maxLvlSpeedupMins,
    lvlPlotWidth,
    lvlAvailH,
    lvlBaselineY,
    lvlSvgViewWidth,
  ]);

  if (!dashboard) {
    return (
      <div className="flex-1 flex items-center justify-center p-8 text-binance-muted font-mono text-xs">
        Connecting to telemetry stream...
      </div>
    );
  }

  const d = dashboard;
  const pvpStats = d.pvp_stats;

  const formatSpeedup = (mins: number) =>
    formatSpeedupMinutes(mins || 0, speedupUnit, language);

  const totalCounts = Math.max(
    1,
    (d.motte_count || 0) +
      (d.fort_count || 0) +
      (d.barb_count || 0) +
      (d.gathering_count || 0) +
      (d.pvp_count || 0)
  );
  const mottePct = ((d.motte_count || 0) / totalCounts) * 100;
  const fortPct = ((d.fort_count || 0) / totalCounts) * 100;
  const barbPct = ((d.barb_count || 0) / totalCounts) * 100;
  const gatherPct = ((d.gathering_count || 0) / totalCounts) * 100;
  const pvpPct = ((d.pvp_count || 0) / totalCounts) * 100;

  const topItemsList = d.top_items || [];
  const maxItemQty = Math.max(
    1,
    ...topItemsList.slice(0, 10).map((it) => it.total_quantity || 0)
  );

  const renderSortHeader = (
    label: string,
    key: BenchmarkSortKey,
    align: "left" | "center" | "right" = "center"
  ) => {
    const isActive = bmSortKey === key;
    return (
      <th
        onClick={() => handleBenchmarkSort(key)}
        className={`pb-2 font-medium cursor-pointer select-none transition-colors hover:text-binance-yellow ${
          align === "left"
            ? "text-left"
            : align === "right"
            ? "text-right"
            : "text-center"
        } ${isActive ? "text-binance-yellow font-semibold" : "text-binance-muted"}`}
      >
        <div
          className={`inline-flex items-center gap-1 ${
            align === "left"
              ? "justify-start"
              : align === "right"
              ? "justify-end"
              : "justify-center"
          }`}
        >
          <span>{label}</span>
          {isActive ? (
            bmSortDir === "desc" ? (
              <ArrowDown className="w-3 h-3 text-binance-yellow" />
            ) : (
              <ArrowUp className="w-3 h-3 text-binance-yellow" />
            )
          ) : (
            <ArrowUpDown className="w-2.5 h-2.5 opacity-40 hover:opacity-100" />
          )}
        </div>
      </th>
    );
  };

  return (
    <div className="flex-1 overflow-y-auto p-4 sm:p-5 space-y-4 bg-binance-canvas select-none font-sans text-binance-body">
      {/* 1. View Header */}
      <div className="flex items-center justify-between border-b border-binance-hairline pb-3">
        <div className="flex items-center gap-2.5">
          <h1 className="text-xs sm:text-sm font-bold tracking-wider text-binance-body uppercase font-mono">
            {t("dashTitle")}
          </h1>
        </div>

        <div className="flex items-center gap-2 text-[11px] font-mono text-binance-muted">
          <Activity className="w-3.5 h-3.5 text-binance-green" />
          <span className="hidden sm:inline">
            {isPvpMode
              ? t("pvpTotalBattles")
              : isGatheringMode
              ? t("gatheringTotalTrips")
              : t("vaultEncounters")}
          </span>
          <span className="text-binance-yellow font-bold tabular-nums">
            {(isPvpMode
              ? (pvpStats?.total_battles || 0)
              : isGatheringMode
              ? (d.gathering_count || 0)
              : (d.total_battles || 0)
            ).toLocaleString()}
          </span>
        </div>
      </div>

      {/* 2. Primary 6-Metric Ribbon (PvE Combat Only) */}
      {isPveCombatMode && (
        <div className="grid grid-cols-2 sm:grid-cols-3 xl:grid-cols-6 gap-3">
        <div className="p-3.5 rounded-md bg-binance-card border border-binance-hairline flex flex-col justify-between hover:border-binance-yellow/40 transition">
          <div className="flex items-center justify-between text-[11px] text-binance-muted">
            <span className="font-medium">{t("cardBattles")}</span>
          </div>
          <div className="my-1.5">
            <div className="text-xl sm:text-2xl font-bold font-mono tabular-nums text-binance-yellow tracking-tight">
              {(d.total_battles || 0).toLocaleString()}
            </div>
          </div>
          <div className="text-[10px] text-binance-muted font-mono truncate">
            {d.motte_count || 0} {t("modeMotte")} · {d.fort_count || 0} {t("modeFort")} ·{" "}
            {d.barb_count || 0} {t("modeBarbarian")}
          </div>
        </div>

        <div className="p-3.5 rounded-md bg-binance-card border border-binance-hairline flex flex-col justify-between hover:border-binance-red/40 transition">
          <div className="flex items-center justify-between text-[11px] text-binance-muted">
            <span className="font-medium">{t("apConsumed")}</span>
            <span className="flex items-center gap-1">
              <ResourceIcon
                resource="img_icon_item_3.png"
                size="md"
                className="w-4 h-4 object-contain"
              />
              <ArrowDownRight className="w-3.5 h-3.5 text-binance-red" />
            </span>
          </div>
          <div className="my-1.5">
            <div className="text-xl sm:text-2xl font-bold font-mono tabular-nums text-binance-red tracking-tight">
              {(ap.total_ap_consumed || 0).toLocaleString()}
            </div>
          </div>
          <div className="text-[10px] text-binance-muted font-mono truncate">
            Net: {(ap.net_ap_spent || 0).toLocaleString()} AP
          </div>
        </div>

        <div className="p-3.5 rounded-md bg-binance-card border border-binance-hairline flex flex-col justify-between hover:border-binance-green/40 transition">
          <div className="flex items-center justify-between text-[11px] text-binance-muted">
            <span className="font-medium">{t("apRecovered")}</span>
            <span className="flex items-center gap-1">
              <ResourceIcon
                resource="img_icon_item_3.png"
                size="md"
                className="w-4 h-4 object-contain"
              />
              <ArrowUpRight className="w-3.5 h-3.5 text-binance-green" />
            </span>
          </div>
          <div className="my-1.5">
            <div className="text-xl sm:text-2xl font-bold font-mono tabular-nums text-binance-green tracking-tight">
              +{(ap.total_ap_recovered || 0).toLocaleString()}
            </div>
          </div>
          <div className="text-[10px] text-binance-green font-mono font-medium">
            +{(ap.rebate_pct || 0).toFixed(1)}%
          </div>
        </div>

        <div className="p-3.5 rounded-md bg-binance-card border border-binance-hairline flex flex-col justify-between hover:border-binance-yellow/40 transition">
          <div className="flex items-center justify-between text-[11px] text-binance-muted">
            <span className="font-medium">{t("cardSpeedups")}</span>
            <ResourceIcon
                resource="img_icon_item_9.png"
                size="md"
                className="w-4 h-4 object-contain"
              />
          </div>
          <div className="my-1.5">
            <div className="text-xl sm:text-2xl font-bold font-mono tabular-nums text-binance-body tracking-tight">
              {formatSpeedup(d.speedup_total_mins || 0)}
            </div>
          </div>
          <div className="text-[10px] text-binance-muted font-mono truncate">
            {(ap.speedup_mins_per_1k_ap || 0).toFixed(0)}m / 1k AP
          </div>
        </div>

        <div className="p-3.5 rounded-md bg-binance-card border border-binance-hairline flex flex-col justify-between hover:border-binance-yellow/40 transition">
          <div className="flex items-center justify-between text-[11px] text-binance-muted">
            <span className="font-medium">{t("cardCrystals")}</span>
            <ResourceIcon
              resource="crystals"
              size="md"
              className="w-4 h-4 object-contain"
              fallback={<Sparkles className="w-3.5 h-3.5 text-binance-yellow" />}
            />
          </div>
          <div className="my-1.5">
            <div className="text-xl sm:text-2xl font-bold font-mono tabular-nums text-binance-info tracking-tight">
              {(d.total_crystals || 0).toLocaleString()}
            </div>
          </div>
          <div className="text-[10px] text-binance-muted font-mono truncate">
            {t("avgCrystal").replace("{:.1}", (d.avg_crystals || 0).toFixed(1))}
          </div>
        </div>

        <div className="p-3.5 rounded-md bg-binance-card border border-binance-hairline flex flex-col justify-between hover:border-binance-yellow/40 transition">
          <div className="flex items-center justify-between text-[11px] text-binance-muted">
            <span className="font-medium">{t("cardResources")}</span>
            <ResourceIcon resource="gold" size="md" className="w-4 h-4 object-contain" />
          </div>
          <div className="my-1.5">
            <div className="text-xl sm:text-2xl font-bold font-mono tabular-nums text-binance-body tracking-tight flex items-baseline gap-1.5 flex-wrap">
              <span>{((d.total_resources || 0) / 1_000_000).toFixed(2)}M</span>
              {(d.est_lvl2_total_rss ?? 0) > 0 && (
                <span
                  className="text-xs font-mono text-binance-yellow font-normal"
                  title={`${t("rssEstimatedBreakdown")}: +${(d.est_lvl2_total_rss || 0).toLocaleString()} (${d.lvl2_choice_packs || 0} ${t("rssLvl2ChoicePacks")})`}
                >
                  (+{((d.est_lvl2_total_rss || 0) / 1_000_000).toFixed(2)}M)
                </span>
              )}
            </div>
          </div>
          <div className="text-[10px] text-binance-muted font-mono truncate">
            {(d.total_resources || 0).toLocaleString()} RSS
            {(d.est_lvl2_total_rss ?? 0) > 0 && (
              <span className="text-binance-yellow ml-1">
                (+{(d.est_lvl2_total_rss || 0).toLocaleString()})
              </span>
            )}
          </div>
        </div>
      </div>
      )}

      {/* Hospital Healing Summary Card (PvE Combat Only) */}
      {isPveCombatMode && d.healing_summary && (
        <HospitalHealingCard
          healing={d.healing_summary}
          language={language}
          speedupUnit={speedupUnit}
          onUpdateConfig={handleUpdateHealingConfig}
          context={
            mode === "motte"
              ? "MOTTE"
              : mode === "fort"
              ? "FORT"
              : mode === "all-forts"
              ? "FORTS"
              : mode === "barbarian"
              ? "BARB"
              : "PVE"
          }
        />
      )}

      {/* 3. Target Encounter Distribution (Only when multiple combat types are active) */}
      {isPveCombatMode && (mode === "all-targets" || mode === "all-forts") && (
      <div className="p-3 rounded-md bg-binance-card border border-binance-hairline space-y-2">
        <div className="flex items-center justify-between text-xs">
          <span className="font-semibold text-binance-body tracking-wide">
            {t("distTitle")}
          </span>
          <span className="font-mono text-binance-muted text-[11px]">
            {(d.total_battles || 0).toLocaleString()} {t("encountersAnalyzed")}
          </span>
        </div>

        <div className="h-2 w-full bg-binance-canvas rounded-xs overflow-hidden flex">
          {mottePct > 0 && (
            <div
              style={{ width: `${mottePct}%` }}
              className="h-full bg-binance-red transition-all"
              title={`${t("modeMotte")}: ${d.motte_count || 0} (${(mottePct || 0).toFixed(1)}%)`}
            />
          )}
          {fortPct > 0 && (
            <div
              style={{ width: `${fortPct}%` }}
              className="h-full bg-binance-yellowSolid transition-all"
              title={`${t("modeFort")}: ${d.fort_count || 0} (${(fortPct || 0).toFixed(1)}%)`}
            />
          )}
          {barbPct > 0 && (
            <div
              style={{ width: `${barbPct}%` }}
              className="h-full bg-binance-info transition-all"
              title={`${t("modeBarbarian")}: ${d.barb_count || 0} (${(barbPct || 0).toFixed(1)}%)`}
            />
          )}
          {gatherPct > 0 && (
            <div
              style={{ width: `${gatherPct}%` }}
              className="h-full bg-binance-green transition-all"
              title={`${t("modeGathering")}: ${d.gathering_count || 0} (${(gatherPct || 0).toFixed(1)}%)`}
            />
          )}
          {pvpPct > 0 && (
            <div
              style={{ width: `${pvpPct}%` }}
              className="h-full bg-purple-500 transition-all"
              title={`${t("modePvp")}: ${d.pvp_count || 0} (${(pvpPct || 0).toFixed(1)}%)`}
            />
          )}
        </div>

        <div className="flex items-center gap-4 flex-wrap text-[11px] font-mono text-binance-muted pt-0.5">
          <span className="flex items-center gap-1.5">
            <span className="w-2 h-2 rounded-xs bg-binance-red" />
            <span className="text-binance-body">{t("modeMotte")}:</span>{" "}
            {d.motte_count || 0} ({(mottePct || 0).toFixed(1)}%)
          </span>
          <span className="flex items-center gap-1.5">
            <span className="w-2 h-2 rounded-xs bg-binance-yellowSolid" />
            <span className="text-binance-body">{t("modeFort")}:</span>{" "}
            {d.fort_count || 0} ({(fortPct || 0).toFixed(1)}%)
          </span>
          <span className="flex items-center gap-1.5">
            <span className="w-2 h-2 rounded-xs bg-binance-info" />
            <span className="text-binance-body">{t("modeBarbarian")}:</span>{" "}
            {d.barb_count || 0} ({(barbPct || 0).toFixed(1)}%)
          </span>
          {(d.gathering_count || 0) > 0 && (
            <span className="flex items-center gap-1.5">
              <span className="w-2 h-2 rounded-xs bg-binance-green" />
              <span className="text-binance-body">{t("modeGathering")}:</span>{" "}
              {d.gathering_count || 0} ({(gatherPct || 0).toFixed(1)}%)
            </span>
          )}
          {(d.pvp_count || 0) > 0 && (
            <span className="flex items-center gap-1.5">
              <span className="w-2 h-2 rounded-xs bg-purple-500" />
              <span className="text-binance-body">{t("modePvp")}:</span>{" "}
              {d.pvp_count || 0} ({(pvpPct || 0).toFixed(1)}%)
            </span>
          )}
        </div>
      </div>
      )}

      {/* 4. Main 8 / 4 Statistical Matrix (PvE Combat Only) */}
      {isPveCombatMode && (
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-4">
        <div className="lg:col-span-8 space-y-4">
          {/* AP Timeline Card */}
          <div className="p-3.5 rounded-md bg-binance-card border border-binance-hairline flex flex-col justify-between space-y-3">
            <div className="flex items-center justify-between text-xs border-b border-binance-hairline pb-2.5 flex-wrap gap-2">
              <div className="flex items-center gap-2.5 flex-wrap">
                <div className="flex items-center gap-1.5">
                  <TrendingUp className="w-4 h-4 text-binance-yellow" />
                  <span className="font-semibold text-binance-body">
                    {t("apTimeline")}
                  </span>
                </div>

                {/* View Mode Segmented Control */}
                <div className="flex items-center rounded bg-binance-elevated/70 p-0.5 border border-binance-hairline text-[10px] font-mono">
                  {(["daily", "weekly"] as const).map((vm) => (
                    <button
                      key={vm}
                      type="button"
                      onClick={() => {
                        setApViewMode(vm);
                        apZoomState.reset();
                      }}
                      className={`px-2 py-0.5 rounded transition-all capitalize ${
                        apViewMode === vm
                          ? "bg-binance-yellow text-binance-canvas font-bold shadow-xs"
                          : "text-binance-muted hover:text-binance-body"
                      }`}
                    >
                      {vm === "daily" ? t("viewModeDaily") : t("viewModeWeekly")}
                    </button>
                  ))}
                </div>

                <ChartZoomControls
                  zoomState={apZoomState}
                  labels={{
                    controls: t("apChartZoomControls"),
                    previous: t("apChartPreviousRange"),
                    zoomOut: t("apChartZoomOut"),
                    zoomIn: t("apChartZoomIn"),
                    reset: t("apChartZoomReset"),
                    next: t("apChartNextRange"),
                  }}
                />
              </div>

              {/* Legend Indicators */}
              <div className="flex items-center gap-3 text-[10px] font-mono">
                <span className="flex items-center gap-1.5 text-emerald-700 dark:text-emerald-400 font-medium">
                  <span className="w-2.5 h-2 rounded-xs bg-emerald-500/50 border border-emerald-500 dark:border-emerald-400" />{" "}
                  {t("apConsumed")} (Left Y)
                </span>
                <span className="flex items-center gap-1.5 text-sky-700 dark:text-sky-400 font-medium">
                  <span className="w-2.5 h-0.5 bg-sky-600 dark:bg-sky-400" />{" "}
                  {t("cardSpeedups")} (h) (Right Y)
                </span>
              </div>
            </div>

            {/* Dual-Axis SVG Combo Chart */}
            <div className="w-full relative py-1 border-b border-binance-hairline pb-2">
              {processedApTimeline.length === 0 ? (
                <div className="h-44 w-full flex flex-col items-center justify-center text-xs font-mono text-binance-muted gap-2">
                  <Zap className="w-8 h-8 text-binance-muted/30 stroke-1" />
                  <span>{t("noBenchmarkMatches")}</span>
                </div>
              ) : (
                <div className="relative h-44 w-full select-none">
                  <ResponsiveChartSvg
                    className="w-full h-full overflow-visible"
                    viewBox={`0 0 ${svgViewWidth} ${svgViewHeight}`}
                  >
                    <defs>
                      <linearGradient id="apBarGrad" x1="0" y1="0" x2="0" y2="1">
                        <stop offset="0%" stopColor="#10b981" stopOpacity="0.85" />
                        <stop offset="100%" stopColor="#10b981" stopOpacity="0.15" />
                      </linearGradient>
                      <linearGradient id="spdAreaGrad" x1="0" y1="0" x2="0" y2="1">
                        <stop offset="0%" stopColor="#38bdf8" stopOpacity="0.30" />
                        <stop offset="100%" stopColor="#38bdf8" stopOpacity="0.0" />
                      </linearGradient>
                    </defs>

                    {/* Subtle Horizontal Reference Grid Lines */}
                    {[0.0, 0.33, 0.66, 1.0].map((frac, idx) => {
                      const y = chartBaselineY - frac * chartAvailH;
                      const apVal = Math.round(frac * maxApDaily);
                      const spdVal = (frac * maxSpdDaily).toFixed(1);
                      return (
                        <g key={`ap-grid-${idx}`}>
                          <line
                            x1={chartPadLeft}
                            y1={y}
                            x2={svgViewWidth - chartPadRight}
                            y2={y}
                            stroke="#2b313a"
                            strokeWidth="0.8"
                            strokeDasharray={frac === 0 ? undefined : "3,3"}
                            strokeOpacity={frac === 0 ? 0.8 : 0.45}
                          />
                          {/* Left Y-axis Label (AP Consumed - Soft Green) */}
                          <text
                            x={chartPadLeft - 8}
                            y={y + 3}
                            fill="#34d399"
                            fontSize="8.5"
                            fontFamily="monospace"
                            textAnchor="end"
                          >
                            {apVal >= 1000 ? `${(apVal / 1000).toFixed(0)}k` : apVal}
                          </text>
                          {/* Right Y-axis Label (Speedups - Soft Blue) */}
                          <text
                            x={svgViewWidth - chartPadRight + 8}
                            y={y + 3}
                            fill="#38bdf8"
                            fontSize="8.5"
                            fontFamily="monospace"
                            textAnchor="start"
                          >
                            {`${spdVal}h`}
                          </text>
                        </g>
                      );
                    })}

                    {/* Histogram Bars (AP Consumed - Soft Green) */}
                    {comboChartPoints.map((pt) => {
                      const isHovered = hoveredDayIdx === pt.idx;
                      return (
                        <rect
                          key={`bar-${pt.idx}`}
                          x={pt.x - pt.barWidth / 2}
                          y={pt.barY}
                          width={pt.barWidth}
                          height={pt.barH}
                          rx={3}
                          fill="url(#apBarGrad)"
                          stroke={isHovered ? "#6ee7b7" : "#10b981"}
                          strokeWidth={isHovered ? 1.8 : 1}
                          strokeOpacity={isHovered ? 1 : 0.65}
                          className="transition-all duration-150 cursor-pointer"
                          onMouseEnter={() => setHoveredDayIdx(pt.idx)}
                          onMouseLeave={() => setHoveredDayIdx(null)}
                        />
                      );
                    })}

                    {/* Yield Curve Gradient Area */}
                    {comboAreaPath && (
                      <path
                        d={comboAreaPath}
                        fill="url(#spdAreaGrad)"
                        className="pointer-events-none"
                      />
                    )}

                    {/* Yield Curve Line (Speedup Hours - Soft Blue) */}
                    {comboLinePath && (
                      <path
                        d={comboLinePath}
                        fill="none"
                        stroke="#38bdf8"
                        strokeWidth="2.4"
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        className="pointer-events-none"
                      />
                    )}

                    {/* Data Points / Glow Nodes */}
                    {comboChartPoints.map((pt) => {
                      const isHovered = hoveredDayIdx === pt.idx;
                      return (
                        <g key={`dot-${pt.idx}`}>
                          {/* Active vertical guideline on hover */}
                          {isHovered && (
                            <line
                              x1={pt.x}
                              y1={chartTopY}
                              x2={pt.x}
                              y2={chartBaselineY}
                              stroke="#38bdf8"
                              strokeWidth="1"
                              strokeDasharray="2,2"
                              strokeOpacity="0.8"
                              className="pointer-events-none"
                            />
                          )}
                          <circle
                            cx={pt.x}
                            cy={pt.lineY}
                            r={isHovered ? 5.5 : 3.5}
                            fill="#38bdf8"
                            stroke="#181a20"
                            strokeWidth={isHovered ? 2.5 : 1.5}
                            className="cursor-pointer transition-all duration-150"
                            onMouseEnter={() => setHoveredDayIdx(pt.idx)}
                            onMouseLeave={() => setHoveredDayIdx(null)}
                          />
                        </g>
                      );
                    })}

                    {/* X Axis Date Labels */}
                    {comboChartPoints.map((pt) => {
                      const isHovered = hoveredDayIdx === pt.idx;
                      return (
                        <text
                          key={`lbl-${pt.idx}`}
                          x={pt.x}
                          y={chartBaselineY + 16}
                          fill={isHovered ? "rgb(var(--bn-body))" : "rgb(var(--bn-muted))"}
                          fontWeight={isHovered ? "bold" : "normal"}
                          fontSize="9"
                          fontFamily="monospace"
                          textAnchor="middle"
                          className="cursor-pointer transition-colors"
                          onMouseEnter={() => setHoveredDayIdx(pt.idx)}
                          onMouseLeave={() => setHoveredDayIdx(null)}
                        >
                          {pt.item.date_label || "-"}
                        </text>
                      );
                    })}
                  </ResponsiveChartSvg>

                  {/* Floating Tooltip Box */}
                  {hoveredDayIdx !== null && comboChartPoints[hoveredDayIdx] && (
                    (() => {
                      const pt = comboChartPoints[hoveredDayIdx];
                      const leftPct = (pt.x / svgViewWidth) * 100;
                      return (
                        <div
                          style={{
                            left: `${Math.max(10, Math.min(82, leftPct))}%`,
                            top: "-14px",
                            transform: "translateX(-50%)",
                          }}
                          className="absolute bg-binance-elevated/95 backdrop-blur-md border border-binance-hairline text-binance-body text-[11px] font-mono px-3 py-2 rounded-md shadow-2xl z-30 pointer-events-none whitespace-nowrap min-w-[160px]"
                        >
                          <div className="font-bold text-binance-yellow border-b border-binance-hairline pb-1 mb-1.5 flex items-center justify-between gap-3">
                            <span>{pt.item.date_label || "-"}</span>
                            <span className="text-emerald-400 font-normal">
                              {pt.yieldMinPer1k > 0
                                ? `${pt.yieldMinPer1k.toFixed(0)}m / 1k AP`
                                : "0m / 1k AP"}
                            </span>
                          </div>
                          <div className="flex items-center justify-between gap-3 text-emerald-400 text-[10px]">
                            <span>{t("apConsumed")}:</span>
                            <span className="font-bold">
                              {pt.apConsumed.toLocaleString()} AP
                            </span>
                          </div>
                          <div className="flex items-center justify-between gap-3 text-sky-400 text-[10px]">
                            <span>{t("cardSpeedups")}:</span>
                            <span className="font-bold">
                              {pt.spd.toFixed(1)}h
                            </span>
                          </div>
                        </div>
                      );
                    })()
                  )}
                </div>
              )}
            </div>

            <div className="grid grid-cols-3 gap-2 pt-2.5 text-center text-[10px] font-mono text-binance-muted">
              <div>
                <span>{t("apSpeedupYield")}:</span>{" "}
                <span
                  className="text-binance-green font-bold"
                  title={`${(ap.speedup_mins_per_1k_ap || 0).toFixed(0)}m / 1k AP`}
                >
                  {((ap.speedup_mins_per_1k_ap || 0) / 60).toFixed(1)}h ({(ap.speedup_mins_per_1k_ap || 0).toFixed(0)}m)
                </span>
              </div>
              <div>
                <span>{t("apGemYield")}:</span>{" "}
                <span className="text-binance-yellow font-bold">
                  {(ap.gems_per_1k_ap || 0).toFixed(0)}
                </span>
              </div>
              <div>
                <span>{t("apRecoveryRatio")}:</span>{" "}
                <span className="text-binance-green font-bold">
                  +{(ap.rebate_pct || 0).toFixed(1)}%
                </span>
              </div>
            </div>
          </div>

          {/* Speedups Breakdown by Level */}
          <div className="p-3.5 rounded-md bg-binance-card border border-binance-hairline space-y-3">
            <div className="flex items-center justify-between text-xs pb-2 border-b border-binance-hairline flex-wrap gap-2">
              <div className="flex items-center gap-2">
                <Clock className="w-4 h-4 text-binance-yellow" />
                <span className="font-semibold text-binance-body">
                  {t("speedupBreakdownByLevel")}
                </span>
                <span className="text-[11px] text-binance-muted font-normal hidden sm:inline">
                  — {t("speedupBreakdownByLevelSubtitle")}
                </span>
              </div>

              <ChartZoomControls
                zoomState={lvlZoomState}
                labels={{
                  controls: t("apChartZoomControls"),
                  previous: t("apChartPreviousRange"),
                  zoomOut: t("apChartZoomOut"),
                  zoomIn: t("apChartZoomIn"),
                  reset: t("apChartZoomReset"),
                  next: t("apChartNextRange"),
                }}
              />
            </div>

            {/* SVG Bar Chart by Level */}
            <div className="w-full relative py-1">
              {lvlChartPoints.length === 0 ? (
                <div className="h-36 w-full flex flex-col items-center justify-center text-xs font-mono text-binance-muted gap-2">
                  <Zap className="w-7 h-7 text-binance-muted/30 stroke-1" />
                  <span>{t("noBenchmarkMatches")}</span>
                </div>
              ) : (
                <div className="relative h-40 w-full select-none">
                  <ResponsiveChartSvg
                    className="w-full h-full overflow-visible"
                    viewBox={`0 0 ${lvlSvgViewWidth} ${lvlSvgViewHeight}`}
                  >
                    <defs>
                      <linearGradient id="lvlSpdGrad" x1="0" y1="0" x2="0" y2="1">
                        <stop offset="0%" stopColor="#f59e0b" stopOpacity="0.9" />
                        <stop offset="100%" stopColor="#d97706" stopOpacity="0.3" />
                      </linearGradient>
                      <linearGradient id="lvlSpdHoverGrad" x1="0" y1="0" x2="0" y2="1">
                        <stop offset="0%" stopColor="rgb(var(--bn-yellow))" stopOpacity="1" />
                        <stop offset="100%" stopColor="#f59e0b" stopOpacity="0.5" />
                      </linearGradient>
                    </defs>

                    {/* Reference Grid Lines */}
                    {[0.0, 0.33, 0.66, 1.0].map((frac, idx) => {
                      const y = lvlBaselineY - frac * lvlAvailH;
                      const valMins = frac * maxLvlSpeedupMins;
                      return (
                        <g key={idx}>
                          <line
                            x1={lvlPadLeft}
                            y1={y}
                            x2={lvlSvgViewWidth - lvlPadRight}
                            y2={y}
                            stroke="rgb(var(--bn-hairline))"
                            strokeWidth="0.8"
                            strokeDasharray={frac === 0 ? undefined : "3,3"}
                            strokeOpacity={frac === 0 ? 0.8 : 0.45}
                          />
                          <text
                            x={lvlPadLeft - 8}
                            y={y + 3}
                            fill="rgb(var(--bn-muted))"
                            fontSize="8"
                            fontFamily="monospace"
                            textAnchor="end"
                          >
                            {(valMins / 60).toFixed(1)}h
                          </text>
                        </g>
                      );
                    })}

                    {/* Bars & X Labels */}
                    {lvlChartPoints.map((pt) => {
                      const isHovered = hoveredLvlIdx === pt.idx;
                      return (
                        <g key={pt.idx}>
                          {/* Hover Track / Hit Area */}
                          <rect
                            x={pt.x - pt.barWidth}
                            y={lvlTopY}
                            width={pt.barWidth * 2}
                            height={lvlBaselineY - lvlTopY + 22}
                            fill="transparent"
                            className="cursor-pointer"
                            onMouseEnter={() => setHoveredLvlIdx(pt.idx)}
                            onMouseLeave={() => setHoveredLvlIdx(null)}
                          />

                          {/* Level Bar */}
                          <rect
                            x={pt.x - pt.barWidth / 2}
                            y={pt.barY}
                            width={pt.barWidth}
                            height={pt.barH}
                            fill={isHovered ? "url(#lvlSpdHoverGrad)" : "url(#lvlSpdGrad)"}
                            rx={3}
                            ry={3}
                            className="transition-all duration-200 pointer-events-none"
                            stroke={isHovered ? "rgb(var(--bn-yellow))" : "transparent"}
                            strokeWidth="1"
                          />

                          {/* Value Tag on Top of Bar */}
                          <text
                            x={pt.x}
                            y={pt.barY - 4}
                            fill={isHovered ? "rgb(var(--bn-yellow))" : "rgb(var(--bn-muted))"}
                            fontSize="8"
                            fontFamily="monospace"
                            fontWeight={isHovered ? "bold" : "normal"}
                            textAnchor="middle"
                            className="pointer-events-none select-none"
                          >
                            {(pt.item.totalMins / 60).toFixed(1)}h
                          </text>

                          {/* Level X-Axis Label */}
                          <text
                            x={pt.x}
                            y={lvlBaselineY + 14}
                            fill={isHovered ? "rgb(var(--bn-yellow))" : "rgb(var(--bn-body))"}
                            fontSize="9"
                            fontFamily="monospace"
                            fontWeight={isHovered ? "bold" : "500"}
                            textAnchor="middle"
                            className="pointer-events-none select-none"
                          >
                            {pt.item.levelLabel}
                          </text>
                        </g>
                      );
                    })}
                  </ResponsiveChartSvg>

                  {/* Interactive Tooltip Card */}
                  {hoveredLvlIdx !== null && lvlChartPoints[hoveredLvlIdx] && (() => {
                    const pt = lvlChartPoints[hoveredLvlIdx];
                    const leftPct = (pt.x / lvlSvgViewWidth) * 100;
                    const typeMeta: Record<
                      "fort" | "motte" | "barbarian" | "other",
                      { label: string; dot: string }
                    > = {
                      motte: { label: t("modeMotte"), dot: "bg-binance-red" },
                      fort: { label: t("modeFort"), dot: "bg-binance-yellowSolid" },
                      barbarian: { label: t("modeBarbarian"), dot: "bg-binance-info" },
                      other: { label: language === "vi" ? "Khác" : "Other", dot: "bg-binance-muted" },
                    };
                    const breakdown = pt.item.typeBreakdown || [];
                    const singleType = breakdown.length === 1 ? typeMeta[breakdown[0].type] : null;
                    return (
                      <div
                        style={{
                          left: `${Math.max(10, Math.min(82, leftPct))}%`,
                          top: "-10px",
                          transform: "translateX(-50%)",
                        }}
                        className="absolute z-20 pointer-events-none bg-binance-elevated/95 backdrop-blur-md border border-binance-hairline rounded-md px-3 py-2 shadow-xl font-mono text-[11px] whitespace-nowrap min-w-[190px]"
                      >
                        <div className="flex items-center justify-between gap-3 font-semibold text-binance-body border-b border-binance-hairline/60 pb-1 mb-1">
                          <span className="flex items-center gap-1.5 text-binance-yellow font-bold">
                            {singleType && (
                              <>
                                <span className={`w-2 h-2 rounded-xs ${singleType.dot}`} />
                                <span>{singleType.label} ·</span>
                              </>
                            )}
                            <span>{pt.item.levelLabel}</span>
                          </span>
                          <span className="text-binance-muted text-[10px] font-normal">
                            {pt.item.totalBattles.toLocaleString()} {t("colRuns")}
                          </span>
                        </div>
                        <div className="flex items-center justify-between gap-3 text-binance-muted text-[10px]">
                          <span>{t("colSpeedupTotal")}:</span>
                          <span className="text-binance-yellow font-bold font-mono">
                            {formatSpeedup(pt.item.totalMins)}
                          </span>
                        </div>
                        <div className="flex items-center justify-between gap-3 text-binance-muted text-[10px]">
                          <span>{t("avgSpeedupPerRun")}:</span>
                          <span className="text-binance-green font-bold font-mono">
                            {formatSpeedup(Math.round(pt.avgMins))}
                          </span>
                        </div>
                        {breakdown.length > 1 && (
                          <div className="mt-1.5 pt-1.5 border-t border-binance-hairline/60 space-y-1">
                            {breakdown.map((entry) => {
                              const meta = typeMeta[entry.type];
                              return (
                                <div
                                  key={entry.type}
                                  className="flex items-center justify-between gap-3 text-[10px]"
                                >
                                  <span className="flex items-center gap-1.5 text-binance-body">
                                    <span className={`w-1.5 h-1.5 rounded-xs ${meta.dot}`} />
                                    <span>{meta.label}</span>
                                    <span className="text-binance-muted">
                                      ({entry.battles.toLocaleString()})
                                    </span>
                                  </span>
                                  <span className="text-binance-yellow font-semibold">
                                    {formatSpeedup(entry.mins)}
                                  </span>
                                </div>
                              );
                            })}
                          </div>
                        )}
                      </div>
                    );
                  })()}
                </div>
              )}
            </div>
          </div>

          {/* Target Efficiency Benchmarks Table */}
          <div className="p-3.5 rounded-md bg-binance-card border border-binance-hairline space-y-3">
            <div className="flex items-center justify-between text-xs pb-1 border-b border-binance-hairline">
              <div className="flex items-center gap-2">
                <Crosshair className="w-4 h-4 text-binance-yellow" />
                <span className="font-semibold text-binance-body">
                  {t("apBenchmarks")}
                </span>
                <span className="px-1.5 py-0.5 rounded text-[10px] bg-binance-elevated border border-binance-hairline text-binance-muted font-mono">
                  {filteredBenchmarks.length}
                </span>
              </div>
              <span className="text-[10px] font-mono text-binance-muted">
                {t("rankedByEfficiency")}
              </span>
            </div>

            {/* Quick Search Toolbar */}
            <div className="flex items-center justify-end">
              <div className="relative flex items-center text-xs">
                <Search className="w-3.5 h-3.5 absolute left-2 text-binance-muted pointer-events-none" />
                <input
                  type="text"
                  value={bmSearch}
                  onChange={(e) => setBmSearch(e.target.value)}
                  placeholder={t("searchBenchmarksPlaceholder")}
                  className="pl-7 pr-6 py-1 w-36 sm:w-48 rounded bg-binance-elevated/70 border border-binance-hairline text-[11px] text-binance-body placeholder-binance-muted/60 focus:outline-none focus:border-binance-yellow/60 font-mono transition"
                />
                {bmSearch && (
                  <button
                    onClick={() => setBmSearch("")}
                    className="absolute right-1.5 p-0.5 rounded-full hover:bg-binance-hairline text-binance-muted hover:text-binance-body"
                  >
                    <X className="w-3 h-3" />
                  </button>
                )}
              </div>
            </div>

            {/* Benchmarks Table */}
            <div className="overflow-x-auto max-h-72 overflow-y-auto rounded border border-binance-hairline/60">
              <table className="w-full text-left text-[11px] font-mono">
                <thead className="sticky top-0 bg-binance-card z-10">
                  <tr className="border-b border-binance-hairline text-[10px] text-binance-muted uppercase">
                    {renderSortHeader(t("colTarget"), "target", "left")}
                    {renderSortHeader(t("colLevel"), "level", "center")}
                    {renderSortHeader(t("colApCost"), "ap", "center")}
                    {renderSortHeader(t("colRuns"), "runs", "center")}
                    {renderSortHeader(t("colYield1k"), "yield", "right")}
                    {renderSortHeader(t("colSeverelyWounded"), "wounded", "center")}
                    {renderSortHeader(t("colRating"), "rating", "right")}
                  </tr>
                </thead>
                <tbody className="divide-y divide-binance-hairline/60">
                  {filteredBenchmarks.length === 0 ? (
                    <tr>
                      <td
                        colSpan={7}
                        className="py-8 text-center text-binance-muted text-xs font-mono"
                      >
                        {t("noBenchmarkMatches")}
                      </td>
                    </tr>
                  ) : (
                    filteredBenchmarks.map((tb, idx) => {
                      const bType = getTargetType(tb);
                      const lvl = getTargetLevel(tb);
                      const targetName = tb.target_name || "-";
                      const unitAp = tb.unit_ap_cost || 0;
                      const battleCount = tb.battle_count || 0;
                      const yieldVal = tb.speedup_mins_per_1k_ap || 0;
                      const badge = String(tb.tier_badge || "TIER B");

                      return (
                        <tr
                          key={idx}
                          className="hover:bg-binance-elevated/70 transition-colors group"
                        >
                          {/* Target Name + Clean Type Tag (NO EMOJI) */}
                          <td className="py-2 px-2 text-binance-body font-medium truncate max-w-[170px]">
                            <div className="flex items-center gap-1.5">
                              <span
                                className={`px-1.5 py-0.5 rounded text-[9px] font-bold tracking-wider font-mono uppercase ${
                                  bType === "fort"
                                    ? "bg-indigo-500/15 text-indigo-400 border border-indigo-500/30"
                                    : bType === "motte"
                                    ? "bg-amber-500/15 text-amber-400 border border-amber-500/30"
                                    : bType === "barbarian"
                                    ? "bg-rose-500/15 text-rose-400 border border-rose-500/30"
                                    : "bg-binance-elevated text-binance-muted border border-binance-hairline"
                                }`}
                              >
                                {bType === "fort"
                                  ? "FORT"
                                  : bType === "motte"
                                  ? "MOTTE"
                                  : bType === "barbarian"
                                  ? "BARB"
                                  : (tb.battle_type || "TARGET").toUpperCase()}
                              </span>
                              <span className="truncate text-xs font-semibold">
                                {targetName}
                              </span>
                            </div>
                          </td>

                          {/* Level */}
                          <td className="py-2 text-center">
                            <span className="px-1.5 py-0.5 rounded bg-binance-elevated/90 border border-binance-hairline text-binance-body text-[10px] font-mono font-bold">
                              {lvl > 0 ? `Lvl ${lvl}` : "-"}
                            </span>
                          </td>

                          {/* AP Cost */}
                          <td className="py-2 text-center text-binance-muted text-[11px] font-mono">
                            <div className="inline-flex items-center gap-0.5">
                              <Zap className="w-3 h-3 text-binance-yellow/70" />
                              <span>{unitAp}</span>
                            </div>
                          </td>

                          {/* Runs */}
                          <td className="py-2 text-center text-binance-yellow font-bold text-xs font-mono">
                            {battleCount}
                          </td>

                          {/* Speedup Yield / 1k AP + Progress Bar Meter */}
                          <td className="py-2 pr-2 text-right">
                            <div className="inline-flex items-center justify-end gap-2">
                              <span className="text-binance-green font-bold text-xs font-mono">
                                {yieldVal.toFixed(0)}m
                              </span>
                              <div className="w-14 h-1.5 bg-binance-elevated rounded-full overflow-hidden border border-binance-hairline/60">
                                <div
                                  className="h-full bg-gradient-to-r from-binance-yellow to-binance-green rounded-full transition-all duration-300"
                                  style={{
                                    width: `${Math.min(
                                      100,
                                      Math.max(
                                        8,
                                        (yieldVal / maxBenchmarkYield) * 100
                                      )
                                    )}%`,
                                  }}
                                />
                              </div>
                            </div>
                          </td>

                          {/* Severely Wounded (Total | Avg/run + T5/T4 breakdown tooltip) */}
                          <td className="py-2 text-center text-[11px] font-mono">
                            {(() => {
                              const totalWounded = tb.severely_wounded_total || 0;
                              const avgWounded = tb.avg_severely_wounded || 0;
                              if (totalWounded === 0) {
                                return <span className="text-binance-muted/40">-</span>;
                              }
                              const t4 = tb.severely_wounded_t4 || 0;
                              const t5 = tb.severely_wounded_t5 || 0;
                              const t5Pct = totalWounded > 0 ? ((t5 / totalWounded) * 100).toFixed(1) : "0.0";
                              const t4Pct = totalWounded > 0 ? ((t4 / totalWounded) * 100).toFixed(1) : "0.0";
                              const tooltipText = `T5: ${t5.toLocaleString()} (${t5Pct}%), T4: ${t4.toLocaleString()} (${t4Pct}%)`;

                              return (
                                <div
                                  className="inline-flex items-center justify-center gap-1 text-rose-400 font-medium cursor-help"
                                  title={tooltipText}
                                >
                                  <span>{totalWounded.toLocaleString()}</span>
                                  <span className="text-binance-muted text-[10px]">
                                    ({avgWounded >= 10 ? avgWounded.toFixed(0) : avgWounded.toFixed(1)}/run)
                                  </span>
                                </div>
                              );
                            })()}
                          </td>

                          {/* Rating Tier Badge */}
                          <td className="py-2 pr-2 text-right">
                            <span
                              className={`px-1.5 py-0.5 rounded text-[9px] font-mono font-bold uppercase tracking-wider ${
                                badge.includes("S+")
                                  ? "bg-binance-yellowSolid text-binance-ink font-extrabold shadow-xs"
                                  : badge.includes("S")
                                  ? "bg-binance-green/20 text-binance-green border border-binance-green/40"
                                  : badge.includes("A")
                                  ? "bg-sky-500/15 text-sky-400 border border-sky-500/30 font-medium"
                                  : "bg-binance-card text-binance-muted border border-binance-hairline"
                              }`}
                            >
                              {badge}
                            </span>
                          </td>
                        </tr>
                      );
                    })
                  )}
                </tbody>
              </table>
            </div>
          </div>
        </div>

        {/* Right Column: Top Items & Latest Battles */}
        <div className="lg:col-span-4 space-y-4">
          <div className="p-3.5 rounded-md bg-binance-card border border-binance-hairline space-y-2.5">
            <div className="flex items-center justify-between text-xs pb-1 border-b border-binance-hairline">
              <div className="flex items-center gap-2">
                <BarChart2 className="w-4 h-4 text-binance-yellow" />
                <span className="font-semibold text-binance-body">
                  {t("topItems")}
                </span>
              </div>
              <button
                onClick={() => setTab(2)}
                className="text-binance-yellow hover:text-binance-yellowHover flex items-center gap-0.5 text-[11px] font-medium transition"
              >
                <span>{t("btnViewAll")}</span>
                <ChevronRight className="w-3.5 h-3.5" />
              </button>
            </div>

            <div className="divide-y divide-binance-hairline/60 max-h-72 overflow-y-auto pr-1">
              {topItemsList.slice(0, 10).map((it, idx) => {
                const totalQty = it.total_quantity || 0;
                const volWidthPct = (totalQty / maxItemQty) * 100;

                return (
                  <div
                    key={idx}
                    className="py-2 px-1.5 hover:bg-binance-elevated/40 transition relative overflow-hidden text-xs rounded-xs"
                  >
                    <div
                      style={{ width: `${volWidthPct}%` }}
                      className="absolute top-0 right-0 h-full bg-binance-yellow/8 pointer-events-none"
                    />

                    <div className="relative z-10 flex items-center justify-between gap-2">
                      <div className="flex items-center gap-2 min-w-0">
                        <span className="text-[10px] font-mono text-binance-muted w-4 shrink-0">
                          {idx + 1}
                        </span>
                        <ResourceIcon
                          resource={it}
                          size="lg"
                          className="shrink-0"
                        />
                        <div className="min-w-0">
                          <div className="font-medium text-binance-body truncate flex items-center gap-1.5">
                            <span className="truncate">
                              {it.display_name ||
                                (language === "vi" ? it.name_vi : it.name_en)}
                            </span>
                            {it.converted_value && (
                              <span className="text-[10px] font-mono text-binance-green shrink-0">
                                ({it.converted_value})
                              </span>
                            )}
                          </div>
                          <div className="text-[10px] text-binance-muted font-mono">
                            {(it.drop_rate || 0).toFixed(1)}% · {(it.avg_per_battle || 0).toFixed(1)}/run
                          </div>
                        </div>
                      </div>
                      <span className="font-mono font-bold tabular-nums text-binance-yellow shrink-0">
                        {totalQty.toLocaleString()}
                      </span>
                    </div>
                  </div>
                );
              })}
            </div>
          </div>

          <div className="p-3.5 rounded-md bg-binance-card border border-binance-hairline space-y-2.5">
            <div className="flex items-center justify-between text-xs pb-1.5 border-b border-binance-hairline">
              <div className="flex items-center gap-2">
                <Shield className="w-4 h-4 text-binance-yellow" />
                <span className="font-semibold text-binance-body">
                  {t("latestBattles")}
                </span>
              </div>
              <button
                onClick={() => setTab(1)}
                className="text-binance-yellow hover:text-binance-yellowHover flex items-center gap-0.5 text-[11px] font-medium transition"
              >
                <span>{t("btnViewAll")}</span>
                <ChevronRight className="w-3.5 h-3.5" />
              </button>
            </div>

            <div className="divide-y divide-binance-hairline/60 max-h-72 overflow-y-auto pr-1">
              {(d.latest_battles || []).map((b: BattleRecord, idx) => {
                const badgeColor =
                  b.battle_type === "motte"
                    ? "bg-binance-red/20 text-binance-red border-binance-red/30"
                    : b.battle_type === "fort"
                    ? "bg-binance-yellow/20 text-binance-yellow border-binance-yellow/30"
                    : b.battle_type === "gathering"
                    ? "bg-binance-green/20 text-binance-green border-binance-green/30"
                    : "bg-binance-info/20 text-binance-info border-binance-info/30";

                return (
                  <div
                    key={idx}
                    onClick={() => setSelectedBattle(b)}
                    className="py-2 px-1.5 hover:bg-binance-elevated/40 transition cursor-pointer flex items-center justify-between gap-2.5 text-xs rounded-xs"
                  >
                    <div className="flex flex-col gap-0.5 min-w-0">
                      <div className="flex items-center gap-1.5">
                        <span
                          className={`px-1 py-0.2 rounded-xs text-[9px] font-mono font-bold uppercase border ${badgeColor}`}
                        >
                          {b.battle_type}
                        </span>
                        <span className="font-semibold text-binance-body truncate">
                          {b.display_target || b.target}
                        </span>
                        {b.plunder_tier > 0 && (
                          <span className="text-[9px] font-mono text-binance-yellow">
                            T{b.plunder_tier}
                          </span>
                        )}
                      </div>
                      <div className="text-[10px] text-binance-muted font-mono truncate">
                        {b.time_vn || b.time_utc} · ({b.pos_x}, {b.pos_y}) ·{" "}
                        {b.battle_type === "gathering"
                          ? t("lblGatheringDone")
                          : `${b.damage_pct}% DMG`}
                      </div>
                    </div>

                    <ChevronRight className="w-3.5 h-3.5 text-binance-muted shrink-0" />
                  </div>
                );
              })}
            </div>
          </div>
        </div>
      </div>
      )}

      {/* 4b. Dedicated Gathering Summary Section (Only when filter is Gathering) */}
      {isGatheringMode && (
        <GatheringDashboardSection
          dashboard={d}
          language={language}
          onViewAllReports={() => setTab(1)}
          onSelectBattle={setSelectedBattle}
        />
      )}


      {/* 5. Dedicated PvP Combat Analytics Section (Only when filter is PvP) */}
      {isPvpMode && (
        <PvpDashboardSection
          dashboard={d}
          language={language}
          speedupUnit={speedupUnit}
          onViewAllTime={() => updateFilter({ datePreset: "AllTime" })}
          onViewAllReports={() => setTab(1)}
          onUpdateHealingConfig={handleUpdateHealingConfig}
        />
      )}
    </div>
  );
};
