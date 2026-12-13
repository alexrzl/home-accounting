package com.finance.capture.data

import androidx.room.Dao
import androidx.room.Entity
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.PrimaryKey
import androidx.room.Query
import kotlinx.coroutines.flow.Flow
import org.json.JSONArray
import org.json.JSONObject

/**
 * Месячная сводка расходов из outbox ПК (`home-finance/outbox/summary.json`,
 * аддитивное расширение контракта §7.4). Суммы уже приведены к базовой валюте
 * домохозяйства; Android только кэширует и рисует.
 */
data class ExpenseSummary(
    val baseCurrency: String,
    val months: List<MonthExpenses>,
) {
    fun forMonth(month: String): MonthExpenses? = months.firstOrNull { it.month == month }
}

data class MonthExpenses(
    val month: String,
    val total: Double,
    val categories: List<CategoryExpense>,
)

data class CategoryExpense(
    val name: String,
    val amount: Double,
    val color: String? = null,
)

/** Room-кэш последней сводки: одна строка, чтобы экран «Чеки» работал офлайн. */
@Entity(tableName = "expense_summary")
data class ExpenseSummaryEntity(
    @PrimaryKey val id: Int = SINGLETON_ID,
    val json: String,
    val updatedAt: String,
) {
    companion object {
        const val SINGLETON_ID = 1
    }
}

@Dao
interface ExpenseSummaryDao {
    @Query("SELECT * FROM expense_summary WHERE id = 1")
    fun observe(): Flow<ExpenseSummaryEntity?>

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsert(entity: ExpenseSummaryEntity)
}

object ExpenseSummaryParser {

    fun parse(json: String): ExpenseSummary {
        val obj = JSONObject(json)
        val monthsArray = obj.optJSONArray("months") ?: JSONArray()
        val months = buildList {
            for (i in 0 until monthsArray.length()) {
                val month = monthsArray.optJSONObject(i) ?: continue
                val categoriesArray = month.optJSONArray("categories") ?: JSONArray()
                val categories = buildList {
                    for (j in 0 until categoriesArray.length()) {
                        val category = categoriesArray.optJSONObject(j) ?: continue
                        add(
                            CategoryExpense(
                                name = category.optString("name", "Без категории"),
                                amount = category.optDouble("amount", 0.0),
                                color = category.nullableString("color"),
                            ),
                        )
                    }
                }
                add(
                    MonthExpenses(
                        month = month.optString("month", ""),
                        total = month.optDouble("total", 0.0),
                        categories = categories,
                    ),
                )
            }
        }
        return ExpenseSummary(
            baseCurrency = obj.optString("base_currency", "RUB"),
            months = months,
        )
    }

    private fun JSONObject.nullableString(key: String): String? =
        if (!has(key) || isNull(key)) null else optString(key)
}
