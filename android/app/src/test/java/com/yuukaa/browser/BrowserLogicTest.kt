package com.yuukaa.browser

import com.yuukaa.browser.core.ConsoleEntry
import com.yuukaa.browser.core.ConsoleLevel
import com.yuukaa.browser.core.YuukaaCore
import com.yuukaa.browser.core.appendConsoleBounded
import com.yuukaa.browser.core.cycleTabIndex
import com.yuukaa.browser.core.filterConsoleLogs
import com.yuukaa.browser.core.formatLogsForClipboard
import com.yuukaa.browser.core.syncAddressBarText
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class BrowserLogicTest {
    @Test
    fun consoleRingBufferBoundsMemoryAndCountsErrors() {
        var logs = emptyList<ConsoleEntry>()
        for (i in 1..15) {
            val lvl = if (i <= 3) ConsoleLevel.ERROR else ConsoleLevel.LOG
            logs = appendConsoleBounded(logs, i.toLong(), lvl, "msg $i", "app.js", capacity = 10)
        }
        assertEquals(10, logs.size)
        assertEquals("msg 6", logs.first().message)
        assertTrue(filterConsoleLogs(logs, "error", "").isEmpty())
        assertEquals(1, filterConsoleLogs(logs, "all", "msg 15").size)
    }

    @Test
    fun clipboardFormatterProducesReadableOutput() {
        val entry = ConsoleEntry(1L, "12:00:00", ConsoleLevel.BLOCKED, "Blocked ads.test", "shield")
        val text = formatLogsForClipboard(listOf(entry))
        assertEquals("12:00:00 BLK Blocked ads.test (shield)", text)
    }

    @Test
    fun swipeTabCyclingWrapsCleanly() {
        assertEquals(2, cycleTabIndex(0, 3, -1))
        assertEquals(0, cycleTabIndex(2, 3, 1))
        assertEquals(0, cycleTabIndex(0, 0, 1))
    }

    @Test
    fun fallbackOmniboxHandlesLocalhostAndSearch() {
        assertEquals("http://localhost:3000", YuukaaCore.resolveInput("localhost:3000", "duckduckgo", true))
        assertEquals("https://github.com", YuukaaCore.resolveInput("github.com", "duckduckgo", true))
        assertTrue(YuukaaCore.resolveInput("belajar rust", "duckduckgo", true).startsWith("https://duckduckgo.com/?q="))
    }

    @Test
    fun addressBarPreservesInputWhileFocusedAndClearsHome() {
        assertEquals("yout", syncAddressBarText("yout", "https://m.youtube.com/", isFocused = true))
        assertEquals("https://m.youtube.com/", syncAddressBarText("yout", "https://m.youtube.com/", isFocused = false))
        assertEquals("", syncAddressBarText("anything", "yuukaa://home", isFocused = false))
    }
}
