const FIXED_COLORS = {
  advantage: "#4ade80",
  disadvantage: "#fb7185",
  neutral: "#38bdf8",
};

const PALETTES = [
  {
    id: "violet-orange",
    name: "Violet ↔ Orange",
    good: "#c084fc",
    bad: "#fb923c",
    note: "Current app palette. Bright warm/cool contrast on the dark background and clearly separate from the green/red focused matchups.",
    traits: ["Current", "High contrast on dark", "Distinct from red/green"],
  },
  {
    id: "blue-orange",
    name: "Blue ↔ Orange",
    good: "#56b4e9",
    bad: "#e69f00",
    note: "Okabe–Ito colorblind-safe blue/orange pair. Strong accessibility choice, but blue overlaps with the blue unfocused matchup edges unless those are restyled.",
    traits: ["Okabe–Ito", "Colorblind-safe", "May clash with unfocused blue"],
  },
  {
    id: "cyan-magenta",
    name: "Cyan ↔ Magenta",
    good: "#22d3ee",
    bad: "#f472b6",
    note: "Vivid neon pair with high contrast on dark panels. Stays separate from red/green, though cyan can read greenish on thin lines.",
    traits: ["Vivid on dark", "Distinct from red/green", "Cyan near green"],
  },
  {
    id: "purple-gold",
    name: "Purple ↔ Gold",
    good: "#a78bfa",
    bad: "#facc15",
    note: "High-contrast cool/warm pair that reads well on dark backgrounds. Gold is somewhat close to the amber pick-rate arc on hero nodes.",
    traits: ["High contrast", "Distinct from red/green", "Near pick-rate amber"],
  },
  {
    id: "teal-coral",
    name: "Teal ↔ Coral",
    good: "#2dd4bf",
    bad: "#fb923c",
    note: "Warm/cool cinematic pairing. Teal is more accessible than red/green against coral, but can be mistaken for green at a glance.",
    traits: ["Warm/cool", "Moderately accessible", "Teal near green"],
  },
  {
    id: "puor",
    name: "PuOr (ColorBrewer)",
    good: "#7f3c8d",
    bad: "#e66101",
    note: "The classic ColorBrewer PuOr diverging scale. More muted and lower contrast on a dark background than its bright dark-mode variant.",
    traits: ["ColorBrewer", "Muted", "Lower dark-mode contrast"],
  },
];

const HEROES = {
  crystal_maiden: { name: "Crystal Maiden", slug: "crystal_maiden" },
  juggernaut: { name: "Juggernaut", slug: "juggernaut" },
  phantom_assassin: { name: "Phantom Assassin", slug: "phantom_assassin" },
  invoker: { name: "Invoker", slug: "invoker" },
  lion: { name: "Lion", slug: "lion" },
  axe: { name: "Axe", slug: "axe" },
  pudge: { name: "Pudge", slug: "pudge" },
  storm_spirit: { name: "Storm Spirit", slug: "storm_spirit" },
  slark: { name: "Slark", slug: "slark" },
};

const SYNERGY_EDGES = [
  { other: "juggernaut", kind: "good", strength: 0.92, width: 6.4, opacity: 0.92, label: "Good synergy" },
  { other: "phantom_assassin", kind: "good", strength: 0.56, width: 4.2, opacity: 0.72, label: "Good synergy" },
  { other: "invoker", kind: "good", strength: 0.18, width: 2.0, opacity: 0.46, label: "Weak good synergy" },
  { other: "lion", kind: "good", strength: 0.42, width: 3.4, opacity: 0.72, label: "Good synergy" },
  { other: "axe", kind: "bad", strength: 0.62, width: 4.4, opacity: 0.78, label: "Bad synergy" },
  { other: "pudge", kind: "bad", strength: 0.9, width: 6.2, opacity: 0.92, label: "Strong bad synergy" },
  { other: "storm_spirit", kind: "bad", strength: 0.22, width: 2.2, opacity: 0.46, label: "Weak bad synergy" },
  { other: "slark", kind: "bad", strength: 0.48, width: 3.8, opacity: 0.68, label: "Bad synergy" },
];

function heroIconUrl(slug) {
  return `https://cdn.cloudflare.steamstatic.com/apps/dota2/images/dota_react/heroes/${slug}.png`;
}

function createSvgElement(tag, attrs = {}) {
  const element = document.createElementNS("http://www.w3.org/2000/svg", tag);
  for (const [key, value] of Object.entries(attrs)) {
    element.setAttribute(key, String(value));
  }
  return element;
}

function trimLine(from, to, fromPad, toPad) {
  const dx = to.x - from.x;
  const dy = to.y - from.y;
  const length = Math.hypot(dx, dy) || 1;
  const ux = dx / length;
  const uy = dy / length;
  return {
    x1: from.x + ux * fromPad,
    y1: from.y + uy * fromPad,
    x2: to.x - ux * toPad,
    y2: to.y - uy * toPad,
  };
}

