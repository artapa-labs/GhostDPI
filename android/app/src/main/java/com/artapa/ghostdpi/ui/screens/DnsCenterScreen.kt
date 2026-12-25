package com.artapa.ghostdpi.ui.screens

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Speed
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.artapa.ghostdpi.model.DnsBenchResult
import com.artapa.ghostdpi.model.DnsProviderItem
import com.artapa.ghostdpi.model.GhostCatalog
import com.artapa.ghostdpi.model.GhostConfig
import com.artapa.ghostdpi.ui.components.EmeraldPrimaryButton
import com.artapa.ghostdpi.ui.components.FilterPill
import com.artapa.ghostdpi.ui.components.ObsidianCard
import com.artapa.ghostdpi.ui.components.ObsidianTextField
import com.artapa.ghostdpi.ui.components.QuietActionButton
import com.artapa.ghostdpi.ui.components.StatusPill
import com.artapa.ghostdpi.ui.components.ToggleSettingRow
import com.artapa.ghostdpi.ui.theme.GhostColors

@Composable
fun DnsCenterScreen(
    config: GhostConfig,
    providers: List<DnsProviderItem>,
    benchMap: Map<String, DnsBenchResult>,
    racing: Boolean,
    onToggleDns: (Boolean) -> Unit,
    onSelectProvider: (String) -> Unit,
    onSaveCustomDoh: (String, String) -> Unit,
    onStartRace: () -> Unit,
) {
    val isTr = config.lang != "en"
    var category by remember { mutableStateOf("all") }
    var sortMode by remember { mutableStateOf("default") }
    var search by remember { mutableStateOf("") }
    var customUrl by remember(config.dnsUrl) { mutableStateOf(config.dnsUrl) }
    var customBootstrap by remember(config.dnsBootstrap) { mutableStateOf(config.dnsBootstrap) }

    val visibleProviders = remember(providers, category, search, sortMode, isTr, benchMap) {
        GhostCatalog.filterAndSortProviders(providers, category, search, sortMode, isTr, benchMap)
    }

    val categories = listOf(
        "all" to if (isTr) "Tümü" else "All",
        "speed" to if (isTr) "Hız" else "Speed",
        "privacy" to if (isTr) "Gizlilik" else "Privacy",
        "adblock" to if (isTr) "Reklam Engeli" else "Ad Block",
        "security" to if (isTr) "Güvenlik" else "Security",
        "family" to if (isTr) "Aile" else "Family",
        "custom" to if (isTr) "Özel DoH" else "Custom DoH",
    )

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(horizontal = 18.dp, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item {
            Column {
                Text(
                    text = if (isTr) "DNS Merkezi" else "DNS Center",
                    style = MaterialTheme.typography.headlineSmall,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    text = if (isTr) {
                        "23 doğrulanmış şifreli DNS (DoH) sunucusu arasından seç veya hız yarışıyla en hızlısını bul."
                    } else {
                        "Pick from 23 verified encrypted DNS (DoH) providers or run a live speed race."
                    },
                    style = MaterialTheme.typography.bodySmall,
                    color = GhostColors.TextSecondary,
                )
            }
        }

        item {
            ObsidianCard {
                ToggleSettingRow(
                    title = if (isTr) "Şifreli DNS (DoH)" else "Encrypted DNS (DoH)",
                    subtitle = if (isTr) {
                        "İnternet sağlayıcının DNS engellerini ve izlemesini aşar."
                    } else {
                        "Bypasses ISP DNS blocks and snooping over HTTPS."
                    },
                    checked = config.dnsEnabled,
                    onCheckedChange = onToggleDns,
                )
            }
        }

        item {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                categories.forEach { (id, label) ->
                    FilterPill(
                        text = label,
                        selected = category == id,
                        onClick = { category = id },
                    )
                }
            }
        }

        if (category != "custom") {
            item {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        ObsidianTextField(
                            value = search,
                            onValueChange = { search = it },
                            placeholder = if (isTr) "DNS ara (Cloudflare, 9.9.9.9...)" else "Search DNS...",
                            modifier = Modifier.weight(1f),
                        )
                        EmeraldPrimaryButton(
                            text = if (racing) {
                                if (isTr) "Ölçülüyor..." else "Racing..."
                            } else {
                                if (isTr) "Yarıştır" else "Race"
                            },
                            icon = if (racing) null else Icons.Rounded.Speed,
                            loading = racing,
                            onClick = onStartRace,
                        )
                    }

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        FilterPill(
                            text = if (isTr) "En Hızlı" else "Fastest",
                            selected = sortMode == "fastest",
                            onClick = {
                                sortMode = "fastest"
                                if (benchMap.isEmpty() && !racing) onStartRace()
                            },
                        )
                        FilterPill(
                            text = if (isTr) "Varsayılan" else "Default",
                            selected = sortMode == "default",
                            onClick = { sortMode = "default" },
                        )
                        FilterPill(
                            text = "A-Z",
                            selected = sortMode == "name",
                            onClick = { sortMode = "name" },
                        )
                    }

                    if (benchMap.isNotEmpty()) {
                        val okCount = benchMap.values.count { it.ok }
                        val fastest = benchMap.values.filter { it.ok }.minByOrNull { it.dohMs }
                        if (fastest != null) {
                            val fastestName = GhostCatalog.findProvider(fastest.id).name
                            Text(
                                text = if (isTr) {
                                    "$okCount/${providers.size} sunucu yanıt verdi · En hızlı: $fastestName (${fastest.dohMs} ms)."
                                } else {
                                    "$okCount/${providers.size} responded · Fastest: $fastestName (${fastest.dohMs} ms)."
                                },
                                style = MaterialTheme.typography.bodySmall,
                                color = GhostColors.Positive,
                            )
                        }
                    }
                }
            }

            items(visibleProviders, key = { it.id }) { provider ->
                val isSelected = config.dnsEnabled && config.dnsUrl.isBlank() && config.dnsProfile == provider.id
                val bench = benchMap[provider.id]
                ObsidianCard(
                    highlighted = isSelected,
                    onClick = { onSelectProvider(provider.id) },
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f).padding(end = 10.dp)) {
                            Text(
                                text = provider.name,
                                style = MaterialTheme.typography.titleSmall,
                                color = GhostColors.TextPrimary,
                            )
                            Spacer(Modifier.height(2.dp))
                            Text(
                                text = provider.desc(isTr),
                                style = MaterialTheme.typography.bodySmall,
                                color = GhostColors.TextSecondary,
                            )
                            Spacer(Modifier.height(4.dp))
                            Text(
                                text = "https://${provider.host}${provider.path}",
                                fontFamily = FontFamily.Monospace,
                                fontSize = 11.sp,
                                color = GhostColors.TextMuted,
                            )
                        }
                        Column(
                            horizontalAlignment = Alignment.End,
                            verticalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            if (bench != null) {
                                StatusPill(
                                    text = if (bench.ok) "${bench.dohMs} ms" else if (isTr) "Yanıt Yok" else "Offline",
                                    tone = if (bench.ok) "positive" else "danger",
                                )
                            }
                            if (isSelected) {
                                StatusPill(
                                    text = if (isTr) "Aktif" else "Active",
                                    tone = "positive",
                                )
                            }
                        }
                    }
                }
            }
        } else {
            item {
                ObsidianCard(highlighted = config.dnsUrl.isNotBlank()) {
                    Text(
                        text = if (isTr) "Özel DoH Sunucusu" else "Custom DoH Endpoint",
                        style = MaterialTheme.typography.titleMedium,
                    )
                    Spacer(Modifier.height(6.dp))
                    Text(
                        text = if (isTr) {
                            "Kişisel NextDNS, Control D veya kendi DoH adresini gir. Alan adı tabanlı adresler için isteğe bağlı IPv4 bootstrap adresi de yazabilirsin."
                        } else {
                            "Enter your personal NextDNS, Control D, or self-hosted DoH URL plus an optional IPv4 bootstrap address."
                        },
                        style = MaterialTheme.typography.bodySmall,
                        color = GhostColors.TextSecondary,
                    )
                    Spacer(Modifier.height(12.dp))
                    ObsidianTextField(
                        value = customUrl,
                        onValueChange = { customUrl = it },
                        placeholder = "https://dns.nextdns.io/a1b2c3",
                        mono = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Spacer(Modifier.height(8.dp))
                    ObsidianTextField(
                        value = customBootstrap,
                        onValueChange = { customBootstrap = it },
                        placeholder = if (isTr) "Bootstrap IPv4 (örnek: 45.90.28.0)" else "Bootstrap IPv4 (e.g. 45.90.28.0)",
                        mono = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Spacer(Modifier.height(12.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        EmeraldPrimaryButton(
                            text = if (isTr) "Kaydet ve Kullan" else "Save and Use",
                            onClick = { onSaveCustomDoh(customUrl.trim(), customBootstrap.trim()) },
                            enabled = customUrl.trim().startsWith("https://"),
                            modifier = Modifier.weight(1f),
                        )
                        if (config.dnsUrl.isNotBlank()) {
                            QuietActionButton(
                                text = if (isTr) "Temizle" else "Clear",
                                onClick = {
                                    customUrl = ""
                                    customBootstrap = ""
                                    onSaveCustomDoh("", "")
                                },
                            )
                        }
                    }
                }
            }
        }
    }
}
