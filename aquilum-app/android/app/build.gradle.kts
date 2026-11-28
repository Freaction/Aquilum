import java.net.URI
import java.security.MessageDigest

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
        minSdk = 26
        targetSdk = 36
        versionName = appVersion
        versionCode = appVersion.split('.').fold(0) { code, part -> code * 100 + part.toInt() }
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
}

dependencies {
    implementation("androidx.appcompat:appcompat:1.7.1")
    implementation("androidx.core:core:1.16.0")
    implementation("androidx.games:games-activity:4.4.0")
}

abstract class FetchArchive : DefaultTask() {
    @get:Input abstract val url: Property<String>
    @get:Input abstract val sha256: Property<String>
    @get:OutputFile abstract val archive: RegularFileProperty

    @TaskAction
    fun fetch() {
        val file = archive.get().asFile
        if (file.isFile && digest(file) == sha256.get()) return
        val part = File(file.path + ".part")
        URI(url.get()).toURL().openStream().use { input -> part.outputStream().use { output -> input.copyTo(output) } }
        check(digest(part) == sha256.get()) { "${part.name}: SHA-256 mismatch" }
        check(part.renameTo(file)) { "${file.name} is not saved" }
    }

    private fun digest(file: File): String {
        val digest = MessageDigest.getInstance("SHA-256")
        file.inputStream().use { input ->
            val buffer = ByteArray(1 shl 16)
            while (true) {
                val read = input.read(buffer)
                if (read < 0) break
                digest.update(buffer, 0, read)
            }
        }
        return digest.digest().joinToString("") { byte -> "%02x".format(byte) }
    }
}

val speechArchive = File(gradle.gradleUserHomeDir, "caches/aquilum/sherpa-onnx-v2.0.3-android.tar.bz2")
val fetchSpeechEngine = tasks.register<FetchArchive>("fetchSpeechEngine") {
    url = "https://github.com/k2-fsa/sherpa-onnx/releases/download/v2.0.3/${speechArchive.name}"
    sha256 = "2a30b222abae6d5cf544df4a1c27944279449c25dbb9c755097189cb45db1df0"
    archive = speechArchive
}

val speechEngine = tasks.register<Copy>("speechEngine") {
    val jniLibs = layout.projectDirectory.dir("src/main/jniLibs").asFile
    dependsOn(fetchSpeechEngine)
    from(tarTree(resources.bzip2(speechArchive))) {
        include("**/jniLibs/*/libonnxruntime.so", "**/jniLibs/*/libsherpa-onnx-c-api.so")
        eachFile {
            path = path.substringAfter("jniLibs/")
            if (!File(jniLibs, path.substringBefore('/') + "/libaquilum.so").isFile) exclude()
        }
        includeEmptyDirs = false
    }
    into(jniLibs)
}

tasks.named("preBuild") { dependsOn(speechEngine) }
