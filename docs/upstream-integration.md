# Pagewise upstream integration plan

Status: in use since 2026-12-11. Results per upstream commit are recorded in
[upstream-migration-log.md](upstream-migration-log.md); the product roadmap is
[pagewise-roadmap.md](pagewise-roadmap.md). Re-checked 2026-12-11 17:30 UTC: v0.23.2 is still
the latest upstream stable tag.

## Baseline

| Item | Verified reference |
|---|---|
| PSG production | `v0.20.3`, main `78844391427195d9bb914eba2fa346db7275e244` |
| PSG integration | beta `cbd48c662c84a2c0856959684962ff9853f0ef59` (was `cbfd3431` when this plan was written) |
| Common ancestor of the two main branches | `d2916decb3d948b7e404ee839d7542692bf18d92` |
| Proposed upstream stable target | [v0.23.2](https://github.com/storytold/pdfcraft/releases/tag/v0.23.2), `1955e5635f37405e001a086eb00f06762d3296a7` |
| Post-release security/dependency candidate | [deb20c391](https://github.com/storytold/pdfcraft/commit/deb20c391c1068e6482885b698a6f564d80c5472), 2026-12-10 |
| Upstream main observed | `d1a2e37bac8975d52501f4c6611a8eb396df5776`, 2026-12-11 |

The [cross-fork comparison](https://github.com/storytold/pdfcraft/compare/WENSHAO521:main...storytold:main) reported 2,183 upstream-only and 224 PSG-only commits. These counts are for the two main branches, not the stable tag. Do not assume that a release-note item is absent in PSG; inspect the actual changes and existing tests before importing it.

## Integration policy

- Start from beta in an isolated integration branch. Inventory the PSG-only changes from the common ancestor and compare against the pinned stable target. Retain provenance for upstream commits and contributors.
- Do not replace the workspace wholesale or merge upstream main blindly. Prefer coherent subsystem changes with their prerequisites and tests. Where upstream refactors span several crates, evaluate a three-way merge in an isolated branch before deciding between merging and selective porting.
- Preserve PSG app IDs, MSI UpgradeCode, package names, asset stems, update channels, signing verification, settings locations, UI branding, localization, AI provider privacy controls and product website. Never import upstream trademarks or release credentials. Keep required third-party notices and SPDX attribution.
- Keep the Academic product retired; its reserved identifiers and historical releases must remain intact. Any removal of source or workspace membership is a separate reviewed change with migration and build checks.
- Do not copy upstream CI or publishing settings wholesale; use a separate CI PR when necessary. Investigate the cancelled macOS nightly gate without treating skipped scheduled installer jobs as failed builds.
- Upstream and PSG version numbers are independent. Choose PSG release numbering only after feature scope and tests are known. Do not tag or publish from integration work.

## Candidate queue

| Priority | Candidate | Upstream reference | Acceptance | Status (2026-12-11) |
|---|---|---|---|---|
| P0 | Dependency and advisory review (p521, ecdsa, serde) | [#9602](https://github.com/storytold/pdfcraft/pull/9602) | Review lockfile diff, affected versions, licenses; cargo deny and signature tests | In beta (#66) |
| P0 | Commit edited text and form fields before focus changes | [v0.23.1](https://github.com/storytold/pdfcraft/releases/tag/v0.23.1), [#8994](https://github.com/storytold/pdfcraft/pull/8994) | Edit, switch fields, save, reopen, compare text/values; undo remains correct | Not affected; tests ported in #67 |
| P0 | Windows installer and GPU startup review | [#8791](https://github.com/storytold/pdfcraft/pull/8791), [v0.23.1](https://github.com/storytold/pdfcraft/releases/tag/v0.23.1) | PSG-specific installer upgrade and clean install, Open With, older GPU smoke test | GPU part ported in #68; installer change not affected (no custom actions) |
| P1 | CMYK blend and printer profile handling | [#7031](https://github.com/storytold/pdfcraft/pull/7031), [#6853](https://github.com/storytold/pdfcraft/pull/6853) | Independent CMYK rendering oracle and profile-aware print regression; not PDF/X certification | #6853 in #74; #7031 not reviewed yet |
| P1 | OCR selection and retained source fonts | [#8906](https://github.com/storytold/pdfcraft/pull/8906), [#6842](https://github.com/storytold/pdfcraft/pull/6842) | Search, select, edit, save and reopen with no lost glyphs | Font substitution for glyphless OCR text in #77 |
| P1 | Full-screen workspace, dock, navigation and rulers | [#8302](https://github.com/storytold/pdfcraft/pull/8302), [#8565](https://github.com/storytold/pdfcraft/pull/8565), [#8989](https://github.com/storytold/pdfcraft/pull/8989), [#4428](https://github.com/storytold/pdfcraft/pull/4428) | UI checks at multiple scales, small windows and PSG languages | Waits on a craft-libs upgrade |
| P2 | Tab groups, split panes, automation and attachment handling | [v0.23.0](https://github.com/storytold/pdfcraft/releases/tag/v0.23.0) | Verify applicability to PSG and add focused regressions | Not reviewed |
| Defer | Flatpak OCI publishing and nightly release infrastructure | [#9626](https://github.com/storytold/pdfcraft/pull/9626) | Separate product decision; no change to existing release channels | Deferred |

## Gates

1. Baseline: record current failures, run locked workspace checks, verify product matrix and source/asset attribution.
2. Per subsystem: review dependency graph and diff, preserve licenses, run focused failing-before/passing-after tests, and inspect saved/reopened PDFs. Use independent rendering/text extraction where relevant.
3. Full integration: cargo fmt, clippy, cargo xtask ci, cargo deny, product identity checks, release-check without publication and installation/upgrade tests on Windows, macOS and Linux.
4. Regression: representative CJK and Latin documents, embedded fonts, forms, redaction, digital signatures, page reordering, OCR, large documents, printing and PSG update asset signature validation.
5. Review and beta: only promote after the above checks pass and any unresolved failures are disclosed; publication requires owner approval.

References: [PSG product manifest](../packaging/products.toml), [PSG changelog](../CHANGELOG.md), [upstream releases](https://github.com/storytold/pdfcraft/releases).

The status column reports pull requests, not releases. A ported change counts as done only after its pull request merges and the full gates above pass on beta.
