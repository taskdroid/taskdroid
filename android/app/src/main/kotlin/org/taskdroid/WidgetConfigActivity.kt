package org.taskdroid

import android.app.Activity
import android.appwidget.AppWidgetManager
import android.content.Intent
import android.os.Bundle
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel

/** Setup screen the launcher opens when a widget is placed or reconfigured. */
class WidgetConfigActivity : FlutterActivity() {
    private val widgetId: Int
        get() = intent.getIntExtra(
            AppWidgetManager.EXTRA_APPWIDGET_ID,
            AppWidgetManager.INVALID_APPWIDGET_ID,
        )

    override fun getDartEntrypointFunctionName(): String = "widgetConfigMain"

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Leaving without saving makes the launcher drop the new widget.
        setResult(Activity.RESULT_CANCELED, resultIntent())
        if (widgetId == AppWidgetManager.INVALID_APPWIDGET_ID) finish()
    }

    private fun resultIntent() = Intent().putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, widgetId)

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        MethodChannel(flutterEngine.dartExecutor.binaryMessenger, HomeWidgets.CHANNEL)
            .setMethodCallHandler { call, result ->
                when (call.method) {
                    "getSetup" -> result.success(
                        mapOf(
                            "isTaskList" to HomeWidgets.isTaskList(this, widgetId),
                            "config" to WidgetStore.config(this, widgetId),
                        ),
                    )

                    "finishSetup" -> {
                        WidgetStore.save(
                            this,
                            widgetId,
                            call.argument<String>("config"),
                            call.argument<String>("snapshot"),
                        )
                        HomeWidgets.update(this, widgetId)
                        result.success(null)
                        setResult(Activity.RESULT_OK, resultIntent())
                        finish()
                    }

                    else -> result.notImplemented()
                }
            }
    }
}
