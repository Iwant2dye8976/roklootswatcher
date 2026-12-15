import React, { useState, useMemo, useCallback } from "react";
import {
  Swords,
  ChevronRight,
  ArrowUpRight,
  ArrowDownRight,
  Crosshair,
} from "lucide-react";
import { useI18n } from "../../i18n";
import { AppLanguage, DashboardDto, SpeedupUnit } from "../../types";
import { CommanderCardPair } from "../../components/CommanderCardPair";
import { ChartZoomControls, useChartZoom } from "../../components/ChartZoomControls";
import { buildAreaPath, buildSplinePath, formatKp, PvpChartNode, ResponsiveChartSvg } from "./chartUtils";
import { HospitalHealingCard } from "./HospitalHealingCard";

interface PvpDashboardSectionProps {
  dashboard: DashboardDto;
  language: AppLanguage;
  speedupUnit: SpeedupUnit;
  onViewAllTime: () => void;
  onViewAllReports: () => void;
  onUpdateHealingConfig: (bonus?: number, helps?: number, vip?: number) => void;
}

export const PvpDashboardSection: React.FC<PvpDashboardSectionProps> = ({
  dashboard,
  language,
  speedupUnit,
  onViewAllTime,
  onViewAllReports,
  onUpdateHealingConfig,
}) => {
  const { t } = useI18n(language);
  const [hoveredPvpIdx, setHoveredPvpIdx] = useState<number | null>(null);
  const [pvpViewMode, setPvpViewMode] = useState<"auto" | "hourly" | "daily" | "weekly">("auto");
  const clearPvpHover = useCallback(() => setHoveredPvpIdx(null), []);
  const d = dashboard;

  const pvpStats = dashboard?.pvp_stats;
  const rawPvpTimeline = useMemo(() => pvpStats?.timeline || [], [pvpStats]);
  const isActuallyHourly = pvpStats?.is_hourly ?? false;

  const processedPvpTimeline = useMemo(() => {
    if (rawPvpTimeline.length === 0) return [];

    const effectiveMode =
      pvpViewMode === "auto"
        ? isActuallyHourly
          ? "hourly"
          : "daily"
        : pvpViewMode;

    if (effectiveMode === "weekly") {
      if (!isActuallyHourly) {
        const chunks: typeof rawPvpTimeline = [];
        for (let i = 0; i < rawPvpTimeline.length; i += 7) {
          const slice = rawPvpTimeline.slice(i, i + 7);
          const startLabel = slice[0].label;
          const endLabel = slice[slice.length - 1].label;
          const killsDealt = slice.reduce((s, p) => s + (p.kills_dealt || 0), 0);
          const killsTaken = slice.reduce((s, p) => s + (p.kills_taken || 0), 0);
          const kpGained = slice.reduce((s, p) => s + (p.kp_gained || 0), 0);
          const kpLost = slice.reduce((s, p) => s + (p.kp_lost || 0), 0);
          const t4Dealt = slice.reduce((s, p) => s + (p.kills_t4_dealt || 0), 0);
          const t5Dealt = slice.reduce((s, p) => s + (p.kills_t5_dealt || 0), 0);
          const t4Taken = slice.reduce((s, p) => s + (p.kills_t4_taken || 0), 0);
          const t5Taken = slice.reduce((s, p) => s + (p.kills_t5_taken || 0), 0);
          const battleCount = slice.reduce((s, p) => s + (p.battle_count || 0), 0);
          const ratio =
            killsTaken > 0
              ? Math.round((killsDealt / killsTaken) * 1000) / 10
              : kpLost > 0
              ? Math.round((kpGained / kpLost) * 1000) / 10
              : killsDealt > 0
              ? 100
              : 0;
          chunks.push({
            label: startLabel === endLabel ? startLabel : `${startLabel} - ${endLabel}`,
            timestamp: slice[0]?.timestamp || 0,
            kills_dealt: killsDealt,
            kills_taken: killsTaken,
            kills_t4_dealt: t4Dealt,
            kills_t5_dealt: t5Dealt,
            kills_t4_taken: t4Taken,
            kills_t5_taken: t5Taken,
            kp_gained: kpGained,
            kp_lost: kpLost,
            trade_ratio_pct: ratio,
            battle_count: battleCount,
          });
        }
        return chunks;
      } else {
        const chunks: typeof rawPvpTimeline = [];
        for (let i = 0; i < rawPvpTimeline.length; i += 6) {
          const slice = rawPvpTimeline.slice(i, i + 6);
          const killsDealt = slice.reduce((s, p) => s + (p.kills_dealt || 0), 0);
          const killsTaken = slice.reduce((s, p) => s + (p.kills_taken || 0), 0);
          const kpGained = slice.reduce((s, p) => s + (p.kp_gained || 0), 0);
          const kpLost = slice.reduce((s, p) => s + (p.kp_lost || 0), 0);
          const t4Dealt = slice.reduce((s, p) => s + (p.kills_t4_dealt || 0), 0);
          const t5Dealt = slice.reduce((s, p) => s + (p.kills_t5_dealt || 0), 0);
          const t4Taken = slice.reduce((s, p) => s + (p.kills_t4_taken || 0), 0);
          const t5Taken = slice.reduce((s, p) => s + (p.kills_t5_taken || 0), 0);
          const battleCount = slice.reduce((s, p) => s + (p.battle_count || 0), 0);
          const ratio =
            killsTaken > 0
              ? Math.round((killsDealt / killsTaken) * 1000) / 10
              : kpLost > 0
              ? Math.round((kpGained / kpLost) * 1000) / 10
              : killsDealt > 0
              ? 100
              : 0;
          chunks.push({
            label: `${slice[0].label}-${slice[slice.length - 1].label}`,
            timestamp: slice[0]?.timestamp || 0,
            kills_dealt: killsDealt,
            kills_taken: killsTaken,
            kills_t4_dealt: t4Dealt,
            kills_t5_dealt: t5Dealt,
            kills_t4_taken: t4Taken,
            kills_t5_taken: t5Taken,
            kp_gained: kpGained,
            kp_lost: kpLost,
            trade_ratio_pct: ratio,
            battle_count: battleCount,
          });
        }
        return chunks;
      }
    }

    if (effectiveMode === "daily" && isActuallyHourly) {
      const chunks: typeof rawPvpTimeline = [];
      for (let i = 0; i < rawPvpTimeline.length; i += 4) {
        const slice = rawPvpTimeline.slice(i, i + 4);
        const killsDealt = slice.reduce((s, p) => s + (p.kills_dealt || 0), 0);
        const killsTaken = slice.reduce((s, p) => s + (p.kills_taken || 0), 0);
        const kpGained = slice.reduce((s, p) => s + (p.kp_gained || 0), 0);
        const kpLost = slice.reduce((s, p) => s + (p.kp_lost || 0), 0);
        const t4Dealt = slice.reduce((s, p) => s + (p.kills_t4_dealt || 0), 0);
        const t5Dealt = slice.reduce((s, p) => s + (p.kills_t5_dealt || 0), 0);
        const t4Taken = slice.reduce((s, p) => s + (p.kills_t4_taken || 0), 0);
        const t5Taken = slice.reduce((s, p) => s + (p.kills_t5_taken || 0), 0);
        const battleCount = slice.reduce((s, p) => s + (p.battle_count || 0), 0);
        const ratio =
          killsTaken > 0
            ? Math.round((killsDealt / killsTaken) * 1000) / 10
            : kpLost > 0
            ? Math.round((kpGained / kpLost) * 1000) / 10
            : killsDealt > 0
            ? 100
            : 0;
        chunks.push({
          label: `${slice[0].label}-${slice[slice.length - 1].label}`,
          timestamp: slice[0]?.timestamp || 0,
          kills_dealt: killsDealt,
          kills_taken: killsTaken,
          kills_t4_dealt: t4Dealt,
          kills_t5_dealt: t5Dealt,
          kills_t4_taken: t4Taken,
          kills_t5_taken: t5Taken,
          kp_gained: kpGained,
          kp_lost: kpLost,
          trade_ratio_pct: ratio,
          battle_count: battleCount,
        });
      }
      return chunks;
    }

    return rawPvpTimeline;
  }, [rawPvpTimeline, pvpViewMode, isActuallyHourly]);

  const pvpZoomState = useChartZoom(processedPvpTimeline.length, clearPvpHover);
  const pvpRange = pvpZoomState.range;
  const visiblePvpTimeline = useMemo(
    () => processedPvpTimeline.slice(pvpRange.start, pvpRange.end),
    [processedPvpTimeline, pvpRange.start, pvpRange.end]
  );

  const maxPvpKills = useMemo(() => {
    if (visiblePvpTimeline.length === 0) return 1000;
    return Math.max(
      1000,
      ...visiblePvpTimeline.map((p) =>
        Math.max(p.kills_dealt || 0, p.kills_taken || 0)
      )
    );
  }, [visiblePvpTimeline]);

  const maxPvpRatio = useMemo(() => {
    if (visiblePvpTimeline.length === 0) return 200;
    const maxDataRatio = Math.max(
      0,
      ...visiblePvpTimeline.map((p) => p.trade_ratio_pct || 0)
    );
    return Math.max(150, Math.ceil(maxDataRatio / 50) * 50);
  }, [visiblePvpTimeline]);

  const pvpSvgViewWidth = 700;
  const pvpSvgViewHeight = 180;
  const pvpPadLeft = 46;
  const pvpPadRight = 46;
  const pvpBaselineY = 152;
  const pvpTopY = 16;
  const pvpAvailH = pvpBaselineY - pvpTopY;
  const pvpPlotWidth = pvpSvgViewWidth - pvpPadLeft - pvpPadRight;

  const pvpChartPoints = useMemo(() => {
    if (visiblePvpTimeline.length === 0) return [];
    const count = visiblePvpTimeline.length;
    const stepX = count > 1 ? pvpPlotWidth / (count - 1) : pvpPlotWidth / 2;

    return visiblePvpTimeline.map((item, idx) => {
      const x = count > 1 ? pvpPadLeft + idx * stepX : pvpSvgViewWidth / 2;
      const dealtY =
        pvpBaselineY -
        ((item.kills_dealt || 0) / maxPvpKills) * pvpAvailH;
      const takenY =
        pvpBaselineY -
        ((item.kills_taken || 0) / maxPvpKills) * pvpAvailH;
      const ratioY =
        pvpBaselineY -
        (Math.min(item.trade_ratio_pct || 0, maxPvpRatio) / maxPvpRatio) *
          pvpAvailH;

      return {
        idx,
        item,
        x,
        dealtY,
        takenY,
        ratioY,
      };
    });
  }, [visiblePvpTimeline, maxPvpKills, maxPvpRatio, pvpPlotWidth, pvpAvailH]);

  const pvpBreakEvenY = useMemo(() => {
    return pvpBaselineY - (100 / maxPvpRatio) * pvpAvailH;
  }, [maxPvpRatio, pvpAvailH]);

  const pvpDealtLinePath = useMemo(() => {
    return buildSplinePath(pvpChartPoints.map((p) => ({ x: p.x, y: p.dealtY })));
  }, [pvpChartPoints]);

  const pvpDealtAreaPath = useMemo(() => {
    return buildAreaPath(
      pvpChartPoints.map((p) => ({ x: p.x, y: p.dealtY })),
      pvpBaselineY,
      pvpDealtLinePath
    );
  }, [pvpChartPoints, pvpDealtLinePath]);

  const pvpTakenLinePath = useMemo(() => {
    return buildSplinePath(pvpChartPoints.map((p) => ({ x: p.x, y: p.takenY })));
  }, [pvpChartPoints]);

  const pvpTakenAreaPath = useMemo(() => {
    return buildAreaPath(
      pvpChartPoints.map((p) => ({ x: p.x, y: p.takenY })),
      pvpBaselineY,
      pvpTakenLinePath
    );
  }, [pvpChartPoints, pvpTakenLinePath]);

  const pvpRatioLinePath = useMemo(() => {
    return buildSplinePath(pvpChartPoints.map((p) => ({ x: p.x, y: p.ratioY })));
  }, [pvpChartPoints]);

  const pvpXAxisLabelInterval =
    visiblePvpTimeline.length > 16
      ? 3
      : Math.max(1, Math.ceil(pvpChartPoints.length / 10));


  return (
      <div className="space-y-3 pt-2">
        {/* Section Header */}
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2">
            <div className="p-1.5 rounded-md bg-purple-500/10 border border-purple-500/20 text-purple-600 dark:text-purple-400">
              <Swords className="w-4 h-4" />
            </div>
            <div>
              <h2 className="text-sm font-bold text-binance-body tracking-wider uppercase flex items-center gap-2">
                <span>{t("pvpAnalyticsTitle")}</span>
                {pvpStats && pvpStats.total_battles > 0 && (
                  <span className="px-2 py-0.5 rounded text-[10px] font-mono font-bold bg-purple-500/15 text-purple-700 dark:text-purple-300 border border-purple-500/30">
                    {pvpStats.total_battles.toLocaleString()} {t("recordsCount")}
                  </span>
                )}
              </h2>
            </div>
          </div>

          {/* Quick jump to full Battles view */}
          <button
            onClick={() => onViewAllReports()}
            className="text-purple-400 hover:text-purple-300 flex items-center gap-1 text-xs font-medium transition"
          >
            <span>{t("btnViewAll")}</span>
            <ChevronRight className="w-3.5 h-3.5" />
          </button>
        </div>

        {/* Clean Empty State when 0 PvP Battles */}
        {!pvpStats || pvpStats.total_battles === 0 ? (
          <div className="p-8 rounded-md bg-binance-card border border-binance-hairline flex flex-col items-center justify-center text-center space-y-3">
            <div className="w-12 h-12 rounded-full bg-binance-elevated flex items-center justify-center text-binance-muted">
              <Swords className="w-6 h-6 text-purple-400/60" />
            </div>
            <div className="space-y-1">
              <div className="font-semibold text-binance-body text-sm">
                {t("pvpEmptyTitle")}
              </div>
              <div className="text-xs text-binance-muted max-w-md">
                {t("pvpEmptyDesc")}
              </div>
            </div>
            <div className="flex items-center gap-2 pt-1">
              <button
                onClick={() => onViewAllTime()}
                className="px-3 py-1.5 rounded-md bg-binance-elevated hover:bg-binance-hairline text-binance-body text-xs font-medium transition"
              >
                {t("pvpViewAllTime")}
              </button>
              <button
                onClick={() => onViewAllReports()}
                className="px-3 py-1.5 rounded-md bg-purple-600 hover:bg-purple-500 text-white text-xs font-semibold transition"
              >
                {t("pvpViewBattles")}
              </button>
            </div>
          </div>
        ) : (
          <div className="space-y-3">
            {/* 6 Key KPI Summary Cards */}
            <div className="grid grid-cols-2 md:grid-cols-3 xl:grid-cols-6 gap-3">
              {/* 1. Total Battles */}
              <div className="p-3 rounded-md bg-binance-card border border-binance-hairline flex flex-col justify-between hover:border-purple-500/40 transition">
                <div className="text-[11px] text-binance-muted font-medium">
                  {t("pvpTotalBattles")}
                </div>
                <div className="my-1.5">
                  <div className="text-xl sm:text-2xl font-bold font-mono text-purple-300 tracking-tight">
                    {pvpStats.total_battles.toLocaleString()}
                  </div>
                </div>
                <div className="text-[10px] text-binance-muted font-mono truncate">
                  {
                    pvpStats.timeline.filter((point) => point.battle_count > 0)
                      .length
                  }{" "}
                  {pvpStats.is_hourly ? "active hours" : "active days"}
                </div>
              </div>

              {/* 2. Enemies Killed */}
              <div className="p-3 rounded-md bg-binance-card border border-binance-hairline flex flex-col justify-between hover:border-binance-green/40 transition">
                <div className="text-[11px] text-binance-muted font-medium">
                  {t("pvpKillsDealt")}
                </div>
                <div className="my-1.5">
                  <div className="text-xl sm:text-2xl font-bold font-mono text-binance-green tracking-tight">
                    {pvpStats.kills_dealt.toLocaleString()}
                  </div>
                </div>
                <div className="text-[10px] text-binance-muted font-mono truncate">
                  T4: {pvpStats.kills_t4_dealt.toLocaleString()} · T5:{" "}
                  {pvpStats.kills_t5_dealt.toLocaleString()}
                </div>
              </div>

              {/* 3. Casualties Taken */}
              <div className="p-3 rounded-md bg-binance-card border border-binance-hairline flex flex-col justify-between hover:border-binance-red/40 transition">
                <div className="text-[11px] text-binance-muted font-medium">
                  {t("pvpKillsTaken")}
                </div>
                <div className="my-1.5">
                  <div className="text-xl sm:text-2xl font-bold font-mono text-binance-red tracking-tight">
                    {pvpStats.kills_taken.toLocaleString()}
                  </div>
                </div>
                <div className="text-[10px] text-binance-muted font-mono truncate">
                  T4: {pvpStats.kills_t4_taken.toLocaleString()} · T5:{" "}
                  {pvpStats.kills_t5_taken.toLocaleString()}
                </div>
              </div>

              {/* 4. Net KP */}
              {(() => {
                const netKp = pvpStats.kp_gained - pvpStats.kp_lost;
                const isNetPositive = netKp >= 0;
                return (
                  <div className="p-3 rounded-md bg-binance-card border border-binance-hairline flex flex-col justify-between hover:border-binance-yellow/40 transition">
                    <div className="text-[11px] text-binance-muted font-medium flex items-center justify-between">
                      <span>{t("pvpNetKp")}</span>
                      {isNetPositive ? (
                        <ArrowUpRight className="w-3.5 h-3.5 text-binance-green" />
                      ) : (
                        <ArrowDownRight className="w-3.5 h-3.5 text-binance-red" />
                      )}
                    </div>
                    <div className="my-1.5">
                      <div
                        className={`text-xl sm:text-2xl font-bold font-mono tracking-tight ${
                          isNetPositive
                            ? "text-binance-green"
                            : "text-binance-red"
                        }`}
                      >
                        {isNetPositive ? "+" : ""}
                        {formatKp(netKp)}
                      </div>
                    </div>
                    <div className="text-[10px] text-binance-muted font-mono truncate">
                      +{formatKp(pvpStats.kp_gained)} / -{formatKp(pvpStats.kp_lost)}
                    </div>
                  </div>
                );
              })()}

              {/* 5. Overall Trade Ratio */}
              {(() => {
                const ratioPct = pvpStats.trade_ratio_pct;
                const isFavorable = ratioPct >= 100.0;
                return (
                  <div className="p-3 rounded-md bg-binance-card border border-binance-hairline flex flex-col justify-between hover:border-binance-yellow/40 transition">
                    <div className="text-[11px] text-binance-muted font-medium">
                      {t("pvpTradeRatio")}
                    </div>
                    <div className="my-1.5">
                      <div
                        className={`text-xl sm:text-2xl font-bold font-mono tracking-tight ${
                          isFavorable ? "text-binance-green" : "text-binance-red"
                        }`}
                      >
                        {(ratioPct / 100).toFixed(2)}x
                      </div>
                    </div>
                    <div className="text-[10px] font-mono text-binance-yellow truncate">
                      {ratioPct.toFixed(1)}% KP efficiency
                    </div>
                  </div>
                );
              })()}

              {/* 6. Top Performing March */}
              <div className="p-3 rounded-md bg-binance-card border border-binance-hairline flex flex-col justify-between hover:border-purple-500/40 transition">
                <div className="text-[11px] text-binance-muted font-medium truncate">
                  {t("pvpTopMarch")}
                </div>
                {pvpStats.top_march ? (
                  <div className="my-1 flex items-center gap-2">
                    <div className="flex -space-x-2 shrink-0">
                      <CommanderCardPair
                        primaryId={pvpStats.top_march.primary_commander_id}
                        primaryName={pvpStats.top_march.primary_commander_name}
                        primaryIsExpertised={pvpStats.top_march.primary_is_expertised}
                        secondaryId={pvpStats.top_march.secondary_commander_id}
                        secondaryName={pvpStats.top_march.secondary_commander_name}
                        secondaryIsExpertised={pvpStats.top_march.secondary_is_expertised}
                        size="md"
                      />
                    </div>
                    <div className="min-w-0">
                      <div className="text-xs font-semibold text-binance-body truncate">
                        {pvpStats.top_march.display_pair_name}
                      </div>
                      <div className="text-[10px] font-mono text-binance-green">
                        {(pvpStats.top_march.trade_ratio_pct / 100).toFixed(2)}x
                        ratio
                      </div>
                    </div>
                  </div>
                ) : (
                  <div className="text-xs font-mono text-binance-muted my-2">
                    {t("pvpNoMarch")}
                  </div>
                )}
                <div className="text-[10px] text-binance-muted font-mono truncate">
                  {pvpStats.top_march
                    ? `${pvpStats.top_march.battle_count} battles recorded`
                    : "-"}
                </div>
              </div>
            </div>

            {/* Hospital Healing Summary Card (PvP) */}
            {d.healing_summary && (
              <HospitalHealingCard
                healing={d.healing_summary}
                language={language}
                speedupUnit={speedupUnit}
                onUpdateConfig={onUpdateHealingConfig}
                context="pvp"
              />
            )}

            {/* SVG Multi-Line / Area Chart */}
            <div className="p-3.5 rounded-md bg-binance-card border border-binance-hairline space-y-3">
              <div className="flex items-center justify-between text-xs border-b border-binance-hairline pb-2.5 flex-wrap gap-2">
                <div className="flex items-center gap-2.5 flex-wrap">
                  <div className="flex items-center gap-1.5">
                    <Swords className="w-4 h-4 text-purple-400" />
                    <span className="font-semibold text-binance-body">
                      {t("pvpChartTitle")}
                    </span>
                  </div>

                  {/* View Mode Segmented Control */}
                  <div className="flex items-center rounded bg-binance-elevated/70 p-0.5 border border-binance-hairline text-[10px] font-mono">
                    {(["auto", "hourly", "daily", "weekly"] as const).map((vm) => (
                      <button
                        key={vm}
                        type="button"
                        onClick={() => {
                          setPvpViewMode(vm);
                          pvpZoomState.reset();
                        }}
                        className={`px-2 py-0.5 rounded transition-all capitalize ${
                          pvpViewMode === vm
                            ? "bg-purple-500 text-white font-bold shadow-xs"
                            : "text-binance-muted hover:text-binance-body"
                        }`}
                      >
                        {vm === "auto"
                          ? "Auto"
                          : vm === "hourly"
                          ? t("viewModeHourly")
                          : vm === "daily"
                          ? t("viewModeDaily")
                          : t("viewModeWeekly")}
                      </button>
                    ))}
                  </div>

                  <ChartZoomControls
                    zoomState={pvpZoomState}
                    ringClassName="focus-visible:ring-purple-400"
                    labels={{
                      controls: t("pvpChartZoomControls"),
                      previous: t("pvpChartPreviousRange"),
                      zoomOut: t("pvpChartZoomOut"),
                      zoomIn: t("pvpChartZoomIn"),
                      reset: t("pvpChartZoomReset"),
                      next: t("pvpChartNextRange"),
                    }}
                  />
                </div>

                {/* Legend Indicators */}
                <div className="flex items-center gap-3 text-[10px] font-mono flex-wrap">
                  <span className="flex items-center gap-1.5 text-binance-green font-medium">
                    <span className="w-2.5 h-0.5 bg-binance-green" />{" "}
                    {t("pvpKillsDealt")} (Left Y)
                  </span>
                  <span className="flex items-center gap-1.5 text-binance-red font-medium">
                    <span className="w-2.5 h-0.5 bg-binance-red" />{" "}
                    {t("pvpKillsTaken")} (Left Y)
                  </span>
                  <span className="flex items-center gap-1.5 text-binance-yellow font-medium">
                    <span className="w-2.5 h-0.5 bg-binance-yellow" />{" "}
                    {t("pvpTradeRatio")} (Right Y)
                  </span>
                  <span className="flex items-center gap-1.5 text-binance-muted/70">
                    <span className="w-2.5 h-0.5 border-b border-dashed border-binance-muted" />{" "}
                    {t("pvpBreakEven")}
                  </span>
                  <span className="flex items-center gap-1.5 text-purple-700 dark:text-purple-300 font-medium">
                    <span className="w-2 h-2 rounded-full border border-purple-400" />{" "}
                    {t("pvpTotalBattles")}
                  </span>
                </div>
              </div>

              {/* Chart Canvas */}
              <div className="w-full relative py-1 border-b border-binance-hairline pb-2">
                {visiblePvpTimeline.length === 0 ? (
                  <div className="h-48 w-full flex flex-col items-center justify-center text-xs font-mono text-binance-muted gap-2">
                    <Crosshair className="w-8 h-8 text-binance-muted/30 stroke-1" />
                    <span>{t("pvpEmptyTitle")}</span>
                  </div>
                ) : (
                  <div className="relative h-48 w-full select-none">
                    <ResponsiveChartSvg
                      viewBox={`0 0 ${pvpSvgViewWidth} ${pvpSvgViewHeight}`}
                      className="w-full h-full overflow-visible"
                    >
                      <defs>
                        <linearGradient
                          id="pvpDealtGrad"
                          x1="0"
                          y1="0"
                          x2="0"
                          y2="1"
                        >
                          <stop
                            offset="0%"
                            stopColor="#0ecb81"
                            stopOpacity="0.32"
                          />
                          <stop
                            offset="100%"
                            stopColor="#0ecb81"
                            stopOpacity="0.0"
                          />
                        </linearGradient>
                        <linearGradient
                          id="pvpTakenGrad"
                          x1="0"
                          y1="0"
                          x2="0"
                          y2="1"
                        >
                          <stop
                            offset="0%"
                            stopColor="#f6465d"
                            stopOpacity="0.25"
                          />
                          <stop
                            offset="100%"
                            stopColor="#f6465d"
                            stopOpacity="0.0"
                          />
                        </linearGradient>
                      </defs>

                      {/* Subtle Horizontal Gridlines */}
                      {[0.25, 0.5, 0.75, 1.0].map((frac, gIdx) => {
                        const y = pvpBaselineY - frac * pvpAvailH;
                        const killsVal = Math.round(frac * maxPvpKills);
                        const ratioVal = Math.round(frac * maxPvpRatio);
                        return (
                          <g key={`pvp-grid-${gIdx}`}>
                            <line
                              x1={pvpPadLeft}
                              y1={y}
                              x2={pvpSvgViewWidth - pvpPadRight}
                              y2={y}
                              stroke="#2b313a"
                              strokeWidth="0.8"
                              strokeDasharray="3,3"
                              strokeOpacity="0.45"
                            />
                            <text
                              x={pvpPadLeft - 8}
                              y={y + 3}
                              fill="#5e6673"
                              fontSize="8"
                              fontFamily="monospace"
                              textAnchor="end"
                            >
                              {killsVal >= 1000
                                ? `${(killsVal / 1000).toFixed(0)}k`
                                : killsVal}
                            </text>
                            <text
                              x={pvpSvgViewWidth - pvpPadRight + 8}
                              y={y + 3}
                              fill="#5e6673"
                              fontSize="8"
                              fontFamily="monospace"
                              textAnchor="start"
                            >
                              {ratioVal}%
                            </text>
                          </g>
                        );
                      })}

                      {/* Dashed Break-Even 1.0x (100%) Reference Line */}
                      {pvpBreakEvenY >= pvpTopY &&
                        pvpBreakEvenY <= pvpBaselineY && (
                          <g>
                            <line
                              x1={pvpPadLeft}
                              y1={pvpBreakEvenY}
                              x2={pvpSvgViewWidth - pvpPadRight}
                              y2={pvpBreakEvenY}
                              stroke="rgb(var(--bn-yellow))"
                              strokeWidth="1"
                              strokeDasharray="4,4"
                              strokeOpacity="0.45"
                            />
                            <text
                              x={pvpSvgViewWidth - pvpPadRight + 8}
                              y={pvpBreakEvenY + 3}
                              fill="rgb(var(--bn-yellow))"
                              fontSize="8"
                              fontFamily="monospace"
                              fontWeight="bold"
                              textAnchor="start"
                              opacity="0.8"
                            >
                              1.0x
                            </text>
                          </g>
                        )}

                      {/* Area Fills */}
                      {pvpDealtAreaPath && (
                        <path
                          d={pvpDealtAreaPath}
                          fill="url(#pvpDealtGrad)"
                          className="pointer-events-none"
                        />
                      )}
                      {pvpTakenAreaPath && (
                        <path
                          d={pvpTakenAreaPath}
                          fill="url(#pvpTakenGrad)"
                          className="pointer-events-none"
                        />
                      )}

                      {/* Line Paths */}
                      {pvpDealtLinePath && (
                        <path
                          d={pvpDealtLinePath}
                          fill="none"
                          stroke="#0ecb81"
                          strokeWidth="2.2"
                          strokeLinecap="round"
                          strokeLinejoin="round"
                          className="pointer-events-none"
                        />
                      )}
                      {pvpTakenLinePath && (
                        <path
                          d={pvpTakenLinePath}
                          fill="none"
                          stroke="#f6465d"
                          strokeWidth="2.2"
                          strokeLinecap="round"
                          strokeLinejoin="round"
                          className="pointer-events-none"
                        />
                      )}
                      {pvpRatioLinePath && (
                        <path
                          d={pvpRatioLinePath}
                          fill="none"
                          stroke="rgb(var(--bn-yellow))"
                          strokeWidth="2.5"
                          strokeLinecap="round"
                          strokeLinejoin="round"
                          className="pointer-events-none"
                        />
                      )}

                      {/* Nodes & Interactive Points */}
                      {pvpChartPoints.map((pt) => {
                        const isHovered = hoveredPvpIdx === pt.idx;
                        return (
                          <g key={`pvp-pt-${pt.idx}`}>
                            {isHovered && (
                              <line
                                x1={pt.x}
                                y1={pvpTopY}
                                x2={pt.x}
                                y2={pvpBaselineY}
                                stroke="#a855f7"
                                strokeWidth="1"
                                strokeDasharray="2,2"
                                strokeOpacity="0.8"
                                className="pointer-events-none"
                              />
                            )}
                            {/* Dealt Dot */}
                            <PvpChartNode
                              cx={pt.x}
                              cy={pt.dealtY}
                              r={isHovered ? 5.5 : 3}
                              fill="#0ecb81"
                              hasEngagement={pt.item.battle_count > 0}
                              strokeWidth={isHovered ? 2 : 1.5}
                              className="cursor-pointer transition-all"
                              onMouseEnter={() => setHoveredPvpIdx(pt.idx)}
                              onMouseLeave={() => setHoveredPvpIdx(null)}
                            />
                            {/* Taken Dot */}
                            <PvpChartNode
                              cx={pt.x}
                              cy={pt.takenY}
                              r={isHovered ? 5.5 : 3}
                              fill="#f6465d"
                              hasEngagement={pt.item.battle_count > 0}
                              strokeWidth={isHovered ? 2 : 1.5}
                              className="cursor-pointer transition-all"
                              onMouseEnter={() => setHoveredPvpIdx(pt.idx)}
                              onMouseLeave={() => setHoveredPvpIdx(null)}
                            />
                            {/* Ratio Dot */}
                            <PvpChartNode
                              cx={pt.x}
                              cy={pt.ratioY}
                              r={isHovered ? 6.5 : 4}
                              fill="rgb(var(--bn-yellow))"
                              hasEngagement={pt.item.battle_count > 0}
                              strokeWidth={isHovered ? 2.5 : 1.5}
                              className="cursor-pointer transition-all"
                              onMouseEnter={() => setHoveredPvpIdx(pt.idx)}
                              onMouseLeave={() => setHoveredPvpIdx(null)}
                            />
                          </g>
                        );
                      })}

                      {/* X Axis Labels */}
                      {pvpChartPoints.map((pt) => {
                        if (
                          pt.idx % pvpXAxisLabelInterval !== 0 &&
                          pt.idx !== pvpChartPoints.length - 1
                        ) {
                          return null;
                        }
                        const isHovered = hoveredPvpIdx === pt.idx;
                        return (
                          <text
                            key={`pvp-lbl-${pt.idx}`}
                            x={pt.x}
                            y={pvpBaselineY + 16}
                            fill={isHovered ? "rgb(var(--bn-body))" : "rgb(var(--bn-muted))"}
                            fontWeight={isHovered ? "bold" : "normal"}
                            fontSize="9"
                            fontFamily="monospace"
                            textAnchor="middle"
                            className="cursor-pointer transition-colors"
                            onMouseEnter={() => setHoveredPvpIdx(pt.idx)}
                            onMouseLeave={() => setHoveredPvpIdx(null)}
                          >
                            {pt.item.label}
                          </text>
                        );
                      })}
                    </ResponsiveChartSvg>

                    {/* Interactive Floating Tooltip */}
                    {hoveredPvpIdx !== null && pvpChartPoints[hoveredPvpIdx] && (
                      (() => {
                        const pt = pvpChartPoints[hoveredPvpIdx];
                        const item = pt.item;
                        const leftPct = (pt.x / pvpSvgViewWidth) * 100;
                        const alignRight = leftPct > 65;
                        const netKp = item.kp_gained - item.kp_lost;

                        return (
                          <div
                            style={{
                              left: `${leftPct}%`,
                              top: `${
                                Math.min(pt.ratioY, pt.dealtY, pt.takenY) * 0.7
                              }px`,
                              transform: alignRight
                                ? "translate(-105%, 0)"
                                : "translate(15%, 0)",
                            }}
                            className="absolute z-20 pointer-events-none p-2.5 rounded-md bg-binance-elevated/95 border border-purple-500/40 shadow-xl backdrop-blur-md text-[11px] font-mono space-y-1.5 min-w-[210px]"
                          >
                            <div className="flex items-center justify-between pb-1 border-b border-binance-hairline">
                              <span className="font-bold text-binance-body">
                                {item.label}
                              </span>
                              <span className="text-purple-400 font-semibold">
                                {item.battle_count}{" "}
                                {t("pvpTotalBattles").toLowerCase()}
                              </span>
                            </div>

                            <div className="space-y-1 text-[10px]">
                              <div className="flex items-center justify-between">
                                <span className="text-binance-green font-medium">
                                  {t("pvpKillsDealt")}:
                                </span>
                                <span className="font-bold text-binance-green">
                                  {item.kills_dealt.toLocaleString()} (T4:{" "}
                                  {item.kills_t4_dealt.toLocaleString()} · T5:{" "}
                                  {item.kills_t5_dealt.toLocaleString()})
                                </span>
                              </div>
                              <div className="flex items-center justify-between">
                                <span className="text-binance-red font-medium">
                                  {t("pvpKillsTaken")}:
                                </span>
                                <span className="font-bold text-binance-red">
                                  {item.kills_taken.toLocaleString()} (T4:{" "}
                                  {item.kills_t4_taken.toLocaleString()} · T5:{" "}
                                  {item.kills_t5_taken.toLocaleString()})
                                </span>
                              </div>
                              <div className="flex items-center justify-between pt-0.5 border-t border-binance-hairline/60">
                                <span className="text-binance-muted">
                                  {t("pvpNetKp")}:
                                </span>
                                <span
                                  className={`font-bold ${
                                    netKp >= 0
                                      ? "text-binance-green"
                                      : "text-binance-red"
                                  }`}
                                >
                                  {netKp >= 0 ? "+" : ""}
                                  {formatKp(netKp)}
                                </span>
                              </div>
                              <div className="flex items-center justify-between">
                                <span className="text-binance-yellow font-semibold">
                                  {t("pvpTradeRatio")}:
                                </span>
                                <span className="font-bold text-binance-yellow text-xs">
                                  {(item.trade_ratio_pct / 100).toFixed(2)}x (
                                  {item.trade_ratio_pct.toFixed(1)}%)
                                </span>
                              </div>
                            </div>
                          </div>
                        );
                      })()
                    )}
                  </div>
                )}
              </div>
            </div>
          </div>
        )}
      </div>
  );
};
