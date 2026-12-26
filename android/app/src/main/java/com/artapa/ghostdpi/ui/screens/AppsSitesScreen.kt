package com.artapa.ghostdpi.ui.screens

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
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.AccountBalance
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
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
import com.artapa.ghostdpi.model.GhostCatalog
import com.artapa.ghostdpi.model.GhostConfig
import com.artapa.ghostdpi.ui.components.EmeraldPrimaryButton
import com.artapa.ghostdpi.ui.components.FilterPill
import com.artapa.ghostdpi.ui.components.ObsidianCard
import com.artapa.ghostdpi.ui.components.ObsidianTextField
import com.artapa.ghostdpi.ui.components.QuietActionButton
import com.artapa.ghostdpi.ui.components.StatusPill
import com.artapa.ghostdpi.ui.theme.GhostColors
import com.artapa.ghostdpi.util.InstalledAppItem

@Composable
fun AppsSitesScreen(
    config: GhostConfig,
    installedApps: List<InstalledAppItem>,
    contentPadding: PaddingValues,
    onToggleExcludedPackage: (String, Boolean) -> Unit,
    onExcludeTurkishBanks: () -> Unit,
    onSetListMode: (String) -> Unit,
    onAddDomain: (String) -> Unit,
    onRemoveDomain: (String) -> Unit,
    onAddTurkishBankDomains: () -> Unit,
) {
    val isTr = config.lang != "en"
    var subTab by remember { mutableStateOf("apps") }
    var appQuery by remember { mutableStateOf("") }
    var domainInput by remember { mutableStateOf("") }

    val excludedSet = remember(config.excludedPackages) { config.excludedPackages.toSet() }
    val filteredApps = remember(installedApps, appQuery) {
        val q = appQuery.trim().lowercase()
        if (q.isEmpty()) installedApps
        else installedApps.filter {
            it.label.lowercase().contains(q) || it.packageName.lowercase().contains(q)
        }
    }
    val activeDomains = if (config.listMode == "include") config.includeDomains else config.excludeDomains

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = contentPadding,
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item {
            Column {
                Text(
                    text = if (isTr) "Uygulamalar ve Siteler" else "Apps and Sites",
                    style = MaterialTheme.typography.headlineSmall,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    text = if (isTr) {
                        "Banka veya e-Devlet uygulamalarını koruma dışında bırak ya da site listelerini yönet."
                    } else {
                        "Exclude banking apps from the local tunnel or customize per-domain rules."
                    },
                    style = MaterialTheme.typography.bodySmall,
                    color = GhostColors.TextSubtitle,
                )
                Spacer(Modifier.height(12.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    FilterPill(
                        text = if (isTr) "Uygulamalar (${excludedSet.size})" else "Apps (${excludedSet.size})",
                        selected = subTab == "apps",
                        onClick = { subTab = "apps" },
                    )
                    FilterPill(
                        text = if (isTr) "Site Listeleri (${activeDomains.size})" else "Domain Lists (${activeDomains.size})",
                        selected = subTab == "sites",
                        onClick = { subTab = "sites" },
                    )
                }
            }
        }

        if (subTab == "apps") {
            item {
                ObsidianCard {
                    Text(
                        text = if (isTr) "Bankacılık ve e-Devlet Koruması" else "Banking and Gov Pack",
                        style = MaterialTheme.typography.titleSmall,
                    )
                    Spacer(Modifier.height(4.dp))
                    Text(
                        text = if (isTr) {
                            "Bazı banka uygulamaları yerel VPN görünce uyarı verebilir. Tek tıkla yüklü Türk bankaları ve e-Devlet'i hariç tut."
                        } else {
                            "Some banking apps alert on local VPN interfaces. Exclude installed Turkish banks and e-Devlet in one tap."
                        },
                        style = MaterialTheme.typography.bodySmall,
                        color = GhostColors.TextSecondary,
                    )
                    Spacer(Modifier.height(10.dp))
                    QuietActionButton(
                        text = if (isTr) "Türk Bankaları ve e-Devlet'i Hariç Tut" else "Exclude Turkish Banks and e-Devlet",
                        icon = Icons.Rounded.AccountBalance,
                        onClick = onExcludeTurkishBanks,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }

            item {
                ObsidianTextField(
                    value = appQuery,
                    onValueChange = { appQuery = it },
                    placeholder = if (isTr) "Uygulama ara..." else "Search installed apps...",
                    modifier = Modifier.fillMaxWidth(),
                )
            }

            items(filteredApps, key = { it.packageName }) { app ->
                val isExcluded = excludedSet.contains(app.packageName)
                ObsidianCard(highlighted = isExcluded) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Column(modifier = Modifier.weight(1f).padding(end = 10.dp)) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                Text(
                                    text = app.label,
                                    style = MaterialTheme.typography.titleSmall,
                                    color = GhostColors.TextPrimary,
                                )
                                if (app.isTurkishBankOrGov) {
                                    StatusPill(
                                        text = if (isTr) "Banka / Kamu" else "Bank / Gov",
                                        tone = "warning",
                                    )
                                }
                            }
                            Spacer(Modifier.height(2.dp))
                            Text(
                                text = app.packageName,
                                fontFamily = FontFamily.Monospace,
                                fontSize = 11.sp,
                                color = GhostColors.TextMuted,
                            )
                        }
                        Switch(
                            checked = isExcluded,
                            onCheckedChange = { checked ->
                                onToggleExcludedPackage(app.packageName, checked)
                            },
                            colors = SwitchDefaults.colors(
                                checkedThumbColor = GhostColors.OnAccent,
                                checkedTrackColor = GhostColors.Emerald2,
                                uncheckedThumbColor = GhostColors.TextSecondary,
                                uncheckedTrackColor = GhostColors.WellBg,
                                uncheckedBorderColor = GhostColors.HairlineStrong,
                            ),
                        )
                    }
                }
            }
        } else {
            item {
                ObsidianCard {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        FilterPill(
                            text = if (isTr) "Hariç Tut (Önerilen)" else "Exclude (Default)",
                            selected = config.listMode != "include",
                            onClick = { onSetListMode("exclude") },
                        )
                        FilterPill(
                            text = if (isTr) "Yalnızca Listeyi Koru" else "Include Only",
                            selected = config.listMode == "include",
                            onClick = { onSetListMode("include") },
                        )
                    }
                    Spacer(Modifier.height(10.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        ObsidianTextField(
                            value = domainInput,
                            onValueChange = { domainInput = it },
                            placeholder = "example.com",
                            mono = true,
                            modifier = Modifier.weight(1f),
                        )
                        EmeraldPrimaryButton(
                            text = if (isTr) "Ekle" else "Add",
                            icon = Icons.Rounded.Add,
                            enabled = domainInput.isNotBlank(),
                            onClick = {
                                onAddDomain(domainInput)
                                domainInput = ""
                            },
                        )
                    }
                    if (config.listMode != "include") {
                        Spacer(Modifier.height(10.dp))
                        QuietActionButton(
                            text = if (isTr) "Türk Banka Alan Adlarını Ekle (${GhostCatalog.TURKISH_BANK_DOMAINS.size})"
                            else "Add Turkish Bank Domains (${GhostCatalog.TURKISH_BANK_DOMAINS.size})",
                            onClick = onAddTurkishBankDomains,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
            }

            if (activeDomains.isEmpty()) {
                item {
                    ObsidianCard {
                        Text(
                            text = if (isTr) {
                                "Henüz alan adı eklenmedi."
                            } else {
                                "No domains added yet."
                            },
                            style = MaterialTheme.typography.bodyMedium,
                            color = GhostColors.TextMuted,
                        )
                    }
                }
            } else {
                items(activeDomains, key = { it }) { domain ->
                    ObsidianCard {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Text(
                                text = domain,
                                fontFamily = FontFamily.Monospace,
                                fontSize = 13.sp,
                                color = GhostColors.TextPrimary,
                            )
                            IconButton(onClick = { onRemoveDomain(domain) }) {
                                Icon(
                                    imageVector = Icons.Rounded.DeleteOutline,
                                    contentDescription = "Remove",
                                    tint = GhostColors.Danger,
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}
