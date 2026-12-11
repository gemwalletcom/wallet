# Post-quantum accounts

Where each network stands on post-quantum signatures, and how Gem moves an account to one. Last reviewed 2026-12-05; Sui on 2026-12-10. Review it monthly, and whenever a network ships or drops a plan.

## How Gem upgrades an account

An upgrade is one transaction the user confirms, `TransactionInputType::Account` with `AccountDataType::Upgrade`. Each chain builds it in its own signer (`ChainSigner::sign_account_action`), loads it in its own preload and fee, and records it as a smart contract call, so a network can keep its address, move funds or use a vault without changing the shared flow.

- **Banner:** on a native asset of a network in `ACCOUNT_UPGRADE_CHAINS` (`core/gemstone/src/services/banner/rules.rs`), a wallet with a recovery phrase that holds a balance sees "Upgrade Account Security". The user can close it, and a sent upgrade closes it for that wallet.
- **Keys:** the post-quantum key is derived from the recovery phrase by the network's own standard, never from the account's existing private key, so the phrase the user already backed up restores it in any wallet that follows the standard. A wallet imported as a bare private key has no phrase to derive it from: it sees no banner and the signer refuses the upgrade.
- **Signing:** the signer reads which key the account holds on chain from the preload and signs with the matching key. It refuses when the on-chain key is not one this wallet derives.
- **Libraries:** ML-DSA-65 is signed with `mysten-mldsa-native-rs`, a Rust wrapper over the `mldsa-native` C implementation, which Sui's Rust SDK also uses.

### NEAR

