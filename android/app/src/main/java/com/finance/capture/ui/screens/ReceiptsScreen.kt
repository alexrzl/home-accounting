package com.finance.capture.ui.screens

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.finance.capture.cloud.BatchCard
import com.finance.capture.cloud.StatusRepository
import com.finance.capture.data.CategoryExpense
import com.finance.capture.data.ExpenseSummary
import com.finance.capture.data.MonthExpenses
import com.finance.capture.data.NoteRepository
import com.finance.capture.data.NoteRules
import com.finance.capture.data.NoteSendEntity
import com.finance.capture.ui.components.FinanceCard
import com.finance.capture.ui.components.GradientButton
import com.finance.capture.ui.components.IconTile
import com.finance.capture.ui.components.StatusBadge
import com.finance.capture.ui.format.formatMoney
import com.finance.capture.ui.format.monthName
import com.finance.capture.ui.format.percentOf
import com.finance.capture.ui.icons.FinanceIcons
import com.finance.capture.ui.status.BatchGroup
import com.finance.capture.ui.status.StatusKind
import com.finance.capture.ui.status.filesLabel
import com.finance.capture.ui.status.formatBatchDate
import com.finance.capture.ui.status.receiptWord
import com.finance.capture.ui.status.statusGroup
import com.finance.capture.ui.status.statusKind
import com.finance.capture.ui.status.statusLabel
import com.finance.capture.ui.status.statusPalette
import com.finance.capture.ui.theme.LocalFinanceColors
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.time.LocalDate

private enum class ReceiptFilter(val label: String) {
    All("Все"),
    Pending("В очереди"),
    Error("Ошибка"),
}

/**
 * Экран «Чеки» (макет 2): сводка по статусам, фильтры и список батчей.
 * Денежной суммы здесь нет намеренно: BatchCard её не содержит, а придумывать
 * локальную сумму по очереди — значит показывать неполные данные.
 */
