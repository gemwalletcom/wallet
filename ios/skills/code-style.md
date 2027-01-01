# Code Style

Use for any Swift or SwiftUI change, together with the shared [Engineering Principles](../../skills/engineering-principles.md).

## Language and Framework

- SwiftUI with MVVM. View models are `@Observable` and `@MainActor` with injected dependencies and computed state, never `ObservableObject`
- async/await over Combine for new work
- Services are protocol-based. Depend on the protocol; construct in `ServicesFactory` / `ViewModelFactory`, never in a singleton ([Architecture § 8](../../docs/ARCHITECTURE.md#8-services-are-injected-never-constructed-at-a-call-site))

References: `ios/Gem/App.swift` (app composition), `ios/Gem/ViewModels/MainTabViewModel.swift` (view model shape).

## Organization

- One type per file
- Protocol conformances in extensions
- Group action methods in a view-model extension; existing section markers do not require adding new comments
- Shared functionality lives in `Packages/`; a feature imports another feature only to embed a view that feature owns

## Imports and Package Dependencies

- A target's `dependencies` in `Package.swift` equal the set of modules its files import: add the dependency (and the `.package` entry) with the first `import X`, drop it with the last one. SwiftPM exposes transitive modules, so a green build does not prove the manifest is honest
- Remove dead imports before declaring dependencies, or a dead `import` becomes a dead dependency
- An import removal is proven only by a build. Text search cannot judge it: `GemstonePrimitives`, `Style`, `Components` and every TestKit are used through extensions and `.mock` members without naming a type
- `Primitives` never imports `Gemstone`; other modules import it directly and scoped (`import protocol Gemstone.X`), there is no wrapper layer. Rationale in [Architecture § 5](../../docs/ARCHITECTURE.md#5-the-app-maps-it-does-not-decide)
- App targets link only the package products their own sources import; transitive products link on their own

## Store

- Store reads use GRDB's query interface: record filters, associations (`belongsTo`, `hasOne`, `hasMany`, `through:`), `including`/`joining`, and a `Codable, FetchableRecord` info type for joined rows. Never a raw SQL string

## Style

- `Spacing` constants from the `Style` package, never hardcoded spacing (`ios/Packages/Style/Sources/Spacing.swift`)
