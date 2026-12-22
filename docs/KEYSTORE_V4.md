# Gem Keystore v4 Implementation Source of Truth

Last checked against implementation: 2026-09-02.

This is the short as-built reference for Gem Keystore v4. The long design doc keeps history and rationale; this file records the current implementation contract. The code remains canonical.

## One-Line Model

Gem Keystore v4 stores one encrypted secret file per controlled wallet. Wallet/account metadata stays in the mobile databases. The keystore file id is deterministic from the wallet id.

## Core Ownership

- `gem_keystore`: BIP-39 helpers, v4 encrypted file format, v3 WalletCore reader, raw secret storage. The `Keystore` trait is the backend-neutral contract (import, decrypt, verify, change password, list, delete); `FileKeystore` is its unix file backend (owner-only files, atomic rename, process-global lock). Sealing and opening a v4 secret lives in `storage/secret.rs`, so a browser backend only has to supply record IO. `open`, `import_v3` and `delete_v3` are file-backend-only.
- `gem_derivation`: wallet id derivation, account derivation, private-key import validation, chain address creation, account public keys (`Account.extended_public_key`).
- `gem_auth`: shared device-auth header format (Ed25519 build + verify), used by both the client and the backend.
- `gemstone`: UniFFI boundary over `gem_keystore` and `gem_derivation`, plus keystore-internal signing (`GemKeystore.sign`/`sign_auth`, `MessageSigner.sign_with_keystore`) routed over the per-chain `gem_*` signer crates, and the client device-auth wrappers.
- `GemWalletService` owns create/import/delete/export orchestration, duplicate detection, wallet-store updates, current-wallet changes, and subscription invalidation. Mobile apps provide the database, file, authentication, and secure-password adapters plus UI.

`gem_keystore` must stay secret-storage-only. It must not depend on app primitives, chain crates, signer, or account derivation. The signing dispatch lives in `gemstone`, not in `gem_keystore`.

## Keystore ID

- The v4 `keystore_id` is `keystore_id_for_wallet(wallet.id)`.
- It is a deterministic UUID v5 from the wallet id, using the Rust `KeystoreId::from_wallet_id` namespace.
- It is a filename and authenticated header field only. It is not secret material and is not KDF input.
- Public keystore id inputs accept only canonical lowercase UUID v4 or v5.
- Real v4 wallet files should use v5. UUID v4 is accepted for legacy tests/temp/direct-id cases.
- Never infer migration state from "is this string a UUID". WalletCore v3 ids can also be UUIDs.

File path:

```text
<base_dir>/<keystore_id>.json
```

## v4 File Format

JSON layout (see [crates/gem_keystore/README.md](../core/crates/gem_keystore/README.md) for the full example):

```json
{
  "version": 4,
  "id": "<uuid v5>",
  "kind": "mnemonic | private_key",
  "crypto": {
    "kdf": { "algorithm": "argon2id", "memory_kib": 19456, "iterations": 2, "parallelism": 1, "salt": "<hex>", "output_len": 32 },
    "cipher": { "algorithm": "aes-256-gcm", "nonce": "<hex>", "tag_len": 16 },
    "ciphertext": "<hex, tag appended>"
  }
}
```

The plaintext inside the ciphertext is the raw secret bytes (UTF-8 phrase or raw key), interpreted by the authenticated `kind`.

Security rules:

- The metadata is plaintext but every field except `crypto.ciphertext` is authenticated as AES-GCM AAD, via a canonical re-serialization of the parsed values (reformatting the JSON is harmless; changing any value fails authentication).
- Managed reads require the authenticated `id` to match the filename id.
- Metadata from `list`, `get_meta`, or `inspect` is not proof of migration success.
- Passworded `verify` or a real decrypt is required before trusting a file for migration state.
- Unknown JSON fields are rejected (`deny_unknown_fields`); nothing unauthenticated can ride along in the file.
- Reads cap file and ciphertext sizes before parsing; writes reject anything the read cap would refuse later.
- Unknown versions, invalid ids, invalid KDF/cipher params, malformed files, and auth failures return typed errors.

