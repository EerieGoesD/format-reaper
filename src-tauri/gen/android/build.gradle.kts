buildscript {
    repositories {
        google()
        mavenCentral()
    }
    dependencies {
        classpath("com.android.tools.build:gradle:9.3.1")
        classpath("org.jetbrains.kotlin:kotlin-gradle-plugin:2.2.10")
    }
}

allprojects {
    repositories {
        google()
        mavenCentral()
        // HUAWEI IAP, for the AppGallery build only. Huawei: "add the Maven
        // repository address of Huawei as the last one".
        if (System.getenv("FORMATREAPER_STORE") == "huawei") {
            maven { url = uri("https://developer.huawei.com/repo/") }
        }
    }
}

tasks.register("clean").configure {
    delete("build")
}

