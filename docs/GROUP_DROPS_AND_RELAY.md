# Sender-Sponsored Group Drops & Open Community Relay v1

> Build Telegram giveaways, reward campaigns, and zero-XLM onboarding flows on **Stellar** using **Astro Wallet** + **`ClaimEscrow V3.1`** — with **zero Astro custody** when you choose Own-Wallet Live Approval (`creator_direct`) or your own Community Relay (`byo_relay`).

---

## 1. Sponsorship Modes Overview

Every Gift Link (`1` recipient) or Group Drop (**Equal Split** `2–1,000` or **Lucky Random** `2–25` via `ClaimEscrow V3.1` `create_claim_batch`) lets the creator decide who activates new `0 XLM` Stellar accounts:

| Mode | Upfront Deposit | Custody | 24/7 Automated | Summary |
| :--- | :---: | :---: | :---: | :--- |
| `none` | `0 XLM` | None | Yes | Active wallets only *(native `>= 1 XLM` drops auto-activate on Protocol 30 CAP-73)* |
| `sponsored_reserve` | `(1.0 [+ 0.5 tl] [+ 0.05 gas]) × N` | Per-drop pool | **Yes** | CAP-33 sponsored base reserve (+ optional trustline & gas); 100% of unused XLM refunded |
| `gift_xlm` | `(1.0 [+ 0.5 tl] [+ 0.05 gas]) × N` | Per-drop pool | **Yes** | Direct `createAccount` starting XLM owned outright by each new user |
| `creator_direct` | **`0 XLM`** | **None** | On creator tap | New users send an activation request; creator funds `1.05` / `1.55 XLM` directly from their own wallet |
| `byo_relay` | **`0 XLM` to Astro** | **Community-owned** | **Yes** | Paste your own public HTTPS relay URL; Astro Wallet delegates `POST /v1/relay/bootstrap` directly to you |

### Drop Eligibility Conditions Supported Out of the Box
- **Distribution:** `equal` (`2–1,000` claims) or `lucky` random (`2–25` claims via atomic `create_claim_batch`)
- **Audience:** `any`, `new_users_only`, `existing_wallets_only`, `verified_astroid`
- **Anti-sybil & community gates:** `onePerTelegramUser`, `requirePremium` (Telegram Premium), `requiredChat` (`@channel` or `-100...` group membership check), secret `passcode` (salted SHA-256) + prompt, minimum token balance (`minAssetCode` + `minAssetIssuer` + `minAssetAmount`), scheduled `startsAt`, optional `title`, `note`, and `anonymous` sender mode.

---

## 2. Discover Live Relay Capabilities

```bash
# Mainnet
curl https://astro-wallet.pages.dev/v1/relay/config

# Testnet
curl -H "X-Astro-Network: testnet" https://astro-wallet.pages.dev/v1/relay/config
```

Returns public, non-secret status including `sponsorEnabled`, `sponsorFunded`, `sponsorAddress`, `gaslessSorobanEnabled`, `platformBootstrapEnabled` *(always `false` in production)*, `supportedModes`, and reserve constants in stroops (`10000000` base, `5000000` trustline, `500000` gas buffer).

---

## 3. Hosting Your Own Independent Community Relay (`byo_relay`)

Projects, DAOs, and hackathon teams can run a **100% independent sponsor relay** on Cloudflare Workers, Deno, or Node and paste its base URL (`https://relay.yourcommunity.org`) in Astro Wallet's *Send → Group Drop → Sponsor New Users → Community Relay URL (BYO)*.

### Security Guarantees
- **HTTPS-only public domain** (private IPs, `localhost`, HTTP, and embedded credentials are rejected).
- **Zero Telegram JWT leakage:** Astro Wallet **never** sends its first-party `Authorization` header to third-party relays. Your relay authenticates users strictly via their **Stellar Ed25519 SEP-53 signature** (`signatureBase64`) + the drop's `intentId` & `sig`.
- **Mandatory cosign safety:** Never blindly re-sign an arbitrary `userSignedXdr`. In Step 1, build, sign, and cache the exact `txHash` of your CAP-33 sandwich (`beginSponsoringFutureReserves` → `createAccount` → optional `changeTrust` → `endSponsoringFutureReserves`). In Step 2, verify your sponsor signature is already attached and `txHash` matches your issued cache before submitting to Horizon.

### Minimal Contract: `POST /v1/relay/bootstrap`

Canonical SEP-53 challenge message signed by the claimant's wallet:
```text
astrowallet-bootstrap:v1:${network}:${mode}:${address}:${timestamp}:${nonce}
```

- **CORS:** Allow origin `https://astro-wallet.pages.dev`, methods `POST, OPTIONS`, headers `Content-Type, X-Astro-Network`.
- **Single-step (`gift_xlm`):** Return `{ "ok": true, "mode": "gift_xlm", "hash": "<64-hex>", "status": "submitted" }`.
- **Two-step (`sponsored_reserve`):**
  1. First call returns `{ "ok": true, "mode": "sponsored_reserve", "sponsorSignedXdr": "<base64>" }`.
  2. Second call includes `"userSignedXdr": "<base64>"` (cosigned by claimant); relay verifies `txHash` matches Step 1, submits to Horizon, and returns `{ "ok": true, "mode": "sponsored_reserve", "hash": "<64-hex>", "status": "submitted" }`.

See the ready-to-adapt MIT template at [`examples/community-sponsor-relay.ts`](../examples/community-sponsor-relay.ts).

---

## 4. Deep Links & Rich Share Cards (Standard Across ASTRO Apps)

- **Compact `base64url` `startapp` parameter (`i2_...`):** `-34%` shorter than legacy hex `i-...` (`parseStartAppParam` accepts both):
  - `i2_<idHex16>_<sigB64u43>`
  - `i2_<idHex16>_<sigB64u43>_<secretB64u43>`
- **Native Telegram Inline Card (Bot API 8.0+):** `POST /v1/intents/:id/prepare-share` uses `savePreparedInlineMessage` + client `Telegram.WebApp.shareMessage(id)`.
- **OpenGraph Social Preview Route:** `https://astro-wallet.pages.dev/d/<id>?s=<sigB64u>#k=<secretB64u>` — strict CSP (`script-src 'self'; style-src 'self'`), keeping the `#k=` claim secret exclusively in the browser URL hash fragment (never transmitted to servers or link crawlers).
- **UI/UX Standardization Baseline:** All ASTRO ecosystem Telegram Mini Apps enforce 100% English public copy, Apple Liquid Glass orbital palette, `>= 16px` mobile inputs (anti-zoom), `40–44px` touch targets, issuer-verified oracle USD prices, and zero FaceID-only copy.
