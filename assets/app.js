const state = {
  view: "strength",
  period: "day",
  heroes: [],
  statsHeroId: null,
  search: "",
  loading: false,
  lastFocused: null,
  graph: null,
  graphKind: "both",
  graphFocus: null,
  graphPositions: new Map(),
  graphRequest: 0,
};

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
  graphFocus: $("graph-focus"),
  graphRelationships: $("graph-relationships"),
  graphReset: $("graph-reset"),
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
  modal: $("modal"),
  modalBody: $("modal-body"),
};

const CDN = "https://cdn.cloudflare.steamstatic.com/apps/dota2/images/dota_react/heroes";

function showDetail(detail) {
  state.lastFocused = document.activeElement;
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
  return Number(value ?? 0).toLocaleString(undefined, {
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  });
}

function heroIcon(icon, cls = "", iconUrl = "") {
  const url = iconUrl || (icon ? `${CDN}/${encodeURIComponent(icon)}.png` : "");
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
  return new Date(unix * 1000).toLocaleString(undefined, {
    year: "numeric", month: "short", day: "numeric", hour: "2-digit", minute: "2-digit",
  });
}

function formatHour(unix) {
  if (!unix) return "";
  return new Date(unix * 1000).toLocaleString(undefined, {
    month: "short", day: "numeric", hour: "2-digit", minute: "2-digit",
  });
}

