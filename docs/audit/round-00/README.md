# Round 00 — Global audit of PSG PDF / Pagewise

Audit of the code as it is on `beta` `9c6467fa2` (the same tree as `main` `c7a6051a0`,
v0.21.0), taken on 2026-12-15. Every claim points at a file, a line, a command output or a
commit. Where the existing docs and the code disagree, the code wins, and the disagreement is
listed in the architecture audit.

| File | What it holds |
|---|---|
| [01-architecture-audit.md](01-architecture-audit.md) | Branches and PRs, workspace shape, layering, duplicated engines, docs that disagree with the code |
| [02-feature-matrix.md](02-feature-matrix.md) | What ships, what is partial, what is library-only and what is missing, by area; printing in detail |
| [03-tech-debt.md](03-tech-debt.md) | Debts with severity and the round that takes them |
| [04-upstream-migration-matrix.md](04-upstream-migration-matrix.md) | Distance to upstream storytold/pdfcraft, what to port, what not to take |
| [05-security-licence-audit.md](05-security-licence-audit.md) | cargo-deny and cargo-audit results, licence and supply-chain gaps |
| [06-performance-baseline.md](06-performance-baseline.md) | Build time and the workspace test baseline on this commit |
| [07-roadmap.md](07-roadmap.md) | Round-by-round plan, PR units and the decisions that need the owner |

This round changes no code. Fixes it found are planned as separate PRs in the roadmap.

Status words used across these files: Planned / In Development / In Review / Verified /
Merged / Released / Blocked. Nothing here is marked Verified on a real printer; the audit
read the code and ran the automated checks only.
