# The app's own R8 rules for the AppGallery build. Android Gradle Plugin 9
# refuses -ignorewarnings in a library's consumer-rules.pro, so Huawei's
# -ignorewarnings lives here and app/build.gradle.kts adds this file only
# when FORMATREAPER_STORE=huawei.
-ignorewarnings
