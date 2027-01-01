# Project Structure

Use when you need to find which crate or app owns a capability, or where a new crate belongs.

Core is one Cargo workspace: the shared library behind both apps and the backend services.

```
apps/           # Backend services
gemstone/       # Mobile library, exposed to both apps through UniFFI
crates/         # Shared libraries, chain crates, and provider clients
bin/            # Command-line tools and code generators
fuzz/           # Fuzz targets for the critical parsers
skills/         # Agent guidance (this directory)
```

## Applications and Tools

- `apps/api/`: REST API with authenticated device WebSocket streaming
- `apps/daemon/`: background jobs, queue consumers and the transaction parser
- `apps/dynode/`: node and provider proxy; see its [guide](../apps/dynode/AGENTS.md)
- `gemstone/`: the iOS static library and the Android JNI library. It holds the services and records the apps render ([Feature architecture](../../docs/ARCHITECTURE.md)) and composes chain crates, `swapper`, `payment` and WalletConnect
- `bin/generate/`: app models, mappers, mocks and localization; `bin/uniffi-bindgen/` and `bin/uniffi-kotlin-jni/`: the Swift and Kotlin bindings
- `bin/nodecheck/`: node availability and RPC health checks; `bin/gas-bench/`: Core fee rates against outside gas oracles

## Chain Crates

One `gem_<chain>` crate per chain, built on a family crate where there is one. [New Chain Checklist](new-chain-checklist.md) owns the boundary between them.

- **Bitcoin family**: `gem_bitcoin`, with `gem_zcash` for what diverges
- **EVM family**: `gem_evm`, with `gem_optimism`, `gem_mantle`, `gem_bsc`, `gem_monad`, `gem_tempo` and `everstake` (Ethereum staking) for what diverges. `alchemy`, `ankr`, `blockscout` and `etherscan` are indexer clients for history and token balances
- **Cosmos family**: `gem_cosmos`
- **Hyperliquid**: `gem_hypercore` covers perpetuals, spot and staking on HyperCore
- `chain_traits/` and `chain_primitives/`: the traits and types every chain crate implements
- `chain_providers/`: builds each chain's provider and runs node checks for the backend; `node_probes/`: the calls a node check makes

## Shared Crates

- `primitives/`: models shared across crates: what the apps and the server exchange, every type `just generate-models` reads (`Model` derives and `remote_types.yml` entries), and the types storage and domain crates hand to `services`. Nearly every crate depends on it, so code with one owning crate lives in that crate: an edit there does not rebuild the rest
- `gem_client/`: the `Client` trait, implemented by `ReqwestClient` in `gem_reqwest` for server apps, tools and live tests and by `AlienProvider` in gemstone for the apps. A crate on the app path never depends on `gem_reqwest` ([why](development-commands.md#code-quality))
- `gem_jsonrpc/`: JSON-RPC client and types
- `signer/`: signing, verification and key recovery for every key type; it depends on no chain crate
- `gem_derivation/`: public keys, addresses and accounts from a private key for every chain; recovery phrases are its `mnemonic` feature
- `gem_keystore/`: the encrypted keystore files
- `gem_address/`: address validation for every chain, shared by the apps' address inputs and the server
- `gem_auth/`: the signature that authenticates a device's requests; `gem_wallet_auth/`: the signature that proves a wallet controls its address, on every chain
- `wallet_connect_protocol/`: the WalletConnect relay, envelope and session protocol; `gem_wallet_connect/`: the requests and responses inside it
- `sign_in/`: domain and host parsing for Sign-In with Ethereum and Solana messages and the WalletConnect origin checks
- `links/`: the links the app opens: deep links, WalletConnect links and the `UrlAction` that routes them; `payment/`: payment links and requests, WalletConnect Pay included
- `simulation/`: token approvals and contract calls decoded into what the user reviews
- `gem_fluent/`: reader for the Fluent subset our `.ftl` files use, shared by `localizer` and the app string generator
- `gem_hash/`, `gem_encoding/`, `gem_crypto/`, `number_formatter/`, `serde_serializers/`: shared hashing, encoding, cryptography, number formatting and serde helpers
- `gem_tracing/`: logging; `gem_retry/`: the one retry setting and growing delay between attempts; `http_server/`: the HTTP accept loop, error bodies, limits and metrics every backend app shares

## Domain Crates

- `swapper/`: swap providers, DEX and cross-chain, for the apps and the backend
- `fiat/`, `nft/`, `prices/`, `name_resolver/`, `security/`, `defi/`, `yielder/`: provider integrations, one directory per provider; [Core Features and Providers](../../docs/FEATURES.md) lists what each serves
- `coingecko/`, `coinmarketcap/`, `jupiter/`: provider API clients. The assets repository's `cli` builds against some of our crates through a pinned release tag, so check that consumer before removing a public item that has no caller here
- `rewards/`, `support/`, `in_app_notifications/`, `push_notification/`, `lists/`: rules and models for their `services` module
- `localizer/`: the user-facing strings Core produces

## Backend Crates

`services/` is the backend orchestration, and the only crate that builds the `storage`, `cacher`, `streamer`, `search_index` and `pusher` clients ([Backend Layers](architecture.md#backend-layers)). `settings/` reads `Settings.yaml`, `config_keys/` names the values operators tune at run time, `job_runner/` schedules jobs, and `checker/` runs the configured HTTP and WebSocket checks for `daemon checker`.

Storage is PostgreSQL through Diesel, with Redis for caching, RabbitMQ for queues and Meilisearch for search. The apps serve HTTP with axum on Tokio.
