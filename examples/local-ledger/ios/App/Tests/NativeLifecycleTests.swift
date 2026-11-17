import XCTest
@testable import LocalLedger

final class NativeLifecycleTests: XCTestCase {
    func testAddExpenseShowsTheRowFromRust() throws {
        let vm = MainViewModel(ledger: try NativeLedger.inMemory())
        vm.payee = "Padaria"
        vm.amount = "12,50"
        vm.add()
        XCTAssertEqual(vm.expenses.count, 1)
        XCTAssertEqual(vm.expenses[0].payee, "Padaria")
        XCTAssertEqual(vm.expenses[0].amountCents, 1250)
        XCTAssertEqual(vm.expenses[0].category, "geral")
    }

    func testRustRejectsAnEmptyPayee() throws {
        let vm = MainViewModel(ledger: try NativeLedger.inMemory())
        vm.amount = "1,00"
        vm.add()
        XCTAssertTrue(vm.expenses.isEmpty)
        XCTAssertTrue(vm.status.contains("favorecido"))
    }
}
