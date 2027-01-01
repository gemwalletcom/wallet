# Project Structure

Use when you need to find which crate or app owns a capability, or where a new crate belongs.
Gem Wallet Core is a Rust-based cryptocurrency wallet backend engine supporting 100+ blockchain networks. It is a Cargo workspace with 60+ crates covering transaction processing, asset management, DeFi integrations, swap operations, and cross-platform mobile support.

## Directory Tree

```
apps/           # Backend services (API, Daemon, Dynode)
gemstone/       # Cross-platform mobile library (UniFFI → iOS/Android)
crates/         # Shared libraries and blockchain implementations
bin/            # Utility binaries
skills/         # Agent guidance documents (this directory)
```

## Applications (`apps/`)

- **API Server** (`apps/api/`): REST API with authenticated device WebSocket streaming
- **Daemon** (`apps/daemon/`): Background services for asset updates, push notifications, transaction indexing
- **Dynode** (`apps/dynode/`): Dynamic blockchain node proxy with caching, monitoring, and metrics

## Cross-Platform Library (`gemstone/`)

Shared Rust library compiled to iOS Swift Package and Android AAR using UniFFI bindings. Contains blockchain RPC clients, swap integrations, payment URI decoding, and message signing.
- Uses `swapper` crate via `gemstone::gem_swapper` module for on-device swap integrations
- Uses `signer` crate for cryptographic signing operations across multiple blockchain types
- **Always use UniFFI remote types for external models** — see [UniFFI Remote and External Types](https://mozilla.github.io/uniffi-rs/latest/types/remote_ext_types.html)

## Blockchain Support

Individual `gem_*` crates for each blockchain with unified RPC client patterns:
- **Bitcoin family** (`gem_bitcoin` family crate plus `gem_zcash`): Bitcoin, Bitcoin Cash, Litecoin, Dogecoin, Dash, Zcash
- **EVM chains** (`gem_evm` family crate plus `gem_optimism`, `gem_mantle`, `gem_bsc`, `everstake`, `gem_monad`, `gem_tempo`): Ethereum, Polygon, Arbitrum, Optimism, Base, Mantle, zkSync, Linea, BSC, Monad, Tempo, and the other chains in `ChainConfig`; see [New Chain Checklist](new-chain-checklist.md) for the crate boundary
- **EVM indexers** (`alchemy`, `ankr`, `blockscout`): address history and token balance providers composed only by `chain_providers`
- **Alternative L1s**: Solana (`gem_solana`), Sui (`gem_sui`), TON (`gem_ton`), Aptos (`gem_aptos`), NEAR (`gem_near`), Stellar (`gem_stellar`), Algorand (`gem_algorand`), Tron (`gem_tron`), XRP (`gem_xrp`), Cardano (`gem_cardano`), Polkadot (`gem_polkadot`)
- **Cosmos ecosystem** (`gem_cosmos`): Cosmos Hub, Osmosis, Celestia, Injective, Sei, Noble

## Utility Binaries (`bin/`)

- **uniffi-bindgen** (`bin/uniffi-bindgen/`): UniFFI bindings generator for iOS and Android
- **generate** (`bin/generate/`): Code generation utilities
- **gas-bench** (`bin/gas-bench/`): Compares Core fee rates with Etherscan, Gasflow, Helius and Jito
- **nodecheck** (`bin/nodecheck/`): Node availability and RPC health checks

## Core Crates

### Blockchain Infrastructure
- `gem_client/`: Client trait abstraction; implementations: `ReqwestClient` in `gem_reqwest` (backend) and `AlienProvider` (mobile)
- `gem_reqwest/`: reqwest-backed `ReqwestClient`, `ReqwestGrpcTransport` and `NativeProvider` for server apps, tools and live tests; crates on the app path never depend on it
- `http_server/`: the hyper accept loop with graceful drain, shutdown signal, JSON error bodies, panic and timeout layers, security headers and per-route HTTP metrics shared by `api`, `daemon` and `dynode`
- `checker/`: configured HTTP and WebSocket checks with steps, retries and warnings, run by `daemon checker`
- `gem_jsonrpc/`: Internal JSON-RPC client library (replaces external alloy dependencies)
- `gem_hash/`: Hashing utilities for blockchain operations
- `gem_fluent/`: Reader for the Fluent subset our `.ftl` files use, shared by `localizer` and the app string generator
- `chain_primitives/`: Primitive types specific to blockchain operations
- `gem_address/`: Address validation and the standard spelling of an address for every chain, shared by the apps' address inputs and the server
- `gem_derivation/`: Public keys, addresses and accounts from a private key for every chain; recovery phrases are its `mnemonic` feature
- `gem_auth/`: The signature that authenticates a device's requests
- `gem_wallet_auth/`: The signature that proves a wallet controls its address, on every chain
- `chain_traits/`: Common traits for blockchain implementations

### Cross-Chain Operations
- `swapper/`: Standalone swap/exchange integration crate supporting DEX and CEX swaps across multiple chains
- `signer/`: Signing, verification and key recovery for every key type; it depends on no chain crate

### Data & Storage
- `primitives/`: Models shared across crates: what the apps and the server exchange, every type `just generate-models` reads (`Model` derives and `remote_types.yml` entries), and the types storage and domain crates hand to `services`. Code with one owning crate lives in that crate, so an edit to it does not rebuild every crate that depends on `primitives`
- `storage/`: Database models, migrations, and data access layer using Diesel ORM
- `cacher/`: Caching layer for improved performance

### Pricing & Market Data
- `prices/`: Price provider implementations (CoinGecko, DefiLlama, Jupiter) behind one `PriceProvider` contract, and the price alert rules
- `coingecko/`, `coinmarketcap/`, `jupiter/`, `dexscreener/`: Provider API clients. The assets repository's `cli` also builds against them through a pinned release tag, so check that consumer before removing a public item that has no caller here

### NFT & Digital Assets
- `nft/`: NFT models, provider factory, and provider clients (OpenSea, Magic Eden, Alchemy, TON)

### Integrations & Services
- `services/`: Backend orchestration and the only crate that builds storage, cache, queue, push and search clients ([Architecture § Backend Layers](architecture.md#backend-layers))
- `fiat/`: Fiat on-ramp/off-ramp providers (MoonPay, Transak, Mercuryo, Paybis, Flashnet)
- `name_resolver/`: Blockchain naming service integrations (ENS, SNS, etc.)
- `security/`: Security and fraud detection provider integrations
- `pusher/`: Gorush push gateway client
- `gem_hypercore/`: Perpetuals (perps) trading support via Hyperliquid integration

### Utilities & Support
- `localizer/`: i18n support for 20+ languages using Fluent
- `serde_serializers/`: Custom Serde serializers/deserializers used across crates
- `number_formatter/`: Number and currency formatting utilities
- `job_runner/`: Background job execution framework
- `search_index/`: Search indexing and query capabilities
- `streamer/`: Real-time data streaming utilities
- `gem_tracing/`: Logging and tracing infrastructure
- `gem_retry/`: The one retry setting and growing delay between attempts
- `settings/`: Configuration management
- `links/`: The links the app opens: deep links, WalletConnect links and the `UrlAction` that routes them
- `sign_in/`: Domain and host parsing for Sign-In with Ethereum and Sign-In with Solana messages and the WalletConnect origin checks
- `chain_providers/`: Builds each chain's provider and runs node checks

## Key Dependency Relationships

```
gemstone/          ← generates UniFFI bindings and builds the Android AAR and iOS static libraries
  ├── swapper/     ← DEX/CEX swap integrations (uses gem_* chain crates)
  ├── signer/      ← transaction signing (uses gem_crypto, gem_hash)
  └── primitives/  ← central types shared by almost everything

gem_* chain crates (gem_evm, gem_solana, ...)
  ├── gem_client/        ← HTTP/RPC abstraction
  ├── gem_jsonrpc/       ← JSON-RPC protocol layer
  ├── chain_primitives/  ← blockchain primitive types
  └── primitives/        ← shared models

apps/ (api, daemon, dynode)
  ├── services/    ← backend orchestration and infra construction
  ├── storage/     ← Diesel ORM + PostgreSQL
  ├── prices/      ← price providers and alert rules
  ├── gem_reqwest/ ← ReqwestClient for backend HTTP
  └── primitives/  ← shared models
```

`primitives/` is the root dependency — nearly every crate imports it. Changes there ripple everywhere. `gem_client/` has two implementations: `ReqwestClient` in `gem_reqwest` (backend) and `AlienProvider` (mobile via gemstone).

## Technology Stack

- **Framework**: Rust workspace; `api`, `daemon` and `dynode` serve HTTP with axum through the `http_server` crate
- **Database**: PostgreSQL (primary), Redis (caching)
- **Message Queue**: RabbitMQ with Lapin
- **RPC**: Custom `gem_jsonrpc` client library for blockchain interactions
- **Mobile**: UniFFI for iOS/Android bindings
- **Serialization**: Serde with custom serializers
- **Async**: Tokio runtime
- **Testing**: Built-in Rust testing with integration tests
