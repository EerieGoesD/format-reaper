package com.eeriegoesd.formatreaper

import android.graphics.Color
import android.graphics.drawable.ColorDrawable
import android.os.Build
import android.os.Bundle
import android.view.View
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import kotlin.math.max

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    // The last theme the page asked for, so a light-mode user does not get a
    // dark flash behind the bars while the page loads.
    applyBars(prefs().getBoolean(KEY_LIGHT, false))
    super.onCreate(savedInstanceState)

    // Edge to edge, the page would lie under the status bar, the camera
    // cut-out and the navigation bar. Padding the content by those insets
    // keeps the whole page in the clear area, and the strips themselves show
    // the window background, which applyBars paints in the theme's panel
    // colour: the same colour as the header and the footer they touch, so the
    // app reads as one piece from edge to edge. The keyboard is in the same
    // sum, so the page shrinks above it instead of being covered by it.
    val content = findViewById<View>(android.R.id.content)
    ViewCompat.setOnApplyWindowInsetsListener(content) { view, insets ->
      val bars = insets.getInsets(
        WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()
      )
      val ime = insets.getInsets(WindowInsetsCompat.Type.ime())
      view.setPadding(bars.left, bars.top, bars.right, max(bars.bottom, ime.bottom))
      WindowInsetsCompat.CONSUMED
    }
  }

  // Called from Rust (set_window_theme) through JNI whenever the page's theme
  // changes, and once at start-up. Listed in proguard-rules.pro so a release
  // build keeps it under this name.
  fun setAppTheme(light: Boolean) {
    runOnUiThread {
      prefs().edit().putBoolean(KEY_LIGHT, light).apply()
      applyBars(light)
    }
  }

  // Dark icons on the light theme, light icons on the dark one, and the strips
  // behind them in the panel colour. Without this the icons follow the PHONE's
  // theme, and a light phone running the dark app shows dark icons on a dark
  // strip: no clock, no battery.
  private fun applyBars(light: Boolean) {
    val style = if (light) {
      SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT)
    } else {
      SystemBarStyle.dark(Color.TRANSPARENT)
    }
    enableEdgeToEdge(statusBarStyle = style, navigationBarStyle = style)
    window.setBackgroundDrawable(ColorDrawable(if (light) PANEL_LIGHT else PANEL_DARK))
    // Three-button navigation otherwise gets a grey veil over the strip.
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      window.isNavigationBarContrastEnforced = false
    }
  }

  private fun prefs() = getSharedPreferences("format_reaper", MODE_PRIVATE)

  companion object {
    private const val KEY_LIGHT = "light_theme"

    // --panel in src/index.html, dark and light. Keep the two in step.
    private val PANEL_DARK = Color.parseColor("#111114")
    private val PANEL_LIGHT = Color.parseColor("#ffffff")
  }
}
