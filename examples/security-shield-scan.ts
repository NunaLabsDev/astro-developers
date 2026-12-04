/**
 * Standalone Clear-Sign pre-sign security scan using `@astrowallet/security-shield`.
 * Decodes Classic & Soroban XDR without WASM, runs RPC simulateTransaction,
 * checks SEP-42 official registries, and returns human-readable findings.
 */
import { createSecurityShield } from "@astrowallet/security-shield";

export async function inspectUnsignedTransaction(
  unsignedXdrBase64: string,
  expectedSignerAddress: string,
) {
  const shield = createSecurityShield({
    networkPassphrase: "Public Global Stellar Network ; September 2015",
    rpcUrls: ["https://mainnet.sorobanrpc.com"],
    horizonUrls: ["https://horizon.stellar.org"],
    sep42AssetListUrls: [
      "https://api.stellar.expert/explorer/public/asset-list/top50",
    ],
  });

  const scanner = shield.createScanner();
  const report = await scanner.scanTransactionXdr(
    unsignedXdrBase64,
    expectedSignerAddress,
  );

  if (report.verdict === "malicious") {
    throw new Error(
      `Transaction blocked by Astro Shield: ${report.findings.map((f) => f.title).join("; ")}`,
    );
  }

  return {
    verdict: report.verdict,
    operationsCount: report.operationsCount,
    estimatedFeeStroops: report.estimatedFeeStroops,
    balanceDiffs: report.balanceDiffs,
    findings: report.findings,
  };
}
