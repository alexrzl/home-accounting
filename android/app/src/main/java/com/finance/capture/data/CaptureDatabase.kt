package com.finance.capture.data

import android.content.Context
import androidx.room.Database
import androidx.room.Room
import androidx.room.RoomDatabase

@Database(
    entities = [PendingExpense::class],
    version = 1,
    exportSchema = false,
)
abstract class CaptureDatabase : RoomDatabase() {

    abstract fun pendingExpenseDao(): PendingExpenseDao

    companion object {
        private const val DB_NAME = "capture.db"

        @Volatile
        private var instance: CaptureDatabase? = null

        fun get(context: Context): CaptureDatabase =
            instance ?: synchronized(this) {
                instance ?: Room.databaseBuilder(
                    context.applicationContext,
                    CaptureDatabase::class.java,
                    DB_NAME,
                ).build().also { instance = it }
            }
    }
}
