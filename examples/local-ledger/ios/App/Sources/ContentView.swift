import SwiftUI
import Observation

@Observable
final class MainViewModel {
    private let ledger: NativeLedger?
    private(set) var expenses: [NativeExpense] = []
    private(set) var status: String
    var payee = ""
    var amount = ""
    var category = "geral"

    init(ledger: NativeLedger) {
        self.ledger = ledger
        self.status = "Caderno aberto"
        reload()
    }

    private init(failed message: String) {
        self.ledger = nil
        self.status = message
    }

    static func openDocuments() -> MainViewModel {
        let url = FileManager.default
            .urls(for: .documentDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("ledger.sqlite")
        do {
            return MainViewModel(ledger: try NativeLedger.open(path: url.path))
        } catch {
            return MainViewModel(failed: "Não abri o caderno: \(error)")
        }
    }

    func add() {
        guard let ledger else {
            return
        }
        let formatter = DateFormatter()
        formatter.calendar = Calendar(identifier: .gregorian)
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.timeZone = .current
        formatter.dateFormat = "yyyy-MM-dd"
        do {
            _ = try ledger.add(
                payee: payee,
                amountReais: amount,
                spentOn: formatter.string(from: Date()),
                category: category
            )
            payee = ""
            amount = ""
            status = "Gasto registrado"
            reload()
        } catch {
            status = refusal(error)
        }
    }

    private func reload() {
        guard let ledger else {
            expenses = []
            return
        }
        do {
            expenses = try ledger.list()
        } catch {
            expenses = []
            status = "\(error)"
        }
    }
}

struct ContentView: View {
    @State private var viewModel: MainViewModel

    init(viewModel: MainViewModel = MainViewModel.openDocuments()) {
        _viewModel = State(initialValue: viewModel)
    }

    var body: some View {
        NavigationStack {
            VStack(alignment: .leading, spacing: 16) {
                Text("Caderno de gastos")
                    .font(.largeTitle)
                    .fontWeight(.bold)
                Text("O núcleo Rust aplica o SQL na abertura.")
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                TextField("Quem recebeu", text: $viewModel.payee)
                    .textFieldStyle(.roundedBorder)
                    .accessibilityIdentifier("payee")
                HStack {
                    TextField("Valor", text: $viewModel.amount)
                        .textFieldStyle(.roundedBorder)
                        .accessibilityIdentifier("amount")
                    TextField("Categoria", text: $viewModel.category)
                        .textFieldStyle(.roundedBorder)
                        .accessibilityIdentifier("category")
                }
                Button("Registrar") {
                    viewModel.add()
                }
                .buttonStyle(.borderedProminent)
                .accessibilityIdentifier("add")
                Text(viewModel.status)
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                    .accessibilityIdentifier("status")
                if viewModel.expenses.isEmpty {
                    Text("Nenhum gasto registrado.")
                        .accessibilityIdentifier("expenses")
                } else {
                    List(viewModel.expenses, id: \.id) { expense in
                        Text("\(expense.spentOn)  \(expense.payee)  \(formatCents(expense.amountCents))  \(expense.category)")
                    }
                    .accessibilityIdentifier("expenses")
                }
            }
            .padding()
        }
    }
}

func refusal(_ error: Error) -> String {
    guard let native = error as? NativeError else {
        return "Não registrei o gasto"
    }
    switch native {
    case .EmptyPayee:
        return "O favorecido não pode ser vazio"
    case .AmountNotPositive:
        return "O valor tem de ser maior que zero"
    case .BadDate:
        return "O dia tem de estar em AAAA-MM-DD"
    case .EmptyCategory:
        return "A categoria não pode ser vazia"
    case .Storage(_):
        return "Erro de persistência"
    }
}

func formatCents(_ cents: Int64) -> String {
    let whole = cents / 100
    let fraction = abs(cents % 100)
    return String(format: "R$ %d,%02d", whole, fraction)
}
