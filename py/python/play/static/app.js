"use strict";
// PTCG vs bot: plain JS front end for py/python/play/server.py (no build step).

const $ = (id) => document.getElementById(id);
const TYPE = { Grass: "G", Fire: "R", Water: "W", Lightning: "L", Psychic: "P", Fighting: "F", Darkness: "D", Metal: "M", Dragon: "N", Colorless: "C" };
const GROUPS = [
  ["Choose", ["pick", "pick_slot", "pick_opt", "stop_pick", "promote"]],
  ["Setup", ["setup_active", "setup_bench", "setup_done"]],
  ["Attack", ["attack"]],
  ["Abilities", ["ability", "stadium_act"]],
  ["Play from hand", ["play_basic", "trainer", "other"]],
  ["Evolve", ["evolve"]],
  ["Attach", ["attach"]],
  ["Retreat", ["retreat"]],
  ["End turn", ["end_turn"]],
];

const S = { info: null, decks: [], cards: [], game: null, state: null, sel: null, useImages: true, busy: false, lastTurn: null };

function esc(s) { return String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c])); }
function el(tag, cls, html) { const e = document.createElement(tag); if (cls) e.className = cls; if (html !== undefined) e.innerHTML = html; return e; }
function pip(t, small) { const l = TYPE[t] || "?"; return `<span class="pip${small ? " small" : ""}" style="background:var(--${l})" title="${esc(t)}">${l}</span>`; }
function cost(c) { return (c || []).map((t) => pip(t, true)).join(""); }
function card(id) { return S.cards[id] || { name: "?", kind: "?" }; }
function img(id, cls) {
  const c = card(id);
  if (!S.useImages || !c.image) return "";
  return `<img class="${cls || ""}" src="${esc(c.image)}" alt="" loading="lazy" onerror="this.remove()">`;
}

async function api(path, body) {
  const opt = body === undefined ? {} : { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) };
  const r = await fetch(path, opt);
  const j = await r.json();
  if (!r.ok) throw new Error(j.error || r.statusText);
  return j;
}

// ------------------------------------------------------------------ new game dialog
function fillArch(sel) {
  sel.innerHTML = `<option value="random">Random (any deck)</option>` + S.info.archetypes.map(([a, n]) => `<option value="${esc(a)}">${esc(a)} (${n})</option>`).join("");
}
function fillDecks(archSel, deckSel) {
  const a = archSel.value;
  const ds = a === "random" ? [] : S.decks.filter((d) => d.archetype === a);
  deckSel.innerHTML = `<option value="random">${a === "random" ? "-" : "Random list of this archetype"}</option>` + ds.map((d) => `<option value="${esc(d.id)}">${esc(d.event)} #${esc(d.place)} ${esc(d.archetype)}</option>`).join("");
}
function openNew() {
  $("newDlg").classList.remove("hidden");
}
function updSims() {
  const k = $("botKind").value;
  $("simsLbl").classList.toggle("hidden", !(k === "search" || k === "mcts"));
}
async function startGame() {
  const body = {
    you_arch: $("youArch").value, you_deck: $("youDeck").value,
    bot_arch: $("botArch").value, bot_deck: $("botDeck").value,
    bot: $("botKind").value, sims: +$("sims").value || 128,
    first: $("first").value, seed: $("seed").value.trim() === "" ? null : +$("seed").value,
    show_value: $("showValue").checked,
  };
  S.useImages = $("useImages").checked;
  try { localStorage.setItem("ptcg_play_opts", JSON.stringify({ ...body, seed: null, images: S.useImages })); } catch (e) {}
  $("newDlg").classList.add("hidden");
  $("overDlg").classList.add("hidden");
  $("log").innerHTML = "";
  S.lastTurn = null;
  S.sel = null;
  await run(() => api("/api/new", body), true);
}

// ------------------------------------------------------------------ actions
async function run(fn, reset) {
  if (S.busy) return;
  S.busy = true;
  const t = setTimeout(() => $("busy").classList.remove("hidden"), 150);
  document.querySelectorAll(".abtn").forEach((b) => (b.disabled = true));
  try {
    const st = await fn();
    applyState(st, reset);
  } catch (e) {
    $("prompt").innerHTML = `<span class="err">${esc(e.message)}</span>`;
    document.querySelectorAll(".abtn").forEach((b) => (b.disabled = false));
  } finally {
    clearTimeout(t);
    $("busy").classList.add("hidden");
    S.busy = false;
  }
}
function act(i) { run(() => api("/api/act", { game: S.game, action: i })); }

