package com.finance.capture.data

import android.content.Context
import androidx.room.Room
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import kotlinx.coroutines.test.runTest
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class NoteRepositoryTest {
    private lateinit var db: CaptureDatabase
    private lateinit var repository: NoteRepository

    @Before
    fun setUp() {
        val context: Context = ApplicationProvider.getApplicationContext()
        db = Room.inMemoryDatabaseBuilder(context, CaptureDatabase::class.java)
            .allowMainThreadQueries()
            .build()
        repository = NoteRepository(db)
    }

    @After
    fun tearDown() {
        db.close()
    }

    @Test
    fun purchaseLocksItemsAndCorrectionOnlyChangesAmount() = runTest {
        val noteId = repository.createNote("Продукты на неделю")
        assertTrue(repository.addItem(noteId, "Молоко 2,5%"))
        assertTrue(repository.addItem(noteId, "Хлеб бородинский"))
        assertTrue(repository.addItem(noteId, "Яблоки Гренни"))
        val items = db.noteDao().itemsForNote(noteId)
        items.forEach { assertTrue(repository.toggleBought(it.id)) }

        val purchaseId = repository.createPurchase(
            noteId = noteId,
            amount = 1250.0,
            groupName = "Продукты",
            tags = listOf("#пятёрочка", "неделя", "пятёрочка"),
        )
        val purchase = db.noteDao().send(purchaseId)
        assertNotNull(purchase)
        assertEquals(NoteSendEntity.KIND_PURCHASE, purchase!!.kind)
        assertEquals("Продукты", purchase.groupName)
        assertEquals("[\"пятёрочка\",\"неделя\"]", purchase.tagsJson)
        assertEquals(NoteSendEntity.STATUS_PENDING, purchase.uploadStatus)
        assertEquals(3, db.noteDao().itemsForSend(purchaseId).size)
        assertTrue(db.noteDao().boughtItems(noteId).isEmpty())
        assertFalse(repository.toggleBought(items.first().id))
        assertEquals(
            NoteItemEntity.STATUS_SENT,
            db.noteDao().item(items.first().id)?.status,
        )
        assertFalse(repository.addItem(noteId, " "))

        val correctionId = repository.createCorrection(purchaseId, 1180.0)
        val correction = db.noteDao().send(correctionId)!!
        assertEquals(NoteSendEntity.KIND_CORRECTION, correction.kind)
        assertEquals(purchaseId, correction.parentId)
        assertEquals(1180.0, correction.amount, 0.001)
        assertEquals(1250.0, correction.previousAmount!!, 0.001)
        assertEquals(-70.0, correction.delta!!, 0.001)
        val allSends = db.noteDao().sendsForNote(noteId)
        assertEquals(1180.0, NoteRules.currentAmount(purchase, allSends), 0.001)
        assertEquals(2, repository.pendingUploadCount())
        val pending = repository.pendingSends()
        assertEquals(NoteSendEntity.KIND_PURCHASE, pending.first().kind)

        val secondCorrection = repository.createCorrection(purchaseId, 1200.0)
        val second = db.noteDao().send(secondCorrection)!!
        assertEquals(1180.0, second.previousAmount!!, 0.001)
        assertEquals(20.0, second.delta!!, 0.001)
        assertEquals(
            1200.0,
            NoteRules.currentAmount(purchase, db.noteDao().sendsForNote(noteId)),
            0.001,
        )
        assertEquals(3, repository.pendingUploadCount())
        val failed = runCatching { repository.createCorrection(purchaseId, 1200.0) }
        assertTrue(failed.isFailure)
        assertTrue(runCatching { repository.createPurchase(noteId, 100.0, null, emptyList()) }.isFailure)
    }

    @Test
    fun openAndBoughtItemsCanBeToggledButSentCannot() = runTest {
        val noteId = repository.createNote()
        repository.renameNote(noteId, "Дача")
        assertEquals("Дача", db.noteDao().note(noteId)?.title)
        repository.addItem(noteId, "Скотч")
        val item = db.noteDao().itemsForNote(noteId).single()
        assertEquals(NoteItemEntity.STATUS_OPEN, item.status)
        assertTrue(repository.toggleBought(item.id))
        assertEquals(NoteItemEntity.STATUS_BOUGHT, db.noteDao().item(item.id)?.status)
        assertTrue(repository.toggleBought(item.id))
        assertEquals(NoteItemEntity.STATUS_OPEN, db.noteDao().item(item.id)?.status)
        assertEquals(1, db.noteDao().itemsForNote(noteId).size)
    }
}
