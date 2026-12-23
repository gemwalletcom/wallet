# Explore

A tab for discovering the market: overall market figures, trending assets and the day's top gainers, with search on top.

```mermaid
flowchart LR
    A[Explore tab] --> B[Market Cap, Fear and Greed, 24h Volume]
    A --> C[Trending] --> E[Asset]
    A --> D[Top Gainers] --> E
    A --> F[Search tokens and markets]
```

1. The tab bar shows Wallet, Explore, Activity and Settings; Explore opens on the search field, then the sections the server sends, in its order.
2. The market section shows Market Cap and 24h Volume, each with its 24-hour change, and the Fear and Greed index on a gauge.
3. Trending shows each asset as a card with its symbol and 24-hour change; Top Gainers shows each as an asset row with its name, price, 24-hour change and market cap.
4. Tapping a card or a row opens the asset; tapping a section's title opens the full list.
5. Tapping the search field opens the wallet search.
6. Pulling down refreshes the sections in place.

## Expected results

| When | Expected | Why |
|---|---|---|
| The tab opens | the sections load; until then the screen shows the loading state | |
| A refresh fails while sections are on screen | the sections stay as they were | a failed refresh never blanks what the user is reading |
| The first load fails | the error shows with Try Again | |
| The server sends a section, a list or a layout this app version does not know | that section is left out and the rest show | the server can add sections for newer apps without breaking older ones |
| An asset the server lists has no price or is not enabled | it is left out of its section; a section left with no assets is not shown | a row without a price cannot show its change |
| A change rises | Market Cap `▲ 1.24%` in green, a card `+18.42%` in green | |
| A change falls | 24h Volume `▼ 3.80%` in red, a card `-2.32%` in red | |
| A value is large | Market Cap `$3.12T`, Volume `$118.4B`, a row's market cap `$14.6B` | the shared [large values](../PRODUCT.md#numbers) rule |
| The user changes currency | the sections refresh in place with every value in the new currency | the server sends US dollars and the app converts with the rate it already holds, so an asset shows the same price here as on its own screen |
| The user switches wallet | the sections stay on screen and refresh in place | the sections are the same for every wallet; the refresh only saves the listed assets to the new wallet so they open there |
| The user taps Trending or Top Gainers | the full list for that tag opens, as from search | |
| The user opens an asset from Explore that the wallet does not hold | the asset screen opens with its price | the asset is saved with its price before the row is shown |

## Platform differences

None recorded.

## Rules

- The server decides which sections Explore shows and in what order, per device; the app only draws the kinds it knows. A new kind ships to the apps first and is sent only once the release that draws it has rolled out.
