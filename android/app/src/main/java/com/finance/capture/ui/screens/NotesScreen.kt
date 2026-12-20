package com.finance.capture.ui.screens

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.HorizontalDivider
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.finance.capture.data.NoteEntity
import com.finance.capture.data.NoteItemEntity
import com.finance.capture.data.NoteRepository
import com.finance.capture.data.NoteRules
import com.finance.capture.data.NoteSendEntity
import com.finance.capture.data.AmountCalculator
import com.finance.capture.ui.components.CalculatorDialog
import com.finance.capture.ui.components.FinanceCard
import com.finance.capture.ui.components.GradientButton
import com.finance.capture.ui.components.SectionLabel
import com.finance.capture.ui.components.SoftButton
import com.finance.capture.ui.components.StatusBadge
import com.finance.capture.ui.format.formatMoney
import com.finance.capture.ui.icons.FinanceIcons
import com.finance.capture.ui.status.StatusKind
import com.finance.capture.ui.status.formatBatchDate
import com.finance.capture.ui.theme.LocalFinanceColors
import com.finance.capture.ui.theme.StatusColor
import kotlinx.coroutines.launch
import java.time.Instant
import java.time.ZoneId
import java.util.Locale

private enum class NotesFilter(val label: String) {
    All("Все"),
    Active("Активные"),
    Sent("Отправленные"),
}

/**
 * Вкладка «Заметки» (утверждённый макет design/android-notes).
 * Навигация внутри вкладки: список → заметка. Открытие/создание — через state,
 * без отдельной библиотеки навигации.
 */
@Composable
fun NotesScreen(
    repository: NoteRepository,
    onUploadNeeded: () -> Unit,
    onMessage: (String) -> Unit,
) {
    val notes by repository.observeNotes().collectAsState(initial = emptyList())
    val items by repository.observeItems().collectAsState(initial = emptyList())
    val sends by repository.observeSends().collectAsState(initial = emptyList())
    var selectedNoteId by rememberSaveable { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()

    if (selectedNoteId == null) {
        Box(Modifier.fillMaxSize()) {
            NotesListScreen(
                notes = notes,
                items = items,
                sends = sends,
                onCreate = {
                    scope.launch {
                        selectedNoteId = repository.createNote()
                    }
                },
                onOpen = { selectedNoteId = it },
            )
            FloatingActionButton(
                onClick = {
                    scope.launch {
                        selectedNoteId = repository.createNote()
                    }
                },
                modifier = Modifier
                    .align(Alignment.BottomEnd)
                    .padding(end = 18.dp, bottom = 16.dp),
                containerColor = MaterialTheme.colorScheme.primary,
                contentColor = MaterialTheme.colorScheme.onPrimary,
                shape = CircleShape,
            ) {
                Icon(
                    FinanceIcons.Plus,
                    contentDescription = "Новая заметка",
                    modifier = Modifier.size(26.dp),
                )
            }
        }
    } else {
        val note = notes.firstOrNull { it.id == selectedNoteId }
        if (note == null) {
            Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                Text("Загрузка…", color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        } else {
            BackHandler { selectedNoteId = null }
            NoteDetailScreen(
                repository = repository,
                note = note,
                items = items.filter { it.noteId == note.id },
                sends = sends,
                onBack = { selectedNoteId = null },
                onUploadNeeded = onUploadNeeded,
                onMessage = onMessage,
            )
        }
    }
}

@Composable
private fun NotesListScreen(
    notes: List<NoteEntity>,
    items: List<NoteItemEntity>,
    sends: List<NoteSendEntity>,
    onCreate: () -> Unit,
    onOpen: (String) -> Unit,
) {
    var filter by rememberSaveable { mutableStateOf(NotesFilter.All) }
    val itemsByNote = remember(items) { items.groupBy { it.noteId } }
    val sendsByNote = remember(sends) { sends.groupBy { it.noteId } }
    val activeCount = notes.count { note ->
        itemsByNote[note.id].orEmpty().any { it.status != NoteItemEntity.STATUS_SENT }
    }
    val sentCount = notes.size - activeCount
    val filtered = notes.filter { note ->
        val noteItems = itemsByNote[note.id].orEmpty()
        when (filter) {
            NotesFilter.All -> true
            NotesFilter.Active -> noteItems.any { it.status != NoteItemEntity.STATUS_SENT }
            NotesFilter.Sent -> noteItems.isNotEmpty() && noteItems.all { it.status == NoteItemEntity.STATUS_SENT }
        }
    }

    Column(Modifier.fillMaxSize()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(
                text = "Заметки",
                style = MaterialTheme.typography.headlineMedium,
                color = MaterialTheme.colorScheme.onBackground,
            )
        }
        Spacer(Modifier.height(10.dp))
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp),
            horizontalArrangement = Arrangement.spacedBy(7.dp),
        ) {
            NotesFilterChip("Все ${notes.size}", filter == NotesFilter.All) { filter = NotesFilter.All }
            NotesFilterChip("Активные $activeCount", filter == NotesFilter.Active) { filter = NotesFilter.Active }
            NotesFilterChip("Отправленные $sentCount", filter == NotesFilter.Sent) { filter = NotesFilter.Sent }
        }
        Spacer(Modifier.height(10.dp))
        if (notes.isEmpty()) {
            NotesEmptyState(onCreate)
        } else if (filtered.isEmpty()) {
            Box(Modifier.fillMaxSize().padding(24.dp), contentAlignment = Alignment.Center) {
                Text(
                    "В этом фильтре заметок нет",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        } else {
            LazyColumn(
                modifier = Modifier
                    .weight(1f)
                    .padding(horizontal = 20.dp),
                verticalArrangement = Arrangement.spacedBy(11.dp),
            ) {
                items(filtered, key = { it.id }) { note ->
                    NoteListCard(
                        note = note,
                        items = itemsByNote[note.id].orEmpty(),
                        sends = sendsByNote[note.id].orEmpty(),
                        onClick = { onOpen(note.id) },
                    )
                }
                item { Spacer(Modifier.height(96.dp)) }
            }
        }
    }
}

@Composable
private fun NotesEmptyState(onCreate: () -> Unit) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 28.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Box(
            modifier = Modifier
                .size(88.dp)
                .clip(RoundedCornerShape(28.dp))
                .background(MaterialTheme.colorScheme.primaryContainer),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                FinanceIcons.Note,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.primary,
                modifier = Modifier.size(36.dp),
            )
        }
        Spacer(Modifier.height(14.dp))
        Text("Заметок пока нет", style = MaterialTheme.typography.titleMedium)
        Spacer(Modifier.height(6.dp))
        Text(
            "Создайте список покупок, отмечайте купленное и отправляйте одной суммой.",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Spacer(Modifier.height(16.dp))
        Box(Modifier.width(220.dp)) {
            GradientButton("Новая заметка", onClick = onCreate, icon = FinanceIcons.Plus)
        }
    }
}

