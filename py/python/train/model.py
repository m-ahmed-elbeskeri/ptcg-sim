"""Deck-conditioned entity transformer for ptcg_py observations.

State tokens (GAME, PLAYER, POKEMON, CARD, HIDDEN, DECKLIST) are embedded from
  - categorical fields (kind-specific tables for phase / zone / owner / slot / choice kind ...),
  - card-id fields through a shared card vector = learned id embedding + name embedding +
    projection of the static card_table() features (scaled per field),
  - numeric fields through an MLP of [tok_float, one-hot kind],
and run through a pre-LN transformer encoder. The decklist tokens are part of the sequence, so
every layer is deck-conditioned.

Each legal action token is embedded the same way, concatenated with the trunk outputs it points
at (source token, target token, GAME token), refined by one cross-attention block over the
encoded state and scored by an MLP -> masked softmax policy.

Heads (pooled = [GAME token output, masked mean]):
  value       logit of P(acting seat wins)
  opp_verb    opponent's next action verb (aux)
  opp_card    opponent's next action source card (aux)
  opp_hand    distribution over the opponent's hidden hand cards (aux, self-play labels)
  opp_deck    distribution over the opponent's decklist (aux, self-play labels)
Card-valued heads are tied to the card vectors (logits = proj(pooled) @ card_vec.T).
"""
import math

import torch
import torch.nn as nn
import torch.nn.functional as F

NCAT = 64  # categorical values are clamped into [0, NCAT)


def card_static_features(ci, cf):
    """card_table() -> (n_cards + 1, F) float features with a zero row 0 (= no card)."""
    ci = torch.as_tensor(ci, dtype=torch.long)
    cf = torch.as_tensor(cf, dtype=torch.float32)

    def oh(x, n):
        return F.one_hot(x.clamp(0, n - 1), n).float()

    feats = torch.cat(
        [
            cf,
            oh(ci[:, 0], 8),  # kind
            oh(ci[:, 1], 4),  # stage
            oh(ci[:, 2], 16),  # type + 1
            oh(ci[:, 3], 16),  # weakness + 1
            oh(ci[:, 4], 16),  # resistance + 1
            (ci[:, 5:6].float() / 4.0),  # retreat
            (ci[:, 6:7].float() / 3.0),  # prizes
        ],
        dim=1,
    )
    feats = torch.cat([torch.zeros(1, feats.shape[1]), feats], 0)
    names = torch.cat([torch.zeros(1, dtype=torch.long), ci[:, 7] + 1])
    return feats, names