function applyState(st, reset) {
  S.game = st.game;
  S.state = st;
  appendLog(st.log);
  render();
  if (st.over && st.final) {
    $("overTitle").textContent = st.final.result;
    $("overReason").textContent = `Reason: ${st.final.reason_text} (turn ${st.final.turn}).`;
    $("overDlg").classList.remove("hidden");
  }
}

// ------------------------------------------------------------------ rendering
function render() {
  const st = S.state;
  if (!st) return;
  const v = st.view;
  const inf = st.info;
  $("btnResign").disabled = st.over;
  const turnTxt = v.phase === "setup" ? "Setup" : `Turn ${v.turn}`;
  const whose = st.over ? "<b>Game over</b>" : v.you_act ? "<b>Your move</b>" : "Bot's move";
  $("status").innerHTML = `${turnTxt} · ${whose} · You: ${esc(inf.you_deck.archetype)} vs Bot: ${esc(inf.bot_deck.archetype)} (${esc(inf.bot_name)}${inf.bot === "search" ? ", " + inf.sims + " sims" : ""})`;
  if (st.bot_win !== null && st.bot_win !== undefined) {
    $("meter").classList.remove("hidden");
    $("meterFill").style.width = `${Math.round(st.bot_win * 100)}%`;
    $("meterTxt").textContent = `${Math.round(st.bot_win * 100)}%`;
  } else $("meter").classList.add("hidden");

  renderSide($("oppSide"), v.opp, false, v);
  renderSide($("youSide"), v.you, true, v);
  renderMid(v);
  renderHand(v);
  renderPrompt(v, st);
  renderActions(v);
}

function monHtml(p, mine, v) {
  if (p.face_down) return `<div class="facedown">face down</div>`;
  const c = p.card;
  const pct = p.hp ? Math.max(0, p.hp_left / p.hp) : 0;
  const cls = pct > 0.6 ? "" : pct > 0.3 ? "mid" : "low";
  const energy = (p.energy || []).map((e) => {
    const m = card(e.id);
    const mt = /^(?:Basic )?(\w+) Energy$/.exec(m.name || "");
    const t = m.kind === "Energy" && mt && TYPE[mt[1]] ? mt[1] : null;
    return t ? pip(t) : `<span class="pip" style="background:#666" title="${esc(e.name)}">${m.kind === "Energy" ? "★" : esc(e.name[0])}</span>`;
  }).join("");
  const tags = [
    ...(p.tools || []).map((t) => `<span class="tag tool" title="Tool">${esc(t.name)}</span>`),
    ...(p.status || []).map((s) => `<span class="tag cond">${esc(s)}</span>`),
    ...(p.flags || []).map((s) => `<span class="tag flag">${esc(s)}</span>`),
    p.ability ? `<span class="tag" title="Ability${p.ability.used ? " (used this turn)" : ""}">◆ ${esc(p.ability.name)}${p.ability.usable ? " ✓" : ""}</span>` : "",
  ].join("");
  const atks = (p.attacks || []).map((a) => `<div class="${a.usable || (a.missing === 0 && !mine) ? "ok" : ""}">${cost(a.cost)} <span>${esc(a.name)}</span><span class="dmg">${a.damage || ""}</span></div>`).join("");
  const stage = p.stage === 0 ? "Basic" : `Stage ${p.stage}`;
  return `<div class="nm"><span>${esc(c.name)}</span><span class="st">${stage}${p.prizes > 1 ? " · " + p.prizes + "P" : ""}</span></div>
    ${p.active ? img(c.id, "img") : ""}
    <div class="hpbar"><div class="${cls}" style="width:${pct * 100}%"></div></div>
    <div class="hpt"><span>${p.hp_left}/${p.hp} HP</span><span>${p.retreat === null ? "no retreat" : "retreat " + p.retreat}</span></div>
    <div class="pips">${energy}</div><div class="tags">${tags}</div>${p.active ? `<div class="atks">${atks}</div>` : ""}`;
}

