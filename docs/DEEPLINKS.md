# Deep links

A deep link opens a screen inside the app. Core parses the same paths under two schemes: `gem://` is handled only by the app, while `https://gemwallet.com/` reaches an installed app only when that path is included in the platform's verified-link configuration. Neither app registers the `wc` scheme, and Android does not register the `gem` scheme either, so another app cannot intercept a Gem link there; links that open Gem from outside the app, including WalletConnect pairing (`https://gemwallet.com/wc?uri=`) and the WalletConnect redirect on Android, use `https://gemwallet.com/`; on iOS the redirect is `gem://wc`, which only Gem handles. A `wc:` URI still pairs when it is scanned or pasted inside the app. `gem://wc` and `https://gemwallet.com/wc` with nothing after them are the link a dapp opens to bring the user back to answer its request; they open Gem with no error.

## Supported links

An asset is written as `{chain}` for a coin and `{chain}/{token_id}` for a token. A screen for that asset is an action appended to its path.

| Screen | Path | Parameters | Verified HTTPS app-link coverage |
|---|---|---|---|
| Asset | `/tokens/{asset}` | — | iOS and Android |
| Receive | `/tokens/{asset}/receive` | — | iOS and Android |
| Buy | `/tokens/{asset}/buy?amount={fiat}` | Amount is optional | iOS and Android |
| Sell | `/tokens/{asset}/sell?amount={fiat}` | Amount is optional | iOS and Android |
| Swap | `/tokens/{asset}/swap` | Opens swap with the asset to pay from | iOS and Android |
| Perpetuals | `/perpetuals` | — | iOS and Android |
| Rewards | `/rewards?code={code}`, `/join/{code}` | Referral code is optional | iOS and Android |
| Address | `/address/{chain}/{address}` | The full address, exactly as the chain writes it | iOS and Android |

Examples:

```
gem://tokens/bitcoin/receive
gem://tokens/bitcoin/buy?amount=100
gem://tokens/ethereum/0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48/sell?amount=49
gem://tokens/solana/swap
gem://address/smartchain/0xBAd1d35bCe0e8F28F5a3403e7a0bA96c5b0a0b4C
https://gemwallet.com/tokens/solana/buy?amount=25
```

A link, push or scanned code opens only what the app's own screens offer, so a screen the user cannot reach by tapping is not reachable from a link either. Receive, Buy, Sell and Swap follow the asset screen's buttons, so they open nothing in a watch-only wallet or for an asset that cannot be bought, sold or swapped; Perpetuals and a perpetual market follow the wallet screen; a payment link or code in a watch-only wallet says it is not supported.

`amount` is a fiat amount in whole USD, not a crypto amount. Values that are not a positive whole number, including fractional ones like `49.5`, are ignored and the screen opens with its default amount. A locale segment in front of the path is accepted and skipped, so `https://gemwallet.com/zh-cn/tokens/bitcoin/buy` resolves like `https://gemwallet.com/tokens/bitcoin/buy`. Every action requires an asset. An address link needs both the chain and the address. A link with an unknown path, an unknown chain, an unknown action, or a missing asset is not a deep link and opens in the browser.

Sell availability controls whether Sell can be selected in the screen.

A Receive, Buy, Sell or Swap link or push for a network the current wallet has no account on opens nothing and says the wallet has no account for that network. An asset link for such a network opens the asset's chart, as a price alert push does.

A link opens once, when it arrives. Rotating the phone, switching theme, or reopening the app from Recents does not open the link that launched it again.

## Links in the support chat

Support chat messages are parsed in Core, and a link whose URL is a deep link is rendered as an in-app row and opens inside the app instead of the browser. This is the path chat agents use: emit a normal markdown link with a `gem://` or `https://gemwallet.com/` URL and the app routes it.

```markdown
[Buy Bitcoin](gem://tokens/bitcoin/buy?amount=100)
```

A destination wrapped in angle brackets is the same link. Chat backends auto-link http(s) URLs into that form, and both of these resolve to the deep link rather than falling through to the browser:

```markdown
[Bitcoin](<https://gemwallet.com/tokens/bitcoin>)
Bitcoin: <https://gemwallet.com/tokens/bitcoin>
```

## Implementation

- [Deep link parsing and building](../core/crates/links/src/deeplink.rs)
- [URL action routing](../core/crates/links/src/url_action.rs) — WalletConnect and deep links are routed before payments
- [UniFFI bridge](../core/gemstone/src/deeplink.rs)
- [Target preparation](../core/gemstone/src/services/navigation/mod.rs) — one `GemNavigationTarget` for a deep link or a push, with the asset opened and the perpetual decided, and one `GemCodeOutcome` for a scanned code or link (open, pair, prepare a payment, or the reason it cannot open)
- [Support message links](../core/crates/support/src/text.rs)
- iOS: [`NavigationRouter`](../ios/Gem/Navigation/NavigationRouter.swift), schemes and associated domains in `ios/Gem/Resources/Info.plist` and `ios/Gem/Resources/Gem.entitlements`
- Android: [`routes`](../android/app/src/main/kotlin/com/gemwallet/android/NavigationTargetRoutes.kt), intent filters in `android/app/src/main/AndroidManifest.xml`

## Web requirements

`https://gemwallet.com/` links only reach the app when the app declares them and the website publishes the matching association. They should also have a browser fallback for people without the app.

- `https://gemwallet.com/.well-known/apple-app-site-association` lists the WalletConnect, token, address, join, perpetual and rewards paths, each with its locale-prefixed form where the app declares one
- `https://gemwallet.com/.well-known/assetlinks.json` must list the Android package and signing certificate
- Android declares the same set in its intent filters, so a path added to one must be added to the other
- Gem's WalletConnect listing (WalletGuide) gives `https://gemwallet.com/` as its mobile link. AppKit on a phone opens the listing's link the same way on iOS and Android, and Android opens Gem only through verified `https://gemwallet.com/` links
- As checked on 2026-09-02, token action URLs such as `/tokens/bitcoin/buy` return `404` in a browser. Publishing a non-app fallback remains required
