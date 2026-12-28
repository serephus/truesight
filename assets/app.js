const TRANSLATIONS = {
  en: {
    "app.title": "Truesight — Dota 2 hero strength",
    "app.brandPrimary": "Truth",
    "app.brandAccent": "sight",
    "app.loadingRatings": "Loading ratings…",
    "app.viewsAria": "Views",
    "app.navStrength": "Hero strength",
    "app.navGraph": "Hero relationships",
    "app.navStats": "Game stats",
    "app.periodLabel": "Period",
    "app.periodDay": "Day",
    "app.periodWeek": "Week",
    "app.periodMonth": "Month",
    "app.searchPlaceholder": "Search hero…",
    "app.language": "Language",
    "app.headingStrength": "Hero strength",
    "app.headingStats": "Aggregate game statistics",
    "app.graphEdges": "Edges",
    "app.graphBoth": "Both",
    "app.graphWith": "Synergy",
    "app.graphAgainst": "Matchups",
    "app.graphRefresh": "Refresh",
    "app.graphReset": "Clear focus",
    "app.graphGroups": "Pick groups",
    "app.graphGroupA": "Group A",
    "app.graphGroupB": "Group B",
    "app.graphGroupClear": "Clear groups",
    "app.graphLegendRing": "Ring: rating",
    "app.graphLegendArc": "Avatar size: pick rate",
    "app.graphLegendGood": "Good synergy",
    "app.graphLegendBad": "Bad synergy",
    "app.graphLegendNeutral": "Neutral",
    "app.graphLegendGoodMatchup": "Good matchup",
    "app.graphLegendBadMatchup": "Bad matchup",
    "app.graphLegendWidth": "Thicker: stronger relationship",
    "app.loadingGraph": "Loading relationship graph…",
    "app.colRank": "#",
    "app.colHero": "Hero",
    "app.colRating": "Rating",
    "app.colSe": "±",
    "app.colDelta": "Δ",
    "app.colGames": "Games",
    "app.colWinRate": "Win rate",
    "app.statsTotalGamesTitle": "Total games played",
    "app.statsAllMatches": "all matches",
    "app.statsAvgDurationTitle": "Average game duration",
    "app.statsRankedAllPick": "Ranked All Pick",
    "app.statsModeRatioTitle": "Game mode ratio",
    "app.statsSharePerDay": "share per day · all matches",
    "app.statsHeroRatesTitle": "Hero rates",
    "app.statsHeroLabel": "Hero",
    "app.modalClose": "Close",
    "period.day": "Day",
    "period.week": "Week",
    "period.month": "Month",
    "lobby.0": "Normal",
    "lobby.1": "Practice",
    "lobby.2": "Tournament",
    "lobby.3": "Tutorial",
    "lobby.4": "Co-op vs Bots",
    "lobby.5": "Team Match",
    "lobby.6": "Solo Queue",
    "lobby.7": "Ranked",
    "lobby.8": "1v1 Mid",
    "lobby.9": "Battle Cup",
    "mode.0": "Unknown",
    "mode.1": "All Pick",
    "mode.2": "Captains Mode",
    "mode.3": "Captains Draft",
    "mode.4": "Random Draft",
    "mode.5": "Single Draft",
    "mode.6": "All Random",
    "mode.7": "Intro",
    "mode.8": "Diretide",
    "mode.9": "Reverse Captains Mode",
    "mode.11": "Tutorial",
    "mode.12": "Mid Only",
    "mode.13": "Least Played",
    "mode.14": "Limited Heroes",
    "mode.15": "Compendium",
    "mode.16": "Captains Mode",
    "mode.17": "Balanced Draft",
    "mode.18": "Ability Draft",
    "mode.20": "All Random Deathmatch",
    "mode.21": "1v1 Mid",
    "mode.22": "All Pick",
    "mode.23": "Turbo",
    "mode.24": "Mutation",
    "mode.25": "Coaches",
    "common.lobbyFallback": "Lobby {id}",
    "common.modeFallback": "Mode {id}",
    "chart.noData": "No data for this period yet.",
    "chart.timelineChart": "timeline chart",
    "chart.dailyPoints": "{count} daily points",
    "chart.hourlyPoints": "{count} hourly points",
    "duration.format": "{minutes}m {seconds}s",
    "stats.window": "Window",
    "stats.dailyBuckets": "Daily buckets",
    "stats.hourlyBuckets": "Hourly buckets",
    "stats.totalGames": "Total games",
    "stats.rankedAllPick": "Ranked All Pick",
    "stats.averageDuration": "Average duration",
    "stats.totalGamesChart": "total games",
    "stats.avgDurationChart": "average duration",
    "stats.modeRatioChart": "game mode ratio",
    "stats.gameCount": "{games} games",
    "stats.heroOption": "{name} · {pick}% pick · {win}% WR",
    "stats.noHeroPicks": "No hero picks for this period yet.",
    "stats.heroPickWinChart": "hero pick and win rate",
    "stats.pickRate": "Pick rate",
    "stats.ofAllHeroPicks": "of all hero picks",
    "stats.winRate": "Win rate",
    "graph.noRatingsPeriod": "No ratings for this period yet. The collector needs some public ranked matches first.",
    "graph.noRelationshipData": "No relationship data for this period yet.",
    "graph.nodeAria": "{name}: rating {rating}",
    "graph.graphAria": "Hero relationship graph",
    "graph.rating": "Rating",
    "graph.pickRate": "Pick rate",
    "graph.winRate": "Win rate",
    "graph.wrShort": "WR",
    "graph.games": "{count} games",
    "graph.clickToFocus": "Click to focus · Shift+click to multi-select · F: only focused",
    "graph.clickToGroup": "Click to assign to Group {group}",
    "graph.groupSummary": "Group A: {a} · Group B: {b} · synergy within groups, matchups between groups",
    "graph.jointWith": "with",
    "graph.jointVs": "vs",
    "graph.playsWell": "Plays well with",
    "graph.playsBadly": "Plays badly with",
    "graph.matchup": "Matchup",
    "graph.overperforms": "{favored} overperforms vs {other}",
    "graph.observedExpected": "{observed}% observed · {expected}% expected",
    "graph.lift": "Lift",
    "graph.pp": "pp",
    "graph.significant": "significant",
    "graph.notSignificant": "not significant",
    "graph.fdr": "(FDR 5%)",
    "graph.window": "window",
    "graph.summaryEdges": "{nodes} heroes · {edges} edges shown",
    "graph.focusedOn": "Focused on {name} · strongest good and bad edges shown",
    "graph.unfocused": "Top best and worst edge per hero · click a node to focus",
    "meta.patch": "Patch",
    "meta.computed": "Computed",
    "meta.sample": "Sample",
    "meta.matches": "matches",
    "meta.radiantEdge": "Radiant edge",
    "meta.ratingsMethod": "Ratings from Bradley–Terry over cross-team hero pairs",
    "meta.notConverged": "last fit did not fully converge",
    "meta.heroesNotLoaded": "Hero names/icons are not loaded yet; check Steam GetHeroes access.",
    "leaderboard.noRatings": "No ratings for this period yet. The collector needs some public ranked matches first.",
    "detail.winRate": "{rate}% win rate",
    "detail.wins": "{count} wins",
    "detail.window": "window",
    "detail.ratingHistory": "Rating history",
    "detail.notEnoughHistory": "Not enough rating history yet.",
    "detail.chartAria": "Rating history",
    "detail.chartNote": "Last {count} snapshots · {min}–{max} rating",
    "detail.gamesShort": "{count}g",
    "detail.beats": "Beats",
    "detail.losesTo": "Loses to",
    "detail.notEnoughGames": "Not enough games yet.",
    "attr.str": "str",
    "attr.agi": "agi",
    "attr.int": "int",
    "attr.all": "all",
    "attack_type.melee": "Melee",
    "attack_type.ranged": "Ranged",
    "role.carry": "Carry",
    "role.escape": "Escape",
    "role.nuker": "Nuker",
    "role.initiator": "Initiator",
    "role.durable": "Durable",
    "role.disabler": "Disabler",
    "role.support": "Support",
    "role.jungler": "Jungler",
    "role.pusher": "Pusher",
  },
  "zh-CN": {
    "app.title": "真视 — Dota 2 英雄强度",
    "app.brandPrimary": "真",
    "app.brandAccent": "视",
    "app.loadingRatings": "正在加载评分…",
    "app.viewsAria": "视图",
    "app.navStrength": "英雄强度",
    "app.navGraph": "英雄关系",
    "app.navStats": "对局统计",
    "app.periodLabel": "周期",
    "app.periodDay": "日",
    "app.periodWeek": "周",
    "app.periodMonth": "月",
    "app.searchPlaceholder": "搜索英雄…",
    "app.language": "语言",
    "app.headingStrength": "英雄强度",
    "app.headingStats": "综合对局统计",
    "app.graphEdges": "连线",
    "app.graphBoth": "全部",
    "app.graphWith": "协同",
    "app.graphAgainst": "对位",
    "app.graphRefresh": "刷新",
    "app.graphReset": "清除聚焦",
    "app.graphGroups": "分组模式",
    "app.graphGroupA": "A 组",
    "app.graphGroupB": "B 组",
    "app.graphGroupClear": "清除分组",
    "app.graphLegendRing": "圆环：评分",
    "app.graphLegendArc": "头像大小：选取率",
    "app.graphLegendGood": "配合良好",
    "app.graphLegendBad": "配合不佳",
    "app.graphLegendNeutral": "中性",
    "app.graphLegendGoodMatchup": "优势对位",
    "app.graphLegendBadMatchup": "劣势对位",
    "app.graphLegendWidth": "越粗：关系越强",
    "app.loadingGraph": "正在加载关系图…",
    "app.colRank": "#",
    "app.colHero": "英雄",
    "app.colRating": "评分",
    "app.colSe": "±",
    "app.colDelta": "Δ",
    "app.colGames": "场次",
    "app.colWinRate": "胜率",
    "app.statsTotalGamesTitle": "总对局数",
    "app.statsAllMatches": "所有比赛",
    "app.statsAvgDurationTitle": "平均对局时长",
    "app.statsRankedAllPick": "天梯全英雄选择",
    "app.statsModeRatioTitle": "游戏模式占比",
    "app.statsSharePerDay": "每日占比 · 所有比赛",
    "app.statsHeroRatesTitle": "英雄比率",
    "app.statsHeroLabel": "英雄",
    "app.modalClose": "关闭",
    "period.day": "日",
    "period.week": "周",
    "period.month": "月",
    "lobby.0": "普通",
    "lobby.1": "练习",
    "lobby.2": "锦标赛",
    "lobby.3": "教程",
    "lobby.4": "合作对抗机器人",
    "lobby.5": "战队赛",
    "lobby.6": "单排",
    "lobby.7": "天梯",
    "lobby.8": "1v1 中路",
    "lobby.9": "勇士联赛",
    "mode.0": "未知",
    "mode.1": "全英雄选择",
    "mode.2": "队长模式",
    "mode.3": "队长征召",
    "mode.4": "随机征召",
    "mode.5": "单一征召",
    "mode.6": "全随机",
    "mode.7": "新手教程",
    "mode.8": "夜魇暗潮",
    "mode.9": "反队长模式",
    "mode.11": "新手教程",
    "mode.12": "仅中路",
    "mode.13": "最少挑选",
    "mode.14": "限定英雄",
    "mode.15": "勇士令状",
    "mode.16": "队长模式",
    "mode.17": "均衡征召",
    "mode.18": "技能征召",
    "mode.20": "全随机死亡竞赛",
    "mode.21": "1v1 中路",
    "mode.22": "全英雄选择",
    "mode.23": "加速模式",
    "mode.24": "变异模式",
    "mode.25": "教练",
    "common.lobbyFallback": "大厅 {id}",
    "common.modeFallback": "模式 {id}",
    "chart.noData": "此周期暂无数据。",
    "chart.timelineChart": "时间线图表",
    "chart.dailyPoints": "{count} 个每日数据点",
    "chart.hourlyPoints": "{count} 个每小时数据点",
    "duration.format": "{minutes}分{seconds}秒",
    "stats.window": "时间范围",
    "stats.dailyBuckets": "每日分桶",
    "stats.hourlyBuckets": "每小时分桶",
    "stats.totalGames": "总对局",
    "stats.rankedAllPick": "天梯全英雄选择",
    "stats.averageDuration": "平均时长",
    "stats.totalGamesChart": "总对局数",
    "stats.avgDurationChart": "平均对局时长",
    "stats.modeRatioChart": "游戏模式占比",
    "stats.gameCount": "{games} 场",
    "stats.heroOption": "{name} · 选取率 {pick}% · 胜率 {win}%",
    "stats.noHeroPicks": "此周期暂无英雄选取数据。",
    "stats.heroPickWinChart": "英雄选取率与胜率",
    "stats.pickRate": "选取率",
    "stats.ofAllHeroPicks": "占全部英雄选取",
    "stats.winRate": "胜率",
    "graph.noRatingsPeriod": "此周期暂无评分。采集器需要先收集一些公开天梯比赛。",
    "graph.noRelationshipData": "此周期暂无关系数据。",
    "graph.nodeAria": "{name}：评分 {rating}",
    "graph.graphAria": "英雄关系图",
    "graph.rating": "评分",
    "graph.pickRate": "选取率",
    "graph.winRate": "胜率",
    "graph.wrShort": "胜率",
    "graph.games": "{count} 场",
    "graph.clickToFocus": "点击聚焦 · Shift+点击多选 · F：仅聚焦",
    "graph.clickToGroup": "点击加入 {group} 组",
    "graph.groupSummary": "A 组：{a} · B 组：{b} · 组内显示协同，组间显示对位",
    "graph.jointWith": "与",
    "graph.jointVs": "对阵",
    "graph.playsWell": "配合良好",
    "graph.playsBadly": "配合不佳",
    "graph.matchup": "对位",
    "graph.overperforms": "{favored} 对 {other} 表现超预期",
    "graph.observedExpected": "实际 {observed}% · 预期 {expected}%",
    "graph.lift": "差值",
    "graph.pp": "百分点",
    "graph.significant": "显著",
    "graph.notSignificant": "不显著",
    "graph.fdr": "FDR 5%",
    "graph.window": "窗口",
    "graph.summaryEdges": "{nodes} 名英雄 · 显示 {edges} 条连线",
    "graph.focusedOn": "聚焦 {name} · 显示最强的好/差关系",
    "graph.unfocused": "每位英雄最强与最弱关系 · 点击节点聚焦",
    "meta.patch": "版本",
    "meta.computed": "计算时间",
    "meta.sample": "样本",
    "meta.matches": "场比赛",
    "meta.radiantEdge": "天辉优势",
    "meta.ratingsMethod": "基于跨队英雄配对的 Bradley–Terry 评分",
    "meta.notConverged": "上次拟合未完全收敛",
    "meta.heroesNotLoaded": "英雄名称/图标尚未加载；请检查 Steam GetHeroes 访问。",
    "leaderboard.noRatings": "此周期暂无评分。采集器需要先收集一些公开天梯比赛。",
    "detail.winRate": "胜率 {rate}%",
    "detail.wins": "{count} 胜",
    "detail.window": "统计窗口",
    "detail.ratingHistory": "评分历史",
    "detail.notEnoughHistory": "评分历史数据不足。",
    "detail.chartAria": "评分历史",
    "detail.chartNote": "最近 {count} 次快照 · 评分 {min}–{max}",
    "detail.gamesShort": "{count}场",
    "detail.beats": "克制",
    "detail.losesTo": "被克制",
    "detail.notEnoughGames": "对局数据不足。",
    "attr.str": "力量",
    "attr.agi": "敏捷",
    "attr.int": "智力",
    "attr.all": "全才",
    "attack_type.melee": "近战",
    "attack_type.ranged": "远程",
    "role.carry": "核心",
    "role.escape": "逃生",
    "role.nuker": "爆发",
    "role.initiator": "先手",
    "role.durable": "耐久",
    "role.disabler": "控制",
    "role.support": "辅助",
    "role.jungler": "打野",
    "role.pusher": "推进",
  },
};

