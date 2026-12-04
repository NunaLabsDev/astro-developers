# astro-developers Agent Guide

Public NunaLabs ASTRO Developer Hub, Open-Interface documentation, TypeScript SDK examples, MCP configs, and auditable Soroban smart contracts (`NunaLabsDev/astro-developers`).

## Boundaries & Workflow
- **Public repository**: NEVER add proprietary application code (`apps/pwa`, `apps/tma`, `apps/server`), private visual tokens (`@astrowallet/ui-tokens`), `.env*`, or secrets here.
- Standalone repository; keep all code, contracts, and links 100% self-contained (zero `../` links outside this repo, zero machine-local paths).
- Check [docs/INDEX.md](docs/INDEX.md) or run `astro-docs toc` (`rg --files -g '*.md'` fallback) before reading docs.
- Keep docs concise (<= 250 lines unless indexed in `docs/INDEX.md`) and run `astro-docs lint` after documentation edits.

## Licensing Boundaries
- `docs/` and `examples/`: Permissive MIT terms ([LICENSE](LICENSE)).
- `contracts/`: Source-available audit & verification terms ([LICENSE-CONTRACTS](LICENSE-CONTRACTS)).
- Brand names, logos, and mascot assets remain exclusive NunaLabs property ([TRADEMARK.md](TRADEMARK.md)).

## Verification Commands
- Examples typecheck: `cd examples && npm ci && npm run typecheck`
- Contract tests: `cd contracts/claim-escrow && cargo test`
- Docs hygiene: `astro-docs lint`