function drawHeroNode(group, hero, position, radius, isCenter, clipId) {
  const node = createSvgElement("g", {
    class: isCenter ? "demo-node demo-node-center" : "demo-node",
    transform: `translate(${position.x} ${position.y})`,
  });
  node.appendChild(createSvgElement("circle", { class: "demo-node-disc", r: radius }));
  // Clip paths are added to defs by the caller via the returned clip definition.
  const image = createSvgElement("image", {
    href: heroIconUrl(hero.slug),
    x: -radius + 3,
    y: -radius + 3,
    width: (radius - 3) * 2,
    height: (radius - 3) * 2,
    preserveAspectRatio: "xMidYMid slice",
    "clip-path": `url(#${clipId})`,
  });
  node.appendChild(image);
  const label = createSvgElement("text", {
    class: "demo-node-label",
    y: radius + 17,
  });
  label.textContent = hero.name;
  node.appendChild(label);
  group.appendChild(node);
  return createSvgElement("clipPath", { id: clipId });
}

function renderGraph() {
  const container = document.getElementById("demo-graph");
  const width = 780;
  const height = 470;
  const center = { x: width / 2, y: 230 };
  const svg = createSvgElement("svg", {
    viewBox: `0 0 ${width} ${height}`,
    role: "img",
    "aria-label": "Demo hero relationship graph with good and bad synergy edges",
  });
  const defs = createSvgElement("defs");
  const clipDefinitions = [];

  const neighbors = SYNERGY_EDGES.map((edge, index) => {
    const angle = (-90 + index * 45) * (Math.PI / 180);
    return {
      ...edge,
      position: {
        x: center.x + Math.cos(angle) * 280,
        y: center.y + Math.sin(angle) * 162,
      },
    };
  });

  const edgeLayer = createSvgElement("g");
  for (const edge of neighbors) {
    const line = trimLine(center, edge.position, 39, 31);
    const visible = createSvgElement("line", {
      class: `demo-edge synergy-${edge.kind}`,
      ...line,
      "stroke-width": edge.width,
      "stroke-opacity": edge.opacity,
    });
    const title = createSvgElement("title");
    title.textContent = `Crystal Maiden — ${HEROES[edge.other].name}: ${edge.label} (+${Math.round(edge.strength * 100)}%)`;
    visible.appendChild(title);
    edgeLayer.appendChild(visible);
  }
  svg.appendChild(edgeLayer);

  neighbors.forEach((edge, index) => {
    const clip = drawHeroNode(edgeLayer, HEROES[edge.other], edge.position, 26, false, `graph-hero-clip-${index + 1}`);
    clip.appendChild(createSvgElement("circle", { r: 23 }));
    clipDefinitions.push(clip);
  });
  const centerClip = drawHeroNode(edgeLayer, HEROES.crystal_maiden, center, 34, true, "graph-hero-clip-0");
  centerClip.appendChild(createSvgElement("circle", { r: 31 }));
  clipDefinitions.push(centerClip);

  for (const clip of clipDefinitions) defs.appendChild(clip);
  svg.insertBefore(defs, svg.firstChild);
  container.replaceChildren(svg);
}

function renderMatchupSample() {
  const container = document.getElementById("matchup-sample");
  const width = 540;
  const height = 190;
  const center = { x: 130, y: 95 };
  const ahead = { x: 410, y: 48 };
  const behind = { x: 410, y: 142 };
  const svg = createSvgElement("svg", {
    viewBox: `0 0 ${width} ${height}`,
    role: "img",
    "aria-label": "Focused matchup sample with green advantage and red disadvantage arrows",
  });
  const defs = createSvgElement("defs");
  for (const [id, className] of [["demo-arrow-adv", "arrow-adv"], ["demo-arrow-dis", "arrow-dis"]]) {
    const marker = createSvgElement("marker", {
      id,
      viewBox: "0 0 10 10",
      refX: 0,
      refY: 5,
      markerWidth: 13,
      markerHeight: 13,
      markerUnits: "userSpaceOnUse",
      orient: "auto-start-reverse",
    });
    marker.appendChild(createSvgElement("path", { d: "M0,0 L10,5 L0,10 z", class: className }));
    defs.appendChild(marker);
  }
  svg.appendChild(defs);

  const edgeLayer = createSvgElement("g");
  const advanceLine = trimLine(center, ahead, 38, 42);
  edgeLayer.appendChild(createSvgElement("line", {
    class: "demo-edge matchup-advantage",
    ...advanceLine,
    "stroke-width": 4.2,
    "stroke-opacity": 0.9,
    "marker-end": "url(#demo-arrow-adv)",
  }));
  const behindLine = trimLine(behind, center, 42, 38);
  edgeLayer.appendChild(createSvgElement("line", {
    class: "demo-edge matchup-disadvantage",
    ...behindLine,
    "stroke-width": 4.2,
    "stroke-opacity": 0.9,
    "marker-end": "url(#demo-arrow-dis)",
  }));
  svg.appendChild(edgeLayer);

  const clipDefinitions = [];
  const contextHeroes = [
    { hero: HEROES.crystal_maiden, pos: center, radius: 33, center: true, index: 0 },
    { hero: HEROES.pudge, pos: ahead, radius: 26, center: false, index: 1 },
    { hero: HEROES.slark, pos: behind, radius: 26, center: false, index: 2 },
  ];
  for (const entry of contextHeroes) {
    const clip = drawHeroNode(edgeLayer, entry.hero, entry.pos, entry.radius, entry.center, `matchup-hero-clip-${entry.index}`);
    clip.appendChild(createSvgElement("circle", { r: entry.radius - 3 }));
    clipDefinitions.push(clip);
  }
  for (const clip of clipDefinitions) defs.appendChild(clip);
  container.replaceChildren(svg);
}