@Composable
fun ReceiptsScreen(
    repository: StatusRepository?,
    onScan: () -> Unit,
    onOpenDetail: (BatchCard) -> Unit,
    noteRepository: NoteRepository? = null,
) {
    val source = remember(repository) {
        repository?.observeBatches() ?: flowOf(emptyList<BatchCard>())
    }
    val batches by source.collectAsState(initial = emptyList())
    val summarySource = remember(repository) {
        repository?.observeSummary() ?: flowOf<ExpenseSummary?>(null)
    }
    val summary by summarySource.collectAsState(initial = null)
    val noteSource = remember(noteRepository) {
        noteRepository?.observeSends() ?: flowOf(emptyList<NoteSendEntity>())
    }
    val noteSends by noteSource.collectAsState(initial = emptyList())
    val monthKey = remember { LocalDate.now().toString().take(7) }
    val month = remember(summary, monthKey) { summary?.forMonth(monthKey) }
    val monthReceiptCount = remember(batches, monthKey) {
        batches.count { it.date.startsWith(monthKey) }
    }
    val scope = rememberCoroutineScope()
    var query by rememberSaveable { mutableStateOf("") }
    var searchOpen by rememberSaveable { mutableStateOf(false) }
    var filter by rememberSaveable { mutableStateOf(ReceiptFilter.All) }
    var refreshing by remember { mutableStateOf(false) }
    var refreshMessage by remember { mutableStateOf<String?>(null) }

    val counts = remember(batches) { batches.groupingBy { statusGroup(it.status) }.eachCount() }
    val filtered = batches.filter { batch ->
        val matchesFilter = when (filter) {
            ReceiptFilter.All -> true
            ReceiptFilter.Pending -> statusGroup(batch.status) == BatchGroup.Pending
            ReceiptFilter.Error -> statusGroup(batch.status) == BatchGroup.Error
        }
        val matchesQuery = query.isBlank() ||
            batch.batchId.contains(query, ignoreCase = true) ||
            statusLabel(batch.status).contains(query, ignoreCase = true) ||
            batch.date.contains(query, ignoreCase = true)
        matchesFilter && matchesQuery
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 20.dp),
    ) {
        Spacer(modifier = Modifier.height(4.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(
                text = "Мои чеки",
                style = MaterialTheme.typography.headlineMedium,
                color = MaterialTheme.colorScheme.onBackground,
            )
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (repository != null) {
                    val target = repository
                    IconButton(
                        enabled = !refreshing,
                        onClick = {
                            scope.launch {
                                refreshing = true
                                val result = withContext(Dispatchers.IO) {
                                    runCatching { target.refresh() }
                                }
                                refreshMessage = result.fold(
                                    onSuccess = { report ->
                                        buildString {
                                            append("Обновлено статусов: ${report.updated}")
                                            if (report.failed > 0) append(", ошибок: ${report.failed}")
                                        }
                                    },
                                    onFailure = { "Ошибка обновления: ${it.message}" },
                                )
                                refreshing = false
                            }
                        },
                    ) {
                        if (refreshing) {
                            CircularProgressIndicator(
                                modifier = Modifier.size(18.dp),
                                strokeWidth = 2.dp,
                            )
                        } else {
                            Icon(
                                imageVector = FinanceIcons.Sync,
                                contentDescription = "Обновить статусы",
                                tint = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                }
                IconButton(onClick = { searchOpen = !searchOpen; if (!searchOpen) query = "" }) {
                    Icon(
                        imageVector = FinanceIcons.Search,
                        contentDescription = "Поиск по чекам",
                        tint = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        }

        if (searchOpen) {
            OutlinedTextField(
                value = query,
                onValueChange = { query = it.take(40) },
                singleLine = true,
                placeholder = { Text("Батч, статус или дата") },
                modifier = Modifier.fillMaxWidth(),
                shape = MaterialTheme.shapes.small,
                colors = OutlinedTextFieldDefaults.colors(
                    focusedBorderColor = MaterialTheme.colorScheme.primary,
                    unfocusedBorderColor = MaterialTheme.colorScheme.outlineVariant,
                ),
            )
            Spacer(modifier = Modifier.height(10.dp))
        }

        FinanceCard(modifier = Modifier.padding(top = 6.dp)) {
            val currentMonth = month
            if (currentMonth != null && currentMonth.total > 0.0) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = "Расходы за месяц",
                            style = MaterialTheme.typography.labelMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        Spacer(modifier = Modifier.height(3.dp))
                        Text(
                            text = formatMoney(
                                currentMonth.total,
                                summary?.baseCurrency ?: "RUB",
                            ),
                            style = MaterialTheme.typography.displayLarge,
                            color = MaterialTheme.colorScheme.onSurface,
                        )
                        Spacer(modifier = Modifier.height(3.dp))
                        Text(
                            text = "${monthName(currentMonth.month)} · " +
                                "$monthReceiptCount ${receiptWord(monthReceiptCount)}",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    CategoryDonut(
                        month = currentMonth,
                        modifier = Modifier.size(92.dp),
                    )
                }

                Spacer(modifier = Modifier.height(12.dp))
                CategoryLegend(
                    month = currentMonth,
                )
            } else {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = "Чеков всего",
                            style = MaterialTheme.typography.labelMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        Spacer(modifier = Modifier.height(3.dp))
                        Text(
                            text = batches.size.toString(),
                            style = MaterialTheme.typography.displayLarge,
                            color = MaterialTheme.colorScheme.onSurface,
                        )
                        Spacer(modifier = Modifier.height(3.dp))
                        Text(
                            text = "Суммы и категории — после обработки на ПК",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    StatusDonut(
                        counts = counts,
                        total = batches.size,
                        modifier = Modifier.size(92.dp),
                    )
                }

                Spacer(modifier = Modifier.height(12.dp))
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        LegendItem(BatchGroup.Uploaded, counts[BatchGroup.Uploaded] ?: 0, Modifier.weight(1f))
                        LegendItem(BatchGroup.Pending, counts[BatchGroup.Pending] ?: 0, Modifier.weight(1f))
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        LegendItem(BatchGroup.Error, counts[BatchGroup.Error] ?: 0, Modifier.weight(1f))
                        LegendItem(BatchGroup.Review, counts[BatchGroup.Review] ?: 0, Modifier.weight(1f))
                    }
                }
            }
        }

        if (noteSends.isNotEmpty()) {
            val notePurchases = noteSends.filter { it.kind == NoteSendEntity.KIND_PURCHASE }
            val noteTotal = notePurchases.sumOf { NoteRules.currentAmount(it, noteSends) }
            Spacer(modifier = Modifier.height(10.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    text = "Из заметок · ${noteSends.size}",
                    style = MaterialTheme.typography.titleSmall,
                    color = MaterialTheme.colorScheme.onSurface,
                )
                Text(
                    text = "итого ${formatMoney(noteTotal, "RUB")}",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            Spacer(modifier = Modifier.height(6.dp))
            LazyRow(horizontalArrangement = Arrangement.spacedBy(9.dp)) {
                items(noteSends.sortedBy { it.createdAt }, key = { it.id }) { send ->
                    NoteDocCard(send)
                }
            }
        }

        Spacer(modifier = Modifier.height(12.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(7.dp)) {
            ReceiptFilter.entries.forEach { option ->
                val count = when (option) {
                    ReceiptFilter.All -> batches.size
                    ReceiptFilter.Pending -> counts[BatchGroup.Pending] ?: 0
                    ReceiptFilter.Error -> counts[BatchGroup.Error] ?: 0
                }
                FilterChip(
                    text = if (option == ReceiptFilter.All) option.label else "${option.label} $count",
                    selected = filter == option,
                    onClick = { filter = option },
                )
            }
        }

        refreshMessage?.let { message ->
            Text(
                text = message,
                modifier = Modifier.padding(top = 6.dp, start = 2.dp),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }

        Spacer(modifier = Modifier.height(10.dp))
        if (repository == null) {
            EmptyBlock(
                title = "Облако не настроено",
                text = "Статусы чеков приходят через облако. Откройте «Синк» и спарьте телефон с ПК.",
            )
        } else if (batches.isEmpty()) {
            EmptyBlock(
                title = "Пока нет чеков",
                text = "Отсканируйте первый чек — после отправки он появится здесь со статусом.",
                action = onScan,
            )
        } else if (filtered.isEmpty()) {
            EmptyBlock(
                title = "Ничего не найдено",
                text = "Смените фильтр или запрос.",
            )
        } else {
            LazyColumn(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                items(filtered, key = { it.batchId }) { batch ->
                    ReceiptRow(batch = batch, onClick = { onOpenDetail(batch) })
                }
                item { Spacer(modifier = Modifier.height(88.dp)) }
            }
        }
    }
}

@Composable
private fun NoteDocCard(send: NoteSendEntity) {
    val correction = send.kind == NoteSendEntity.KIND_CORRECTION
    val finance = LocalFinanceColors.current
    val palette = if (correction) finance.warning else finance.info
    val uploaded = send.uploadStatus == NoteSendEntity.STATUS_UPLOADED
    val failed = send.uploadStatus == NoteSendEntity.STATUS_FAILED
    val badgeKind = when {
        failed -> StatusKind.Danger
        !uploaded -> StatusKind.Warning
        correction -> StatusKind.Info
        else -> StatusKind.Success
    }
    val badgeText = when {
        failed -> "Ошибка"
        !uploaded -> "В очереди"
        correction -> "Скорректировано"
        else -> "Отправлено"
    }
    val amount = if (correction) send.delta ?: 0.0 else send.amount
    val title = if (correction) "Корректировка · ${send.noteTitle}" else send.noteTitle
    Row(
        modifier = Modifier
            .width(312.dp)
            .clip(MaterialTheme.shapes.medium)
            .background(MaterialTheme.colorScheme.surface)
            .border(
                width = 1.dp,
                color = MaterialTheme.colorScheme.outlineVariant,
                shape = MaterialTheme.shapes.medium,
            )
            .padding(horizontal = 11.dp, vertical = 9.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        IconTile(
            icon = if (correction) FinanceIcons.Edit else FinanceIcons.Note,
            tint = palette.fg,
            background = palette.bg,
            size = 40.dp,
        )
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = title,
                style = MaterialTheme.typography.titleSmall,
                color = MaterialTheme.colorScheme.onSurface,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            Spacer(Modifier.height(2.dp))
            Text(
                text = formatBatchDate(send.createdAt),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        Column(
            horizontalAlignment = Alignment.End,
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Text(
                text = formatMoney(amount, "RUB"),
                style = MaterialTheme.typography.titleSmall,
                color = if (correction) palette.fg else MaterialTheme.colorScheme.onSurface,
            )
            StatusBadge(kind = badgeKind, text = badgeText)
        }
    }
}

@Composable
private fun ReceiptRow(batch: BatchCard, onClick: () -> Unit) {
    val group = statusGroup(batch.status)
    val palette = statusPalette(statusKind(group))
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(MaterialTheme.shapes.medium)
            .background(MaterialTheme.colorScheme.surface)
            .border(
                width = 1.dp,
                color = MaterialTheme.colorScheme.outlineVariant,
                shape = MaterialTheme.shapes.medium,
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 11.dp, vertical = 9.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(11.dp),
    ) {
        IconTile(
            icon = FinanceIcons.Receipt,
            tint = palette.fg,
            background = palette.bg,
            size = 42.dp,
        )
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = formatBatchDate(batch.date),
                style = MaterialTheme.typography.titleSmall,
                color = MaterialTheme.colorScheme.onSurface,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Spacer(modifier = Modifier.height(2.dp))
            Text(
                text = filesLabel(batch.fileCount),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        Column(
            horizontalAlignment = Alignment.End,
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            batch.total?.let { total ->
                Text(
                    text = formatMoney(total, batch.currency ?: "RUB"),
                    style = MaterialTheme.typography.titleSmall,
                    color = MaterialTheme.colorScheme.onSurface,
                )
            }
            StatusBadge(kind = statusKind(group), text = statusLabel(batch.status))
        }
    }
}

@Composable
private fun LegendItem(group: BatchGroup, count: Int, modifier: Modifier = Modifier) {
    val palette = statusPalette(statusKind(group))
    Row(
        modifier = modifier,
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(5.dp),
    ) {
        Box(
            modifier = Modifier
                .size(7.dp)
                .clip(RoundedCornerShape(2.dp))
                .background(palette.dot),
        )
        Text(
            text = "${groupLabel(group)} $count",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

private fun groupLabel(group: BatchGroup): String = when (group) {
    BatchGroup.Uploaded -> "Загружено"
    BatchGroup.Pending -> "В очереди"
    BatchGroup.Error -> "Ошибки"
    BatchGroup.Review -> "Проверить"
}

@Composable
private fun FilterChip(text: String, selected: Boolean, onClick: () -> Unit) {
    Box(
        modifier = Modifier
            .height(30.dp)
            .clip(RoundedCornerShape(999.dp))
            .background(
                if (selected) MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.surface,
            )
            .border(
                width = 1.dp,
                color = if (selected) Color.Transparent else MaterialTheme.colorScheme.outlineVariant,
                shape = RoundedCornerShape(999.dp),
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 11.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = text,
            style = MaterialTheme.typography.labelMedium,
            color = if (selected) {
                MaterialTheme.colorScheme.surface
            } else {
                MaterialTheme.colorScheme.onSurfaceVariant
            },
            maxLines = 1,
        )
    }
}

@Composable
private fun StatusDonut(
    counts: Map<BatchGroup, Int>,
    total: Int,
    modifier: Modifier = Modifier,
    ringWidth: Dp = 14.dp,
) {
    val track = MaterialTheme.colorScheme.surfaceVariant
    val palette = BatchGroup.entries.associateWith { statusPalette(statusKind(it)) }

    Box(modifier = modifier, contentAlignment = Alignment.Center) {
        Canvas(modifier = Modifier.fillMaxSize()) {
            val stroke = ringWidth.toPx()
            val size = Size(this.size.width - stroke, this.size.height - stroke)
            val topLeft = Offset(stroke / 2f, stroke / 2f)
            drawArc(
                color = track,
                startAngle = -90f,
                sweepAngle = 360f,
                useCenter = false,
                topLeft = topLeft,
                size = size,
                style = Stroke(width = stroke, cap = StrokeCap.Butt),
            )
            if (total > 0) {
                var angle = -90f
                BatchGroup.entries.forEach { group ->
                    val count = counts[group] ?: 0
                    if (count > 0) {
                        val sweep = 360f * count / total
                        drawArc(
                            color = palette.getValue(group).dot,
                            startAngle = angle,
                            sweepAngle = sweep,
                            useCenter = false,
                            topLeft = topLeft,
                            size = size,
                            style = Stroke(width = stroke, cap = StrokeCap.Butt),
                        )
                        angle += sweep
                    }
                }
            }
        }
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            Text(
                text = total.toString(),
                style = MaterialTheme.typography.headlineSmall,
                color = MaterialTheme.colorScheme.onSurface,
            )
            Text(
                text = receiptWord(total),
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

@Composable
private fun CategoryDonut(
    month: MonthExpenses,
    modifier: Modifier = Modifier,
    ringWidth: Dp = 14.dp,
) {
    val track = MaterialTheme.colorScheme.surfaceVariant
    val total = month.total

    Box(modifier = modifier) {
        Canvas(modifier = Modifier.fillMaxSize()) {
            val stroke = ringWidth.toPx()
            val size = Size(this.size.width - stroke, this.size.height - stroke)
            val topLeft = Offset(stroke / 2f, stroke / 2f)
            drawArc(
                color = track,
                startAngle = -90f,
                sweepAngle = 360f,
                useCenter = false,
                topLeft = topLeft,
                size = size,
                style = Stroke(width = stroke, cap = StrokeCap.Butt),
            )
            if (total > 0.0) {
                var angle = -90f
                month.categories.forEachIndexed { index, category ->
                    if (category.amount <= 0.0) return@forEachIndexed
                    val sweep = 360f * (category.amount / total).toFloat()
                    drawArc(
                        color = categoryColor(category, index),
                        startAngle = angle,
                        sweepAngle = sweep,
                        useCenter = false,
                        topLeft = topLeft,
                        size = size,
                        style = Stroke(width = stroke, cap = StrokeCap.Butt),
                    )
                    angle += sweep
                }
            }
        }
    }
}

private data class LegendEntry(
    val name: String,
    val percent: Int,
    val color: Color,
)

@Composable
private fun CategoryLegend(month: MonthExpenses) {
    val outline = MaterialTheme.colorScheme.outline
    val entries = buildList {
        month.categories.take(4).forEachIndexed { index, category ->
            add(
                LegendEntry(
                    name = category.name,
                    percent = percentOf(category.amount, month.total),
                    color = categoryColor(category, index),
                ),
            )
        }
        val rest = month.categories.drop(4).sumOf { it.amount }
        if (rest > 0.0) {
            add(
                LegendEntry(
                    name = "Другое",
                    percent = percentOf(rest, month.total),
                    color = outline,
                ),
            )
        }
    }
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        entries.chunked(2).forEach { row ->
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                row.forEach { entry ->
                    Row(
                        modifier = Modifier.weight(1f),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(5.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .size(7.dp)
                                .clip(RoundedCornerShape(2.dp))
                                .background(entry.color),
                        )
                        Text(
                            text = "${entry.name} ${entry.percent}%",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
                if (row.size == 1) Spacer(modifier = Modifier.weight(1f))
            }
        }
    }
}

private val CATEGORY_PALETTE = listOf(
    Color(0xFF5B3DF5),
    Color(0xFFF59E0B),
    Color(0xFF2E6BE6),
    Color(0xFF12A150),
    Color(0xFFE5484D),
)

private fun categoryColor(category: CategoryExpense, index: Int): Color {
    val custom = category.color?.let { hex ->
        runCatching { Color(android.graphics.Color.parseColor(hex)) }.getOrNull()
    }
    return custom ?: CATEGORY_PALETTE[index % CATEGORY_PALETTE.size]
}

@Composable
private fun EmptyBlock(
    title: String,
    text: String,
    action: (() -> Unit)? = null,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 28.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(9.dp),
    ) {
        Box(
            modifier = Modifier
                .size(88.dp)
                .clip(RoundedCornerShape(28.dp))
                .background(MaterialTheme.colorScheme.primaryContainer),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = FinanceIcons.Receipt,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.primary,
                modifier = Modifier.size(40.dp),
            )
        }
        Text(
            text = title,
            style = MaterialTheme.typography.headlineSmall,
            color = MaterialTheme.colorScheme.onBackground,
        )
        Text(
            text = text,
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(horizontal = 24.dp),
        )
        if (action != null) {
            Spacer(modifier = Modifier.height(4.dp))
            GradientButton(
                text = "Сканировать чек",
                icon = FinanceIcons.Camera,
                onClick = action,
            )
        }
    }
}
