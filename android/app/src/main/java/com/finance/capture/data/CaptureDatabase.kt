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
    ],
    version = 6,
    exportSchema = false,
)
abstract class CaptureDatabase : RoomDatabase() {

    abstract fun pendingExpenseDao(): PendingExpenseDao

    abstract fun pendingPhotoDao(): PendingPhotoDao

    abstract fun batchStatusDao(): BatchStatusDao

    abstract fun expenseSummaryDao(): ExpenseSummaryDao

    abstract fun purchaseHintDao(): PurchaseHintDao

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

        internal val MIGRATIONS: Array<Migration> = arrayOf(
            MIGRATION_1_2,
            MIGRATION_2_3,
            MIGRATION_3_4,
            MIGRATION_4_5,
            MIGRATION_5_6,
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
