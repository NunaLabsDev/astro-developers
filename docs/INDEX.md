# ASTRO Developers Documentation Index

Fast lookup index for `NunaLabsDev/astro-developers`. All paths are self-contained inside this repository.

## Core Guides

| Document | Purpose | Status |
| :--- | :--- | :--- |
| [README.md](../README.md) | Public landing page: Open-Interfaces model, npm packages, live URLs & Mainnet contract IDs | Active |
| [VISION.md](VISION.md) | NunaLabs architecture boundaries, non-custodial guarantees & IP transparency charter | Active |
| [ASTROCONNECT_V1.md](ASTROCONNECT_V1.md) | Developer integration guide for `@astrowallet/connect` and `@astrowallet/security-shield` | Active |
| [GROUP_DROPS_AND_RELAY.md](GROUP_DROPS_AND_RELAY.md) | Sender-funded Group Drops (`5` modes), Open Community Relay v1 (`byo_relay`), `creator_direct`, `i2_` links & `/d/[id]` | Active |
| [MCP_AGENTS.md](MCP_AGENTS.md) | Streamable HTTP `/mcp` server specs, JSON-RPC tool schemas, `/llms.txt` & x402 agent flows | Active |
| [SECURITY.md](../SECURITY.md) | Non-custodial guarantees, WASM hash verification & private vulnerability disclosure | Active |
| [TRADEMARK.md](../TRADEMARK.md) | NunaLabs & ASTRO brand usage policy | Active |

## Code, Examples & Contracts

| Path | Description | License |
| :--- | :--- | :--- |
| [examples/astroconnect-login-and-swap.ts](../examples/astroconnect-login-and-swap.ts) | End-to-end SEP-53 login, offline proof check, AstroDex swap quote & Clear-Sign approval | MIT |
| [examples/stellar-wallets-kit.ts](../examples/stellar-wallets-kit.ts) | Drop-in `@creit.tech/stellar-wallets-kit` module adapter for Telegram Mini Apps | MIT |
| [examples/security-shield-scan.ts](../examples/security-shield-scan.ts) | Standalone pre-sign XDR decoding, Soroban simulation & Clear-Sign verdict check | MIT |
| [examples/community-sponsor-relay.ts](../examples/community-sponsor-relay.ts) | Reference Cloudflare Worker skeleton for an independent `byo_relay` Group Drop sponsor server | MIT |
| [examples/mcp-config.json](../examples/mcp-config.json) | Ready-to-use MCP configuration for Claude Desktop, Cursor, and Antigravity | MIT |
| [contracts/claim-escrow/README.md](../contracts/claim-escrow/README.md) | Build, test & WASM SHA-256 verification guide for `ClaimEscrow V3.1` | Source-Available |
