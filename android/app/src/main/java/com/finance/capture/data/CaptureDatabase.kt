package com.finance.capture.data

import android.content.Context
import androidx.room.Database
import androidx.room.Room
import androidx.room.RoomDatabase
import androidx.room.migration.Migration
import androidx.sqlite.db.SupportSQLiteDatabase

@Database(
    entities = [
        PendingExpense::class,
        PendingPhoto::class,
        BatchStatusEntity::class,
        ExpenseSummaryEntity::class,
        PurchaseHint::class,
        NoteEntity::class,
        NoteItemEntity::class,
        NoteSendEntity::class,
    ],
    version = 7,
    exportSchema = false,
)
abstract class CaptureDatabase : RoomDatabase() {

    abstract fun pendingExpenseDao(): PendingExpenseDao

    abstract fun pendingPhotoDao(): PendingPhotoDao

    abstract fun batchStatusDao(): BatchStatusDao

    abstract fun expenseSummaryDao(): ExpenseSummaryDao

    abstract fun purchaseHintDao(): PurchaseHintDao

    abstract fun noteDao(): NoteDao

    companion object {
        private const val DB_NAME = "capture.db"

        /** v1 → v2: добавлена таблица фото чеков (Спринт 3, CameraX). */
        private val MIGRATION_1_2 = object : Migration(1, 2) {
            override fun migrate(db: SupportSQLiteDatabase) {
                db.execSQL(
                    """
                    CREATE TABLE IF NOT EXISTS `pending_photos` (
                        `id` TEXT NOT NULL,
                        `filePath` TEXT NOT NULL,
                        `sha256` TEXT NOT NULL,
                        `sizeBytes` INTEGER NOT NULL,
                        `width` INTEGER NOT NULL,
                        `height` INTEGER NOT NULL,
                        `createdAt` TEXT NOT NULL,
                        `status` TEXT NOT NULL,
                        `batchId` TEXT,
                        PRIMARY KEY(`id`)
                    )
                    """.trimIndent()
                )
            }
        }

        /** v2 → v3: добавлена таблица кэша outbox-статусов батчей (Спринт 7, FR-AND-04). */
        private val MIGRATION_2_3 = object : Migration(2, 3) {
            override fun migrate(db: SupportSQLiteDatabase) {
                db.execSQL(
                    """
                    CREATE TABLE IF NOT EXISTS `batch_statuses` (
                        `batchId` TEXT NOT NULL,
                        `status` TEXT NOT NULL,
                        `processedAt` TEXT NOT NULL,
                        `error` TEXT,
                        `updatedAt` TEXT NOT NULL,
                        PRIMARY KEY(`batchId`)
                    )
                    """.trimIndent()
                )
            }
        }

        /** v3 → v4: кэш месячной сводки расходов из outbox (FR-AND-04, расширение §7.4). */
        private val MIGRATION_3_4 = object : Migration(3, 4) {
            override fun migrate(db: SupportSQLiteDatabase) {
                db.execSQL(
                    """
                    CREATE TABLE IF NOT EXISTS `expense_summary` (
                        `id` INTEGER NOT NULL,
                        `json` TEXT NOT NULL,
                        `updatedAt` TEXT NOT NULL,
                        PRIMARY KEY(`id`)
                    )
                    """.trimIndent()
                )
            }
        }

        /** v4 → v5: per-batch сумма и категории из outbox-статуса (расширение §7.4). */
        private val MIGRATION_4_5 = object : Migration(4, 5) {
            override fun migrate(db: SupportSQLiteDatabase) {
                db.execSQL("ALTER TABLE `batch_statuses` ADD COLUMN `total` REAL")
                db.execSQL("ALTER TABLE `batch_statuses` ADD COLUMN `currency` TEXT")
                db.execSQL("ALTER TABLE `batch_statuses` ADD COLUMN `categoriesJson` TEXT")
            }
        }

        /** v5 → v6: история подсказок для поля «Что за покупка?» (ручной ввод). */
        private val MIGRATION_5_6 = object : Migration(5, 6) {
            override fun migrate(db: SupportSQLiteDatabase) {
                db.execSQL(
                    """
                    CREATE TABLE IF NOT EXISTS `purchase_hints` (
                        `normalized` TEXT NOT NULL,
                        `text` TEXT NOT NULL,
                        `lastUsedAt` INTEGER NOT NULL,
                        `useCount` INTEGER NOT NULL,
                        PRIMARY KEY(`normalized`)
                    )
                    """.trimIndent()
                )
            }
        }

        /** v6 → v7: заметки, пункты, отправки и корректировки. */
        private val MIGRATION_6_7 = object : Migration(6, 7) {
            override fun migrate(db: SupportSQLiteDatabase) {
                db.execSQL(
                    """
                    CREATE TABLE IF NOT EXISTS `notes` (
                        `id` TEXT NOT NULL,
                        `title` TEXT NOT NULL,
                        `createdAt` TEXT NOT NULL,
                        `updatedAt` TEXT NOT NULL,
                        PRIMARY KEY(`id`)
                    )
                    """.trimIndent()
                )
                db.execSQL(
                    """
                    CREATE TABLE IF NOT EXISTS `note_items` (
                        `id` TEXT NOT NULL,
                        `noteId` TEXT NOT NULL,
                        `name` TEXT NOT NULL,
                        `position` INTEGER NOT NULL,
                        `status` TEXT NOT NULL,
                        `sendId` TEXT,
                        `createdAt` TEXT NOT NULL,
                        PRIMARY KEY(`id`),
                        FOREIGN KEY(`noteId`) REFERENCES `notes`(`id`) ON UPDATE NO ACTION ON DELETE CASCADE
                    )
                    """.trimIndent()
                )
                db.execSQL(
                    "CREATE INDEX IF NOT EXISTS `index_note_items_noteId` ON `note_items` (`noteId`)"
                )
                db.execSQL(
                    """
                    CREATE TABLE IF NOT EXISTS `note_sends` (
                        `id` TEXT NOT NULL,
                        `noteId` TEXT NOT NULL,
                        `noteTitle` TEXT NOT NULL,
                        `kind` TEXT NOT NULL,
                        `parentId` TEXT,
                        `amount` REAL NOT NULL,
                        `previousAmount` REAL,
                        `delta` REAL,
                        `groupName` TEXT,
                        `tagsJson` TEXT NOT NULL,
                        `date` TEXT NOT NULL,
                        `createdAt` TEXT NOT NULL,
                        `uploadStatus` TEXT NOT NULL,
                        `batchId` TEXT,
                        PRIMARY KEY(`id`),
                        FOREIGN KEY(`noteId`) REFERENCES `notes`(`id`) ON UPDATE NO ACTION ON DELETE CASCADE
                    )
                    """.trimIndent()
                )
                db.execSQL(
                    "CREATE INDEX IF NOT EXISTS `index_note_sends_noteId` ON `note_sends` (`noteId`)"
                )
                db.execSQL(
                    "CREATE INDEX IF NOT EXISTS `index_note_sends_parentId` ON `note_sends` (`parentId`)"
                )
            }
        }

        internal val MIGRATIONS: Array<Migration> = arrayOf(
            MIGRATION_1_2,
            MIGRATION_2_3,
            MIGRATION_3_4,
            MIGRATION_4_5,
            MIGRATION_5_6,
            MIGRATION_6_7,
        )

        @Volatile
        private var instance: CaptureDatabase? = null

        fun get(context: Context): CaptureDatabase =
            instance ?: synchronized(this) {
                instance ?: Room.databaseBuilder(
                    context.applicationContext,
                    CaptureDatabase::class.java,
                    DB_NAME,
                )
                    .addMigrations(*MIGRATIONS)
                    .build()
                    .also { instance = it }
            }
    }
}