function renderSide(box, pl, mine, v) {
  box.innerHTML = "";
  const info = el("div", "info");
  const taken = 6 - pl.prizes_left;
  const pz = `<span class="prizes" title="Prizes left">${"<i></i>".repeat(Math.max(0, pl.prizes_left))}${"<i class='taken'></i>".repeat(Math.max(0, taken))}</span>`;
  const chips = [
    `<span class="chip"><b>${mine ? "You" : "Bot"}</b>${pl.went_first ? " · went first" : ""}</span>`,
    `<span class="chip">Prizes ${pl.prizes_left} ${pz}</span>`,
    `<span class="chip">Deck <b>${pl.deck_count}</b></span>`,
    mine ? "" : `<span class="chip">Hand <b>${pl.hand_count}</b>${pl.hand_known.length ? " · known: " + pl.hand_known.map((c) => esc(c.name)).join(", ") : ""}</span>`,
    `<span class="chip click" data-zone="discard">Discard <b>${pl.discard.length}</b></span>`,
    pl.supporter_played ? `<span class="chip">Supporter: ${esc(pl.supporter_card ? pl.supporter_card.name : "played")}</span>` : "",
    pl.energy_attached ? `<span class="chip">Energy attached</span>` : "",
    pl.retreated ? `<span class="chip">Retreated</span>` : "",
    pl.item_locked ? `<span class="chip">Item-locked</span>` : "",
    pl.prizes_known.length ? `<span class="chip">Known prizes: ${pl.prizes_known.map((p) => esc(p.card.name)).join(", ")}</span>` : "",
    pl.deck_known.length ? `<span class="chip">Known deck: ${pl.deck_known.map((p) => `#${p.from_top + 1} ${esc(p.card.name)}`).join(", ")}</span>` : "",
  ];
  info.innerHTML = chips.join("");
  info.querySelector("[data-zone=discard]").onclick = () => showZone(`${mine ? "Your" : "Bot's"} discard pile`, pl.discard);
  box.appendChild(info);

  const actRow = el("div", "activeRow");
  const benchRow = el("div", "benchRow");
  const mons = pl.pokemon || [];
  const act = mons.find((p) => p.active);
  if (act) actRow.appendChild(monEl(act, mine, v));
  else actRow.appendChild(el("div", "empty", pl.need_active ? "No Active Pokémon (must promote)" : "No Active Pokémon"));
  mons.filter((p) => !p.active).forEach((p) => benchRow.appendChild(monEl(p, mine, v)));
  if (!mons.filter((p) => !p.active).length) benchRow.appendChild(el("div", "empty", "Bench empty"));
  box.appendChild(actRow);
  box.appendChild(benchRow);
}

function monEl(p, mine, v) {
  const d = el("div", "mon" + (p.active ? " active" : ""), monHtml(p, mine, v));
  if (!p.face_down) d.onclick = () => showCard(p.card.id, p);
  // highlight actions that name this Pokémon
  d.onmouseenter = () => highlight(p.card ? p.card.name : null);
  d.onmouseleave = () => highlight(S.sel ? card(S.sel).name : null);
  return d;
}

function renderMid(v) {
  const m = $("midRow");
  m.innerHTML = "";
  if (v.stadium) {
    const s = el("div", "stadium", `Stadium: <b>${esc(v.stadium.card.name)}</b> <span class="muted">(${v.stadium.yours ? "yours" : "bot's"})</span>`);
    s.onclick = () => showCard(v.stadium.card.id);
    m.appendChild(s);
  }
  for (const [k, lbl] of [["in_flight", "Being played"], ["pending", "Waiting to attach"], ["attacking", "Attacking"]]) {
    if (v[k]) {
      const s = el("div", "chip click", `${lbl}: <b>${esc(v[k].name)}</b>`);
      s.onclick = () => showCard(v[k].id);
      m.appendChild(s);
    }
  }
}

function renderHand(v) {
  const h = $("hand");
  h.innerHTML = "";
  const hand = v.you.hand || [];
  $("handCount").textContent = `(${hand.length})`;
  const texts = (v.actions || []).map((a) => a.text);
  hand.forEach((c) => {
    const m = card(c.id);
    const playable = texts.some((t) => t.includes(c.name));
    const d = el("div", `hc ${m.kind}${playable ? " playable" : ""}${S.sel === c.id ? " sel" : ""}`,
      `<span class="k">${esc(m.kind === "Pokemon" ? (m.stage === 0 ? "Basic" : "Stage " + m.stage) : m.kind)}</span>${img(c.id)}<b>${esc(c.name)}</b>`);
    d.onclick = () => { S.sel = S.sel === c.id ? null : c.id; showCard(c.id); renderHand(v); highlight(S.sel ? c.name : null); };
    h.appendChild(d);
  });
}

function renderPrompt(v, st) {
  const p = $("prompt");
  if (st.over) { p.className = "prompt"; p.textContent = `${st.final.result}: ${st.final.reason_text}.`; }
  else { p.className = "prompt" + (v.you_act ? "" : " wait"); p.textContent = v.prompt.text; }
  const lk = $("looking");
  const parts = [];
  if (v.looking_at) parts.push([`Looking at ${v.looking_at.zone}`, v.looking_at.cards]);
  if (v.held) parts.push([`Held (${v.held.owner_you ? "yours" : "bot's"})`, v.held.cards]);
  if (!parts.length) { lk.classList.add("hidden"); return; }
  lk.classList.remove("hidden");
  lk.innerHTML = "";
  for (const [t, cs] of parts) {
    lk.appendChild(el("div", "lbl", esc(t) + ` (${cs.length})`));
    const w = el("div", "cards");
    cs.forEach((c) => { const b = el("span", "mini", esc(c.name)); b.onclick = () => showCard(c.id); w.appendChild(b); });
    lk.appendChild(w);
  }
}

