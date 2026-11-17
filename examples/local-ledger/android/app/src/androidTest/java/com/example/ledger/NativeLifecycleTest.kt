package com.example.ledger

import androidx.compose.ui.test.assertTextContains
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.example.ledger.uniffi.NativeLedger
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class NativeLifecycleTest {
    @get:Rule
    val compose = createComposeRule()

    @Test
    fun addExpenseShowsTheRowFromRust() {
        val vm = MainViewModel(NativeLedger.inMemory())
        compose.setContent { AppScreen(vm) }
        compose.onNodeWithTag("payee").performTextInput("Padaria")
        compose.onNodeWithTag("amount").performTextInput("12,50")
        compose.onNodeWithTag("add").performClick()
        compose.onNodeWithTag("expenses").assertTextContains("Padaria", substring = true)
        compose.onNodeWithTag("expenses").assertTextContains("12,50", substring = true)
        compose.onNodeWithTag("expenses").assertTextContains("geral", substring = true)
        assertEquals(1250L, vm.expenses.value.single().amountCents)
    }

    @Test
    fun rustRejectsAnEmptyPayee() {
        val vm = MainViewModel(NativeLedger.inMemory())
        vm.amount = "1,00"
        vm.add()
        assertTrue(vm.expenses.value.isEmpty())
        assertTrue(vm.status.value.contains("favorecido"))
    }
}
