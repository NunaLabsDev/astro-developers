/**
 * End-to-end AstroConnect v1 example:
 * 1. Authenticate a Stellar user inside a Telegram Mini App via SEP-53 Sign-In.
 * 2. Verify the returned Ed25519 signature offline (zero server trust needed).
 * 3. Request a live swap quote from AstroDex and ask AstroWallet for Clear-Sign approval.
 */
import {
  createAstroConnectClient,
  verifyAstroLoginProof,
} from "@astrowallet/connect";

export async function loginAndApproveSwap(unsignedSwapXdr: string): Promise<{
  address: string;
  txHash?: string | undefined;
}> {
  const connect = createAstroConnectClient({
    apiBaseUrl: "https://astro-wallet.pages.dev",
    network: "mainnet", // Use "testnet" for Stellar Testnet
    app: {
      name: "My Stellar Mini App",
      botUsername: "MyStellarMiniAppBot",
      miniAppShortName: "app",
    },
  });

  // 1. Cryptographic SEP-53 login via Telegram Boomerang deep link
  const nonce = crypto.randomUUID().replace(/-/g, "").slice(0, 24);
  const login = await connect.login({
    nonce,
    statement: "Sign in to My Stellar Mini App",
  });

  // 2. Verify SEP-53 signature + challenge claims offline (run this on your backend!)
  const verification = await verifyAstroLoginProof(login, {
    network: "mainnet",
    botUsername: "MyStellarMiniAppBot",
    nonce,
  });
  if (!verification.valid) {
    throw new Error(`Invalid AstroConnect login proof: ${verification.reason}`);
  }

  // 3. Request independent Scan & Shield Clear-Sign approval in AstroWallet
  const signed = await connect.signTransaction(unsignedSwapXdr, {
    sourceAddress: login.address,
    submit: true,
    humanSummary: "Swap 10 XLM to USDC via AstroDex",
  });

  return {
    address: login.address,
    txHash: signed.txHash,
  };
}
