# Astro Nuna Architecture & Transparency Charter

**Astro Nuna** (`https://astronuna.com`, built by **NunaLabs**) delivers mobile-first, non-custodial Stellar, Soroban, and TON financial software inside Telegram Mini Apps.

## 1. Active Products

- **Astro Wallet (`@AstroNunaWalletBot` · `https://wallet.astronuna.com`):**
  Exclusive `AstroID` SSO login, on-device SEP-0005 Stellar (`G...`) and TON (`V4R2`/`V5R1`) custody sealed with Argon2id + AES-GCM-256 + device biometrics, Universal Clear-Sign Hub (`@astrowallet/security-shield`), and `ClaimEscrow V3.1` Gift Links & Group Drops.
- **Astro Dex (`@AstroNunaDexBot` · `https://dex.astronuna.com`):**
  Non-custodial 5-Way Stellar liquidity aggregator (Classic SDEX orderbooks & CAP-38 native AMM pools + Soroban AMMs), native limit orders, real-time OHLCV indexing, and the "SDEX Reboot + Soroban X-Ray" forensic scanner. Holds **zero** private keys and delegates all signing to Astro Wallet.

## 2. Why "Open Interfaces + Verifiable Contracts + Private Product"

Users, Stellar developers, grant reviewers, and AI agents need **cryptographic and API-level transparency** without requiring NunaLabs to give away its proprietary consumer UI, visual design system, and edge infrastructure for effortless cloning:

1. **Open-Source Integration Surface (MIT):**
   - `@astrowallet/connect@1.0.0` (zero-dependency AstroConnect v1 client + offline SEP-53 verifier + Stellar Wallets Kit bridge).
   - `@astrowallet/security-shield@1.0.0` (zero-WASM Stellar/Soroban decoder, simulator, and Clear-Sign rules engine).
2. **Source-Available On-Chain Contracts:**
   - Every Soroban contract holding user funds (`ClaimEscrow V3.1`) is published under [`contracts/`](../contracts/) with reproducible `Cargo.lock` so any auditor can compile and compare its WASM SHA-256 against Stellar Mainnet.
3. **Machine-Readable Discovery:**
   - Both `AstroWallet` and `AstroDex` expose public CORS-enabled `/mcp`, `/openapi.json`, `/llms.txt`, and `/.well-known/stellar.toml` endpoints.
4. **Protected Core Product & Brand:**
   - The Telegram Mini App interfaces (`apps/pwa`, `apps/tma`), backend Cloudflare Workers (`apps/server`), and NunaLabs' private Liquid Glass CSS tokens (`@astrowallet/ui-tokens`) remain closed-source and protected under copyright and [`TRADEMARK.md`](../TRADEMARK.md).

## 3. Non-Negotiable Security Invariants

- **Zero Server Custody:** Private keys and mnemonics never leave the user's device and never touch Cloudflare D1, KV, or Telegram CloudStorage.
- **Fail-Closed Mainnet Simulation:** Unsimulatable Soroban transactions on Mainnet are blocked before signing.
- **Telegram ToS §7.3–7.4 Compliance:** Cross-app Stellar connections use native Telegram `startapp` deep links and Boomerang return rather than browser extension injection.
