package com.yuukaa.browser

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import com.yuukaa.browser.core.BrowserSettings
import com.yuukaa.browser.ui.BrowserScreen
import com.yuukaa.browser.ui.YuukaaTheme

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val initialUrl = intent?.dataString

        setContent {
            var settings by remember { mutableStateOf(BrowserSettings()) }
            YuukaaTheme(
                themeMode = settings.themeMode,
                accent = settings.accentOption,
                dynamicMaterialYou = settings.dynamicMaterialYou,
            ) {
                BrowserScreen(
                    settings = settings,
                    onSettingsChange = { settings = it },
                    initialUrl = initialUrl,
                )
            }
        }
    }
}
