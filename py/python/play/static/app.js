"use strict";
// PTCG vs bot: plain JS front end for py/python/play/server.py (no build step).
// The page only ever shows what the server's view (ptcg_py.view_json for the human seat) contains.

const $ = (id) => document.getElementById(id);
const TYPE = { Grass: "G", Fire: "R", Water: "W", Lightning: "L", Psychic: "P", Fighting: "F", Darkness: "D", Metal: "M", Dragon: "N", Colorless: "C" };
// type symbols (16x16 paths, drawn white on the type colour)
const SYM = {
  G: "M13.5 2C6.5 2 3 6 3 10.5c0 1.6.6 2.8 1 3.5 1-3.5 3.5-6 7-7.5-3 2.2-5 5-5.6 7.9C12 14.3 14 9 13.5 2z",
  R: "M8.6 1c.6 3.2 4.4 4.6 4.4 8.6A5 5 0 0 1 3 9.8c0-2 1-3.3 2.2-4.3-.1 1.8.7 3 1.8 3.3C6.4 6 7.3 3 8.6 1z",
  W: "M8 1.2S3.2 7 3.2 10.2a4.8 4.8 0 0 0 9.6 0C12.8 7 8 1.2 8 1.2z",
  L: "M9.6 1 3.2 9.2h4.1L6.2 15l6.6-8.4H8.6L9.6 1z",
  P: "M8 3.2C4 3.2 1.2 8 1.2 8S4 12.8 8 12.8 14.8 8 14.8 8 12 3.2 8 3.2zm0 2.2a2.6 2.6 0 1 1 0 5.2 2.6 2.6 0 0 1 0-5.2z",
  F: "M3.5 6.5h9v4.8a2.7 2.7 0 0 1-2.7 2.7H6.2a2.7 2.7 0 0 1-2.7-2.7zM3.5 3h2v3h-2zM6.3 2.2h2v3.8h-2zM9.1 2.6h2v3.4h-2zM11.6 3.4h1.6v2.6h-1.6z",
  D: "M10.4 1.6A6.6 6.6 0 1 0 14.6 12 5.4 5.4 0 0 1 10.4 1.6z",
  M: "M8 1.2 14 4.6v6.8L8 14.8 2 11.4V4.6zm0 3.4L5 6.3v3.4l3 1.7 3-1.7V6.3z",
  N: "M8 1 11.4 8 8 15 4.6 8zM2 6l2 2-2 2zM14 6l-2 2 2 2z",
  C: "M8 1.2l1.9 4.6 4.9.3-3.8 3.1 1.2 4.8L8 11.3 3.8 14l1.2-4.8L1.2 6.1l4.9-.3z",
};
const VTAG = {
  setup_active: "SET", setup_bench: "SET", setup_done: "READY", play_basic: "BENCH", evolve: "EVO", attach: "ATTACH", trainer: "PLAY", ability: "ABIL",
  retreat: "RETR", attack: "ATK", end_turn: "END", promote: "PROMO", pick: "PICK", stop_pick: "DONE", pick_slot: "PICK", pick_opt: "PICK", stadium_act: "STAD", other: "MISC",
};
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
const CHOICE_VERBS = new Set(["pick", "stop_pick", "pick_opt"]);
const SPEEDS = [0, 1, 2.1];
const NOIMG = new Set(); // playback delay multipliers: instant / normal / slow

const S = {
  info: null, decks: [], cards: [], game: null, st: null, view: null, sel: null, busy: false, playing: false,
  skip: false, wake: null, speed: 1, useImages: true, logN: -1, lastLogTurn: null, peek: false, zoomT: null, idx: null,
};

// ------------------------------------------------------------------ helpers
function esc(s) { return String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c])); }
function el(tag, cls, html) { const e = document.createElement(tag); if (cls) e.className = cls; if (html !== undefined) e.innerHTML = html; return e; }
function cap(s) { return s ? s[0].toUpperCase() + s.slice(1) : s; }
function card(id) { return S.cards[id] || { id, name: "?", kind: "?" }; }
function sleep(ms) { return new Promise((r) => { const t = setTimeout(r, ms); S.wake = () => { clearTimeout(t); r(); }; }); }
function typeLetter(t) { return TYPE[t] || "C"; }
function pip(t, cls, title) {
  const l = typeLetter(t);
  return `<span class="pip ${l} ${cls || ""}" style="--t:var(--${l})" title="${esc(title || t)}"><svg viewBox="0 0 16 16"><path d="${SYM[l]}" fill-rule="evenodd"/></svg></span>`;
}
function costHtml(c) { return (c || []).map((t) => pip(t, "sm")).join(""); }
function energyType(id) {
  const m = card(id);
  const mt = /^(?:Basic )?(\w+) Energy$/.exec(m.name || "");
  return m.kind === "Energy" && mt && TYPE[mt[1]] ? mt[1] : null;
}
function energyPip(e) {
  const t = energyType(e.id);
  return t ? pip(t, "", e.name) : pip("Colorless", "special", e.name);
}
function toast(msg, err) {
  const t = el("div", "toast" + (err ? " err" : ""), esc(msg));
  $("toasts").appendChild(t);
  setTimeout(() => t.remove(), 3300);
}
async function api(path, body) {
  const opt = body === undefined ? {} : { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) };
  let r;
  try { r = await fetch(path, opt); } catch (e) { throw new Error("Server not reachable (is server.py still running?)"); }
  let j;
  try { j = await r.json(); } catch (e) { throw new Error(`Bad response from server (${r.status})`); }
  if (!r.ok) throw new Error(j.error || r.statusText);
  return j;
}
function store(k, v) { try { localStorage.setItem(k, JSON.stringify(v)); } catch (e) { /* private mode */ } }
function load(k) { try { return JSON.parse(localStorage.getItem(k) || "null"); } catch (e) { return null; } }

// ------------------------------------------------------------------ card rendering
/** A card face (image over a type-coloured text frame) or a card back. size: a | b | h | m | p | z */
function cardHtml(id, size, extra) {
  if (id === null || id === undefined) return `<div class="card ${size} back ${extra || ""}"></div>`;
  const c = card(id);
  const t = c.text || {};
  let frame;
  if (c.kind === "Pokemon") {
    const l = typeLetter(c.type);
    const atks = (c.attacks || []).slice(0, 2).map((a) => `<div class="fAtk"><span>${esc(a.name)}</span><span>${esc(a.damage || "")}</span></div>`).join("");
    frame = `<div class="frame" style="--tc:var(--${l})"><div class="fTop"><span class="fn">${esc(c.name)}</span><span class="fhp">HP ${c.hp}</span></div>
      <div class="fSub">${c.stage === 0 ? "Basic" : "Stage " + c.stage}${c.ex ? " · ex" : ""}</div>
      <div class="fArt"><svg class="sym" viewBox="0 0 16 16" fill="rgba(255,255,255,.85)"><path d="${SYM[l]}" fill-rule="evenodd"/></svg></div>${atks}</div>`;
  } else if (c.kind === "Energy") {
    const et = energyType(id);
    const l = et ? typeLetter(et) : "C";
    frame = `<div class="frame Energy" style="--tc:var(--${l})"><div class="fTop"><span class="fn">${esc(c.name)}</span></div><div class="fSub">${et ? "Basic Energy" : "Special Energy"}</div>
      <div class="fArt"><svg class="sym" viewBox="0 0 16 16" fill="rgba(255,255,255,.9)"><path d="${SYM[l]}" fill-rule="evenodd"/></svg></div></div>`;
  } else {
    frame = `<div class="frame trainer ${esc(c.kind)}"><div class="fTop"><span class="fn">${esc(c.name)}</span></div><div class="fSub">Trainer · ${esc(c.kind)}</div>
      <div class="fArt"><span class="kindBig">${esc(c.kind)}</span></div>${(t.rules || []).length ? "" : ""}</div>`;
  }
  // no image on the server (newer sets): remembered, the text frame is shown without asking again
  const im = S.useImages && c.image && size !== "p" && !NOIMG.has(id) ? `<img class="art" src="${esc(c.image)}" alt="" loading="lazy" draggable="false" onerror="NOIMG.add(${+id});this.remove()">` : "";
  return `<div class="card ${size} ${extra || ""}" data-cid="${id}">${frame}${im}</div>`;
}