Current crypto:

- Argon2id, 19 MiB, 2 iterations, parallelism 1 (OWASP-recommended; the password is a 256-bit random device secret, so the KDF is defense-in-depth).
- Random 16-byte salt per encryption.
- AES-256-GCM with random 12-byte nonce and 16-byte tag.
- Temp-file write, fsync, atomic rename, directory sync.
- Secret files are created with owner read/write permissions.

## Concurrency

`gem_keystore` serializes every file operation (create, read, delete, migrate) through a process-global lock (`OnceLock<Mutex<()>>` in `storage/queue.rs`); each `FileKeystore` operation takes the lock before touching disk.

- The guarantee holds regardless of how callers construct keystores. Both apps provide a shared `GemKeystore`; the remaining Android transaction-signing adapter can also open a transient instance. Every instance serializes through the same static lock.
- Concurrent create/read/delete on one wallet — across threads and across separate keystore instances through the UniFFI binding — cannot corrupt the file or produce duplicates, and create stays idempotent (deterministic id, atomic rename).
- A poisoned lock is recovered with `PoisonError::into_inner`, so subsequent file access remains serialized instead of panicking across the FFI boundary.
- Coverage: Android `GemKeystoreConcurrencyTest` (a Robolectric integration test) races 8 threads through create/read/delete on one wallet from independent `GemKeystore` instances.

## Secret Payload

The encrypted payload is exactly one of:

- sanitized BIP-39 mnemonic phrase
- raw private-key bytes

v4 does not store wallet names, app wallet ids, account lists, addresses, public keys, derivation paths, xpubs, or WalletCore `activeAccounts`.

## Account Public Keys

Public keys live in the mobile DB account rows (`Account.extended_public_key`), not in the keystore file. `gem_derivation` populates the field whenever it creates an account (import, create, and chain backfill via `add_accounts`):

- Bitcoin-family chains store the extended public key (xpub/zpub).
- Cardano stores nothing (no single reusable public key).
- Every other chain stores the hex-encoded raw public key (secp256k1 or ed25519 per chain).

Consumers read the field from the app DB — e.g. WalletConnect serializes the Sui account public key into `sessionProperties.sui_getAccounts`.

Caveat: account rows created by the pre-v4 WalletCore import only carry Bitcoin-family xpubs (empty otherwise). v3 migration moves the secret file only and never rewrites DB account rows, and chain backfill only adds accounts for missing chains. Rows from old imports therefore keep an empty public key until the user re-imports the wallet — that re-import is the supported remedy when a flow needs the public key (e.g. Sui WalletConnect). TON WalletConnect is the exception: when the row has no key, Core reads it from the deployed wallet contract (`get_public_key`) and sends it only if it derives the account address. Aptos gas is measured with the stored key; without one, Confirm measures a sponsored stand-in and signs that as an upper bound, never asking for the password to derive the key.

## Recovery Phrase Generation

New mnemonics are generated in `gem_keystore` (`Mnemonic::generate`):

- Entropy comes from `gem_crypto::random::bytes`, which calls `getrandom::fill` — reading the OS CSPRNG directly (`getrandom(2)` / `getentropy` / `BCryptGenRandom`), not a userspace or seeded PRNG.
- 32 random bytes are drawn and truncated to the BIP-39 entropy length for the requested word count (16 bytes / 12 words … 32 bytes / 24 words), then encoded as an English BIP-39 phrase.
- Entropy is held in `Zeroizing` and wiped once the phrase is built.
- Imported phrases are split on any Unicode whitespace, lowercased, and validated against the BIP-39 English wordlist before use. No Unicode normalization is applied, so words containing compatibility characters (full-width letters, ligatures) are reported as invalid words.