const HERO_NAMES_ZH = {
  1: "敌法师", 2: "斧王", 3: "祸乱之源", 4: "嗜血狂魔",
  5: "水晶室女", 6: "卓尔游侠", 7: "撼地者", 8: "主宰",
  9: "米拉娜", 10: "变体精灵", 11: "影魔", 12: "幻影长矛手",
  13: "帕克", 14: "帕吉", 15: "剃刀", 16: "沙王",
  17: "风暴之灵", 18: "斯温", 19: "小小", 20: "复仇之魂",
  21: "风行者", 22: "宙斯", 23: "昆卡", 25: "莉娜",
  26: "莱恩", 27: "暗影萨满", 28: "斯拉达", 29: "潮汐猎人",
  30: "巫医", 31: "巫妖", 32: "力丸", 33: "谜团",
  34: "修补匠", 35: "狙击手", 36: "瘟疫法师", 37: "术士",
  38: "兽王", 39: "痛苦女王", 40: "剧毒术士", 41: "虚空假面",
  42: "冥魂大帝", 43: "死亡先知", 44: "幻影刺客", 45: "帕格纳",
  46: "圣堂刺客", 47: "冥界亚龙", 48: "露娜", 49: "龙骑士",
  50: "戴泽", 51: "发条技师", 52: "拉席克", 53: "先知",
  54: "噬魂鬼", 55: "黑暗贤者", 56: "克林克兹", 57: "全能骑士",
  58: "魅惑魔女", 59: "哈斯卡", 60: "暗夜魔王", 61: "育母蜘蛛",
  62: "赏金猎人", 63: "编织者", 64: "杰奇洛", 65: "蝙蝠骑士",
  66: "陈", 67: "幽鬼", 68: "远古冰魄", 69: "末日使者",
  70: "熊战士", 71: "裂魂人", 72: "矮人直升机", 73: "炼金术士",
  74: "祈求者", 75: "沉默术士", 76: "殁境神蚀者", 77: "狼人",
  78: "酒仙", 79: "暗影恶魔", 80: "德鲁伊", 81: "混沌骑士",
  82: "米波", 83: "树精卫士", 84: "食人魔魔法师", 85: "不朽尸王",
  86: "拉比克", 87: "干扰者", 88: "司夜刺客", 89: "娜迦海妖",
  90: "光之守卫", 91: "艾欧", 92: "维萨吉", 93: "斯拉克",
  94: "美杜莎", 95: "巨魔战将", 96: "半人马战行者", 97: "马格纳斯",
  98: "伐木机", 99: "钢背兽", 100: "巨牙海民", 101: "天怒法师",
  102: "亚巴顿", 103: "上古巨神", 104: "军团指挥官", 105: "工程师",
  106: "灰烬之灵", 107: "大地之灵", 108: "孽主", 109: "恐怖利刃",
  110: "凤凰", 111: "神谕者", 112: "寒冬飞龙", 113: "天穹守望者",
  114: "齐天大圣", 119: "邪影芳灵", 120: "石鳞剑士", 121: "天涯墨客",
  123: "森海飞霞", 126: "虚无之灵", 128: "电炎绝手", 129: "玛尔斯",
  131: "百戏大王", 135: "破晓辰星", 136: "玛西", 137: "兽",
  138: "琼英碧灵", 145: "凯", 150: "贝格至友", 155: "朗戈",
};

function detectLanguage() {
  try {
    const stored = localStorage.getItem("truesight.language");
    if (stored && TRANSLATIONS[stored]) return stored;
  } catch { /* ignore storage errors */ }
  const browser = (navigator.language || "en").toLowerCase();
  return browser.startsWith("zh") ? "zh-CN" : "en";
}

const state = {
  language: detectLanguage(),
  view: "strength",
  period: "day",
  heroes: [],
  metaData: null,
  statsData: null,
  heroStats: null,
  detail: null,
  statsHeroId: null,
  search: "",
  loading: false,
  lastFocused: null,
  graph: null,
  graphKind: "both",
  graphFocus: null,
  graphOnlyFocused: false,
  graphGroupMode: false,
  graphGroupActive: "a",
  graphGroups: { a: new Set(), b: new Set() },
  graphPositions: new Map(),
  graphRequest: 0,
  graphFetchedAt: 0,
  graphPeriod: null,
};

function formatMessage(value, vars = {}) {
  return String(value).replace(/\{(\w+)\}/g, (match, key) => (
    Object.prototype.hasOwnProperty.call(vars, key) ? String(vars[key]) : match
  ));
}

function tOr(key, fallback, vars = {}) {
  const table = TRANSLATIONS[state.language] || TRANSLATIONS.en;
  const value = table[key] ?? TRANSLATIONS.en[key];
  return formatMessage(value ?? fallback, vars);
}

function t(key, vars = {}) {
  return tOr(key, key, vars);
}

function locale() {
  return state.language === "zh-CN" ? "zh-CN" : "en-US";
}

const $ = (id) => document.getElementById(id);

const el = {
  meta: $("meta"),
  error: $("error"),
  summary: $("summary"),
  strengthView: $("view-strength"),
  graphView: $("view-graph"),
  statsView: $("view-stats"),
  graphSummary: $("graph-summary"),
  graphCanvas: $("graph-canvas"),
  graphTooltip: $("graph-tooltip"),
  graphRefresh: $("graph-refresh"),
  graphReset: $("graph-reset"),
  graphGroupToggle: $("graph-group-toggle"),
  graphGroupPicker: $("graph-group-picker"),
  graphGroupA: $("graph-group-a"),
  graphGroupB: $("graph-group-b"),
  graphGroupACount: $("graph-group-a-count"),
  graphGroupBCount: $("graph-group-b-count"),
  graphGroupClear: $("graph-group-clear"),
  statsSummary: $("stats-summary"),
  chartTotalGames: $("chart-total-games"),
  durationCard: $("stats-duration-card"),
  modesCard: $("stats-modes-card"),
  heroesCard: $("stats-heroes-card"),
  chartAvgDuration: $("chart-avg-duration"),
  chartGameModes: $("chart-game-modes"),
  gameModeLegend: $("game-mode-legend"),
  gameModeBreakdown: $("game-mode-breakdown"),
  statHero: $("stat-hero"),
  chartHeroRates: $("chart-hero-rates"),
  heroRateLegend: $("hero-rate-legend"),
  heroRows: $("hero-rows"),
  search: $("search"),
  languageToggle: $("language-toggle"),
  modal: $("modal"),
  modalBody: $("modal-body"),
};

const CDN = "https://cdn.cloudflare.steamstatic.com/apps/dota2/images/dota_react/heroes";

function usesLocalAssets() {
  return window.location.protocol !== "file:";
}

function avatarIconUrl(icon, fallback = "") {
  if (icon) {
    const encoded = encodeURIComponent(icon);
    return usesLocalAssets()
      ? `/hero-icons/${encoded}.png`
      : `${CDN}/icons/${encoded}.png`;
  }
  return fallback || (icon ? `${CDN}/${encodeURIComponent(icon)}.png` : "");
}

function heroPortraitUrl(icon, fallback = "") {
  if (icon) {
    const encoded = encodeURIComponent(icon);
    return usesLocalAssets()
      ? `/hero-portraits/${encoded}.png`
      : (fallback || `${CDN}/${encoded}.png`);
  }
  return fallback || "";
}

function applyStaticTranslations() {
  document.title = t("app.title");
  document.documentElement.lang = state.language;
  document.querySelectorAll("[data-i18n]").forEach((node) => {
    node.textContent = t(node.dataset.i18n);
  });
  document.querySelectorAll("[data-i18n-placeholder]").forEach((node) => {
    node.setAttribute("placeholder", t(node.dataset.i18nPlaceholder));
  });
  document.querySelectorAll("[data-i18n-aria-label]").forEach((node) => {
    node.setAttribute("aria-label", t(node.dataset.i18nAriaLabel));
  });
}