def mha(attn, q, kv, keep):
    """nn.MultiheadAttention `attn` (batch_first, same parameters / checkpoint keys) computed with
    F.scaled_dot_product_attention and a boolean key mask `keep` (B, 1, 1, Tk), True = attend.
    Identical results (bit-exact in fp32) to nn.MultiheadAttention / nn.TransformerEncoder with
    key_padding_mask, without their per-call mask canonicalisation and eval fast-path branches, so the
    same code path runs eager, in training and inside CUDA graphs (ppo.TrainGraphs / InferGraphs)."""
    B, Tq, d = q.shape
    Tk = kv.shape[1]
    H = attn.num_heads
    w, b = attn.in_proj_weight, attn.in_proj_bias
    if q is kv:
        qh, kh, vh = F.linear(q, w, b).view(B, Tq, 3, H, d // H).permute(2, 0, 3, 1, 4).unbind(0)
    else:
        qh = F.linear(q, w[:d], b[:d]).view(B, Tq, H, d // H).transpose(1, 2)
        kh, vh = F.linear(kv, w[d:], b[d:]).view(B, Tk, 2, H, d // H).permute(2, 0, 3, 1, 4).unbind(0)
    o = F.scaled_dot_product_attention(qh, kh, vh, attn_mask=keep)
    return attn.out_proj(o.transpose(1, 2).reshape(B, Tq, d))


def encoder_layer(layer, x, keep):
    """Pre-LN nn.TransformerEncoderLayer (norm_first, gelu, no dropout) via mha()."""
    xn = layer.norm1(x)
    x = x + mha(layer.self_attn, xn, xn, keep)
    return x + layer.linear2(F.gelu(layer.linear1(layer.norm2(x))))


class Block(nn.Module):
    """Pre-LN cross-attention + MLP block (queries = actions, keys = state tokens)."""

    def __init__(self, d, heads, ff):
        super().__init__()
        self.ln_q = nn.LayerNorm(d)
        self.ln_kv = nn.LayerNorm(d)
        self.attn = nn.MultiheadAttention(d, heads, batch_first=True)
        self.ln2 = nn.LayerNorm(d)
        self.mlp = nn.Sequential(nn.Linear(d, ff), nn.GELU(), nn.Linear(ff, d))

    def forward(self, q, kv, keep):
        """keep: (B, 1, 1, T) bool, True = real state token."""
        q = q + mha(self.attn, self.ln_q(q), self.ln_kv(kv), keep)
        return q + self.mlp(self.ln2(q))


class PTCGNet(nn.Module):
    def __init__(self, card_ints, card_floats, layout, d=192, layers=4, heads=6, ff=512, n_verbs=None):
        super().__init__()
        self.d = d
        self.lay = layout
        feats, names = card_static_features(card_ints, card_floats)
        self.register_buffer("card_feats", feats, persistent=False)
        self.register_buffer("card_names", names, persistent=False)
        self.n_cards1 = feats.shape[0]  # n_cards + 1
        n_names = int(names.max()) + 1
        nk = max(layout["kinds"].values()) + 1
        self.nk = nk
        self.NI, self.NF, self.NAI, self.NAF = layout["NI"], layout["NF"], layout["NAI"], layout["NAF"]
        self.n_verbs = n_verbs or len(layout["verbs"])
        self.game_kind = layout["kinds"]["game"]

        # --- card vectors
        self.card_id = nn.Embedding(self.n_cards1, d)
        self.card_name = nn.Embedding(n_names, d)
        self.card_mlp = nn.Sequential(nn.Linear(feats.shape[1], d), nn.GELU(), nn.Linear(d, d))
        nn.init.normal_(self.card_id.weight, std=0.02)
        nn.init.normal_(self.card_name.weight, std=0.02)

        # --- state tokens: which (kind, field) holds a card id
        k = layout["kinds"]
        cmask = torch.zeros(nk, self.NI, dtype=torch.bool)
        for kk, fields in [("game", [1, 7]), ("player", [1, 5]), ("pokemon", [1, 5, 6, 7]), ("card", [1]), ("decklist", [1])]:
            for f in fields:
                cmask[k[kk], f] = True
        self.register_buffer("cmask", cmask, persistent=False)
        self.tok_cat = nn.Embedding(nk * self.NI * NCAT, d)
        nn.init.normal_(self.tok_cat.weight, std=0.02)
        self.card_field_idx = [f for f in range(self.NI) if bool(cmask[:, f].any())]
        # as a device tensor: indexing with a Python list copies it host -> device every call (a sync,
        # and not allowed inside a CUDA graph capture)
        self.register_buffer("card_field_t", torch.tensor(self.card_field_idx, dtype=torch.long), persistent=False)
        self.tok_gate = nn.Parameter(torch.full((self.NI, d), 0.5))  # per-field scale of the card vector
        self.tok_num = nn.Sequential(nn.Linear(self.NF + nk, d), nn.GELU(), nn.Linear(d, d))
        self.tok_ln = nn.LayerNorm(d)

        enc = nn.TransformerEncoderLayer(d, heads, ff, dropout=0.0, activation="gelu", batch_first=True, norm_first=True)
        self.trunk = nn.TransformerEncoder(enc, layers, enable_nested_tensor=False)
        self.trunk_ln = nn.LayerNorm(d)

        # --- action tokens: fields 1, 4, 7 are cards; 0, 2, 3, 5, 6 categorical; 8, 9 token pointers
        self.act_card_fields = [1, 4, 7]
        self.act_cat_fields = [0, 2, 3, 5, 6]
        self.act_cat = nn.Embedding(len(self.act_cat_fields) * NCAT, d)
        nn.init.normal_(self.act_cat.weight, std=0.02)
        self.act_gate = nn.Parameter(torch.full((3, d), 0.5))
        self.act_num = nn.Linear(self.NAF, d)
        self.act_in = nn.Sequential(nn.LayerNorm(4 * d), nn.Linear(4 * d, d), nn.GELU(), nn.Linear(d, d))
        self.act_block = Block(d, heads, ff)
        self.act_out = nn.Sequential(nn.LayerNorm(d), nn.Linear(d, d), nn.GELU(), nn.Linear(d, 1))

        # --- heads
        self.pool_ln = nn.LayerNorm(2 * d)
        self.value = nn.Sequential(nn.Linear(2 * d, d), nn.GELU(), nn.Linear(d, 1))
        self.opp_verb = nn.Sequential(nn.Linear(2 * d, d), nn.GELU(), nn.Linear(d, self.n_verbs))
        self.opp_card = nn.Sequential(nn.Linear(2 * d, d), nn.GELU(), nn.Linear(d, d))
        self.opp_hand = nn.Sequential(nn.Linear(2 * d, d), nn.GELU(), nn.Linear(d, d))
        self.opp_deck = nn.Sequential(nn.Linear(2 * d, d), nn.GELU(), nn.Linear(d, d))

    # ------------------------------------------------------------------
    def card_vectors(self):
        v = self.card_id.weight + self.card_name(self.card_names) + self.card_mlp(self.card_feats)
        v = v.clone()
        v[0] = 0.0
        return v  # (n_cards + 1, d)

    @staticmethod
    def gather(h, idx):
        """h (B, T, d), idx (B, A) with -1 = none -> (B, A, d), zero where idx < 0."""
        safe = idx.clamp(min=0, max=h.shape[1] - 1)
        g = torch.gather(h, 1, safe.unsqueeze(-1).expand(-1, -1, h.shape[-1]))
        return g * (idx >= 0).unsqueeze(-1).to(g.dtype)

    def encode(self, ti, tf, tlen, cv):
        B, T, _ = ti.shape
        kind = ti[..., 0].clamp(0, self.nk - 1)
        x = self.tok_num(torch.cat([tf, F.one_hot(kind, self.nk).to(tf.dtype)], -1))
        cm = self.cmask[kind]  # (B, T, NI) which fields hold a card id for this kind
        f = torch.arange(1, self.NI, device=ti.device)
        v = ti[..., 1:]
        is_card = cm[..., 1:]
        # categorical fields: one embedding_bag (sum) over the NI-1 fields -> few kernels, no (B,T,NI,d) tensor
        cat_idx = (kind.unsqueeze(-1) * self.NI + f) * NCAT + torch.where(is_card, 0, v.clamp(0, NCAT - 1))
        x = x + F.embedding_bag(cat_idx.reshape(-1, self.NI - 1), self.tok_cat.weight, mode="sum").view(B, T, -1)
        # card fields: the card vector scaled per field, as one stacked table
        cf_ = self.card_field_t
        n1 = self.n_cards1
        ext = (cv.unsqueeze(0) * self.tok_gate.index_select(0, cf_).unsqueeze(1)).reshape(len(cf_) * n1, -1)
        cid = ti.index_select(-1, cf_)  # (B, T, nf)
        cid = torch.where(cm.index_select(-1, cf_), cid.clamp(0, n1 - 1), 0) + torch.arange(len(cf_), device=ti.device) * n1
        x = x + F.embedding_bag(cid.reshape(-1, len(cf_)), ext, mode="sum").view(B, T, -1).to(x.dtype)
        x = self.tok_ln(x)
        pad = torch.arange(T, device=ti.device).unsqueeze(0) >= tlen.unsqueeze(1)
        keep = (~pad)[:, None, None, :]
        for layer in self.trunk.layers:  # same weights as nn.TransformerEncoder, fused SDPA attention
            x = encoder_layer(layer, x, keep)
        h = self.trunk_ln(x)
        h = h.masked_fill(pad.unsqueeze(-1), 0.0)
        n = tlen.clamp(min=1).to(h.dtype).unsqueeze(-1)
        pooled = self.pool_ln(torch.cat([h[:, 0], h.sum(1) / n], -1))
        return h, keep, pooled

    def forward(self, ti, tf, tlen, ai, af, amask, aux=False):
        """ti (B,T,NI) long, tf (B,T,NF), tlen (B,), ai (B,A,NAI) long, af (B,A,NAF), amask (B,A) bool.
        Returns (logits (B,A) float32 with -inf at illegal, value_logit (B,), aux dict or None)."""
        cv = self.card_vectors()
        h, keep, pooled = self.encode(ti, tf, tlen, cv)
        # action tokens
        B, A = ai.shape[:2]
        a = self.act_num(af)
        cat = torch.stack([ai[..., f].clamp(0, NCAT - 1) + j * NCAT for j, f in enumerate(self.act_cat_fields)], -1)
        a = a + F.embedding_bag(cat.reshape(-1, len(self.act_cat_fields)), self.act_cat.weight, mode="sum").view(B, A, -1)
        n1 = self.n_cards1
        nf = len(self.act_card_fields)
        ext = (cv.unsqueeze(0) * self.act_gate.unsqueeze(1)).reshape(nf * n1, -1)
        cid = torch.stack([ai[..., f].clamp(0, n1 - 1) for f in self.act_card_fields], -1) + torch.arange(nf, device=ai.device) * n1
        a = a + F.embedding_bag(cid.reshape(-1, nf), ext, mode="sum").view(B, A, -1).to(a.dtype)
        hs = self.gather(h, ai[..., 8])
        ht = self.gather(h, ai[..., 9])
        hg = h[:, :1].expand(-1, a.shape[1], -1)
        a = self.act_in(torch.cat([a, hs, ht, hg], -1))
        a = self.act_block(a, h, keep)
        logits = self.act_out(a).squeeze(-1).float()
        logits = logits.masked_fill(~amask, float("-inf"))
        value = self.value(pooled).squeeze(-1).float()
        out_aux = None
        if aux:
            cvt = cv.to(pooled.dtype)
            out_aux = {
                "opp_verb": self.opp_verb(pooled).float(),
                "opp_card": (self.opp_card(pooled) @ cvt.t()).float(),
                "opp_hand": (self.opp_hand(pooled) @ cvt.t()).float(),
                "opp_deck": (self.opp_deck(pooled) @ cvt.t()).float(),
            }
        return logits, value, out_aux


def build_model(env_or_tables, layout, cfg):
    if isinstance(env_or_tables, tuple):
        ci, cf = env_or_tables
    else:
        ci, cf = env_or_tables.card_table()
    m = cfg.get("model", {})
    return PTCGNet(ci, cf, layout, d=m.get("d", 192), layers=m.get("layers", 4), heads=m.get("heads", 6), ff=m.get("ff", 512))


def n_params(model):
    return sum(p.numel() for p in model.parameters())
