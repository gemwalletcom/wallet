# Buy and Sell

Buy crypto from a partner provider, or sell to one, from inside the wallet: the app compares the providers' quotes and the provider's own page completes the payment.

```mermaid
flowchart LR
    A[Buy or Sell] --> B[Pick asset] --> C[Amount] --> X{Between $5 and $10,000?}
    X -- no --> Y[Amount error only, no provider asked]
    X -- yes --> D[Quotes from every provider at once] --> E{Any quote?}
    E -- no --> F[No quotes available]
    E -- yes --> G[Provider and Rate] --> H[Continue] --> I[Asset switched on in the wallet] --> J[Provider page] --> K[Activity]
```

1. The user taps Buy on the wallet screen, an asset or the welcome banner and picks an asset; the screen opens as "Buy X", with a Buy | Sell switch when the asset can be sold.
2. The amount is in US dollars, with `$100` and `$250` presets.
3. Shortly after typing stops, every provider (MoonPay, Mercuryo, Transak, Banxa, Paybis, Cash App, Fonbnk, Topper) is asked at once; the Provider row shows the best one with its Rate and about how much crypto that is.
4. Continue opens the provider's page in the browser, outside the app.
5. The activity icon lists every buy and sell with its provider, amounts and status; a row opens the provider's order page.

## Expected results

```mermaid
flowchart TD
    A[Quotes shown] -- every 5 minutes while the screen stays open --> B[Quotes refresh]
    B --> C{Provider list open?}
    C -- yes --> D[The list keeps the providers it opened with until it is closed]
    A -- the user comes back after a refresh was due --> E{Last request failed?}
    E -- no --> F[Quotes fetched again at once]
    E -- yes --> G[Not fetched again at once]
```

| When | Expected | Why |
|---|---|---|
| The screen opens | the amount starts at `$50` for Buy and `$100` for Sell | |
| The user types an amount | whole dollars between `$5` and `$10,000` | |
| The amount is below `$5` or above `$10,000` | no "no quotes" message beside the amount error | no provider is asked for that amount, so a quotes message would blame the providers for the amount |
| The user types the amount with their keyboard's own digits (Arabic, Persian, Devanagari, …) | it reads as the same amount, so `٥٠` asks for `$50` quotes | the field accepts those digits, so rejecting them leaves the user with only the preset amounts |
| Gem disables a provider for a country | the provider receives no new quote requests there | Gem controls availability independently of provider-reported coverage |
| No provider serves the country | a localized region-unavailable message | |
| Provider countries sync | Gem's block is preserved | |
| The asset row | the asset and its balance with the symbol on the left, and the `$100` and `$250` presets on the right | the balance is what the user checks before buying or selling, so the row holds nothing else |
| More than one provider quoted | the user can pick another; the choice survives refreshes, and a new amount shows the best quote again | a provider picked at one amount can quote far worse at another |
| Quotes refresh while the provider list is open | the list keeps the providers it opened with until it is closed | a refresh never blanks a list the user is reading |
| The user comes back to the screen after a refresh was due | quotes are fetched again at once, unless the last request failed | a quote kept while the app was away could expire before Continue |
| A shown quote is up to `15 minutes` old, even after a network change | it stays usable on the device that asked for it | Buy never fails just because the refresh came late |
| The user taps Continue | the asset is already switched on in the wallet | the coins are visible on return |
| The provider's page opens | it is in the browser, not an in-app tab | the provider signs the user in and collects their details on its own website; inside the app, store review counts that form as the app's own |
| A provider completes a purchase in another fiat currency | Activity shows the provider-reported fiat amount and currency | the wallet's display currency does not change the purchase |
| The user is in a country Fonbnk serves | Fonbnk quotes the dollar amount at its own exchange rate, and the user pays or is paid in local currency by mobile money or bank transfer | the amount stays in US dollars for every provider, so quotes compare like for like |

## Platform differences

None recorded.

Regional feature restrictions follow the shared [Feature availability](../PRODUCT.md#feature-availability) table. Provider country restrictions still apply when requesting quotes.
