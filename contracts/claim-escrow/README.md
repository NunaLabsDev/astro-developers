# ClaimEscrow V3.1 — Auditable Soroban Smart Contract

Source code for NunaLabs' **ClaimEscrow V3.1** Soroban smart contract powering
1-to-1 Claim Links and 1-to-1,000 Community Drops inside **AstroWallet**.

> **License:** Governed by [`LICENSE-CONTRACTS`](../../LICENSE-CONTRACTS)
> (NunaLabs Source-Available Audit & Verification License v1.0; automatically
> converts to Apache-2.0 on December 4, 2030). Full rights are granted to
> inspect, compile, test, fuzz, and verify on-chain bytecode.

## Live Verified Deployments

| Network | Contract ID | Active WASM SHA-256 (`v3.1.0`) | Pending Mainnet `v3.1.1` / Ready `v3.1.2` WASM SHA-256 |
| :--- | :--- | :--- | :--- |
| **Stellar Mainnet** | `CBL4KL64L55LZPRZJIZP6RWUBNOZ7NN2MJ2XCUYP6AGQFAIVXGIEY6KD` | `b0b86ae65bbbf29133d30e8e747fecc3a10b50d358e94db3e09fbfd3b56e6901` | Pending `v3.1.1`: `f72ce46a70b98335e82d8fc6f6231d4342b21be487f38e52f41578743cf8420c` *(timelock expired `2026-12-07T18:38:12Z`)* · Audited `v3.1.2`: `1de3dcd11769a2b91b3427bf48010abcc541e52f53053cf312e9702c6ef13e25` *(queued)* |
| **Stellar Testnet** | `CBYPFD2NTNQC6YR47YDG26AUJAP53TFI5TICBM2RVB47XY6NMAG44HKU` | `b0b86ae65bbbf29133d30e8e747fecc3a10b50d358e94db3e09fbfd3b56e6901` | Audited `v3.1.2`: `1de3dcd11769a2b91b3427bf48010abcc541e52f53053cf312e9702c6ef13e25` *(uploaded tx `2813bd4b...e5b9`)* |

## Security Highlights

- **Non-Custodial Escrow:** Funds are locked strictly in contract storage with
  strict `require_auth()` checks, Checks-Effects-Interactions ordering, and
  Soroban host non-reentrancy.
- **Ed25519 Recipient-Bound Claims (Gasless):** Prevents front-running of claim
  links on public mempools / ledgers while allowing 0-XLM recipients to claim
  via relayer without requiring `recipient.require_auth()`.
- **Monotonic 48-Hour Upgrade Timelock (`v3.1.2`):** Contract upgrades require an
  explicit timelock delay (`48h..=30d`, monotonically non-decreasing and blocked
  while a proposal is active), expire after a 7-day execution window, clear on
  guardian rotation, or can be permanently locked by the guardian key.
- **Conservative Persistent TTL Management:** Uses a conservative 3s/ledger
  lower bound and exact `extend_ttl(&key, ttl, ttl)` renewals to protect active
  escrows against archival.
- **Permissionless Post-Expiry Refunds:** Expired claims can always be refunded
  back to the creator without relying on any NunaLabs server.

## Run Unit Tests Locally

```bash
cd contracts/claim-escrow
cargo test
```

## Build Optimized WASM

```bash
cd contracts/claim-escrow
stellar contract build --optimize
shasum -a 256 target/wasm32v1-none/release/astrowallet_claim_escrow.wasm
```