## Password Boundary

iOS:

- The app-wide password is stored as a lowercase hex string in Keychain under the key `password`.
- WalletCore v3 migration passes UTF-8 bytes of that hex string.
- v4 APIs pass decoded raw bytes.

Android:

- Legacy wallet-id entries in the `wallet_password` secure-store namespace are migration inputs only.
- New wallets and routine signing use the single app-wide value stored under `password`; it is not mirrored under wallet ids.
- Startup first migrates any WalletCore v3 file with its legacy wallet password, then `GemWalletService.migrate_to_shared_password` re-encrypts v4 files as needed and deletes the legacy wallet-id entries. A wallet whose file does not accept its legacy password keeps that entry and is reported in the returned error; the other wallets migrate regardless, so one broken keystore never blocks signing for the rest.
- The shared password may be created only while importing the first stored wallet.
- WalletCore v3 migration and v4 APIs pass decoded raw bytes.

Empty v4 passwords are rejected. v3 empty passwords are accepted only for legacy compatibility. On iOS, password lookup, policy lookup, generation and storage share one process-wide lock with authentication changes. Only an authorized first-wallet import may create a password; absent or legacy empty values otherwise fail as missing. A policy chosen before the first password is applied when it is created, and reusing an existing password leaves its policy unchanged (`LocalKeystorePasswordTests`).

### Android Password Keysets

The wallet password store is one AndroidKeyStore key that wraps a Tink AES-GCM keyset in a preferences file, which in turn encrypts the passwords in a second preferences file. The secure preferences store, which holds the passcode flag and the lock interval, and the device key store use the same chain with their own master keys and are never wrapped by the authentication-bound key.

```mermaid
flowchart TD
    PM["AndroidKeyStore master key<br/>gem_wallet_password_master_key"]
    PA["AndroidKeyStore auth-bound key<br/>gem_wallet_password_master_key_authenticated<br/>usable within 10 s of a credential or strong biometric"]
    PK["gem_wallet_password_keyset_prefs.xml<br/>gem_wallet_password_keyset or gem_wallet_password_keyset_authenticated, never both"]
    PV["gem_wallet_passwords.xml<br/>shared password and legacy per-wallet passwords"]
    Legacy["pwd.xml, androidx EncryptedSharedPreferences"]
    PM -- "wraps, passcode off" --> PK
    PA -- "wraps, passcode on" --> PK
    PK -- "AES-GCM, AAD wallet_password:key" --> PV
    Legacy -. "migrated on first read" .-> PV
```

With the passcode on, every password read goes through the hardware's own authentication window. The app still shows the system prompt before each sensitive operation, but the prompt is the UX; the Keystore check is the enforcement, so a hooked `authRequired()` or a tampered preference gets an error, not a password.

```mermaid
flowchart LR
    Site["Call site: export, sign, create, import, rewards"] --> Prompt["requestAuth: system prompt"]
    Prompt -- "success" --> Core["Core get_password, once per operation"]
    Core --> Store["TinkPasswordStore reads gem_wallet_passwords.xml"]
    Store --> Envelope{"Envelope present?"}
    Envelope -- "No" --> Master["Master key unwraps the keyset"]
    Envelope -- "Yes" --> Window{"Keystore: credential or strong biometric within 10 s?"}
    Window -- "No" --> Fail["UserNotAuthenticatedException: read fails, nothing decrypted"]
    Window -- "Yes" --> Unwrap["Auth-bound key unwraps the keyset in memory"]
    Master --> Decrypt["Tink AEAD decrypts the password"]
    Unwrap --> Decrypt
    Decrypt --> Open["Core opens the v4 file"]
```

The lock screen, the lock timer and the Settings toggle read `passwordProtection.authenticationRequired() || securityPreferences.authRequired()`: the envelope's presence is the source of truth and the preference can only add the requirement, never remove it.