@Composable
private fun NotesFilterChip(text: String, selected: Boolean, onClick: () -> Unit) {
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
            color = if (selected) MaterialTheme.colorScheme.surface else MaterialTheme.colorScheme.onSurfaceVariant,
            maxLines = 1,
        )
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun NoteListCard(
    note: NoteEntity,
    items: List<NoteItemEntity>,
    sends: List<NoteSendEntity>,
    onClick: () -> Unit,
) {
    val purchases = sends.filter { it.kind == NoteSendEntity.KIND_PURCHASE }
    val lastPurchase = purchases.maxByOrNull { it.createdAt }
    val sent = items.count { it.status == NoteItemEntity.STATUS_SENT }
    val bought = items.count { it.status == NoteItemEntity.STATUS_BOUGHT }
    val open = items.count { it.status == NoteItemEntity.STATUS_OPEN }
    val currentTotal = purchases.sumOf { NoteRules.currentAmount(it, sends) }
    val corrected = sends.any { it.kind == NoteSendEntity.KIND_CORRECTION }
    val meta = buildString {
        if (sent > 0) append("Отправлено $sent из ${items.size}")
        if (bought > 0) {
            if (isNotEmpty()) append(" · ")
            append("куплено $bought")
        }
        if (open > 0 && bought == 0 && sent == 0) append("Купить ${items.size}")
        if (isNotEmpty()) append(" · ")
        append("осталось ${open + bought}")
    }
    FinanceCard(
        modifier = Modifier.clickable(onClick = onClick),
        padding = 15.dp,
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.Top,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(
                text = note.title,
                style = MaterialTheme.typography.titleMedium,
                color = MaterialTheme.colorScheme.onSurface,
                modifier = Modifier.weight(1f),
            )
            Icon(
                FinanceIcons.ChevronRight,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.size(18.dp),
            )
        }
        Spacer(Modifier.height(6.dp))
        Text(
            text = meta,
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            maxLines = 2,
        )
        if (lastPurchase != null) {
            val tags = NoteRules.tagsFromJson(lastPurchase.tagsJson)
            if (lastPurchase.groupName != null || tags.isNotEmpty()) {
                Spacer(Modifier.height(7.dp))
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                    verticalArrangement = Arrangement.spacedBy(5.dp),
                ) {
                    lastPurchase.groupName?.let { NoteTagChip(it, primary = true) }
                    tags.forEach { NoteTagChip("#$it") }
                }
            }
        }
        if (purchases.isNotEmpty()) {
            Spacer(Modifier.height(8.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    text = buildString {
                        append(formatMoney(currentTotal, "RUB"))
                        append(if (corrected) " · скорректировано" else " · отправлено")
                    },
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurface,
                    fontWeight = FontWeight.SemiBold,
                )
                Text(
                    text = formatNoteDay(note.createdAt),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        } else {
            Spacer(Modifier.height(8.dp))
            Text(
                text = formatNoteDay(note.createdAt),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

@Composable
private fun NoteTagChip(text: String, primary: Boolean = false) {
    val bg = if (primary) MaterialTheme.colorScheme.primaryContainer else MaterialTheme.colorScheme.surfaceVariant
    val fg = if (primary) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant
    Text(
        text = text,
        style = MaterialTheme.typography.labelSmall,
        color = fg,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
        modifier = Modifier
            .clip(RoundedCornerShape(999.dp))
            .background(bg)
            .padding(horizontal = 8.dp, vertical = 4.dp),
    )
}

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
private fun NoteDetailScreen(
    repository: NoteRepository,
    note: NoteEntity,
    items: List<NoteItemEntity>,
    sends: List<NoteSendEntity>,
    onBack: () -> Unit,
    onUploadNeeded: () -> Unit,
    onMessage: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()
    val openItems = items.filter { it.status == NoteItemEntity.STATUS_OPEN }
    val boughtItems = items.filter { it.status == NoteItemEntity.STATUS_BOUGHT }
    val noteSends = sends.filter { it.noteId == note.id }
    val purchases = noteSends
        .filter { it.kind == NoteSendEntity.KIND_PURCHASE }
        .sortedBy { it.createdAt }

    var newItemText by rememberSaveable { mutableStateOf("") }
    var showRename by remember { mutableStateOf(false) }
    var renameText by remember { mutableStateOf(note.title) }
    var showGroupSheet by remember { mutableStateOf(false) }
    var showAmountSheet by remember { mutableStateOf(false) }
    var correctionFor by remember { mutableStateOf<NoteSendEntity?>(null) }
    var selectedGroup by remember { mutableStateOf<String?>(null) }
    var selectedTags by remember { mutableStateOf(setOf<String>()) }
    var extraGroups by remember { mutableStateOf(listOf<String>()) }
    var extraTags by remember { mutableStateOf(listOf<String>()) }

    val groupOptions = remember(sends, extraGroups) {
        (NoteRules.defaultGroups + sends.mapNotNull { it.groupName } + extraGroups).distinct()
    }
    val tagOptions = remember(sends, extraTags) {
        NoteRules.normalizeTags(
            NoteRules.defaultTags + sends.flatMap { NoteRules.tagsFromJson(it.tagsJson) } + extraTags,
        )
    }

    fun addItem() {
        val text = newItemText
        if (text.trim().isEmpty()) return
        scope.launch {
            if (repository.addItem(note.id, text)) {
                newItemText = ""
            } else {
                onMessage("Не удалось добавить пункт")
            }
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 20.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = onBack) {
                Icon(FinanceIcons.Back, contentDescription = "Назад", tint = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            Text(
                "Заметка",
                style = MaterialTheme.typography.headlineSmall,
                color = MaterialTheme.colorScheme.onBackground,
                modifier = Modifier.weight(1f),
            )
        }
        LazyColumn(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(12.dp),
            contentPadding = PaddingValues(bottom = 8.dp),
        ) {
            item {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.Top,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            note.title,
                            style = MaterialTheme.typography.headlineMedium,
                            color = MaterialTheme.colorScheme.onBackground,
                        )
                        Spacer(Modifier.height(3.dp))
                        Text(
                            "${formatNoteDay(note.createdAt)} · ${items.size} ${noteItemWord(items.size)}",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    IconButton(onClick = {
                        renameText = note.title
                        showRename = true
                    }) {
                        Icon(
                            FinanceIcons.Edit,
                            contentDescription = "Изменить название",
                            tint = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.size(20.dp),
                        )
                    }
                }
            }

            if (boughtItems.isNotEmpty()) {
                item {
                    Surface(
                        shape = MaterialTheme.shapes.medium,
                        color = MaterialTheme.colorScheme.surfaceVariant,
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    "Куплено ${boughtItems.size} из ${items.size}",
                                    style = MaterialTheme.typography.titleSmall,
                                    color = MaterialTheme.colorScheme.onSurface,
                                )
                                Text(
                                    "Отмечено для отправки",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                            StatusBadge(StatusKind.Success, "${boughtItems.size} к отправке")
                        }
                    }
                }
            }

            item {
                Column(verticalArrangement = Arrangement.spacedBy(7.dp)) {
                    SectionLabel("Купить · ${openItems.size}")
                    if (openItems.isNotEmpty()) {
                        FinanceCard(padding = 0.dp) {
                            openItems.forEachIndexed { index, item ->
                                NoteItemRow(item = item, checked = false) {
                                    scope.launch { repository.toggleBought(item.id) }
                                }
                                if (index != openItems.lastIndex) {
                                    HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                                }
                            }
                        }
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        OutlinedTextField(
                            value = newItemText,
                            onValueChange = { newItemText = it.take(120) },
                            placeholder = { Text("Добавить пункт") },
                            singleLine = true,
                            modifier = Modifier.weight(1f),
                            shape = MaterialTheme.shapes.small,
                            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                            keyboardActions = KeyboardActions(onDone = { addItem() }),
                            colors = OutlinedTextFieldDefaults.colors(
                                focusedBorderColor = MaterialTheme.colorScheme.primary,
                                unfocusedBorderColor = MaterialTheme.colorScheme.outlineVariant,
                            ),
                        )
                        IconButton(
                            onClick = { addItem() },
                            enabled = newItemText.isNotBlank(),
                            modifier = Modifier
                                .size(48.dp)
                                .clip(MaterialTheme.shapes.small)
                                .background(MaterialTheme.colorScheme.primaryContainer),
                        ) {
                            Icon(
                                FinanceIcons.Plus,
                                contentDescription = "Добавить пункт",
                                tint = MaterialTheme.colorScheme.primary,
                            )
                        }
                    }
                }
            }

            if (boughtItems.isNotEmpty()) {
                item {
                    Column(verticalArrangement = Arrangement.spacedBy(7.dp)) {
                        SectionLabel("Куплено · ${boughtItems.size}")
                        FinanceCard(padding = 0.dp) {
                            boughtItems.forEachIndexed { index, item ->
                                NoteItemRow(item = item, checked = true) {
                                    scope.launch { repository.toggleBought(item.id) }
                                }
                                if (index != boughtItems.lastIndex) {
                                    HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                                }
                            }
                        }
                    }
                }
            }

            if (purchases.isNotEmpty()) {
                item {
                    SectionLabel("Отправлено · ${purchases.size} ${noteSendWord(purchases.size)}")
                }
                items(purchases, key = { it.id }) { purchase ->
                    val purchaseItems = items.filter { it.sendId == purchase.id }
                    val corrections = NoteRules.correctionsFor(purchase.id, noteSends)
                    SentCard(
                        purchase = purchase,
                        purchaseItems = purchaseItems,
                        corrections = corrections,
                        onCorrect = { correctionFor = purchase },
                    )
                }
            }
            item { Spacer(Modifier.height(4.dp)) }
        }

        if (boughtItems.isNotEmpty()) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(bottom = 14.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                GradientButton(
                    text = "Отправить покупку · ${boughtItems.size}",
                    onClick = { showGroupSheet = true },
                )
                Text(
                    "Дальше — группа, теги и сумма покупки",
                    modifier = Modifier.fillMaxWidth(),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }

    if (showRename) {
        AlertDialog(
            onDismissRequest = { showRename = false },
            title = { Text("Название заметки") },
            text = {
                OutlinedTextField(
                    value = renameText,
                    onValueChange = { renameText = it.take(100) },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                    shape = MaterialTheme.shapes.small,
                )
            },
            confirmButton = {
                TextButton(onClick = {
                    scope.launch {
                        repository.renameNote(note.id, renameText)
                        showRename = false
                    }
                }) { Text("Сохранить") }
            },
            dismissButton = {
                TextButton(onClick = { showRename = false }) { Text("Отмена") }
            },
        )
    }

    if (showGroupSheet) {
        ModalBottomSheet(
            onDismissRequest = { showGroupSheet = false },
            containerColor = MaterialTheme.colorScheme.surface,
            shape = RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = 20.dp)
                    .padding(bottom = 26.dp),
                verticalArrangement = Arrangement.spacedBy(11.dp),
            ) {
                Text("Группа и теги", style = MaterialTheme.typography.headlineSmall)
                Text(
                    "${boughtItems.size} ${noteItemWord(boughtItems.size)} · сумма покупки — на следующем шаге",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Text(
                    "ГРУППА · ОДНА НА ОТПРАВКУ · НЕОБЯЗАТЕЛЬНО",
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(7.dp),
                    verticalArrangement = Arrangement.spacedBy(7.dp),
                ) {
                    NoteChoiceChip("Без группы", selectedGroup == null) { selectedGroup = null }
                    groupOptions.forEach { group ->
                        NoteChoiceChip(
                            text = group,
                            selected = selectedGroup == group,
                            onClick = { selectedGroup = if (selectedGroup == group) null else group },
                        )
                    }
                }
                NewLabelField(
                    label = "Новая группа",
                    placeholder = "Например, «Пятёрочка»",
                    onAdd = { raw ->
                        val clean = NoteRules.normalizeGroup(raw) ?: return@NewLabelField
                        if (extraGroups.none { it.equals(clean, true) }) extraGroups = extraGroups + clean
                        selectedGroup = clean
                    },
                )
                Text(
                    "ТЕГИ · МОЖНО НЕСКОЛЬКО",
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(7.dp),
                    verticalArrangement = Arrangement.spacedBy(7.dp),
                ) {
                    tagOptions.forEach { tag ->
                        NoteChoiceChip(
                            text = "#$tag",
                            selected = selectedTags.any { it.equals(tag, true) },
                            onClick = {
                                selectedTags = if (selectedTags.any { it.equals(tag, true) }) {
                                    selectedTags.filterNot { it.equals(tag, true) }.toSet()
                                } else {
                                    selectedTags + tag
                                }
                            },
                        )
                    }
                }
                NewLabelField(
                    label = "Новый тег",
                    placeholder = "Например, «акция»",
                    onAdd = { raw ->
                        val clean = NoteRules.normalizeTags(listOf(raw)).firstOrNull() ?: return@NewLabelField
                        if (extraTags.none { it.equals(clean, true) }) extraTags = extraTags + clean
                        if (selectedTags.none { it.equals(clean, true) }) selectedTags = selectedTags + clean
                    },
                )
                Spacer(Modifier.height(2.dp))
                GradientButton(
                    text = "Далее: сумма покупки",
                    onClick = { showGroupSheet = false; showAmountSheet = true },
                )
            }
        }
    }

    if (showAmountSheet) {
        AmountSheet(
            count = boughtItems.size,
            group = selectedGroup,
            tags = selectedTags.toList(),
            onDismiss = { showAmountSheet = false },
            onBackToLabels = { showAmountSheet = false; showGroupSheet = true },
            onConfirm = { amount ->
                scope.launch {
                    runCatching {
                        repository.createPurchase(
                            noteId = note.id,
                            amount = amount,
                            groupName = selectedGroup,
                            tags = selectedTags.toList(),
                        )
                    }.onSuccess {
                        showAmountSheet = false
                        selectedGroup = null
                        selectedTags = emptySet()
                        onUploadNeeded()
                        onMessage("Чек отправлен · ${formatMoney(amount, "RUB")}")
                    }.onFailure { onMessage(it.message ?: "Не удалось отправить покупку") }
                }
            },
        )
    }

    correctionFor?.let { parent ->
        CorrectionSheet(
            parent = parent,
            corrections = NoteRules.correctionsFor(parent.id, noteSends),
            onDismiss = { correctionFor = null },
            onConfirm = { amount ->
                scope.launch {
                    runCatching { repository.createCorrection(parent.id, amount) }
                        .onSuccess {
                            correctionFor = null
                            onUploadNeeded()
                            onMessage("Корректировка отправлена")
                        }
                        .onFailure { onMessage(it.message ?: "Не удалось отправить корректировку") }
                }
            },
        )
    }
}

@Composable
private fun NoteItemRow(
    item: NoteItemEntity,
    checked: Boolean,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 13.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(11.dp),
    ) {
        NoteCheckBox(checked)
        Text(
            text = item.name,
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurface,
            modifier = Modifier.weight(1f),
        )
    }
}

@Composable
private fun NoteCheckBox(checked: Boolean) {
    val shape = RoundedCornerShape(8.dp)
    Box(
        modifier = Modifier
            .size(22.dp)
            .clip(shape)
            .background(
                if (checked) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.surface,
            )
            .border(
                width = 1.5.dp,
                color = if (checked) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outline,
                shape = shape,
            ),
        contentAlignment = Alignment.Center,
    ) {
        if (checked) {
            Icon(
                FinanceIcons.Check,
                contentDescription = "Куплено",
                tint = MaterialTheme.colorScheme.onPrimary,
                modifier = Modifier.size(15.dp),
            )
        }
    }
}

@Composable
private fun LockedCheck() {
    val colors = LocalFinanceColors.current.success
    Box(
        modifier = Modifier
            .size(20.dp)
            .clip(CircleShape)
            .background(colors.bg),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            FinanceIcons.Check,
            contentDescription = "Отправлено",
            tint = colors.fg,
            modifier = Modifier.size(13.dp),
        )
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun SentCard(
    purchase: NoteSendEntity,
    purchaseItems: List<NoteItemEntity>,
    corrections: List<NoteSendEntity>,
    onCorrect: () -> Unit,
) {
    val current = corrections.lastOrNull()?.amount ?: purchase.amount
    val delta = NoteRules.roundMoney(current - purchase.amount)
    val latestCorrection = corrections.lastOrNull()
    val badgeKind: StatusKind
    val badgeText: String
    if (purchase.uploadStatus == NoteSendEntity.STATUS_UPLOADED) {
        if (corrections.isEmpty()) {
            badgeKind = StatusKind.Success
            badgeText = "Отправлено"
        } else if (latestCorrection?.uploadStatus == NoteSendEntity.STATUS_UPLOADED) {
            badgeKind = StatusKind.Info
            badgeText = "Скорректировано"
        } else {
            badgeKind = StatusKind.Warning
            badgeText = "Корректировка в очереди"
        }
    } else if (purchase.uploadStatus == NoteSendEntity.STATUS_FAILED) {
        badgeKind = StatusKind.Danger
        badgeText = "Ошибка"
    } else {
        badgeKind = StatusKind.Warning
        badgeText = "В очереди"
    }
    val tags = NoteRules.tagsFromJson(purchase.tagsJson)
    FinanceCard(padding = 14.dp) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(
                text = formatBatchDate(purchase.createdAt),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            StatusBadge(badgeKind, badgeText)
        }
        Spacer(Modifier.height(4.dp))
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(7.dp),
        ) {
            Text(
                formatMoney(current, "RUB"),
                style = MaterialTheme.typography.headlineMedium,
                color = MaterialTheme.colorScheme.onSurface,
            )
            if (corrections.isNotEmpty()) {
                Text(
                    formatMoney(purchase.amount, "RUB"),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    textDecoration = TextDecoration.LineThrough,
                )
                val warning = LocalFinanceColors.current.warning
                Text(
                    text = signedMoney(delta),
                    style = MaterialTheme.typography.labelSmall,
                    color = warning.fg,
                    modifier = Modifier
                        .clip(RoundedCornerShape(999.dp))
                        .background(warning.bg)
                        .padding(horizontal = 8.dp, vertical = 4.dp),
                )
            }
        }
        if (purchase.groupName != null || tags.isNotEmpty()) {
            Spacer(Modifier.height(7.dp))
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(5.dp),
                verticalArrangement = Arrangement.spacedBy(5.dp),
            ) {
                purchase.groupName?.let { NoteTagChip(it, primary = true) }
                tags.forEach { NoteTagChip("#$it") }
            }
        }
        if (purchaseItems.isNotEmpty()) {
            Spacer(Modifier.height(8.dp))
            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
            Spacer(Modifier.height(2.dp))
            purchaseItems.forEach { item ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    LockedCheck()
                    Text(
                        item.name,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        }
        if (corrections.isNotEmpty()) {
            Spacer(Modifier.height(4.dp))
            Column(verticalArrangement = Arrangement.spacedBy(5.dp)) {
                corrections.forEach { correction ->
                    val colors = LocalFinanceColors.current.info
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(MaterialTheme.shapes.small)
                            .background(MaterialTheme.colorScheme.surfaceVariant)
                            .padding(horizontal = 10.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(7.dp),
                    ) {
                        Icon(
                            FinanceIcons.Info,
                            contentDescription = null,
                            tint = colors.fg,
                            modifier = Modifier.size(16.dp),
                        )
                        Text(
                            text = "Корректировка ${signedMoney(correction.delta ?: 0.0)} · " +
                                "${formatNoteTime(correction.createdAt)} · " +
                                uploadLabel(correction.uploadStatus),
                            style = MaterialTheme.typography.labelMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }
        }
        Spacer(Modifier.height(9.dp))
        SoftButton(
            text = if (corrections.isEmpty()) "Скорректировать сумму" else "Скорректировать ещё раз",
            onClick = onCorrect,
            icon = FinanceIcons.Edit,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

@OptIn(ExperimentalLayoutApi::class, ExperimentalMaterial3Api::class)
@Composable
private fun AmountSheet(
    count: Int,
    group: String?,
    tags: List<String>,
    onDismiss: () -> Unit,
    onBackToLabels: () -> Unit,
    onConfirm: (Double) -> Unit,
) {
    var amountText by remember { mutableStateOf("") }
    var showCalculator by remember { mutableStateOf(false) }
    val parsed = NoteRules.parseAmount(amountText)
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        containerColor = MaterialTheme.colorScheme.surface,
        shape = RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp)
                .padding(bottom = 26.dp),
            verticalArrangement = Arrangement.spacedBy(11.dp),
        ) {
            Text("Сумма покупки", style = MaterialTheme.typography.headlineSmall)
            Text(
                "$count ${noteItemWord(count)}" + (group?.let { " · группа «$it»" } ?: ""),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            if (group != null || tags.isNotEmpty()) {
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                    verticalArrangement = Arrangement.spacedBy(5.dp),
                ) {
                    group?.let { NoteTagChip(it, primary = true) }
                    tags.forEach { NoteTagChip("#$it") }
                }
            }
            Text(
                "СКОЛЬКО ПОТРАЧЕНО",
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            OutlinedTextField(
                value = amountText,
                onValueChange = { next -> amountText = AmountCalculator.sanitizeInput(next) },
                singleLine = true,
                placeholder = { Text("Сумма") },
                trailingIcon = {
                    IconButton(onClick = { showCalculator = true }) {
                        Icon(
                            imageVector = FinanceIcons.Calculator,
                            contentDescription = "Открыть калькулятор",
                            tint = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                },
                textStyle = MaterialTheme.typography.headlineMedium,
                shape = MaterialTheme.shapes.medium,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
                modifier = Modifier.fillMaxWidth(),
                colors = OutlinedTextFieldDefaults.colors(
                    focusedBorderColor = MaterialTheme.colorScheme.primary,
                    unfocusedBorderColor = MaterialTheme.colorScheme.outlineVariant,
                ),
            )
            if (AmountCalculator.hasOperators(amountText)) {
                Text(
                    text = parsed?.let { "= ${formatMoney(it, "RUB")}" } ?: "Проверьте выражение",
                    style = MaterialTheme.typography.titleSmall,
                    color = if (parsed != null) {
                        MaterialTheme.colorScheme.primary
                    } else {
                        MaterialTheme.colorScheme.error
                    },
                )
            }
            Text(
                "Цены в заметке не хранятся — укажите фактическую сумму всей покупки. " +
                    "Нажмите на значок калькулятора, чтобы сложить или умножить значения. Валюта — RUB.",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            NoteCallout(
                text = "После отправки отмеченные пункты нельзя будет отметить повторно или снять. " +
                    "Изменить можно только сумму — новым чеком-корректировкой.",
                kind = StatusKind.Warning,
                icon = FinanceIcons.Lock,
            )
            GradientButton(
                text = "Отправить чек" + (parsed?.let { " · ${formatMoney(it, "RUB")}" } ?: ""),
                onClick = { parsed?.let { if (it > 0.0) onConfirm(it) } },
                enabled = parsed != null && parsed > 0.0,
            )
            TextButton(onClick = onBackToLabels, modifier = Modifier.fillMaxWidth()) {
                Text("Изменить группу и теги")
            }
            if (showCalculator) {
                CalculatorDialog(
                    value = amountText,
                    onDismiss = { showCalculator = false },
                    onApply = {
                        amountText = it
                        showCalculator = false
                    },
                )
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class, ExperimentalMaterial3Api::class)
@Composable
private fun CorrectionSheet(
    parent: NoteSendEntity,
    corrections: List<NoteSendEntity>,
    onDismiss: () -> Unit,
    onConfirm: (Double) -> Unit,
) {
    val previous = corrections.lastOrNull()?.amount ?: parent.amount
    var amountText by remember(parent.id) { mutableStateOf(amountInput(previous)) }
    var showCalculator by remember(parent.id) { mutableStateOf(false) }
    val parsed = NoteRules.parseAmount(amountText)
    val delta = parsed?.let { NoteRules.roundMoney(it - previous) }
    val changed = parsed != null && delta != null && delta != 0.0
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        containerColor = MaterialTheme.colorScheme.surface,
        shape = RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp)
                .padding(bottom = 26.dp),
            verticalArrangement = Arrangement.spacedBy(11.dp),
        ) {
            Text("Корректировка суммы", style = MaterialTheme.typography.headlineSmall)
            Text(
                "Чек от ${formatBatchDate(parent.createdAt)} · ${formatMoney(parent.amount, "RUB")}",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            val tags = NoteRules.tagsFromJson(parent.tagsJson)
            if (parent.groupName != null || tags.isNotEmpty()) {
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                    verticalArrangement = Arrangement.spacedBy(5.dp),
                ) {
                    parent.groupName?.let { NoteTagChip(it, primary = true) }
                    tags.forEach { NoteTagChip("#$it") }
                }
            }
            Text(
                "НОВАЯ СУММА",
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            OutlinedTextField(
                value = amountText,
                onValueChange = { next -> amountText = AmountCalculator.sanitizeInput(next) },
                singleLine = true,
                placeholder = { Text("Сумма") },
                trailingIcon = {
                    IconButton(onClick = { showCalculator = true }) {
                        Icon(
                            imageVector = FinanceIcons.Calculator,
                            contentDescription = "Открыть калькулятор",
                            tint = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                },
                textStyle = MaterialTheme.typography.headlineMedium,
                shape = MaterialTheme.shapes.medium,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
                modifier = Modifier.fillMaxWidth(),
                colors = OutlinedTextFieldDefaults.colors(
                    focusedBorderColor = MaterialTheme.colorScheme.primary,
                    unfocusedBorderColor = MaterialTheme.colorScheme.outlineVariant,
                ),
            )
            if (AmountCalculator.hasOperators(amountText)) {
                Text(
                    text = parsed?.let { "= ${formatMoney(it, "RUB")}" } ?: "Проверьте выражение",
                    style = MaterialTheme.typography.titleSmall,
                    color = if (parsed != null) {
                        MaterialTheme.colorScheme.primary
                    } else {
                        MaterialTheme.colorScheme.error
                    },
                )
            }
            Text(
                "Сейчас в чеке: ${formatMoney(previous, "RUB")}",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            if (delta != null) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    val warning = LocalFinanceColors.current.warning
                    Text(
                        signedMoney(delta),
                        style = MaterialTheme.typography.labelSmall,
                        color = warning.fg,
                        modifier = Modifier
                            .clip(RoundedCornerShape(999.dp))
                            .background(warning.bg)
                            .padding(horizontal = 8.dp, vertical = 4.dp),
                    )
                    Text(
                        "разница уйдёт в учёт как корректировка",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
            NoteCallout(
                text = "На ПК придёт чек-корректировка к исходному. Состав, отметки, группа и теги не меняются; " +
                    "новая покупка не создаётся.",
                kind = StatusKind.Info,
            )
            GradientButton(
                text = "Отправить корректировку",
                onClick = { parsed?.let { if (changed) onConfirm(it) } },
                enabled = changed,
            )
            if (showCalculator) {
                CalculatorDialog(
                    value = amountText,
                    onDismiss = { showCalculator = false },
                    onApply = {
                        amountText = it
                        showCalculator = false
                    },
                )
            }
        }
    }
}

@Composable
private fun NewLabelField(
    label: String,
    placeholder: String,
    onAdd: (String) -> Unit,
) {
    var text by remember { mutableStateOf("") }
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        OutlinedTextField(
            value = text,
            onValueChange = { text = it.take(60) },
            placeholder = { Text(placeholder) },
            label = { Text(label) },
            singleLine = true,
            modifier = Modifier.weight(1f),
            shape = MaterialTheme.shapes.small,
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
            keyboardActions = KeyboardActions(onDone = {
                onAdd(text)
                text = ""
            }),
            colors = OutlinedTextFieldDefaults.colors(
                focusedBorderColor = MaterialTheme.colorScheme.primary,
                unfocusedBorderColor = MaterialTheme.colorScheme.outlineVariant,
            ),
        )
        TextButton(
            onClick = {
                if (text.isNotBlank()) {
                    onAdd(text)
                    text = ""
                }
            },
            enabled = text.isNotBlank(),
        ) { Text("Добавить") }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun NoteChoiceChip(text: String, selected: Boolean, onClick: () -> Unit) {
    val shape = RoundedCornerShape(999.dp)
    val bg = if (selected) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.surface
    val fg = if (selected) MaterialTheme.colorScheme.onPrimary else MaterialTheme.colorScheme.onSurfaceVariant
    Box(
        modifier = Modifier
            .clip(shape)
            .background(bg)
            .border(
                width = 1.dp,
                color = if (selected) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outline,
                shape = shape,
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 11.dp, vertical = 7.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
            if (selected) {
                Icon(
                    FinanceIcons.Check,
                    contentDescription = null,
                    tint = fg,
                    modifier = Modifier.size(13.dp),
                )
            }
            Text(text = text, style = MaterialTheme.typography.labelMedium, color = fg, maxLines = 1)
        }
    }
}

@Composable
private fun NoteCallout(
    text: String,
    kind: StatusKind,
    icon: androidx.compose.ui.graphics.vector.ImageVector = FinanceIcons.Info,
) {
    val colors = LocalFinanceColors.current
    val palette: StatusColor = when (kind) {
        StatusKind.Warning -> colors.warning
        StatusKind.Danger -> colors.danger
        StatusKind.Success -> colors.success
        StatusKind.Info -> colors.info
        StatusKind.Muted -> colors.muted
    }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(MaterialTheme.shapes.small)
            .background(palette.bg)
            .padding(horizontal = 12.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(9.dp),
        verticalAlignment = Alignment.Top,
    ) {
        Icon(
            icon,
            contentDescription = null,
            tint = palette.fg,
            modifier = Modifier.size(20.dp),
        )
        Text(
            text = text,
            style = MaterialTheme.typography.bodySmall,
            color = palette.fg,
        )
    }
}

private fun signedMoney(value: Double): String {
    val sign = if (value < 0) "−" else "+"
    return sign + formatMoney(kotlin.math.abs(value), "RUB")
}

private fun amountInput(value: Double): String {
    if (value % 1.0 == 0.0) return value.toLong().toString()
    return String.format(Locale.US, "%.2f", value)
}

private fun uploadLabel(status: String): String = when (status) {
    NoteSendEntity.STATUS_UPLOADED -> "отправлена"
    NoteSendEntity.STATUS_FAILED -> "ошибка"
    else -> "в очереди"
}

private fun formatNoteDay(raw: String): String = runCatching {
    val d = Instant.parse(raw).atZone(ZoneId.systemDefault())
    val months = arrayOf(
        "января", "февраля", "марта", "апреля", "мая", "июня",
        "июля", "августа", "сентября", "октября", "ноября", "декабря",
    )
    "${d.dayOfMonth} ${months[d.monthValue - 1]}"
}.getOrDefault(raw.take(10))

private fun formatNoteTime(raw: String): String = runCatching {
    val d = Instant.parse(raw).atZone(ZoneId.systemDefault())
    "%d %s, %02d:%02d".format(
        d.dayOfMonth,
        arrayOf(
            "янв", "фев", "мар", "апр", "мая", "июн",
            "июл", "авг", "сен", "окт", "ноя", "дек",
        )[d.monthValue - 1],
        d.hour,
        d.minute,
    )
}.getOrDefault(raw.take(16).replace('T', ' '))

private fun noteItemWord(count: Int): String = when {
    count % 10 == 1 && count % 100 != 11 -> "пункт"
    count % 10 in 2..4 && count % 100 !in 12..14 -> "пункта"
    else -> "пунктов"
}

private fun noteSendWord(count: Int): String = when {
    count % 10 == 1 && count % 100 != 11 -> "отправка"
    count % 10 in 2..4 && count % 100 !in 12..14 -> "отправки"
    else -> "отправок"
}
