package org.taskdroid

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.SharedPreferences
import android.net.Uri
import android.os.Build
import android.view.View
import android.widget.RemoteViews
import android.widget.RemoteViewsService
import org.json.JSONObject
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale

/**
 * What each placed widget shows, written by the Flutter side and only drawn
 * here: the choices made when it was placed, and a snapshot of its tasks. The
 * widgets never open the task database themselves.
 */
object WidgetStore {
    private fun prefs(context: Context): SharedPreferences =
        context.getSharedPreferences("home_widgets", Context.MODE_PRIVATE)

    fun config(context: Context, id: Int): String? = prefs(context).getString("config_$id", null)

    fun snapshot(context: Context, id: Int): String? = prefs(context).getString("snapshot_$id", null)

    fun save(context: Context, id: Int, config: String?, snapshot: String?) {
        prefs(context).edit().apply {
            if (config != null) putString("config_$id", config)
            if (snapshot != null) putString("snapshot_$id", snapshot)
        }.commit()
    }

    fun remove(context: Context, ids: IntArray) {
        prefs(context).edit().apply {
            for (id in ids) {
                remove("config_$id")
                remove("snapshot_$id")
            }
        }.apply()
    }

    /** The snapshot's tasks to show now, in order. */
    fun visibleTasks(context: Context, id: Int): List<JSONObject> {
        val tasks = parse(snapshot(context, id))?.optJSONArray("tasks") ?: return emptyList()
        val now = System.currentTimeMillis()
        return (0 until tasks.length())
            .map { tasks.getJSONObject(it) }
            // Waiting and scheduled tasks appear once their date has passed.
            .filter { it.optLong("visibleFrom", 0) <= now }
            .sortedByDescending { it.optDouble("urgency", 0.0) }
    }

    fun parse(json: String?): JSONObject? = json?.let { runCatching { JSONObject(it) }.getOrNull() }
}

object HomeWidgets {
    const val CHANNEL = "org.taskdroid/home_widget"
    const val EXTRA_UUID = "org.taskdroid.widget.UUID"

    private const val ACTION_PREFIX = "org.taskdroid.widget."
    const val ACTION_ADD = "${ACTION_PREFIX}ADD"
    const val ACTION_TASK = "${ACTION_PREFIX}TASK"
    const val ACTION_LIST = "${ACTION_PREFIX}LIST"

    private val immutable = PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE

    fun isTaskList(context: Context, id: Int): Boolean =
        AppWidgetManager.getInstance(context).getAppWidgetInfo(id)?.provider?.className ==
            TaskListWidgetProvider::class.java.name

    /** Every configured widget as `{id, config}` for the Flutter side. */
    fun list(context: Context): List<Map<String, Any>> {
        val manager = AppWidgetManager.getInstance(context)
        return listOf(TaskListWidgetProvider::class.java, QuickAddWidgetProvider::class.java)
            .flatMap { manager.getAppWidgetIds(ComponentName(context, it)).toList() }
            .mapNotNull { id ->
                WidgetStore.config(context, id)?.let { mapOf("id" to id, "config" to it) }
            }
    }

    fun update(context: Context, id: Int) {
        if (isTaskList(context, id)) updateTaskList(context, id) else updateQuickAdd(context, id)
    }

    /** The launch a widget tap asked for, or null when [intent] is not one. */
    fun launchFrom(context: Context, intent: Intent?): Map<String, Any?>? {
        val action = intent?.action?.takeIf { it.startsWith(ACTION_PREFIX) } ?: return null
        // Reopening from Recents replays the original intent.
        if (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return null
        val id = intent.getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, 0)
        val config = WidgetStore.config(context, id) ?: return null
        return mapOf(
            "action" to action.removePrefix(ACTION_PREFIX).lowercase(Locale.ROOT),
            "config" to config,
            "uuid" to intent.getStringExtra(EXTRA_UUID),
        )
    }