// ------------------------------------------------------------------ action index
function indexActions(v) {
  const ix = { all: v.actions || [], byHand: new Map(), bySlot: new Map(), verbs: new Set() };
  for (const a of ix.all) {
    ix.verbs.add(a.verb);
    if (a.hand !== undefined) {
      if (!ix.byHand.has(a.hand)) ix.byHand.set(a.hand, []);
      ix.byHand.get(a.hand).push(a);
    } else if (a.slot !== undefined) {
      const k = `${a.side}:${a.slot}`;
      if (!ix.bySlot.has(k)) ix.bySlot.set(k, []);
      ix.bySlot.get(k).push(a);
    }
  }
  ix.choice = ix.all.some((a) => CHOICE_VERBS.has(a.verb));
  ix.slotPick = !ix.choice && ix.all.some((a) => a.verb === "pick_slot" || a.verb === "promote");
  return ix;
}
function interactive() { return !!(S.st && !S.playing && !S.busy && S.view === S.st.view && S.view.you_act && !S.st.over); }
function monAt(v, side, slot) { return ((side === "you" ? v.you : v.opp).pokemon || []).find((p) => p.slot === slot); }
function slotName(v, side, slot) {
  const p = monAt(v, side, slot);
  if (!p || p.face_down) return "?";
  return `${side === "opp" ? "opponent's " : ""}${p.card.name}${p.active ? " (Active)" : " (Bench)"}`;
}
/** Short label of an action in a menu, given what is selected. */
function actLabel(a, v) {
  const t = a.slot !== undefined ? slotName(v, a.side, a.slot) : "";
  switch (a.verb) {
    case "setup_active": return "Set as your Active Pokémon";
    case "setup_bench": return "Put on your Bench";
    case "play_basic": return "Play to your Bench";
    case "attach": return `Attach to ${t}`;
    case "evolve": return `Evolve ${t}`;
    case "trainer": return a.slot !== undefined ? `Play on ${t}${a.mode !== undefined ? ` (mode ${a.mode + 1})` : ""}` : (a.mode !== undefined ? `Play (mode ${a.mode + 1})` : "Play this card");
    case "ability": { const p = monAt(v, "you", a.slot); return `Use Ability${p && p.ability ? ": " + p.ability.name : ""}`; }
    case "retreat": return `Retreat: switch in ${t}`;
    case "promote": return "Move to the Active Spot";
    case "pick_slot": return `Choose ${t}`;
    default: return cap(a.text);
  }
}

// ------------------------------------------------------------------ new game dialog
function fillArch(sel) {
  sel.innerHTML = `<option value="random">Random (any deck)</option>` + S.info.archetypes.map(([a, n]) => `<option value="${esc(a)}">${esc(a)} (${n})</option>`).join("");
}
function fillDecks(archSel, deckSel) {
  const a = archSel.value;
  const ds = a === "random" ? [] : S.decks.filter((d) => d.archetype === a);
  deckSel.innerHTML = `<option value="random">${a === "random" ? "-" : "Random list of this archetype"}</option>` + ds.map((d) => `<option value="${esc(d.id)}">${esc(d.event)} #${esc(d.place)} ${esc(d.archetype)}</option>`).join("");
  deckSel.disabled = a === "random";
}
function openNew() { closeMenu(); $("newDlg").classList.remove("hidden"); $("btnStart").focus(); }
function updSims() { const k = $("botKind").value; $("simsLbl").classList.toggle("hidden", !(k === "search" || k === "mcts")); }
// Coin flip before a game: heads = you choose who goes first, tails = the bot chooses (it goes first).
// Resolves "you" / "bot" = who goes first.
function coinFlip() {
  return new Promise((resolve) => {
    const heads = Math.random() < 0.5;
    const coin = $("coin");
    coin.className = "coin";
    void coin.offsetWidth; // restart the animation
    $("coinMsg").innerHTML = "&nbsp;";
    $("coinBtns").classList.add("hidden");
    $("coinDlg").classList.remove("hidden");
    coin.classList.add(heads ? "flipH" : "flipT");
    const done = (who) => { $("coinDlg").classList.add("hidden"); resolve(who); };
    setTimeout(() => {
      if (heads) {
        $("coinMsg").textContent = "Heads! You won the flip. Go first or second?";
        $("coinBtns").classList.remove("hidden");
        $("coinFirst").onclick = () => done("you");
        $("coinSecond").onclick = () => done("bot");
      } else {
        $("coinMsg").textContent = "Tails. The bot won the flip and chooses to go first.";
        setTimeout(() => done("bot"), 1600);
      }
    }, 1700);
  });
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
  store("ptcg_play_opts", { ...body, seed: null, images: S.useImages });
  $("newDlg").classList.add("hidden");
  $("overDlg").classList.add("hidden");
  if (body.first === "random") body.first = await coinFlip();
  $("loadingTxt").textContent = "Shuffling decks…";
  $("loading").classList.remove("hidden");
  try {
    const st = await api("/api/new", body);
    $("log").innerHTML = "";
    S.logN = -1; S.lastLogTurn = null; S.sel = null; S.view = null; S.st = null; S.peek = false;
    $("loading").classList.add("hidden");
    await applyResponse(st);
  } catch (e) {
    $("loading").classList.add("hidden");
    toast(`Could not start the game: ${e.message}`, true);
    openNew();
  }
}

// ------------------------------------------------------------------ server round trips
async function act(i, confirmText) {
  if (!interactive()) return;
  if (confirmText && !(await confirmBox("End your turn?", confirmText, "End turn"))) return;
  closeMenu();
  S.sel = null;
  S.busy = true;
  hideZoom();
  S.noZoomUntil = Date.now() + 1e9; // no zoom popping up over the board until the response is shown
  renderAll();
  try {
    const st = await api("/api/act", { game: S.game, action: i });
    S.busy = false;
    await applyResponse(st);
  } catch (e) {
    S.busy = false;
    toast(e.message, true);
    renderAll();
  }
}
async function resign() {
  if (!S.st || S.st.over) return;
  if (!(await confirmBox("Resign?", "The bot wins this game.", "Resign"))) return;
  try { await applyResponse(await api("/api/resign", { game: S.game })); } catch (e) { toast(e.message, true); }
}

/** Replay the moves of a response one at a time (speed setting), then show the final state. */
async function applyResponse(st) {
  S.game = st.game;
  try { sessionStorage.setItem("ptcg_play_game", st.game); } catch (e) { /* storage off */ }
  const steps = st.steps || [];
  const prevSt = S.st;
  S.st = st;
  const speed = SPEEDS[S.speed];
  S.playing = true;
  S.skip = false;
  renderChrome();
  let prev = S.view;
  for (let k = 0; k < steps.length; k++) {
    const s = steps[k];
    flushLog(st.log, s.log.n);
    if (!s.view || speed === 0 || S.skip) continue;
    if (s.log.who === "you") {
      // your own move: show its effect at once (damage numbers), short pause only if the bot moves next
      showView(s.view, prev, s.log);
      prev = s.view;
      if (k < steps.length - 1) await sleep((s.log.verb === "attack" ? 900 : 250) * speed);
      continue;
    }
    const turnChange = prev && s.view.phase !== "setup" && (s.view.turn !== prev.turn || prev.phase === "setup");
    if (turnChange && !s.view.your_turn) { showView(s.view, prev, null); banner("Bot's turn", "bot"); await sleep(900 * speed); }
    showView(s.view, prev, s.log);
    if (s.log.who === "bot") caption(s.log);
    await sleep(stepDelay(s.log) * speed);
    prev = s.view;
  }
  hideCaption();
  flushLog(st.log, Infinity);
  S.playing = false;
  S.noZoomUntil = Date.now() + 900;
  const before = prev;
  showView(st.view, before, speed === 0 || S.skip ? null : { who: "end" });
  if (before && !st.over && st.view.phase !== "setup" && (st.view.turn !== before.turn || before.phase === "setup") && st.view.your_turn) banner("Your turn", "you");
  else if (!prevSt && !st.over && st.view.phase === "setup") banner("Setup", "you");
  renderChrome();
  if (st.over && st.final) showOver(st);
}
function stepDelay(e) {
  if (e.verb === "attack") return 1300;
  if (e.verb === "end_turn") return 500;
  if (e.verb === "pick" || e.verb === "stop_pick" || e.verb === "pick_opt") return 450;
  return 750;
}
function skipPlayback() { if (S.playing) { S.skip = true; if (S.wake) S.wake(); } }

// ------------------------------------------------------------------ rendering
function showView(v, prev, step) {
  S.view = v;
  S.idx = interactive() ? indexActions(v) : null;
  renderAll();
  if (prev && step) animateDiff(prev, v, step);
}
function renderAll() {
  const v = S.view;
  if (!v) return;
  if (S.idx === null && interactive()) S.idx = indexActions(v);
  if (!interactive()) S.idx = null;
  renderChrome();
  renderSide("opp", v);
  renderSide("you", v);
  renderMid(v);
  renderHand(v);
  renderPrimary();
  renderPrompt(v);
  renderAllActs(v);
  renderChoice(v);
  markTargets();
}

