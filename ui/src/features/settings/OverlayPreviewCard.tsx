import React from "react";
import { AppLanguage, OverlayConfig } from "../../types";
import { CommanderCardPair } from "../../components/CommanderCardPair";
import {
  formatCompactCount,
  getPvpBadgeSrc,
  getRallyGarrisonBadgeSrc,
  getRatioBadgeClass,
  MOCK_PVE_PREVIEW_CARDS,
  MOCK_PVP_PREVIEW_SESSIONS,
} from "./overlaySettingsHelpers";

interface OverlayPreviewCardProps {
  overlayCfg: OverlayConfig;
  language: AppLanguage;
  setPreviewTab: (tab: "auto" | "pve" | "pvp") => void;
  isPvpPreview: boolean;
}

export const OverlayPreviewCard: React.FC<OverlayPreviewCardProps> = ({
  overlayCfg,
  language,
  setPreviewTab,
  isPvpPreview,
}) => {
  return (
          <div className="pt-3 border-t border-binance-hairline space-y-2">
            <div className="flex flex-wrap items-center justify-between gap-2 text-[11px] font-mono">
              <div className="flex items-center gap-2">
                <span className="text-binance-muted">
                  {language === "vi" ? "Xem trước giao diện HUD trực quan" : "Live HUD Visual Preview"}
                </span>
                <div className="flex items-center bg-binance-canvas p-0.5 rounded border border-binance-hairline text-[10px]">
                  <button
                    type="button"
                    onClick={() => setPreviewTab("pve")}
                    className={`px-2 py-0.5 rounded transition-all ${
                      !isPvpPreview
                        ? "bg-binance-elevated text-binance-yellow font-bold shadow-xs border border-binance-yellow/40"
                        : "text-binance-muted hover:text-binance-body"
                    }`}
                  >
                    {language === "vi" ? "PvE Rơi đồ" : "PvE Drops"}
                  </button>
                  <button
                    type="button"
                    onClick={() => setPreviewTab("pvp")}
                    className={`px-2 py-0.5 rounded transition-all ${
                      isPvpPreview
                        ? "bg-binance-elevated text-binance-yellow font-bold shadow-xs border border-binance-yellow/40"
                        : "text-binance-muted hover:text-binance-body"
                    }`}
                  >
                    {language === "vi" ? "PvP Chiến báo" : "PvP Reports"}
                  </button>
                </div>
              </div>

              <div className="flex items-center gap-2">
                {(overlayCfg.fade_timeout_secs ?? 0) > 0 && (
                  <span
                    className={`text-[10px] border rounded px-1.5 py-0.2 ${
                      overlayCfg.enabled
                        ? "text-binance-yellow border-binance-yellow/40 bg-binance-yellow/10"
                        : "text-binance-muted border-binance-hairline bg-binance-hairline/20 opacity-60"
                    }`}
                  >
                    Fade {overlayCfg.fade_timeout_secs}s ({overlayCfg.fade_style === "Hide" ? "Hide" : `Dim ${Math.round((overlayCfg.fade_dim_opacity ?? 0.25) * 100)}%`})
                  </span>
                )}
                <span
                  className={`px-1.5 py-0.5 rounded text-[10px] font-mono border ${
                    overlayCfg.enabled
                      ? "bg-binance-green/15 text-binance-green border-binance-green/40"
                      : "bg-binance-muted/15 text-binance-muted border-binance-hairline"
                  }`}
                >
                  {overlayCfg.enabled
                    ? language === "vi"
                      ? "Đang bật"
                      : "Enabled"
                    : language === "vi"
                    ? "Đã tắt"
                    : "Disabled"}
                </span>
                <span className="text-[10px] text-binance-muted">
                  Mode: {overlayCfg.mode}
                </span>
              </div>
            </div>

            <div
              style={{
                opacity: overlayCfg.opacity ?? 0.95,
                fontSize: `${Math.max(8.0, Math.min(32, overlayCfg.font_size ?? 10.5))}px`,
                maxWidth: `${Math.max(220, Math.min(520, overlayCfg.width ?? 280))}px`,
                color: overlayCfg.text_color_hex || "#F8FAFC",
                textShadow: "0 1px 2px rgba(0,0,0,0.95), 0 0 2px rgba(0,0,0,0.95)",
              }}
              className={`rounded p-2 border border-slate-700/90 select-none transition-all duration-200 ${
                overlayCfg.transparent_bg
                  ? "bg-transparent border-dashed border-sky-400/60"
                  : "bg-[#060a14]/75 shadow-lg"
              }`}
            >
              {overlayCfg.mode === "Hidden" ? (
                <div className="text-[11px] text-slate-400 italic text-center py-2">
                  {language === "vi" ? "HUD đang ở chế độ ẩn" : "HUD is set to Hidden"}
                </div>
              ) : (
                <div className="space-y-1.5">
                  {(overlayCfg.mode === "MiniHud" || overlayCfg.mode === "Combined") && (
                    <div className="flex items-center gap-1 flex-wrap font-mono leading-none">
                      {isPvpPreview ? (
                        <>
                          <div
                            className={`flex items-center gap-1 px-1.5 py-0.5 rounded text-[0.88em] text-slate-200 font-medium ${
                              overlayCfg.transparent_bg
                                ? "bg-transparent border border-white/10"
                                : "bg-[#060a14]/75 border border-slate-700/80"
                            }`}
                          >
                            <span className="text-fuchsia-400 font-bold">14P</span>
                            <span>·</span>
                            <span className="text-red-400 font-bold">8M</span>
                            <span>·</span>
                            <span className="text-amber-400 font-bold">12F</span>
                            <span>·</span>
                            <span className="text-sky-400 font-bold">24B</span>
                          </div>
                          <div
                            className={`flex items-center gap-1 px-1.5 py-0.5 rounded text-[0.88em] ${
                              overlayCfg.transparent_bg
                                ? "bg-transparent border border-white/10"
                                : "bg-[#060a14]/75 border border-slate-700/80"
                            }`}
                          >
                            <span
                              className="font-bold"
                              style={{ color: overlayCfg.accent_color_hex || "#38BDF8" }}
                            >
                              KP
                            </span>
                            <span
                              className="font-bold"
                              style={{ color: overlayCfg.text_color_hex || "#F8FAFC" }}
                            >
                              +1.45M
                            </span>
                          </div>
                          <div
                            className={`flex items-center gap-1 px-1.5 py-0.5 rounded text-[0.88em] ${
                              overlayCfg.transparent_bg
                                ? "bg-transparent border border-white/10"
                                : "bg-[#060a14]/75 border border-slate-700/80"
                            }`}
                          >
                            <span
                              className="font-bold"
                              style={{ color: overlayCfg.accent_color_hex || "#38BDF8" }}
                            >
                              KILLS
                            </span>
                            <span
                              className="font-bold"
                              style={{ color: overlayCfg.text_color_hex || "#F8FAFC" }}
                            >
                              72.5K
                            </span>
                          </div>
                          <div
                            className={`flex items-center gap-1 px-1.5 py-0.5 rounded text-[0.88em] ${
                              overlayCfg.transparent_bg
                                ? "bg-transparent border border-white/10"
                                : "bg-[#060a14]/75 border border-slate-700/80"
                            }`}
                          >
                            <span
                              className="font-bold"
                              style={{ color: overlayCfg.accent_color_hex || "#38BDF8" }}
                            >
                              RATIO
                            </span>
                            <span className="font-bold text-emerald-400">142%</span>
                          </div>
                        </>
                      ) : (
                        <>
                          {/* Battle count pill rendered first matching in-game OverlayView */}
                          <div
                            className={`flex items-center gap-1 px-1.5 py-0.5 rounded text-[0.88em] text-slate-200 font-medium ${
                              overlayCfg.transparent_bg
                                ? "bg-transparent border border-white/10"
                                : "bg-[#060a14]/75 border border-slate-700/80"
                            }`}
                          >
                            <span className="text-red-400 font-bold">8M</span>
                            <span>·</span>
                            <span className="text-amber-400 font-bold">12F</span>
                            <span>·</span>
                            <span className="text-sky-400 font-bold">24B</span>
                          </div>
                          <div
                            className={`flex items-center gap-1 px-1.5 py-0.5 rounded text-[0.88em] ${
                              overlayCfg.transparent_bg
                                ? "bg-transparent border border-white/10"
                                : "bg-[#060a14]/75 border border-slate-700/80"
                            }`}
                          >
                            <span
                              className="font-bold"
                              style={{ color: overlayCfg.accent_color_hex || "#38BDF8" }}
                            >
                              GEMS
                            </span>
                            <span
                              className="font-bold"
                              style={{ color: overlayCfg.text_color_hex || "#F8FAFC" }}
                            >
                              12,450
                            </span>
                          </div>
                          <div
                            className={`flex items-center gap-1 px-1.5 py-0.5 rounded text-[0.88em] ${
                              overlayCfg.transparent_bg
                                ? "bg-transparent border border-white/10"
                                : "bg-[#060a14]/75 border border-slate-700/80"
                            }`}
                          >
                            <span
                              className="font-bold"
                              style={{ color: overlayCfg.accent_color_hex || "#38BDF8" }}
                            >
                              SPD
                            </span>
                            <span
                              className="font-bold"
                              style={{ color: overlayCfg.text_color_hex || "#F8FAFC" }}
                            >
                              14h 20m
                            </span>
                          </div>
                        </>
                      )}
                    </div>
                  )}

                  {(overlayCfg.mode === "Cards" || overlayCfg.mode === "Combined") && (
                    <div className="space-y-1">
                      {isPvpPreview ? (
                        MOCK_PVP_PREVIEW_SESSIONS.slice(
                          0,
                          Math.min(overlayCfg.card_count ?? 3, 3)
                        ).map((session) => {
                          const combatType = session.combat_type || "open-field";

                          const badgeText =
                            combatType === "open-field"
                              ? "Field"
                              : combatType === "rally"
                              ? "Rally"
                              : "Garrison";

                          return (
                            <div
                              key={session.troop_id}
                              className="relative rounded-md overflow-hidden px-3.5 py-2 pe-10 flex items-center gap-2.5 min-h-[58px]"
                              style={{
                                backgroundImage: "url('/hud/img_MailBarSelected.png')",
                                backgroundSize: "100% 100%",
                                backgroundRepeat: "no-repeat",
                                textShadow: "none",
                              }}
                            >
                              {/* Structure: Left CommanderPair, Right 3-lines */}
                              <div className="flex items-center gap-2.5 w-full min-w-0">
                                {/* Left: Commander Pair */}
                                <div className="shrink-0 flex items-center justify-center">
                                  <CommanderCardPair
                                    primaryId={session.primary_commander_id}
                                    primaryName={session.primary_commander_name}
                                    primaryIsExpertised={session.primary_is_expertised}
                                    secondaryId={session.secondary_commander_id}
                                    secondaryName={session.secondary_commander_name}
                                    secondaryIsExpertised={session.secondary_is_expertised}
                                    size="md"
                                    showWakeupBadge={false}
                                    showEmblem={false}
                                  />
                                </div>

                                {/* Right 3-line Stack */}
                                <div className="flex flex-col justify-between flex-1 min-w-0 overflow-hidden leading-tight">
                                  {/* Line 1: [Type of report] */}
                                  <div className="flex items-center justify-between gap-1 min-w-0">
                                    <span className="font-bold truncate text-[0.92em] text-slate-900 tracking-tight">
                                      {session.display_pair_name}
                                    </span>
                                    <div className="flex items-center gap-1 shrink-0">
                                      {combatType === "rally" || combatType === "garrison" ? (
                                        getRallyGarrisonBadgeSrc(session.kills_dealt) ? (
                                          <img
                                            src={getRallyGarrisonBadgeSrc(session.kills_dealt)!}
                                            alt={badgeText}
                                            className="h-[30px] w-auto object-contain shrink-0 filter drop-shadow-sm"
                                            title={`${badgeText} (${session.kills_dealt.toLocaleString()} Kills)`}
                                          />
                                        ) : null
                                      ) : (
                                          <img
                                          src={getPvpBadgeSrc(session.kills_dealt)}
                                          alt="PvP Badge"
                                          className="h-[30px] w-auto object-contain shrink-0 filter drop-shadow-sm"
                                          title={`PvP (${session.kills_dealt.toLocaleString()} Kills)`}
                                        />
                                      )}
                                    </div>
                                  </div>

                                  {/* Line 2: [Statistic] */}
                                  <div className="flex items-center justify-between gap-1.5 min-w-0 text-[0.88em] font-mono">
                                    <span className="min-w-0 truncate text-amber-900 font-bold">
                                      +{formatCompactCount(session.kills_dealt)} Kills
                                    </span>
                                    <span
                                      className={`shrink-0 whitespace-nowrap font-bold ${getRatioBadgeClass(
                                        session.trade_ratio_pct
                                      )}`}
                                    >
                                      Ratio{" "}
                                      {session.trade_ratio_pct > 999
                                        ? ">999%"
                                        : `${session.trade_ratio_pct.toFixed(0)}%`}
                                    </span>
                                  </div>

                                  {/* Line 3: [Session Battle Count & Status] */}
                                  <div className="flex items-center justify-between gap-1 min-w-0 text-[0.80em] font-mono text-slate-600">
                                    <span className="min-w-0 truncate">
                                      {session.battle_count} battle
                                      {session.battle_count > 1 ? "s" : ""} · {session.last_time_vn.slice(11, 16)}
                                    </span>
                                  </div>
                                </div>
                              </div>
                            </div>
                          );
                        })
                      ) : (
                        MOCK_PVE_PREVIEW_CARDS.slice(
                          0,
                          Math.min(overlayCfg.card_count ?? 3, 3)
                        ).map((card, cIdx) => (
                          <div
                            key={cIdx}
                            className="relative rounded-md overflow-hidden px-3.5 py-2 pe-10 flex items-center gap-2.5 min-h-[58px]"
                            style={{
                              backgroundImage: "url('/hud/img_MailBarSelected.png')",
                              backgroundSize: "100% 100%",
                              backgroundRepeat: "no-repeat",
                              textShadow: "none",
                            }}
                          >
                            <div className="flex items-center gap-2.5 w-full min-w-0">
                              {/* Left: NPC Target Emblem */}
                              <div className="shrink-0 w-10 h-10 flex items-center justify-center p-0.5 overflow-hidden">
                                <img
                                  src={card.icon}
                                  alt="Target"
                                  className="w-full h-full object-contain filter drop-shadow-sm"
                                />
                              </div>
                              {/* Right: 3-line Stack */}
                              <div className="flex flex-col justify-between flex-1 min-w-0 leading-tight">
                                <div className="flex items-center justify-between gap-1 min-w-0">
                                  <span className="font-bold truncate text-[0.92em] text-slate-900 tracking-tight">
                                    {card.name}
                                  </span>
                                  <span
                                    className={`text-[8.5px] font-bold uppercase tracking-wider px-1.5 py-0.5 rounded border leading-none shrink-0 ${card.tagClass}`}
                                  >
                                    {card.tag}
                                  </span>
                                </div>
                                <div className="flex items-center justify-between gap-1 text-[0.88em] font-mono">
                                  <span className="text-amber-900 font-bold truncate">
                                    {card.rewards}
                                  </span>
                                  <span className="font-bold text-slate-800">
                                    {card.pct}
                                  </span>
                                </div>
                                <div className="flex items-center justify-between gap-1 text-[0.80em] font-mono text-slate-600">
                                  <span>{card.coord}</span>
                                  <span className="text-slate-500 font-medium">
                                    {card.time}
                                  </span>
                                </div>
                              </div>
                            </div>
                          </div>
                        ))
                      )}
                    </div>
                  )}
                </div>
              )}
            </div>
          </div>
  );
};