function showDetail(detail) {
  state.lastFocused = document.activeElement;
  state.detail = detail;
  el.modalBody.innerHTML = detailHtml(detail);
  el.modal.hidden = false;
  document.body.style.overflow = "hidden";
  el.modal.querySelector(".close")?.focus();
}

function esc(value) {
  return String(value ?? "").replace(/[&<>"']/g, (c) => ({
    "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;",
  })[c]);
}

function num(value, digits = 0) {
  return Number(value ?? 0).toLocaleString(locale(), {
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  });
}

function heroIcon(icon, cls = "", iconUrl = "", useAvatar = true) {
  const url = icon
    ? (useAvatar ? avatarIconUrl(icon, iconUrl) : heroPortraitUrl(icon, iconUrl))
    : (iconUrl || "");
  if (!url) return `<span class="hero-icon ${cls}"></span>`;
  return `<img class="hero-icon ${cls}" loading="lazy" alt="" src="${esc(url)}">`;
}

function deltaHtml(delta) {
  const value = Number(delta || 0);
  if (Math.abs(value) < 0.05) return `<span class="delta-flat">0</span>`;
  const cls = value > 0 ? "delta-up" : "delta-down";
  return `<span class="${cls}">${value > 0 ? "+" : ""}${value.toFixed(0)}</span>`;
}

function formatTime(unix) {
  if (!unix) return "—";
  return new Date(unix * 1000).toLocaleString(locale(), {
    year: "numeric", month: "short", day: "numeric", hour: "2-digit", minute: "2-digit",
  });
}

function formatHour(unix) {
  if (!unix) return "";
  return new Date(unix * 1000).toLocaleString(locale(), {
    month: "short", day: "numeric", hour: "2-digit", minute: "2-digit",
  });
}