function renderChrome() {
  const st = S.st;
  if (!st) return;
  const inf = st.info;
  $("matchup").innerHTML = `<b>${esc(inf.you_deck.archetype)}</b> vs <b>${esc(inf.bot_deck.archetype)}</b> · ${esc(inf.bot_name)}${inf.bot === "search" || inf.bot === "mcts" ? ` (${inf.sims} sims)` : ""}`;
  $("matchup").title = `You: ${inf.you_deck.id}\nBot: ${inf.bot_deck.id}\nSeed ${inf.seed}`;
  $("btnResign").disabled = st.over;
  const v = S.view || st.view;
  const pill = $("turnPill");
  pill.classList.remove("hidden", "you", "bot", "over");
  if (st.over) { pill.classList.add("over"); pill.textContent = "Game over"; }
  else if (v.phase === "setup" || v.turn === 0) { pill.classList.add("you"); pill.textContent = "Setup"; }
  else if (!S.busy && !S.playing && v.you_act && !v.your_turn) { pill.classList.add("you"); pill.textContent = `Turn ${v.turn} · Your choice`; }
  else if (S.busy || (S.playing && !v.your_turn) || !v.your_turn) {
    pill.classList.add("bot");
    pill.innerHTML = `${S.busy ? '<span class="spinner"></span>' : ""}Turn ${v.turn} · Bot's turn`;
  } else { pill.classList.add("you"); pill.textContent = `Turn ${v.turn} · Your turn`; }
  if (st.bot_win !== null && st.bot_win !== undefined) {
    $("meter").classList.remove("hidden");
    const you = Math.round((1 - st.bot_win) * 100);
    $("meterFill").style.width = `${you}%`;
    $("meterYou").textContent = `${you}%`;
    $("meterBot").textContent = `${100 - you}%`;
    const h = st.value_hist || [];
    if (h.length > 1) {
      const pts = h.map((x, i) => `${(i / (h.length - 1)) * 80},${2 + x.bot * 16}`).join(" ");
      $("spark").innerHTML = `<line x1="0" y1="10" x2="80" y2="10"/><polyline points="${pts}"/>`;
    } else $("spark").innerHTML = "";
  } else $("meter").classList.add("hidden");
}

function prizeBox(pl, side) {
  const box = el("div", "prizeBox");
  box.dataset.prizes = side;
  const g = el("div", "prizes");
  const known = new Map((pl.prizes_known || []).map((p) => [p.pos, p]));
  const n = Math.max(6, pl.prizes_left);
  for (let k = 0; k < n; k++) {
    const s = el("div", "slotP");
    if (k < pl.prizes_left) {
      const kn = known.get(k);
      s.innerHTML = kn ? cardHtml(kn.card.id, "p") : cardHtml(null, "p");
      if (kn) s.title = `${kn.face_up ? "Face-up" : "Known"} Prize: ${kn.card.name}`;
    } else s.className = "slotP taken";
    g.appendChild(s);
  }
  box.appendChild(g);
  box.appendChild(el("div", "pile", `<span class="cnt" title="Prize cards left">${pl.prizes_left} Prize${pl.prizes_left === 1 ? "" : "s"}</span>`));
  return box;
}
function piles(pl, side) {
  const w = el("div", "right");
  const mine = side === "you";
  const deck = el("div", "pile click");
  deck.innerHTML = `<div class="stack">${pl.deck_count ? cardHtml(null, "b") : `<div class="card b empty"><div class="lblIn">Empty</div></div>`}</div><span class="cnt">Deck ${pl.deck_count}</span>`;
  deck.title = "Deck";
  deck.onclick = () => showDeck(pl, mine);
  const disc = el("div", "pile click");
  const top = pl.discard.length ? pl.discard[pl.discard.length - 1] : null;
  disc.innerHTML = `<div class="stack">${top ? cardHtml(top.id, "b") : `<div class="card b empty"><div class="lblIn">Discard</div></div>`}</div><span class="cnt">Discard ${pl.discard.length}</span>`;
  disc.onclick = () => showZone(`${mine ? "Your" : "Bot's"} discard pile`, pl.discard);
  disc.title = "Discard pile (click to view)";
  w.append(deck, disc);
  return w;
}
function flagsLine(pl) {
  const f = [];
  if (pl.supporter_played) f.push(`Supporter: ${esc(pl.supporter_card ? pl.supporter_card.name : "played")}`);
  if (pl.energy_attached) f.push("Energy attached");
  if (pl.retreated) f.push("Retreated");
  if (pl.item_locked) f.push("Item-locked");
  if (pl.went_first) f.push("Went first");
  return `<div class="flagsLine">${f.map((x) => `<span>${x}</span>`).join("")}</div>`;
}

function renderSide(side, v) {
  const pl = v[side];
  const mine = side === "you";
  const mons = pl.pokemon || [];
  const active = mons.find((p) => p.active);
  const bench = mons.filter((p) => !p.active);
  // bench row
  const br = $(mine ? "youBench" : "oppBench");
  br.innerHTML = "";
  br.appendChild(el("div", "sideTag", mine ? "You" : "Bot"));
  const b = el("div", "bench");
  bench.forEach((p) => b.appendChild(monEl(p, side, v, "b")));
  for (let k = bench.length; k < 5; k++) b.appendChild(el("div", "card b empty"));
  br.appendChild(b);
  if (!mine) {
    const oh = el("div", "oppHand");
    const n = pl.hand_count;
    const shown = Math.min(n, 8);
    const known = pl.hand_known || [];
    oh.innerHTML = Array.from({ length: shown }, () => cardHtml(null, "p")).join("") + `<span class="cnt">Hand ${n}${known.length ? ` · ${known.length} known` : ""}</span>`;
    oh.title = known.length ? `Known cards in the bot's hand: ${known.map((c) => c.name).join(", ")}` : "The bot's hand";
    oh.style.cursor = "pointer";
    oh.onclick = () => showZone("Bot's hand: known cards", known, `${n} card(s) in hand; only the ones you have seen are listed.`);
    br.appendChild(oh);
  }
  // active row
  const ar = $(mine ? "youActive" : "oppActive");
  ar.innerHTML = "";
  const left = el("div", "left");
  const center = el("div", "center");
  if (active) center.appendChild(monEl(active, side, v, "a"));
  else center.appendChild(el("div", "card a empty", `<div class="lblIn">${pl.need_active ? "Choose a new Active Pokémon" : "No Active Pokémon"}</div>`));
  if (mine && active && !active.face_down) center.appendChild(dock(active, v));
  if (mine) {
    left.appendChild(prizeBox(pl, side));
    left.insertAdjacentHTML("beforeend", flagsLine(pl));
    ar.append(left, center, piles(pl, side));
  } else {
    const p = piles(pl, side);
    p.className = "left";
    const r = el("div", "right");
    r.insertAdjacentHTML("beforeend", flagsLine(pl));
    r.appendChild(prizeBox(pl, side));
    ar.append(p, center, r);
  }
}

function monEl(p, side, v, size) {
  const d = el("div", `mon ${size}`);
  d.dataset.side = side;
  d.dataset.slot = p.slot;
  if (p.face_down) {
    d.innerHTML = `<div class="cwrap">${cardHtml(null, size)}</div><div class="facedownLbl">Face down</div>`;
    return d;
  }
  (p.status || []).forEach((s) => d.classList.add(s));
  const pct = p.hp ? Math.max(0, p.hp_left / p.hp) : 0;
  const cls = pct > 0.5 ? "" : pct > 0.25 ? "mid" : "low";
  const badges = [
    ...(p.status || []).map((s) => `<span class="badge ${s}">${s}</span>`),
    ...(p.tools || []).map((t) => `<span class="badge tool" title="Pokémon Tool">${esc(t.name)}</span>`),
    ...(p.flags || []).filter((f) => f !== "new this turn").map((f) => `<span class="badge flag">${esc(f)}</span>`),
  ].join("");
  const energy = (p.energy || []).map(energyPip).join("");
  const ab = p.ability ? `<span class="abil ${p.ability.usable && side === "you" && interactive() ? "go" : p.ability.used ? "used" : ""}" title="Ability: ${esc(p.ability.name)}${p.ability.used ? " (used this turn)" : ""}">ABILITY</span>` : "";
  d.innerHTML = `<div class="cwrap">${cardHtml(p.card.id, size)}${p.damage ? `<div class="dmg" title="${p.damage} damage">${p.damage}</div>` : ""}
      <div class="energy">${energy}</div>${ab}</div>
    <div class="badges">${badges}</div>
    <div class="hp"><div class="bar"><i class="${cls}" style="width:${pct * 100}%"></i></div><span>${p.hp_left}/${p.hp}</span></div>`;
  d.onclick = (ev) => { ev.stopPropagation(); onMonClick(p, side, d); };
  return d;
}

