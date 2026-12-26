package com.yuukaa.browser.ui

import android.os.Build
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import com.yuukaa.browser.core.AccentOption
import com.yuukaa.browser.core.ThemePreference

/**
 * Raycast DESIGN2.md Void Black / Ink / Obsidian / Coral Pulse dark ramp
 * with Paper-Key light companion. Matches desktop tokens.css & theme.rs (WCAG AA >= 4.5:1).
 */
private fun raycastPalette(accent: AccentOption, dark: Boolean): ColorScheme {
    val lightPrimary = when (accent) {
        AccentOption.CORAL -> Color(0xFFC02E2E)
        AccentOption.SAGE -> Color(0xFF0F766E)
        AccentOption.BLUE -> Color(0xFF1D4ED8)
        AccentOption.GRAPHITE -> Color(0xFF27272A)
        AccentOption.AMBER -> Color(0xFFA14B0B)
    }
    val darkPrimary = when (accent) {
        AccentOption.CORAL -> Color(0xFFFF6363)
        AccentOption.SAGE -> Color(0xFF5EBAB0)
        AccentOption.BLUE -> Color(0xFF7AA2F7)
        AccentOption.GRAPHITE -> Color(0xFFE6E6E6)
        AccentOption.AMBER -> Color(0xFFE5A952)
    }

    return if (dark) {
        darkColorScheme(
            primary = darkPrimary,
            secondary = Color(0xFF6A6B6C),
            background = Color(0xFF040506),
            surface = Color(0xFF07080A),
            surfaceVariant = Color(0xFF111214),
            outline = Color(0xFF2F3031),
            outlineVariant = Color(0xFF363739),
            onPrimary = Color(0xFF111214),
            onBackground = Color(0xFFFFFFFF),
            onSurface = Color(0xFFFFFFFF),
            onSurfaceVariant = Color(0xFF9C9C9D),
        )
    } else {
        lightColorScheme(
            primary = lightPrimary,
            secondary = Color(0xFF6A6B6C),
            background = Color(0xFFF5F5F7),
            surface = Color(0xFFFFFFFF),
            surfaceVariant = Color(0xFFECECEF),
            outline = Color(0xFFE2E2E6),
            outlineVariant = Color(0xFFD4D4D8),
            onPrimary = Color(0xFFFFFFFF),
            onBackground = Color(0xFF111214),
            onSurface = Color(0xFF111214),
            onSurfaceVariant = Color(0xFF454647),
        )
    }
}

@Composable
fun YuukaaTheme(
    themeMode: ThemePreference,
    accent: AccentOption,
    dynamicMaterialYou: Boolean,
    content: @Composable () -> Unit,
) {
    val systemDark = isSystemInDarkTheme()
    val dark = when (themeMode) {
        ThemePreference.LIGHT -> false
        ThemePreference.DARK -> true
        ThemePreference.SYSTEM -> systemDark
    }
    val context = LocalContext.current
    val scheme = if (dynamicMaterialYou && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
        if (dark) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
    } else {
        raycastPalette(accent, dark)
    }
    MaterialTheme(
        colorScheme = scheme,
        content = content,
    )
}