function formatBucket(unix, interval) {
  if (!unix) return "";
  const options = interval === "day"
    ? { month: "short", day: "numeric" }
    : { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" };
  return new Date(unix * 1000).toLocaleString(locale(), options);
}

function formatDuration(seconds) {
  const value = Number(seconds || 0);
  const minutes = Math.floor(value / 60);
  const rest = Math.round(value % 60);
  return t("duration.format", { minutes, seconds: String(rest).padStart(2, "0") });
}

function modeLabel(lobbyType, gameMode) {
  const lobbyKey = `lobby.${lobbyType}`;
  const modeKey = `mode.${gameMode}`;
  const lobby = tOr(lobbyKey, t("common.lobbyFallback", { id: lobbyType }));
  const mode = tOr(modeKey, t("common.modeFallback", { id: gameMode }));
  return `${lobby} · ${mode}`;
}

function attrLabel(value) {
  if (!value) return "";
  return tOr(`attr.${String(value).toLowerCase()}`, value);
}

function attackTypeLabel(value) {
  if (!value) return "";
  return tOr(`attack_type.${String(value).toLowerCase()}`, value);
}

function roleLabel(value) {
  return tOr(`role.${String(value).toLowerCase()}`, value);
}

function roleLabels(roles) {
  return (roles || []).map(roleLabel);
}

function heroDisplayName(hero) {
  if (!hero) return "";
  if (state.language === "zh-CN" && hero.hero_id != null) {
    const translated = HERO_NAMES_ZH[hero.hero_id];
    if (translated) return translated;
  }
  return hero.localized_name || `#${hero.hero_id ?? ""}`;
}

const SERIES_COLORS = ["#d4b06a", "#62c787", "#56a8e8", "#e06a63", "#a98cf2", "#e8c984"];

function showError(error) {
  el.error.textContent = error?.message || String(error);
  el.error.hidden = false;
  clearTimeout(showError.timer);
  showError.timer = setTimeout(() => { el.error.hidden = true; }, 8000);
}

async function api(path) {
  const response = await fetch(path, { cache: "no-store" });
  if (!response.ok) {
    let message = `${response.status} ${response.statusText}`;
    try {
      const body = await response.json();
      if (body?.error) message = body.error;
    } catch { /* ignore */ }
    throw new Error(message);
  }
  return response.json();
}

async function loadHeroes() {
  if (state.loading) return;
  state.loading = true;
  try {
    const data = await api(`/api/heroes?period=${state.period}`);
    state.heroes = data.heroes || [];
    state.metaData = data;
    if (state.heroes.length && state.heroes.every((hero) => !hero.name)) {
      showError(new Error(t("meta.heroesNotLoaded")));
    }
    renderMeta(data);
    renderLeaderboard();
  } finally {
    state.loading = false;
  }
}

function seriesScale(values, avg) {
  const finite = values.filter((value) => Number.isFinite(value));
  if (!finite.length) return { min: 0, max: 1 };
  const max = Math.max(...finite);
  const upper = Math.max(max, avg * 2);
  return { min: 0, max: upper > 0 ? upper : 1 };
}

function lineChart(hours, series, options = {}) {
  const width = 760;
  const perSeries = Boolean(options.perSeriesScale && series.length === 2);
  const height = 220;
  const pad = { left: 54, right: perSeries ? 54 : 16, top: 14, bottom: 28 };
  const plotW = width - pad.left - pad.right;
  const plotH = height - pad.top - pad.bottom;
  const values = series.flatMap((s) => s.values.filter((v) => Number.isFinite(v)));
  if (!hours.length || !values.length) {
    return `<p class="muted chart-empty">${esc(t("chart.noData"))}</p>`;
  }
  let min = Math.min(...values);
  let max = Math.max(...values);
  if (options.zeroBaseline) min = Math.min(0, min);
  if (max - min < 1e-9) { max += 1; min -= 1; }
  const scales = perSeries ? series.map((s) => seriesScale(s.values, s.avg)) : null;
  const fallbackScale = { min, max };
  const x = (index) => pad.left + (hours.length === 1 ? plotW / 2 : (index / (hours.length - 1)) * plotW);
  const y = (value, scale) => pad.top + (1 - (value - scale.min) / (scale.max - scale.min)) * plotH;
  const fmt = options.format || ((v) => num(v, 1));
  const grid = [0, 0.5, 1].map((f) => {
    const yy = pad.top + plotH * f;
    const leftScale = scales ? scales[0] : fallbackScale;
    const leftValue = leftScale.min + (leftScale.max - leftScale.min) * (1 - f);
    const leftLabel = `<text x="${pad.left - 8}" y="${yy + 4}" text-anchor="end" class="chart-label"${perSeries ? ` style="fill:${series[0].color}"` : ""}>${esc(fmt(leftValue))}</text>`;
    const rightLabel = perSeries ? (() => {
      const rightScale = scales[1];
      const rightValue = rightScale.min + (rightScale.max - rightScale.min) * (1 - f);
      return `<text x="${width - pad.right + 8}" y="${yy + 4}" text-anchor="start" class="chart-label" style="fill:${series[1].color}">${esc(fmt(rightValue))}</text>`;
    })() : "";
    return `<line x1="${pad.left}" y1="${yy}" x2="${width - pad.right}" y2="${yy}" class="chart-grid"/>
      ${leftLabel}${rightLabel}`;
  }).join("");
  const paths = series.map((s, seriesIndex) => {
    const scale = scales ? scales[seriesIndex] : fallbackScale;
    const segments = [];
    let current = [];
    s.values.forEach((value, index) => {
      if (Number.isFinite(value)) {
        current.push(`${x(index).toFixed(1)},${y(value, scale).toFixed(1)}`);
      } else if (current.length) {
        segments.push(current);
        current = [];
      }
    });
    if (current.length) segments.push(current);
    return segments.map((points) => points.length > 1
      ? `<polyline points="${points.join(" ")}" fill="none" stroke="${s.color}" stroke-width="2" stroke-linejoin="round" stroke-linecap="round"/>`
      : `<circle cx="${points[0].split(",")[0]}" cy="${points[0].split(",")[1]}" r="2.5" fill="${s.color}"/>`
    ).join("");
  }).join("");
  const first = formatBucket(hours[0], options.interval);
  const last = formatBucket(hours[hours.length - 1], options.interval);
  const pointsKey = options.interval === "day" ? "chart.dailyPoints" : "chart.hourlyPoints";
  return `<svg class="chart" viewBox="0 0 ${width} ${height}" role="img" aria-label="${esc(options.label || t("chart.timelineChart"))}">
      ${grid}
      ${paths}
      <text x="${pad.left}" y="${height - 6}" class="chart-label">${esc(first)}</text>
      <text x="${width - pad.right}" y="${height - 6}" text-anchor="end" class="chart-label">${esc(last)}</text>
    </svg>
    <div class="chart-note">${esc(t(pointsKey, { count: hours.length }))}${options.note ? ` · ${esc(options.note)}` : ""}</div>`;
}

function renderStats(data) {
  const windowEnd = data.window_end || 0;
  const windowRange = data.window_start && windowEnd
    ? `<span>${esc(t("stats.window"))} <b>${formatTime(data.window_start)}</b> → <b>${formatTime(windowEnd)}</b></span>`
    : "";
  const avg = data.average_duration_secs == null ? "—" : formatDuration(data.average_duration_secs);
  const interval = data.interval || "hour";
  const isMonth = data.period === "month";
  el.statsSummary.innerHTML = [
    windowRange,
    `<span><b>${esc(t(interval === "day" ? "stats.dailyBuckets" : "stats.hourlyBuckets"))}</b></span>`,
    `<span>${esc(t("stats.totalGames"))} <b>${num(data.total_games)}</b></span>`,
    isMonth ? `<span>${esc(t("stats.rankedAllPick"))} <b>${num(data.ranked_ap_matches)}</b></span>` : "",
    isMonth ? `<span>${esc(t("stats.averageDuration"))} <b>${avg}</b></span>` : "",
  ].filter(Boolean).join("");

  const hours = (data.buckets || []).map((point) => point.start);
  const points = data.buckets || [];
  el.chartTotalGames.innerHTML = lineChart(hours, [{
    values: points.map((point) => point.total_games),
    color: SERIES_COLORS[0],
  }], { zeroBaseline: true, format: (v) => num(v), interval, label: t("stats.totalGamesChart") });

  el.durationCard.hidden = !isMonth;
  el.modesCard.hidden = !isMonth;
  el.heroesCard.hidden = !isMonth;
  if (!isMonth) return;

  el.chartAvgDuration.innerHTML = lineChart(hours, [{
    values: points.map((point) => point.average_duration_secs == null ? null : point.average_duration_secs / 60),
    color: SERIES_COLORS[1],
  }], { zeroBaseline: true, format: (v) => `${num(v, 1)}m`, interval, label: t("stats.avgDurationChart") });

  const modeSeries = (data.mode_series || []).map((mode, index) => ({
    label: modeLabel(mode.lobby_type, mode.game_mode),
    share: mode.share,
    values: mode.values.map((value) => value * 100),
    color: SERIES_COLORS[index % SERIES_COLORS.length],
  }));
  el.chartGameModes.innerHTML = lineChart(hours, modeSeries, {
    zeroBaseline: true,
    format: (v) => `${v.toFixed(1)}%`,
    interval,
    label: t("stats.modeRatioChart"),
  });
  el.gameModeLegend.innerHTML = modeSeries.map((series) => `
    <span class="legend-item"><i style="background:${series.color}"></i>
      ${esc(series.label)} <b>${(series.share * 100).toFixed(1)}%</b>
    </span>`).join("");
  el.gameModeBreakdown.innerHTML = (data.game_modes || []).map((mode) => `
    <div class="mode-row">
      <span class="mode-name">${esc(modeLabel(mode.lobby_type, mode.game_mode))}</span>
      <span class="mode-games">${esc(t("stats.gameCount", { games: num(mode.games) }))}</span>
      <b class="mode-share">${(mode.share * 100).toFixed(1)}%</b>
    </div>`).join("");

  const heroes = data.heroes || [];
  const selected = heroes.some((hero) => hero.hero_id === state.statsHeroId)
    ? state.statsHeroId
    : (heroes[0]?.hero_id ?? null);
  el.statHero.innerHTML = heroes.map((hero) => `
    <option value="${hero.hero_id}">${esc(t("stats.heroOption", {
      name: heroDisplayName(hero),
      pick: (hero.pick_rate * 100).toFixed(1),
      win: (hero.win_rate * 100).toFixed(1),
    }))}</option>`).join("");
  if (selected == null) {
    el.chartHeroRates.innerHTML = `<p class="muted chart-empty">${esc(t("stats.noHeroPicks"))}</p>`;
    el.heroRateLegend.innerHTML = "";
    return;
  }
  state.statsHeroId = selected;
  el.statHero.value = String(selected);
  if (state.heroStats && state.heroStats.period === state.period && state.heroStats.heroId === selected) {
    renderHeroStats(state.heroStats.data);
  } else {
    loadHeroStats(selected).catch(showError);
  }
}

async function loadStats() {
  const data = await api(`/api/stats?period=${state.period}`);
  state.statsData = data;
  renderStats(data);
}

async function loadHeroStats(heroId) {
  const period = state.period;
  const data = await api(`/api/stats/heroes/${heroId}?period=${period}`);
  if (state.period !== period || state.statsHeroId !== heroId) return;
  state.heroStats = { period, heroId, data };
  renderHeroStats(data);
}

function renderHeroStats(data) {
  const interval = data.interval || "hour";
  const hours = (data.buckets || []).map((point) => point.start);
  const points = data.buckets || [];
  const pickColor = SERIES_COLORS[0];
  const winColor = SERIES_COLORS[1];
  el.chartHeroRates.innerHTML = lineChart(hours, [
    {
      values: points.map((point) => point.pick_rate * 100),
      avg: 100 / 128,
      color: pickColor,
    },
    {
      values: points.map((point) => point.win_rate == null ? null : point.win_rate * 100),
      avg: 50,
      color: winColor,
    },
  ], {
    perSeriesScale: true,
    format: (v) => `${v.toFixed(1)}%`,
    interval,
    label: t("stats.heroPickWinChart"),
  });
  el.heroRateLegend.innerHTML = `
    <span class="legend-item"><i style="background:${pickColor}"></i>${esc(t("stats.pickRate"))} <b>${esc(t("stats.ofAllHeroPicks"))}</b></span>
    <span class="legend-item"><i style="background:${winColor}"></i>${esc(t("stats.winRate"))}</span>`;
}

let GRAPH_WIDTH = 1120;
const GRAPH_HEIGHT = 600;
const GRAPH_NODE_RADIUS = 19;
const GRAPH_NODE_MIN_RADIUS = 17;
const GRAPH_NODE_MAX_RADIUS = 28;
const GRAPH_ARROW_LENGTH = 14;
const GRAPH_MIN_NODE_DISTANCE = 64;
const GRAPH_MAX_NODE_DISTANCE = 88;
const GRAPH_NODE_PACKING_FACTOR = 0.866;
const GRAPH_CANVAS_MARGIN = 30;
const GRAPH_PAD_X = 55;
const GRAPH_PAD_TOP = 34;
const GRAPH_PAD_BOTTOM = 64;
const GRAPH_COLORS = {
  synergyPositive: "#62c787",
  synergyNegative: "#e06a63",
  matchupNeutral: "#aab3bd",
  matchupAdvantage: "#56a8e8",
  matchupDisadvantage: "#a98cf2",
};

function clamp(value, min, max) {
  return Math.max(min, Math.min(max, value));
}

function mixRgb(from, to, t) {
  const r = Math.round(from[0] + (to[0] - from[0]) * t);
  const g = Math.round(from[1] + (to[1] - from[1]) * t);
  const b = Math.round(from[2] + (to[2] - from[2]) * t);
  return `rgb(${r}, ${g}, ${b})`;
}

function ratingColor(rating, minRating, maxRating) {
  const low = [224, 106, 99];
  const mid = [212, 176, 106];
  const high = [98, 199, 135];
  if (rating >= 1500) {
    const span = Math.max(30, maxRating - 1500);
    return mixRgb(mid, high, clamp((rating - 1500) / span, 0, 1));
  }
  const span = Math.max(30, 1500 - minRating);
  return mixRgb(low, mid, clamp((1500 - rating) / span, 0, 1));
}

function graphNodeRadius(pickRate, maxPickRate) {
  const share = maxPickRate > 0 ? clamp(Number(pickRate || 0) / maxPickRate, 0, 1) : 0;
  return GRAPH_NODE_MIN_RADIUS
    + (GRAPH_NODE_MAX_RADIUS - GRAPH_NODE_MIN_RADIUS) * Math.sqrt(share);
}

function relativeEdgeLift(edge, heroId) {
  return edge.kind === "against" && edge.b === heroId ? -edge.lift : edge.lift;
}

function edgeStrength(edge) {
  return Math.abs(edge.lift) * (Number.isFinite(edge.confidence) ? edge.confidence : 0.5);
}

function preferredFocusForEdge(edge, focusIds) {
  if (!focusIds || !focusIds.size) return null;
  if (focusIds.has(edge.a)) return edge.a;
  if (focusIds.has(edge.b)) return edge.b;
  return null;
}

function selectGraphEdges(edges, focusIds, kind) {
  const filtered = edges.filter((edge) => edge.significant && (kind === "both" || edge.kind === kind));
  const focusSet = focusIds == null
    ? null
    : focusIds instanceof Set
      ? focusIds
      : new Set(Array.isArray(focusIds) ? focusIds : [focusIds]);
  if (focusSet && focusSet.size) {
    const groups = new Map();
    for (const focusId of focusSet) {
      for (const edge of filtered) {
        if (edge.a !== focusId && edge.b !== focusId) continue;
        const lift = relativeEdgeLift(edge, focusId);
        const key = `${focusId}:${edge.kind}:${lift >= 0 ? "pos" : "neg"}`;
        if (!groups.has(key)) groups.set(key, []);
        groups.get(key).push(edge);
      }
    }
    const chosen = new Map();
    for (const group of groups.values()) {
      group.sort((a, b) => edgeStrength(b) - edgeStrength(a));
      for (const edge of group.slice(0, 6)) {
        chosen.set(`${edge.kind}:${edge.a}:${edge.b}`, edge);
      }
    }
    for (const edge of filtered) {
      if (focusSet.has(edge.a) && focusSet.has(edge.b)) {
        chosen.set(`${edge.kind}:${edge.a}:${edge.b}`, edge);
      }
    }
    return [...chosen.values()].sort((a, b) => edgeStrength(b) - edgeStrength(a));
  }
  const buckets = new Map();
  for (const edge of filtered) {
    for (const endpoint of [edge.a, edge.b]) {
      const lift = relativeEdgeLift(edge, endpoint);
      const key = `${endpoint}:${edge.kind}:${lift >= 0 ? "pos" : "neg"}`;
      if (!buckets.has(key)) buckets.set(key, []);
      buckets.get(key).push(edge);
    }
  }
  const chosen = new Map();
  for (const bucket of buckets.values()) {
    bucket.sort((a, b) => edgeStrength(b) - edgeStrength(a));
    const edge = bucket[0];
    if (edge) chosen.set(`${edge.kind}:${edge.a}:${edge.b}`, edge);
  }
  return [...chosen.values()]
    .sort((a, b) => edgeStrength(b) - edgeStrength(a))
    .slice(0, 240);
}

function ensureGraphPositions(nodes) {
  const ids = new Set(nodes.map((node) => node.hero_id));
  for (const id of [...state.graphPositions.keys()]) {
    if (!ids.has(id)) state.graphPositions.delete(id);
  }
  const sorted = nodes.slice().sort((a, b) => a.hero_id - b.hero_id);
  sorted.forEach((node, index) => {
    if (state.graphPositions.has(node.hero_id)) return;
    const angle = index * 2.399963229728653 + 0.7;
    const radius = 40 + Math.sqrt(index + 1) * 35;
    state.graphPositions.set(node.hero_id, {
      x: clamp(GRAPH_WIDTH / 2 + Math.cos(angle) * radius * 1.12, GRAPH_CANVAS_MARGIN, GRAPH_WIDTH - GRAPH_CANVAS_MARGIN),
      y: clamp(GRAPH_HEIGHT / 2 + Math.sin(angle) * radius * 0.78, GRAPH_CANVAS_MARGIN, GRAPH_HEIGHT - GRAPH_CANVAS_MARGIN),
    });
  });
}

function graphMinNodeDistance(count) {
  const usableWidth = Math.max(1, GRAPH_WIDTH - GRAPH_PAD_X * 2);
  const usableHeight = Math.max(1, GRAPH_HEIGHT - GRAPH_PAD_TOP - GRAPH_PAD_BOTTOM);
  const packed = Math.sqrt((usableWidth * usableHeight) / (Math.max(count, 1) * GRAPH_NODE_PACKING_FACTOR));
  return clamp(packed, GRAPH_MIN_NODE_DISTANCE, GRAPH_MAX_NODE_DISTANCE);
}

function separateGraphNodes(positions, minDistance, bounds = null) {
  const minX = bounds?.minX ?? GRAPH_CANVAS_MARGIN;
  const minY = bounds?.minY ?? GRAPH_CANVAS_MARGIN;
  const maxX = bounds?.maxX ?? GRAPH_WIDTH - GRAPH_CANVAS_MARGIN;
  const maxY = bounds?.maxY ?? GRAPH_HEIGHT - GRAPH_CANVAS_MARGIN;
  for (let pass = 0; pass < 400; pass += 1) {
    let moved = false;
    for (let i = 0; i < positions.length; i += 1) {
      for (let j = i + 1; j < positions.length; j += 1) {
        let dx = positions[i].x - positions[j].x;
        let dy = positions[i].y - positions[j].y;
        let dist = Math.hypot(dx, dy);
        if (dist >= minDistance) continue;
        if (dist < 0.001) {
          dx = ((i * 37 + j * 17) % 13 - 6) * 0.2 + 0.1;
          dy = ((i * 29 + j * 11) % 11 - 5) * 0.2 + 0.1;
          dist = Math.hypot(dx, dy) || 1;
        }
        const ux = dx / dist;
        const uy = dy / dist;
        const push = (minDistance - dist) * 0.5;
        positions[i].x += ux * push;
        positions[i].y += uy * push;
        positions[j].x -= ux * push;
        positions[j].y -= uy * push;
        moved = true;
      }
    }
    if (!moved) return;
    for (const pos of positions) {
      pos.x = clamp(pos.x, minX, maxX);
      pos.y = clamp(pos.y, minY, maxY);
    }
  }
}

function layoutGraph(nodes, edges, significantEdges = edges) {
  if (!nodes.length) return;
  const positions = nodes.map((node) => {
    const pos = state.graphPositions.get(node.hero_id) || { x: GRAPH_WIDTH / 2, y: GRAPH_HEIGHT / 2 };
    return { id: node.hero_id, x: pos.x, y: pos.y };
  });
  const indexById = new Map(positions.map((pos, index) => [pos.id, index]));
  const edgePairs = edges
    .map((edge) => [indexById.get(edge.a), indexById.get(edge.b)])
    .filter(([a, b]) => a != null && b != null && a !== b);
  const width = GRAPH_WIDTH;
  const height = GRAPH_HEIGHT;
  const minNodeDistance = graphMinNodeDistance(positions.length);
  const k = Math.sqrt((width * height) / Math.max(nodes.length, 1));
  const iterations = 220;
  for (let iteration = 0; iteration < iterations; iteration += 1) {
    const dispX = new Float64Array(positions.length);
    const dispY = new Float64Array(positions.length);
    for (let i = 0; i < positions.length; i += 1) {
      for (let j = i + 1; j < positions.length; j += 1) {
        let dx = positions[i].x - positions[j].x;
        let dy = positions[i].y - positions[j].y;
        let dist = Math.hypot(dx, dy);
        if (dist < 0.01) {
          dx = ((i * 37 + j * 17) % 13 - 6) * 0.2 + 0.1;
          dy = ((i * 29 + j * 11) % 11 - 5) * 0.2 + 0.1;
          dist = Math.hypot(dx, dy) || 1;
        }
        const ux = dx / dist;
        const uy = dy / dist;
        const repulsion = (k * k / dist) * 0.3;
        dispX[i] += ux * repulsion;
        dispY[i] += uy * repulsion;
        dispX[j] -= ux * repulsion;
        dispY[j] -= uy * repulsion;
        if (dist < minNodeDistance) {
          const push = (minNodeDistance - dist) * 0.5;
          dispX[i] += ux * push;
          dispY[i] += uy * push;
          dispX[j] -= ux * push;
          dispY[j] -= uy * push;
        }
      }
    }
    for (const [a, b] of edgePairs) {
      const dx = positions[b].x - positions[a].x;
      const dy = positions[b].y - positions[a].y;
      const dist = Math.hypot(dx, dy);
      if (dist < 0.01) continue;
      const ux = dx / dist;
      const uy = dy / dist;
      const attraction = ((dist * dist) / k) * 2.0;
      dispX[a] += ux * attraction;
      dispY[a] += uy * attraction;
      dispX[b] -= ux * attraction;
      dispY[b] -= uy * attraction;
    }
    const temperature = Math.max(0.6, 90 * (1 - iteration / iterations));
    for (let i = 0; i < positions.length; i += 1) {
      const pos = positions[i];
      dispX[i] += (width / 2 - pos.x) * 0.012;
      dispY[i] += (height / 2 - pos.y) * 0.016;
      const length = Math.hypot(dispX[i], dispY[i]);
      if (length > 0) {
        const step = Math.min(length, temperature);
        pos.x += (dispX[i] / length) * step;
        pos.y += (dispY[i] / length) * step;
      }
      pos.x = clamp(pos.x, GRAPH_CANVAS_MARGIN, width - GRAPH_CANVAS_MARGIN);
      pos.y = clamp(pos.y, GRAPH_CANVAS_MARGIN, height - GRAPH_CANVAS_MARGIN);
    }
  }

  separateGraphNodes(positions, minNodeDistance);
  fitGraphPositions(positions);
  separateGraphNodes(positions, minNodeDistance, {
    minX: GRAPH_PAD_X,
    maxX: GRAPH_WIDTH - GRAPH_PAD_X,
    minY: GRAPH_PAD_TOP,
    maxY: GRAPH_HEIGHT - GRAPH_PAD_BOTTOM,
  });
  const assigned = assignGraphSlots(nodes, positions, edges, significantEdges);
  for (const pos of assigned) {
    state.graphPositions.set(pos.id, { x: pos.x, y: pos.y });
  }
}

function updateGraphFrame() {
  const rect = el.graphCanvas.getBoundingClientRect();
  if (rect.width > 0 && rect.height > 0) {
    GRAPH_WIDTH = Math.round(clamp(GRAPH_HEIGHT * (rect.width / rect.height), 840, 1900));
  }
}

function fitGraphPositions(positions) {
  if (positions.length < 2) return;
  const minX = Math.min(...positions.map((pos) => pos.x));
  const maxX = Math.max(...positions.map((pos) => pos.x));
  const minY = Math.min(...positions.map((pos) => pos.y));
  const maxY = Math.max(...positions.map((pos) => pos.y));
  const spanX = Math.max(maxX - minX, 1);
  const spanY = Math.max(maxY - minY, 1);
  const availableX = GRAPH_WIDTH - GRAPH_PAD_X * 2;
  const availableY = GRAPH_HEIGHT - GRAPH_PAD_TOP - GRAPH_PAD_BOTTOM;
  const scaleX = availableX / spanX;
  const scaleY = availableY / spanY;
  const centerX = (minX + maxX) / 2;
  const centerY = (minY + maxY) / 2;
  const targetX = GRAPH_WIDTH / 2;
  const targetY = GRAPH_PAD_TOP + availableY / 2;
  for (const pos of positions) {
    pos.x = targetX + (pos.x - centerX) * scaleX;
    pos.y = targetY + (pos.y - centerY) * scaleY;
  }
}

function assignGraphSlots(nodes, positions, visibleEdges, significantEdges) {
  const count = positions.length;
  if (count < 2) {
    return positions.map((pos) => ({ id: pos.id, x: pos.x, y: pos.y }));
  }
  const centerX = GRAPH_WIDTH / 2;
  const centerY = GRAPH_HEIGHT / 2;
  const slots = positions.map((pos) => ({ x: pos.x, y: pos.y }));
  const slotOf = new Map();
  const nodeAt = positions.map((pos, index) => {
    slotOf.set(pos.id, index);
    return pos.id;
  });
  const radiusOrder = slots
    .map((slot, index) => ({ index, radius: Math.hypot(slot.x - centerX, slot.y - centerY) }))
    .sort((a, b) => a.radius - b.radius);
  const radiusRank = new Array(count);
  radiusOrder.forEach((entry, rank) => {
    radiusRank[entry.index] = rank;
  });
  const pickOrder = nodes
    .slice()
    .sort((a, b) => Number(b.pick_rate || 0) - Number(a.pick_rate || 0) || a.hero_id - b.hero_id);
  const pickRank = new Map(pickOrder.map((node, rank) => [node.hero_id, rank]));

  const edgeWeights = new Map();
  const addEdgeWeight = (a, b, weight) => {
    if (a === b || !slotOf.has(a) || !slotOf.has(b) || weight <= 0) return;
    const key = a < b ? a * 65536 + b : b * 65536 + a;
    edgeWeights.set(key, (edgeWeights.get(key) || 0) + weight);
  };
  for (const edge of significantEdges) addEdgeWeight(edge.a, edge.b, 0.2);
  for (const edge of visibleEdges) addEdgeWeight(edge.a, edge.b, 1);
  const adjacency = new Map(nodeAt.map((id) => [id, []]));
  for (const [key, weight] of edgeWeights) {
    const a = Math.floor(key / 65536);
    const b = key % 65536;
    adjacency.get(a).push([b, weight]);
    adjacency.get(b).push([a, weight]);
  }
  const distance = (slotA, slotB) => Math.hypot(
    slots[slotA].x - slots[slotB].x,
    slots[slotA].y - slots[slotB].y,
  );
  const centerCost = (nodeId, slotIndex) => {
    const rank = pickRank.get(nodeId);
    if (rank == null) return 0;
    const diff = radiusRank[slotIndex] - rank;
    return (10 * diff * diff) / count;
  };
  let cost = 0;
  for (const [key, weight] of edgeWeights) {
    const a = Math.floor(key / 65536);
    const b = key % 65536;
    cost += weight * distance(slotOf.get(a), slotOf.get(b));
  }
  for (const id of nodeAt) cost += centerCost(id, slotOf.get(id));

  const deltaSwap = (nodeU, nodeV) => {
    const slotU = slotOf.get(nodeU);
    const slotV = slotOf.get(nodeV);
    let delta = 0;
    for (const [neighbor, weight] of adjacency.get(nodeU)) {
      if (neighbor === nodeV) continue;
      const neighborSlot = slotOf.get(neighbor);
      delta += weight * (distance(slotV, neighborSlot) - distance(slotU, neighborSlot));
    }
    for (const [neighbor, weight] of adjacency.get(nodeV)) {
      if (neighbor === nodeU) continue;
      const neighborSlot = slotOf.get(neighbor);
      delta += weight * (distance(slotU, neighborSlot) - distance(slotV, neighborSlot));
    }
    delta += centerCost(nodeU, slotV) + centerCost(nodeV, slotU)
      - centerCost(nodeU, slotU) - centerCost(nodeV, slotV);
    return delta;
  };

  for (let pass = 0; pass < 12; pass += 1) {
    let improved = false;
    for (let a = 0; a < count; a += 1) {
      for (let b = a + 1; b < count; b += 1) {
        const nodeU = nodeAt[a];
        const nodeV = nodeAt[b];
        const delta = deltaSwap(nodeU, nodeV);
        if (delta < -1e-9) {
          const slotU = slotOf.get(nodeU);
          const slotV = slotOf.get(nodeV);
          slotOf.set(nodeU, slotV);
          slotOf.set(nodeV, slotU);
          nodeAt[slotU] = nodeV;
          nodeAt[slotV] = nodeU;
          cost += delta;
          improved = true;
        }
      }
    }
    if (!improved) break;
  }

  return nodeAt.map((nodeId, slotIndex) => ({
    id: nodeId,
    x: slots[slotIndex].x,
    y: slots[slotIndex].y,
  }));
}

const GRAPH_REFRESH_INTERVAL_MS = 60 * 60 * 1000;

function pruneGraphGroups(validIds) {
  for (const groupKey of ["a", "b"]) {
    const group = state.graphGroups[groupKey];
    for (const id of [...group]) {
      if (!validIds.has(id)) group.delete(id);
    }
  }
}

function updateGraphGroupControls() {
  const active = state.graphGroupMode;
  el.graphGroupToggle.classList.toggle("active", active);
  el.graphGroupToggle.setAttribute("aria-pressed", String(active));
  el.graphGroupPicker.hidden = !active;
  el.graphGroupA.classList.toggle("active", state.graphGroupActive === "a");
  el.graphGroupB.classList.toggle("active", state.graphGroupActive === "b");
  el.graphGroupA.setAttribute("aria-pressed", String(state.graphGroupActive === "a"));
  el.graphGroupB.setAttribute("aria-pressed", String(state.graphGroupActive === "b"));
  el.graphGroupACount.textContent = String(state.graphGroups.a.size);
  el.graphGroupBCount.textContent = String(state.graphGroups.b.size);
  el.graphGroupClear.disabled = state.graphGroups.a.size === 0 && state.graphGroups.b.size === 0;
}

async function loadGraph({ force = false } = {}) {
  const period = state.period;
  const hasFreshData = state.graph
    && state.graphPeriod === period
    && Date.now() - state.graphFetchedAt < GRAPH_REFRESH_INTERVAL_MS;
  if (!force && hasFreshData) return;
  const request = ++state.graphRequest;
  const data = await api(`/api/graph?period=${period}&min_games=100`);
  if (request !== state.graphRequest || state.period !== period) return;
  state.graph = data;
  state.graphPeriod = period;
  state.graphFetchedAt = Date.now();
  const nodes = data.nodes || [];
  const nodeIds = new Set(nodes.map((node) => node.hero_id));
  if (state.graphFocus) {
    state.graphFocus = new Set([...state.graphFocus].filter((id) => nodeIds.has(id)));
    if (!state.graphFocus.size) state.graphFocus = null;
  }
  pruneGraphGroups(nodeIds);
  updateGraphFrame();
  ensureGraphPositions(nodes);
  const allEdges = data.edges || [];
  layoutGraph(
    nodes,
    selectGraphEdges(allEdges, null, "both"),
    allEdges.filter((edge) => edge.significant),
  );
  renderGraph();
}

function hideGraphTooltip() {
  el.graphTooltip.hidden = true;
  el.graphCanvas.classList.remove("node-hovering");
  el.graphCanvas.querySelectorAll(".graph-edge.edge-active, .graph-edge.edge-dim").forEach((line) => {
    line.classList.remove("edge-active", "edge-dim");
  });
}

function placeGraphTooltip(event, html) {
  const tooltip = el.graphTooltip;
  tooltip.innerHTML = html;
  tooltip.hidden = false;
  const wrap = el.graphCanvas.parentElement.getBoundingClientRect();
  const x = event.clientX - wrap.left + 16;
  const y = event.clientY - wrap.top + 16;
  const maxLeft = Math.max(8, wrap.width - tooltip.offsetWidth - 8);
  const maxTop = Math.max(8, wrap.height - tooltip.offsetHeight - 8);
  tooltip.style.left = `${clamp(x, 8, maxLeft)}px`;
  tooltip.style.top = `${clamp(y, 8, maxTop)}px`;
}

function nodeTooltipHtml(node) {
  const pickRate = (Number(node.pick_rate || 0) * 100).toFixed(2);
  const winRate = (Number(node.win_rate || 0) * 100).toFixed(1);
  const roles = node.roles?.length ? roleLabels(node.roles.slice(0, 3)).join(", ") : "";
  const hint = state.graphGroupMode
    ? t("graph.clickToGroup", { group: state.graphGroupActive.toUpperCase() })
    : t("graph.clickToFocus");
  return `
    <div class="tip-title">#${node.rank} ${esc(heroDisplayName(node))}</div>
    <div class="tip-line">${esc(t("graph.rating"))} <b>${num(node.rating)}</b> ±${num(node.rating_se)} · ${deltaHtml(node.delta)}</div>
    <div class="tip-line">${esc(t("graph.pickRate"))} <b>${pickRate}%</b> · ${esc(t("graph.winRate"))} <b>${winRate}%</b></div>
    <div class="tip-line">${esc(t("graph.games", { count: num(node.games) }))}${roles ? ` · ${esc(roles)}` : ""}</div>
    <div class="tip-hint">${esc(hint)}</div>`;
}

function edgeTooltipHtml(edge, nodeById, preferredHeroId = null) {
  let a = nodeById.get(edge.a);
  let b = nodeById.get(edge.b);
  if (!a || !b) return "";
  let observedValue = Number(edge.observed || 0);
  let expectedValue = Number(edge.expected || 0);
  let perspectiveLift = edge.lift;
  if (preferredHeroId != null && edge.b === preferredHeroId && edge.a !== preferredHeroId) {
    [a, b] = [b, a];
    if (edge.kind === "against") {
      observedValue = 1 - observedValue;
      expectedValue = 1 - expectedValue;
      perspectiveLift = -perspectiveLift;
    }
  }
  const joint = edge.kind === "with" ? t("graph.jointWith") : t("graph.jointVs");
  const title = edge.kind === "with"
    ? (edge.lift >= 0 ? t("graph.playsWell") : t("graph.playsBadly"))
    : t("graph.matchup");
  const observed = observedValue * 100;
  const expected = expectedValue * 100;
  const diff = observed - expected;
  let verdict = "";
  if (edge.kind === "against") {
    const favored = perspectiveLift >= 0 ? a : b;
    const other = perspectiveLift >= 0 ? b : a;
    verdict = `<div class="tip-line">${esc(t("graph.overperforms", {
      favored: heroDisplayName(favored),
      other: heroDisplayName(other),
    }))}</div>`;
  }
  return `
    <div class="tip-title">${esc(title)}</div>
    <div class="tip-line"><b>${esc(heroDisplayName(a))}</b> ${esc(joint)} <b>${esc(heroDisplayName(b))}</b></div>
    <div class="tip-line">${esc(t("graph.observedExpected", {
      observed: observed.toFixed(1),
      expected: expected.toFixed(1),
    }))}</div>
    <div class="tip-line">${esc(t("graph.lift"))} <b class="${diff >= 0 ? "delta-up" : "delta-down"}">${diff >= 0 ? "+" : ""}${diff.toFixed(1)} ${esc(t("graph.pp"))}</b> · ${esc(t("graph.games", { count: num(edge.games) }))}</div>
    <div class="tip-line">z = <b>${Number(edge.z || 0).toFixed(2)}</b> · ${edge.significant
      ? `<span class="delta-up">${esc(t("graph.significant"))}</span>`
      : `<span class="delta-down">${esc(t("graph.notSignificant"))}</span>`} ${esc(t("graph.fdr"))}</div>
    ${verdict}`;
}

function renderGraph() {
  const data = state.graph;
  if (!data) return;
  const nodes = data.nodes || [];
  const allEdges = data.edges || [];
  hideGraphTooltip();
  updateGraphGroupControls();
  if (!nodes.length) {
    el.graphSummary.innerHTML = `<span>${esc(t("graph.noRatingsPeriod"))}</span>`;
    el.graphCanvas.innerHTML = `<p class="muted chart-empty">${esc(t("graph.noRelationshipData"))}</p>`;
    el.graphReset.hidden = true;
    return;
  }
  const nodeById = new Map(nodes.map((node) => [node.hero_id, node]));
  pruneGraphGroups(new Set(nodeById.keys()));
  if (state.graphFocus) {
    const validFocus = new Set([...state.graphFocus].filter((id) => nodeById.has(id)));
    state.graphFocus = validFocus.size ? validFocus : null;
  }
  const groupMode = state.graphGroupMode;
  const groupA = state.graphGroups.a;
  const groupB = state.graphGroups.b;
  const hasGroupMembers = groupMode && (groupA.size > 0 || groupB.size > 0);
  const focusIds = state.graphFocus;
  const focusNodes = focusIds ? [...focusIds].map((id) => nodeById.get(id)) : [];
  const hasFocus = focusNodes.length > 0;
  if (!hasFocus) state.graphOnlyFocused = false;
  const onlyFocused = !groupMode && hasFocus && state.graphOnlyFocused;
  let visibleEdges;
  let displayNodes = nodes;
  if (groupMode) {
    if (!hasGroupMembers) {
      visibleEdges = selectGraphEdges(allEdges, null, state.graphKind);
    } else {
      const kind = state.graphKind;
      visibleEdges = allEdges.filter((edge) => {
        if (!edge.significant) return false;
        if (kind !== "both" && edge.kind !== kind) return false;
        const aA = groupA.has(edge.a);
        const aB = groupB.has(edge.a);
        const bA = groupA.has(edge.b);
        const bB = groupB.has(edge.b);
        if (edge.kind === "with") return (aA && bA) || (aB && bB);
        if (edge.kind === "against") return (aA && bB) || (aB && bA);
        return false;
      }).sort((a, b) => edgeStrength(b) - edgeStrength(a));
    }
  } else {
    const focusedEdges = selectGraphEdges(allEdges, focusIds, state.graphKind);
    visibleEdges = onlyFocused
      ? focusedEdges.filter((edge) => focusIds.has(edge.a) && focusIds.has(edge.b))
      : focusedEdges;
    displayNodes = onlyFocused
      ? nodes.filter((node) => focusIds.has(node.hero_id))
      : nodes;
  }
  const neighborIds = new Set();
  if (!groupMode && hasFocus) {
    for (const focusId of focusIds) neighborIds.add(focusId);
    for (const edge of visibleEdges) {
      if (focusIds.has(edge.a)) neighborIds.add(edge.b);
      if (focusIds.has(edge.b)) neighborIds.add(edge.a);
    }
  }
  const ratings = nodes.map((node) => Number(node.rating || 0));
  const minRating = Math.min(...ratings);
  const maxRating = Math.max(...ratings);
  const maxPick = Math.max(1e-9, ...nodes.map((node) => Number(node.pick_rate || 0)));
  const nodeRadiusById = new Map(
    nodes.map((node) => [node.hero_id, graphNodeRadius(node.pick_rate, maxPick)]),
  );

  const edgeLines = [];
  const hitLines = [];
  const visibleStrengths = visibleEdges.map(edgeStrength);
  const minStrength = visibleStrengths.length ? Math.min(...visibleStrengths) : 0;
  const maxStrength = visibleStrengths.length ? Math.max(...visibleStrengths) : 0;
  const strengthSpread = maxStrength - minStrength;
  visibleEdges.forEach((edge, index) => {
    const posA = state.graphPositions.get(edge.a);
    const posB = state.graphPositions.get(edge.b);
    if (!posA || !posB) return;
    let from = posA;
    let to = posB;
    let fromId = edge.a;
    let toId = edge.b;
    if (edge.kind === "against" && edge.lift < 0) {
      from = posB;
      to = posA;
      fromId = edge.b;
      toId = edge.a;
    }
    const dx = to.x - from.x;
    const dy = to.y - from.y;
    const length = Math.hypot(dx, dy) || 1;
    const ux = dx / length;
    const uy = dy / length;
    const fromRadius = nodeRadiusById.get(fromId) || GRAPH_NODE_RADIUS;
    const toRadius = nodeRadiusById.get(toId) || GRAPH_NODE_RADIUS;
    const startPad = fromRadius + 4;
    const hasArrow = edge.kind === "against";
    const endPad = toRadius + (hasArrow ? GRAPH_ARROW_LENGTH + 4 : 4);
    const hitEndPad = toRadius + 4;
    const x1 = (from.x + ux * startPad).toFixed(1);
    const y1 = (from.y + uy * startPad).toFixed(1);
    const x2 = (to.x - ux * endPad).toFixed(1);
    const y2 = (to.y - uy * endPad).toFixed(1);
    const hitX2 = (to.x - ux * hitEndPad).toFixed(1);
    const hitY2 = (to.y - uy * hitEndPad).toFixed(1);
    const strength = edgeStrength(edge);
    const normalized = strengthSpread > 1e-9
      ? clamp((strength - minStrength) / strengthSpread, 0, 1)
      : 0.5;
    const widthScale = Math.sqrt(normalized);
    const width = 1.4 + 6.2 * widthScale;
    const confidence = Number(edge.confidence) || 0.5;
    const opacity = Math.min(0.95, 0.22 + (confidence * 0.45) + (widthScale * 0.3)).toFixed(2);
    let color;
    let marker = "";
    if (edge.kind === "with") {
      color = edge.lift >= 0 ? GRAPH_COLORS.synergyPositive : GRAPH_COLORS.synergyNegative;
    } else if (groupMode && hasGroupMembers) {
      const groupAHero = groupA.has(edge.a) ? edge.a : groupA.has(edge.b) ? edge.b : null;
      const advantage = groupAHero != null ? relativeEdgeLift(edge, groupAHero) >= 0 : edge.lift >= 0;
      color = advantage ? GRAPH_COLORS.matchupAdvantage : GRAPH_COLORS.matchupDisadvantage;
      marker = ` marker-end="url(#graph-arrow-${advantage ? "advantage" : "disadvantage"})"`;
    } else if (hasFocus) {
      const focusId = preferredFocusForEdge(edge, focusIds);
      const advantage = focusId != null ? relativeEdgeLift(edge, focusId) >= 0 : true;
      color = advantage ? GRAPH_COLORS.matchupAdvantage : GRAPH_COLORS.matchupDisadvantage;
      marker = ` marker-end="url(#graph-arrow-${advantage ? "advantage" : "disadvantage"})"`;
    } else {
      color = GRAPH_COLORS.matchupNeutral;
      marker = ` marker-end="url(#graph-arrow-neutral)"`;
    }
    edgeLines.push(`<line class="graph-edge" data-edge="${index}" x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}" stroke="${color}" stroke-width="${width.toFixed(2)}" stroke-opacity="${opacity}"${marker} stroke-linecap="round"/>`);
    hitLines.push(`<line class="graph-edge-hit" data-edge="${index}" x1="${x1}" y1="${y1}" x2="${hitX2}" y2="${hitY2}" stroke="transparent" stroke-width="${Math.max(16, width + 10).toFixed(1)}"/>`);
  });

  const defs = [];
  const nodeMarkup = [];
  for (const node of displayNodes) {
    const pos = state.graphPositions.get(node.hero_id) || { x: GRAPH_WIDTH / 2, y: GRAPH_HEIGHT / 2 };
    const classes = ["graph-node"];
    const inGroupA = groupA.has(node.hero_id);
    const inGroupB = groupB.has(node.hero_id);
    if (groupMode) {
      if (inGroupA) classes.push("group-a");
      else if (inGroupB) classes.push("group-b");
      else if (hasGroupMembers) classes.push("group-idle");
    } else if (hasFocus) {
      if (focusIds.has(node.hero_id)) classes.push("focused");
      else if (neighborIds.has(node.hero_id)) classes.push("related");
      else classes.push("dimmed");
    }
    let persistentLabel;
    if (groupMode) {
      if (inGroupA || inGroupB) persistentLabel = true;
      else persistentLabel = !hasGroupMembers && node.rank <= 12;
    } else {
      persistentLabel = hasFocus ? neighborIds.has(node.hero_id) : node.rank <= 12;
    }
    if (persistentLabel) classes.push("show-label");
    const ringColor = ratingColor(Number(node.rating || 1500), minRating, maxRating);
    const nodeRadius = nodeRadiusById.get(node.hero_id) || GRAPH_NODE_RADIUS;
    const imageRadius = nodeRadius - 2;
    const avatarUrl = avatarIconUrl(node.icon, node.icon_url);
    const image = avatarUrl
      ? `<image href="${esc(avatarUrl)}" x="${-imageRadius}" y="${-imageRadius}" width="${imageRadius * 2}" height="${imageRadius * 2}" preserveAspectRatio="xMidYMid slice" clip-path="url(#graph-clip-${node.hero_id})"/>`
      : "";
    defs.push(`<clipPath id="graph-clip-${node.hero_id}"><circle cx="0" cy="0" r="${imageRadius}"/></clipPath>`);
    const label = String(heroDisplayName(node));
    const shortLabel = label.length > 14 ? `${label.slice(0, 13)}…` : label;
    const nodeAria = t("graph.nodeAria", { name: label, rating: num(node.rating) });
    nodeMarkup.push(`<g class="${classes.join(" ")}" data-hero="${node.hero_id}"${persistentLabel ? ` data-label="1"` : ""} transform="translate(${pos.x.toFixed(1)} ${pos.y.toFixed(1)})" tabindex="0" role="button" aria-label="${esc(nodeAria)}">
      <circle class="node-hit" r="${nodeRadius + 8}"/>
      <circle class="node-disc" r="${nodeRadius}"/>
      ${image}
      <circle class="node-ring" r="${nodeRadius}" fill="none" stroke="${ringColor}" stroke-width="3"/>
      <text class="node-label" y="${nodeRadius + 17}" text-anchor="middle">${esc(shortLabel)}</text>
    </g>`);
  }

  const arrowMarkers = [
    ["neutral", GRAPH_COLORS.matchupNeutral],
    ["advantage", GRAPH_COLORS.matchupAdvantage],
    ["disadvantage", GRAPH_COLORS.matchupDisadvantage],
  ].map(([key, color]) => `<marker id="graph-arrow-${key}" viewBox="0 0 10 10" refX="0" refY="5" markerWidth="${GRAPH_ARROW_LENGTH}" markerHeight="${GRAPH_ARROW_LENGTH}" markerUnits="userSpaceOnUse" orient="auto-start-reverse">
        <path d="M0,0 L10,5 L0,10 z" fill="${color}"/>
      </marker>`).join("");

  el.graphCanvas.innerHTML = `<svg class="graph-svg" viewBox="0 0 ${GRAPH_WIDTH} ${GRAPH_HEIGHT}" preserveAspectRatio="xMidYMid meet" role="img" aria-label="${esc(t("graph.graphAria"))}">
    <defs>
      ${arrowMarkers}
      ${defs.join("")}
    </defs>
    <rect class="graph-bg" x="0" y="0" width="${GRAPH_WIDTH}" height="${GRAPH_HEIGHT}"/>
    <g class="graph-edges">${edgeLines.join("")}</g>
    <g class="graph-edge-hits">${hitLines.join("")}</g>
    <g class="graph-nodes">${nodeMarkup.join("")}</g>
  </svg>`;

  const periodLabel = t(`period.${state.period}`);
  const windowEnd = data.window_end || data.computed_at;
  const windowRange = data.window_start && windowEnd
    ? `<b>${formatTime(data.window_start)}</b> → <b>${formatTime(windowEnd)}</b>`
    : "";
  el.graphSummary.innerHTML = [
    `<span><b>${esc(periodLabel)}</b> ${esc(t("graph.window"))}${windowRange ? ` · ${windowRange}` : ""}</span>`,
    `<span>${t("graph.summaryEdges", {
      nodes: `<b>${displayNodes.length}</b>`,
      edges: `<b>${visibleEdges.length}</b>`,
    })}</span>`,
    `<span>${groupMode
      ? t("graph.groupSummary", { a: `<b>${groupA.size}</b>`, b: `<b>${groupB.size}</b>` })
      : hasFocus
        ? t("graph.focusedOn", { name: focusNodes.map((node) => `<b>${esc(heroDisplayName(node))}</b>`).join(", ") })
        : esc(t("graph.unfocused"))}</span>`,
  ].join("");

  el.graphReset.hidden = groupMode || !hasFocus;
  attachGraphEvents(visibleEdges, nodeById);
}

function attachGraphEvents(visibleEdges, nodeById) {
  const edgeElements = [...el.graphCanvas.querySelectorAll(".graph-edge")];
  const hitElements = [...el.graphCanvas.querySelectorAll(".graph-edge-hit")];
  const nodeElements = [...el.graphCanvas.querySelectorAll(".graph-node")];

  el.graphCanvas.querySelector(".graph-bg")?.addEventListener("click", () => {
    if (state.graphFocus) {
      state.graphFocus = null;
      renderGraph();
    }
  });

  hitElements.forEach((hit) => {
    const edge = visibleEdges[Number(hit.dataset.edge)];
    if (!edge) return;
    const line = edgeElements[Number(hit.dataset.edge)];
    const enter = (event) => {
      line?.classList.add("edge-active");
      placeGraphTooltip(event, edgeTooltipHtml(edge, nodeById, preferredFocusForEdge(edge, state.graphFocus)));
    };
    hit.addEventListener("mouseenter", enter);
    hit.addEventListener("mousemove", (event) => placeGraphTooltip(event, edgeTooltipHtml(edge, nodeById, preferredFocusForEdge(edge, state.graphFocus))));
    hit.addEventListener("mouseleave", () => {
      line?.classList.remove("edge-active");
      el.graphTooltip.hidden = true;
    });
  });

  const focusConnection = (heroId) => {
    const focusIds = state.graphFocus;
    if (!focusIds || !focusIds.size || focusIds.has(heroId)) return null;
    let best = null;
    for (const edge of visibleEdges) {
      const connects = (focusIds.has(edge.a) && edge.b === heroId)
        || (focusIds.has(edge.b) && edge.a === heroId);
      if (!connects) continue;
      if (!best || edgeStrength(edge) > edgeStrength(best)) best = edge;
    }
    return best;
  };

  const edgeHitGeometry = hitElements.map((hit, edgeIndex) => {
    const edge = visibleEdges[Number(hit.dataset.edge)];
    if (!edge) return null;
    return {
      edgeIndex: Number(hit.dataset.edge),
      edge,
      x1: Number(hit.getAttribute("x1")),
      y1: Number(hit.getAttribute("y1")),
      x2: Number(hit.getAttribute("x2")),
      y2: Number(hit.getAttribute("y2")),
      halfWidth: (Number(hit.getAttribute("stroke-width")) || 16) / 2,
    };
  }).filter(Boolean);

  const connectionAtPointer = (event) => {
    const svg = el.graphCanvas.querySelector("svg");
    if (!svg || !edgeHitGeometry.length) return null;
    const ctm = svg.getScreenCTM();
    if (!ctm) return null;
    const point = svg.createSVGPoint();
    point.x = event.clientX;
    point.y = event.clientY;
    const local = point.matrixTransform(ctm.inverse());
    const px = local.x;
    const py = local.y;
    let best = null;
    for (const hit of edgeHitGeometry) {
      const dx = hit.x2 - hit.x1;
      const dy = hit.y2 - hit.y1;
      const lengthSq = dx * dx + dy * dy;
      let t = lengthSq > 0 ? ((px - hit.x1) * dx + (py - hit.y1) * dy) / lengthSq : 0;
      t = clamp(t, 0, 1);
      const closestX = hit.x1 + t * dx;
      const closestY = hit.y1 + t * dy;
      const distance = Math.hypot(px - closestX, py - closestY);
      if (distance > hit.halfWidth) continue;
      if (!best
        || distance < best.distance - 1e-9
        || (Math.abs(distance - best.distance) <= 1e-9 && edgeStrength(hit.edge) > edgeStrength(best.hit.edge))) {
        best = { hit, distance };
      }
    }
    return best ? best.hit : null;
  };

  nodeElements.forEach((nodeEl) => {
    const heroId = Number(nodeEl.dataset.hero);
    const node = nodeById.get(heroId);
    if (!node) return;
    const tooltipHtml = () => {
      const connection = focusConnection(heroId);
      return connection
        ? edgeTooltipHtml(connection, nodeById, preferredFocusForEdge(connection, state.graphFocus))
        : nodeTooltipHtml(node);
    };
    const hover = (event) => {
      nodeEl.classList.add("show-label");
      el.graphCanvas.classList.add("node-hovering");
      const overlapped = connectionAtPointer(event);
      if (overlapped) {
        edgeElements.forEach((line) => {
          const active = Number(line.dataset.edge) === overlapped.edgeIndex;
          line.classList.toggle("edge-active", active);
          line.classList.toggle("edge-dim", !active);
        });
        placeGraphTooltip(event, edgeTooltipHtml(overlapped.edge, nodeById, preferredFocusForEdge(overlapped.edge, state.graphFocus)));
        return;
      }
      edgeElements.forEach((line) => {
        const edge = visibleEdges[Number(line.dataset.edge)];
        const incident = edge && (edge.a === heroId || edge.b === heroId);
        line.classList.toggle("edge-active", Boolean(incident));
        line.classList.toggle("edge-dim", !incident);
      });
      placeGraphTooltip(event, tooltipHtml());
    };
    nodeEl.addEventListener("mouseenter", hover);
    nodeEl.addEventListener("mousemove", hover);
    nodeEl.addEventListener("mouseleave", () => {
      if (nodeEl.dataset.label !== "1" && !nodeEl.classList.contains("related") && !nodeEl.classList.contains("focused")) {
        nodeEl.classList.remove("show-label");
      }
      hideGraphTooltip();
    });
    const focus = (additive) => {
      if (state.graphGroupMode) {
        const targetKey = state.graphGroupActive;
        const target = state.graphGroups[targetKey];
        const other = state.graphGroups[targetKey === "a" ? "b" : "a"];
        if (target.has(heroId)) {
          target.delete(heroId);
        } else {
          other.delete(heroId);
          target.add(heroId);
        }
        renderGraph();
        return;
      }
      const next = state.graphFocus ? new Set(state.graphFocus) : new Set();
      if (additive) {
        if (next.has(heroId)) next.delete(heroId);
        else next.add(heroId);
      } else if (next.size === 1 && next.has(heroId)) {
        next.clear();
      } else {
        next.clear();
        next.add(heroId);
      }
      state.graphFocus = next.size ? next : null;
      renderGraph();
    };
    nodeEl.addEventListener("click", (event) => {
      event.stopPropagation();
      focus(event.shiftKey);
    });
    nodeEl.addEventListener("keydown", (event) => {
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        focus(event.shiftKey);
      }
    });
  });
}

