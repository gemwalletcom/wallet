buildscript {
    val patchedVersions = listOf(
        "org.bouncycastle:bcpkix-jdk18on:1.87",
        "com.google.guava:guava:33.8.0-jre",
        "org.bitbucket.b_c:jose4j:0.9.7",
        "org.jdom:jdom2:2.0.6.1",
        "org.apache.commons:commons-lang3:3.22.0",
        "org.apache.httpcomponents:httpclient:4.5.14",
        "androidx.navigationevent:navigationevent:1.2.0",
    )
    extra["patchedVersions"] = patchedVersions
    repositories {
        gradlePluginPortal()
        google()
        mavenCentral()
    }
    dependencies {
        classpath(libs.agp)
        classpath(libs.hilt.android.gradle.plugin)
        classpath(libs.kotlin.serialization)
        constraints {
            patchedVersions.forEach { classpath(it) }
        }
    }
    configurations.classpath {
        resolutionStrategy.activateDependencyLocking()
    }
    dependencyLocking {
        lockMode = LockMode.STRICT
    }
}

plugins {
    alias(libs.plugins.ksp) apply false
    alias(libs.plugins.android.library) apply false
    alias(libs.plugins.google.services) apply false
    alias(libs.plugins.compose.compiler) apply false
}

val gemstoneHostLibrary = File(rootDir, "../core/target/debug/${System.mapLibraryName("gemstone")}")
extra["gemstoneHostLibrary"] = gemstoneHostLibrary

val patchedVersions = extra["patchedVersions"] as List<*>

allprojects {
    repositories {
        google()
        mavenCentral()
    }
    val constraintHandler = dependencies.constraints
    configurations.configureEach {
        if (isCanBeDeclared) patchedVersions.forEach { dependencyConstraints.add(constraintHandler.create(it!!)) }
    }
}

subprojects {
    tasks.withType<Test>().configureEach {
        dependsOn(":gemstone:buildGemstoneHost")
        inputs.file(gemstoneHostLibrary)
            .withPropertyName("gemstoneHostLibrary")
            .withPathSensitivity(PathSensitivity.NONE)
        systemProperty("java.library.path", gemstoneHostLibrary.parentFile.absolutePath)
        systemProperty("android.junit.runner", "com.gemwallet.android.testing.GemstoneRobolectricTestRunner")
        jvmArgs("-XX:TieredStopAtLevel=1", "-XX:+UseSerialGC")
        when (providers.gradleProperty("integrationTests").orNull) {
            "skip" -> filter {
                excludeTestsMatching("*.integration.*")
                isFailOnNoMatchingTests = false
            }
            "only" -> filter {
                includeTestsMatching("*.integration.*")
                isFailOnNoMatchingTests = false
            }
        }
    }
    tasks.withType<org.jetbrains.kotlin.gradle.tasks.KotlinJvmCompile>().configureEach {
        compilerOptions.allWarningsAsErrors.set(true)
    }
    if (path != ":app" && file("src/androidTest").exists()) {
        throw GradleException("$path has src/androidTest. Put tests that need Android in an integration package under src/test; they run on Robolectric.")
    }
    plugins.withId("com.android.library") {
        extensions.configure<com.android.build.api.dsl.LibraryExtension> {
            compileSdk {
                version = release(37) { minorApiLevel = 1 }
            }
            defaultConfig {
                minSdk = 28
                testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
            }
            compileOptions {
                sourceCompatibility = JavaVersion.VERSION_17
                targetCompatibility = JavaVersion.VERSION_17
            }
            packaging {
                resources {
                    excludes += "META-INF/*"
                    excludes += "META-INF/DEPENDENCIES"
                    excludes += "/META-INF/LICENSE-notice.md"
                    excludes += "/META-INF/LICENSE.md"
                    excludes += "META-INF/versions/9/OSGI-INF/MANIFEST.MF"
                }
            }
        }
        tasks.withType<org.jetbrains.kotlin.gradle.tasks.KotlinJvmCompile>().configureEach {
            compilerOptions {
                jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17)
                freeCompilerArgs.add("-opt-in=kotlin.RequiresOptIn")
            }
        }
    }
    plugins.withId("org.jetbrains.kotlin.plugin.compose") {
        extensions.configure<org.jetbrains.kotlin.compose.compiler.gradle.ComposeCompilerGradlePluginExtension> {
            stabilityConfigurationFiles.add(rootProject.layout.projectDirectory.file("compose_stability.conf"))
        }
    }
    listOf("com.android.library", "com.android.application").forEach { pluginId ->
        plugins.withId(pluginId) {
            dependencies.add("testImplementation", libs.robolectric)
            dependencies.add("testImplementation", libs.androidx.junit)
            extensions.getByType(com.android.build.api.dsl.CommonExtension::class.java).sourceSets.getByName("test").apply {
                resources.directories.add(rootProject.file("gradle/robolectric").path)
                if (file("src/test").exists()) kotlin.directories.add(rootProject.file("gradle/robolectric-runner").path)
            }
        }
    }
}

tasks.wrapper {
    gradleVersion = libs.versions.gradle.get()
}

tasks.register("clean", Delete::class) {
    delete(layout.buildDirectory)
}
