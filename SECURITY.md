# Security Policy & Responsible Disclosure

Security and non-custodial verifiability are core engineering invariants across
the **NunaLabs ASTRO** ecosystem (`AstroWallet` and `AstroDex`).

## Non-Custodial Architecture Guarantees

- **Zero Server Key Custody:** `AstroWallet` derives Stellar (`G...` SEP-0005)
  and TON (`m/44'/607'/i'`) keys exclusively on-device, sealed locally with
  Argon2id (64 MiB) + AES-GCM-256 and hardware biometrics (`BiometricManager` /
  WebAuthn). Private keys never leave the user's device.
- **Zero Key Custody in `AstroDex`:** `AstroDex` holds zero private keys and
  zero seed phrases; all transaction signing delegates to `AstroWallet` over
  HMAC-authenticated `AstroConnect v1` intents.
- **Independent Clear-Sign Simulation:** Before any signature is approved,
  `@astrowallet/security-shield` decodes the XDR without WASM, simulates
  Soroban invocations via RPC `simulateTransaction`, computes explicit
  `balanceDiffs`, checks SEP-42 official registries, SEP-29 memo requirements,
  and StellarExpert threat tags.

## Verifying On-Chain Contracts

The Soroban contract source for **ClaimEscrow V3.1** lives in
[`contracts/claim-escrow/`](contracts/claim-escrow/) and compiles directly to
match the deployed Mainnet WASM hash:

- **Mainnet Contract ID:** `CBL4KL64L55LZPRZJIZP6RWUBNOZ7NN2MJ2XCUYP6AGQFAIVXGIEY6KD`
- **Mainnet WASM SHA-256:** `b0b86ae65bbbf29133d30e8e747fecc3a10b50d358e94db3e09fbfd3b56e6901`
- **Testnet Contract ID:** `CBYPFD2NTNQC6YR47YDG26AUJAP53TFI5TICBM2RVB47XY6NMAG44HKU`

## Reporting a Vulnerability

Do **not** open a public GitHub issue for security vulnerabilities.

1. Use **GitHub Private Vulnerability Reporting** (Security tab → *Report a vulnerability*) on this repository.
2. Include reproduction steps, affected endpoint/package/contract ID, network (`testnet` or `mainnet`), and impact assessment.
3. NunaLabs acknowledges valid security reports within 48 hours and coordinates responsible disclosure once patched.
