package com.finance.capture.ui.theme

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.core.view.WindowCompat

/**
 * Токены редизайна Android (design/android-redesign/tokens.json).
 * Семантика статусов вынесена в [FinanceColors], потому что Material3
 * не содержит ролей «ожидание/успех/ошибка/проверка».
 */
@Immutable
data class StatusColor(
    val fg: Color,
    val bg: Color,
    val dot: Color,
)

@Immutable
data class FinanceColors(
    val gradient: List<Color>,
    val success: StatusColor,
    val warning: StatusColor,
    val danger: StatusColor,
    val info: StatusColor,
    val muted: StatusColor,
)

val LocalFinanceColors = staticCompositionLocalOf {
    FinanceColors(
        gradient = listOf(Color(0xFF6D4BFF), Color(0xFF4B2FDB)),
        success = StatusColor(Color(0xFF0E7C3E), Color(0xFFE7F6EC), Color(0xFF12A150)),
        warning = StatusColor(Color(0xFF8A5A08), Color(0xFFFDF1DC), Color(0xFFF59E0B)),
        danger = StatusColor(Color(0xFFC2261A), Color(0xFFFDECEA), Color(0xFFE5484D)),
        info = StatusColor(Color(0xFF1F5FD0), Color(0xFFE8F0FE), Color(0xFF2E6BE6)),
        muted = StatusColor(Color(0xFF5B5570), Color(0xFFF1EEF9), Color(0xFF8A83A3)),
    )
}

private val LightFinanceColors = FinanceColors(
    gradient = listOf(Color(0xFF6D4BFF), Color(0xFF4B2FDB)),
    success = StatusColor(Color(0xFF0E7C3E), Color(0xFFE7F6EC), Color(0xFF12A150)),
    warning = StatusColor(Color(0xFF8A5A08), Color(0xFFFDF1DC), Color(0xFFF59E0B)),
    danger = StatusColor(Color(0xFFC2261A), Color(0xFFFDECEA), Color(0xFFE5484D)),
    info = StatusColor(Color(0xFF1F5FD0), Color(0xFFE8F0FE), Color(0xFF2E6BE6)),
    muted = StatusColor(Color(0xFF5B5570), Color(0xFFF1EEF9), Color(0xFF8A83A3)),
)

private val DarkFinanceColors = FinanceColors(
    gradient = listOf(Color(0xFF8B72FF), Color(0xFF6A4BE8)),
    success = StatusColor(Color(0xFF5FD08A), Color(0xFF123A24), Color(0xFF5FD08A)),
    warning = StatusColor(Color(0xFFF3B45C), Color(0xFF3A2A10), Color(0xFFF3B45C)),
    danger = StatusColor(Color(0xFFFF8A80), Color(0xFF3A1512), Color(0xFFFF8A80)),
    info = StatusColor(Color(0xFF8DB4FF), Color(0xFF16233F), Color(0xFF8DB4FF)),
    muted = StatusColor(Color(0xFFB6AFC9), Color(0xFF241F31), Color(0xFF877F9C)),
)

private val LightScheme = lightColorScheme(
    primary = Color(0xFF5B3DF5),
    onPrimary = Color.White,
    primaryContainer = Color(0xFFEDE8FF),
    onPrimaryContainer = Color(0xFF2A1D6B),
    secondary = Color(0xFF5B5570),
    onSecondary = Color.White,
    secondaryContainer = Color(0xFFF1EEF9),
    onSecondaryContainer = Color(0xFF171326),
    tertiary = Color(0xFF2E6BE6),
    background = Color(0xFFF6F4FB),
    onBackground = Color(0xFF171326),
    surface = Color(0xFFFFFFFF),
    onSurface = Color(0xFF171326),
    surfaceVariant = Color(0xFFF1EEF9),
    onSurfaceVariant = Color(0xFF5B5570),
    outline = Color(0xFFD6CFEA),
    outlineVariant = Color(0xFFE7E2F3),
    error = Color(0xFFC2261A),
    onError = Color.White,
    errorContainer = Color(0xFFFDECEA),
    onErrorContainer = Color(0xFF7A150F),
)

