import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

// The release key lives outside the repository: %USERPROFILE%\.ll-studio\signing\signing.properties
// (storeFile, storePassword, keyAlias, keyPassword), or the file LL_STUDIO_SIGNING names.
val signing = Properties().apply {
    val file = System.getenv("LL_STUDIO_SIGNING")?.let { File(it) }
        ?: File(System.getProperty("user.home"), ".ll-studio/signing/signing.properties")
    if (file.exists()) file.inputStream().use { load(it) }
}

android {
    namespace = "com.lumevo.labelstudio"
    compileSdk = 36

    defaultConfig {
        // What Android and Google Play know the app as. The Kotlin package (namespace) stays as it
        // is: the Rust engine's JNI functions are named after it.
        applicationId = "com.p2label.llstudio"
        minSdk = 26
        targetSdk = 36
        versionCode = 18
        versionName = "0.12.0"
        // Where suggestions and problem reports are sent.
        buildConfigField("String", "SUPPORT_EMAIL", "\"support@p2label.com\"")
        // Builds from p2label.com and GitHub update themselves; a Play build leaves that to the store.
        buildConfigField("boolean", "SELF_UPDATE", "true")
        // Installed from Google Play: plans are not bought in the app; it points to the account website.
        buildConfigField("boolean", "PLAY_STORE", "false")
        ndk { abiFilters += listOf("arm64-v8a", "armeabi-v7a", "x86_64") }
    }

    signingConfigs {
        if (signing.getProperty("storeFile") != null) {
            create("release") {
                storeFile = file(signing.getProperty("storeFile"))
                storePassword = signing.getProperty("storePassword")
                keyAlias = signing.getProperty("keyAlias")
                keyPassword = signing.getProperty("keyPassword")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            // Native symbols go into the bundle, so Google Play can read crashes in the Rust core.
            ndk { debugSymbolLevel = "SYMBOL_TABLE" }
            // The LL Studio release key; without it on this machine, the debug key (for testing only).
            signingConfig = signingConfigs.findByName("release") ?: signingConfigs.getByName("debug").also {
                logger.warn("LL Studio release key not found: release APKs are signed with the debug key")
            }
        }
    }
    // Editions: "community" (this repository) and "official" (adds the sources in
    // private/android/official, a separate repository, when it is checked out).
    flavorDimensions += "edition"
    productFlavors {
        create("community") {
            dimension = "edition"
            applicationIdSuffix = ".community"
        }
        create("official") {
            dimension = "edition"
        }
        // The official app for Google Play: the same app and the same package name as "official",
        // without the self-updater or the permission to install packages (src/play/AndroidManifest.xml).
        create("play") {
            dimension = "edition"
            buildConfigField("boolean", "SELF_UPDATE", "false")
            buildConfigField("boolean", "PLAY_STORE", "true")
        }
    }
    val official = rootProject.file("../../private/android/official")
    sourceSets {
        getByName("official") {
            java.srcDir(File(official, "java"))
        }
        getByName("play") {
            java.srcDir(File(official, "java"))
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures {
        compose = true
        buildConfig = true
    }
    // One small APK per CPU type (phones need only arm64), plus a universal one.
    splits {
        abi {
            // Per-processor APKs for the website and GitHub. An app bundle (Google Play) splits by
            // processor itself, and the plugin refuses to bundle with these on.
            isEnable = gradle.startParameter.taskNames.none { it.contains("bundle", ignoreCase = true) }
            reset()
            include("arm64-v8a", "armeabi-v7a", "x86_64")
            isUniversalApk = true
        }
    }
    packaging { jniLibs { useLegacyPackaging = false } }
}

kotlin {
    compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) }
}

dependencies {
    val bom = platform("androidx.compose:compose-bom:2025.06.00")
    implementation(bom)
    implementation("androidx.core:core-ktx:1.16.0")
    implementation("androidx.activity:activity-compose:1.10.1")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.material3:material3")
    // Barcode scanning (Google's scanner screen: no camera permission) and reading text from photos.
    implementation("com.google.android.gms:play-services-code-scanner:16.1.0")
    implementation("com.google.android.gms:play-services-mlkit-text-recognition:19.0.1")
    // "Continue with Google" with the phone's own account picker (Credential Manager).
    implementation("androidx.credentials:credentials:1.5.0")
    implementation("androidx.credentials:credentials-play-services-auth:1.5.0")
    implementation("com.google.android.libraries.identity.googleid:googleid:1.1.1")
    debugImplementation("androidx.compose.ui:ui-tooling")
}
