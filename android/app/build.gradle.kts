import java.io.File

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
    id("com.android.legacy-kapt")
}

// Release-подпись — из env (keystore вне репозитория):
// FINANCE_ANDROID_KEYSTORE/STORE_PASSWORD/KEY_ALIAS/KEY_PASSWORD.
// Без env — debug-ключ (локальная сборка).

android {
    namespace = "com.finance.capture"

    compileSdk {
        version = release(37) {
            minorApiLevel = 1
        }
    }

    defaultConfig {
        applicationId = "com.finance.capture"
        minSdk = 26
        targetSdk = 37
        versionCode = 13
        versionName = "0.8.5"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"

        // FR-AND-07: in-app обновление APK. Источник манифеста и Ed25519-pubkey
        // переопределяются env FINANCE_UPDATE_URL / FINANCE_UPDATE_PUBKEY.
        // Default — GitHub Releases проекта (канал обновлений = источник правды).
        val updateUrl = System.getenv("FINANCE_UPDATE_URL")?.takeIf { it.isNotBlank() }
            ?: "https://github.com/alexrzl/home-accounting/releases/latest/download/manifest.json"
        val updatePubkey = System.getenv("FINANCE_UPDATE_PUBKEY")
            ?: "59573ff4caf30c7af0fffc1ac933b34ffa03298cdd3c04684426b1fdf0e57e89"
        buildConfigField("String", "UPDATE_MANIFEST_URL", "\"${updateUrl.escapeForBuildConfig()}\"")
        buildConfigField("String", "UPDATE_PUBKEY_HEX", "\"${updatePubkey.escapeForBuildConfig()}\"")
    }

    signingConfigs {
        val storePath = System.getenv("FINANCE_ANDROID_KEYSTORE")
        if (storePath != null && File(storePath).exists()) {
            create("release") {
                storeFile = File(storePath)
                storePassword = System.getenv("FINANCE_ANDROID_STORE_PASSWORD")
                keyAlias = System.getenv("FINANCE_ANDROID_KEY_ALIAS")
                keyPassword = System.getenv("FINANCE_ANDROID_KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            signingConfig = signingConfigs.findByName("release")
                ?: signingConfigs.getByName("debug")
        }
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17)
    }
}

dependencies {
    implementation("androidx.core:core-ktx:1.19.1")
    implementation("androidx.activity:activity-compose:1.13.0")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.11.1")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.11.1")
    implementation(platform("androidx.compose:compose-bom:2026.12.00"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.ui:ui-tooling-preview")
    debugImplementation("androidx.compose.ui:ui-tooling")

    // Спринт 3: CameraX-скан чека.
    implementation("androidx.camera:camera-core:1.7.0")
    implementation("androidx.camera:camera-camera2:1.7.0")
    implementation("androidx.camera:camera-lifecycle:1.7.0")
    implementation("androidx.camera:camera-view:1.7.0")

    // Спринт 3: WorkManager upload + WebDAV.
    implementation("androidx.work:work-runtime-ktx:2.12.0")
    implementation("com.squareup.okhttp3:okhttp:5.5.1")

    // Спринт 3: pairing QR + E2E.
    implementation("com.google.mlkit:barcode-scanning:17.3.0")
    implementation("com.google.android.gms:play-services-mlkit-document-scanner:16.0.0")
    implementation("org.bouncycastle:bcprov-jdk18on:1.87")
    implementation("androidx.security:security-crypto:1.1.0")

    // Спринт 3: офлайн-очередь захвата.
    implementation("androidx.room:room-runtime:2.8.5")
    implementation("androidx.room:room-ktx:2.8.5")
    kapt("androidx.room:room-compiler:2.8.5")
    // Room 2.8.5 читает Kotlin-metadata до 2.3.0; поднимаем lib под KGP 2.5.0.
    kapt("org.jetbrains.kotlin:kotlin-metadata-jvm:2.5.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.11.0")

    // Тесты DAO (instrumented).
    androidTestImplementation("androidx.test.ext:junit:1.3.0")
    androidTestImplementation("androidx.test:runner:1.7.0")
    androidTestImplementation("androidx.room:room-testing:2.8.5")
    androidTestImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test:1.11.0")
    androidTestImplementation("com.google.zxing:core:3.5.3")

    // Локальные JVM-тесты (Спринт 7): парсинг outbox-статуса (org.json на JVM).
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.json:json:20240303")
}

/** Экранирование строки для вставки в сгенерированный Java-код BuildConfig. */
fun String.escapeForBuildConfig(): String = replace("\\", "\\\\").replace("\"", "\\\"")
