import React from "react";
import { getChartRange as getPvpChartRange } from "../../components/ChartZoomControls";

export { getPvpChartRange };

export const formatKp = (val: number) => {
  if (val >= 1_000_000_000) return `${(val / 1_000_000_000).toFixed(2)}B`;
  if (val >= 1_000_000) return `${(val / 1_000_000).toFixed(2)}M`;
  if (val >= 1_000) return `${(val / 1_000).toFixed(1)}k`;
  return val.toLocaleString();
};

export const buildSplinePath = (pts: Array<{ x: number; y: number }>) => {
  if (pts.length === 0) return "";
  if (pts.length === 1) return `M ${pts[0].x - 15} ${pts[0].y} L ${pts[0].x + 15} ${pts[0].y}`;
  let d = `M ${pts[0].x} ${pts[0].y}`;
  for (let i = 0; i < pts.length - 1; i++) {
    const p0 = pts[i];
    const p1 = pts[i + 1];
    const mx = (p0.x + p1.x) / 2;
    d += ` C ${mx} ${p0.y}, ${mx} ${p1.y}, ${p1.x} ${p1.y}`;
  }
  return d;
};

export const buildAreaPath = (
  pts: Array<{ x: number; y: number }>,
  baselineY: number,
  linePath: string
) => {
  if (pts.length <= 1 || !linePath) return "";
  const first = pts[0];
  const last = pts[pts.length - 1];
  return `${linePath} L ${last.x} ${baselineY} L ${first.x} ${baselineY} Z`;
};

export type BenchmarkSortKey =
  | "target"
  | "level"
  | "ap"
  | "runs"
  | "yield"
  | "wounded"
  | "covenant"
  | "rating";

export const getTargetType = (tb: {
  target_name?: string;
  battle_type?: string;
}): "fort" | "motte" | "barbarian" | "other" => {
  if (tb.battle_type) {
    const bt = tb.battle_type.toLowerCase();
    if (bt.includes("fort")) return "fort";
    if (bt.includes("motte")) return "motte";
    if (bt.includes("barb")) return "barbarian";
  }
  const name = (tb.target_name || "").toLowerCase();
  if (name.includes("fort")) return "fort";
  if (name.includes("motte")) return "motte";
  if (name.includes("barb")) return "barbarian";
  return "other";
};

export const getTargetLevel = (tb: {
  target_name?: string;
  level?: number;
}): number => {
  if (tb.level !== undefined && tb.level > 0) return tb.level;
  const match = (tb.target_name || "").match(/(\d+)/);
  return match ? parseInt(match[1], 10) : 0;
};

export const ResponsiveChartSvg: React.FC<
  React.SVGProps<SVGSVGElement>
> = ({ children, ...props }) => (
  <svg {...props} preserveAspectRatio="xMidYMid meet">
    {children}
  </svg>
);

export const PvpChartNode: React.FC<
  React.SVGProps<SVGCircleElement> & { hasEngagement: boolean }
> = ({ hasEngagement, ...props }) => (
  <circle
    {...props}
    stroke={hasEngagement ? "#a855f7" : "rgb(var(--bn-canvas))"}
  />
);
