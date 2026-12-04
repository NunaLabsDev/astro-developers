# AstroConnect v1 & Security Shield Developer Guide

Integrate permissionless **Stellar & Soroban login**, **Clear-Sign XDR signing**, and **pre-sign threat scanning** into any Telegram Mini App, web app, or Node.js/Worker backend.

## 1. Installation

```bash
npm install @astrowallet/connect @astrowallet/security-shield
```

- **`@astrowallet/connect@1.0.0`**: ~7 KB, zero runtime dependencies, pure Web Crypto Ed25519 + SHA-256 SEP-53 verification.
- **`@astrowallet/security-shield@1.0.0`**: Zero-WASM decoder & Soroban RPC `simulateTransaction` Clear-Sign analyzer.

## 2. AstroConnect v1 Protocol Flow

AstroConnect v1 is compliant with Telegram Mini App Terms of Service (§7.3–7.4) — no `window.stellar` injection required:

1. Your app calls `POST https://astro-wallet.pages.dev/v1/connect/requests` (or uses `createAstroConnectClient`) with `action` (`auth` | `sign_message` | `sign_xdr` | `sign_auth_entry`), app metadata (`name`, `botUsername`, `miniAppShortName`), and payload.
2. AstroWallet returns `{ requestId, sig, resultToken, deepLink, expressWebUrl }`.
3. Open `deepLink` (`https://t.me/AstroWalletAppBot/wallet?startapp=c-<requestId>-<sig>`) via `Telegram.WebApp.openTelegramLink(deepLink)`.
4. Inside AstroWallet, the user sees an independent **Scan & Shield** Clear-Sign breakdown (including simulated `balanceDiffs` and CAP-38 LP deposit/withdraw previews) and approves in 1 biometric tap.
5. AstroWallet returns the user via Telegram Boomerang while your app receives the result via `GET /v1/connect/requests/:requestId` (with header `X-Connect-Token: <resultToken>`).
6. Verify login proofs offline on your backend using `verifyAstroLoginProof(...)` (zero trust in the client!).

## 3. Code Examples

- Full login + AstroDex swap quote + Clear-Sign approval: [`examples/astroconnect-login-and-swap.ts`](../examples/astroconnect-login-and-swap.ts)
- Drop-in `@creit.tech/stellar-wallets-kit` module: [`examples/stellar-wallets-kit.ts`](../examples/stellar-wallets-kit.ts)
- Standalone XDR Clear-Sign scanning: [`examples/security-shield-scan.ts`](../examples/security-shield-scan.ts)

## 4. Network Selection

- **Mainnet (default):** omit network header or pass `network: "mainnet"`.
- **Testnet:** pass `network: "testnet"` in `createAstroConnectClient` (sends header `X-Astro-Network: testnet`).

## 5. Additional References

- AstroWallet OpenAPI 3.1: `https://astro-wallet.pages.dev/openapi.json`
- AstroWallet SEP-0001 TOML: `https://astro-wallet.pages.dev/.well-known/stellar.toml`
- AstroDex OpenAPI 3.1: `https://astrodex.pages.dev/openapi.json`
- AstroDex SEP-0001 TOML: `https://astrodex.pages.dev/.well-known/stellar.toml`