function formatBucket(unix, interval) {
  if (!unix) return "";
  const options = interval === "day"
    ? { month: "short", day: "numeric" }
    : { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" };
  return new Date(unix * 1000).toLocaleString(undefined, options);
}

function formatDuration(seconds) {
  const value = Number(seconds || 0);
  const minutes = Math.floor(value / 60);
  const rest = Math.round(value % 60);
  return `${minutes}m ${String(rest).padStart(2, "0")}s`;
}

const LOBBY_LABELS = {
  0: "Normal", 1: "Practice", 2: "Tournament", 3: "Tutorial",
  4: "Co-op vs Bots", 5: "Team Match", 6: "Solo Queue",
  7: "Ranked", 8: "1v1 Mid", 9: "Battle Cup",
};
const GAME_MODE_LABELS = {
  0: "Unknown", 1: "All Pick", 2: "Captains Mode", 3: "Captains Draft",
  4: "Random Draft", 5: "Single Draft", 6: "All Random", 7: "Intro",
  8: "Diretide", 9: "Reverse Captains Mode", 11: "Tutorial", 12: "Mid Only",
  13: "Least Played", 14: "Limited Heroes", 15: "Compendium",
  16: "Captains Mode", 17: "Balanced Draft", 18: "Ability Draft",
  20: "All Random Deathmatch", 21: "1v1 Mid", 22: "All Pick",
  23: "Turbo", 24: "Mutation", 25: "Coaches",
};

function modeLabel(lobbyType, gameMode) {
  const lobby = LOBBY_LABELS[lobbyType] || `Lobby ${lobbyType}`;
  const mode = GAME_MODE_LABELS[gameMode] || `Mode ${gameMode}`;
  return `${lobby} · ${mode}`;
}

const SERIES_COLORS = ["#5eead4", "#fbbf24", "#38bdf8", "#fb7185", "#a78bfa", "#4ade80"];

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
    if (state.heroes.length && state.heroes.every((hero) => !hero.name)) {
      showError(new Error("Hero names/icons are not loaded yet; check Steam GetHeroes access."));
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
    return `<p class="muted chart-empty">No data for this period yet.</p>`;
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
  const pointLabel = options.interval === "day" ? "daily points" : "hourly points";
  return `<svg class="chart" viewBox="0 0 ${width} ${height}" role="img" aria-label="${esc(options.label || "timeline chart")}">
      ${grid}
      ${paths}
      <text x="${pad.left}" y="${height - 6}" class="chart-label">${esc(first)}</text>
      <text x="${width - pad.right}" y="${height - 6}" text-anchor="end" class="chart-label">${esc(last)}</text>
    </svg>
    <div class="chart-note">${hours.length} ${pointLabel}${options.note ? ` · ${esc(options.note)}` : ""}</div>`;
}

function renderStats(data) {
  const windowEnd = data.window_end || 0;
  const windowRange = data.window_start && windowEnd
    ? `<span>Window <b>${formatTime(data.window_start)}</b> → <b>${formatTime(windowEnd)}</b></span>`
    : "";
  const avg = data.average_duration_secs == null ? "—" : formatDuration(data.average_duration_secs);
  const interval = data.interval || "hour";
  const isMonth = data.period === "month";
  el.statsSummary.innerHTML = [
    windowRange,
    `<span><b>${interval === "day" ? "Daily" : "Hourly"}</b> buckets</span>`,
    `<span>Total games <b>${num(data.total_games)}</b></span>`,
    isMonth ? `<span>Ranked All Pick <b>${num(data.ranked_ap_matches)}</b></span>` : "",
    isMonth ? `<span>Average duration <b>${avg}</b></span>` : "",
  ].filter(Boolean).join("");

  const hours = (data.buckets || []).map((point) => point.start);
  const points = data.buckets || [];
  el.chartTotalGames.innerHTML = lineChart(hours, [{
    values: points.map((point) => point.total_games),
    color: SERIES_COLORS[0],
  }], { zeroBaseline: true, format: (v) => num(v), interval, label: "total games" });

  el.durationCard.hidden = !isMonth;
  el.modesCard.hidden = !isMonth;
  el.heroesCard.hidden = !isMonth;
  if (!isMonth) return;

  el.chartAvgDuration.innerHTML = lineChart(hours, [{
    values: points.map((point) => point.average_duration_secs == null ? null : point.average_duration_secs / 60),
    color: SERIES_COLORS[1],
  }], { zeroBaseline: true, format: (v) => `${num(v, 1)}m`, interval, label: "average duration" });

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
    label: "game mode ratio",
  });
  el.gameModeLegend.innerHTML = modeSeries.map((series) => `
    <span class="legend-item"><i style="background:${series.color}"></i>
      ${esc(series.label)} <b>${(series.share * 100).toFixed(1)}%</b>
    </span>`).join("");
  el.gameModeBreakdown.innerHTML = (data.game_modes || []).map((mode) => `
    <div class="mode-row">
      <span class="mode-name">${esc(modeLabel(mode.lobby_type, mode.game_mode))}</span>
      <span class="mode-games">${num(mode.games)} games</span>
      <b class="mode-share">${(mode.share * 100).toFixed(1)}%</b>
    </div>`).join("");

  const heroes = data.heroes || [];
  const selected = heroes.some((hero) => hero.hero_id === state.statsHeroId)
    ? state.statsHeroId
    : (heroes[0]?.hero_id ?? null);
  el.statHero.innerHTML = heroes.map((hero) => `
    <option value="${hero.hero_id}">${esc(hero.localized_name)} · ${(hero.pick_rate * 100).toFixed(1)}% pick · ${(hero.win_rate * 100).toFixed(1)}% WR</option>`).join("");
  if (selected == null) {
    el.chartHeroRates.innerHTML = `<p class="muted chart-empty">No hero picks for this period yet.</p>`;
    el.heroRateLegend.innerHTML = "";
    return;
  }
  state.statsHeroId = selected;
  el.statHero.value = String(selected);
  loadHeroStats(selected).catch(showError);
}

async function loadStats() {
  const data = await api(`/api/stats?period=${state.period}`);
  renderStats(data);
}

async function loadHeroStats(heroId) {
  const period = state.period;
  const data = await api(`/api/stats/heroes/${heroId}?period=${period}`);
  if (state.period !== period || state.statsHeroId !== heroId) return;
  const interval = data.interval || "hour";
  const hours = (data.buckets || []).map((point) => point.start);
  const points = data.buckets || [];
  const pickColor = SERIES_COLORS[0];
  const winColor = SERIES_COLORS[3];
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
    label: "hero pick and win rate",
  });
  el.heroRateLegend.innerHTML = `
    <span class="legend-item"><i style="background:${pickColor}"></i>Pick rate <b>of all hero picks</b></span>
    <span class="legend-item"><i style="background:${winColor}"></i>Win rate</span>`;
}

