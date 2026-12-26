# Astro Nuna — Public Developer & Transparency Hub

Official public documentation, open integration SDKs, Model Context Protocol (**MCP**) specifications for AI agents, runnable TypeScript examples, and auditable Soroban smart contracts for **Astro Nuna** (`https://astronuna.com`), built by **NunaLabs** on **Stellar** (**Astro Wallet** + **Astro Dex**).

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

| Surface | Astro Wallet (Custody & SSO Hub) | Astro Dex (Trading Terminal & Scanner) |
| :--- | :--- | :--- |
| **Public Website** | [`https://astronuna.com`](https://astronuna.com) | [`https://astronuna.com`](https://astronuna.com) |
| **Telegram Mini App** | [`t.me/AstroNunaWalletBot/wallet`](https://t.me/AstroNunaWalletBot/wallet) (`https://wallet.astronuna.com`) | [`t.me/AstroNunaDexBot/dex`](https://t.me/AstroNunaDexBot/dex) (`https://dex.astronuna.com`) |
| **MCP Server (AI Agents)** | `https://wallet.astronuna.com/mcp` | `https://dex.astronuna.com/mcp` |
| **OpenAPI 3.1 Spec** | `https://wallet.astronuna.com/openapi.json` | `https://dex.astronuna.com/openapi.json` |
| **Machine Context (`llms.txt`)** | `https://wallet.astronuna.com/llms.txt` | `https://dex.astronuna.com/llms.txt` |
| **SEP-0001 `stellar.toml`** | `https://wallet.astronuna.com/.well-known/stellar.toml` | `https://dex.astronuna.com/.well-known/stellar.toml` |
| **Documentation Portal** | [`https://docs.astronuna.com`](https://docs.astronuna.com) | [`https://docs.astronuna.com`](https://docs.astronuna.com) |
| **Health Check** | `https://wallet.astronuna.com/health` | `https://dex.astronuna.com/health` |
| **Relay Discovery** | `https://wallet.astronuna.com/v1/relay/config` | *(delegates to Astro Wallet)* |
| **Telegram Community** | [`@AstroNunaCommunity`](https://t.me/AstroNunaCommunity) | [`@AstroNunaCommunity`](https://t.me/AstroNunaCommunity) |

---

## Verified On-Chain Contracts & Keys

| Artifact | Network | Identifier |
| :--- | :--- | :--- |
| **ClaimEscrow V3.1 Contract** | Mainnet | `CBL4KL64L55LZPRZJIZP6RWUBNOZ7NN2MJ2XCUYP6AGQFAIVXGIEY6KD` |
| **ClaimEscrow Active WASM (`v3.1.0`)** | Mainnet / Testnet | `b0b86ae65bbbf29133d30e8e747fecc3a10b50d358e94db3e09fbfd3b56e6901` |
| **ClaimEscrow Pending WASM (`v3.1.1`)** | Mainnet *(timelock expired `2026-12-07T18:38Z`)* | `f72ce46a70b98335e82d8fc6f6231d4342b21be487f38e52f41578743cf8420c` |
| **ClaimEscrow Audited WASM (`v3.1.2`)** | Testnet *(uploaded)* / Mainnet *(queued)* | `1de3dcd11769a2b91b3427bf48010abcc541e52f53053cf312e9702c6ef13e25` |
| **ClaimEscrow V3.1 Contract** | Testnet | `CBYPFD2NTNQC6YR47YDG26AUJAP53TFI5TICBM2RVB47XY6NMAG44HKU` |
| **AstroWallet SEP-10 Signing Key** | Mainnet / Testnet | `GBFRJ6WMZJ37EQBA34RUEZBDSGZBKRY5T2JIVPG7EHJXZZUSKKQD6YRT` |

---

## Open MIT Protocol Primitives (Stellar Testnet)

Standalone, Protocol 30 ("Bell") Soroban building blocks published by NunaLabs under the **MIT license** with formal verification (Kani + Z3 SMT):

| Protocol | Repo & License | Live Testnet Contract | Live Interactive Lab |
| :--- | :--- | :--- | :--- |
| **`PulseGuard` v0.2.0** *(SEP-40 Multi-Oracle Aggregator & Circuit Breaker)* | [`NunaLabsDev/pulseguard`](https://github.com/NunaLabsDev/pulseguard) (MIT) | `CCBD6OXCNZ7UGRG2PA6UDTK2GXT64FUTGLBGPR3TIPE4KL3RVOOFLOX5` | [`pulseguard.pages.dev`](https://pulseguard.pages.dev) |
| **`ClearRail` v0.2.0** *(Circle CCTP V2 Domain 27 Landing Router)* | [`NunaLabsDev/clearrail`](https://github.com/NunaLabsDev/clearrail) (MIT) | `CBHAWPCQ5464HSE33MWMQYPLJ2T7T5L3HEQ4S5IXQFFQ33PIST2LGZRK` | [`clearrail.pages.dev`](https://clearrail.pages.dev) |

*(Both protocols are live on **Stellar Testnet** and formally verified locally with Kani + Z3; Mainnet deployments await external third-party audits.)*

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