function renderActions(v) {
  const box = $("actions");
  box.innerHTML = "";
  const acts = v.actions || [];
  if (!acts.length) {
    if (!S.state.over) box.appendChild(el("div", "muted", "Waiting…"));
    return;
  }
  const used = new Set();
  for (const [name, verbs] of GROUPS) {
    const as = acts.filter((a) => verbs.includes(a.verb));
    if (!as.length) continue;
    const g = el("div", "agrp");
    g.appendChild(el("div", "lbl", name));
    as.forEach((a) => {
      used.add(a.i);
      const b = el("button", `abtn ${a.verb}`, esc(cap(a.text)));
      b.onclick = () => act(a.i);
      b.dataset.text = a.text;
      g.appendChild(b);
    });
    box.appendChild(g);
  }
  const rest = acts.filter((a) => !used.has(a.i));
  if (rest.length) {
    const g = el("div", "agrp");
    g.appendChild(el("div", "lbl", "Other"));
    rest.forEach((a) => { const b = el("button", "abtn", esc(cap(a.text))); b.onclick = () => act(a.i); b.dataset.text = a.text; g.appendChild(b); });
    box.appendChild(g);
  }
  if (v.n_legal > acts.length) box.appendChild(el("div", "muted small", `${v.n_legal - acts.length} more legal action(s) are beyond the network's action limit and not offered.`));
  highlight(S.sel ? card(S.sel).name : null);
}
function cap(s) { return s ? s[0].toUpperCase() + s.slice(1) : s; }

function highlight(name) {
  document.querySelectorAll(".abtn").forEach((b) => {
    const on = !!name && (b.dataset.text || "").includes(name);
    b.classList.toggle("hl", on);
  });
}

// ------------------------------------------------------------------ detail / zones
function showZone(title, cs) {
  const d = $("detail");
  const counts = {};
  cs.forEach((c) => { const k = c.id; counts[k] = counts[k] || { c, n: 0 }; counts[k].n++; });
  d.innerHTML = `<h3>${esc(title)}</h3><div class="sub">${cs.length} card(s)</div>`;
  const w = el("div", "cards");
  Object.values(counts).sort((a, b) => a.c.name.localeCompare(b.c.name)).forEach(({ c, n }) => {
    const b = el("span", "mini", `${n}× ${esc(c.name)}`);
    b.style.display = "inline-block"; b.style.margin = "2px";
    b.onclick = () => showCard(c.id);
    w.appendChild(b);
  });
  d.appendChild(w);
}

function showCard(id, inPlay) {
  const c = card(id);
  const t = c.text || {};
  const d = $("detail");
  let h = `${S.useImages && c.image ? `<img src="${esc(c.image)}" alt="" onerror="this.remove()">` : ""}<h3>${esc(c.name)}</h3>`;
  const sub = [t.supertype || c.kind, ...(t.subtypes || [])].filter(Boolean).join(" · ");
  h += `<div class="sub">${esc(sub)}${c.kind === "Pokemon" ? ` · ${pip(c.type, true)} ${c.hp} HP` : ""}${t.evolvesFrom ? ` · evolves from ${esc(t.evolvesFrom)}` : ""} · <span title="printing">${esc(c.key)}</span></div>`;
  if (inPlay) {
    h += `<p class="muted">In play: ${inPlay.hp_left}/${inPlay.hp} HP, ${inPlay.damage} damage${inPlay.energy.length ? ", energy: " + inPlay.energy.map((e) => esc(e.name)).join(", ") : ""}${inPlay.tools.length ? ", tools: " + inPlay.tools.map((e) => esc(e.name)).join(", ") : ""}${inPlay.under.length ? ", evolved from " + inPlay.under.map((e) => esc(e.name)).join(" → ") : ""}.</p>`;
  }
  for (const a of t.abilities || []) h += `<div class="ab"><b>${esc(a.type || "Ability")}: ${esc(a.name)}</b><p>${esc(a.text)}</p></div>`;
  const atks = t.attacks && t.attacks.length ? t.attacks : (c.attacks || []).map((a) => ({ name: a.name, cost: a.cost, damage: a.damage || "", text: "" }));
  for (const a of atks) {
    const live = inPlay && (inPlay.attacks || []).find((x) => x.name === a.name);
    h += `<div class="at"><div class="h">${cost(a.cost)} ${esc(a.name)}<span class="dmg">${esc(a.damage)}</span></div>${a.text ? `<p>${esc(a.text)}</p>` : ""}${live && live.missing > 0 ? `<p class="muted small">needs ${live.missing} more energy</p>` : ""}</div>`;
  }
  for (const r of t.rules || []) h += `<p>${esc(r)}</p>`;
  if (c.kind === "Pokemon") {
    const wk = (t.weaknesses || []).map((w) => `${esc(w.type)} ${esc(w.value)}`).join(", ") || (c.weakness ? esc(c.weakness) : "none");
    const rs = (t.resistances || []).map((w) => `${esc(w.type)} ${esc(w.value)}`).join(", ") || (c.resistance ? esc(c.resistance) : "none");
    h += `<p class="muted small">Weakness: ${wk} · Resistance: ${rs} · Retreat: ${c.retreat}${c.prizes > 1 ? ` · gives ${c.prizes} Prizes` : ""}</p>`;
  }
  if (!c.text) h += `<p class="muted small">(no printed text in the card data)</p>`;
  d.innerHTML = h;
}

