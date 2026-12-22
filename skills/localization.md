# Localization

Use this skill for shared localization flow and generated output locations.

- Shared localization updates flow through the monorepo root:
  ```bash
  just localize
  ```
- Mobile app localization source of truth lives in `localization/app/*.ftl`
- Use Fluent message IDs with underscores, for example `common_cancel`
- Fluent comments are supported (`#`, `##`, `###`) and ignored by generation; put source context comments in English `en.ftl`
- Add new keys in the matching prefix section (`common_*` under `# Common`, `wallet_*` under `# Wallet`, etc.)
- Add each new app key to every language file, translated for the context where the string is used
- Write a string so it reads correctly with any number in any language: put a count after a label (`Points: %@`) or pass it as an amount with its unit (`Earn %@ for each friend who joins.` with `100 💎`), never inside a sentence that needs a singular or plural form (`%@ points`)
- iOS InfoPlist localization source lives in `localization/InfoPlist/*.ftl`
- iOS localization output lives under `ios/Packages/Localization/`: one `.xcstrings` String Catalog per table (app, InfoPlist) plus the typed accessor `Localized.swift`, all written by the generator
- Android localization output lives under `android/ui/src/main/res/`
- Treat generated localization outputs as generated artifacts, not hand-edited source
- Never resolve merge conflicts in generated localization outputs by hand: resolve the source conflicts first, then run `just localize` and use the regenerated files
- Core/backend localization is separate; see [core/skills/localization.md](../core/skills/localization.md)
