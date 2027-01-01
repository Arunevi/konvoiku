plugins {
    alias(libs.plugins.android.app)
    alias(libs.plugins.compose)
}

val abis = providers.gradleProperty("abi").getOrElse("arm64-v8a").split(",")
val inti = layout.buildDirectory.dir("inti").get().asFile

android {
    namespace = "id.konvoiku.app"
    compileSdk = 37
    defaultConfig {
        // Nama paketnya beda dari aplikasi jadi nanti, supaya keduanya bisa terpasang bersamaan.
        applicationId = "id.konvoiku.uji"
        minSdk = 29
        targetSdk = 36
        versionName = "0.1.0"
        versionCode = 1
        ndk { abiFilters += abis }
    }
    buildFeatures.buildConfig = true
    buildTypes {
        release {
            // Versi uji: kunci debug, dan kodenya tidak dikecilkan supaya catatan galatnya terbaca.
            isMinifyEnabled = false
            signingConfig = signingConfigs.getByName("debug")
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
