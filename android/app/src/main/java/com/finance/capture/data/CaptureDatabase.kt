package com.finance.capture.data

import android.content.Context
import androidx.room.Database
import androidx.room.Room
import androidx.room.RoomDatabase
import androidx.room.migration.Migration
import androidx.sqlite.db.SupportSQLiteDatabase

@Database(
    entities = [PendingExpense::class, PendingPhoto::class],
    version = 2,
    exportSchema = false,
)
abstract class CaptureDatabase : RoomDatabase() {

    abstract fun pendingExpenseDao(): PendingExpenseDao

    abstract fun pendingPhotoDao(): PendingPhotoDao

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

        @Volatile
        private var instance: CaptureDatabase? = null

        fun get(context: Context): CaptureDatabase =
            instance ?: synchronized(this) {
                instance ?: Room.databaseBuilder(
                    context.applicationContext,
                    CaptureDatabase::class.java,
                    DB_NAME,
                )
                    .addMigrations(MIGRATION_1_2)
                    .build()
                    .also { instance = it }
            }
    }
}