// ------------------------------------------------------------------ log
function appendLog(entries) {
  const box = $("log");
  for (const e of entries || []) {
    if (e.turn !== null && e.turn !== undefined && e.turn !== S.lastTurn) {
      S.lastTurn = e.turn;
      box.appendChild(el("div", "turn", e.turn === 0 ? "— setup —" : `— turn ${e.turn} —`));
    }
    const who = e.who === "you" ? "You" : e.who === "bot" ? "Bot" : "";
    box.appendChild(el("div", e.who, `${who ? `<b>${who}</b> ` : ""}${esc(e.text)}`));
  }
  box.scrollTop = box.scrollHeight;
}

// ------------------------------------------------------------------ init
async function init() {
  try {
    const [info, decks, cards] = await Promise.all([api("/api/info"), api("/api/decks"), api("/api/cards")]);
    S.info = info; S.decks = decks;
    S.cards = []; cards.forEach((c) => (S.cards[c.id] = c));
  } catch (e) {
    $("prompt").innerHTML = `<span class="err">Server not reachable: ${esc(e.message)}</span>`;
    return;
  }
  fillArch($("youArch")); fillArch($("botArch"));
  fillDecks($("youArch"), $("youDeck")); fillDecks($("botArch"), $("botDeck"));
  $("youArch").onchange = () => fillDecks($("youArch"), $("youDeck"));
  $("botArch").onchange = () => fillDecks($("botArch"), $("botDeck"));
  $("botKind").innerHTML = S.info.bots.map((b) => `<option value="${b.id}" ${b.needs_net && !S.info.has_net ? "disabled" : ""}>${esc(b.name)}</option>`).join("");
  $("botKind").value = S.info.has_net ? "search" : "heuristic";
  $("botKind").onchange = updSims;
  $("netInfo").textContent = S.info.has_net ? `Network: ${S.info.ckpt.path} (update ${S.info.ckpt.update}) on ${S.info.device}. ${S.info.n_decks} tournament decks.` : "No network checkpoint loaded: only the Rust bots are available.";
  try {
    const o = JSON.parse(localStorage.getItem("ptcg_play_opts") || "null");
    if (o) {
      for (const [k, id] of [["you_arch", "youArch"], ["bot_arch", "botArch"]]) if (o[k] && [...$(id).options].some((x) => x.value === o[k])) $(id).value = o[k];
      fillDecks($("youArch"), $("youDeck")); fillDecks($("botArch"), $("botDeck"));
      if (o.bot && [...$("botKind").options].some((x) => x.value === o.bot && !x.disabled)) $("botKind").value = o.bot;
      if (o.sims) $("sims").value = o.sims;
      if (o.first) $("first").value = o.first;
      if (o.show_value === false) $("showValue").checked = false;
      if (o.images === false) $("useImages").checked = false;
    }
  } catch (e) {}
  updSims();
  $("btnNew").onclick = openNew;
  $("btnCancel").onclick = () => $("newDlg").classList.add("hidden");
  $("btnStart").onclick = startGame;
  $("btnAgain").onclick = () => { $("overDlg").classList.add("hidden"); openNew(); };
  $("btnClose").onclick = () => $("overDlg").classList.add("hidden");
  $("btnResign").onclick = () => { if (confirm("Resign this game?")) run(() => api("/api/resign", { game: S.game })); };
  openNew();
}
init();
