import { OverlayConfig, PinnedItemKey } from "../../types";

export interface PinnedPreset {
  id: string;
  labelEn: string;
  labelVi: string;
  key: PinnedItemKey;
}

export const PINNED_PRESETS: PinnedPreset[] = [
  {
    id: "gems",
    labelEn: "Gems",
    labelVi: "Đá Quý",
    key: { CatalogItem: { itype: 1, isub: 2, canonical_name: "Gems" } },
  },
  {
    id: "crystals",
    labelEn: "Crystals",
    labelVi: "Pha Lê",
    key: { CatalogItem: { itype: 1, isub: 9, canonical_name: "Crystals" } },
  },
  {
    id: "books",
    labelEn: "Covenant Books",
    labelVi: "Sách Giao Ước",
    key: {
      CatalogItem: { itype: 2, isub: 3, canonical_name: "Book of Covenant" },
    },
  },
  {
    id: "arrows",
    labelEn: "Arrows",
    labelVi: "Mũi tên chống trả",
    key: {
      CatalogItem: { itype: 2, isub: 4, canonical_name: "Arrow of Resistance" },
    },
  },
  {
    id: "spd_univ",
    labelEn: "Univ Speedup",
    labelVi: "Tăng tốc Chung",
    key: "SpeedupUniversal",
  },
  {
    id: "spd_train",
    labelEn: "Train Speedup",
    labelVi: "Tăng tốc huấn luyện",
    key: "SpeedupTraining",
  },
  {
    id: "spd_heal",
    labelEn: "Heal Speedup",
    labelVi: "Tăng tốc chữa lành",
    key: "SpeedupHealing",
  },
];

export function isSamePinnedKey(a?: PinnedItemKey | null, b?: PinnedItemKey | null): boolean {
  if (!a || !b) return false;
  if (typeof a === "string" && typeof b === "string") {
    return a === b;
  }
  if (
    typeof a === "object" &&
    typeof b === "object" &&
    "CatalogItem" in a &&
    "CatalogItem" in b
  ) {
    return (
      a.CatalogItem?.canonical_name?.toLowerCase() ===
      b.CatalogItem?.canonical_name?.toLowerCase()
    );
  }
  return false;
}

export function normalizeUid(uid: string): string {
  return uid.replace(/^player_/, "").trim();
}

export const DEFAULT_OVERLAY_CFG: OverlayConfig = {
  enabled: false,
  mode: "Combined",
  filter: "all-rewards",
  opacity: 0.9,
  text_color_hex: "#F8FAFC",
  accent_color_hex: "#38BDF8",
  offset_x: 16,
  offset_y: 60,
  width: 240,
  font_size: 10.5,
  pinned_items: [
    { CatalogItem: { itype: 1, isub: 2, canonical_name: "Gems" } },
    { CatalogItem: { itype: 2, isub: 3, canonical_name: "Book of Covenant" } },
    {
      CatalogItem: { itype: 2, isub: 4, canonical_name: "Arrow of Resistance" },
    },
    "SpeedupUniversal",
  ],
  hotkey_enabled: true,
  transparent_bg: false,
  fade_timeout_secs: 0,
  fade_style: "Dim",
  fade_dim_opacity: 0.25,
  card_count: 3,
};

export interface MockPvpSession {
  troop_id: string;
  primary_commander_id: number;
  primary_commander_name: string;
  primary_is_expertised: boolean;
  secondary_commander_id: number;
  secondary_commander_name: string;
  secondary_is_expertised: boolean;
  display_pair_name: string;
  combat_type: "open-field" | "rally" | "garrison";
  kills_dealt: number;
  trade_ratio_pct: number;
  battle_count: number;
  last_time_vn: string;
  is_death: boolean;
}

