/**
 * Drop-in adapter compatible with `@creit.tech/stellar-wallets-kit`, enabling
 * any Stellar dApp running inside Telegram to connect to AstroWallet without
 * browser extensions.
 */
import { createAstroWalletKitModule } from "@astrowallet/connect";

export function createTelegramAstroWalletModule(network: "mainnet" | "testnet" = "mainnet") {
  return createAstroWalletKitModule({
    apiBaseUrl: "https://astro-wallet.pages.dev",
    network,
    networkPassphrase:
      network === "mainnet"
        ? "Public Global Stellar Network ; September 2015"
        : "Test SDF Network ; September 2015",
    app: {
      name: "My Stellar dApp",
      botUsername: "MyStellarDappBot",
      miniAppShortName: "app",
    },
  });
}
