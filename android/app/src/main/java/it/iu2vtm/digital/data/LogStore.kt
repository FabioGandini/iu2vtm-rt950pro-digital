package it.iu2vtm.digital.data

import android.content.ContentValues
import android.content.Context
import android.database.sqlite.SQLiteDatabase
import android.database.sqlite.SQLiteOpenHelper
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

/** The phone's log, newest first: the radio's contacts and imported ones. Nothing the radio deletes is deleted here. */
class LogStore(context: Context) : SQLiteOpenHelper(context, "log.db", null, 1) {
    private val flow = MutableStateFlow<List<Qso>>(emptyList())
    val log: StateFlow<List<Qso>> = flow

    override fun onCreate(db: SQLiteDatabase) {
        db.execSQL(
            "CREATE TABLE qso(start INTEGER, endt INTEGER, mine TEXT, call TEXT, sent INTEGER, rcvd INTEGER, mygrid TEXT, grid TEXT, " +
                "hz INTEGER, band TEXT, mode TEXT, unfinished INTEGER, radio INTEGER, PRIMARY KEY(start, call))",
        )
    }

    override fun onUpgrade(db: SQLiteDatabase, from: Int, to: Int) = Unit

    @Synchronized
    fun load() {
        val out = ArrayList<Qso>()
        readableDatabase.rawQuery("SELECT * FROM qso ORDER BY start DESC", null).use { c ->
            while (c.moveToNext()) {
                out += Qso(
                    c.getLong(0), c.getLong(1), c.getString(2), c.getString(3), if (c.isNull(4)) null else c.getInt(4), if (c.isNull(5)) null else c.getInt(5),
                    c.getString(6), c.getString(7), c.getLong(8), c.getString(9), c.getString(10), c.getInt(11) != 0, c.getInt(12) != 0,
                )
            }
        }
        flow.value = out
    }

    /** Adds what is new and, for the radio's own, what changed. How many were new. */
    @Synchronized
    fun put(list: List<Qso>): Int {
        val db = writableDatabase
        val had = flow.value.associateBy { it.start to it.call }
        var new = 0
        db.beginTransaction()
        try {
            for (q in list) {
                val old = had[q.start to q.call]
                if (old == q || old != null && !q.fromRadio) continue
                // the same contact from another program's file, a few seconds apart
                if (old == null && !q.fromRadio && flow.value.any { it.call == q.call && it.band == q.band && it.mode == q.mode && kotlin.math.abs(it.start - q.start) < 120 }) continue
                if (old == null) new++
                db.insertWithOnConflict("qso", null, ContentValues().apply {
                    put("start", q.start); put("endt", q.end); put("mine", q.mine); put("call", q.call); put("sent", q.sent); put("rcvd", q.rcvd)
                    put("mygrid", q.myGrid); put("grid", q.grid); put("hz", q.hz); put("band", q.band); put("mode", q.mode)
                    put("unfinished", if (q.unfinished) 1 else 0); put("radio", if (q.fromRadio) 1 else 0)
                }, SQLiteDatabase.CONFLICT_REPLACE)
            }
            db.setTransactionSuccessful()
        } finally {
            db.endTransaction()
        }
        load()
        return new
    }

    @Synchronized
    fun delete(q: Qso) {
        writableDatabase.delete("qso", "start=? AND call=?", arrayOf(q.start.toString(), q.call))
        load()
    }
}