/** Attack / ability / retreat buttons next to your Active Pokémon. */
function dock(p, v) {
  const box = el("div", "dock");
  box.style.position = "absolute";
  box.style.left = "calc(100% + 16px)";
  box.style.top = "50%";
  box.style.transform = "translateY(-50%)";
  const live = interactive();
  const ix = S.idx;
  const atkActs = live ? ix.all.filter((a) => a.verb === "attack") : [];
  const used = new Set();
  (p.attacks || []).forEach((atk, k) => {
    const a = atkActs.find((x) => x.attack === k && x.attacker === p.card.id);
    if (a) used.add(a.i);
    const b = el("button", "atk" + (a ? " go" : ""));
    b.innerHTML = `<span class="cost">${costHtml(atk.cost) || pip("Colorless", "sm", "No cost")}</span><span class="nm">${esc(atk.name)}</span><span class="dm">${esc(atk.damage || "")}</span>${a ? "" : `<span class="why">${esc(attackWhy(p, atk, v))}</span>`}`;
    b.title = a ? `Attack with ${atk.name} (key ${k + 1})` : attackWhy(p, atk, v);
    b.disabled = !a;
    if (a) b.onclick = () => act(a.i);
    b.dataset.cid = p.card.id;
    box.appendChild(b);
  });
  atkActs.filter((a) => !used.has(a.i)).forEach((a) => {
    const b = el("button", "atk go", `<span class="cost"></span><span class="nm">${esc(cap(a.text.replace(/^.* attacks with /, "").replace(/ -> .*$/, "")))}</span><span class="dm"></span>`);
    b.title = a.text;
    b.onclick = () => act(a.i);
    box.appendChild(b);
  });
  if (live) {
    const ab = ix.bySlot.get(`you:${p.slot}`) || [];
    ab.filter((a) => a.verb === "ability").forEach((a) => {
      const b = el("button", "dockBtn go", `Ability: <b>${esc(p.ability ? p.ability.name : "?")}</b>`);
      b.onclick = () => act(a.i);
      box.appendChild(b);
    });
    const rts = ix.all.filter((a) => a.verb === "retreat");
    if (rts.length) {
      const b = el("button", "dockBtn" + (S.sel && S.sel.t === "retreat" ? " go" : ""), `Retreat <span class="muted">(cost ${p.retreat ?? "-"})</span>`);
      b.onclick = (ev) => { ev.stopPropagation(); S.sel = S.sel && S.sel.t === "retreat" ? null : { t: "retreat" }; renderAll(); if (S.sel) hint("Click the Benched Pokémon to switch in."); };
      box.appendChild(b);
    }
  }
  return box;
}
function attackWhy(p, atk, v) {
  if (!S.st || S.st.over) return "";
  if (v.phase === "setup" || v.turn === 0) return "Setup: no attacks yet";
  if (!v.your_turn || !v.you_act) return v.your_turn ? "Finish the current choice first" : "Not your turn";
  if (v.phase !== "main") return v.phase === "setup" ? "Setup" : "Finish the current choice first";
  if ((p.flags || []).includes("can't attack")) return "Can't attack this turn";
  const st = (p.status || []).find((s) => s === "Asleep" || s === "Paralyzed");
  if (st) return `${st}: can't attack`;
  const live = (p.attacks || []).find((x) => x.name === atk.name);
  if (live && live.missing > 0) return `Needs ${live.missing} more Energy`;
  if (v.turn === 1 && v.you.went_first) return "No attack on the first turn";
  return "Not available now";
}

function renderMid(v) {
  const m = $("midline");
  m.innerHTML = "";
  for (const [k, lbl] of [["in_flight", "Playing"], ["pending", "To attach"], ["attacking", "Attacking"]]) {
    if (v[k]) {
      const s = el("div", "midchip", `${lbl}: <b>${esc(v[k].name)}</b>`);
      s.dataset.cid = v[k].id;
      s.onclick = () => showCard(v[k].id);
      m.appendChild(s);
    }
  }
  const sp = $("stadium");
  sp.innerHTML = "";
  if (v.stadium) {
    sp.innerHTML = cardHtml(v.stadium.card.id, "b") + `<span class="who">Stadium · ${v.stadium.yours ? "yours" : "bot's"}</span>`;
    sp.onclick = (ev) => {
      ev.stopPropagation();
      showCard(v.stadium.card.id);
      if (S.idx) {
        const sa = S.idx.all.filter((a) => a.verb === "stadium_act");
        if (sa.length) openMenu(sp, v.stadium.card.name, sa);
      }
    };
  }
}

function handWhy(c, v) {
  const m = card(c.id);
  const me = v.you;
  if (v.phase === "setup") return m.kind === "Pokemon" && m.stage === 0 ? "Your Bench is full" : "Only Basic Pokémon can be placed during setup";
  if (!v.your_turn) return "Not your turn";
  if (v.phase !== "main") return "Finish the current choice first";
  if (m.kind === "Supporter") {
    if (me.supporter_played) return "You already played a Supporter this turn";
    if (v.turn === 1 && me.went_first) return "No Supporter on the first turn of the game";
  }
  if (m.kind === "Energy" && me.energy_attached) return "You already attached an Energy this turn";
  if ((m.kind === "Item" || m.kind === "Tool") && me.item_locked) return "Items are locked this turn";
  if (m.kind === "Stadium" && me.stadium_played) return "You already played a Stadium this turn";
  if (m.kind === "Stadium" && v.stadium && v.stadium.card.name === m.name) return "That Stadium is already in play";
  if (m.kind === "Pokemon" && m.stage > 0) return "Nothing to evolve (a Pokémon must have been in play since your last turn)";
  if (m.kind === "Pokemon" && (me.pokemon || []).length >= 6) return "Your Bench is full";
  return "Its conditions are not met right now";
}

function renderHand(v) {
  const h = $("hand");
  const prevIds = S.handIds || [];
  h.innerHTML = "";
  const hand = v.you.hand || [];
  const ix = S.idx;
  // newly drawn cards (multiset difference with the hand shown before)
  const before = {};
  prevIds.forEach((id) => (before[id] = (before[id] || 0) + 1));
  const isNew = hand.map((c) => { if (before[c.id]) { before[c.id]--; return false; } return S.handIds !== undefined; });
  S.handIds = hand.map((c) => c.id);
  hand.forEach((c, i) => {
    const acts = ix ? ix.byHand.get(i) || [] : [];
    const d = el("div", `hc${acts.length ? " play" : ""}${ix && !acts.length && v.phase !== "choose" ? " dim" : ""}${S.sel && S.sel.t === "hand" && S.sel.i === i ? " sel" : ""}${isNew[i] ? " new" : ""}`, cardHtml(c.id, "h"));
    d.dataset.hand = i;
    d.title = acts.length ? "" : ix ? handWhy(c, v) : "";
    d.onclick = (ev) => { ev.stopPropagation(); if (Date.now() - (S.dragEnd || 0) < 250) return; onHandClick(i, c, d); };
    if (acts.length) d.addEventListener("pointerdown", (ev) => startDrag(ev, i, c, d));
    h.appendChild(d);
  });
  fitHand();
}
/** Drag a hand card onto a glowing Pokémon (or onto the board for a card without a target). */
function startDrag(ev, i, c, d) {
  if (ev.button !== 0 || !S.idx) return;
  const x0 = ev.clientX, y0 = ev.clientY;
  let ghost = null;
  const move = (e) => {
    if (!ghost) {
      if (Math.hypot(e.clientX - x0, e.clientY - y0) < 10) return;
      hideZoom(); closeMenu();
      S.sel = { t: "hand", i }; markTargets(); renderPrompt(S.view);
      ghost = el("div", "ghostCard", cardHtml(c.id, "h"));
      document.body.appendChild(ghost);
      d.classList.add("dragging");
    }
    ghost.style.left = `${e.clientX}px`;
    ghost.style.top = `${e.clientY}px`;
    const over = document.elementFromPoint(e.clientX, e.clientY);
    document.querySelectorAll(".mon.dropHover").forEach((m) => m.classList.remove("dropHover"));
    const m = over && over.closest(".mon.target");
    if (m) m.classList.add("dropHover");
  };
  const up = (e) => {
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", up);
    if (!ghost) return;
    ghost.remove();
    d.classList.remove("dragging");
    S.dragEnd = Date.now();
    document.querySelectorAll(".mon.dropHover").forEach((m) => m.classList.remove("dropHover"));
    const over = document.elementFromPoint(e.clientX, e.clientY);
    const m = over && over.closest(".mon");
    if (m && m.classList.contains("target")) {
      const acts = (S.idx.byHand.get(i) || []).filter((a) => a.side === m.dataset.side && a.slot === +m.dataset.slot);
      if (acts.length === 1) return act(acts[0].i);
      if (acts.length) return openMenu(m, c.name, acts);
    }
    if (over && over.closest("#board") && !over.closest(".handRow")) {
      const free = (S.idx.byHand.get(i) || []).filter((a) => a.slot === undefined);
      if (free.length === 1) return act(free[0].i);
      if (free.length) return openMenu(d, c.name, free);
    }
    S.sel = null; markTargets(); renderPrompt(S.view);
  };
  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", up);
}

