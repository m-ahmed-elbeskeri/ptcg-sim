# Notes for Claude sessions on this repo

Read `HANDOFF.md` first: project status, setup on a new PC, checkpoints (GitHub release `checkpoints-2026-12`,
`bash tools/get_checkpoints.sh`), the full training history and learnings, the vast.ai routine and the agreed next step.

- The repo is PUBLIC on GitHub: never commit secrets, vast box IPs/SSH ports or API keys.
- Judge bot progress by checkpoint head-to-heads (`evals/2026-11-11/h2h.py`, fresh `--out` file) and the deck
  builder; the meta check is off by the user's choice.
- Training lr: never stretch the cosine on a resume (see HANDOFF.md section 5).
- Detailed docs for every component: `py/README.md`.
