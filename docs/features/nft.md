# NFT providers

Symbols are explained in [Core Features and Providers](../FEATURES.md#symbols).

NFT support includes wallet assets, collections, and individual asset details. Alchemy filters assets classified as spam, and Blockscout filters tokens whose reputation is not `ok`. Providers for the same chain are tried in order; Blockscout leaves NFTs with inline `data:` images to Alchemy, which hosts a copy.

| Provider | Active | Chains | Wallet assets | Collections | Asset details |
| --- | :---: | --- | :---: | :---: | :---: |
| [OpenSea](../../core/crates/nft/src/providers/opensea/provider.rs) | ✅ | Ethereum, Polygon | ✅ | ✅ | ✅ |
| [Magic Eden Solana](../../core/crates/nft/src/providers/magiceden/solana/provider.rs) | ✅ | Solana | ✅ | ✅ | ✅ |
| [Blockscout](../../core/crates/nft/src/providers/blockscout/provider.rs) | ✅ | Arc | ✅ | ✅ | ✅ |
| [Alchemy NFT](../../core/crates/nft/src/providers/alchemy/provider.rs) | ✅ | BNB Chain, Arc | ✅ | ✅ | ✅ |
| [TON](../../core/crates/nft/src/providers/ton/provider.rs) | ✅ | TON | ✅ | ✅ | ✅ |

<sub>Reviewed 2026-09-27. Sources: [active provider factory](../../core/crates/nft/src/factory.rs), [provider contract and fallback behavior](../../core/crates/nft/src/provider.rs), [supported NFT chains](../../core/crates/nft/src/chain_nft.rs), and [NFT settings](../../core/crates/settings/src/lib.rs).</sub>
