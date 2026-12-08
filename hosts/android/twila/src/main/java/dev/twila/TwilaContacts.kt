package dev.twila

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.provider.CalendarContract
import android.provider.ContactsContract
import java.text.SimpleDateFormat
import java.util.Locale
import java.util.TimeZone

/**
 * `Contacts.pick` and `Calendar.add` (core.twl, ADR-036): the phone's own
 * contact picker and new-event screen. The picker grants the app the one
 * number picked, and the calendar app saves the event itself, so the app
 * needs no contacts or calendar permission.
 */
internal object Pickers {
    private const val PICK = 0x4B36
    private const val ADD = 0x4B37
    private var picking: ((Any?) -> Unit)? = null

    fun register() {
        TwilaBridge.register("contacts", "pick") { _, reply ->
            val a = TwilaBridge.activity ?: return@register TwilaBridge.Answer.Now(null)
            val pick = Intent(Intent.ACTION_PICK).setType(ContactsContract.CommonDataKinds.Phone.CONTENT_TYPE)
            try {
                picking?.invoke(null)
                picking = reply
                @Suppress("DEPRECATION")
                a.startActivityForResult(pick, PICK)
            } catch (_: ActivityNotFoundException) {
                picking = null
                return@register TwilaBridge.Answer.Now(null)
            }
            TwilaBridge.Answer.Later
        }
        TwilaBridge.register("calendar", "add") { args, _ ->
            val a = TwilaBridge.activity ?: return@register TwilaBridge.Answer.Now(false)
            val starts = time(args.optString("starts")) ?: System.currentTimeMillis()
            val allDay = args.optBoolean("allDay")
            val ends = (if (args.isNull("ends")) null else time(args.optString("ends")))
                ?: (starts + if (allDay) 86_400_000L else 3_600_000L)
            val add = Intent(Intent.ACTION_INSERT)
                .setData(CalendarContract.Events.CONTENT_URI)
                .putExtra(CalendarContract.Events.TITLE, args.optString("title"))
                .putExtra(CalendarContract.EXTRA_EVENT_BEGIN_TIME, starts)
                .putExtra(CalendarContract.EXTRA_EVENT_END_TIME, maxOf(ends, starts))
                .putExtra(CalendarContract.EXTRA_EVENT_ALL_DAY, allDay)
            if (!args.isNull("notes")) add.putExtra(CalendarContract.Events.DESCRIPTION, args.optString("notes"))
            // Calendar apps don't say whether the person saved it: true
            // once one opened (core.twl says so).
            try {
                @Suppress("DEPRECATION")
                a.startActivityForResult(add, ADD)
                TwilaBridge.Answer.Now(true)
            } catch (_: ActivityNotFoundException) {
                TwilaBridge.Answer.Now(false)
            }
        }
    }

    /** The activity's answer to [PICK]: the picked number's row, readable once. */
    fun result(a: Activity, request: Int, ok: Boolean, data: Intent?) {
        if (request != PICK) return
        val reply = picking ?: return
        picking = null
        val uri = data?.data
        if (!ok || uri == null) return reply(null)
        val columns = arrayOf(
            ContactsContract.CommonDataKinds.Phone.DISPLAY_NAME,
            ContactsContract.CommonDataKinds.Phone.NUMBER,
        )
        val contact = try {
            a.contentResolver.query(uri, columns, null, null, null)?.use { c ->
                if (c.moveToFirst()) mapOf("name" to (c.getString(0) ?: ""), "phone" to (c.getString(1) ?: "")) else null
            }
        } catch (_: SecurityException) {
            null
        }
        reply(contact)
    }

    /** "2026-12-15T09:00:00Z", as Twila sends a `Date`, in milliseconds. */
    private fun time(iso: String): Long? = try {
        SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss'Z'", Locale.US)
            .apply { timeZone = TimeZone.getTimeZone("UTC") }
            .parse(iso)?.time
    } catch (_: Exception) {
        null
    }
}