function fitHand() {
  const h = $("hand");
  const cs = [...h.children];
  if (!cs.length) return;
  const w = cs[0].getBoundingClientRect().width || 80;
  const avail = h.clientWidth - 8;
  const gap = 6;
  const ml = cs.length > 1 ? Math.max(-w * 0.8, Math.min(gap, (avail - cs.length * w) / (cs.length - 1))) : 0;
  cs.forEach((c, i) => (c.style.marginLeft = i ? `${ml}px` : "0"));
}

function renderPrimary() {
  const p = $("primary");
  p.innerHTML = "";
  if (!S.st) return;
  if (S.st.over) {
    const b = el("button", "", "New game");
    b.onclick = openNew;
    p.appendChild(b);
    return;
  }
  if (S.busy || S.playing) {
    p.appendChild(el("div", "waiting", S.busy ? `<span class="spinner"></span>Bot is thinking…` : `Bot is playing… <span class="muted">(Space to skip)</span>`));
    return;
  }
  const ix = S.idx;
  if (!ix) return;
  const end = ix.all.find((a) => a.verb === "end_turn");
  const done = ix.all.find((a) => a.verb === "setup_done");
  if (end) {
    const canAtk = ix.all.some((a) => a.verb === "attack");
    const b = el("button", "endTurn" + (canAtk ? " soft" : ""), `End turn <span class="k">E</span>`);
    b.onclick = () => endTurn();
    p.appendChild(b);
  }
  if (done) {
    const b = el("button", "endTurn", "Finish setup");
    b.onclick = () => act(done.i);
    p.appendChild(b);
  }
}
function endTurn() {
  if (!S.idx) return;
  const end = S.idx.all.find((a) => a.verb === "end_turn");
  if (!end) return;
  const atks = S.idx.all.filter((a) => a.verb === "attack");
  const act0 = (S.view.you.pokemon || []).find((p) => p.active);
  act(end.i, atks.length ? `${act0 ? act0.card.name : "Your Active Pokémon"} can still attack (${atks.map((a) => a.text.replace(/^.* attacks with /, "").replace(/ -> .*$/, "")).join(", ")}). Ending the turn skips the attack.` : null);
}

function renderPrompt(v) {
  const st = S.st;
  const p = $("prompt");
  if (st.over) { p.className = "prompt"; p.textContent = `${st.final.result}: ${st.final.reason_text}.`; hint(""); return; }
  if (S.playing) { p.className = "prompt wait"; p.textContent = "The bot is playing its moves…"; hint("Press Space or click the board to skip."); return; }
  if (S.busy) { p.className = "prompt wait"; p.textContent = "The bot is thinking…"; hint(""); return; }
  p.className = "prompt" + (v.you_act ? "" : " wait");
  p.textContent = v.prompt.text;
  const ix = S.idx;
  if (!ix) { hint(""); return; }
  if (S.sel && S.sel.t === "retreat") hint("Click a glowing Benched Pokémon to switch it in. Esc to cancel.");
  else if (S.sel && S.sel.t === "hand") hint("Click a glowing Pokémon (or pick from the menu). Esc to cancel.");
  else if (ix.slotPick) hint("Click one of the glowing Pokémon.");
  else if (v.phase === "setup") hint("Click a Basic Pokémon in your hand to place it, then Finish setup.");
  else if (v.phase === "main") hint("Click a card in your hand to play it; attack with the buttons next to your Active Pokémon.");
  else hint("");
}
function hint(t) { $("hint").textContent = t || ""; }

function renderAllActs(v) {
  const box = $("allActs");
  $("btnAll").textContent = `${box.classList.contains("hidden") ? "Show" : "Hide"} all actions${S.idx ? ` (${S.idx.all.length})` : ""}`;
  $("btnAll").classList.toggle("hidden", !S.idx);
  box.innerHTML = "";
  if (!S.idx) { box.classList.add("hidden"); return; }
  const acts = S.idx.all;
  const used = new Set();
  const groups = [...GROUPS, ["Other", null]];
  for (const [name, verbs] of groups) {
    const as = acts.filter((a) => !used.has(a.i) && (verbs ? verbs.includes(a.verb) : true));
    if (!as.length) continue;
    const g = el("div", "grp");
    g.appendChild(el("div", "lbl", name));
    as.forEach((a) => {
      used.add(a.i);
      const b = el("button", "abtn", esc(cap(a.text)));
      b.onclick = () => act(a.i, a.verb === "end_turn" && acts.some((x) => x.verb === "attack") ? "You can still attack this turn." : null);
      g.appendChild(b);
    });
    box.appendChild(g);
  }
  if (v.n_legal > acts.length) box.appendChild(el("div", "muted small", `${v.n_legal - acts.length} more legal action(s) are beyond the network's action limit and not offered.`));
}

// ------------------------------------------------------------------ selection, menus, targets
function markTargets() {
  document.querySelectorAll(".mon.target, .mon.selected").forEach((m) => m.classList.remove("target", "selected"));
  document.querySelectorAll(".hc.sel").forEach((m) => m.classList.remove("sel"));
  const ix = S.idx;
  if (!ix) return;
  let acts = [];
  if (S.sel && S.sel.t === "hand") {
    acts = (ix.byHand.get(S.sel.i) || []).filter((a) => a.slot !== undefined);
    const hc = document.querySelector(`.hc[data-hand="${S.sel.i}"]`);
    if (hc) hc.classList.add("sel");
  } else if (S.sel && S.sel.t === "retreat") acts = ix.all.filter((a) => a.verb === "retreat");
  else if (ix.slotPick) acts = ix.all.filter((a) => a.verb === "pick_slot" || a.verb === "promote");
  for (const a of acts) {
    const m = document.querySelector(`.mon[data-side="${a.side}"][data-slot="${a.slot}"]`);
    if (m) m.classList.add("target");
  }
  if (S.sel && S.sel.t === "slot") {
    const m = document.querySelector(`.mon[data-side="${S.sel.side}"][data-slot="${S.sel.slot}"]`);
    if (m) m.classList.add("selected");
  }
}

function onHandClick(i, c, elx) {
  showCard(c.id);
  const ix = S.idx;
  if (!ix) return;
  if (S.sel && S.sel.t === "hand" && S.sel.i === i) { S.sel = null; closeMenu(); markTargets(); renderPrompt(S.view); return; }
  const acts = ix.byHand.get(i) || [];
  if (!acts.length) {
    S.sel = null; closeMenu(); markTargets();
    if (ix.choice || ix.slotPick) toast("Finish the current choice first.");
    else toast(`${c.name}: ${handWhy(c, S.view)}.`);
    return;
  }
  S.sel = { t: "hand", i };
  markTargets();
  renderPrompt(S.view);
  openMenu(elx, c.name, acts);
}

function onMonClick(p, side, elx) {
  if (!p.face_down) showCard(p.card.id, p);
  const ix = S.idx;
  if (!ix) return;
  const key = `${side}:${p.slot}`;
  if (S.sel && S.sel.t === "hand") {
    const acts = (ix.byHand.get(S.sel.i) || []).filter((a) => a.side === side && a.slot === p.slot);
    if (acts.length === 1) return act(acts[0].i);
    if (acts.length > 1) return openMenu(elx, card(S.view.you.hand[S.sel.i].id).name, acts);
    S.sel = null; closeMenu(); markTargets(); renderPrompt(S.view);
  }
  if (S.sel && S.sel.t === "retreat") {
    const a = ix.all.find((x) => x.verb === "retreat" && x.side === side && x.slot === p.slot);
    if (a) return act(a.i);
    S.sel = null; renderAll();
  }
  const acts = ix.bySlot.get(key) || [];
  if (acts.length === 1 && (acts[0].verb === "pick_slot" || acts[0].verb === "promote")) return act(acts[0].i);
  if (acts.length) { S.sel = { t: "slot", side, slot: p.slot }; markTargets(); openMenu(elx, p.card.name, acts); }
  else closeMenu();
}