function renderMeta(data) {
  const patch = data.patch ? `<span>${esc(t("meta.patch"))} <b>${esc(data.patch)}</b></span>` : "";
  const adv = Number(data.radiant_advantage || 0);
  const windowEnd = data.window_end || data.computed_at;
  const windowRange = data.window_start && windowEnd
    ? `<b>${formatTime(data.window_start)}</b> → <b>${formatTime(windowEnd)}</b>`
    : "";
  const periodLabel = t(`period.${state.period}`);
  el.meta.innerHTML = [
    `<span>${esc(t("meta.computed"))} <b>${formatTime(data.computed_at)}</b></span>`,
    `<span>${esc(t("meta.sample"))} <b>${num(data.matches)}</b> ${esc(t("meta.matches"))}</span>`,
    `<span>${esc(t("meta.radiantEdge"))} <b>${adv >= 0 ? "+" : ""}${adv.toFixed(0)}</b></span>`,
    patch,
  ].filter(Boolean).join("");
  el.summary.innerHTML = [
    `<span><b>${esc(periodLabel)}</b> ${esc(t("graph.window"))}${windowRange ? ` · ${windowRange}` : ""}</span>`,
    `<span>${esc(t("meta.ratingsMethod"))}</span>`,
    data.converged === false ? `<span class="delta-down">${esc(t("meta.notConverged"))}</span>` : "",
  ].filter(Boolean).join("");
}