Every transition rewrites the keyset file in one commit, so an interrupted switch leaves one consistent state. The reset out of a lost key is deliberately narrow: a store that still holds any wallet's password is never reset.

```mermaid
stateDiagram-v2
    Unprotected: Unprotected, gem_wallet_password_keyset under the master key
    Protected: Protected, gem_wallet_password_keyset_authenticated under the auth-bound key
    Lost: Key lost, alias absent or permanently invalidated
    [*] --> Unprotected
    Unprotected --> Protected: enable in Settings, in the onboarding offer, or at the first unlock after an upgrade with the passcode on. New auth key, wrap, write the envelope and remove the plain entry in one commit, delete the master key
    Protected --> Unprotected: disable in Settings. New master key, wrap, write the plain entry and remove the envelope in one commit, delete the auth key
    Protected --> Lost: screen lock removed. Enrollment changes do not invalidate the key
    Lost --> Lost: every read fails, wallets are restored from their phrases
    Lost --> Unprotected: next create or import, only when no wallet is stored and the store holds nothing but the shared password. Envelope removed, auth key deleted, new keyset; the next unlock protects it again
```

| Store | Values file | Keyset file and entry | Keystore alias |
|---|---|---|---|
| Wallet passwords | `gem_wallet_passwords.xml` | `gem_wallet_password_keyset_prefs.xml`, `gem_wallet_password_keyset` or `gem_wallet_password_keyset_authenticated` | `gem_wallet_password_master_key` or `gem_wallet_password_master_key_authenticated` |
| Secure preferences | `gem_secure_preferences.xml` | `gem_secure_preferences_keyset_prefs.xml`, `gem_secure_preferences_keyset` | `gem_secure_preferences_master_key` |
| Device keys | `gem_device_keys.xml` | `gem_device_master_key.xml`, `ngen_gem_keyset` | `gem_device_master_key` |
| Legacy | `pwd.xml` | androidx EncryptedSharedPreferences keysets, migrated out on first read; the file is cleared once only its keysets remain, so a drained store never needs the androidx master key | androidx master key |

## Keystore-Internal Signing

Routine signing runs inside Rust. The decrypted key never crosses the UniFFI/JNI boundary, and neither do these signing methods: Core's own services pass the keystore id, the wallet's account, prepared input, and password bytes, and receive only signatures.

- `GemKeystore.sign(keystore_id, account, input, password) -> [signature]`: loads the key internally, routes by transaction input type (transfer, token transfer, swap, stake, token approval, perpetual, account action, data, etc.), signs, and returns signatures. Multi-signature chains return more than one.
- A transaction or personal message on Sui signs with one of two keys of the recovery phrase, so `GemKeystore.sign` and `MessageSigner.sign_with_keystore` hand the signer both: the private key (`derive_private_key_from_mnemonic`), then the ML-DSA-65 seed (`derive_ml_dsa_65_seed_from_mnemonic`, see [docs/POST_QUANTUM.md](POST_QUANTUM.md)). The signer reads them through `Ed25519MlDsa65SigningKey` in the `signer` crate, which refuses an Ed25519 key pair in their place. A private-key wallet has only the private key. A network without an ML-DSA-65 seed gets the one key at its default path.
- `GemKeystore.sign_auth(keystore_id, account, hash, password) -> signature`: signs a device / WalletConnect auth hash.
- `MessageSigner.sign_with_keystore(keystore, keystore_id, account, signers, password) -> signature`: typed/personal message signing, selected by `signType` (EIP-191, EIP-712, SIWE, Sui/Ton/Tron personal, base58). `signers` are the addresses the network accepts for the account; only a Sui personal message reads them.

Which key signs for an account of a recovery phrase (`derive_private_key_from_mnemonic` in `gem_derivation`; signing and private-key export share it):