function openMenu(anchor, title, acts) {
  hideZoom();
  S.menuT = Date.now();
  const m = $("menu");
  m.innerHTML = `<div class="mh">${esc(title)}</div>`;
  const v = S.view;
  acts.forEach((a) => {
    const b = el("button", "", `<span class="vt">${VTAG[a.verb] || "ACT"}</span><span>${esc(actLabel(a, v))}</span>`);
    b.title = cap(a.text);
    b.onclick = (ev) => { ev.stopPropagation(); act(a.i); };
    b.onmouseenter = () => { if (a.slot !== undefined) flashSlot(a.side, a.slot, true); };
    b.onmouseleave = () => { if (a.slot !== undefined) flashSlot(a.side, a.slot, false); };
    m.appendChild(b);
  });
  m.classList.remove("hidden");
  const r = anchor.getBoundingClientRect();
  const mr = m.getBoundingClientRect();
  let x = r.left + r.width / 2 - mr.width / 2;
  let y = r.top - mr.height - 8;
  if (y < 56) y = Math.min(r.bottom + 8, window.innerHeight - mr.height - 8);
  x = Math.max(8, Math.min(x, window.innerWidth - mr.width - 8));
  m.style.left = `${x}px`;
  m.style.top = `${y}px`;
  const first = m.querySelector("button");
  if (first) first.focus({ preventScroll: true });
}
function closeMenu() { $("menu").classList.add("hidden"); }
function flashSlot(side, slot, on) {
  const m = document.querySelector(`.mon[data-side="${side}"][data-slot="${slot}"]`);
  if (m) m.classList.toggle("selected", on);
}
function clearSel() {
  closeMenu();
  if (S.sel) { S.sel = null; markTargets(); if (S.view) { renderPrompt(S.view); renderSide("you", S.view); markTargets(); } }
}

// ------------------------------------------------------------------ choice modal
function renderChoice(v) {
  const dlg = $("choiceDlg");
  const ix = S.idx;
  if (!ix || !ix.choice) { dlg.classList.add("hidden"); $("btnUnpeek").classList.add("hidden"); S.peek = false; return; }
  if (S.peek) { dlg.classList.add("hidden"); $("btnUnpeek").classList.remove("hidden"); return; }
  $("btnUnpeek").classList.add("hidden");
  dlg.classList.remove("hidden");
  const pr = v.prompt || {};
  $("choiceTitle").textContent = pr.source ? pr.source : "Choose";
  const what = pr.source && pr.text.startsWith(pr.source + ": ") ? pr.text.slice(pr.source.length + 2) : pr.text;
  $("choiceSub").textContent = what;
  const body = $("choiceBody");
  body.innerHTML = "";
  const picks = ix.all.filter((a) => a.verb === "pick");
  const byCard = new Map();
  picks.forEach((a) => { if (!byCard.has(a.card)) byCard.set(a.card, a); });
  let shown = [];
  let zoneTxt = "";
  if (v.looking_at && v.looking_at.cards.length) {
    if (/top|bottom/.test(v.looking_at.zone)) shown = v.looking_at.cards.map((c) => ({ id: c.id, n: 1 })); // order matters
    else {
      // a whole zone (sorted by the server): one tile per card with a count, the ones you can take first
      const m = new Map();
      v.looking_at.cards.forEach((c) => { if (!m.has(c.id)) m.set(c.id, { id: c.id, n: 0 }); m.get(c.id).n++; });
      shown = [...m.values()].sort((a, b) => (byCard.has(b.id) ? 1 : 0) - (byCard.has(a.id) ? 1 : 0));
    }
    zoneTxt = `Looking at ${v.looking_at.zone} (${v.looking_at.cards.length} card${v.looking_at.cards.length === 1 ? "" : "s"}). Cards you can take are highlighted.`;
  } else if (byCard.size) {
    shown = [...byCard.keys()].map((id) => ({ id, n: 1 }));
  }
  if (shown.length) {
    if (zoneTxt) body.appendChild(el("div", "muted small", esc(zoneTxt)));
    const g = el("div", "cgrid");
    shown.forEach(({ id, n }) => {
      const a = byCard.get(id);
      const c = el("div", "cc " + (a ? "ok" : "no"), cardHtml(id, "m") + (n > 1 ? `<span class="n">×${n}</span>` : "") + `<div class="nm">${esc(card(id).name)}</div>`);
      c.title = a ? cap(a.text) : "Can't be chosen";
      if (a) c.onclick = () => act(a.i);
      g.appendChild(c);
    });
    body.appendChild(g);
  }
  if (v.held && v.held.cards.length) {
    const hr = el("div", "heldRow", `<span>Chosen so far:</span>`);
    v.held.cards.forEach((c) => hr.insertAdjacentHTML("beforeend", cardHtml(c.id, "p")));
    body.appendChild(hr);
  }
  const btns = $("choiceBtns");
  btns.innerHTML = "";
  const opts = ix.all.filter((a) => a.verb !== "pick" && a.verb !== "stop_pick");
  if (opts.length) {
    const ob = el("div", "optBtns");
    opts.forEach((a) => {
      const label = a.verb === "pick_opt" ? (a.amount !== undefined ? String(a.amount) : cap(a.text.replace(/^picks /, ""))) : actLabel(a, v);
      const b = el("button", a.verb === "pick_opt" && a.text === "no" ? "ghost" : "", esc(label));
      b.title = cap(a.text);
      b.onclick = () => act(a.i);
      ob.appendChild(b);
    });
    body.appendChild(ob);
  }
  const stop = ix.all.find((a) => a.verb === "stop_pick");
  if (stop) {
    const b = el("button", "ghost", picks.length ? "Done (stop picking)" : "Continue");
    b.onclick = () => act(stop.i);
    btns.appendChild(b);
  }
}
function unpeek() { S.peek = false; renderChoice(S.view); renderPrimary(); }

// ------------------------------------------------------------------ playback effects
function slotEl(side, slot) { return document.querySelector(`.mon[data-side="${side}"][data-slot="${slot}"]`); }
function popAt(target, text, cls) {
  const fx = $("fx");
  const br = $("board").getBoundingClientRect();
  let x = br.width / 2, y = br.height / 2;
  if (target) {
    const r = target.getBoundingClientRect();
    x = r.left - br.left + r.width / 2;
    y = r.top - br.top + r.height / 2;
  }
  const p = el("div", "pop " + (cls || ""), esc(text));
  p.style.left = `${x}px`;
  p.style.top = `${y}px`;
  fx.appendChild(p);
  setTimeout(() => p.remove(), 1300);
}
function inPlayIds(side) {
  const ids = new Set();
  (side.pokemon || []).forEach((p) => { if (p.card) ids.add(p.card.id); (p.under || []).forEach((u) => ids.add(u.id)); });
  return ids;
}
function animateDiff(prev, next, step) {
  for (const side of ["you", "opp"]) {
    const a = prev[side], b = next[side];
    const before = new Map((a.pokemon || []).filter((p) => !p.face_down).map((p) => [p.slot, p]));
    const nowIds = inPlayIds(b);
    for (const p of b.pokemon || []) {
      if (p.face_down) continue;
      const e = slotEl(side, p.slot);
      if (!e) continue;
      const p0 = before.get(p.slot);
      const same = p0 && (p0.card.id === p.card.id || (p.under || []).some((u) => u.id === p0.card.id));
      if (!same) {
        const wasHere = (a.pokemon || []).some((q) => !q.face_down && q.card.id === p.card.id);
        if (!wasHere) e.classList.add(side === "you" ? "enter" : "enterOpp");
        continue;
      }
      if (p0.card.id !== p.card.id) popAt(e, "Evolved!", "info");
      if (p.damage > p0.damage) { popAt(e, `-${p.damage - p0.damage}`); e.classList.add("hit"); }
      else if (p.damage < p0.damage) popAt(e, `+${p0.damage - p.damage}`, "heal");
      const ns = (p.status || []).filter((s) => !(p0.status || []).includes(s));
      if (ns.length) setTimeout(() => popAt(e, ns.join(" + "), "info"), 250);
    }
    // Pokémon that left play
    const gone = (a.pokemon || []).filter((p) => !p.face_down && !nowIds.has(p.card.id));
    gone.forEach((p) => {
      const ko = p.damage > 0 || b.discard.length > a.discard.length;
      const at = slotEl(side, p.slot) || document.querySelector(`#${side === "you" ? "youActive" : "oppActive"} .center`);
      popAt(at, ko ? "Knocked Out!" : "Left play", ko ? "ko" : "info");
    });
    if (b.prizes_left < a.prizes_left) {
      const pb = document.querySelector(`[data-prizes="${side}"]`);
      if (pb) { pb.classList.add("flash"); popAt(pb, `+${a.prizes_left - b.prizes_left} Prize${a.prizes_left - b.prizes_left > 1 ? "s" : ""}`, "prize"); }
    }
  }
  if (step && step.target && step.verb !== "attack") {
    const e = slotEl(step.target.side, step.target.slot);
    if (e) e.classList.add(step.who === "bot" ? "hot" : "hotYou");
  }
  if (step && step.verb === "attack" && step.who === "bot") {
    const e = document.querySelector(`.mon[data-side="opp"].a`);
    if (e) e.classList.add("hot");
  }
  if ((prev.stadium && prev.stadium.card.id) !== (next.stadium && next.stadium.card.id) && next.stadium) popAt($("stadium"), `Stadium: ${next.stadium.card.name}`, "info");
}
function caption(e) {
  const c = $("caption");
  c.innerHTML = `<span class="who ${e.who}">${e.who === "bot" ? "BOT" : "YOU"}</span><span>${esc(cap(e.text))}</span>`;
  const ml = $("midline");
  c.style.top = `${ml.offsetTop + ml.offsetHeight / 2}px`; // on the table's centre line, between the Active Spots
  c.classList.remove("hidden", "show");
  void c.offsetWidth;
  c.classList.add("show");
}
function hideCaption() { $("caption").classList.add("hidden"); }
function banner(text, who) {
  const b = $("banner");
  const ml = $("midline");
  b.style.top = `${ml.offsetTop + ml.offsetHeight / 2}px`;
  b.className = `banner ${who}`;
  b.textContent = text;
  void b.offsetWidth;
  clearTimeout(S.bannerT);
  S.bannerT = setTimeout(() => b.classList.add("hidden"), 1350);
}

