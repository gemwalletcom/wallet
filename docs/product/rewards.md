# Rewards

Earn points by inviting friends, and spend them on assets.

```mermaid
sequenceDiagram
    participant U as User
    participant F as Friend
    U->>U: Create Username, it is the referral code
    Note over U: Rewards activate once the wallet has real use
    U->>F: Share the referral link
    F->>F: Redeem code
    Note over F: Bonus Pending, a waiting period
    F->>F: Confirm when the bonus is ready
    Note over U,F: Both get points
```

1. The user opens Rewards from Settings and sees their points, their referrals and the ways to spend.
2. "Create Username" sets a nickname for the current wallet; it is the referral code.
3. "Invite Friends" says how many points each friend brings, and the user shares the code as a link.
4. A friend taps "Redeem code"; after the waiting period "Your bonus is ready!" and both get points.
5. "Ways to Spend" lists assets the user can get for points; redeeming asks for confirmation and shows the result on the same screen.

```mermaid
flowchart LR
    A[Ways to Spend] --> B[Get X] --> C{Enough points?}
    C -- no --> D[Insufficient points]
    C -- yes --> E[Confirm] --> F[Received, points deducted]
```

## Expected results

| When | Expected | Why |
|---|---|---|
| The user types a username | it takes letters and digits, 4 to 16 characters | |
| The wallet already has a username | it cannot set another | a username is permanent |
| A typed code has spaces around it | the spaces are ignored | |
| The device or its wallets are no longer new enough to be referred | "Redeem code" is not offered | the server refuses a code after that window |
| A code is refused | why, in the user's own language: it does not exist, it is not enabled yet, it reached its limit, it is the user's own, the device already used one, or there were too many attempts | a refusal that protects against abuse only says the referral could not be verified |
| A code is opened from a referral link | it still reaches the server | the server accepts it from partner codes that have no window |
| A friend redeems a partner code | there is no Bonus Pending and nothing to confirm, and the partner earns no points | a partner code only records who brought the friend |
| The account is disabled | why, in the user's own language, never the internal reason the server stored | |
| The user redeems with too few points, or an option that has run out | it says so instead of a generic error | |
| An option has no stock left, or none set | "Ways to Spend" does not list it and it cannot be redeemed | the server decides once; the app shows the options it returns |
| No wallet is Multi-Coin and a referral link opens Rewards | it says a Multi-Coin wallet is needed | Settings hides Rewards for the same wallets |
| A referral link opens Rewards with several Multi-Coin wallets | it asks for confirmation once the wallet has loaded; with one wallet the code is redeemed directly | |

## Toasts

Toasts follow the shared [Toasts](../PRODUCT.md#toasts) section.

| When | Toast | Shows on |
|---|---|---|
| A referral code is activated | ✅ Done | Rewards |
| Points are redeemed | ✅ Done | Rewards |

## Platform differences

None recorded.

## Rules

- Regional restrictions follow the shared [Feature availability](../PRODUCT.md#feature-availability) table.
- Rewards belong to one Multi-Coin wallet: the one the user chose on the screen, otherwise the current wallet, otherwise the first Multi-Coin wallet.
