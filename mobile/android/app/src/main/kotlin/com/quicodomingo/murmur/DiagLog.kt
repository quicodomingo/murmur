package com.quicodomingo.murmur

import android.app.ActivityManager
import android.app.ApplicationExitInfo
import android.content.Context
import android.content.Intent
import android.os.BatteryManager
import android.os.Build
import android.os.PowerManager
import androidx.core.content.FileProvider
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * A diagnostic log for the test builds, which the person testing sends with "Envia el registre":
 * what the phone is, how the recording went (time recorded and time the engine has caught up
 * with, the battery, the screen, the temperature) and why Android ended the app, if it did.
 * Never anything from the meetings: no titles, text, names, notes or audio.
 */
object DiagLog {
    private const val MAX_BYTES = 512 * 1024
    private var dir: File? = null
    private val time = SimpleDateFormat("yyyy-MM-dd HH:mm:ss.SSS", Locale.ROOT)

    private val file get() = dir?.let { File(it, "murmur.log") }

    fun init(context: Context) {
        if (dir != null) return
        dir = File(context.filesDir, "logs").apply { mkdirs() }
        val previous = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { thread, e ->
            log("CRASH in ${thread.name}: ${e.stackTraceToString().take(4000)}")
            previous?.uncaughtException(thread, e)
        }
        val am = context.getSystemService(ActivityManager::class.java)
        val mem = ActivityManager.MemoryInfo().also { am.getMemoryInfo(it) }
        val version = runCatching { context.packageManager.getPackageInfo(context.packageName, 0).versionName }.getOrNull()
        log("--- start: Murmur $version · ${Build.MANUFACTURER} ${Build.MODEL} (${Build.DEVICE}) · Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT}) · ${Build.SUPPORTED_ABIS.joinToString()} · RAM ${mem.totalMem / 1_048_576} MB, free ${mem.availMem / 1_048_576} MB")
        exitReasons(context, am)
    }

    /** Why the app's last processes ended (Android 11+): a crash, out of memory, killed by the system… */
    private fun exitReasons(context: Context, am: ActivityManager) {
        if (Build.VERSION.SDK_INT < 30) return
        val prefs = context.getSharedPreferences("diag", Context.MODE_PRIVATE)
        val seen = prefs.getLong("lastExit", 0)
        val exits = runCatching { am.getHistoricalProcessExitReasons(context.packageName, 0, 10) }.getOrNull() ?: return
        exits.filter { it.timestamp > seen }.sortedBy { it.timestamp }.forEach { e ->
            log("previous exit at ${time.format(Date(e.timestamp))}: ${reason(e.reason)} (status ${e.status}, importance ${e.importance}, pss ${e.pss / 1024} MB) ${e.description ?: ""}")
        }
        exits.maxOfOrNull { it.timestamp }?.let { prefs.edit().putLong("lastExit", it).apply() }
    }

    private fun reason(r: Int) = when (r) {
        ApplicationExitInfo.REASON_ANR -> "ANR"
        ApplicationExitInfo.REASON_CRASH -> "crash"
        ApplicationExitInfo.REASON_CRASH_NATIVE -> "native crash"
        ApplicationExitInfo.REASON_EXIT_SELF -> "exited"
        ApplicationExitInfo.REASON_LOW_MEMORY -> "low memory"
        ApplicationExitInfo.REASON_SIGNALED -> "killed (signal)"
        ApplicationExitInfo.REASON_USER_REQUESTED -> "closed by the user"
        ApplicationExitInfo.REASON_USER_STOPPED -> "force-stopped by the user"
        ApplicationExitInfo.REASON_EXCESSIVE_RESOURCE_USAGE -> "excessive resource use"
        ApplicationExitInfo.REASON_FREEZER -> "frozen"
        ApplicationExitInfo.REASON_OTHER -> "other (often the maker's battery manager)"
        ApplicationExitInfo.REASON_PERMISSION_CHANGE -> "permission changed"
        ApplicationExitInfo.REASON_DEPENDENCY_DIED -> "dependency died"
        ApplicationExitInfo.REASON_INITIALIZATION_FAILURE -> "initialization failure"
        else -> "unknown ($r)"
    }

    @Synchronized
    fun log(event: String) {
        val f = file ?: return
        runCatching {
            if (f.length() > MAX_BYTES) f.renameTo(File(f.parentFile, "murmur.1.log"))
            f.appendText("${time.format(Date())} $event\n")
        }
        android.util.Log.i("Murmur", event)
    }

    /** The phone's state, for the recording's minute-by-minute lines. */
    fun phone(context: Context): String {
        val battery = context.getSystemService(BatteryManager::class.java)
        val power = context.getSystemService(PowerManager::class.java)
        val level = battery.getIntProperty(BatteryManager.BATTERY_PROPERTY_CAPACITY)
        val charging = battery.isCharging
        val thermal = if (Build.VERSION.SDK_INT >= 29) power.currentThermalStatus else -1
        val heap = Runtime.getRuntime().let { (it.totalMemory() - it.freeMemory()) / 1_048_576 }
        return "battery $level%${if (charging) " charging" else ""} · screen ${if (power.isInteractive) "on" else "off"} · " +
            "saver ${power.isPowerSaveMode} · thermal $thermal · battery-optimized ${!power.isIgnoringBatteryOptimizations(context.packageName)} · heap $heap MB"
    }

    /** The log (with the previous one, if it rotated) for the share sheet. */
    fun shareIntent(context: Context): Intent? {
        val d = dir ?: return null
        val out = File(context.cacheDir, "share").apply { mkdirs() }.let { File(it, "murmur-android-log.txt") }
        out.writeText(listOf(File(d, "murmur.1.log"), File(d, "murmur.log")).filter { it.exists() }.joinToString("") { it.readText() })
        val uri = FileProvider.getUriForFile(context, "${context.packageName}.files", out)
        val send = Intent(Intent.ACTION_SEND)
            .setType("text/plain")
            .putExtra(Intent.EXTRA_STREAM, uri)
            .putExtra(Intent.EXTRA_SUBJECT, context.getString(R.string.android_logSubject))
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        return Intent.createChooser(send, context.getString(R.string.android_sendLog))
    }
}
