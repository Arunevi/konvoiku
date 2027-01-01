plugins {
    alias(libs.plugins.android.app)
    alias(libs.plugins.compose)
}

val abis = providers.gradleProperty("abi").getOrElse("arm64-v8a").split(",")
val kunci: String? = System.getenv("KONVOIKU_KEYSTORE")
val inti = layout.buildDirectory.dir("inti").get().asFile

android {
    namespace = "id.konvoiku.app"
    compileSdk = 37
    defaultConfig {
        applicationId = "id.konvoiku.app"
        minSdk = 29
        targetSdk = 36
        versionName = "0.1.0"
        // Dihitung dari nama versi, jadi selalu naik.
        versionCode = versionName!!.split(".").fold(0) { n, s -> n * 100 + s.toInt() }
        ndk { abiFilters += abis }
    }
    buildFeatures.buildConfig = true
    // Kunci tetap hanya ada di GitHub Secrets. Tanpa itu, hasilnya ditandatangani kunci debug.
    signingConfigs {
        if (kunci != null) create("tetap") {
            storeFile = file(kunci)
            storeType = "PKCS12"
            storePassword = System.getenv("KONVOIKU_KEY_PASSWORD")
            keyAlias = "konvoiku"
            keyPassword = System.getenv("KONVOIKU_KEY_PASSWORD")
        }
    }
    buildTypes {
        release {
            // Kodenya tidak dikecilkan, supaya catatan galat dari HP sungguhan terbaca.
            isMinifyEnabled = false
            signingConfig = signingConfigs.findByName("tetap") ?: signingConfigs.getByName("debug")
        }
    }
    sourceSets.getByName("main") {
        jniLibs.directories.add("$inti/jniLibs")
        kotlin.directories.add("$inti/kotlin")
    }
    androidResources { localeFilters += "in" }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    packaging.resources.excludes += "/META-INF/{AL2.0,LGPL2.1,*.kotlin_module}"
}

/** Cargo sendiri yang tahu apa yang perlu dibangun ulang, jadi tugas ini selalu jalan. */
val bangunInti = tasks.register<Exec>("bangunInti") {
    commandLine(listOf("bash", "${rootDir.parent}/alat/bangun_inti.sh", inti.path) + abis)
}
tasks.named("preBuild") { dependsOn(bangunInti) }

dependencies {
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.ui)
    implementation(libs.compose.foundation)
    implementation(libs.compose.animation)
    implementation(libs.activity)
    implementation(libs.lifecycle)
    implementation(libs.coroutines)
    implementation(libs.zxing)
    implementation(libs.jna) { artifact { type = "aar" } }
}
