package com.lumevo.labelstudio.widget

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.widget.RemoteViews
import com.lumevo.labelstudio.MainActivity
import com.lumevo.labelstudio.R

/** The extra a widget button puts on the intent that opens the app. */
const val ShortcutExtra = "com.lumevo.labelstudio.SHORTCUT"

/** A home-screen widget of buttons, each opening the app at one place. */
abstract class ShortcutWidget(private val layout: Int, private val buttons: List<Pair<Int, String>>) : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        val views = RemoteViews(context.packageName, layout)
        buttons.forEachIndexed { i, (id, shortcut) ->
            val open = Intent(context, MainActivity::class.java)
                .setAction("com.lumevo.labelstudio.shortcut.$shortcut")
                .putExtra(ShortcutExtra, shortcut)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP)
            val pending = PendingIntent.getActivity(context, layout * 16 + i, open, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
            views.setOnClickPendingIntent(id, pending)
        }
        manager.updateAppWidget(ids, views)
    }
}

class ToolsWidget : ShortcutWidget(
    R.layout.widget_tools,
    listOf(R.id.w_new to "new", R.id.w_pdf to "pdf", R.id.w_shipping to "shipping", R.id.w_excel to "excel", R.id.w_serial to "serial"),
)

class ShippingWidget : ShortcutWidget(
    R.layout.widget_shipping,
    listOf(R.id.w_amazon to "shipping:amazon", R.id.w_flipkart to "shipping:flipkart", R.id.w_meesho to "shipping:meesho"),
)

/** Asks the launcher to place a widget; false when the launcher cannot. */
fun pinWidget(context: Context, provider: Class<*>): Boolean {
    val manager = AppWidgetManager.getInstance(context)
    if (!manager.isRequestPinAppWidgetSupported) return false
    return manager.requestPinAppWidget(ComponentName(context, provider), null, null)
}