// ------------------------------------------------------------------ detail panel, zoom
function showZone(title, cs, note) {
  const d = $("detail");
  const counts = new Map();
  cs.forEach((c) => { const k = c.id; if (!counts.has(k)) counts.set(k, { c, n: 0 }); counts.get(k).n++; });
  d.innerHTML = `<h3>${esc(title)}</h3><div class="sub">${cs.length} card${cs.length === 1 ? "" : "s"}${note ? " · " + esc(note) : ""}</div>`;
  const g = el("div", "zoneGrid");
  [...counts.values()].sort((a, b) => card(a.c.id).kind.localeCompare(card(b.c.id).kind) || a.c.name.localeCompare(b.c.name)).forEach(({ c, n }) => {
    const z = el("div", "zc", cardHtml(c.id, "m") + (n > 1 ? `<span class="n">×${n}</span>` : ""));
    z.title = c.name;
    z.onclick = () => showCard(c.id);
    g.appendChild(z);
  });
  d.appendChild(g);
}
function showDeck(pl, mine) {
  const d = $("detail");
  const known = pl.deck_known || [];
  d.innerHTML = `<h3>${mine ? "Your" : "Bot's"} deck</h3><div class="sub">${pl.deck_count} card${pl.deck_count === 1 ? "" : "s"}${known.length ? "" : " · order unknown"}</div>` +
    (known.length ? `<div class="small">Known positions:</div>` + known.map((k) => `<div class="small">#${k.from_top + 1} from the top: <b>${esc(k.card.name)}</b></div>`).join("") : "");
}
function showCard(id, inPlay) {
  const c = card(id);
  const t = c.text || {};
  const d = $("detail");
  let h = `<div class="thumb">${cardHtml(id, "m")}</div><h3>${esc(c.name)}</h3>`;
  const sub = [t.supertype || c.kind, ...(t.subtypes || [])].filter(Boolean).join(" · ");
  h += `<div class="sub">${esc(sub)}${c.kind === "Pokemon" ? ` · ${pip(c.type, "sm")} ${c.hp} HP` : ""}${t.evolvesFrom ? ` · from ${esc(t.evolvesFrom)}` : ""} · <span title="printing">${esc(c.key)}</span></div>`;
  if (inPlay) {
    const parts = [`${inPlay.hp_left}/${inPlay.hp} HP`];
    if (inPlay.damage) parts.push(`${inPlay.damage} damage`);
    if (inPlay.energy.length) parts.push(`Energy: ${inPlay.energy.map((e) => esc(e.name)).join(", ")}`);
    if (inPlay.tools.length) parts.push(`Tool: ${inPlay.tools.map((e) => esc(e.name)).join(", ")}`);
    if (inPlay.under.length) parts.push(`Evolved from ${inPlay.under.map((e) => esc(e.name)).join(" → ")}`);
    if ((inPlay.status || []).length) parts.push(`<b>${inPlay.status.join(", ")}</b>`);
    if ((inPlay.flags || []).length) parts.push(inPlay.flags.join(", "));
    h += `<div class="inplay">${parts.join(" · ")}</div>`;
  }
  for (const a of t.abilities || []) h += `<div class="ab"><b>${esc(a.type || "Ability")}: ${esc(a.name)}</b><p>${esc(a.text)}</p></div>`;
  const atks = t.attacks && t.attacks.length ? t.attacks : (c.attacks || []).map((a) => ({ name: a.name, cost: a.cost, damage: a.damage || "", text: "" }));
  for (const a of atks) {
    const live = inPlay && (inPlay.attacks || []).find((x) => x.name === a.name);
    h += `<div class="at"><div class="h">${costHtml(a.cost)} ${esc(a.name)}<span class="d">${esc(a.damage)}</span></div>${a.text ? `<p>${esc(a.text)}</p>` : ""}${live && live.missing > 0 ? `<p class="muted small">Needs ${live.missing} more Energy</p>` : ""}</div>`;
  }
  for (const r of t.rules || []) h += `<p class="small">${esc(r)}</p>`;
  if (c.kind === "Pokemon") {
    const wk = (t.weaknesses || []).map((w) => `${pip(w.type, "sm")} ${esc(w.value)}`).join(" ") || (c.weakness ? pip(c.weakness, "sm") : "none");
    const rs = (t.resistances || []).map((w) => `${pip(w.type, "sm")} ${esc(w.value)}`).join(" ") || (c.resistance ? pip(c.resistance, "sm") : "none");
    h += `<p class="muted small" style="clear:both">Weakness ${wk} · Resistance ${rs} · Retreat ${c.retreat ? Array.from({ length: c.retreat }, () => pip("Colorless", "sm")).join("") : "0"}${c.prizes > 1 ? ` · gives ${c.prizes} Prizes` : ""}</p>`;
  }
  if (!c.text) h += `<p class="muted small">(no printed text in the card data)</p>`;
  d.innerHTML = h;
}
function showZoom(target, id) {
  const z = $("zoom");
  z.innerHTML = cardHtml(id, "z");
  z.classList.remove("hidden");
  const r = target.getBoundingClientRect();
  const zr = z.getBoundingClientRect();
  let x = r.right + 14;
  if (x + zr.width > window.innerWidth - 8) x = r.left - zr.width - 14;
  if (x < 8) x = Math.max(8, window.innerWidth / 2 - zr.width / 2);
  let y = r.top + r.height / 2 - zr.height / 2;
  y = Math.max(56, Math.min(y, window.innerHeight - zr.height - 8));
  z.style.left = `${x}px`;
  z.style.top = `${y}px`;
}
function hideZoom() { clearTimeout(S.zoomT); $("zoom").classList.add("hidden"); }

// ------------------------------------------------------------------ log
function turnOwner(t) {
  const v = S.st && S.st.view;
  if (!v || !t) return null;
  return (t % 2 === 1) === (v.first === v.seat) ? "you" : "bot";
}
function flushLog(entries, upto) {
  const box = $("log");
  for (const e of entries || []) {
    if (e.n <= S.logN || e.n > upto) continue;
    S.logN = e.n;
    if (e.turn !== null && e.turn !== undefined && e.turn !== S.lastLogTurn) {
      S.lastLogTurn = e.turn;
      const o = turnOwner(e.turn);
      box.appendChild(el("div", "turn " + (o || ""), e.turn === 0 ? "Setup" : `Turn ${e.turn}${o ? " · " + (o === "you" ? "You" : "Bot") : ""}`));
    }
    const tag = e.who === "sys" ? "" : `<span class="vt">${VTAG[e.verb] || (e.who === "you" ? "YOU" : "BOT")}</span>`;
    box.appendChild(el("div", `e ${e.who} ${e.verb || ""}`, `${tag}<span>${e.who === "bot" ? "<b>Bot</b> " : e.who === "you" ? "<b>You</b> " : ""}${esc(e.text)}</span>`));
  }
  box.scrollTop = box.scrollHeight;
}