function filteredHeroes() {
  const query = state.search.trim().toLowerCase();
  return state.heroes
    .filter((h) => !query
      || heroDisplayName(h).toLowerCase().includes(query)
      || h.localized_name.toLowerCase().includes(query)
      || h.name.toLowerCase().includes(query))
    .slice()
    .sort((a, b) => b.rating - a.rating);
}

function renderLeaderboard() {
  const heroes = filteredHeroes();
  if (!heroes.length) {
    el.heroRows.innerHTML = `<tr><td colspan="7" class="muted" style="padding:28px 16px">
      ${esc(t("leaderboard.noRatings"))}
    </td></tr>`;
    return;
  }
  el.heroRows.innerHTML = heroes.map((hero, index) => {
    const rank = hero.rank || index + 1;
    const rankClass = rank <= 3 ? `rank-${rank}` : "";
    const winRate = Math.max(0, Math.min(1, Number(hero.win_rate || 0)));
    return `<tr data-hero="${hero.hero_id}" tabindex="0" role="button">
      <td class="num ${rankClass}">${rank}</td>
      <td>
        <div class="hero-cell">
          ${heroIcon(hero.icon, "portrait", hero.icon_url, false)}
          <div>
            <div class="hero-name">${esc(heroDisplayName(hero))}</div>
            <div class="hero-sub">${esc(attrLabel(hero.primary_attr))}${hero.roles?.length ? ` · ${esc(roleLabels(hero.roles.slice(0, 2)).join(", "))}` : ""}</div>
          </div>
        </div>
      </td>
      <td class="num"><span class="rating">${num(hero.rating)}</span></td>
      <td class="num rating-se">±${num(hero.rating_se)}</td>
      <td class="num">${deltaHtml(hero.delta)}</td>
      <td class="num">${num(hero.games)}</td>
      <td class="num">${(winRate * 100).toFixed(1)}%
        <span class="winrate-bar"><span style="width:${winRate * 100}%"></span></span>
      </td>
    </tr>`;
  }).join("");
  el.heroRows.querySelectorAll("tr[data-hero]").forEach((row) => {
    const open = () => openHero(Number(row.dataset.hero));
    row.addEventListener("click", open);
    row.addEventListener("keydown", (event) => {
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        open();
      }
    });
  });
}