    private fun appIntent(context: Context, id: Int, action: String): Intent =
        Intent(context, MainActivity::class.java)
            .setAction(action)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            .putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id)

    private fun openApp(context: Context, id: Int, action: String): PendingIntent =
        PendingIntent.getActivity(context, id, appIntent(context, id, action), immutable)

    private fun openSetup(context: Context, id: Int): PendingIntent =
        PendingIntent.getActivity(
            context,
            id,
            Intent(context, WidgetConfigActivity::class.java)
                .setAction(AppWidgetManager.ACTION_APPWIDGET_CONFIGURE)
                // Extras are ignored when tasks are matched; without this, the
                // open setup screen of another widget would come back.
                .setData(Uri.parse("taskdroid-widget:$id"))
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                .putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id),
            immutable,
        )

    private fun updateTaskList(context: Context, id: Int) {
        val manager = AppWidgetManager.getInstance(context)
        val views = RemoteViews(context.packageName, R.layout.widget_task_list)
        val config = WidgetStore.parse(WidgetStore.config(context, id))
        if (config == null) {
            // Some launchers skip the setup screen when a widget is placed.
            views.setTextViewText(R.id.widget_title, context.getString(R.string.app_name))
            views.setTextViewText(R.id.widget_empty, context.getString(R.string.widget_tap_to_set_up))
            views.setViewVisibility(R.id.widget_empty, View.VISIBLE)
            views.setViewVisibility(R.id.widget_list, View.GONE)
            views.setViewVisibility(R.id.widget_add, View.GONE)
            views.setOnClickPendingIntent(android.R.id.background, openSetup(context, id))
            manager.updateAppWidget(id, views)
            return
        }

        val snapshot = WidgetStore.parse(WidgetStore.snapshot(context, id))
        val message = snapshot?.optString("message").orEmpty()
        views.setTextViewText(R.id.widget_title, config.optString("title"))
        views.setTextViewText(
            R.id.widget_empty,
            when {
                message.isNotEmpty() -> message
                // The launcher shows this view while the rows load.
                WidgetStore.visibleTasks(context, id).isNotEmpty() -> ""
                else -> context.getString(R.string.widget_no_tasks)
            },
        )
        // The launcher may reuse the views of the "Tap to set up" state.
        views.setViewVisibility(R.id.widget_add, View.VISIBLE)
        views.setOnClickPendingIntent(android.R.id.background, openApp(context, id, ACTION_LIST))
        views.setEmptyView(R.id.widget_list, R.id.widget_empty)
        views.setOnClickPendingIntent(R.id.widget_header, openApp(context, id, ACTION_LIST))
        views.setOnClickPendingIntent(R.id.widget_empty, openApp(context, id, ACTION_LIST))
        views.setOnClickPendingIntent(R.id.widget_add, openApp(context, id, ACTION_ADD))

        val adapter = Intent(context, TaskListWidgetService::class.java)
            .putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id)
        // Extras are ignored when intents are compared, so the id goes in the
        // data too; otherwise every widget would share one adapter.
        adapter.data = Uri.parse(adapter.toUri(Intent.URI_INTENT_SCHEME))
        views.setRemoteAdapter(R.id.widget_list, adapter)
        // Rows fill in their uuid, which needs a mutable intent. It names its
        // component, so it cannot be redirected.
        val mutable = if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0
        views.setPendingIntentTemplate(
            R.id.widget_list,
            PendingIntent.getActivity(
                context,
                id,
                appIntent(context, id, ACTION_TASK),
                PendingIntent.FLAG_UPDATE_CURRENT or mutable,
            ),
        )
        manager.updateAppWidget(id, views)
        manager.notifyAppWidgetViewDataChanged(id, R.id.widget_list)
    }

    private fun updateQuickAdd(context: Context, id: Int) {
        val views = RemoteViews(context.packageName, R.layout.widget_quick_add)
        val config = WidgetStore.parse(WidgetStore.config(context, id))
        views.setTextViewText(
            R.id.widget_title,
            config?.optString("title") ?: context.getString(R.string.widget_set_up),
        )
        views.setOnClickPendingIntent(
            android.R.id.background,
            if (config == null) openSetup(context, id) else openApp(context, id, ACTION_ADD),
        )
        AppWidgetManager.getInstance(context).updateAppWidget(id, views)
    }
}