const GRAPH_WIDTH = 1000;
const GRAPH_HEIGHT = 680;
const GRAPH_NODE_RADIUS = 19;
const GRAPH_MIN_NODE_DISTANCE = 64;
const GRAPH_CANVAS_MARGIN = 30;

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
  const low = [251, 113, 133];
  const mid = [251, 191, 36];
  const high = [94, 234, 212];
  if (rating >= 1500) {
    const span = Math.max(30, maxRating - 1500);
    return mixRgb(mid, high, clamp((rating - 1500) / span, 0, 1));
  }
  const span = Math.max(30, 1500 - minRating);
  return mixRgb(low, mid, clamp((1500 - rating) / span, 0, 1));
}

function relativeEdgeLift(edge, heroId) {
  return edge.kind === "against" && edge.b === heroId ? -edge.lift : edge.lift;
}

function edgeStrength(edge) {
  return Math.abs(edge.lift) * (Number.isFinite(edge.confidence) ? edge.confidence : 0.5);
}

function selectGraphEdges(edges, focusId, kind) {
  const filtered = edges.filter((edge) => edge.significant && (kind === "both" || edge.kind === kind));
  if (focusId != null) {
    const groups = new Map();
    for (const edge of filtered) {
      if (edge.a !== focusId && edge.b !== focusId) continue;
      const lift = relativeEdgeLift(edge, focusId);
      const key = `${edge.kind}:${lift >= 0 ? "pos" : "neg"}`;
      if (!groups.has(key)) groups.set(key, []);
      groups.get(key).push(edge);
    }
    const selected = [];
    for (const group of groups.values()) {
      group.sort((a, b) => edgeStrength(b) - edgeStrength(a));
      selected.push(...group.slice(0, 6));
    }
    return selected;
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

function separateGraphNodes(positions, minDistance) {
  const maxX = GRAPH_WIDTH - GRAPH_CANVAS_MARGIN;
  const maxY = GRAPH_HEIGHT - GRAPH_CANVAS_MARGIN;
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
      pos.x = clamp(pos.x, GRAPH_CANVAS_MARGIN, maxX);
      pos.y = clamp(pos.y, GRAPH_CANVAS_MARGIN, maxY);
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
        if (dist < GRAPH_MIN_NODE_DISTANCE) {
          const push = (GRAPH_MIN_NODE_DISTANCE - dist) * 0.5;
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

  separateGraphNodes(positions, GRAPH_MIN_NODE_DISTANCE);
  const assigned = assignGraphSlots(nodes, positions, edges, significantEdges);
  for (const pos of assigned) {
    state.graphPositions.set(pos.id, { x: pos.x, y: pos.y });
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

async function loadGraph() {
  const request = ++state.graphRequest;
  const period = state.period;
  const data = await api(`/api/graph?period=${period}&min_games=100`);
  if (request !== state.graphRequest || state.period !== period) return;
  state.graph = data;
  const nodes = data.nodes || [];
  if (state.graphFocus != null && !nodes.some((node) => node.hero_id === state.graphFocus)) {
    state.graphFocus = null;
  }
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
  const roles = node.roles?.length ? node.roles.slice(0, 3).join(", ") : "";
  return `
    <div class="tip-title">#${node.rank} ${esc(node.localized_name)}</div>
    <div class="tip-line">Rating <b>${num(node.rating)}</b> ±${num(node.rating_se)} · ${deltaHtml(node.delta)}</div>
    <div class="tip-line">Pick rate <b>${pickRate}%</b> · Win rate <b>${winRate}%</b></div>
    <div class="tip-line">${num(node.games)} games${roles ? ` · ${esc(roles)}` : ""}</div>
    <div class="tip-hint">Click to focus relationships</div>`;
}

function edgeTooltipHtml(edge, nodeById) {
  const a = nodeById.get(edge.a);
  const b = nodeById.get(edge.b);
  if (!a || !b) return "";
  const joint = edge.kind === "with" ? "with" : "vs";
  const title = edge.kind === "with"
    ? (edge.lift >= 0 ? "Plays well with" : "Plays badly with")
    : "Matchup";
  const observed = Number(edge.observed || 0) * 100;
  const expected = Number(edge.expected || 0) * 100;
  const diff = observed - expected;
  let verdict = "";
  if (edge.kind === "against") {
    const favored = edge.lift >= 0 ? a : b;
    const other = edge.lift >= 0 ? b : a;
    verdict = `<div class="tip-line">${esc(favored.localized_name)} overperforms vs ${esc(other.localized_name)}</div>`;
  }
  return `
    <div class="tip-title">${title}</div>
    <div class="tip-line"><b>${esc(a.localized_name)}</b> ${joint} <b>${esc(b.localized_name)}</b></div>
    <div class="tip-line">${observed.toFixed(1)}% observed · ${expected.toFixed(1)}% expected</div>
    <div class="tip-line">Lift <b class="${diff >= 0 ? "delta-up" : "delta-down"}">${diff >= 0 ? "+" : ""}${diff.toFixed(1)} pp</b> · ${num(edge.games)} games</div>
    <div class="tip-line">z = <b>${Number(edge.z || 0).toFixed(2)}</b> · ${edge.significant
      ? `<span class="delta-up">significant</span>`
      : `<span class="delta-down">not significant</span>`} (FDR 5%)</div>
    ${verdict}`;
}

function renderGraphFocus(node) {
  el.graphReset.hidden = !node;
  if (!node) {
    el.graphFocus.hidden = true;
    el.graphFocus.innerHTML = "";
    return;
  }
  const winRate = (Number(node.win_rate || 0) * 100).toFixed(1);
  const pickRate = (Number(node.pick_rate || 0) * 100).toFixed(2);
  el.graphFocus.hidden = false;
  el.graphFocus.innerHTML = `
    <div class="graph-focus-card">
      ${heroIcon(node.icon, "", node.icon_url)}
      <div class="graph-focus-main">
        <div class="hero-name">${esc(node.localized_name)}</div>
        <div class="hero-sub">#${node.rank} · Rating ${num(node.rating)} ${deltaHtml(node.delta)} · ${winRate}% WR · ${num(node.games)} games</div>
      </div>
      <span class="graph-focus-pick">${pickRate}% pick rate</span>
      <button class="graph-detail-btn" type="button" data-graph-detail="${node.hero_id}">Hero details</button>
    </div>`;
  el.graphFocus.querySelector("[data-graph-detail]")?.addEventListener("click", () => {
    openHero(node.hero_id);
  });
}

function renderGraphRelationships(node, edges, nodeById) {
  if (!node) {
    el.graphRelationships.hidden = true;
    el.graphRelationships.innerHTML = "";
    return;
  }
  const focusId = node.hero_id;
  const items = edges
    .filter((edge) => edge.a === focusId || edge.b === focusId)
    .map((edge) => {
      const isA = edge.a === focusId;
      const otherId = isA ? edge.b : edge.a;
      const sign = edge.kind === "against" && !isA ? -1 : 1;
      return {
        edge,
        other: nodeById.get(otherId),
        lift: edge.lift * sign,
        observed: edge.kind === "against" && !isA ? 1 - edge.observed : edge.observed,
        expected: edge.kind === "against" && !isA ? 1 - edge.expected : edge.expected,
      };
    })
    .filter((item) => item.other);
  const columns = [
    {
      title: "Good with",
      items: items.filter((i) => i.edge.kind === "with" && i.lift > 0).sort((a, b) => b.lift - a.lift),
    },
    {
      title: "Bad with",
      items: items.filter((i) => i.edge.kind === "with" && i.lift < 0).sort((a, b) => a.lift - b.lift),
    },
    {
      title: "Beats",
      items: items.filter((i) => i.edge.kind === "against" && i.lift > 0).sort((a, b) => b.lift - a.lift),
    },
    {
      title: "Loses to",
      items: items.filter((i) => i.edge.kind === "against" && i.lift < 0).sort((a, b) => a.lift - b.lift),
    },
  ];
  const columnHtml = (column) => `
    <div class="counter-col">
      <h3>${column.title}</h3>
      ${column.items.length ? column.items.slice(0, 15).map((item) => {
        const pp = (item.observed - item.expected) * 100;
        return `<div class="counter-row graph-rel-row">
          ${heroIcon(item.other.icon, "small", item.other.icon_url)}
          <span class="name">${esc(item.other.localized_name)}</span>
          <span class="games">${num(item.edge.games)}g</span>
          <span class="rate">${(item.observed * 100).toFixed(1)}%</span>
          <span class="pp ${pp >= 0 ? "delta-up" : "delta-down"}">${pp >= 0 ? "+" : ""}${pp.toFixed(1)}</span>
        </div>`;
      }).join("") : `<p class="muted">No edges above the min-games filter.</p>`}
    </div>`;
  el.graphRelationships.hidden = false;
  el.graphRelationships.innerHTML = `<div class="graph-relations-grid">${columns.map(columnHtml).join("")}</div>`;
}

function renderGraph() {
  const data = state.graph;
  if (!data) return;
  const nodes = data.nodes || [];
  const allEdges = data.edges || [];
  hideGraphTooltip();
  if (!nodes.length) {
    el.graphSummary.innerHTML = `<span>No ratings for this period yet. The collector needs some public ranked matches first.</span>`;
    el.graphCanvas.innerHTML = `<p class="muted chart-empty">No relationship data for this period yet.</p>`;
    renderGraphFocus(null);
    renderGraphRelationships(null, [], new Map());
    return;
  }
  const nodeById = new Map(nodes.map((node) => [node.hero_id, node]));
  const focusId = state.graphFocus != null && nodeById.has(state.graphFocus) ? state.graphFocus : null;
  if (focusId == null) state.graphFocus = null;
  const focusNode = focusId != null ? nodeById.get(focusId) : null;
  const visibleEdges = selectGraphEdges(allEdges, focusId, state.graphKind);
  const neighborIds = new Set();
  if (focusId != null) {
    neighborIds.add(focusId);
    for (const edge of visibleEdges) {
      if (edge.a === focusId) neighborIds.add(edge.b);
      if (edge.b === focusId) neighborIds.add(edge.a);
    }
  }
  const ratings = nodes.map((node) => Number(node.rating || 0));
  const minRating = Math.min(...ratings);
  const maxRating = Math.max(...ratings);
  const maxPick = Math.max(1e-9, ...nodes.map((node) => Number(node.pick_rate || 0)));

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
    if (edge.kind === "against" && edge.lift < 0) {
      from = posB;
      to = posA;
    }
    const dx = to.x - from.x;
    const dy = to.y - from.y;
    const length = Math.hypot(dx, dy) || 1;
    const ux = dx / length;
    const uy = dy / length;
    const startPad = GRAPH_NODE_RADIUS + 4;
    const endPad = GRAPH_NODE_RADIUS + (edge.kind === "against" ? 7 : 4);
    const x1 = (from.x + ux * startPad).toFixed(1);
    const y1 = (from.y + uy * startPad).toFixed(1);
    const x2 = (to.x - ux * endPad).toFixed(1);
    const y2 = (to.y - uy * endPad).toFixed(1);
    const strength = edgeStrength(edge);
    const normalized = strengthSpread > 1e-9
      ? clamp((strength - minStrength) / strengthSpread, 0, 1)
      : 0.5;
    const widthScale = Math.sqrt(normalized);
    const width = 1.4 + 6.2 * widthScale;
    const confidence = Number(edge.confidence) || 0.5;
    const opacity = Math.min(0.95, 0.22 + (confidence * 0.45) + (widthScale * 0.3)).toFixed(2);
    const color = edge.kind === "with"
      ? (edge.lift >= 0 ? "#4ade80" : "#fb7185")
      : "#38bdf8";
    const marker = edge.kind === "against" ? ` marker-end="url(#graph-arrow)"` : "";
    edgeLines.push(`<line class="graph-edge" data-edge="${index}" x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}" stroke="${color}" stroke-width="${width.toFixed(2)}" stroke-opacity="${opacity}"${marker} stroke-linecap="round"/>`);
    hitLines.push(`<line class="graph-edge-hit" data-edge="${index}" x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}" stroke="transparent" stroke-width="${Math.max(16, width + 10).toFixed(1)}"/>`);
  });

  const defs = [];
  const nodeMarkup = [];
  for (const node of nodes) {
    const pos = state.graphPositions.get(node.hero_id) || { x: GRAPH_WIDTH / 2, y: GRAPH_HEIGHT / 2 };
    const classes = ["graph-node"];
    if (focusId != null) {
      if (node.hero_id === focusId) classes.push("focused");
      else if (neighborIds.has(node.hero_id)) classes.push("related");
      else classes.push("dimmed");
    }
    const persistentLabel = focusId != null ? neighborIds.has(node.hero_id) : node.rank <= 12;
    if (persistentLabel) classes.push("show-label");
    const ringColor = ratingColor(Number(node.rating || 1500), minRating, maxRating);
    const pickFraction = clamp(Number(node.pick_rate || 0) / maxPick, 0, 1);
    const circumference = 2 * Math.PI * 24;
    const arc = pickFraction > 0.004
      ? `<circle class="node-pick" cx="0" cy="0" r="24" fill="none" stroke="#fbbf24" stroke-width="2.4" stroke-linecap="round" stroke-dasharray="${(pickFraction * circumference).toFixed(1)} ${circumference.toFixed(1)}" transform="rotate(-90)"/>`
      : "";
    const image = node.icon_url
      ? `<image href="${esc(node.icon_url)}" x="-17" y="-17" width="34" height="34" preserveAspectRatio="xMidYMid slice" clip-path="url(#graph-clip-${node.hero_id})"/>`
      : "";
    defs.push(`<clipPath id="graph-clip-${node.hero_id}"><circle cx="0" cy="0" r="17"/></clipPath>`);
    const label = String(node.localized_name || `#${node.hero_id}`);
    const shortLabel = label.length > 14 ? `${label.slice(0, 13)}…` : label;
    nodeMarkup.push(`<g class="${classes.join(" ")}" data-hero="${node.hero_id}"${persistentLabel ? ` data-label="1"` : ""} transform="translate(${pos.x.toFixed(1)} ${pos.y.toFixed(1)})" tabindex="0" role="button" aria-label="${esc(label)}: rating ${num(node.rating)}">
      <circle class="node-hit" r="27"/>
      <circle class="node-disc" r="19"/>
      ${image}
      <circle class="node-ring" r="19" fill="none" stroke="${ringColor}" stroke-width="3"/>
      <circle class="node-pick-track" r="24"/>
      ${arc}
      <text class="node-label" y="38" text-anchor="middle">${esc(shortLabel)}</text>
    </g>`);
  }

  el.graphCanvas.innerHTML = `<svg class="graph-svg" viewBox="0 0 ${GRAPH_WIDTH} ${GRAPH_HEIGHT}" role="img" aria-label="Hero relationship graph">
    <defs>
      <marker id="graph-arrow" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="14" markerHeight="14" markerUnits="userSpaceOnUse" orient="auto-start-reverse">
        <path d="M0,0 L10,5 L0,10 z" fill="#38bdf8"/>
      </marker>
      ${defs.join("")}
    </defs>
    <rect class="graph-bg" x="0" y="0" width="${GRAPH_WIDTH}" height="${GRAPH_HEIGHT}"/>
    <g class="graph-edges">${edgeLines.join("")}</g>
    <g class="graph-edge-hits">${hitLines.join("")}</g>
    <g class="graph-nodes">${nodeMarkup.join("")}</g>
  </svg>`;

  const periodLabel = state.period[0].toUpperCase() + state.period.slice(1);
  const windowEnd = data.window_end || data.computed_at;
  const windowRange = data.window_start && windowEnd
    ? `<b>${formatTime(data.window_start)}</b> → <b>${formatTime(windowEnd)}</b>`
    : "";
  el.graphSummary.innerHTML = [
    `<span><b>${periodLabel}</b> window${windowRange ? ` · ${windowRange}` : ""}</span>`,
    `<span><b>${nodes.length}</b> heroes · <b>${visibleEdges.length}</b> edges shown</span>`,
    `<span>${focusNode
      ? `Focused on <b>${esc(focusNode.localized_name)}</b> · strongest good and bad edges shown`
      : "Top best and worst edge per hero · click a node to focus"}</span>`,
  ].join("");

  renderGraphFocus(focusNode);
  const relationshipEdges = allEdges.filter((edge) => edge.significant);
  renderGraphRelationships(focusNode, relationshipEdges, nodeById);
  attachGraphEvents(visibleEdges, nodeById);
}

function attachGraphEvents(visibleEdges, nodeById) {
  const edgeElements = [...el.graphCanvas.querySelectorAll(".graph-edge")];
  const hitElements = [...el.graphCanvas.querySelectorAll(".graph-edge-hit")];
  const nodeElements = [...el.graphCanvas.querySelectorAll(".graph-node")];

  el.graphCanvas.querySelector(".graph-bg")?.addEventListener("click", () => {
    if (state.graphFocus != null) {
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
      placeGraphTooltip(event, edgeTooltipHtml(edge, nodeById));
    };
    hit.addEventListener("mouseenter", enter);
    hit.addEventListener("mousemove", (event) => placeGraphTooltip(event, edgeTooltipHtml(edge, nodeById)));
    hit.addEventListener("mouseleave", () => {
      line?.classList.remove("edge-active");
      el.graphTooltip.hidden = true;
    });
  });

  nodeElements.forEach((nodeEl) => {
    const heroId = Number(nodeEl.dataset.hero);
    const node = nodeById.get(heroId);
    if (!node) return;
    const enter = (event) => {
      nodeEl.classList.add("show-label");
      el.graphCanvas.classList.add("node-hovering");
      edgeElements.forEach((line) => {
        const edge = visibleEdges[Number(line.dataset.edge)];
        const incident = edge && (edge.a === heroId || edge.b === heroId);
        line.classList.toggle("edge-active", Boolean(incident));
        line.classList.toggle("edge-dim", !incident);
      });
      placeGraphTooltip(event, nodeTooltipHtml(node));
    };
    nodeEl.addEventListener("mouseenter", enter);
    nodeEl.addEventListener("mousemove", (event) => placeGraphTooltip(event, nodeTooltipHtml(node)));
    nodeEl.addEventListener("mouseleave", () => {
      if (nodeEl.dataset.label !== "1" && !nodeEl.classList.contains("related") && !nodeEl.classList.contains("focused")) {
        nodeEl.classList.remove("show-label");
      }
      hideGraphTooltip();
    });
    const focus = () => {
      state.graphFocus = state.graphFocus === heroId ? null : heroId;
      renderGraph();
    };
    nodeEl.addEventListener("click", (event) => {
      event.stopPropagation();
      focus();
    });
    nodeEl.addEventListener("keydown", (event) => {
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        focus();
      }
    });
  });
}

function renderMeta(data) {
  const patch = data.patch ? `<span>Patch <b>${esc(data.patch)}</b></span>` : "";
  const adv = Number(data.radiant_advantage || 0);
  const windowEnd = data.window_end || data.computed_at;
  const windowRange = data.window_start && windowEnd
    ? `<b>${formatTime(data.window_start)}</b> → <b>${formatTime(windowEnd)}</b>`
    : "";
  const periodLabel = state.period[0].toUpperCase() + state.period.slice(1);
  el.meta.innerHTML = [
    `<span>Computed <b>${formatTime(data.computed_at)}</b></span>`,
    `<span>Sample <b>${num(data.matches)}</b> matches</span>`,
    `<span>Radiant edge <b>${adv >= 0 ? "+" : ""}${adv.toFixed(0)}</b></span>`,
    patch,
  ].filter(Boolean).join("");
  el.summary.innerHTML = [
    `<span><b>${periodLabel}</b> window${windowRange ? ` · ${windowRange}` : ""}</span>`,
    `<span>Ratings from Bradley–Terry over cross-team hero pairs</span>`,
    data.converged === false ? `<span class="delta-down">last fit did not fully converge</span>` : "",
  ].filter(Boolean).join("");
}

function filteredHeroes() {
  const query = state.search.trim().toLowerCase();
  return state.heroes
    .filter((h) => !query
      || h.localized_name.toLowerCase().includes(query)
      || h.name.toLowerCase().includes(query))
    .slice()
    .sort((a, b) => b.rating - a.rating);
}

function renderLeaderboard() {
  const heroes = filteredHeroes();
  if (!heroes.length) {
    el.heroRows.innerHTML = `<tr><td colspan="7" class="muted" style="padding:28px 16px">
      No ratings for this period yet. The collector needs some public ranked matches first.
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
          ${heroIcon(hero.icon, "", hero.icon_url)}
          <div>
            <div class="hero-name">${esc(hero.localized_name || `#${hero.hero_id}`)}</div>
            <div class="hero-sub">${esc(hero.primary_attr || "")}${hero.roles?.length ? ` · ${esc(hero.roles.slice(0, 2).join(", "))}` : ""}</div>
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
      ${heroIcon(hero.icon, "", hero.icon_url)}
      <div>
        <h2>${esc(hero.localized_name || `#${hero.hero_id}`)}</h2>
        <div class="sub">${esc(hero.attack_type || "")} ${hero.primary_attr ? `· ${esc(hero.primary_attr)}` : ""} ${hero.roles?.length ? `· ${esc(hero.roles.join(", "))}` : ""}</div>
      </div>
      <div class="big-rating">
        <div class="rating">${num(hero.rating)}</div>
        <div class="rating-se">±${num(hero.rating_se)} · ${deltaHtml(hero.delta)}</div>
      </div>
    </div>
    <div class="detail-stats">
      <span><b>${num(hero.games)}</b> games</span>
      <span><b>${winRate.toFixed(1)}%</b> win rate</span>
      <span><b>${num(hero.wins)}</b> wins</span>
      <span>${detail.window_start && detail.window_end
        ? `<b>${formatTime(detail.window_start)} → ${formatTime(detail.window_end)}</b> window`
        : `<b>${esc(state.period)}</b> window`}</span>
    </div>
    <h3 class="section">Rating history</h3>
    ${ratingChart(detail.history)}
    ${counterColumns(detail.beats, detail.loses_to)}
  `;
}

function ratingChart(history) {
  if (!history || history.length < 2) {
    return `<p class="muted">Not enough rating history yet.</p>`;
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
  return `<svg class="chart" viewBox="0 0 ${width} ${height}" preserveAspectRatio="none" role="img" aria-label="Rating history">
    <defs>
      <linearGradient id="fill" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stop-color="#5eead4" stop-opacity=".28"/>
        <stop offset="100%" stop-color="#5eead4" stop-opacity="0"/>
      </linearGradient>
    </defs>
    <polygon points="${area}" fill="url(#fill)"/>
    <polyline points="${points}" fill="none" stroke="#5eead4" stroke-width="2.2" stroke-linejoin="round" stroke-linecap="round"/>
  </svg>
  <div class="chart-note">Last ${history.length} snapshots · ${num(min)}–${num(max)} rating</div>`;
}

function counterColumns(beats, losesTo) {
  const column = (title, counters) => `
    <div class="counter-col">
      <h3>${title}</h3>
      ${counters.length ? counters.map((counter) => `
        <div class="counter-row">
          ${heroIcon(counter.icon, "small", counter.icon_url)}
          <span class="name">${esc(counter.localized_name)}</span>
          <span class="games">${num(counter.games)}g</span>
          <span class="rate">${(Number(counter.win_rate) * 100).toFixed(1)}%</span>
        </div>`).join("") : `<p class="muted">Not enough games yet.</p>`}
    </div>`;
  return `<div class="counter-grid">
    ${column("Beats", beats)}
    ${column("Loses to", losesTo)}
  </div>`;
}

function closeModal() {
  el.modal.hidden = true;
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
el.graphReset.addEventListener("click", () => {
  state.graphFocus = null;
  renderGraph();
});
document.querySelectorAll("[data-close]").forEach((node) => {
  node.addEventListener("click", closeModal);
});
document.addEventListener("keydown", (event) => {
  if (event.key !== "Escape") return;
  if (!el.modal.hidden) {
    closeModal();
  } else if (state.view === "graph" && state.graphFocus != null) {
    state.graphFocus = null;
    renderGraph();
  }
});

refresh();
setInterval(() => {
  if (!document.hidden) refresh();
}, 60_000);
document.addEventListener("visibilitychange", () => {
  if (!document.hidden) refresh();
});
