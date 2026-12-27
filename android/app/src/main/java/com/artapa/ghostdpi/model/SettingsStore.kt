package com.artapa.ghostdpi.model

import android.content.Context
import org.json.JSONArray
import java.io.File

/**
 * Atomic file-based store shared safely between the UI process and the isolated `:vpn` process.
 */
object SettingsStore {
    private const val CONFIG_FILE = "ghostdpi_config.json"
    private const val RUNTIME_FILE = "ghostdpi_runtime.json"
    private const val LOGS_FILE = "ghostdpi_logs.json"
    private const val SPEEDTEST_FILE = "ghostdpi_speedtest.json"

    private fun writeAtomic(file: File, content: String) {
        val tmp = File(file.parentFile, "${file.name}.tmp")
        tmp.writeText(content, Charsets.UTF_8)
        if (!tmp.renameTo(file)) {
            file.writeText(content, Charsets.UTF_8)
            tmp.delete()
        }
    }

    fun loadConfig(context: Context): GhostConfig {
        val file = File(context.filesDir, CONFIG_FILE)
        if (!file.exists()) return GhostConfig()
        return runCatching { GhostConfig.fromJson(file.readText(Charsets.UTF_8)) }
            .getOrElse { GhostConfig() }
    }

    fun saveConfig(context: Context, config: GhostConfig) {
        val file = File(context.filesDir, CONFIG_FILE)
        runCatching { writeAtomic(file, config.toJson()) }
    }

    fun loadRuntime(context: Context): RuntimeState {
        val file = File(context.filesDir, RUNTIME_FILE)
        if (!file.exists()) return RuntimeState()
        return runCatching { RuntimeState.fromJson(file.readText(Charsets.UTF_8)) }
            .getOrElse { RuntimeState() }
    }

    fun saveRuntime(context: Context, state: RuntimeState) {
        val file = File(context.filesDir, RUNTIME_FILE)
        runCatching { writeAtomic(file, state.toJson()) }
    }

    fun loadLogs(context: Context): List<String> {
        val file = File(context.filesDir, LOGS_FILE)
        if (!file.exists()) return emptyList()
        return runCatching {
            val arr = JSONArray(file.readText(Charsets.UTF_8))
            List(arr.length()) { idx -> arr.optString(idx) }
        }.getOrElse { emptyList() }
    }

    fun saveLogs(context: Context, logsJson: String) {
        val file = File(context.filesDir, LOGS_FILE)
        runCatching { writeAtomic(file, logsJson) }
    }

    fun loadSpeedTest(context: Context): SpeedTestReport {
        val file = File(context.filesDir, SPEEDTEST_FILE)
        if (!file.exists()) return SpeedTestReport()
        return runCatching { SpeedTestReport.fromJson(file.readText(Charsets.UTF_8)) }
            .getOrElse { SpeedTestReport() }
    }

    fun saveSpeedTestJson(context: Context, json: String) {
        val file = File(context.filesDir, SPEEDTEST_FILE)
        runCatching { writeAtomic(file, json) }
    }
}