async function openHero(heroId) {
  try {
    const detail = await api(`/api/heroes/${heroId}?period=${state.period}`);
    showDetail(detail);
  } catch (error) {
    showError(error);
  }
}

function detailHtml(detail) {
  const hero = detail.hero;
  const winRate = Number(hero.win_rate || 0) * 100;
  return `
    <div class="detail-head">
      ${heroIcon(hero.icon, "", hero.icon_url, false)}
      <div>
        <h2>${esc(heroDisplayName(hero))}</h2>
        <div class="sub">${esc(attackTypeLabel(hero.attack_type))} ${hero.primary_attr ? `· ${esc(attrLabel(hero.primary_attr))}` : ""} ${hero.roles?.length ? `· ${esc(roleLabels(hero.roles).join(", "))}` : ""}</div>
      </div>
      <div class="big-rating">
        <div class="rating">${num(hero.rating)}</div>
        <div class="rating-se">±${num(hero.rating_se)} · ${deltaHtml(hero.delta)}</div>
      </div>
    </div>
    <div class="detail-stats">
      <span>${esc(t("graph.games", { count: num(hero.games) }))}</span>
      <span><b>${esc(t("detail.winRate", { rate: winRate.toFixed(1) }))}</b></span>
      <span>${esc(t("detail.wins", { count: num(hero.wins) }))}</span>
      <span>${detail.window_start && detail.window_end
        ? `<b>${formatTime(detail.window_start)} → ${formatTime(detail.window_end)}</b> ${esc(t("detail.window"))}`
        : `<b>${esc(t("period." + state.period))}</b> ${esc(t("detail.window"))}`}</span>
    </div>
    <h3 class="section">${esc(t("detail.ratingHistory"))}</h3>
    ${ratingChart(detail.history)}
    ${counterColumns(detail.beats, detail.loses_to)}
  `;
}

