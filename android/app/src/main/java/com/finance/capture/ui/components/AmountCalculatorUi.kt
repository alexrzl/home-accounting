package com.finance.capture.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.finance.capture.data.AmountCalculator
import com.finance.capture.ui.format.formatMoney

/**
 * Калькулятор, который открывается по значку у поля суммы. Применяет к полю
 * уже вычисленный результат (или просто число), поэтому родительский экран
 * продолжает работать с обычной строкой поля.
 */
@Composable
fun CalculatorDialog(
    value: String,
    onDismiss: () -> Unit,
    onApply: (String) -> Unit,
) {
    var expression by remember(value) { mutableStateOf(AmountCalculator.sanitizeInput(value)) }
    val parsed = remember(expression) { AmountCalculator.parse(expression) }
    val preview = when {
        expression.isBlank() -> "Введите сумму"
        parsed == null -> "Проверьте выражение"
        AmountCalculator.hasOperators(expression) -> "= ${formatMoney(parsed, "RUB")}"
        else -> formatMoney(parsed, "RUB")
    }
    val keyRows = listOf(
        listOf("C", "(", ")", "⌫"),
        listOf("7", "8", "9", "÷"),
        listOf("4", "5", "6", "×"),
        listOf("1", "2", "3", "−"),
        listOf("0", ",", "=", "+"),
    )

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Surface(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 18.dp),
            shape = RoundedCornerShape(26.dp),
            color = MaterialTheme.colorScheme.surface,
            shadowElevation = 12.dp,
        ) {
            Column(
                modifier = Modifier.padding(18.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text(
                    text = "Калькулятор",
                    style = MaterialTheme.typography.titleLarge,
                    color = MaterialTheme.colorScheme.onSurface,
                )
                Surface(
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(16.dp),
                    color = MaterialTheme.colorScheme.surfaceVariant,
                ) {
                    Column(
                        modifier = Modifier.padding(horizontal = 14.dp, vertical = 12.dp),
                        verticalArrangement = Arrangement.spacedBy(3.dp),
                    ) {
                        Text(
                            text = expression.ifBlank { "0" },
                            style = MaterialTheme.typography.headlineMedium,
                            color = MaterialTheme.colorScheme.onSurface,
                            maxLines = 2,
                        )
                        Text(
                            text = preview,
                            style = MaterialTheme.typography.bodyMedium,
                            color = when {
                                expression.isBlank() -> MaterialTheme.colorScheme.onSurfaceVariant
                                parsed == null -> MaterialTheme.colorScheme.error
                                else -> MaterialTheme.colorScheme.primary
                            },
                        )
                    }
                }
                keyRows.forEach { row ->
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(7.dp),
                    ) {
                        row.forEach { token ->
                            CalculatorKey(
                                token = token,
                                enabled = token != "=" || parsed != null,
                                onClick = {
                                    expression = AmountCalculator.sanitizeInput(
                                        when (token) {
                                            "C" -> ""
                                            "⌫" -> AmountCalculator.appendToken(expression, "⌫")
                                            "=" -> parsed?.let(AmountCalculator::formatInput) ?: expression
                                            else -> AmountCalculator.appendToken(expression, token)
                                        },
                                    )
                                },
                                modifier = Modifier.weight(1f),
                            )
                        }
                    }
                }
                GradientButton(
                    text = "Готово",
                    onClick = { parsed?.let { onApply(AmountCalculator.formatInput(it)) } },
                    enabled = expression.isNotBlank() && parsed != null,
                )
            }
        }
    }
}

@Composable
private fun CalculatorKey(
    token: String,
    enabled: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val isEquals = token == "="
    val isOperator = token in setOf("+", "−", "×", "÷")
    val background = when {
        isEquals -> MaterialTheme.colorScheme.primary
        isOperator -> MaterialTheme.colorScheme.primaryContainer
        token in setOf("C", "⌫", "(", ")") -> MaterialTheme.colorScheme.surfaceVariant
        else -> MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.55f)
    }
    val foreground = when {
        isEquals -> MaterialTheme.colorScheme.onPrimary
        isOperator -> MaterialTheme.colorScheme.onPrimaryContainer
        else -> MaterialTheme.colorScheme.onSurface
    }
    Box(
        modifier = modifier
            .height(46.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(background)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = token,
            style = MaterialTheme.typography.titleMedium,
            color = foreground.copy(alpha = if (enabled) 1f else 0.4f),
        )
    }
}