function renderPaletteOptions(selectedId, onSelect) {
  const container = document.getElementById("palette-options");
  container.replaceChildren();
  for (const palette of PALETTES) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "palette-option";
    button.dataset.id = palette.id;
    button.setAttribute("role", "radio");
    button.setAttribute("aria-checked", String(palette.id === selectedId));
    button.classList.toggle("active", palette.id === selectedId);
    const swatches = document.createElement("span");
    swatches.className = "option-swatches";
    for (const color of [palette.good, palette.bad]) {
      const swatch = document.createElement("i");
      swatch.style.background = color;
      swatches.appendChild(swatch);
    }
    const copy = document.createElement("span");
    copy.className = "option-copy";
    const name = document.createElement("strong");
    name.textContent = palette.name;
    const hex = document.createElement("small");
    hex.textContent = `${palette.good} / ${palette.bad}`;
    copy.append(name, hex);
    button.append(swatches, copy);
    button.addEventListener("click", () => onSelect(palette.id));
    container.appendChild(button);
  }
}

function renderPaletteStrip(selectedId) {
  const container = document.getElementById("palette-strip");
  container.replaceChildren();
  for (const palette of PALETTES) {
    const item = document.createElement("div");
    item.className = "strip-item";
    item.classList.toggle("active", palette.id === selectedId);
    const pair = document.createElement("span");
    pair.className = "swatch-pair";
    for (const color of [palette.good, palette.bad]) {
      const swatch = document.createElement("i");
      swatch.style.background = color;
      pair.appendChild(swatch);
    }
    const label = document.createElement("span");
    const strong = document.createElement("strong");
    strong.textContent = palette.name;
    const hex = document.createElement("span");
    hex.textContent = `${palette.good} / ${palette.bad}`;
    label.append(strong, hex);
    item.append(pair, label);
    item.addEventListener("click", () => selectPalette(palette.id));
    container.appendChild(item);
  }
}

function renderPaletteInfo(palette) {
  const info = document.getElementById("palette-info");
  info.replaceChildren();
  const heading = document.createElement("h3");
  heading.textContent = palette.name;
  const note = document.createElement("p");
  note.textContent = palette.note;
  const list = document.createElement("dl");
  const rows = [
    ["Good synergy", palette.good],
    ["Bad synergy", palette.bad],
  ];
  for (const [label, value] of rows) {
    const dt = document.createElement("dt");
    dt.textContent = label;
    const dd = document.createElement("dd");
    dd.textContent = value;
    list.append(dt, dd);
  }
  const traits = document.createElement("div");
  traits.className = "trait-list";
  for (const trait of palette.traits) {
    const tag = document.createElement("span");
    tag.className = "trait";
    tag.textContent = trait;
    traits.appendChild(tag);
  }
  info.append(heading, note, list, traits);
}

let selectedPaletteId = PALETTES[0].id;

function selectPalette(id) {
  const palette = PALETTES.find((candidate) => candidate.id === id) || PALETTES[0];
  selectedPaletteId = palette.id;
  document.documentElement.style.setProperty("--synergy-good", palette.good);
  document.documentElement.style.setProperty("--synergy-bad", palette.bad);
  document.getElementById("legend-good-swatch").style.background = palette.good;
  document.getElementById("legend-bad-swatch").style.background = palette.bad;
  document.getElementById("selected-palette-label").textContent = `${palette.name} · ${palette.good} / ${palette.bad}`;
  renderPaletteInfo(palette);
  renderPaletteOptions(selectedPaletteId, selectPalette);
  renderPaletteStrip(selectedPaletteId);
}

renderGraph();
renderMatchupSample();
selectPalette(selectedPaletteId);
