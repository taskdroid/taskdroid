package org.taskdroid

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Bundle
import android.util.Log
import androidx.annotation.NonNull
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

class MainActivity : FlutterActivity() {
    private val CHANNEL = "org.taskdroid/calendar"
    private val FILE_CHANNEL = "org.taskdroid/fileio"
    private val PERMISSION_REQUEST_CODE = 9001
    private val SAVE_FILE_REQUEST_CODE = 9002
    private var pendingResult: MethodChannel.Result? = null
    private var pendingFileResult: MethodChannel.Result? = null
    private var pendingFileBytes: ByteArray? = null
    private var repo: CalendarRepository? = null
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private var widgetChannel: MethodChannel? = null
    private var pendingWidgetLaunch: Map<String, Any?>? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        // A recreated activity gets its old intent again; it was handled.
        if (savedInstanceState == null) {
            pendingWidgetLaunch = HomeWidgets.launchFrom(this, intent)
        }
        super.onCreate(savedInstanceState)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        val launch = HomeWidgets.launchFrom(this, intent) ?: return
        // Dart takes it from here, or once it has started up.
        pendingWidgetLaunch = launch
        widgetChannel?.invokeMethod("launch", null)
    }

    private fun handleWidgetCall(call: MethodCall, result: MethodChannel.Result) {
        when (call.method) {
            "takeLaunch" -> {
                result.success(pendingWidgetLaunch)
                pendingWidgetLaunch = null
            }

            "listWidgets" -> result.success(HomeWidgets.list(this))

            "saveSnapshot" -> {
                val id = call.argument<Int>("id")!!
                val snapshot = call.argument<String>("snapshot")!!
                // The widget may have been set up again since it was listed.
                if (WidgetStore.config(this, id) == call.argument<String>("config")) {
                    WidgetStore.save(this, id, null, snapshot)
                    HomeWidgets.update(this, id)
                }
                result.success(null)
            }

            else -> result.notImplemented()
        }
    }

    override fun configureFlutterEngine(
        @NonNull flutterEngine: FlutterEngine,
    ) {
        super.configureFlutterEngine(flutterEngine)

        widgetChannel = MethodChannel(flutterEngine.dartExecutor.binaryMessenger, HomeWidgets.CHANNEL)
            .apply { setMethodCallHandler(::handleWidgetCall) }

        MethodChannel(flutterEngine.dartExecutor.binaryMessenger, FILE_CHANNEL).setMethodCallHandler { call, result ->
            when (call.method) {
                "saveFile" -> {
                    val suggestedName = call.argument<String>("suggestedName")
                    val data = call.argument<ByteArray>("data")
                    if (suggestedName != null && data != null) {
                        pendingFileResult = result
                        pendingFileBytes = data
                        val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
                            addCategory(Intent.CATEGORY_OPENABLE)
                            type = "application/json"
                            putExtra(Intent.EXTRA_TITLE, suggestedName)
                        }
                        startActivityForResult(intent, SAVE_FILE_REQUEST_CODE)
                    } else {
                        result.error("INVALID_ARGS", "suggestedName or data is null", null)
                    }
                }

                else -> result.notImplemented()
            }
        }

        MethodChannel(flutterEngine.dartExecutor.binaryMessenger, CHANNEL).setMethodCallHandler { call, result ->
            if (repo == null) {
                repo = CalendarRepository(context)
            }

            when (call.method) {
                "checkPermissions" -> {
                    val read = ContextCompat.checkSelfPermission(this, Manifest.permission.READ_CALENDAR)
                    val write = ContextCompat.checkSelfPermission(this, Manifest.permission.WRITE_CALENDAR)
                    result.success(read == PackageManager.PERMISSION_GRANTED && write == PackageManager.PERMISSION_GRANTED)
                }

                "requestPermissions" -> {
                    val read = ContextCompat.checkSelfPermission(this, Manifest.permission.READ_CALENDAR)
                    val write = ContextCompat.checkSelfPermission(this, Manifest.permission.WRITE_CALENDAR)
                    if (read != PackageManager.PERMISSION_GRANTED || write != PackageManager.PERMISSION_GRANTED) {
                        pendingResult = result
                        ActivityCompat.requestPermissions(
                            this,
                            arrayOf(Manifest.permission.READ_CALENDAR, Manifest.permission.WRITE_CALENDAR),
                            PERMISSION_REQUEST_CODE,
                        )
                    } else {
                        result.success(true)
                    }
                }

                "listCalendars" -> {
                    scope.launch {
                        val calendars = repo!!.listWritableCalendars()
                        withContext(Dispatchers.Main) {
                            result.success(calendars)
                        }
                    }
                }

                "saveTask" -> {
                    val uuid = call.argument<String>("uuid")
                    val title = call.argument<String>("title")
                    val desc = call.argument<String>("description")
                    val start = call.argument<Number>("start")?.toLong()
                    val end = call.argument<Number>("end")?.toLong()
                    val calendarId = call.argument<Number>("calendarId")?.toLong()
                    val reminderMinutes = call.argument<Number>("reminderMinutes")?.toInt()

                    if (uuid != null && title != null && start != null && end != null) {
                        scope.launch {
                            val success = repo!!.saveEvent(
                                uuid,
                                title,
                                desc ?: "",
                                start,
                                end,
                                calendarId,
                                reminderMinutes,
                            )
                            withContext(Dispatchers.Main) {
                                result.success(success)
                            }
                        }
                    } else {
                        result.error("INVALID_ARGS", "Missing required fields", null)
                    }
                }

                "deleteTask" -> {
                    val uuid = call.argument<String>("uuid")
                    if (uuid != null) {
                        scope.launch {
                            val success = repo!!.deleteEvent(uuid)
                            withContext(Dispatchers.Main) {
                                result.success(success)
                            }
                        }
                    } else {
                        result.error("INVALID_ARGS", "UUID is null", null)
                    }
                }

                "deleteAllEvents" -> {
                    scope.launch {
                        val count = repo!!.deleteAllAppEvents()
                        withContext(Dispatchers.Main) {
                            result.success(count)
                        }
                    }
                }

                "eventExists" -> {
                    val uuid = call.argument<String>("uuid")
                    if (uuid != null) {
                        scope.launch {
                            val exists = repo!!.hasEvent(uuid)
                            withContext(Dispatchers.Main) {
                                result.success(exists)
                            }
                        }
                    } else {
                        result.error("INVALID_ARGS", "UUID is null", null)
                    }
                }

                "batchSync" -> {
                    val tasks = call.argument<List<Map<String, Any>>>("tasks")
                    val calendarId = call.argument<Number>("calendarId")?.toLong()
                    val reminderMinutes = call.argument<Number>("reminderMinutes")?.toInt()
                    if (tasks != null) {
                        scope.launch {
                            val error =
                                runCatching { repo!!.batchSync(tasks, calendarId, reminderMinutes) }
                                    .exceptionOrNull()
                            withContext(Dispatchers.Main) {
                                if (error == null) {
                                    result.success(null)
                                } else {
                                    Log.e("Calendar", "Batch sync failed", error)
                                    result.error("SYNC_FAILED", error.message, null)
                                }
                            }
                        }
                    } else {
                        result.error("INVALID_ARGS", "Tasks list is null", null)
                    }
                }

                else -> {
                    result.notImplemented()
                }
            }
        }
    }

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray,
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode == PERMISSION_REQUEST_CODE) {
            if (grantResults.size >= 2 &&
                grantResults[0] == PackageManager.PERMISSION_GRANTED &&
                grantResults[1] == PackageManager.PERMISSION_GRANTED
            ) {
                pendingResult?.success(true)
            } else {
                pendingResult?.success(false)
            }
            pendingResult = null
        }
    }

    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode != SAVE_FILE_REQUEST_CODE) return

        val result = pendingFileResult
        val bytes = pendingFileBytes
        pendingFileResult = null
        pendingFileBytes = null
        if (result == null || bytes == null) return

        if (resultCode != Activity.RESULT_OK || data?.data == null) {
            result.success(null)
            return
        }

        scope.launch {
            val ok = withContext(Dispatchers.IO) {
                runCatching {
                    val stream = contentResolver.openOutputStream(data.data!!)
                    if (stream == null) {
                        false
                    } else {
                        stream.use { it.write(bytes) }
                        true
                    }
                }.getOrDefault(false)
            }
            withContext(Dispatchers.Main) {
                result.success(ok)
            }
        }
    }
}
