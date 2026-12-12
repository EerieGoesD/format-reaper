# Add project specific ProGuard rules here.
# You can control the set of applied configuration files using the
# proguardFiles setting in build.gradle.
#
# For more details, see
#   http://developer.android.com/guide/developing/tools/proguard.html

# If your project uses WebView with JS, uncomment the following
# and specify the fully qualified class name to the JavaScript interface
# class:
#-keepclassmembers class fqcn.of.javascript.interface.for.webview {
#   public *;
#}

# Uncomment this to preserve the line number information for
# debugging stack traces.
#-keepattributes SourceFile,LineNumberTable

# If you keep the line number information, uncomment this to
# hide the original source file name.
#-renamesourcefileattribute SourceFile
# Called from Rust by name through JNI (set_window_theme in src/lib.rs).
# Nothing in Kotlin calls it, so without this a release build strips it and
# the bars stop following the theme, with no error anywhere.
-keepclassmembers class com.eeriegoesd.formatreaper.MainActivity {
    public void setAppTheme(boolean);
}

# The files plugin is made by Rust from its name (src/android_files.rs), its
# commands are found by name, and their arguments are filled in by field name.
-keep class com.eeriegoesd.formatreaper.FormatFilesPlugin { *; }
-keep class com.eeriegoesd.formatreaper.ExportArgs { *; }
-keep class com.eeriegoesd.formatreaper.ViewArgs { *; }
