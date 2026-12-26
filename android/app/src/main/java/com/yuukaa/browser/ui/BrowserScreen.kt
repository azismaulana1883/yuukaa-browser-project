package com.yuukaa.browser.ui

import android.annotation.SuppressLint
import android.app.DownloadManager
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.net.Uri
import android.os.Environment
import android.provider.Settings
import android.view.View
import android.view.ViewGroup
import android.webkit.ConsoleMessage
import android.webkit.CookieManager
import android.webkit.JavascriptInterface
import android.webkit.URLUtil
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.itemsIndexed
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.ArrowForward
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.DesktopWindows
import androidx.compose.material.icons.rounded.Dns
import androidx.compose.material.icons.rounded.Home
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.MoreHoriz
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Terminal
import androidx.compose.material.icons.rounded.VisibilityOff
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonColors
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import com.yuukaa.browser.core.AccentOption
import com.yuukaa.browser.core.BarPosition
import com.yuukaa.browser.core.BrowserSettings
import com.yuukaa.browser.core.BrowserTab
import com.yuukaa.browser.core.ConsoleEntry
import com.yuukaa.browser.core.ConsoleLevel
import com.yuukaa.browser.core.ThemePreference
import com.yuukaa.browser.core.YuukaaCore
import com.yuukaa.browser.core.appendConsoleBounded
import com.yuukaa.browser.core.cycleTabIndex
import com.yuukaa.browser.core.defaultShortcuts
import com.yuukaa.browser.core.extractHost
import com.yuukaa.browser.core.filterConsoleLogs
import com.yuukaa.browser.core.formatLogsForClipboard
import com.yuukaa.browser.core.syncAddressBarText
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.ByteArrayInputStream
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

@Composable
private fun okColor(): Color =
    if (MaterialTheme.colorScheme.background.luminance() < 0.5f) Color(0xFF59D499) else Color(0xFF15803D)

@Composable
private fun errColor(): Color =
    if (MaterialTheme.colorScheme.background.luminance() < 0.5f) Color(0xFFFF6363) else Color(0xFFC02E2E)

@Composable
private fun warnColor(): Color =
    if (MaterialTheme.colorScheme.background.luminance() < 0.5f) Color(0xFFE5A952) else Color(0xFFA16207)

@Composable
private fun infoColor(): Color =
    if (MaterialTheme.colorScheme.background.luminance() < 0.5f) Color(0xFF56C2FF) else Color(0xFF0369A1)

@Composable
private fun mistButtonColors(): ButtonColors {
    val isDark = MaterialTheme.colorScheme.background.luminance() < 0.5f
    return ButtonDefaults.buttonColors(
        containerColor = if (isDark) Color(0xFFE6E6E6) else Color(0xFF111214),
        contentColor = if (isDark) Color(0xFF454647) else Color(0xFFFFFFFF),
    )
}

