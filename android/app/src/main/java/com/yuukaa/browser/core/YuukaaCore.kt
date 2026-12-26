package com.yuukaa.browser.core

import org.json.JSONObject

/**
 * JNI wrapper over `libyuukaa_core.so` (Rust `yuukaa-core`).
 * Gracefully falls back when executed inside pure JVM unit tests.
 */
object YuukaaCore {
    val loaded: Boolean = try {
        System.loadLibrary("yuukaa_core")
        true
    } catch (_: UnsatisfiedLinkError) {
        false
    }

    @JvmStatic external fun nativeGetVersion(): String
    @JvmStatic external fun nativeRuleCount(): Int
    @JvmStatic external fun nativeSetAdBlockEnabled(enabled: Boolean)
    @JvmStatic external fun nativeToggleAllowlist(domain: String): Boolean
    @JvmStatic external fun nativeIsAllowlisted(domain: String): Boolean
    @JvmStatic external fun nativeCheckAndRecordBlock(requestUrl: String, pageUrl: String): String
    @JvmStatic external fun nativeGetRecentBlocksJson(): String
    @JvmStatic external fun nativeResolveInput(input: String, engineId: String, httpsOnly: Boolean): String
    @JvmStatic external fun nativeStripTrackingParams(rawUrl: String): String
    @JvmStatic external fun nativeTestDoh(providerId: String, customUrl: String): String
    @JvmStatic external fun nativeValidateDohUrl(rawUrl: String): String
    @JvmStatic external fun nativeGenerateQrSvg(text: String, fg: String, bg: String): String
    @JvmStatic external fun nativeSanitizeFilename(name: String): String
    @JvmStatic external fun nativeIsDownloadUrl(url: String): Boolean
    @JvmStatic external fun nativeConsoleBridgeJs(): String
    @JvmStatic external fun nativeCosmeticJs(): String
    @JvmStatic external fun nativePrivacyShieldJs(): String

    fun version(): String = if (loaded) nativeGetVersion() else "1.0.0"

    fun ruleCount(): Int = if (loaded) nativeRuleCount() else 0

    fun setAdBlockEnabled(enabled: Boolean) {
        if (loaded) nativeSetAdBlockEnabled(enabled)
    }

    fun toggleAllowlist(domain: String): Boolean =
        if (loaded && domain.isNotBlank()) nativeToggleAllowlist(domain) else false

    fun isAllowlisted(domain: String): Boolean =
        if (loaded && domain.isNotBlank()) nativeIsAllowlisted(domain) else false

    fun checkBlock(requestUrl: String, pageUrl: String): String? {
        if (!loaded) return null
        val json = nativeCheckAndRecordBlock(requestUrl, pageUrl)
        return json.ifBlank { null }
    }

    fun resolveInput(input: String, engineId: String, httpsOnly: Boolean): String =
        if (loaded) nativeResolveInput(input, engineId, httpsOnly)
        else fallbackResolve(input, engineId)

    fun stripTrackingParams(url: String): Pair<String, Int> {
        if (!loaded) return url to 0
        return try {
            val obj = JSONObject(nativeStripTrackingParams(url))
            obj.getString("url") to obj.getInt("removed")
        } catch (_: Exception) {
            url to 0
        }
    }

    fun testDoh(providerId: String, customUrl: String): String =
        if (loaded) nativeTestDoh(providerId, customUrl)
        else "{\"ok\":false,\"message\":\"Native core tidak dimuat\"}"

    fun sanitizeFilename(name: String): String =
        if (loaded) nativeSanitizeFilename(name) else name.replace(Regex("[<>:\"/\\\\|?*]"), "_")

    fun isDownloadUrl(url: String): Boolean =
        if (loaded) nativeIsDownloadUrl(url) else false

    fun consoleBridgeJs(): String = if (loaded) nativeConsoleBridgeJs() else ""
    fun cosmeticJs(): String = if (loaded) nativeCosmeticJs() else ""
    fun privacyShieldJs(): String = if (loaded) nativePrivacyShieldJs() else ""

    private fun fallbackResolve(raw: String, engineId: String): String {
        val t = raw.trim()
        if (t.isEmpty()) return "yuukaa://home"
        if (t.startsWith("http://") || t.startsWith("https://") || t.startsWith("yuukaa://")) return t
        if (t.startsWith("localhost") || t.startsWith("127.0.0.1")) return "http://$t"
        if (!t.contains(" ") && t.contains(".")) return "https://$t"
        val enc = java.net.URLEncoder.encode(t, "UTF-8")
        return when (engineId) {
            "google" -> "https://www.google.com/search?q=$enc"
            "duckduckgo" -> "https://duckduckgo.com/?q=$enc"
            "bing" -> "https://www.bing.com/search?q=$enc"
            "brave" -> "https://search.brave.com/search?q=$enc"
            "startpage" -> "https://www.startpage.com/sp/search?query=$enc"
            "yahoo" -> "https://search.yahoo.com/search?p=$enc"
            "ecosia" -> "https://www.ecosia.org/search?q=$enc"
            else -> "https://www.google.co.id/search?q=$enc"
        }
    }
}
