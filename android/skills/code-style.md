# Code Style

Use for any Kotlin or Compose change, together with the shared [Engineering Principles](../../skills/engineering-principles.md).

## Core Rules

- Kotlin conventions and existing project patterns; Jetpack Compose for UI; Hilt for dependency injection; store queries and Core services for data ([Architecture § 5](../../docs/ARCHITECTURE.md#android))
- Remove the imports a change leaves unused. ktlint and the compiler let them through, so `just check-boundaries` rejects them
- In suspend or flow code, a `catch (e: Throwable)` must rethrow `CancellationException` before mapping to an error state; otherwise a cancelled collection surfaces as a failure (see `InAppUpdateServiceImpl.kt`)
- No blocking store, Room, network, or platform I/O on the main thread, including calls through Gemstone. A synchronous Room read reached from a view model constructor, a Hilt provider, or composition throws and kills the process. Cheap pure projections and cached preference reads can stay synchronous on the calling thread. `allowMainThreadQueries()` belongs to migration tests only
- Build rows for long or unbounded lists off the main thread (`flowOn(ioDispatcher)` before `stateIn`), including the strings each row displays. Check the entire upstream flow and Core callbacks for store access before removing a dispatcher
- A dp size is a named `val`: shared sizes in `ui/src/main/kotlin/com/gemwallet/android/ui/theme/paddings.kt`, a size one component owns as a private constant in its file. Never write a dp literal inside a modifier or call
- A press highlight matches the control's visible shape. `clickable` draws a rectangle unless the shape is clipped outside it: set the size, `clip` to the same shape the pixels use, then `clickable`. A rectangular list row stays rectangular
- Never commit secrets or API keys; keep sensitive local configuration in `local.properties`

## Gradle Dependencies

- A module declares the dependencies its sources or resources use, including XML theme parents. A dependency reachable through another direct dependency's `api` counts as declared (`:ui` exports the Compose stack and `:ui-models` this way); a public class that extends a type from another module exposes it with `api`
- `runtime-ktx`-style artifacts arrive transitively, test dependencies belong only to modules with test sources, and `hilt-android` plus `ksp(hilt-compiler)` belong only to modules with Hilt annotations; a presents module that calls `hiltViewModel()` needs `hilt-lifecycle-viewmodel-compose` alone
- No View-system theme library: the app's XML theme extends the platform `android:Theme.Material` themes, and vector drawables tint with `@color/icon_tint` rather than a theme attribute
- Runtime plugins are the exception: `camera-camera2` and `coil-network-okhttp` register through service loading and are never imported
- Hilt aggregates every module with a `@Module`, `@HiltViewModel` or entry point that `:app` reaches through any chain of `implementation` dependencies, so `:app` declares a `:features:*:viewmodels` module only when an app source imports it. After changing these dependencies, compare the generated `App_HiltComponents.java` before and after: it lists every aggregated module

## Patterns

- **Entry points**: `@AndroidEntryPoint` activities obtain view models with `by viewModels()` and set content once ([`MainActivity.kt`](../app/src/main/kotlin/com/gemwallet/android/MainActivity.kt))
- **Dependency injection**: shared services and persistence come from Hilt modules installed in `SingletonComponent` ([`DatabaseModule.kt`](../data/services/store/src/main/kotlin/com/gemwallet/android/data/services/store/database/di/DatabaseModule.kt))
- **State collection**: `collectAsStateWithLifecycle()` in composables. Scenes stay stateless and take prepared state plus callbacks instead of fetching dependencies ([`PerpetualScene.kt`](../features/perpetuals/presents/src/main/kotlin/com/gemwallet/android/features/perpetuals/presents/perpetual/PerpetualScene.kt))
- **Images**: a composable that draws an icon or avatar takes a `ListItemImage`, never `Any`. Each domain type maps to it once beside its other style mappings, and one renderer turns it into pixels and is the only code that hands data to the image loader

### Compose stability

- Composables take Core records and generated primitives as they are; never wrap a record in a UI model or copy it into an `@Immutable` class for stability. `compose_stability.conf` at the Android root declares the generated packages and the lists of stable elements stable; a new generated package that composables take joins it, and so does a generic container, whose stability then follows its element
- An app model that a composable takes from a module without the Compose compiler carries `@Immutable` when every property is a `val` of an immutable type. View models, action interfaces and other types compared by identity stay unannotated: strong skipping already compares them by instance
- Callbacks that list rows take are created in the composable scope, never inside a `LazyColumn` builder or a `LazyListScope` helper: a lambda made there is new on every list update and recomposes every visible row

### Dispatchers in view models

- A view model never names `Dispatchers.IO` or `Dispatchers.Default`. It takes `@param:IoDispatcher private val ioDispatcher: CoroutineDispatcher` and hands it to every `flowOn`, `launch`, and `withContext` ([`ConfirmTransferViewModel.kt`](../features/transfer/viewmodels/src/main/kotlin/com/gemwallet/android/features/transfer/viewmodels/confirm/ConfirmTransferViewModel.kt)). No test scheduler owns a hardcoded dispatcher, so its work races the assertion and can crash a later test
- An open base class takes it as `protected val` and its subclasses thread it through
- The qualifier lives in `:gemcore` and its Hilt provider in `:data:services:gemstone`; do not depend on the service module only to name the qualifier
- Coordinators and services keep naming the dispatcher at their own boundary ([Dispatch Core work that can block](../../docs/ARCHITECTURE.md#dispatch-core-work-that-can-block))

### Screen recreation

Rotation, theme, language and window size changes recreate the activity, so nothing a screen still needs may live only in composition:

- Typed input is a `TextFieldState` on the view model
- A result that arrives after waiting on Core or the network is read-only view-model state the current screen consumes and clears through a named view-model function, never a callback into the screen that asked for it
- A toast goes through `ToastEmitter` and `ToastEffect`, and a confirmation that navigates through `rememberAuthorizedAction`
- An open sheet or dialog is `rememberSaveable` holding a `Boolean`, an enum or an id, unless what it shows lives only in composition, where it stays `remember` and closes
