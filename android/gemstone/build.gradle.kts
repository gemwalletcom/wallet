plugins {
    id("com.android.library")
}

val gemstoneRoot = rootProject.projectDir.resolve("../core/gemstone")
val coreRoot = gemstoneRoot.parentFile
val gemstoneSrc = gemstoneRoot.resolve("android/gemstone/src")
val jniLibsDir = layout.buildDirectory.dir("jniLibs").get().asFile
val generatedKotlinDir = gemstoneSrc.resolve("main/java")
val isRelease = System.getenv("BUILD_MODE") == "release"
val cargoBuildFlag = if (isRelease) "--release" else ""
val gemstoneHostLibrary = rootProject.extra["gemstoneHostLibrary"] as File
val kotlinJni = providers.environmentVariable("GEMSTONE_KOTLIN_JNI").orNull == "true"
val bindingsSrc = projectDir.resolve(if (kotlinJni) "src/jni" else "src/jna")

apply(from = "$rootDir/gradle/channels.gradle.kts")

@Suppress("UNCHECKED_CAST")
val defaultCargoNdkAbis = when {
    System.getenv("UNIT_TESTS") == "true" -> "x86_64"
    isRelease -> ((extra["gemChannels"] as Map<String, Map<String, Any?>>).getValue(extra["gemChannel"] as String).getValue("abis") as List<String>).sorted().joinToString(",")
    else -> "arm64-v8a"
}
val cargoNdkTargets = (System.getenv("GEMSTONE_ANDROID_ABIS") ?: defaultCargoNdkAbis)
    .split(",")
    .map { it.trim() }
    .filter { it.isNotEmpty() }
    .joinToString(" ") { "-t $it" }

android {
    namespace = "com.gemwallet.gemstone"
    ndkVersion = libs.versions.androidNdk.get()

    defaultConfig {
        consumerProguardFiles(gemstoneRoot.resolve(if (kotlinJni) "android/gemstone/consumer-rules-jni.pro" else "android/gemstone/consumer-rules.pro"))
    }

    sourceSets {
        getByName("main") {
            kotlin {
                directories.add(generatedKotlinDir.absolutePath)
                directories.add(bindingsSrc.resolve("kotlin").absolutePath)
            }
            jniLibs {
                directories.add(jniLibsDir.absolutePath)
            }
            manifest.srcFile(gemstoneSrc.resolve("main/AndroidManifest.xml"))
        }
        if (!kotlinJni) {
            getByName("test") {
                kotlin {
                    directories.add(projectDir.resolve("src/testJna/kotlin").absolutePath)
                }
            }
        }
    }
}

tasks.withType<Exec>().configureEach {
    environment("CARGO_TARGET_DIR", coreRoot.resolve("target").absolutePath)
}

tasks.withType<org.jetbrains.kotlin.gradle.tasks.KotlinJvmCompile>().configureEach {
    compilerOptions.freeCompilerArgs.add("-Xwarning-level=UNUSED_EXPRESSION:disabled")
}

val buildGemstoneHost = tasks.register<Exec>("buildGemstoneHost") {
    description = "Build the host Gemstone library used by JVM tests"
    workingDir = coreRoot
    outputs.file(gemstoneHostLibrary)
    outputs.upToDateWhen { false }
    commandLine("/bin/sh", "-l", "-c", "cargo rustc --package gemstone --lib --crate-type cdylib")
}

val bindgenKotlin = tasks.register<Exec>("bindgenKotlin") {
    description = "Generate Kotlin bindings from gemstone via uniffi"
    workingDir = gemstoneRoot
    inputs.property("kotlinJni", kotlinJni)
    if (!kotlinJni) {
        dependsOn(buildGemstoneHost)
        inputs.file(gemstoneHostLibrary)
    }
    inputs.dir(coreRoot.resolve(if (kotlinJni) "bin/uniffi-kotlin-jni" else "bin/uniffi-bindgen"))
    inputs.dir(coreRoot.resolve("crates/gem_args"))
    inputs.files(
        coreRoot.resolve("Cargo.toml"),
        coreRoot.resolve("Cargo.lock"),
        coreRoot.resolve(".cargo/config.toml"),
        coreRoot.parentFile.resolve("rust-toolchain.toml"),
        gemstoneRoot.resolve("uniffi.toml"),
        gemstoneRoot.resolve("justfile"),
    )
    outputs.dir(generatedKotlinDir.resolve("uniffi"))
    commandLine("/bin/sh", "-l", "-c", if (kotlinJni) "just bindgen-kotlin-jni" else "just bindgen-kotlin")
}

val buildCargoNdk = tasks.register<Exec>("buildCargoNdk") {
    description = "Build gemstone native libraries using cargo-ndk"
    workingDir = gemstoneRoot
    val outputDir = jniLibsDir
    outputs.dir(outputDir)
    outputs.upToDateWhen { false }
    doFirst { outputDir.deleteRecursively() }
    environment("CARGO_PROFILE_RELEASE_STRIP", "debuginfo")
    commandLine("/bin/sh", "-l", "-c", "cargo ndk $cargoNdkTargets -o ${jniLibsDir.absolutePath} rustc --lib --crate-type cdylib $cargoBuildFlag ${if (kotlinJni) "--features kotlin-jni" else ""}")
}

tasks.configureEach {
    if (name.startsWith("lint") || name.startsWith("updateLintBaseline")) {
        enabled = false
    }
    if (name.matches(Regex("(compile|extract|source|javaDoc).*(Debug|Release).*"))) {
        dependsOn(bindgenKotlin)
    }
    if (name.matches(Regex("merge.*(Debug|Release).*JniLib.*"))) {
        dependsOn(buildCargoNdk)
    }
}

dependencies {
    if (!kotlinJni) {
        api(libs.jna) { artifact { type = "aar" } }
    }
    implementation(libs.kotlinx.coroutines.android)
}
