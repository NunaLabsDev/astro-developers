# AI Agents & Model Context Protocol (MCP) Guide

Both **AstroWallet** and **AstroDex** expose live **Streamable HTTP MCP** servers (`JSON-RPC 2.0`, protocol `2024-11-05`) plus machine-readable `/llms.txt` and `/openapi.json` endpoints.

## 1. Live MCP Endpoints

| Server | Discovery (`GET`) & JSON-RPC (`POST`) URL | Network Routing |
| :--- | :--- | :--- |
| **`astrowallet-mcp`** | `https://wallet.astronuna.com/mcp` | Default `mainnet`; add header `X-Astro-Network: testnet` for Testnet |
| **`astrodex-mcp`** | `https://dex.astronuna.com/mcp` | Default `mainnet`; append `?net=testnet` for Testnet |

Ready-to-paste client configuration: [`examples/mcp-config.json`](../examples/mcp-config.json).

## 2. `astrowallet-mcp` Tools (3 Tools)

| Tool | Required Args | Description |
| :--- | :--- | :--- |
| `get_wallet_info` | *(none)* | Active Stellar network, AstroConnect v1 endpoints, `ClaimEscrow V3.1` contract ID, and published `@astrowallet/*` npm coordinates. |
| `resolve_astroid` | `query` (`string`) | Resolves a public Telegram `@username` via the read-only AstroID directory. Reverse `G...`/`C...` address and numeric Telegram ID lookups are disabled for privacy on public unauthenticated calls (`-32602`). |
| `scan_transaction` | `target` (`string`), optional `sourceAddress` | Runs **AstroWallet Clear-Sign Security Shield** on an unsigned Stellar/Soroban transaction XDR, returning verdict, findings, and simulated `balanceDiffs`. |

## 3. `astrodex-mcp` Tools (5 Active Tools)

| Tool | Required Args | Description |
| :--- | :--- | :--- |
| `search_stellar_assets` | `query` (`string`), optional `limit` | Search Stellar assets by ticker, name, `G...` issuer, or `C...` Soroban contract across Astro Dex, StellarExpert, and Horizon. |
| `scan_stellar_asset` | `assetId` (`string`) | Runs the "SDEX Reboot + Soroban X-Ray" forensic security audit (issuer lock, freeze/clawback flags, SEP-42, SEP-48 spec, TTL status). |
| `get_best_swap_route` | `fromAsset`, `toAsset`, `amount` (human units), optional `accountKind` | Quotes optimal route across Classic SDEX, CAP-38 pools, Soroswap Direct & Aggregator, Aquarius, and XOXNO. |
| `get_sdex_orderbook_depth` | `baseAsset`, `quoteAsset` | Reads live Classic SDEX orderbook bids/asks and AMM pool reserves. |
| `get_astrogate_jackpot_radar` | *(optional filters)* | Reads active AstroGate Fair-Flywheel v4.5 bonding-curve milestone progress and jackpot radar status. |

## 4. Quick cURL Smoke Check

```bash
curl -sS -X POST https://wallet.astronuna.com/mcp \
  -H 'Content-Type: application/json' \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/list"}'

curl -sS -X POST https://dex.astronuna.com/mcp \
  -H 'Content-Type: application/json' \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"get_best_swap_route","arguments":{"fromAsset":"XLM","toAsset":"USDC","amount":"10"}}}'
```

## 5. Paid Agent Alpha (HTTP 402 / x402)

`AstroDex` exposes `GET https://dex.astronuna.com/v1/agent/forensic-alpha/:assetId` for metered USDC (SAC) forensic reports using standard HTTP `402 Payment Required` nonces.

## 6. Security Notice for Autonomous Agents

Neither MCP server ever accesses private keys or signs transactions autonomously. When an AI agent builds an unsigned XDR, it must pass it through **AstroConnect v1** (`POST /v1/connect/requests`) so the human owner reviews the Clear-Sign simulation and approves on-device.
