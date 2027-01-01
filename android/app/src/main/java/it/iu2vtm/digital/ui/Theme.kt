package it.iu2vtm.digital.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

private val Dark = darkColorScheme(
    primary = Color(0xFFFFB955), onPrimary = Color(0xFF452B00), primaryContainer = Color(0xFF5A3B00), onPrimaryContainer = Color(0xFFFFDDB3),
    secondary = Color(0xFF9CCBFB), onSecondary = Color(0xFF003354), secondaryContainer = Color(0xFF1D4A70), onSecondaryContainer = Color(0xFFCFE5FF),
    tertiary = Color(0xFF7FD9A0), onTertiary = Color(0xFF00391E), tertiaryContainer = Color(0xFF12522F), onTertiaryContainer = Color(0xFFB4F2C7),
    error = Color(0xFFFF6B5E), onError = Color(0xFF410002), errorContainer = Color(0xFF8C1D18), onErrorContainer = Color(0xFFFFDAD6),
    background = Color(0xFF0E151C), onBackground = Color(0xFFE2E7ED), surface = Color(0xFF0E151C), onSurface = Color(0xFFE2E7ED),
    surfaceVariant = Color(0xFF26313C), onSurfaceVariant = Color(0xFFB3BFCB), outline = Color(0xFF6F7C89), outlineVariant = Color(0xFF2C3843),
    surfaceContainerLowest = Color(0xFF090F15), surfaceContainerLow = Color(0xFF141C24), surfaceContainer = Color(0xFF18212A),
    surfaceContainerHigh = Color(0xFF202A34), surfaceContainerHighest = Color(0xFF2A3540),
)

private val Light = lightColorScheme(
    primary = Color(0xFF7F5200), onPrimary = Color.White, primaryContainer = Color(0xFFFFDDB3), onPrimaryContainer = Color(0xFF2A1800),
    secondary = Color(0xFF23608F), onSecondary = Color.White, secondaryContainer = Color(0xFFCFE5FF), onSecondaryContainer = Color(0xFF001D33),
    tertiary = Color(0xFF1B6B3E), onTertiary = Color.White, tertiaryContainer = Color(0xFFB4F2C7), onTertiaryContainer = Color(0xFF00210F),
    error = Color(0xFFBA1A1A), onError = Color.White, errorContainer = Color(0xFFFFDAD6), onErrorContainer = Color(0xFF410002),
    background = Color(0xFFF7F9FC), onBackground = Color(0xFF181C20), surface = Color(0xFFF7F9FC), onSurface = Color(0xFF181C20),
    surfaceVariant = Color(0xFFDFE5EC), onSurfaceVariant = Color(0xFF434A52), outline = Color(0xFF737B84), outlineVariant = Color(0xFFCBD2DA),
    surfaceContainerLowest = Color.White, surfaceContainerLow = Color(0xFFF1F4F8), surfaceContainer = Color(0xFFEBEFF4),
    surfaceContainerHigh = Color(0xFFE5EAF0), surfaceContainerHighest = Color(0xFFDFE5EC),
)

@Composable
fun VtmTheme(content: @Composable () -> Unit) {
    MaterialTheme(colorScheme = if (isSystemInDarkTheme()) Dark else Light, content = content)
}
