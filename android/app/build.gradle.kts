import java.util.Properties

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
}

// Reuse existing release keystore for Azis Maulana (Yuukaa Developer) without copying secrets into Git.
val externalKeystorePropsFile = file("G:/Andro Project/yuukaacam/signing/keystore.properties")
val keystoreProps = Properties().apply {
    if (externalKeystorePropsFile.exists()) {
        externalKeystorePropsFile.inputStream().use { load(it) }
    }
}

android {
    namespace = "com.yuukaa.browser"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.yuukaa.browser"
        minSdk = 26
        targetSdk = 35
        versionCode = 10
        versionName = "1.0.9"

        ndk {
            abiFilters += listOf("arm64-v8a", "x86_64")
        }
    }

    signingConfigs {
        if (externalKeystorePropsFile.exists()) {
            create("release") {
                val relPath = keystoreProps.getProperty("storeFile")
                val resolved = File(externalKeystorePropsFile.parentFile.parentFile, relPath)
                storeFile = if (resolved.exists()) resolved else file(relPath)
                storePassword = keystoreProps.getProperty("storePassword")
                keyAlias = keystoreProps.getProperty("keyAlias")
                keyPassword = keystoreProps.getProperty("keyPassword")
                enableV1Signing = false
                enableV2Signing = true
                enableV3Signing = true
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            isShrinkResources = false
            if (externalKeystorePropsFile.exists()) {
                signingConfig = signingConfigs.getByName("release")
            }
        }
        debug {
            applicationIdSuffix = ".debug"
            versionNameSuffix = "-debug"
        }
    }

    // Lock Java bytecode target to 17 to prevent JDK 22 vs JBR 25 mismatch on Windows 10/11.
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    packaging {
        resources {
            excludes += "/META-INF/{AL2.0,LGPL2.1}"
        }
    }
}

dependencies {
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.lifecycle.runtime.ktx)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(libs.androidx.activity.compose)
    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.compose.ui)
    implementation(libs.androidx.compose.ui.graphics)
    implementation(libs.androidx.compose.ui.tooling.preview)
    implementation(libs.androidx.compose.material3)
    implementation(libs.androidx.compose.material.icons.extended)

    testImplementation(libs.junit)
    debugImplementation(libs.androidx.compose.ui.tooling)
}
