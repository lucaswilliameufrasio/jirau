package com.example.ledger

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import com.example.ledger.ui.theme.JirauTheme
import com.example.ledger.uniffi.NativeException
import com.example.ledger.uniffi.NativeExpense
import com.example.ledger.uniffi.NativeLedger
import java.io.File
import java.time.LocalDate
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

class MainViewModel(private val ledger: NativeLedger) : ViewModel() {
    private val _expenses = MutableStateFlow(readExpenses())
    val expenses: StateFlow<List<NativeExpense>> = _expenses.asStateFlow()

    private val _status = MutableStateFlow("Caderno aberto")
    val status: StateFlow<String> = _status.asStateFlow()

    var payee by mutableStateOf("")
    var amount by mutableStateOf("")
    var category by mutableStateOf("geral")

    fun add() {
        try {
            ledger.add(payee, amount, LocalDate.now().toString(), category)
            _expenses.value = readExpenses()
            _status.value = "Gasto registrado"
            payee = ""
            amount = ""
        } catch (error: NativeException) {
            _status.value = refusal(error)
        }
    }

    private fun readExpenses(): List<NativeExpense> {
        return ledger.list()
    }

    override fun onCleared() {
        ledger.close()
    }
}

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val file = File(filesDir, "ledger.sqlite")
        val ledger = NativeLedger.open(file.absolutePath)
        enableEdgeToEdge()
        setContent {
            JirauTheme {
                Surface(modifier = Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
                    AppScreen(MainViewModel(ledger))
                }
            }
        }
    }
}

@Composable
fun AppScreen(vm: MainViewModel) {
    val expenses by vm.expenses.collectAsState()
    val status by vm.status.collectAsState()

    Column(modifier = Modifier.fillMaxSize().padding(24.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text("Caderno de gastos", style = MaterialTheme.typography.headlineMedium)
        Text(
            "O núcleo Rust aplica o SQL na abertura.",
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.secondary
        )
        OutlinedTextField(
            value = vm.payee,
            onValueChange = { vm.payee = it },
            label = { Text("Quem recebeu") },
            modifier = Modifier.fillMaxWidth().testTag("payee")
        )
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            OutlinedTextField(
                value = vm.amount,
                onValueChange = { vm.amount = it },
                label = { Text("Valor") },
                modifier = Modifier.weight(1f).testTag("amount")
            )
            OutlinedTextField(
                value = vm.category,
                onValueChange = { vm.category = it },
                label = { Text("Categoria") },
                modifier = Modifier.weight(1f).testTag("category")
            )
        }
        Button(onClick = vm::add, modifier = Modifier.testTag("add")) { Text("Registrar") }
        Text(status, modifier = Modifier.testTag("status"))
        if (expenses.isEmpty()) {
            Text("Nenhum gasto registrado.", modifier = Modifier.testTag("expenses"))
        } else {
            LazyColumn(modifier = Modifier.fillMaxWidth().testTag("expenses"), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                items(expenses, key = { it.id }) { expense ->
                    Text("${expense.spentOn}  ${expense.payee}  ${formatCents(expense.amountCents)}  ${expense.category}")
                }
            }
        }
    }
}

fun refusal(error: NativeException): String {
    return when (error) {
        is NativeException.EmptyPayee -> "O favorecido não pode ser vazio"
        is NativeException.AmountNotPositive -> "O valor tem de ser maior que zero"
        is NativeException.BadDate -> "O dia tem de estar em AAAA-MM-DD"
        is NativeException.EmptyCategory -> "A categoria não pode ser vazia"
        is NativeException.Storage -> "Erro de persistência"
        else -> "O núcleo recusou o gasto"
    }
}

fun formatCents(cents: Long): String {
    val whole = cents / 100
    val fraction = kotlin.math.abs(cents % 100)
    return "R$ $whole,%02d".format(fraction)
}
