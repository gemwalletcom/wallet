# Post-quantum accounts

How Gem signs for an account that moved to a post-quantum key. Where each network stands, and the wallet work left, is tracked in [issue #2134](https://github.com/gemwalletcom/wallet/issues/2134).

- **Keys:** the post-quantum key is derived from the recovery phrase by the network's own standard, never from the account's existing private key, so the phrase the user already backed up restores it in any wallet that follows the standard. A wallet imported as a bare private key has no phrase to derive it from.
- **Signing:** the wallet reads which keys the network accepts for the account when it loads a transaction or signs a message, and the signer uses the matching one. It refuses when none of them is a key this wallet derives.
- **Library:** ML-DSA-65 is signed with `mysten-mldsa-native-rs`, a Rust wrapper over the `mldsa-native` C implementation, which Sui's Rust SDK also uses. Signing is hedged, the FIPS 204 default: fresh randomness for every signature, so two signatures of one message differ.

## Sui

Gem signs for a Sui address with whichever of the wallet's keys the address accepts. It does not offer the upgrade yet.

| | |
|---|---|
| Scheme | ML-DSA-65 (FIPS 204), hedged signing with an empty context, over the same BLAKE2b-256 digest of the intent message that Ed25519 signs |
| Key | The rule of Sui's CLI and SDK: `ML-DSA-65 KeyGen(ξ)`, with `ξ` the SLIP-10 node secret of the BIP-39 seed under the HMAC key `ML-DSA-65 seed` at `m/94'/784'/0'/0'/0'`. `derive_ml_dsa_65_seed_from_mnemonic` in `gem_derivation` derives `ξ`. The key and address equal the ones `@mysten/sui` 3.1.2 derives from the same phrase; the signature fixture was made with that SDK's ML-DSA library (`@noble/post-quantum`) and verified by the SDK; the tests check that Gem's signature carries the same public key and that both verify over the same digest. |
| Which key signs | An address's alias set (`0x2::address_alias::AddressAliases`) lists the addresses whose signatures the network accepts for it; an address that never enabled aliases is its own only signer. The transaction load reads the set from the address's `AddressAliases` object (`SuiClient::get_address_signers`), checks the object is the one derived for that address, and puts it into `TransactionLoadMetadata::Sui`. When the lookup fails, the sender is taken as its own only signer, so the wallet signs with Ed25519 and a send is never blocked by the lookup; the network refuses that signature if the address no longer accepts the key. The signer uses the Ed25519 key when its address is in the set, otherwise the ML-DSA-65 key when its address is, otherwise it refuses. |
| On chain | The signature is `0x07 ‖ signature (3,309 bytes) ‖ public key (1,952 bytes)`; the address of an ML-DSA-65 key is `BLAKE2b-256(0x07 ‖ public key)` |
| Upgrade | Not offered. An account moved to its ML-DSA-65 key elsewhere (the key's address added as an alias, the Ed25519 address removed) keeps sending from Gem. |
| Personal messages | Signed with the key a transaction would use: the alias set is read when the user confirms, with the same fallback when the lookup fails. A dApp has to check the address's aliases to accept the ML-DSA-65 signature. `@mysten/sui` 3.x does when its verify helpers get a client; its offline check, and a node asked without `check_address_aliases`, accept only the address's own key. |
| Open gap | A wallet imported as a private key has no ML-DSA-65 key, so it cannot sign for an address that removed its Ed25519 signer. |
