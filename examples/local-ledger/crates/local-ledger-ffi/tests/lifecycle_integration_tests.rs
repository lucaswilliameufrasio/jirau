use local_ledger_ffi as native;
use std::sync::Arc;
use std::thread;

#[test]
fn test_native_ledger_records_and_lists_from_several_threads() {
    let ledger = native::NativeLedger::in_memory().expect("open");
    let added = ledger
        .add(
            "Padaria".to_string(),
            "12,50".to_string(),
            "2026-11-16".to_string(),
            "alimentacao".to_string(),
        )
        .expect("add");
    assert_eq!(added.amount_cents, 1250);
    assert_eq!(added.category, "alimentacao");

    let rejected = ledger
        .add(
            " ".to_string(),
            "1,00".to_string(),
            "2026-11-16".to_string(),
            "geral".to_string(),
        )
        .expect_err("empty payee");
    assert!(matches!(rejected, native::NativeError::EmptyPayee));

    let ledger = Arc::new(ledger);
    let mut handles = Vec::new();
    for _ in 0..10 {
        let ledger = Arc::clone(&ledger);
        handles.push(thread::spawn(move || {
            ledger
                .add(
                    "Ônibus".to_string(),
                    "4,50".to_string(),
                    "2026-11-16".to_string(),
                    "transporte".to_string(),
                )
                .expect("concurrent add");
        }));
    }
    for handle in handles {
        handle.join().expect("thread");
    }
    let expenses = ledger.list().expect("list");
    assert_eq!(expenses.len(), 11);
    assert_eq!(expenses[10].payee, "Padaria");
}
