# The Rust side of the JNI bindings finds generated classes and methods by name,
# and each method by a signature that names its parameter classes.
-keepclasseswithmembernames class uniffi.** { native <methods>; }
-keep class uniffi.UniffiKt { *; }
-keep class uniffi.InternalException { *; }
-keep class uniffi.gemstone.uniffi.UniffiKt { *; }
-keep class uniffi.gemstone.uniffi.CompleteRustFuture* { *; }
-keepnames class uniffi.gemstone.**
-keepnames class kotlin.coroutines.Continuation

# R8 would drop this unread field, whose writes keep a Core object alive while Rust uses it.
-keepclassmembers class uniffi.** { volatile boolean reachabilityFenceWorkaround; }