private const val DESKTOP_USER_AGENT =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 YuukaaBrowser/1.0.9"

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun BrowserScreen(
    settings: BrowserSettings,
    onSettingsChange: (BrowserSettings) -> Unit,
    initialUrl: String?,
) {
    val context = LocalContext.current
    val focusManager = LocalFocusManager.current
    val scope = rememberCoroutineScope()
    val semOk = okColor()
    val semErr = errColor()

    var tabs by remember {
        mutableStateOf(
            listOf(
                if (!initialUrl.isNullOrBlank()) BrowserTab(title = "Memuat", url = initialUrl)
                else BrowserTab(),
            ),
        )
    }
    var activeIndex by remember { mutableStateOf(0) }
    var nextLogId by remember { mutableLongStateOf(1L) }

    var showTabsSheet by remember { mutableStateOf(false) }
    var showMenuSheet by remember { mutableStateOf(false) }
    var showConsoleSheet by remember { mutableStateOf(false) }
    var consoleMode by remember { mutableStateOf("all") }
    var consoleQuery by remember { mutableStateOf("") }
    var replInput by remember { mutableStateOf("") }
    var dohStatus by remember { mutableStateOf("Uji hanya dijalankan saat tombol ditekan") }
    var fullscreenView by remember { mutableStateOf<View?>(null) }
    var addressInput by remember { mutableStateOf("") }
    var addressFocused by remember { mutableStateOf(false) }
    var barVisible by remember { mutableStateOf(true) }

    val webViews = remember { mutableStateMapOf<String, WebView>() }

    val activeTab = tabs.getOrElse(activeIndex) { tabs.first() }
    val activeHost = remember(activeTab.url) { extractHost(activeTab.url) }
    val shortcuts = remember { defaultShortcuts() }

    fun updateTab(tabId: String, transform: (BrowserTab) -> BrowserTab) {
        tabs = tabs.map { if (it.id == tabId) transform(it) else it }
    }

    fun pushLog(tabId: String, level: ConsoleLevel, message: String, source: String) {
        val id = nextLogId++
        updateTab(tabId) { t ->
            t.copy(consoleLogs = appendConsoleBounded(t.consoleLogs, id, level, message, source))
        }
    }

    fun navigateTab(raw: String, tabId: String = activeTab.id) {
        val resolved = YuukaaCore.resolveInput(raw, settings.searchEngine, settings.httpsOnly)
        val finalUrl = if (settings.stripTrackingParams && resolved.startsWith("http")) {
            YuukaaCore.stripTrackingParams(resolved).first
        } else resolved
        updateTab(tabId) { it.copy(url = finalUrl, title = if (finalUrl == "yuukaa://home") "Beranda" else finalUrl) }
        addressInput = syncAddressBarText(addressInput, finalUrl, isFocused = false)
        if (finalUrl == "yuukaa://home") {
            webViews[tabId]?.stopLoading()
        } else {
            webViews[tabId]?.loadUrl(finalUrl)
        }
    }

    fun addTab(url: String = "yuukaa://home", incognito: Boolean = false) {
        val tab = BrowserTab(
            title = if (incognito) "Incognito" else "Beranda",
            url = url,
            incognito = incognito,
        )
        tabs = tabs + tab
        activeIndex = tabs.lastIndex
        addressInput = syncAddressBarText(addressInput, url, isFocused = false)
    }

    fun closeTab(index: Int) {
        if (tabs.size <= 1) {
            navigateTab("yuukaa://home", tabs.first().id)
            return
        }
        val removed = tabs[index]
        webViews.remove(removed.id)?.destroy()
        val nextTabs = tabs.filterIndexed { i, _ -> i != index }
        val nextIndex = activeIndex.coerceIn(0, nextTabs.lastIndex)
        tabs = nextTabs
        activeIndex = nextIndex
        addressInput = syncAddressBarText(addressInput, nextTabs[nextIndex].url, isFocused = false)
    }

    DisposableEffect(Unit) {
        onDispose {
            webViews.values.forEach { it.destroy() }
            webViews.clear()
        }
    }

    BackHandler(enabled = showConsoleSheet || showMenuSheet || showTabsSheet || fullscreenView != null || (webViews[activeTab.id]?.canGoBack() == true)) {
        when {
            fullscreenView != null -> fullscreenView = null
            showConsoleSheet -> showConsoleSheet = false
            showMenuSheet -> showMenuSheet = false
            showTabsSheet -> showTabsSheet = false
            webViews[activeTab.id]?.canGoBack() == true -> webViews[activeTab.id]?.goBack()
        }
    }

    val barComposable: @Composable () -> Unit = {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(MaterialTheme.colorScheme.surface)
                .pointerInput(tabs.size, activeIndex) {
                    var total = 0f
                    detectHorizontalDragGestures(
                        onDragStart = { total = 0f },
                        onHorizontalDrag = { _, drag -> total += drag },
                        onDragEnd = {
                            if (total < -90f && tabs.size > 1) {
                                activeIndex = cycleTabIndex(activeIndex, tabs.size, 1)
                                addressInput = syncAddressBarText(addressInput, tabs[activeIndex].url, isFocused = false)
                            } else if (total > 90f && tabs.size > 1) {
                                activeIndex = cycleTabIndex(activeIndex, tabs.size, -1)
                                addressInput = syncAddressBarText(addressInput, tabs[activeIndex].url, isFocused = false)
                            }
                        },
                    )
                },
        ) {
            if (settings.barPosition != BarPosition.TOP) {
                HorizontalDivider(thickness = 1.dp, color = MaterialTheme.colorScheme.outline)
            }
            Column(modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp)) {
                // Instrument Address Bar (flat, hairline border, 8.dp radius)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(40.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .background(MaterialTheme.colorScheme.surfaceVariant)
                        .border(1.dp, MaterialTheme.colorScheme.outline, RoundedCornerShape(8.dp))
                        .padding(horizontal = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(
                        imageVector = Icons.Rounded.Lock,
                        contentDescription = null,
                        tint = if (activeTab.url.startsWith("https://")) semOk else MaterialTheme.colorScheme.secondary,
                        modifier = Modifier.size(16.dp),
                    )
                    Spacer(Modifier.width(8.dp))
                    Box(modifier = Modifier.weight(1f)) {
                        if (addressInput.isEmpty()) {
                            Text(
                                text = if (activeTab.url == "yuukaa://home") "Cari atau ketik URL" else activeTab.url,
                                color = MaterialTheme.colorScheme.secondary,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                fontSize = 14.sp,
                            )
                        }
                        BasicTextField(
                            value = addressInput,
                            onValueChange = { addressInput = it },
                            singleLine = true,
                            textStyle = TextStyle(color = MaterialTheme.colorScheme.onSurface, fontSize = 14.sp),
                            cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
                            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Go),
                            keyboardActions = KeyboardActions(
                                onGo = {
                                    focusManager.clearFocus()
                                    navigateTab(addressInput)
                                },
                            ),
                            modifier = Modifier
                                .fillMaxWidth()
                                .onFocusChanged { addressFocused = it.isFocused },
                        )
                    }
                    // Quiet mono AdBlock counter
                    Row(
                        modifier = Modifier
                            .clip(RoundedCornerShape(4.dp))
                            .clickable { showMenuSheet = true }
                            .padding(horizontal = 8.dp, vertical = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Box(
                            modifier = Modifier
                                .size(6.dp)
                                .clip(RoundedCornerShape(3.dp))
                                .background(if (activeTab.blockedCount > 0) semOk else MaterialTheme.colorScheme.outlineVariant),
                        )
                        Spacer(Modifier.width(4.dp))
                        Text(
                            text = "${activeTab.blockedCount}",
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            fontFamily = FontFamily.Monospace,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.Medium,
                        )
                    }
                    // Console trigger with quiet error dot
                    val errCount = activeTab.errorCount
                    Row(
                        modifier = Modifier
                            .clip(RoundedCornerShape(4.dp))
                            .clickable { showConsoleSheet = true }
                            .padding(horizontal = 8.dp, vertical = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(
                            Icons.Rounded.Terminal,
                            contentDescription = "Console",
                            tint = if (errCount > 0) semErr else MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.size(16.dp),
                        )
                        if (errCount > 0) {
                            Spacer(Modifier.width(4.dp))
                            Text(
                                text = "$errCount",
                                color = semErr,
                                fontFamily = FontFamily.Monospace,
                                fontSize = 12.sp,
                                fontWeight = FontWeight.Medium,
                            )
                        }
                    }
                }

                Spacer(Modifier.height(4.dp))
                // Thumb-friendly Navigation Row (44.dp touch targets)
                Row(
                    modifier = Modifier.fillMaxWidth().height(44.dp),
                    horizontalArrangement = Arrangement.SpaceEvenly,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    IconButton(onClick = { webViews[activeTab.id]?.goBack() }) {
                        Icon(Icons.AutoMirrored.Rounded.ArrowBack, "Kembali", Modifier.size(20.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    IconButton(onClick = { webViews[activeTab.id]?.goForward() }) {
                        Icon(Icons.AutoMirrored.Rounded.ArrowForward, "Maju", Modifier.size(20.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    IconButton(onClick = { navigateTab("yuukaa://home") }) {
                        Icon(Icons.Rounded.Home, "Beranda", Modifier.size(20.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    IconButton(onClick = {
                        if (activeTab.url == "yuukaa://home") addTab() else webViews[activeTab.id]?.reload()
                    }) {
                        Icon(Icons.Rounded.Refresh, "Muat ulang", Modifier.size(20.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    // Monospace tab counter keycap
                    Box(
                        modifier = Modifier
                            .size(24.dp)
                            .clip(RoundedCornerShape(4.dp))
                            .border(1.5.dp, MaterialTheme.colorScheme.onSurfaceVariant, RoundedCornerShape(4.dp))
                            .clickable { showTabsSheet = true },
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = "${tabs.size}",
                            fontFamily = FontFamily.Monospace,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.Medium,
                            color = MaterialTheme.colorScheme.onSurface,
                        )
                    }
                    IconButton(onClick = { showMenuSheet = true }) {
                        Icon(Icons.Rounded.MoreHoriz, "Menu", Modifier.size(20.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                }
            }
            if (settings.barPosition == BarPosition.TOP) {
                HorizontalDivider(thickness = 1.dp, color = MaterialTheme.colorScheme.outline)
            }
        }
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background)
            .statusBarsPadding()
            .navigationBarsPadding()
            .imePadding(),
    ) {
        Column(modifier = Modifier.fillMaxSize()) {
            AnimatedVisibility(visible = settings.barPosition == BarPosition.TOP && (barVisible || activeTab.url == "yuukaa://home")) {
                barComposable()
            }

            Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
                if (activeTab.url == "yuukaa://home" || activeTab.url == "yuukaa://incognito") {
                    MobileHomeDashboard(
                        tab = activeTab,
                        ruleCount = YuukaaCore.ruleCount(),
                        shortcuts = shortcuts,
                        onOpenUrl = { navigateTab(it) },
                        onOpenConsole = { showConsoleSheet = true },
                        onOpenMenu = { showMenuSheet = true },
                    )
                } else {
                    val currentTabId = activeTab.id
                    key(currentTabId) {
                        MobileWebViewHost(
                            tab = activeTab,
                            settings = settings,
                            webViews = webViews,
                            onTitle = { title -> updateTab(currentTabId) { it.copy(title = title) } },
                            onUrl = { url ->
                                updateTab(currentTabId) { it.copy(url = url) }
                                addressInput = syncAddressBarText(addressInput, url, addressFocused)
                            },
                            onBlocked = { domain, reason ->
                                updateTab(currentTabId) { it.copy(blockedCount = it.blockedCount + 1) }
                                pushLog(currentTabId, ConsoleLevel.BLOCKED, "Blocked $domain ($reason)", "shield")
                            },
                            onConsole = { lvl, msg, src ->
                                pushLog(currentTabId, lvl, msg, src)
                            },
                            onScrollDirection = { show ->
                                if (settings.barPosition == BarPosition.AUTO_HIDE) barVisible = show
                            },
                            onFullscreen = { v -> fullscreenView = v },
                            onDownload = { url, cd, mime ->
                                val rawName = URLUtil.guessFileName(url, cd, mime)
                                val safeName = YuukaaCore.sanitizeFilename(rawName)
                                val req = DownloadManager.Request(Uri.parse(url))
                                    .setTitle(safeName)
                                    .setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED)
                                    .setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, "Yuukaa/$safeName")
                                val dm = context.getSystemService(Context.DOWNLOAD_SERVICE) as DownloadManager
                                dm.enqueue(req)
                                Toast.makeText(context, "Mengunduh: $safeName", Toast.LENGTH_SHORT).show()
                            },
                        )
                    }
                }
            }

            AnimatedVisibility(
                visible = settings.barPosition != BarPosition.TOP && (barVisible || activeTab.url == "yuukaa://home"),
                enter = slideInVertically { it } + fadeIn(),
                exit = slideOutVertically { it } + fadeOut(),
            ) {
                barComposable()
            }
        }

        fullscreenView?.let { v ->
            AndroidView(
                factory = { FrameLayout(it).apply { addView(v, ViewGroup.LayoutParams(-1, -1)) } },
                modifier = Modifier.fillMaxSize().background(Color.Black),
            )
        }
    }

    // Tab Switcher Sheet
    if (showTabsSheet) {
        ModalBottomSheet(onDismissRequest = { showTabsSheet = false }, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
            Column(modifier = Modifier.padding(16.dp).fillMaxHeight(0.65f)) {
                FlowRow(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text(
                        "Tab terbuka (${tabs.size})",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.Medium,
                        maxLines = 1,
                        softWrap = false,
                        modifier = Modifier.align(Alignment.CenterVertically),
                    )
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        TextButton(onClick = { addTab(incognito = true); showTabsSheet = false }) {
                            Icon(Icons.Rounded.VisibilityOff, null, Modifier.size(16.dp))
                            Spacer(Modifier.width(4.dp))
                            Text("Incognito", maxLines = 1, softWrap = false)
                        }
                        Button(onClick = { addTab(); showTabsSheet = false }, shape = RoundedCornerShape(8.dp), colors = mistButtonColors()) {
                            Icon(Icons.Rounded.Add, null, Modifier.size(16.dp))
                            Spacer(Modifier.width(4.dp))
                            Text("Baru", maxLines = 1, softWrap = false)
                        }
                    }
                }
                Spacer(Modifier.height(12.dp))
                LazyVerticalGrid(
                    columns = GridCells.Adaptive(minSize = 152.dp),
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    itemsIndexed(tabs) { idx, t ->
                        val selected = idx == activeIndex
                        Surface(
                            shape = RoundedCornerShape(12.dp),
                            color = MaterialTheme.colorScheme.surfaceVariant,
                            modifier = Modifier
                                .border(1.dp, if (selected) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outline, RoundedCornerShape(12.dp))
                                .clickable {
                                    activeIndex = idx
                                    addressInput = syncAddressBarText(addressInput, t.url, isFocused = false)
                                    showTabsSheet = false
                                },
                        ) {
                            Column(modifier = Modifier.padding(12.dp)) {
                                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                                    Text(
                                        text = if (t.incognito) "Incognito" else "Tab ${idx + 1}",
                                        fontFamily = FontFamily.Monospace,
                                        fontSize = 11.sp,
                                        color = if (selected) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.secondary,
                                    )
                                    Icon(Icons.Rounded.Close, "Tutup", modifier = Modifier.size(16.dp).clickable { closeTab(idx) }, tint = MaterialTheme.colorScheme.secondary)
                                }
                                Spacer(Modifier.height(8.dp))
                                Text(t.title, fontSize = 13.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                Text(t.url, fontFamily = FontFamily.Monospace, fontSize = 11.sp, color = MaterialTheme.colorScheme.secondary, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            }
                        }
                    }
                }
            }
        }
    }

    // Developer Console Sheet
    if (showConsoleSheet) {
        val filtered = filterConsoleLogs(activeTab.consoleLogs, consoleMode, consoleQuery)
        ModalBottomSheet(onDismissRequest = { showConsoleSheet = false }, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
            Column(modifier = Modifier.fillMaxWidth().fillMaxHeight(0.75f).padding(horizontal = 16.dp)) {
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Icon(Icons.Rounded.Terminal, null, tint = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(8.dp))
                        Text("Console", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Medium)
                    }
                    Row {
                        IconButton(onClick = {
                            val cb = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                            cb.setPrimaryClip(ClipData.newPlainText("Yuukaa Console", formatLogsForClipboard(activeTab.consoleLogs)))
                            Toast.makeText(context, "Log disalin", Toast.LENGTH_SHORT).show()
                        }) { Icon(Icons.Rounded.ContentCopy, "Salin log", Modifier.size(18.dp)) }
                        IconButton(onClick = { updateTab(activeTab.id) { it.copy(consoleLogs = emptyList()) } }) {
                            Icon(Icons.Rounded.DeleteOutline, "Bersihkan", Modifier.size(18.dp))
                        }
                    }
                }
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    FilterChip(selected = consoleMode == "all", onClick = { consoleMode = "all" }, label = { Text("All (${activeTab.consoleLogs.size})", maxLines = 1, softWrap = false) })
                    FilterChip(selected = consoleMode == "blocked", onClick = { consoleMode = "blocked" }, label = { Text("Blocked (${activeTab.blockedCount})", maxLines = 1, softWrap = false) })
                    FilterChip(selected = consoleMode == "error", onClick = { consoleMode = "error" }, label = { Text("Err (${activeTab.errorCount})", maxLines = 1, softWrap = false) })
                }
                OutlinedTextField(
                    value = consoleQuery,
                    onValueChange = { consoleQuery = it },
                    placeholder = { Text("Filter log") },
                    singleLine = true,
                    shape = RoundedCornerShape(8.dp),
                    modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp),
                )
                LazyColumn(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(8.dp))
                        .background(MaterialTheme.colorScheme.surface)
                        .border(1.dp, MaterialTheme.colorScheme.outline, RoundedCornerShape(8.dp))
                        .padding(12.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    items(filtered, key = { it.id }) { entry ->
                        ConsoleLogRow(entry)
                    }
                }
                Spacer(Modifier.height(8.dp))
                Row(modifier = Modifier.fillMaxWidth().padding(bottom = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                    OutlinedTextField(
                        value = replInput,
                        onValueChange = { replInput = it },
                        placeholder = { Text("JavaScript di tab aktif") },
                        singleLine = true,
                        shape = RoundedCornerShape(8.dp),
                        modifier = Modifier.weight(1f),
                        textStyle = TextStyle(fontFamily = FontFamily.Monospace, fontSize = 13.sp),
                        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Send),
                        keyboardActions = KeyboardActions(onSend = {
                            val code = replInput.trim()
                            if (code.isNotEmpty()) {
                                val escaped = JSONObject.quote(code)
                                webViews[activeTab.id]?.evaluateJavascript("window.__yuukaaEval ? window.__yuukaaEval($escaped) : eval($escaped)", null)
                                pushLog(activeTab.id, ConsoleLevel.INFO, "> $code", "repl")
                                replInput = ""
                            }
                        }),
                    )
                    Spacer(Modifier.width(8.dp))
                    Button(
                        shape = RoundedCornerShape(8.dp),
                        colors = mistButtonColors(),
                        onClick = {
                            val code = replInput.trim()
                            if (code.isNotEmpty()) {
                                val escaped = JSONObject.quote(code)
                                webViews[activeTab.id]?.evaluateJavascript("window.__yuukaaEval ? window.__yuukaaEval($escaped) : eval($escaped)", null)
                                pushLog(activeTab.id, ConsoleLevel.INFO, "> $code", "repl")
                                replInput = ""
                            }
                        },
                    ) { Text("Run", maxLines = 1, softWrap = false) }
                }
            }
        }
    }

    // Settings Sheet
    if (showMenuSheet) {
        ModalBottomSheet(onDismissRequest = { showMenuSheet = false }, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
            LazyColumn(modifier = Modifier.padding(16.dp).fillMaxHeight(0.75f), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                item {
                    Text("Setelan · v${YuukaaCore.version()}", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Medium)
                    Text("Azis Maulana (Yuukaa Developer)", fontFamily = FontFamily.Monospace, fontSize = 11.sp, color = MaterialTheme.colorScheme.secondary)
                }
                item {
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        OutlinedButton(
                            shape = RoundedCornerShape(8.dp),
                            onClick = {
                                updateTab(activeTab.id) { it.copy(desktopSite = !it.desktopSite) }
                                showMenuSheet = false
                            },
                        ) {
                            Icon(Icons.Rounded.DesktopWindows, null, Modifier.size(16.dp))
                            Spacer(Modifier.width(4.dp))
                            Text(if (activeTab.desktopSite) "Situs mobile" else "Situs desktop", maxLines = 1, softWrap = false)
                        }
                        OutlinedButton(
                            shape = RoundedCornerShape(8.dp),
                            onClick = { showMenuSheet = false; showConsoleSheet = true },
                        ) {
                            Icon(Icons.Rounded.Terminal, null, Modifier.size(16.dp))
                            Spacer(Modifier.width(4.dp))
                            Text("Console", maxLines = 1, softWrap = false)
                        }
                    }
                }
                item {
                    Text("Posisi bar", fontSize = 12.sp, color = MaterialTheme.colorScheme.secondary)
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        BarPosition.entries.forEach { pos ->
                            FilterChip(
                                selected = settings.barPosition == pos,
                                onClick = { onSettingsChange(settings.copy(barPosition = pos)); barVisible = true },
                                label = { Text(pos.label, maxLines = 1, softWrap = false) },
                            )
                        }
                    }
                }
                item {
                    Text("Mode tema", fontSize = 12.sp, color = MaterialTheme.colorScheme.secondary)
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        ThemePreference.entries.forEach { mode ->
                            FilterChip(
                                selected = settings.themeMode == mode,
                                onClick = { onSettingsChange(settings.copy(themeMode = mode)) },
                                label = { Text(mode.label, maxLines = 1, softWrap = false) },
                            )
                        }
                    }
                }
                item {
                    Text("Aksen", fontSize = 12.sp, color = MaterialTheme.colorScheme.secondary)
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        AccentOption.entries.forEach { a ->
                            FilterChip(
                                selected = settings.accentOption == a,
                                onClick = { onSettingsChange(settings.copy(accentOption = a)) },
                                label = { Text(a.label, maxLines = 1, softWrap = false) },
                            )
                        }
                    }
                }
                item {
                    HorizontalDivider(color = MaterialTheme.colorScheme.outline)
                    SettingSwitch("AdBlock (${YuukaaCore.ruleCount()} filter)", settings.adBlockEnabled) {
                        YuukaaCore.setAdBlockEnabled(it)
                        onSettingsChange(settings.copy(adBlockEnabled = it))
                    }
                    if (activeHost.isNotBlank()) {
                        val allowed = YuukaaCore.isAllowlisted(activeHost)
                        OutlinedButton(
                            shape = RoundedCornerShape(8.dp),
                            onClick = {
                                YuukaaCore.toggleAllowlist(activeHost)
                                webViews[activeTab.id]?.reload()
                            },
                        ) {
                            Text(
                                if (allowed) "Aktifkan AdBlock di $activeHost" else "Allowlist $activeHost",
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                    SettingSwitch("Hapus parameter pelacak URL", settings.stripTrackingParams) {
                        onSettingsChange(settings.copy(stripTrackingParams = it))
                    }
                    SettingSwitch("Material You (Android 12+)", settings.dynamicMaterialYou) {
                        onSettingsChange(settings.copy(dynamicMaterialYou = it))
                    }
                }
                item {
                    Surface(
                        shape = RoundedCornerShape(12.dp),
                        color = MaterialTheme.colorScheme.surfaceVariant,
                        modifier = Modifier.fillMaxWidth().border(1.dp, MaterialTheme.colorScheme.outline, RoundedCornerShape(12.dp)),
                    ) {
                        Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Icon(Icons.Rounded.Dns, null, tint = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.size(16.dp))
                                Spacer(Modifier.width(8.dp))
                                Text("DNS / Private DNS", fontSize = 13.sp, fontWeight = FontWeight.Medium)
                            }
                            Text(dohStatus, fontSize = 12.sp, color = MaterialTheme.colorScheme.secondary)
                            FlowRow(
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                                verticalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                Button(
                                    shape = RoundedCornerShape(8.dp),
                                    colors = mistButtonColors(),
                                    onClick = {
                                        dohStatus = "Menguji DoH"
                                        scope.launch {
                                            val res = withContext(Dispatchers.IO) { YuukaaCore.testDoh(settings.dohProvider, settings.customDohUrl) }
                                            dohStatus = try { JSONObject(res).optString("message", res) } catch (_: Exception) { res }
                                        }
                                    },
                                ) { Text("Uji DoH", maxLines = 1, softWrap = false) }
                                OutlinedButton(
                                    shape = RoundedCornerShape(8.dp),
                                    onClick = {
                                        try {
                                            context.startActivity(Intent(Settings.ACTION_WIRELESS_SETTINGS))
                                        } catch (_: Exception) {
                                            Toast.makeText(context, "Buka Settings → Private DNS", Toast.LENGTH_SHORT).show()
                                        }
                                    },
                                ) { Text("Private DNS OS", maxLines = 1, softWrap = false) }
                            }
                        }
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun MobileHomeDashboard(
    tab: BrowserTab,
    ruleCount: Int,
    shortcuts: List<com.yuukaa.browser.core.ShortcutItem>,
    onOpenUrl: (String) -> Unit,
    onOpenConsole: () -> Unit,
    onOpenMenu: () -> Unit,
) {
    val timeStr = remember { SimpleDateFormat("HH:mm", Locale.US).format(Date()) }
    val dateStr = remember { SimpleDateFormat("EEE, dd MMM", Locale.US).format(Date()) }
    val ok = okColor()

    Column(
        modifier = Modifier.fillMaxSize().padding(horizontal = 20.dp, vertical = 24.dp),
        verticalArrangement = Arrangement.spacedBy(20.dp),
    ) {
        Spacer(Modifier.height(16.dp))
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(
                text = timeStr,
                fontSize = 48.sp,
                fontWeight = FontWeight.Normal,
                letterSpacing = 0.2.sp,
                color = MaterialTheme.colorScheme.onBackground,
            )
            Text(
                text = if (tab.incognito) "Incognito · $dateStr" else "Yuukaa Browser · $dateStr",
                fontFamily = FontFamily.Monospace,
                fontSize = 12.sp,
                color = MaterialTheme.colorScheme.secondary,
            )
        }

        Surface(
            shape = RoundedCornerShape(16.dp),
            color = MaterialTheme.colorScheme.surface,
            modifier = Modifier.fillMaxWidth().border(1.dp, MaterialTheme.colorScheme.outline, RoundedCornerShape(16.dp)),
        ) {
            Column {
                // Subtle top keyboard-key inner highlight
                Box(modifier = Modifier.fillMaxWidth().height(1.dp).background(Color.White.copy(alpha = 0.06f)))
                FlowRow(
                    modifier = Modifier.fillMaxWidth().padding(20.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Column(
                        modifier = Modifier.align(Alignment.CenterVertically),
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        Text(
                            text = "${tab.blockedCount} diblokir",
                            fontFamily = FontFamily.Monospace,
                            fontSize = 16.sp,
                            fontWeight = FontWeight.Medium,
                            color = if (tab.blockedCount > 0) ok else MaterialTheme.colorScheme.onSurface,
                        )
                        Text(
                            text = "${if (ruleCount > 0) ruleCount else 89735} filter lokal",
                            fontFamily = FontFamily.Monospace,
                            fontSize = 12.sp,
                            color = MaterialTheme.colorScheme.secondary,
                        )
                    }
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        OutlinedButton(onClick = onOpenConsole, shape = RoundedCornerShape(8.dp)) {
                            Text("Console", maxLines = 1, softWrap = false)
                        }
                        Button(onClick = onOpenMenu, shape = RoundedCornerShape(8.dp), colors = mistButtonColors()) {
                            Text("Setelan", maxLines = 1, softWrap = false)
                        }
                    }
                }
            }
        }

        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text("Pintasan", fontFamily = FontFamily.Monospace, fontSize = 11.sp, color = MaterialTheme.colorScheme.secondary)
            LazyVerticalGrid(
                columns = GridCells.Fixed(2),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
                modifier = Modifier.fillMaxWidth(),
            ) {
                itemsIndexed(shortcuts) { _, sc ->
                    Surface(
                        shape = RoundedCornerShape(12.dp),
                        color = MaterialTheme.colorScheme.surface,
                        modifier = Modifier
                            .border(1.dp, MaterialTheme.colorScheme.outline, RoundedCornerShape(12.dp))
                            .clickable { onOpenUrl(sc.url) },
                    ) {
                        Row(
                            modifier = Modifier.padding(12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(32.dp)
                                    .clip(CircleShape)
                                    .background(MaterialTheme.colorScheme.surfaceVariant)
                                    .border(1.dp, MaterialTheme.colorScheme.outline, CircleShape),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(
                                    text = sc.title.take(1),
                                    fontFamily = FontFamily.Monospace,
                                    fontSize = 13.sp,
                                    fontWeight = FontWeight.Medium,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                            Text(sc.title, fontSize = 13.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                    }
                }
            }
        }
        Spacer(Modifier.weight(1f))
        Text(
            text = "v${YuukaaCore.version()} | Android | Rust core | ${if (ruleCount > 0) ruleCount else 89735} filter",
            fontFamily = FontFamily.Monospace,
            fontSize = 11.sp,
            color = MaterialTheme.colorScheme.secondary,
            modifier = Modifier.align(Alignment.CenterHorizontally),
        )
    }
}

@Composable
private fun ConsoleLogRow(entry: ConsoleEntry) {
    val color = when (entry.level) {
        ConsoleLevel.ERROR -> errColor()
        ConsoleLevel.WARN -> warnColor()
        ConsoleLevel.BLOCKED -> okColor()
        ConsoleLevel.INFO -> infoColor()
        else -> MaterialTheme.colorScheme.onSurfaceVariant
    }
    Row(modifier = Modifier.fillMaxWidth().padding(vertical = 2.dp)) {
        Text("${entry.timestamp} ", color = MaterialTheme.colorScheme.secondary, fontFamily = FontFamily.Monospace, fontSize = 11.sp)
        Text("${entry.level.tag} ", color = color, fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Medium, fontSize = 11.sp)
        Text(entry.message, color = color, fontFamily = FontFamily.Monospace, fontSize = 11.sp)
    }
}

@Composable
private fun SettingSwitch(label: String, checked: Boolean, onChange: (Boolean) -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, modifier = Modifier.weight(1f), fontSize = 13.sp)
        Switch(checked = checked, onCheckedChange = onChange)
    }
}

@SuppressLint("SetJavaScriptEnabled")
@Composable
private fun MobileWebViewHost(
    tab: BrowserTab,
    settings: BrowserSettings,
    webViews: MutableMap<String, WebView>,
    onTitle: (String) -> Unit,
    onUrl: (String) -> Unit,
    onBlocked: (String, String) -> Unit,
    onConsole: (ConsoleLevel, String, String) -> Unit,
    onScrollDirection: (Boolean) -> Unit,
    onFullscreen: (View?) -> Unit,
    onDownload: (String, String?, String?) -> Unit,
) {
    val context = LocalContext.current
    val currentTabUrl by rememberUpdatedState(tab.url)
    val currentSettings by rememberUpdatedState(settings)
    val currentOnTitle by rememberUpdatedState(onTitle)
    val currentOnUrl by rememberUpdatedState(onUrl)
    val currentOnBlocked by rememberUpdatedState(onBlocked)
    val currentOnConsole by rememberUpdatedState(onConsole)
    val currentOnScrollDirection by rememberUpdatedState(onScrollDirection)
    val currentOnFullscreen by rememberUpdatedState(onFullscreen)
    val currentOnDownload by rememberUpdatedState(onDownload)
    var appliedDesktopSite by remember(tab.id) { mutableStateOf<Boolean?>(null) }

    AndroidView(
        modifier = Modifier.fillMaxSize(),
        factory = {
            val wv = webViews.getOrPut(tab.id) {
                WebView(context).apply {
                    this.settings.javaScriptEnabled = true
                    this.settings.domStorageEnabled = true
                    this.settings.cacheMode = if (tab.incognito) WebSettings.LOAD_NO_CACHE else WebSettings.LOAD_DEFAULT
                    this.settings.setSupportZoom(true)
                    this.settings.builtInZoomControls = true
                    this.settings.displayZoomControls = false
                    this.settings.mixedContentMode = WebSettings.MIXED_CONTENT_COMPATIBILITY_MODE
                    if (tab.desktopSite) this.settings.userAgentString = DESKTOP_USER_AGENT
                    CookieManager.getInstance().setAcceptThirdPartyCookies(this, false)

                    addJavascriptInterface(
                        object {
                            @JavascriptInterface
                            fun postMessage(raw: String) {
                                post {
                                    try {
                                        val obj = JSONObject(raw)
                                        if (obj.optString("type") == "console") {
                                            currentOnConsole(
                                                ConsoleLevel.fromLossy(obj.optString("level", "log")),
                                                obj.optString("message", ""),
                                                obj.optString("source", "page"),
                                            )
                                        }
                                    } catch (_: Exception) {}
                                }
                            }
                        },
                        "YuukaaBridge",
                    )

                    setOnScrollChangeListener { _, _, scrollY, _, oldScrollY ->
                        if (scrollY - oldScrollY > 18) currentOnScrollDirection(false)
                        else if (oldScrollY - scrollY > 18) currentOnScrollDirection(true)
                    }

                    setDownloadListener { url, _, contentDisposition, mimeType, _ ->
                        currentOnDownload(url, contentDisposition, mimeType)
                    }

                    webViewClient = object : WebViewClient() {
                        override fun shouldInterceptRequest(view: WebView?, request: WebResourceRequest?): WebResourceResponse? {
                            val reqUrl = request?.url?.toString() ?: return null
                            if (currentSettings.adBlockEnabled) {
                                val blkJson = YuukaaCore.checkBlock(reqUrl, currentTabUrl)
                                if (blkJson != null) {
                                    try {
                                        val obj = JSONObject(blkJson)
                                        val dom = obj.optString("domain", reqUrl)
                                        val reason = obj.optString("reason", "filter")
                                        post { currentOnBlocked(dom, reason) }
                                    } catch (_: Exception) {}
                                    return WebResourceResponse("text/plain", "utf-8", 403, "Blocked by Yuukaa Shield", emptyMap(), ByteArrayInputStream(ByteArray(0)))
                                }
                            }
                            return super.shouldInterceptRequest(view, request)
                        }

                        override fun onPageStarted(view: WebView?, url: String?, favicon: Bitmap?) {
                            super.onPageStarted(view, url, favicon)
                            if (!url.isNullOrBlank() && url != "about:blank" && url != currentTabUrl) {
                                currentOnUrl(url)
                            }
                        }

                        override fun doUpdateVisitedHistory(view: WebView?, url: String?, isReload: Boolean) {
                            super.doUpdateVisitedHistory(view, url, isReload)
                            if (!url.isNullOrBlank() && url != "about:blank" && url != currentTabUrl) {
                                currentOnUrl(url)
                            }
                        }

                        override fun onPageFinished(view: WebView?, url: String?) {
                            super.onPageFinished(view, url)
                            if (!url.isNullOrBlank() && url != "about:blank" && url != currentTabUrl) {
                                currentOnUrl(url)
                            }
                            val js = buildString {
                                append(YuukaaCore.consoleBridgeJs()).append('\n')
                                if (currentSettings.cosmeticEnabled) append(YuukaaCore.cosmeticJs()).append('\n')
                                append(YuukaaCore.privacyShieldJs())
                            }
                            if (js.isNotBlank()) view?.evaluateJavascript(js, null)
                        }
                    }

                    webChromeClient = object : WebChromeClient() {
                        override fun onReceivedTitle(view: WebView?, title: String?) {
                            title?.let(currentOnTitle)
                        }

                        override fun onConsoleMessage(msg: ConsoleMessage?): Boolean {
                            msg?.let {
                                currentOnConsole(ConsoleLevel.fromLossy(it.messageLevel().name), it.message(), it.sourceId() ?: "page")
                            }
                            return true
                        }

                        override fun onShowCustomView(view: View?, callback: CustomViewCallback?) {
                            currentOnFullscreen(view)
                        }

                        override fun onHideCustomView() {
                            currentOnFullscreen(null)
                        }
                    }

                    loadUrl(currentTabUrl)
                }
            }
            // Detach before re-attaching cached WebView when Compose swaps AndroidView instances across tabs.
            (wv.parent as? ViewGroup)?.removeView(wv)
            wv
        },
        update = { wv ->
            // Do not call wv.loadUrl here: recompositions during ad-block or redirect would restart in-flight page loads.
            if (appliedDesktopSite != tab.desktopSite) {
                wv.settings.userAgentString = if (tab.desktopSite) DESKTOP_USER_AGENT else null
                if (appliedDesktopSite != null) wv.reload()
                appliedDesktopSite = tab.desktopSite
            }
        },
    )
}
