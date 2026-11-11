#!/bin/bash
# Q5 laptop A/B: three arms from u3754, the SAME number of PPO updates each (60: u3754 -> u3814, 64 envs x 32 steps =
# 2048 samples per update, ~123k samples per arm; ppo_stop_at keeps the LR / entropy schedule unchanged), same seed.
# Bindings: py/ptcg_py.pyd in the main checkout was a Nov 9 build without VecEnv.cell_features/snapshot/restore (the
# restarts arm crashed); all three arms ran with the build of commit 41b3b64 (= main HEAD for py/src and src) from
# .claude/worktrees/agent-ac4ea8d48e061e883/py/ptcg_py.pyd, copied in for this run (the old file was restored after).
cd /c/Users/A/Downloads/PokemonTCG
R=py/python/train/runs; T=py/python/train/train.py; C=evals/2026-11-11/ab_laptop.yaml
for n in ab_base ab_rs ab_lam; do rm -f $R/$n/*.csv $R/$n/prev.pt $R/$n/best.pt; cp $R/vast_next/latest.pt $R/$n/latest.pt; done
S="ppo_stop_at=3814"
python -I -u $T --config $C --name ab_base --set $S > evals/2026-11-11/q5_ab_base.log 2>&1
python -I -u $T --config $C --name ab_rs --set $S restarts.prob=0.15 > evals/2026-11-11/q5_ab_rs.log 2>&1
python -I -u $T --config $C --name ab_lam --set $S ppo.lam=0.98 > evals/2026-11-11/q5_ab_lam.log 2>&1
python -I -u evals/2026-11-11/q5_eval.py --arms u3754=$R/vast_next/latest.pt base=$R/ab_base/latest.pt rs=$R/ab_rs/latest.pt lam=$R/ab_lam/latest.pt \
  --games 2048 --bgames 128 --out evals/2026-11-11/q5_eval.jsonl > evals/2026-11-11/q5_eval.log 2>&1
echo Q5 DONE >> evals/2026-11-11/q5_eval.log