private val DarkScheme = darkColorScheme(
    primary = Color(0xFF9B84FF),
    onPrimary = Color(0xFF121018),
    primaryContainer = Color(0xFF2A2350),
    onPrimaryContainer = Color(0xFFD9D0FF),
    secondary = Color(0xFFB6AFC9),
    onSecondary = Color(0xFF121018),
    secondaryContainer = Color(0xFF2A2350),
    onSecondaryContainer = Color(0xFFEDE8FF),
    tertiary = Color(0xFF8DB4FF),
    background = Color(0xFF121018),
    onBackground = Color(0xFFF4F2FA),
    surface = Color(0xFF1B1725),
    onSurface = Color(0xFFF4F2FA),
    surfaceVariant = Color(0xFF241F31),
    onSurfaceVariant = Color(0xFFB6AFC9),
    outline = Color(0xFF3A3350),
    outlineVariant = Color(0xFF2E2740),
    error = Color(0xFFFF8A80),
    onError = Color(0xFF3A1512),
    errorContainer = Color(0xFF3A1512),
    onErrorContainer = Color(0xFFFFD6D2),
)

private val FinanceTypography = Typography(
    displayLarge = TextStyle(
        fontSize = 34.sp,
        lineHeight = 40.sp,
        fontWeight = FontWeight.ExtraBold,
        letterSpacing = (-0.7).sp,
    ),
    headlineMedium = TextStyle(
        fontSize = 23.sp,
        lineHeight = 28.sp,
        fontWeight = FontWeight.ExtraBold,
        letterSpacing = (-0.5).sp,
    ),
    headlineSmall = TextStyle(
        fontSize = 19.sp,
        lineHeight = 24.sp,
        fontWeight = FontWeight.Bold,
        letterSpacing = (-0.3).sp,
    ),
    titleMedium = TextStyle(
        fontSize = 16.sp,
        lineHeight = 20.sp,
        fontWeight = FontWeight.Bold,
        letterSpacing = (-0.1).sp,
    ),
    titleSmall = TextStyle(
        fontSize = 14.sp,
        lineHeight = 18.sp,
        fontWeight = FontWeight.SemiBold,
    ),
    bodyMedium = TextStyle(
        fontSize = 14.sp,
        lineHeight = 20.sp,
        fontWeight = FontWeight.Medium,
    ),
    bodySmall = TextStyle(
        fontSize = 12.sp,
        lineHeight = 16.sp,
        fontWeight = FontWeight.Medium,
    ),
    labelMedium = TextStyle(
        fontSize = 11.5.sp,
        lineHeight = 16.sp,
        fontWeight = FontWeight.SemiBold,
    ),
    labelSmall = TextStyle(
        fontSize = 10.sp,
        lineHeight = 13.sp,
        fontWeight = FontWeight.Bold,
        letterSpacing = 0.5.sp,
    ),
)

private val FinanceShapes = Shapes(
    extraSmall = RoundedCornerShape(8.dp),
    small = RoundedCornerShape(14.dp),
    medium = RoundedCornerShape(18.dp),
    large = RoundedCornerShape(24.dp),
    extraLarge = RoundedCornerShape(28.dp),
)

/** Тёмная тема по системной настройке либо вручную (экран «Ещё»). */
enum class ThemeMode { System, Light, Dark }

@Composable
fun FinanceTheme(
    themeMode: ThemeMode,
    content: @Composable () -> Unit,
) {
    val dark = when (themeMode) {
        ThemeMode.System -> isSystemInDarkTheme()
        ThemeMode.Light -> false
        ThemeMode.Dark -> true
    }

    // Иконки системных баров должны быть тёмными на светлой теме и наоборот,
    // иначе на светлом фоне они белые и не читаются (проверено на эмуляторе).
    val view = LocalView.current
    val activity = view.context.findActivity()
    if (activity != null) {
        SideEffect {
            val controller = WindowCompat.getInsetsController(activity.window, view)
            controller.isAppearanceLightStatusBars = !dark
            controller.isAppearanceLightNavigationBars = !dark
        }
    }

    CompositionLocalProvider(
        LocalFinanceColors provides if (dark) DarkFinanceColors else LightFinanceColors,
    ) {
        MaterialTheme(
            colorScheme = if (dark) DarkScheme else LightScheme,
            typography = FinanceTypography,
            shapes = FinanceShapes,
            content = content,
        )
    }
}

private fun Context.findActivity(): Activity? {
    var current: Context = this
    while (current is ContextWrapper) {
        if (current is Activity) return current
        current = current.baseContext
    }
    return null
}
