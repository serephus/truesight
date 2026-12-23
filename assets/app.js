const state = {
  view: "strength",
  period: "day",
  heroes: [],
  statsHeroId: null,
  search: "",
  loading: false,
  lastFocused: null,
};

const $ = (id) => document.getElementById(id);

const el = {
  meta: $("meta"),
  error: $("error"),
  summary: $("summary"),
  strengthView: $("view-strength"),
  trendingView: $("view-trending"),
  trendingPeriod: $("trending-period"),
  trendingSummary: $("trending-summary"),
  trendingCards: $("trending-cards"),
  statsView: $("view-stats"),
  statsSummary: $("stats-summary"),
  chartTotalGames: $("chart-total-games"),
  chartAvgDuration: $("chart-avg-duration"),
  chartGameModes: $("chart-game-modes"),
  gameModeLegend: $("game-mode-legend"),
  gameModeBreakdown: $("game-mode-breakdown"),
  statHero: $("stat-hero"),
  chartHeroPick: $("chart-hero-pick"),
  chartHeroWin: $("chart-hero-win"),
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

async function loadTrending() {
  const data = await api(`/api/trending?period=${state.period}&limit=5`);
  renderTrending(data);
}

function lineChart(hours, series, options = {}) {
  const width = 760;
  const height = 220;
  const pad = { left: 54, right: 16, top: 14, bottom: 28 };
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
  const x = (index) => pad.left + (hours.length === 1 ? plotW / 2 : (index / (hours.length - 1)) * plotW);
  const y = (value) => pad.top + (1 - (value - min) / (max - min)) * plotH;
  const fmt = options.format || ((v) => num(v, 1));
  const grid = [0, 0.5, 1].map((f) => {
    const value = min + (max - min) * (1 - f);
    const yy = pad.top + plotH * f;
    return `<line x1="${pad.left}" y1="${yy}" x2="${width - pad.right}" y2="${yy}" class="chart-grid"/>
      <text x="${pad.left - 8}" y="${yy + 4}" text-anchor="end" class="chart-label">${esc(fmt(value))}</text>`;
  }).join("");
  const paths = series.map((s) => {
    const segments = [];
    let current = [];
    s.values.forEach((value, index) => {
      if (Number.isFinite(value)) {
        current.push(`${x(index).toFixed(1)},${y(value).toFixed(1)}`);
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
  el.statsSummary.innerHTML = [
    windowRange,
    `<span><b>${interval === "day" ? "Daily" : "Hourly"}</b> buckets</span>`,
    `<span>Total games <b>${num(data.total_games)}</b></span>`,
    `<span>Ranked All Pick <b>${num(data.ranked_ap_matches)}</b></span>`,
    `<span>Average duration <b>${avg}</b></span>`,
  ].filter(Boolean).join("");

  const hours = (data.buckets || []).map((point) => point.start);
  const points = data.buckets || [];
  el.chartTotalGames.innerHTML = lineChart(hours, [{
    values: points.map((point) => point.total_games),
    color: SERIES_COLORS[0],
  }], { zeroBaseline: true, format: (v) => num(v), interval, label: "total games" });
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
    el.chartHeroPick.innerHTML = `<p class="muted chart-empty">No hero picks for this period yet.</p>`;
    el.chartHeroWin.innerHTML = `<p class="muted chart-empty">No hero picks for this period yet.</p>`;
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
  el.chartHeroPick.innerHTML = lineChart(hours, [{
    values: points.map((point) => point.pick_rate * 100),
    color: SERIES_COLORS[0],
  }], { zeroBaseline: true, format: (v) => `${v.toFixed(1)}%`, interval, label: "hero pick rate" });
  el.chartHeroWin.innerHTML = lineChart(hours, [{
    values: points.map((point) => point.win_rate == null ? null : point.win_rate * 100),
    color: SERIES_COLORS[3],
  }], { zeroBaseline: true, format: (v) => `${v.toFixed(1)}%`, interval, label: "hero win rate" });
}

function periodLabel() {
  if (state.period === "week") return "this week";
  if (state.period === "month") return "this month";
  return "today";
}

function renderTrending(data) {
  el.trendingPeriod.textContent = periodLabel();
  const windowEnd = data.window_end || data.computed_at;
  const windowRange = data.window_start && windowEnd
    ? `<span>Window <b>${formatTime(data.window_start)}</b> → <b>${formatTime(windowEnd)}</b></span>`
    : "";
  const patch = data.patch ? `<span>Patch <b>${esc(data.patch)}</b></span>` : "";
  const refresh = state.period === "week"
    ? "once per week"
    : state.period === "month" ? "once per month" : "once per day";
  el.trendingSummary.innerHTML = [
    `<span>Updated <b>${formatTime(data.computed_at)}</b></span>`,
    windowRange,
    patch,
    `<span>Refreshes <b>${refresh}</b></span>`,
  ].filter(Boolean).join("");
  const heroes = data.heroes || [];
  if (!heroes.length) {
    el.trendingCards.innerHTML = `<p class="muted trending-empty">No rising heroes for this period yet.</p>`;
    return;
  }
  el.trendingCards.innerHTML = heroes.map((hero) => {
    const winRate = Math.max(0, Math.min(1, Number(hero.win_rate || 0)));
    return `<button class="trend-card" type="button" data-hero="${hero.hero_id}">
      ${heroIcon(hero.icon, "", hero.icon_url)}
      <span class="trend-body">
        <span class="trend-name">${esc(hero.localized_name || `#${hero.hero_id}`)}</span>
        <span class="trend-sub">${num(hero.rating)} rating · ${(winRate * 100).toFixed(1)}% WR</span>
      </span>
      <span class="trend-delta delta-up">+${num(hero.delta)}</span>
    </button>`;
  }).join("");
  el.trendingCards.querySelectorAll("button[data-hero]").forEach((card) => {
    card.addEventListener("click", () => openHero(Number(card.dataset.hero)));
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
  loadTrending().catch(showError);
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
  el.trendingView.hidden = view !== "trending";
  el.statsView.hidden = view !== "stats";
  el.search.hidden = view !== "strength";
  updatePeriodTabs();
  if (view === "stats" && state.period === "week") {
    setPeriod("day");
    return;
  }
  closeModal();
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
document.querySelectorAll("[data-close]").forEach((node) => {
  node.addEventListener("click", closeModal);
});
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape") closeModal();
});

refresh();
setInterval(() => {
  if (!document.hidden) refresh();
}, 60_000);
document.addEventListener("visibilitychange", () => {
  if (!document.hidden) refresh();
});