abstract class HomeWidgetProvider : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        for (id in ids) HomeWidgets.update(context, id)
    }

    override fun onDeleted(context: Context, ids: IntArray) = WidgetStore.remove(context, ids)
}

class TaskListWidgetProvider : HomeWidgetProvider()

class QuickAddWidgetProvider : HomeWidgetProvider()

class TaskListWidgetService : RemoteViewsService() {
    override fun onGetViewFactory(intent: Intent): RemoteViewsFactory =
        TaskRowsFactory(
            applicationContext,
            intent.getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, 0),
        )
}

/** Draws the snapshot's rows. Anything relative to today is worked out here. */
private class TaskRowsFactory(
    private val context: Context,
    private val id: Int,
) : RemoteViewsService.RemoteViewsFactory {
    private var rows: List<JSONObject> = emptyList()

    override fun onDataSetChanged() {
        rows = WidgetStore.visibleTasks(context, id)
    }

    override fun getViewAt(position: Int): RemoteViews {
        val views = RemoteViews(context.packageName, R.layout.widget_task_row)
        val task = rows.getOrNull(position) ?: return views
        views.setTextViewText(R.id.row_title, task.optString("description"))
        views.setImageViewResource(
            R.id.row_priority,
            when (task.optString("priority")) {
                "H" -> R.drawable.widget_dot_high
                "M" -> R.drawable.widget_dot_medium
                "L" -> R.drawable.widget_dot_low
                else -> android.R.color.transparent
            },
        )

        val due = task.optLong("due", 0)
        views.setViewVisibility(R.id.row_due, if (due == 0L) View.GONE else View.VISIBLE)
        if (due != 0L) {
            val days = daysFromToday(due)
            views.setTextViewText(R.id.row_due, formatDue(due, days))
            val color = when {
                days < 0 -> R.color.widget_error
                days == 0 -> R.color.widget_warning
                else -> R.color.widget_on_surface_variant
            }
            if (Build.VERSION.SDK_INT >= 31) {
                // Resolved by the launcher, so it follows dark mode.
                views.setColor(R.id.row_due, "setTextColor", color)
            } else {
                views.setTextColor(R.id.row_due, context.getColor(color))
            }
        }
        views.setOnClickFillInIntent(
            R.id.row,
            Intent().putExtra(HomeWidgets.EXTRA_UUID, task.optString("uuid")),
        )
        return views
    }

    private fun startOfDay(millis: Long): Calendar =
        Calendar.getInstance().apply {
            timeInMillis = millis
            set(Calendar.HOUR_OF_DAY, 0)
            set(Calendar.MINUTE, 0)
            set(Calendar.SECOND, 0)
            set(Calendar.MILLISECOND, 0)
        }

    /** -1 for any past day, 0 today, 1 tomorrow, 2 for anything later. */
    private fun daysFromToday(millis: Long): Int {
        val today = startOfDay(System.currentTimeMillis())
        val target = startOfDay(millis)
        if (target.before(today)) return -1
        if (target == today) return 0
        today.add(Calendar.DAY_OF_MONTH, 1)
        return if (target == today) 1 else 2
    }

    /** Matches `formatTaskDate` in lib/models/task_dates.dart. */
    private fun formatDue(millis: Long, days: Int): String {
        val date = Calendar.getInstance().apply { timeInMillis = millis }
        val hasTime = date.get(Calendar.HOUR_OF_DAY) != 0 || date.get(Calendar.MINUTE) != 0
        val sameYear = date.get(Calendar.YEAR) == Calendar.getInstance().get(Calendar.YEAR)
        val day = when (days) {
            0 -> "'Today'"
            1 -> "'Tomorrow'"
            else -> if (sameYear) "d MMM" else "d MMM yyyy"
        }
        return SimpleDateFormat(if (hasTime) "$day HH:mm" else day, Locale.ENGLISH).format(Date(millis))
    }

    override fun onCreate() {}

    override fun onDestroy() {}

    override fun getCount(): Int = rows.size

    override fun getLoadingView(): RemoteViews? = null

    override fun getViewTypeCount(): Int = 1

    override fun getItemId(position: Int): Long = position.toLong()

    override fun hasStableIds(): Boolean = false
}
