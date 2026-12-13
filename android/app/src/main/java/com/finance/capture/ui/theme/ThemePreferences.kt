package com.finance.capture.ui.theme

import android.content.Context

/** Выбор темы хранится локально: на Android до редизайна настройки не было. */
class ThemePreferences(context: Context) {

    private val prefs = context.applicationContext
        .getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    fun load(): ThemeMode = runCatching {
        ThemeMode.valueOf(prefs.getString(KEY_MODE, ThemeMode.System.name)!!)
    }.getOrDefault(ThemeMode.System)

    fun save(mode: ThemeMode) {
        prefs.edit().putString(KEY_MODE, mode.name).apply()
    }

    private companion object {
        const val PREFS = "ui_settings"
        const val KEY_MODE = "theme_mode"
    }
}