// ------------------------------------------------------------------ dialogs
function confirmBox(title, text, yes) {
  return new Promise((res) => {
    $("confirmTitle").textContent = title;
    $("confirmText").textContent = text || "";
    $("confirmYes").textContent = yes || "OK";
    $("confirmDlg").classList.remove("hidden");
    $("confirmYes").focus();
    const done = (v) => { $("confirmDlg").classList.add("hidden"); $("confirmYes").onclick = $("confirmNo").onclick = null; S.confirmDone = null; res(v); };
    S.confirmDone = done;
    $("confirmYes").onclick = () => done(true);
    $("confirmNo").onclick = () => done(false);
  });
}
function showOver(st) {
  const f = st.final;
  const w = f.result === "You win" ? "win" : f.result === "Draw" ? "draw" : "loss";
  $("overBadge").className = "overBadge " + w;
  $("overBadge").textContent = w === "win" ? "Victory" : w === "loss" ? "Defeat" : "Draw";
  $("overTitle").textContent = f.result;
  $("overReason").textContent = `${f.reason_text} (turn ${f.turn}).`;
  const v = st.view;
  $("overStats").textContent = `Prizes left: you ${v.you.prizes_left}, bot ${v.opp.prizes_left} · bot thinking time ${st.info.bot_seconds}s`;
  setTimeout(() => $("overDlg").classList.remove("hidden"), SPEEDS[S.speed] ? 700 : 0);
}

// ------------------------------------------------------------------ init
function setSpeed(k) {
  S.speed = k;
  document.querySelectorAll("#speedSeg button").forEach((b) => b.classList.toggle("on", +b.dataset.speed === k));
  store("ptcg_play_speed", k);
}
function setTheme(t) {
  if (t) document.documentElement.dataset.theme = t; else delete document.documentElement.dataset.theme;
  store("ptcg_play_theme", t || null);
}
function anyModalOpen() { return ["newDlg", "overDlg", "confirmDlg", "helpDlg"].some((id) => !$(id).classList.contains("hidden")); }

function bindGlobal() {
  // hover zoom on any card face
  document.addEventListener("mouseover", (ev) => {
    const t = ev.target.closest("[data-cid]");
    if (!t || t.closest("#zoom") || (t.closest(".modal") && !t.closest(".cgrid")) || !$("menu").classList.contains("hidden")) return;
    clearTimeout(S.zoomT);
    if (Date.now() < (S.noZoomUntil || 0)) return;
    S.zoomT = setTimeout(() => showZoom(t.closest(".mon, .hc, .pile, .zc, .cc, .stadiumSpot, .thumb") || t, +t.dataset.cid), 500);
  });
  document.addEventListener("mouseout", (ev) => {
    const t = ev.target.closest("[data-cid]");
    if (t && !(ev.relatedTarget && t.contains(ev.relatedTarget))) hideZoom();
  });
  document.addEventListener("mousedown", hideZoom);
  $("board").addEventListener("click", (ev) => {
    if (S.playing) { skipPlayback(); return; }
    if (!ev.target.closest(".mon, .hc, .dock, .primary, .stadiumSpot, .pile, .oppHand")) clearSel();
  });
  document.addEventListener("click", (ev) => { if (!ev.target.closest("#menu") && !ev.target.closest("#board")) closeMenu(); });
  window.addEventListener("resize", () => { fitHand(); closeMenu(); });
  document.addEventListener("keydown", (ev) => {
    if (ev.target.matches("input, select, textarea")) return;
    const k = ev.key;
    if (k === "Escape") {
      if (S.confirmDone) return S.confirmDone(false);
      if (!$("helpDlg").classList.contains("hidden")) return $("helpDlg").classList.add("hidden");
      if (!$("newDlg").classList.contains("hidden") && S.st) return $("newDlg").classList.add("hidden");
      if (!$("overDlg").classList.contains("hidden")) return $("overDlg").classList.add("hidden");
      if (!$("choiceDlg").classList.contains("hidden")) { S.peek = true; renderChoice(S.view); renderPrimary(); return; }
      hideZoom(); clearSel();
      return;
    }
    if (S.confirmDone) { if (k === "Enter") { ev.preventDefault(); S.confirmDone(true); } return; }
    if (anyModalOpen()) return;
    if (k === " " || k === "Enter") { if (S.playing) { ev.preventDefault(); skipPlayback(); } return; }
    if (k === "e" || k === "E") { ev.preventDefault(); endTurn(); return; }
    if (k === "?") { $("helpDlg").classList.remove("hidden"); return; }
    if (k === "a" || k === "A") { $("allActs").classList.toggle("hidden"); if (S.view) renderAllActs(S.view); return; }
    if (/^[1-4]$/.test(k) && S.idx) {
      const p = (S.view.you.pokemon || []).find((x) => x.active);
      const a = p && S.idx.all.find((x) => x.verb === "attack" && x.attack === +k - 1 && x.attacker === p.card.id);
      if (a) act(a.i);
    }
  });
}

async function init() {
  $("loading").classList.remove("hidden");
  $("loadingTxt").textContent = "Connecting to the game server…";
  setSpeed(load("ptcg_play_speed") ?? 1);
  setTheme(load("ptcg_play_theme"));
  try {
    const [info, decks, cards] = await Promise.all([api("/api/info"), api("/api/decks"), api("/api/cards")]);
    S.info = info; S.decks = decks;
    S.cards = []; cards.forEach((c) => (S.cards[c.id] = c));
  } catch (e) {
    $("loadingTxt").innerHTML = `<span class="err">${esc(e.message)}</span><div class="muted small">Start it with: python -I py/python/play/server.py</div>`;
    $("matchup").textContent = "Server not reachable";
    return;
  }
  $("loading").classList.add("hidden");
  $("matchup").textContent = "No game yet";
  fillArch($("youArch")); fillArch($("botArch"));
  fillDecks($("youArch"), $("youDeck")); fillDecks($("botArch"), $("botDeck"));
  $("youArch").onchange = () => fillDecks($("youArch"), $("youDeck"));
  $("botArch").onchange = () => fillDecks($("botArch"), $("botDeck"));
  $("botKind").innerHTML = S.info.bots.map((b) => `<option value="${b.id}" ${b.needs_net && !S.info.has_net ? "disabled" : ""}>${esc(b.name)}</option>`).join("");
  $("botKind").value = S.info.has_net ? "search" : "heuristic";
  $("botKind").onchange = updSims;
  $("netInfo").textContent = S.info.has_net ? `Network: ${S.info.ckpt.path} (update ${S.info.ckpt.update}) on ${S.info.device}. ${S.info.n_decks} tournament decks.` : "No network checkpoint loaded: only the Rust bots are available.";
  const o = load("ptcg_play_opts");
  if (o) {
    for (const [k, id] of [["you_arch", "youArch"], ["bot_arch", "botArch"]]) if (o[k] && [...$(id).options].some((x) => x.value === o[k])) $(id).value = o[k];
    fillDecks($("youArch"), $("youDeck")); fillDecks($("botArch"), $("botDeck"));
    if (o.bot && [...$("botKind").options].some((x) => x.value === o.bot && !x.disabled)) $("botKind").value = o.bot;
    if (o.sims) $("sims").value = o.sims;
    if (o.first) $("first").value = o.first;
    if (o.show_value === false) $("showValue").checked = false;
    if (o.images === false) $("useImages").checked = false;
  }
  updSims();
  // simple mode (default): always the strongest bot (network + search), no strength or win-estimate options;
  // add ?advanced to the URL to show them again
  if (!new URLSearchParams(location.search).has("advanced")) {
    $("botKind").value = S.info.has_net ? "search" : "heuristic";
    $("sims").value = 128;
    $("showValue").checked = false;
    $("botKind").closest("fieldset").classList.add("hidden");
  }
  $("btnNew").onclick = openNew;
  $("btnCancel").onclick = () => $("newDlg").classList.add("hidden");
  $("btnStart").onclick = startGame;
  $("btnAgain").onclick = () => { $("overDlg").classList.add("hidden"); openNew(); };
  $("btnClose").onclick = () => $("overDlg").classList.add("hidden");
  $("btnResign").onclick = resign;
  $("btnHelp").onclick = () => $("helpDlg").classList.remove("hidden");
  $("helpClose").onclick = () => $("helpDlg").classList.add("hidden");
  $("btnTheme").onclick = () => setTheme(document.documentElement.dataset.theme === "light" ? null : "light");
  $("btnAll").onclick = () => { $("allActs").classList.toggle("hidden"); renderAllActs(S.view || {}); };
  $("btnPeek").onclick = () => { S.peek = true; renderChoice(S.view); renderPrimary(); };
  $("btnUnpeek").onclick = unpeek;
  document.querySelectorAll("#speedSeg button").forEach((b) => (b.onclick = () => setSpeed(+b.dataset.speed)));
  bindGlobal();
  // resume the game of this tab after a reload (if the server still has it)
  let gid = null;
  try { gid = sessionStorage.getItem("ptcg_play_game"); } catch (e) { /* storage off */ }
  if (gid) {
    try {
      const st = await api(`/api/state?game=${encodeURIComponent(gid)}`);
      if (!st.over) { S.useImages = $("useImages").checked; await applyResponse(st); toast("Resumed your game."); return; }
    } catch (e) { /* gone: start fresh */ }
  }
  openNew();
}
init();