- The key at the network's default derivation path. The account says which network; its recorded `derivation_path` is not used, because every phrase account has always been derived at the default path and old rows can carry another label: Android recorded Solana's coin path `m/44'/501'/0'` while deriving the address and the key at `m/44'/501'/0'/0'`.
- A wallet imported as a private key has one key and signs with it for its account.

Boundaries:

- Raw-key signers are not on the UniFFI surface: `ChainTransactionSigner`, `MessageSigner.sign(private_key)`, and `sign_auth_message_hash` are internal Rust only (used by `GemKeystore` and tests).
- `export_private_key` and `export_recovery_phrase` remain for explicit reveal/backup only, never for routine signing. The raw `private_key` helper is Rust-test-only and is not exported over UniFFI.
- The signing router (`ChainTransactionSigner`) lives in `gemstone`, over the per-chain `gem_*` signer crates. `gem_keystore` stays storage-only.
- Password bytes are zeroized after each call: Core wraps them in `Zeroizing` for every keystore read, and iOS `withV4Password` does the same for the app-side export and migration calls.

App entrypoints:

- Transaction signing is owned by [`GemConfirmTransferService`](../core/gemstone/src/services/confirm/transfer.rs): one password read per submit signs the transaction and, for a swap that needs one, its Permit2 permit. Neither app signs a transaction.
- WalletConnect message signing is owned by [`GemSignMessageService`](../core/gemstone/src/services/wallet_connect/sign_message.rs).
- Wallet authentication signing is owned by [`GemAuthService`](../core/gemstone/src/services/auth/mod.rs).

## Device Authentication

