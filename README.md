# NunaLabs ASTRO Developer Hub

Official public documentation, open integration SDKs, Model Context Protocol (**MCP**) specifications for AI agents, runnable TypeScript examples, and auditable Soroban smart contracts for the **NunaLabs ASTRO** ecosystem on **Stellar** (`AstroWallet` + `AstroDex`).

---

## Transparency & Intellectual Property Model

NunaLabs follows the **"Open Interfaces, Verifiable Contracts, Proprietary Product"** architecture used by institutional DeFi & wallet teams:

| Layer | Visibility | License | Where to Access |
| :--- | :--- | :--- | :--- |
| **Developer SDKs** (`@astrowallet/connect`, `@astrowallet/security-shield`) | **100% Public** | MIT | [npmjs.com/org/astrowallet](https://www.npmjs.com/org/astrowallet) |
| **On-Chain Soroban Contracts** (`ClaimEscrow V3.1`) | **100% Public & Auditable** | [Source-Available Audit License](LICENSE-CONTRACTS) *(converts to Apache-2.0 on 2030-12-04)* | [`contracts/claim-escrow/`](contracts/claim-escrow/) |
| **Live Public APIs, MCP Servers & Discovery** | **100% Public (CORS)** | Open HTTP / JSON-RPC / SEP Standards | `/mcp`, `/openapi.json`, `/llms.txt`, `/.well-known/stellar.toml` |
| **Integration Docs & Examples** | **100% Public** | [MIT](LICENSE) | [`docs/`](docs/) · [`examples/`](examples/) |
| **Core Applications, Backend Workers & Liquid Glass UI** (`AstroWallet`, `AstroDex`, `@astrowallet/ui-tokens`) | **Private** | Proprietary — Copyright NunaLabs | Protected private repos (`TRADEMARK.md`) |

---

## Published Public npm Packages

Install directly from npmjs.org — zero private registry required:

```bash
npm install @astrowallet/connect @astrowallet/security-shield
```

| Package | Version | Purpose |
| :--- | :--- | :--- |
| **`@astrowallet/connect`** | `1.0.0` | Zero-dependency (~7 KB) **AstroConnect v1** SDK for Stellar & Soroban Telegram Mini Apps: SEP-53 offline login verification, `signTransaction`, `signMessage`, `signAuthEntry`, `AstroID` resolution, and `@creit.tech/stellar-wallets-kit` drop-in module. Telegram ToS §7.3–7.4 compliant. |
| **`@astrowallet/security-shield`** | `1.0.0` | Zero-WASM Stellar Classic + Soroban pre-sign transaction decoder, recursive `subInvocations` inspector, RPC `simulateTransaction` balance-diff analyzer, CAP-38 Liquidity Pool Clear-Sign summaries, SEP-29 memo checks, and SEP-42 anti-spoof validation. |

---

## Live Public Endpoints (Mainnet & Testnet)

Pass header `X-Astro-Network: testnet` on AstroWallet endpoints (or `?net=testnet` on AstroDex endpoints) to target Stellar Testnet.

| Surface | AstroWallet (Pillar 1 — Custody & SSO Hub) | AstroDex (Pillar 3 — DEX Aggregator & Scanner) |
| :--- | :--- | :--- |
| **Telegram Mini App** | [`t.me/AstroWalletAppBot/wallet`](https://t.me/AstroWalletAppBot/wallet) | [`t.me/AstroDexBot`](https://t.me/AstroDexBot) |
| **MCP Server (AI Agents)** | `https://astro-wallet.pages.dev/mcp` | `https://astrodex.pages.dev/mcp` |
| **OpenAPI 3.1 Spec** | `https://astro-wallet.pages.dev/openapi.json` | `https://astrodex.pages.dev/openapi.json` |
| **Machine Context (`llms.txt`)** | `https://astro-wallet.pages.dev/llms.txt` | `https://astrodex.pages.dev/llms.txt` |
| **SEP-0001 `stellar.toml`** | `https://astro-wallet.pages.dev/.well-known/stellar.toml` | `https://astrodex.pages.dev/.well-known/stellar.toml` |
| **Documentation Portal** | [`https://astro-wallet-docs.pages.dev`](https://astro-wallet-docs.pages.dev) | [`docs/INDEX.md`](docs/INDEX.md) |
| **Health Check** | `https://astro-wallet.pages.dev/health` | `https://astrodex.pages.dev/health` |
| **Relay Discovery** | `https://astro-wallet.pages.dev/v1/relay/config` | *(delegates to AstroWallet)* |

---

## Verified On-Chain Contracts & Keys

| Artifact | Network | Identifier |
| :--- | :--- | :--- |
| **ClaimEscrow V3.1 Contract** | Mainnet | `CBL4KL64L55LZPRZJIZP6RWUBNOZ7NN2MJ2XCUYP6AGQFAIVXGIEY6KD` |
| **ClaimEscrow Active WASM (`v3.1.0`)** | Mainnet | `b0b86ae65bbbf29133d30e8e747fecc3a10b50d358e94db3e09fbfd3b56e6901` |
| **ClaimEscrow Pending WASM (`v3.1.1`)** | Mainnet *(timelock `2026-12-07T18:38Z`)* / Testnet | `f72ce46a70b98335e82d8fc6f6231d4342b21be487f38e52f41578743cf8420c` |
| **ClaimEscrow V3.1 Contract** | Testnet | `CBYPFD2NTNQC6YR47YDG26AUJAP53TFI5TICBM2RVB47XY6NMAG44HKU` |
| **AstroWallet SEP-10 Signing Key** | Mainnet / Testnet | `GBFRJ6WMZJ37EQBA34RUEZBDSGZBKRY5T2JIVPG7EHJXZZUSKKQD6YRT` |

---

## Quick Navigation

- [`docs/INDEX.md`](docs/INDEX.md) — Complete documentation map
- [`docs/VISION.md`](docs/VISION.md) — Ecosystem architecture, non-custodial guarantees & IP transparency charter
- [`docs/ASTROCONNECT_V1.md`](docs/ASTROCONNECT_V1.md) — Developer quickstart for `@astrowallet/connect` and `@astrowallet/security-shield`
- [`docs/GROUP_DROPS_AND_RELAY.md`](docs/GROUP_DROPS_AND_RELAY.md) — Zero-XLM Group Drops, `creator_direct` & independent Community Sponsor Relay v1 (`byo_relay`)
- [`docs/MCP_AGENTS.md`](docs/MCP_AGENTS.md) — Connecting Claude, Cursor, Antigravity, or custom AI agents via Streamable HTTP `/mcp`
- [`examples/`](examples/) — Type-checked TypeScript integration examples & ready-to-paste `mcp-config.json`
- [`contracts/claim-escrow/`](contracts/claim-escrow/) — Auditable Rust/Soroban source code for `ClaimEscrow V3.1`
- [`SECURITY.md`](SECURITY.md) — Responsible disclosure & on-chain verification guide
- [`TRADEMARK.md`](TRADEMARK.md) — NunaLabs brand usage policy
