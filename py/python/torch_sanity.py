"""PyTorch sanity check: one forward pass of a small deck-conditioned transformer over the env's
tokens (policy logits over legal action tokens + a value). Trains nothing. Skips if torch is missing.

    python -I py/python/torch_sanity.py
"""
import os
import site
import sys

# python -I drops the script's folder and the user site-packages (where numpy/torch may live) from sys.path
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
if site.getusersitepackages() not in sys.path:
    sys.path.append(site.getusersitepackages())

import sys

import numpy as np

from common import default_decks, default_pool, ptcg_py

try:
    import torch
    import torch.nn as nn
except ImportError:
    print("torch not installed: skipping")
    sys.exit(0)


class Net(nn.Module):
    def __init__(self, n_cards, lay, d=128, layers=2, heads=4):
        super().__init__()
        nz = max(lay["zones"].values()) + 1
        nk = max(lay["kinds"].values()) + 1
        n_slots = lay["N_SLOTS"]
        self.card = nn.Embedding(n_cards + 1, d)  # id + 1, 0 = none
        self.kind = nn.Embedding(nk, d)
        self.zone = nn.Embedding(nz + 8, d)
        self.owner = nn.Embedding(2, d)
        self.slot = nn.Embedding(n_slots + 1, d)
        self.small = nn.Embedding(64, d)  # GAME token's categorical fields (phase, choice kind, …)
        self.num = nn.Linear(lay["NF"], d)
        enc = nn.TransformerEncoderLayer(d, heads, 4 * d, batch_first=True, dropout=0.0)
        self.trunk = nn.TransformerEncoder(enc, layers)
        self.verb = nn.Embedding(len(lay["verbs"]), d)
        self.side = nn.Embedding(3, d)
        self.opt = nn.Embedding(64, d)
        self.anum = nn.Linear(lay["NAF"], d)
        self.act_mlp = nn.Sequential(nn.Linear(3 * d, d), nn.ReLU(), nn.Linear(d, d))
        self.value = nn.Sequential(nn.Linear(d, d), nn.ReLU(), nn.Linear(d, 1))
        self.game_kind = lay["kinds"]["game"]

    def gather(self, h, idx):
        # h (B, T, d), idx (B, A) with -1 = none -> (B, A, d) zeros for none
        safe = idx.clamp(min=0)
        g = torch.gather(h, 1, safe.unsqueeze(-1).expand(-1, -1, h.shape[-1]))
        return g * (idx >= 0).unsqueeze(-1)

    def forward(self, ti, tf, tlen, ai, af, amask):
        B, T, _ = ti.shape
        is_game = (ti[..., 0] == self.game_kind)
        x = self.kind(ti[..., 0]) + self.card(ti[..., 1]) + self.num(tf)
        # field 2/3/4 mean zone/owner/slot except on the GAME token (phase, choice kind, purpose)
        x = x + torch.where(is_game.unsqueeze(-1), self.small(ti[..., 2].clamp(max=63)), self.zone(ti[..., 2].clamp(max=self.zone.num_embeddings - 1)))
        x = x + torch.where(is_game.unsqueeze(-1), self.small(ti[..., 3].clamp(max=63)), self.owner(ti[..., 3].clamp(0, 1)))
        x = x + self.slot(ti[..., 4].clamp(0, self.slot.num_embeddings - 1)) * (~is_game).unsqueeze(-1)
        x = x + self.card(ti[..., 5]) * 0.5  # tool / pending
        pad = torch.arange(T, device=ti.device)[None, :] >= tlen[:, None]
        h = self.trunk(x, src_key_padding_mask=pad)
        g = h[:, 0]  # the GAME token is always first
        a = self.verb(ai[..., 0]) + self.card(ai[..., 1]) + self.side(ai[..., 2]) + self.card(ai[..., 4]) + self.opt(ai[..., 5].clamp(max=63)) + self.anum(af)
        a = torch.cat([a, self.gather(h, ai[..., 8]), self.gather(h, ai[..., 9])], -1)
        a = self.act_mlp(a)
        logits = (a * g.unsqueeze(1)).sum(-1) / a.shape[-1] ** 0.5
        logits = logits.masked_fill(~amask, float("-inf"))
        return logits, self.value(g).squeeze(-1)


def main():
    lay = ptcg_py.layout()
    env = ptcg_py.VecEnv(default_pool(), default_decks(), n_envs=64, seed=3)
    env.reset()
    rng = np.random.default_rng(0)
    for _ in range(30):  # get some games into the middle
        n = env.observe()["n_actions"]
        env.step((rng.random(n.shape[0]) * n).astype(np.int64))
    o = env.observe()
    dev = "cuda" if torch.cuda.is_available() else "cpu"
    t = lambda k, dt: torch.as_tensor(np.ascontiguousarray(o[k]), dtype=dt, device=dev)
    net = Net(env.n_cards, lay).to(dev)
    print(f"params {sum(p.numel() for p in net.parameters()) / 1e6:.2f}M on {dev}")
    with torch.no_grad():
        logits, v = net(t("tok_int", torch.long), t("tok_float", torch.float32), t("tok_len", torch.long),
                        t("act_int", torch.long), t("act_float", torch.float32), t("act_mask", torch.bool))
    probs = torch.softmax(logits, -1)
    assert torch.isfinite(v).all()
    assert torch.allclose(probs.sum(-1), torch.ones_like(v), atol=1e-4)
    assert (probs[~t("act_mask", torch.bool)] == 0).all()
    acts = torch.multinomial(probs, 1).squeeze(-1).cpu().numpy()
    env.step(acts)
    print(f"logits {tuple(logits.shape)}  value {tuple(v.shape)}  mean tokens {o['tok_len'].mean():.1f}  "
          f"mean legal actions {o['n_actions'].mean():.1f}  ok")


if __name__ == "__main__":
    main()
