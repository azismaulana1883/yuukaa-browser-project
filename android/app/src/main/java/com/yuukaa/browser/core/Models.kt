package com.yuukaa.browser.core

import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.UUID

enum class ConsoleLevel(val tag: String) {
    LOG("LOG"),
    INFO("INFO"),
    WARN("WARN"),
    ERROR("ERR"),
    DEBUG("DBG"),
    BLOCKED("BLK"),
    NET("NET");

    companion object {
        fun fromLossy(raw: String): ConsoleLevel = when (raw.lowercase(Locale.ROOT)) {
            "info" -> INFO
            "warn", "warning" -> WARN
            "error", "err" -> ERROR
            "debug" -> DEBUG
            "blocked", "blk", "shield" -> BLOCKED
            "net", "network" -> NET
            else -> LOG
        }
    }
}

data class ConsoleEntry(
    val id: Long,
    val timestamp: String,
    val level: ConsoleLevel,
    val message: String,
    val source: String,
)

enum class BarPosition(val label: String) {
    BOTTOM("Bawah"),
    TOP("Atas"),
    AUTO_HIDE("Auto-hide"),
}

enum class ThemePreference(val label: String) {
    LIGHT("Light"),
    DARK("Dark"),
    SYSTEM("System"),
}

enum class AccentOption(val label: String) {
    CORAL("Coral"),
    SAGE("Teal"),
    BLUE("Cobalt"),
    GRAPHITE("Graphite"),
    AMBER("Amber"),
}

data class BrowserTab(
    val id: String = UUID.randomUUID().toString(),
    val title: String = "Beranda",
    val url: String = "yuukaa://home",
    val incognito: Boolean = false,
    val desktopSite: Boolean = false,
    val blockedCount: Int = 0,
    val consoleLogs: List<ConsoleEntry> = emptyList(),
) {
    val errorCount: Int get() = consoleLogs.count { it.level == ConsoleLevel.ERROR }
}

data class ShortcutItem(val title: String, val url: String)

data class BrowserSettings(
    val themeMode: ThemePreference = ThemePreference.SYSTEM,
    val dynamicMaterialYou: Boolean = false,
    val accentOption: AccentOption = AccentOption.CORAL,
    val barPosition: BarPosition = BarPosition.BOTTOM,
    val adBlockEnabled: Boolean = true,
    val cosmeticEnabled: Boolean = true,
    val stripTrackingParams: Boolean = true,
    val httpsOnly: Boolean = true,
    val forceDarkWeb: Boolean = false,
    val searchEngine: String = "google_co_id",
    val dohProvider: String = "adguard",
    val customDohUrl: String = "",
)

const val MAX_CONSOLE_ENTRIES = 500

fun nowTimestamp(): String =
    SimpleDateFormat("HH:mm:ss", Locale.US).format(Date())

fun appendConsoleBounded(
    logs: List<ConsoleEntry>,
    nextId: Long,
    level: ConsoleLevel,
    message: String,
    source: String,
    capacity: Int = MAX_CONSOLE_ENTRIES,
): List<ConsoleEntry> {
    val entry = ConsoleEntry(
        id = nextId,
        timestamp = nowTimestamp(),
        level = level,
        message = message,
        source = source,
    )
    val merged = logs + entry
    return if (merged.size > capacity) merged.takeLast(capacity) else merged
}

fun filterConsoleLogs(
    logs: List<ConsoleEntry>,
    mode: String,
    query: String,
): List<ConsoleEntry> {
    val q = query.trim().lowercase(Locale.ROOT)
    return logs.filter { e ->
        val modeOk = when (mode) {
            "blocked" -> e.level == ConsoleLevel.BLOCKED
            "error" -> e.level == ConsoleLevel.ERROR
            else -> true
        }
        val queryOk = q.isEmpty() ||
            e.message.lowercase(Locale.ROOT).contains(q) ||
            e.source.lowercase(Locale.ROOT).contains(q)
        modeOk && queryOk
    }
}

fun formatLogsForClipboard(logs: List<ConsoleEntry>): String =
    logs.joinToString("\n") { "${it.timestamp} ${it.level.tag} ${it.message} (${it.source})" }

fun extractHost(url: String): String = try {
    android.net.Uri.parse(url).host.orEmpty()
} catch (_: Exception) {
    val afterScheme = url.substringAfter("://", url)
    afterScheme.substringBefore('/').substringBefore(':').lowercase(Locale.ROOT)
}

fun cycleTabIndex(current: Int, count: Int, delta: Int): Int {
    if (count <= 0) return 0
    return ((current + delta) % count + count) % count
}

fun syncAddressBarText(currentInput: String, committedUrl: String, isFocused: Boolean): String {
    if (isFocused) return currentInput
    return if (committedUrl == "yuukaa://home") "" else committedUrl
}

fun defaultShortcuts(): List<ShortcutItem> = listOf(
    ShortcutItem("GitHub", "https://github.com/"),
    ShortcutItem("YouTube", "https://www.youtube.com/"),
    ShortcutItem("MDN", "https://developer.mozilla.org/"),
    ShortcutItem("Rust Docs", "https://doc.rust-lang.org/"),
)
