/**
 * Minimal MIT reference template for an independent Community Sponsor Relay
 * implementing Astro Wallet's Open Drop Sponsor Relay v1 (`byo_relay`) spec.
 *
 * Security notes:
 * - Store SPONSOR_SECRET exclusively via `wrangler secret put` / KMS (never hardcode).
 * - Never blindly re-sign arbitrary `userSignedXdr` envelopes; always bind Step 2 to the
 *   exact `txHash` issued in Step 1 and enforce single-use nonces + rate limits + allowlisted intentIds.
 * - Astro Wallet NEVER sends its Telegram session JWT to third-party relays.
 */

export interface BootstrapRequestPayload {
  address: string;
  mode: "sponsored_reserve" | "gift_xlm";
  timestamp: number;
  nonce: string;
  signatureBase64: string;
  intentId?: string;
  sig?: string;
  assetCode?: string;
  assetIssuer?: string;
  userSignedXdr?: string;
  leaseId?: string;
}

export interface BootstrapResponsePayload {
  ok: boolean;
  mode: "sponsored_reserve" | "gift_xlm";
  /** Returned on single-step `gift_xlm` or Step 2 of `sponsored_reserve`. */
  hash?: string;
  status?: "submitted";
  /** Returned on Step 1 of `sponsored_reserve` for claimant cosigning. */
  sponsorSignedXdr?: string;
  leaseId?: string;
  error?: string;
}

export interface CommunityRelayEnv {
  SPONSOR_SECRET: string;
  HORIZON_URL: string;
  STELLAR_NETWORK: "mainnet" | "testnet";
  STELLAR_NETWORK_PASSPHRASE: string;
  ALLOWED_INTENT_IDS?: string;
  ALLOWED_ORIGIN?: string;
}

export function buildBootstrapChallengeMessage(input: {
  network: "mainnet" | "testnet";
  mode: "sponsored_reserve" | "gift_xlm";
  address: string;
  timestamp: number;
  nonce: string;
}): string {
  return `astrowallet-bootstrap:v1:${input.network}:${input.mode}:${input.address}:${input.timestamp}:${input.nonce}`;
}

export function corsHeaders(allowedOrigin = "https://astro-wallet.pages.dev"): Record<string, string> {
  return {
    "Access-Control-Allow-Origin": allowedOrigin,
    "Access-Control-Allow-Methods": "POST, OPTIONS",
    "Access-Control-Allow-Headers": "Content-Type, X-Astro-Network",
    "Content-Type": "application/json",
  };
}

/**
 * Drop-in request handler skeleton for Cloudflare Workers / Deno / Bun.
 * Plug in `@stellar/stellar-sdk` (`Keypair`, `TransactionBuilder`, `Operation`, `Asset`)
 * and your KV/Redis store for `usedNonces` and `issuedTxHashes` before deploying.
 */
export async function handleBootstrapRequest(
  request: Request,
  env: CommunityRelayEnv,
): Promise<Response> {
  const headers = corsHeaders(env.ALLOWED_ORIGIN);
  if (request.method === "OPTIONS") {
    return new Response(null, { status: 204, headers });
  }
  if (request.method !== "POST") {
    return new Response(JSON.stringify({ ok: false, error: "Method not allowed" }), {
      status: 405,
      headers,
    });
  }

  const netHeader = request.headers.get("X-Astro-Network")?.toLowerCase();
  if (netHeader && netHeader !== env.STELLAR_NETWORK) {
    return new Response(JSON.stringify({ ok: false, error: "Network mismatch" }), {
      status: 409,
      headers,
    });
  }

  const body = (await request.json().catch(() => null)) as BootstrapRequestPayload | null;
  if (!body || !/^G[A-Z2-7]{55}$/.test(body.address ?? "") || !body.nonce || !body.signatureBase64) {
    return new Response(JSON.stringify({ ok: false, error: "Invalid bootstrap payload" }), {
      status: 400,
      headers,
    });
  }

  const nowSec = Math.floor(Date.now() / 1000);
  if (Math.abs(nowSec - Number(body.timestamp)) > 120) {
    return new Response(JSON.stringify({ ok: false, error: "Expired timestamp" }), {
      status: 401,
      headers,
    });
  }

  // Optional: restrict sponsorship strictly to your community's allowlisted drop intent IDs
  const allowlist = (env.ALLOWED_INTENT_IDS ?? "")
    .split(",")
    .map((s) => s.trim())
    .filter(Boolean);
  if (allowlist.length > 0 && (!body.intentId || !allowlist.includes(body.intentId))) {
    return new Response(JSON.stringify({ ok: false, error: "Drop intent not allowlisted" }), {
      status: 403,
      headers,
    });
  }

  // 1. Verify SEP-53 Ed25519 signature over `challenge` against `body.address`.
  //    Prefix: SHA-256("Stellar Signed Message:\n" + challenge) verified via Keypair.fromPublicKey(body.address).verify(...)
  const _challenge = buildBootstrapChallengeMessage({
    network: env.STELLAR_NETWORK,
    mode: body.mode,
    address: body.address,
    timestamp: body.timestamp,
    nonce: body.nonce,
  });

  // 2. Claim single-use `body.nonce` in KV/Durable Object/Redis (reject replays with 409).
  // 3. Enforce per-address & daily activation caps before building any transaction.
  // 4. If `body.userSignedXdr` is provided (Step 2 of CAP-33):
  //      - Parse envelope with `TransactionBuilder.fromXDR(body.userSignedXdr, env.STELLAR_NETWORK_PASSPHRASE)`.
  //      - Check `txHash` exists in your Step-1 `issuedTxHashes` store & mark consumed.
  //      - Verify sponsor signature hint is ALREADY present (NEVER re-sign `userSignedXdr`!).
  //      - Submit to `${env.HORIZON_URL}/transactions` and return `{ ok: true, mode: "sponsored_reserve", hash, status: "submitted" }`.
  // 5. Otherwise (Step 1):
  //      - Fetch sponsor sequence from `${env.HORIZON_URL}/accounts/<sponsorPub>`.
  //      - For `gift_xlm`: build `Operation.createAccount({ destination: body.address, startingBalance: "1.05" })`,
  //        sign with `SPONSOR_SECRET`, submit to Horizon, return `{ ok: true, mode: "gift_xlm", hash, status: "submitted" }`.
  //      - For `sponsored_reserve`: build CAP-33 sandwich (`beginSponsoringFutureReserves` ->
  //        `createAccount(startingBalance: "0.05")` -> optional `changeTrust` -> `endSponsoringFutureReserves`),
  //        sign with `SPONSOR_SECRET`, store `txHash` in `issuedTxHashes` (TTL 240s),
  //        return `{ ok: true, mode: "sponsored_reserve", sponsorSignedXdr }`.
  void _challenge;
  return new Response(
    JSON.stringify({
      ok: false,
      error: "Reference template: wire @stellar/stellar-sdk + KV nonce store before production use.",
    }),
    { status: 501, headers },
  );
}
