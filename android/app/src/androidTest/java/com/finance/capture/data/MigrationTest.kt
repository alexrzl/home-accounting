package com.finance.capture.data

import android.content.Context
import androidx.room.Room
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Миграция 2→3 (Спринт 7, FR-AND-04): добавляет `batch_statuses`, сохраняя данные
 * `pending_expenses`/`pending_photos`. Сырую v2-базу создаём вручную (exportSchema=false),
 * затем открываем через Room с MIGRATION_2_3.
 */
@RunWith(AndroidJUnit4::class)
class MigrationTest {

    private lateinit var context: Context
    private lateinit var dbName: String

    @Before
    fun setUp() {
        context = ApplicationProvider.getApplicationContext()
        dbName = "migration-test-${System.nanoTime()}.db"
    }

    @After
    fun tearDown() {
        context.deleteDatabase(dbName)
    }

    @Test
    fun migrate2To3CreatesBatchStatusesAndKeepsData() {
        // 1) Сырая БД версии 2 со схемой v1+v2.
        val raw = context.openOrCreateDatabase(dbName, Context.MODE_PRIVATE, null)
        raw.version = 2
        raw.execSQL(CREATE_PENDING_EXPENSES)
        raw.execSQL(CREATE_PENDING_PHOTOS)
        raw.execSQL(
            "INSERT INTO pending_expenses " +
                "(clientTxId, memberId, deviceId, type, amount, currency, date, createdAt, status, attempts) " +
                "VALUES ('tx-1','m','d','expense',10.0,'RUB','2026-12-09','2026-12-09T10:00:00Z','uploaded',0)"
        )
        raw.execSQL(
            "INSERT INTO pending_photos " +
                "(id, filePath, sha256, sizeBytes, width, height, createdAt, status) " +
                "VALUES ('p1','/f','sha',1,1,1,'2026-12-09T10:00:00Z','uploaded')"
        )
        raw.close()

        // 2) Открываем через Room с миграциями 1→2 и 2→3.
        val db = Room.databaseBuilder(context, CaptureDatabase::class.java, dbName)
            .addMigrations(*CaptureDatabase.MIGRATIONS)
            .build()

        // 3) Новая таблица на месте, старые данные не потеряны.
        db.query("SELECT COUNT(*) FROM batch_statuses", null).use { cursor ->
            cursor.moveToFirst()
            assertEquals(0, cursor.getInt(0))
        }
        db.query("SELECT total, currency, categoriesJson FROM batch_statuses", null).use { cursor ->
            assertEquals(3, cursor.columnCount)
        }
        db.query("SELECT COUNT(*) FROM expense_summary", null).use { cursor ->
            cursor.moveToFirst()
            assertEquals(0, cursor.getInt(0))
        }
        // v5 → v6: история подсказок «Что за покупка?».
        db.query("SELECT COUNT(*) FROM purchase_hints", null).use { cursor ->
            cursor.moveToFirst()
            assertEquals(0, cursor.getInt(0))
        }
        db.query("SELECT normalized, text, lastUsedAt, useCount FROM purchase_hints", null).use { cursor ->
            assertEquals(4, cursor.columnCount)
        }
        db.query("SELECT COUNT(*) FROM pending_expenses", null).use { cursor ->
            cursor.moveToFirst()
            assertEquals(1, cursor.getInt(0))
        }
        db.query("SELECT COUNT(*) FROM pending_photos", null).use { cursor ->
            cursor.moveToFirst()
            assertEquals(1, cursor.getInt(0))
        }
        // v6 → v7: таблицы заметок, пунктов и отправок.
        for (table in listOf("notes", "note_items", "note_sends")) {
            db.query("SELECT COUNT(*) FROM $table", null).use { cursor ->
                cursor.moveToFirst()
                assertEquals("table $table must exist after v6→v7", 0, cursor.getInt(0))
            }
        }

        db.close()
    }

    companion object {
        // Схема v1 (Room из PendingExpense) + v2 (MIGRATION_1_2: pending_photos).
        private const val CREATE_PENDING_EXPENSES =
            "CREATE TABLE `pending_expenses` (" +
                "`clientTxId` TEXT NOT NULL, `memberId` TEXT NOT NULL, `deviceId` TEXT NOT NULL, " +
                "`type` TEXT NOT NULL, `amount` REAL NOT NULL, `currency` TEXT NOT NULL, " +
                "`date` TEXT NOT NULL, `categoryHint` TEXT, `payeeHint` TEXT, `comment` TEXT, " +
                "`createdAt` TEXT NOT NULL, `status` TEXT NOT NULL, `batchId` TEXT, " +
                "`attempts` INTEGER NOT NULL, PRIMARY KEY(`clientTxId`))"

        private const val CREATE_PENDING_PHOTOS =
            "CREATE TABLE `pending_photos` (" +
                "`id` TEXT NOT NULL, `filePath` TEXT NOT NULL, `sha256` TEXT NOT NULL, " +
                "`sizeBytes` INTEGER NOT NULL, `width` INTEGER NOT NULL, `height` INTEGER NOT NULL, " +
                "`createdAt` TEXT NOT NULL, `status` TEXT NOT NULL, `batchId` TEXT, " +
                "PRIMARY KEY(`id`))"
    }
}
