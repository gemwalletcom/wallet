# Device

Every install registers a device with the backend, tells it which wallet addresses to watch, and streams updates over one authenticated WebSocket. Every `/v1/devices/*` request, including the stream upgrade, is signed with the device key.

## Authentication

Requests are signed with [HTTP Message Signatures (RFC 9421)](https://www.rfc-editor.org/rfc/rfc9421) using the device's Ed25519 key, and carry the SHA-256 of the body as [`Content-Digest` (RFC 9530)](https://www.rfc-editor.org/rfc/rfc9530). A wallet-scoped request names its wallet in the `Gem-Wallet-Id` header, the way `Stripe-Account` scopes a Stripe request, so the wallet id stays out of the URL and no delimiter can split it:

```
GET /v1/devices/transactions?asset_id=near&limit=5
Gem-Wallet-Id: view_near_alice.near
Content-Digest: sha-256=:47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=:
Signature-Input: device=("@method" "@path" "@query" "content-digest" "gem-wallet-id");created=1762870000;keyid="<device_id_hex>"
Signature: device=:<base64 Ed25519 signature>:
```

The signature covers the method, the path, the raw query as sent (`?` alone when there is none), the `Content-Digest`, and `Gem-Wallet-Id` on wallet-scoped requests. `created` is the Unix time in seconds and `keyid` the 64-hex Ed25519 public key. The signed message is the RFC 9421 signature base, one named line per component:

```
"@method": GET
"@path": /v1/devices/transactions
"@query": ?asset_id=near&limit=5
"content-digest": sha-256=:47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=:
"gem-wallet-id": view_near_alice.near
"@signature-params": ("@method" "@path" "@query" "content-digest" "gem-wallet-id");created=1762870000;keyid="<device_id_hex>"
```

The backend accepts these headers only in exactly this form: the `device` label, these components in this order, then `created` and `keyid`, and a single `sha-256` digest. Any other spelling, order or extra parameter is rejected, and so is a `Gem-Wallet-Id` the signature does not cover.

Releases before the v1 client call `/v3/devices/*` and `/v2/devices/*`, served by the same handlers, with the `Gem` header:

```
Authorization: Gem base64(<device_id_hex>.<timestamp_ms>.<wallet_id>.<body_hash_hex>.<signature_hex>)
```

Five dot-separated parts: the 64-hex Ed25519 public key, the Unix timestamp in milliseconds, the wallet id (empty for a non-wallet endpoint, which leaves `..` between the timestamp and the hash), the SHA256 of the body, and the 128-hex Ed25519 signature over `{timestamp}.{method}.{path}.{walletId}.{bodyHash}`. Under `/v3` the signed path is the path and the raw query string exactly as sent; under `/v2` it is the path alone:

```
1706000000000.GET./v3/devices/transactions?asset_id=ethereum&limit=5.multicoin_0x742d35Cc6634C0532925a3b844Bc9e7595f0bEb.e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
```

The backend checks the body hash on every signed request, including requests without a body, and keeps the timestamp within the configured tolerance.

Both schemes live in the shared `gem_auth` crate, used by the client and the backend; the device key never crosses the FFI boundary ([Keystore v4](KEYSTORE_V4.md)). Backend side: [device authentication](../core/apps/api/src/auth/device/middleware.rs), [HTTP message signature](../core/crates/gem_auth/src/http_signature.rs), [`Gem` header](../core/crates/gem_auth/src/device_signature.rs), [request guards](../core/apps/api/src/auth/device/guards/mod.rs).

A monitor that cannot sign for itself asks `daemon device_signer`, which signs with the test device key in `DAEMON_SIGNER_KEY_SECRET`. `POST /sign?method=&path=&wallet_id=`, with the request's body, returns the signed headers to send, for `/v1/devices/*` only. It signs whatever it is asked, so only the monitor may reach it.

## Device key storage

Core owns the device key pair. `GemDeviceKeyService` reads the Ed25519 private key through `GemSecureStore` under `device_private_key`, with the public key beside it under `device_public_key`, generates the pair on the first read of an installation, and keeps it in memory for the process. The apps provide the store and never derive, sign with, or copy the key themselves.

- iOS: a Keychain item named `gateway` plus the key, `whenUnlockedThisDeviceOnly`, no authentication policy. The pre-namespace items `devicePrivateKey` and `devicePublicKey` held raw bytes; a read that finds no namespaced item hex-encodes the legacy item into it once.
- Android: an entry in the secure preferences store, `gem_secure_preferences.xml`, encrypted by the `gem_secure_preferences_keyset` Tink keyset under the `gem_secure_preferences_master_key` Keystore key. Older installations kept the pair in a separate store, `gem_device_keys.xml` with the `ngen_gem_keyset` keyset under `gem_device_master_key`, and before that in the `device_keys` DataStore; a read that finds no secure preferences entry copies the value forward once. The device key is never wrapped by the authentication-bound key that protects the wallet password ([Keystore v4](KEYSTORE_V4.md)), so device registration and the stream keep working while the app is locked.

Reinstalling the app on Android creates a new device key and therefore a new device record; on iOS the Keychain item survives removal, so the device id is kept.

## Device record and subscriptions

One record per install, the shared `Device` primitive: push token, locale, currency, app version, push and price-alert flags, and `subscriptionsVersion`, bumped whenever the subscription set changes so either side can tell the two disagree.

```
GET/POST/PUT  /v1/devices          GET  /v1/devices/is-registered
GET/POST/DELETE  /v1/devices/subscriptions
```

Wallet-scoped endpoints such as `/v1/devices/assets` return `404` until that wallet is subscribed, so a wallet is subscribed before the first wallet-scoped fetch for it. `GET /v1/devices/rewards` only needs the wallet to be known: a rewards profile is public, so any device may read it.

```mermaid
flowchart LR
    Start["App start"] --> Sync["One device sync, concurrent callers join it"]
    Triggers["Wallet import or delete, currency, push token, wallet observer"] --> Check{"Local state changed?"}
    Check -- no --> Skip["No requests"]
    Check -- yes --> Sync
    Sync --> Subs["Reconcile subscriptions"]
    Sync --> Device["PUT device"]
    Subs --> Record["Record what was published"]
    Device --> Record
```

Subscriptions are reconciled by diffing local wallets against `GET /v1/devices/subscriptions`: missing addresses are added per wallet grouped by chain, and wallets the backend still knows but the device no longer has are removed in full. A sync reconciles when the remote `subscriptionsVersion` differs from the local one, or when this install has never published its device, because a record adopted after a reinstall carries a version counted by the previous install. The backend keeps the version honest from its side: dropping a dormant device's subscriptions (no update for 120 days) resets its version to `0`, so the next sync sees the difference and resubscribes. Registration comes first; if it fails nothing else assumes the device exists and the next sync retries. App start always checks the remote record so one lost by the backend is recreated, and publishes the app version, which changes only between launches, so a new version alone never holds a request or the stream behind the launch sync.

The backend checks every address before it saves or queues anything. A phrase or private key wallet must send every address, and the one inside its wallet ID, exactly as Core derives it ([`is_derived_address`](../core/crates/gem_address/src/lib.rs)), so an EVM address needs its checksum, and one that fails refuses the whole request with 400. Aptos also accepts the form without leading zeros, which wallets created before 2026-08-04 still send. A view-only address was typed by the user, and Android saved it as typed until 2026-08-27, so it goes through [`parse_address`](../core/crates/gem_address/src/lib.rs) like any address typed in the apps: the backend saves its checksummed form, keeps the wallet ID as typed, and leaves out a wallet it cannot use. Refusing it would fail the device sync that every wallet request waits for, and so block the user's other wallets.

[`GemDeviceService`](../core/gemstone/src/services/device/mod.rs) owns registration, divergence detection, serialization of concurrent syncs and the published-state checkpoint; [`GemSubscriptionService`](../core/gemstone/src/services/subscription/mod.rs) owns reconciliation. Divergence is derived from the current device and the local `subscriptionsVersion`, which Core bumps on wallet import, delete and chain setup, so a service that writes a record value (the currency) just writes it and the next occasion finds the difference; a new field needs the field and the comparison, no new call site. The values that decide whether the backend may push at all are written through `GemDeviceService` and synced at once: `set_push_enabled`, because the push token is read from the platform at that moment, and `set_price_alerts_enabled`, because the next occasion may be the next app open and price alerts are pushed while the app is closed.

| Occasion | Check |
|---|---|
| App start | `synchronize()`, unconditional |
| Any wallet-scoped device request | `DeviceSyncPreflight` before the request goes out |
| Stream connection | `prepareConnection` |
| Wallet or account change | iOS `SubscriptionsObserver` through `AppLifecycleService`; Android `DeviceObserverService` |

Rules both platforms keep:

- Published state is recorded only after a successful sync; a failed sync leaves the divergence for the next trigger.
- Adding a wallet never removes other wallets' subscriptions; deleting one removes its own.

Code: [iOS device platform](../ios/Packages/GemstoneServices/Sources/Device/DevicePlatform.swift), [Android device platform](../android/data/services/gemstone/src/main/kotlin/com/gemwallet/android/data/services/gemstone/device/DevicePlatform.kt), [Android wallet trigger](../android/data/services/gemstone/src/main/kotlin/com/gemwallet/android/data/services/gemstone/device/DeviceObserverService.kt).

## WebSocket stream

`wss://api.gemwallet.com/v1/devices/stream`, authenticated once at upgrade with the signature headers above, carries price, balance, transaction, price-alert, NFT, perpetual, in-app-notification, fiat-transaction, wallet-configuration and support updates. It runs as its own service (`api websocket_stream`); reconnects replay at most `DeviceStreamHistoryLimit` (default 25) missed events, and price updates are batched every `DeviceStreamPricesInterval` (default 5 seconds). A wallet's first transaction event goes out at once; the ones that follow within `DeviceStreamTransactionsInterval` (default 1 second) are merged into one, and what a closing connection has not sent is kept for the next one. The service reads these settings when it starts.

Client messages are `{"type": ..., "data": {"assets": [...]}}` with the type `subscribePrices` (the first request on every connection, answered with current USD prices and fiat rates), `addPrices` (prices for the expanded set, no rates), `unsubscribePrices` and `getPrices` (once). `subscribeRealtimePrices` and `unsubscribeRealtimePrices` are still accepted and ignored.

Server events, defined by `StreamEvent`:

| `event` | Payload |
|---|---|
| `prices` | prices and optional fiat rates |
| `balances` | wallet and affected asset ids |
| `transactions` | wallet, transaction ids and affected asset ids (no separate balance event follows), and `details` with the transactions themselves when there are at most `DeviceStreamTransactionsLimit` (default 0, ids only) |
| `priceAlerts` | affected asset ids |
| `nft`, `perpetual`, `fiatTransaction` | affected wallet id |
| `walletConfiguration` | wallet id whose configuration must be refreshed, sent when a check finds that an account's status changed |
| `inAppNotification` | wallet id and notification |
| `support` | support-stream event |

Both balance and transaction events carry `assetIds` arrays; the singular `assetId` is gone and every release from [2.104](https://github.com/gemwalletcom/wallet/releases/tag/2.104) reads the arrays. The server closes the connection when a client message cannot be processed, so the client reconnects and replays its subscriptions instead of keeping a silently failed one.

How the apps drive it:

- Both apps use `GemStreamService` for connection preparation, session eligibility, device synchronization, reconnect resets and event application in the current currency; native observers own foreground and session observation, socket I/O, cancellation and ordered forwarding. Session changes while backgrounded cannot open a connection, and a wallet change finishes the previous observer before opening its replacement.
- Wallet setup and asset enable or disable rebuild the price subscription from the stored enabled assets; nothing calls `POST /v1/prices`. Extra requests from asset details and swaps are retained across reconnects and cleared on a wallet switch.
- Subscription changes are serialized; a failed send keeps the assets pending, and each new connection resets the sent state before resubscribing.
- Events are applied in order, rates before later prices. `GemStreamService::decode_event` applies only local effects (prices, rates, notifications, support); the network follow-up for balance, transaction, NFT, perpetual, price-alert and fiat events runs through `GemStreamService::sync`, started outside the socket loop so applying a replayed backlog never delays the price snapshot; the server sends the backlog first. A transaction event with `details` is stored as it came; one without them makes the app load the wallet's transactions.

The server pings every 30 seconds and closes a connection that leaves two pings unanswered; on shutdown it sends a close frame before draining. Backend: [stream loop](../core/apps/api/src/stream/client.rs), [message handling](../core/apps/api/src/stream/observer.rs), [message types](../core/crates/primitives/src/stream.rs), [price payload](../core/crates/primitives/src/websocket.rs).

## Wallet authentication

Endpoints that act for a wallet also need proof that the user controls its address. The wallet key signs `Gem Wallet authentication: ` followed by the `AuthMessage` `{"chain", "address", "authNonce"}` serialized as JSON, so anyone shown the text sees whom it is for. The server rebuilds the message, takes the signer's public key from the signature, and derives the address from that key the way the app does; it has to be the wallet's own. Both sides first write the address the way the app derives it today, so a wallet that still holds an older spelling signs the same text: Aptos without leading zeros, TON bounceable, Bitcoin Cash with its prefix. The nonce is always a random value the server made for this device, so a signature works for one request or one quote, and expires with it:

| Endpoint | Nonce | Lives for |
|---|---|---|
| Referrals and redemptions | `nonce` from `GET /v1/devices/auth/nonce`, usable once | `5 minutes` |
| `POST /v1/devices/fiat/quotes/url` | the quote's own id, so the signature approves that quote | as long as the quote |

| Key type | Chain types | Signature |
|---|---|---|
| secp256k1 | Ethereum, HyperCore, Bitcoin, Cosmos, Tron, XRP | EIP-191 personal sign, 65 bytes, accepted only in its low-S form; the public key is recovered from it |
| Ed25519 | Solana, Sui, Aptos, TON, NEAR, Stellar, Algorand, Polkadot | Ed25519 over the message, then the public key: 96 bytes |
| Ed25519 extended | Cardano | the payment key's Ed25519 over the message, then the payment and stake public keys: 128 bytes |

Every signature is hex with `0x`. Referrals and redemptions send it beside the payload, and accept Ethereum addresses only. They also still accept the older signature of apps up to 2.114.117, keccak256 of `{"chain", "address", "authNonce": {"nonce", "timestamp"}}` without the text or EIP-191; the fiat URL never does:

```json
{
  "auth": { "deviceId": "…", "chain": "ethereum", "address": "0x…", "nonce": "…", "signature": "0x…" },
  "data": { }
}
```

The fiat URL already has the address, because the server takes it from the wallet's subscriptions and never from the request:

```json
{ "quoteId": "…", "signature": "0x…" }
```

Both requests are still device-authenticated: the signed `Content-Digest` binds the wallet-signed body to the request.

A dapp can ask for the same signature, so [`reject_gem_auth_message`](../core/gemstone/src/services/wallet_connect/rules.rs) refuses a message that starts with that text before the review opens.

Every chain can sign. Both endpoints above refuse a request without a valid signature; the older `GET /v1/devices/fiat/quotes/{quote_id}/url` still opens without one ([X530](TODO.md)). One crate, `gem_wallet_auth`, signs on the device ([`sign_auth_message`](../core/crates/gem_wallet_auth/src/lib.rs)) and verifies on the server ([`verify_auth_signature`](../core/crates/gem_wallet_auth/src/lib.rs)); a new chain gets its format from its key type. App side: [`GemAuthService`](../core/gemstone/src/services/auth/mod.rs). Backend side: [wallet-signed body guard](../core/apps/api/src/auth/device/guards/wallet_signed.rs), [nonce management](../core/crates/services/src/auth/client.rs), [auth primitives](../core/crates/primitives/src/auth.rs).