function ratingChart(history) {
  if (!history || history.length < 2) {
    return `<p class="muted">${esc(t("detail.notEnoughHistory"))}</p>`;
  }
  const width = 680;
  const height = 160;
  const pad = 10;
  const values = history.map((point) => Number(point.rating));
  let min = Math.min(...values);
  let max = Math.max(...values);
  if (max - min < 1) { max += 1; min -= 1; }
  const x = (index) => pad + (index / (history.length - 1)) * (width - pad * 2);
  const y = (value) => pad + (1 - (value - min) / (max - min)) * (height - pad * 2);
  const points = history.map((point, index) => `${x(index).toFixed(1)},${y(point.rating).toFixed(1)}`).join(" ");
  const area = `${pad},${height - pad} ${points} ${width - pad},${height - pad}`;
  return `<svg class="chart" viewBox="0 0 ${width} ${height}" preserveAspectRatio="none" role="img" aria-label="${esc(t("detail.chartAria"))}">
    <defs>
      <linearGradient id="fill" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stop-color="#d4b06a" stop-opacity=".3"/>
        <stop offset="100%" stop-color="#d4b06a" stop-opacity="0"/>
      </linearGradient>
    </defs>
    <polygon points="${area}" fill="url(#fill)"/>
    <polyline points="${points}" fill="none" stroke="#d4b06a" stroke-width="2.2" stroke-linejoin="round" stroke-linecap="round"/>
  </svg>
  <div class="chart-note">${esc(t("detail.chartNote", {
    count: history.length,
    min: num(min),
    max: num(max),
  }))}</div>`;
}

function counterColumns(beats, losesTo) {
  const column = (title, counters) => `
    <div class="counter-col">
      <h3>${esc(title)}</h3>
      ${counters.length ? counters.map((counter) => `
        <div class="counter-row">
          ${heroIcon(counter.icon, "small", counter.icon_url)}
          <span class="name">${esc(heroDisplayName(counter))}</span>
          <span class="games">${esc(t("detail.gamesShort", { count: num(counter.games) }))}</span>
          <span class="rate">${(Number(counter.win_rate) * 100).toFixed(1)}%</span>
        </div>`).join("") : `<p class="muted">${esc(t("detail.notEnoughGames"))}</p>`}
    </div>`;
  return `<div class="counter-grid">
    ${column(t("detail.beats"), beats)}
    ${column(t("detail.losesTo"), losesTo)}
  </div>`;
}

function closeModal() {
  el.modal.hidden = true;
  state.detail = null;
  document.body.style.overflow = "";
  const target = state.lastFocused;
  state.lastFocused = null;
  target?.focus?.();
}

function refresh() {
  loadHeroes().catch(showError);
  if (state.view === "graph") loadGraph().catch(showError);
  if (state.period !== "week") loadStats().catch(showError);
}

function updatePeriodTabs() {
  document.querySelectorAll("#periods .tab").forEach((tab) => {
    tab.hidden = state.view === "stats" && tab.dataset.period === "week";
    tab.classList.toggle("active", tab.dataset.period === state.period);
  });
}

function setView(view) {
  state.view = view;
  document.body.dataset.view = view;
  document.querySelectorAll("#views .view-tab").forEach((tab) => {
    tab.classList.toggle("active", tab.dataset.view === view);
  });
  el.strengthView.hidden = view !== "strength";
  el.graphView.hidden = view !== "graph";
  el.statsView.hidden = view !== "stats";
  el.search.hidden = view !== "strength";
  updatePeriodTabs();
  if (view === "stats" && state.period === "week") {
    setPeriod("day");
    return;
  }
  closeModal();
  if (view === "graph") loadGraph().catch(showError);
}

function setPeriod(period) {
  state.period = period;
  updatePeriodTabs();
  closeModal();
  refresh();
}

function updateLanguageToggle() {
  el.languageToggle.querySelectorAll("[data-language]").forEach((button) => {
    const active = button.dataset.language === state.language;
    button.classList.toggle("active", active);
    button.setAttribute("aria-pressed", String(active));
  });
}

function setLanguage(language) {
  if (!TRANSLATIONS[language]) return;
  state.language = language;
  try {
    localStorage.setItem("truesight.language", language);
  } catch { /* ignore storage errors */ }
  updateLanguageToggle();
  applyStaticTranslations();
  if (state.metaData) {
    renderMeta(state.metaData);
    renderLeaderboard();
  }
  if (state.graph) renderGraph();
  if (state.statsData) renderStats(state.statsData);
  if (state.detail && !el.modal.hidden) {
    el.modalBody.innerHTML = detailHtml(state.detail);
  }
}

updateLanguageToggle();
el.languageToggle.querySelectorAll("[data-language]").forEach((button) => {
  button.addEventListener("click", () => setLanguage(button.dataset.language));
});
document.querySelectorAll("#views .view-tab").forEach((tab) => {
  tab.addEventListener("click", () => setView(tab.dataset.view));
});
document.querySelectorAll("#periods .tab").forEach((tab) => {
  tab.addEventListener("click", () => setPeriod(tab.dataset.period));
});
el.search.addEventListener("input", () => {
  state.search = el.search.value;
  renderLeaderboard();
});
el.statHero.addEventListener("change", () => {
  state.statsHeroId = Number(el.statHero.value);
  loadHeroStats(state.statsHeroId).catch(showError);
});
document.querySelectorAll("#graph-kinds .tab").forEach((tab) => {
  tab.addEventListener("click", () => {
    state.graphKind = tab.dataset.kind;
    document.querySelectorAll("#graph-kinds .tab").forEach((other) => {
      other.classList.toggle("active", other === tab);
    });
    if (state.graph) renderGraph();
  });
});
el.graphRefresh.addEventListener("click", () => {
  loadGraph({ force: true }).catch(showError);
});
el.graphReset.addEventListener("click", () => {
  state.graphFocus = null;
  renderGraph();
});
el.graphGroupToggle.addEventListener("click", () => {
  state.graphGroupMode = !state.graphGroupMode;
  if (state.graphGroupMode) {
    state.graphFocus = null;
    state.graphOnlyFocused = false;
  }
  renderGraph();
});
el.graphGroupA.addEventListener("click", () => {
  state.graphGroupActive = "a";
  renderGraph();
});
el.graphGroupB.addEventListener("click", () => {
  state.graphGroupActive = "b";
  renderGraph();
});
el.graphGroupClear.addEventListener("click", () => {
  state.graphGroups.a.clear();
  state.graphGroups.b.clear();
  renderGraph();
});
document.querySelectorAll("[data-close]").forEach((node) => {
  node.addEventListener("click", closeModal);
});
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape") {
    if (!el.modal.hidden) {
      closeModal();
    } else if (state.view === "graph" && state.graphGroupMode) {
      state.graphGroupMode = false;
      renderGraph();
    } else if (state.view === "graph" && state.graphFocus != null) {
      state.graphFocus = null;
      renderGraph();
    }
    return;
  }
  if (state.view !== "graph" || !el.modal.hidden || !state.graphFocus || !state.graph) return;
  if (event.repeat || event.ctrlKey || event.metaKey || event.altKey) return;
  if (event.key.toLowerCase() !== "f") return;
  const target = event.target;
  if (target instanceof Element && target.closest("input, textarea, select, [contenteditable='true']")) return;
  event.preventDefault();
  state.graphOnlyFocused = !state.graphOnlyFocused;
  renderGraph();
});

applyStaticTranslations();
refresh();
setInterval(() => {
  if (!document.hidden) refresh();
}, 60_000);
document.addEventListener("visibilitychange", () => {
  if (!document.hidden) refresh();
});
let graphResizeTimer = null;
window.addEventListener("resize", () => {
  clearTimeout(graphResizeTimer);
  graphResizeTimer = setTimeout(() => {
    if (state.view !== "graph" || !state.graph) return;
    const previousWidth = GRAPH_WIDTH;
    updateGraphFrame();
    if (GRAPH_WIDTH === previousWidth) return;
    const nodes = state.graph.nodes || [];
    const allEdges = state.graph.edges || [];
    layoutGraph(
      nodes,
      selectGraphEdges(allEdges, null, "both"),
      allEdges.filter((edge) => edge.significant),
    );
    renderGraph();
  }, 180);
});
