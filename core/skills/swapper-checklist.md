# Swapper Provider Integration Checklist

Use when adding or changing a swap provider in `crates/swapper/src/<provider>/`. Audit the provider code and related files against each item. Approval spender and router authority is owned by [Security](../../skills/security.md): an independent provider-and-chain policy, with exact amount never a substitute.

### 1. get_quote Performance
- [ ] Quote returns in under 1 second in normal conditions
- [ ] Same-chain swaps prefer onchain math and node RPC over centralized quote APIs when practical
- [ ] Cross-chain swaps may use centralized/provider APIs when that is the protocol integration surface
- [ ] Avoid unnecessary chained API/RPC calls before quoting; batch or cache calls where practical
- [ ] Cross-chain quotes set `Quote.eta_in_seconds` from the provider's estimate converted to seconds; `None` only when the provider returns no estimate

### 2. get_quote_data Correctness
- [ ] Input amount: a provider whose quote data is a plain deposit (`SwapQuoteData::new_transfer`) is `SwapAmountMode::Flexible`: the chain sends it exactly as a Send, through `swap_deposit_as_transfer`, and no chain crate handles it as a swap. For `SwapAmountMode::Fixed` providers `GemSwapper` applies `QuoteRequest::value_after_fee_reserve` before `get_quote()`, which uses `request.value` for both the provider request and `Quote.from_value`; `get_quote_data()` reads `quote.from_value`, never `quote.request.value`. The two differ when `use_max_amount` is true, and `reserved_transaction_fees` (`fees/reserve.rs`) needs an entry for every supported source chain, otherwise a Max native swap leaves nothing for gas
- [ ] New chain or asset support is traced end to end before it is declared supported ([Task Workflow § 2](../../skills/task-workflow.md#2-ground-the-change-before-editing)), with a correct transaction built for each supported chain type; non-EVM transaction fields are never forced into an EVM request shape
- [ ] Approval is checked for the specific chain and token standard, including chains whose native asset is itself an ERC-20: match on `EVMChain::native_currency()`, not `is_native()` alone, and scale the amount where the token's decimals differ from the native ones (`EvmNativeCurrency::Mirrored`)
- [ ] Contracts declared: `contracts()` returns, for every network the provider serves, the contracts and programs its swaps call, approve or pay, and the shared check refuses anything else at Confirm: the target and every spender on EVM and Tron, every instruction's program on Solana, every message on TON and Cosmos. A transaction the provider hands over whole is accepted only with the wallet as its single signer. What the check cannot bind, a per-swap deposit address or a transaction built on the device, declares nothing and is listed as unbound in the product doc's [binding table](../../docs/product/swap.md#contract-binding)
- [ ] Gas limit with a pending approval: the swap transaction is never estimated before the approval lands, so the quote's `gas_limit` is the only source. EVM: `approval::get_swap_gas_limit_with_approval` with the provider's per-step estimate plus a buffer, falling back to `DEFAULT_EVM_SWAP_GAS_LIMIT`. Tron: a static energy estimate must be present (`DEFAULT_TRON_SWAP_ENERGY_LIMIT` or the provider's value) because the shared `gem_tron` preload cannot simulate against zero allowance; `approval: Some` with `gas_limit: None` fails every first swap

### 3. Auto Slippage
- [ ] Slippage comes from the request or the provider API, never a hardcoded value, and a minimum amount computed on the device takes it off with `subtract_bps` (`fees/slippage.rs`)
- [ ] Requested slippage BPS is forwarded exactly when the provider accepts it; price impact fields are not reused as requested slippage

### 4. Referral Fee
- [ ] Fee BPS constant defined in `crates/swapper/src/fees/mod.rs` and passed to the provider API in quote requests
- [ ] Referral fee token side selection is explicit and tested (prefer native/wrapped native, then stablecoins, over arbitrary route tokens)

### 5. Vault Addresses & Transaction Indexing
- [ ] `get_vault_addresses()` returns every deposit address (user sends to vault) and send address (vault sends to user) the provider uses
- [ ] Each address is confirmed against live on-chain activity (explorer or node API) and the provider's authoritative source (backend repository, chain spec, or live chains endpoint), not the docs portal alone. A documented "vault" can be a deployed-but-unused contract, and PR test vectors may be testnet addresses
- [ ] Deposit addresses enable `is_cross_chain_swap()` detection in `cross_chain.rs`; send addresses enable `is_from_vault_address()` detection for incoming swap completions
- [ ] If the provider requires memo/payload validation (like THORChain), `is_valid_swap_transaction()` handles it

### 6. Swap Result Tracking
- [ ] `get_swap_result()` maps provider status to `SwapResult` / `SwapStatus` and handles completed, pending, and failed/refunded states
- [ ] Completed results carry `TransactionSwapMetadata` (from/to asset, raw values, provider) built from the provider's status response; the backend rewrites an indexed deposit to `Swap` from this result, and `metadata: None` leaves the swap without its destination side

### 7. Error Mapping
- [ ] Provider-specific errors map to the existing typed `SwapperError` variants: a minimum-amount rejection becomes `SwapperError::InputAmountError { min_amount }` with the amount converted to base units; unsupported assets and routes use their own variants instead of a generic failure

### 8. Supported Assets
- [ ] `supported_assets()` returns the correct `SwapperChainAsset` list using constants from `primitives::asset_constants`, not inline `AssetId::from_token`
- [ ] Provider chain identifiers that cannot be derived from `Chain` config live in the provider's own mapping with a unit test (`relay/chain.rs`)

### 9. Tests
- [ ] Unit tests cover quote parsing, error mapping, and asset mapping, with fixtures in `<provider>/testdata/`
- [ ] Live integration tests cover provider quotes and results, gated as [Integration Tests](integration-tests.md) says, and use funded wallets that hold the balance or token account the route needs; placeholder keys make providers answer "no route" and mask real failures
- [ ] No test only asserts what its mock returns
