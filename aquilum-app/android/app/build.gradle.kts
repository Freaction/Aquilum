plugins {
    id("com.android.application")
}

val appVersion: String = providers.gradleProperty("appVersion").getOrElse("0.0.0")
val shrink = providers.gradleProperty("shrink").isPresent

android {
    namespace = "com.dmitriy.aquilum"
    compileSdk = 36
    ndkVersion = "29.0.14206865"

    defaultConfig {
        applicationId = "com.dmitriy.aquilum"
        minSdk = 23
        targetSdk = 36
        versionName = appVersion
        versionCode = appVersion.split('.').fold(0) { code, part -> code * 100 + part.toInt() }
        providers.gradleProperty("abi").orNull?.let { ndk.abiFilters += it.split(',') }
    }

    signingConfigs {
        getByName("debug") {
            storeFile = file("${System.getProperty("user.home")}/.android/debug.keystore")
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = shrink
            isShrinkResources = shrink
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = signingConfigs.getByName("debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    sourceSets.getByName("main").jniLibs.srcDir("../engine")
}

dependencies {
    implementation("androidx.appcompat:appcompat:1.7.1")
    implementation("androidx.core:core:1.16.0")
    implementation("androidx.games:games-activity:4.4.0")
}