| | |
|---|---|
| Scheme | ML-DSA-65 (FIPS 204), signed with `mysten-mldsa-native-rs` (the `mldsa-native` C implementation), deterministic signing with an empty context |
| Upgrade | One transaction to the account itself, signed with Ed25519: add the ML-DSA key with full access, delete the Ed25519 key. The account ID does not change. The load refuses the upgrade when the account already has a full-access ML-DSA key, because Gem signs only for an account with exactly one. |
| Key | [NEP-649](https://github.com/near/NEPs/blob/master/neps/nep-0649.md) (Final): `ML-DSA-65 KeyGen(ξ)`, with `ξ` the SLIP-10 node secret of the BIP-39 seed under the HMAC key `ML-DSA-65 seed` at `m/44'/397'/0'`, the path of the account's Ed25519 key. `derive_ml_dsa_65_seed_from_mnemonic` in `gem_derivation` derives `ξ`, and `GemKeystore.sign` hands the NEAR signer the Ed25519 key followed by `ξ`; tested against NEP-649's vectors. The signer refuses an Ed25519 key pair (private key followed by public key), so a public key is never used as `ξ`. |
| On chain | The RPC lists the key as `ml-dsa-65-hash:<base58 SHA3-256("near:ml-dsa-65-pubkey-hash:v1" ‖ public key)>`; transactions carry the full 1,952-byte key and a 3,309-byte signature |
| Cost | Each later transaction burns an extra 100 Ggas for verification |
| Restoring elsewhere | Any wallet that follows NEP-649 derives the same key from the recovery phrase. After the upgrade a wallet without ML-DSA support cannot sign with this wallet's key, and the banner says so. The upgrade removes only this wallet's Ed25519 key; any other access key on the account stays as it was. |
| Open gap | A wallet restored after its account was upgraded shows the banner again; signing the upgrade is refused because the Ed25519 key is gone |

### Sui

Gem signs for a Sui address with whichever of the wallet's keys the address accepts. It does not offer the upgrade yet.

| | |
|---|---|
| Scheme | ML-DSA-65 (FIPS 204), deterministic signing with an empty context, over the same BLAKE2b-256 digest of the intent message that Ed25519 signs |
| Key | The rule of Sui's CLI and SDK: `ML-DSA-65 KeyGen(ξ)`, with `ξ` the SLIP-10 node secret of the BIP-39 seed under the HMAC key `ML-DSA-65 seed` at `m/94'/784'/0'/0'/0'`. `derive_ml_dsa_65_seed_from_mnemonic` in `gem_derivation` derives `ξ`. The key and address equal the ones `@mysten/sui` 3.1.2 derives from the same phrase; the signature fixture was made with that SDK's ML-DSA library (`@noble/post-quantum`) in deterministic mode and verified by the SDK. |
| Which key signs | An address's alias set (`0x2::address_alias::AddressAliases`) lists the addresses whose signatures the network accepts for it; an address that never enabled aliases is its own only signer. The transaction load reads the set from the address's `AddressAliases` object (`SuiClient::get_address_signers`), checks the object is the one derived for that address, and puts it into `TransactionLoadMetadata::Sui`; a failed lookup fails the load. The signer uses the Ed25519 key when its address is in the set, otherwise the ML-DSA-65 key when its address is, otherwise it refuses. |
| On chain | The signature is `0x07 ‖ signature (3,309 bytes) ‖ public key (1,952 bytes)`; the address of an ML-DSA-65 key is `BLAKE2b-256(0x07 ‖ public key)` |
| Upgrade | Not offered. An account moved to its ML-DSA-65 key elsewhere (the key's address added as an alias, the Ed25519 address removed) keeps sending from Gem. |
| Open gap | Personal messages are still signed with the Ed25519 key, whatever the alias set says. A wallet imported as a private key has no ML-DSA-65 key, so it cannot sign for an address that removed its Ed25519 signer. |

## Networks

**Upgrade:** *keeps address* means the account adds or rotates to a post-quantum key; *new address* means funds move to a new account; *vault* means a contract or program holds the funds and checks a post-quantum signature.

| Network | Scheme | Upgrade | Status | Mainnet | Gem | Source |
|---|---|---|---|---|---|---|
| NEAR | ML-DSA-65 | Keeps address | Live | Protocol 85 (nearcore 2.13) | Supported | [nearcore #15731](https://github.com/near/nearcore/pull/15731) |
| Algorand | Falcon-1024 (Algorand's deterministic variant) | New address, or keeps address by rekey | Live | go-algorand 5.0.0, August 2026 | Blocked: only Algorand's C library produces its signatures | [go-algorand 5.0.0](https://github.com/algorand/go-algorand/releases/tag/v5.0.0-stable) |
| Stellar | ML-DSA-44/65/87 (CAP-87) | Vault (contract accounts) now; keeps address for classic accounts next | Live for contract accounts | 2026-11-23 (Protocol 30); classic accounts Q1 2027 | Waiting for classic accounts | [CAP-87](https://github.com/stellar/stellar-protocol/blob/master/core/cap-0087.md) |
| Arc | SLH-DSA-SHA2-128s | Vault (precompile); native signing through EIP-8141 in progress | Live, verification only | 2026-09-16 | Waiting for native signing | [Arc docs](https://docs.arc.io/arc/concepts/post-quantum-security) |
| Bitcoin Cash | LM-OTS with Schnorr (Quantumroot) | Vault | Developer preview on mainnet (press only) | After the May 2026 upgrade | Not planned | [Quantumroot](https://bitcoincashresearch.org/t/quantumroot-quantum-secure-vaults-for-bitcoin-cash/1663) |
| Tron | FN-DSA-512 (Falcon), ML-DSA-44 | Keeps address (permission update) | Testnet (Falcon on Nile) | None; audit before the vote | Waiting | [TIP #899](https://github.com/tronprotocol/tips/issues/899) |
| Sui | ML-DSA-65; SLH-DSA-SHA2-128s for vaults | Keeps address (address aliases); vault | Live for accounts | Protocol 145, 2026-12-09; vaults H1 2027 | Signs for upgraded accounts; upgrade not offered | [Sui docs](https://docs.sui.io/develop/transactions/transaction-auth/post-quantum-signatures) |
| Aptos | SLH-DSA-SHA2-128s | Keeps address (key rotation) | Devnet only (AIP-137 accepted) | None | Waiting | [AIP-137](https://github.com/aptos-foundation/AIPs/blob/main/aips/aip-137-post-quantum-aptos-accounts-via-slh-dsa-sha2-128s.md) |
| XRP | ML-DSA-44 | Keeps address (new key, master key off) | Developer network (amendment) | 2028 target | Waiting | [rippled #8815](https://github.com/XRPLF/rippled/pull/8815) |
| Ethereum | Any, through account abstraction | Keeps address (EIP-8141) | Scheduled for Hegotá | Q2 2027, not confirmed | Waiting | [Hegotá](https://ethereum.org/en/roadmap/hegota/) |
| BNB Chain | ML-DSA-44, SLH-DSA-SHA2-128s precompiles (BEP-736) | Vault first, keeps address later | Proposal | Testnet around January 2027 | Waiting | [BEP-736](https://github.com/bnb-chain/BEPs/blob/master/BEPs/BEP-736.md) |
| OP Mainnet and OP Stack | Not decided | Keeps address (EIP-7702 smart account) | Proposal | None | Waiting | [Superchain roadmap](https://optimism.io/blog/a-post-quantum-roadmap-for-the-superchain) |
| Polygon | ML-DSA-65, SLH-DSA-SHA2-128s precompiles | Vault | In development | None | Waiting | [bor #2516](https://github.com/0xPolygon/bor/pull/2516) |
| Monad | SLH-DSA-SHA2-128s precompile (MIP-24) | Vault; keeps address proposed | Proposal | None | Waiting | [MIP-24](https://github.com/monad-crypto/MIPs/blob/main/MIPs/MIP-24.md) |
| Tempo | SLH-DSA-SHAKE-128s, ML-DSA-87 | New address, or keeps address by adding a key | Proposal | None | Waiting | [tempo #9756](https://github.com/tempoxyz/tempo/pull/9756) |
| Sei | ML-DSA-44 | Keeps address | Proposal (SIP-5) | None | Waiting | [SIP-5](https://github.com/sei-protocol/sips/blob/main/sips/sip-5.md) |
| Cosmos SDK chains | ML-DSA-65 (SDK 0.55) | New address | No listed chain runs SDK 0.55 | None | Waiting | [Cosmos SDK docs](https://docs.cosmos.network/sdk/latest/keys/post-quantum-keys) |
| Celestia | ML-DSA-65, or a 2-of-2 with secp256k1 | New address | Proposal (ADR-035) | None; app v13, off until governance | Waiting | [celestia-app #8885](https://github.com/celestiaorg/celestia-app/pull/8885) |
| Polkadot | SLH-DSA-SHAKE-128s, then hybrid Falcon | New address (SLH-DSA), keeps address (hybrid) | Proposal (RFC #165) | None | Waiting | [RFC #165](https://github.com/polkadot-fellows/RFCs/pull/165) |
| Solana | Falcon in development; Winternitz in a third-party vault | Likely new address; vault | In development | None | Not planned for the vault: unaudited, funds held by a third-party program | [Helius](https://www.helius.dev/blog/solana-post-quantum-cryptography) |
| Bitcoin | Not chosen (ML-DSA and SLH-DSA candidates) | New address (BIP-360) | Proposal | None | Waiting | [BIP-360](https://github.com/bitcoin/bips/blob/master/bip-0360.mediawiki) |
| Zcash | Bonsai (hash-based) | New address | Proposal (draft ZIP) | None | Waiting | [zips #1518](https://github.com/zcash/zips/pull/1518) |
| Dash | ML-DSA-44/65/87 | New address | Development networks only | None | Waiting | [dash #8310](https://github.com/dashpay/dash/pull/8310) |
| Cardano | Not chosen | Not decided | Research | None | Waiting | [IOG research program](https://www.iog.io/news/cardano-vision-2026-the-research-program-securing-cardano) |

Not announced: Litecoin, Dogecoin (experimental, press only), TON, HyperCore, Injective (press only), and the EVM networks without their own plan (Arbitrum, Base, Avalanche C-Chain, HyperEVM and others follow Ethereum).