The `Gem <base64>` `Authorization` header format lives in the shared `gem_auth` crate, used by both the client and the backend — see [DEVICE.md](DEVICE.md#authentication) for the wire format.

Keystore side:

- `gemstone` exposes the client wrappers over UniFFI (over `gem_auth`): `generate_device_key_pair`, `device_public_key`, `sign_device_auth`.
- The device key pair is generated in Rust so both apps stay consistent. The private key is a 32-byte Ed25519 seed drawn from `getrandom` (the OS CSPRNG, the same source as recovery-phrase entropy), held in the app's secure storage; the signature is produced by Rust.

## iOS App Contract

Source paths:

- [Local keystore and Wallet legacy-id extension](../ios/Packages/GemstoneServices/Sources/Keystore/LocalKeystore.swift)
- [Core wallet service](../core/gemstone/src/services/wallet/mod.rs)
- [Core GemKeystore API](../core/gemstone/src/keystore/keystore.rs)

Rules:

- `GemKeystore.keystoreId(walletId:)` derives the keystore identifier from `wallet.id.id`.
- v4 wallets should keep `Wallet.externalId == nil`.
- `Wallet.externalId` is legacy-only and exposed as `legacyV3Id = externalId ?? id.id`.
- iOS v3 migration locates the WalletCore file using `legacyV3Id`; v4 files share the same directory but never match its name, suffix, or JSON `id` rules.
- iOS passes `wallet.id.id` to `migrate_v3`; Rust derives the keystore id and verifies the binding.
- iOS does not update the wallet DB after v3 migration.
- A verified migration deletes the v3 file; the migration-pending marker is the v3 file's presence (see Migration Semantics).
- If migration fails before the verified v4 write, the v3 file remains and startup retries later.
- If the app crashes after v4 write, the next launch re-runs migration idempotently and finishes the v3 cleanup.
- Startup logs per-wallet migration failures instead of swallowing them silently.
- Deleting a wallet removes every secret copy: the v4 file and any v3 file that never migrated. It does not delete the shared app-wide password.

Important test coverage:

- v3 file keyed by `wallet.id.id`
- v3 file keyed by real legacy WalletCore `externalId` UUID
- migration idempotency
- v4 read after migration without DB `externalId` update

## Android App Contract

Source paths:

- `android/gemcore/src/main/kotlin/com/gemwallet/android/ext/Wallet.kt`
- `android/app/src/main/kotlin/com/gemwallet/android/services/MigrateV3KeystoreService.kt`
- `android/app/src/main/kotlin/com/gemwallet/android/services/CheckAccountsService.kt`

Rules:

- Android computes `Wallet.keystoreId` from `wallet.id.id` on demand.
- Android does not persist an `external_id` for v4 lookup.
- Android v3 files are located at `<dataDir>/<wallet.id.id>`.
- Android passes `wallet.id.id` to `migrate_v3`; Rust derives the keystore id, verifies the binding, and deletes the v3 file.
- Android runs migration whenever the v3 file still exists; its presence is the migration-pending marker.
- There is no v3-to-v4 DB update.
- Migration failures are logged and retried next launch while the v3 file remains.
- Account backfill uses Rust `add_accounts`; it should not export mnemonic/private key into Kotlin.
- Deleting a wallet removes every secret copy (the v4 file and any v3 file that never migrated); it does not delete the shared app-wide password.

## Migration Semantics

- Normal v4 decrypt APIs do not silently upgrade or rewrite v3 files.
- v3 support exists only for explicit migration.
- `migrate_v3` takes the app's `wallet_id`; Rust derives the deterministic keystore id from it.
- After import, Rust verifies the binding: the migrated secret must derive the wallet id (account address + wallet type) it is stored under. On mismatch the staged v4 file is deleted, the v3 file is preserved, and the migration fails.
- A verified migration deletes the v3 file. Its presence is the migration-pending marker; both apps run migration while it exists and skip once it is gone, so Argon2id is not re-run on normal launches.
- If the target v4 file already exists, Rust authenticates it with the supplied new password, re-verifies the binding, and finishes the v3 cleanup (crash-safe idempotent retry).
- A corrupt staged v4 file (parse/authenticated-header corruption, not a wrong password) is deleted and rebuilt from the v3 file on the next migration run.
- Wrong password never overwrites an existing v4 file.
- Importing the phrase of a wallet that already has a record but no v4 file rebuilds the file and answers `Existing`. A file is absent only on a not-found result; a file that exists but cannot be read or looked up is an error, never treated as absent, so it is neither rebuilt nor rolled back. The rollback after a failed record write deletes only a file that import itself wrote (`StoredSecretMeta.created`; gemstone tests `test_importing_the_phrase_again_rebuilds_a_missing_secret`, `test_an_unreadable_secret_is_never_rebuilt_or_removed`, `test_a_failed_wallet_write_keeps_a_secret_the_import_reused`).
- `GemWalletService.delete_wallet` removes every on-disk copy (the v4 file and any v3 file that never migrated) before deleting wallet metadata, so no secret is orphaned. Deleting one wallet must not delete the shared app-wide password.
- Downgrading to a pre-v4 build after migration is not supported: the v3 file is gone once the wallet has migrated.
- Legacy v3 files written by WalletCore can carry an empty scrypt salt. The v3 reader accepts salt lengths from zero up to the maximum and relies on the MAC for authentication. Do not reintroduce a minimum salt length; it strands real wallets with a blank phrase or a missing-password error (fixture `core/crates/gem_keystore/testdata/v3_empty_salt_mnemonic.json`, gemstone test `migrate_v3_empty_salt_mnemonic_round_trip`).

## Mobile Import/Create Flow

- Preview/import planning derives wallet id and accounts without writing a keystore file.
- Create/import writes v4 under `keystore_id_for_wallet(wallet_id)`.
- `GemWalletService` inserts wallet/account metadata through the app's store adapter.
- New v4 wallets never write WalletCore v3 files.
- iOS maps new v4 wallets with `externalId: nil`.
- Android stores no external id for v4 lookup.

## Security Invariants

- Do not log, print, persist, snapshot, or expose mnemonic/private-key material.
- Routine maintenance paths must call Rust APIs returning non-secret outputs.
- Routine signing runs inside Rust (`GemKeystore.sign`/`sign_auth`, `MessageSigner.sign_with_keystore`); the decrypted key does not cross the FFI boundary, and raw-key signers are not exported.
- Mnemonic/private-key export is only for explicit backup/recovery UI.
- Deleting a wallet must remove every on-disk secret copy (v4 and any v3) before wallet metadata; retain the shared app-wide password.
- Header inspection is diagnostic only and never migration proof.
- All path construction must go through validated keystore ids.
- Keep v3 parsing capped and typed-error based.
- Keep WalletCore references out of production keystore flows except explicit legacy migration support during rollout.
- A thrown Keychain or Keystore read error is not "absent". Only a confirmed not-found result may create a new password; errors propagate and never remove, overwrite, or regenerate existing password or keystore material.
- Android verifies an empty preferences load against the file on disk (backup first, as the platform restores it) before treating a password or keyset as absent, wraps the Tink keyset with the Keystore master key on every path and re-wraps a cleartext keyset in place, and generates a new keyset only while the value file is empty. A shared-password migration failure is shown at startup, not only logged (`SecureStorageFailureInstrumentedTest`, `EncryptedKeysetTest`).
- When Android authentication is enabled, the password keyset is wrapped with a Keystore key that requires a device credential or strong biometric within the last 10 seconds; every password read unwraps it, so neither the preference nor a process hook can bypass it, and a missing or tampered envelope fails closed. Enabling it in Settings or in the onboarding offer, or the first unlock of an installation that already had authentication on, converts the keyset in one commit; a failure is shown at startup and the wallet keeps the unprotected keyset. Removing the screen lock invalidates the key, so wallets must then be restored from their recovery phrases: once every wallet is removed, the next create or import finds the key lost, discards the keyset and the one shared password it still holds, and starts a new store that the next unlock protects again. A store that holds any other password, or a key that is only waiting for authentication, is never reset (`PasswordKeysetInstrumentedTest`, `LockViewModelTest`, `MainViewModelStartupErrorTest`).
- Uninstall semantics differ by platform: iOS Keychain items survive app removal, so a broken password item persists across reinstall, while Android app removal wipes the password store, master key, and keystore files, so reinstalling without a backed-up phrase loses the wallet. Recovery guidance and support scripts must never recommend reinstall as a fix.

## Misc

### Benchmarks

The Argon2id KDF defaults dominate every encrypt/decrypt. Measure with:

- Rust (release): `cargo bench -p gem_keystore --features storage`
- iOS: `KeystoreBenchmarkTests` in the Keystore package (prints medians)
- Android: `GemKeystoreBenchmarkTest` integration test (logs medians, `GemKeystoreBenchmark` tag); it runs on the JVM against the debug host library, so its numbers are not device numbers

Mobile numbers are only representative on a real device with a release Gemstone build; debug builds are several times slower.

### Inspecting v4 Files

v4 files are plaintext JSON, so `cat`/`jq` work directly for debugging. The metadata is unauthenticated until a passworded `verify`/decrypt runs in Rust — do not use it to decide migration success, wallet ownership, or secret validity.

## Known Follow-Ups

- Migration failures are logged and retried on next launch; decide whether they also need durable telemetry or user-visible recovery.
- Adding another platform backend (web over IndexedDB): implement the `Keystore` trait over that platform's record storage, reusing `storage/secret.rs` to seal and open the v4 envelope and the `SecretPayload` constructors to validate input. The trait is synchronous today, so a browser backend needs an in-memory mirror or an async variant.

## Migration failures

A v3 keystore that will not migrate is not destructive: Core leaves that wallet on its legacy password and it keeps working, so there is nothing for the user to recover and no recovery screen to show. iOS records migration failures at startup through `debugLog`, only in debug builds.

The synchronous `Keystore` trait is shaped for a platform that stores a secret behind a blocking call. A browser backend would need an in-memory mirror to satisfy it; reopen that when there is a browser backend to satisfy, not before.