export const MOCK_PVP_PREVIEW_SESSIONS: MockPvpSession[] = [
  {
    troop_id: "preview_pvp_1",
    primary_commander_id: 140,
    primary_commander_name: "Scipio Africanus",
    primary_is_expertised: true,
    secondary_commander_id: 185,
    secondary_commander_name: "Liu Che",
    secondary_is_expertised: true,
    display_pair_name: "Scipio (P) / Liu Che",
    combat_type: "open-field",
    kills_dealt: 118240,
    trade_ratio_pct: 154,
    battle_count: 3,
    last_time_vn: "2026-11-17 19:14:02",
    is_death: true,
  },
  {
    troop_id: "preview_pvp_2",
    primary_commander_id: 138,
    primary_commander_name: "Alexander Nevsky",
    primary_is_expertised: true,
    secondary_commander_id: 148,
    secondary_commander_name: "Joan of Arc",
    secondary_is_expertised: true,
    display_pair_name: "Nevsky / Joan (P)",
    combat_type: "rally",
    kills_dealt: 685000,
    trade_ratio_pct: 122,
    battle_count: 2,
    last_time_vn: "2026-11-17 19:08:45",
    is_death: false,
  },
  {
    troop_id: "preview_pvp_3",
    primary_commander_id: 179,
    primary_commander_name: "Zhuge Liang",
    primary_is_expertised: true,
    secondary_commander_id: 3,
    secondary_commander_name: "Sun Tzu",
    secondary_is_expertised: true,
    display_pair_name: "Zhuge Liang / Sun Tzu",
    combat_type: "garrison",
    kills_dealt: 1420000,
    trade_ratio_pct: 168,
    battle_count: 4,
    last_time_vn: "2026-11-17 18:55:10",
    is_death: false,
  },
];

export const MOCK_PVE_PREVIEW_CARDS = [
  {
    icon: "/npc/S10_barbarian_lod3.png",
    name: "Lvl 52 English Soldiers",
    tag: "Barb",
    tagClass: "bg-sky-100 text-sky-900 border-sky-300",
    rewards: "+50 Gems · +2 Books",
    pct: "100% · T3",
    coord: "(450, 782)",
    time: "14:32",
  },
  {
    icon: "/npc/barbarian_fort_lod3.png",
    name: "Barbarian Fort Lvl 10",
    tag: "Fort",
    tagClass: "bg-amber-100 text-amber-900 border-amber-300",
    rewards: "+1.2M Food · +4 Books",
    pct: "100% · Fort",
    coord: "(612, 340)",
    time: "14:28",
  },
  {
    icon: "/npc/S10_barbarian_guardian_lod3.png",
    name: "Sanctum Guardian Lvl 5",
    tag: "Guardian",
    tagClass: "bg-emerald-100 text-emerald-900 border-emerald-300",
    rewards: "+12,000 XP · +1 Rune",
    pct: "100% · Holy",
    coord: "(589, 412)",
    time: "14:20",
  },
];

export function formatCompactCount(val: number): string {
  if (val >= 1_000_000) {
    return `${(val / 1_000_000).toFixed(2)}M`;
  }
  if (val >= 1_000) {
    return `${(val / 1_000).toFixed(1)}K`;
  }
  return Math.round(val).toLocaleString();
}

export function getPvpBadgeSrc(kills: number): string {
  if (kills >= 100_000) return "/hud/badges/pvp_badge_gold_100k.png";
  if (kills >= 35_000) return "/hud/badges/pvp_badge_gold_35k.png";
  return "/hud/badges/pvp_badge_silver.png";
}

export function getRallyGarrisonBadgeSrc(kills: number): string | null {
  if (kills >= 1_000_000) return "/hud/badges/pvp_badge_rally_1m.png";
  if (kills >= 500_000) return "/hud/badges/pvp_badge_rally_500k.png";
  return null;
}

export function getRatioBadgeClass(pct: number): string {
  if (pct >= 120) return "text-emerald-800";
  if (pct >= 100) return "text-sky-800";
  return "text-rose-800";
}
