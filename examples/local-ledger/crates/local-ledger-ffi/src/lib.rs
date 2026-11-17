use local_ledger_core as core;
use std::sync::Mutex;

uniffi::setup_scaffolding!();

#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct NativeExpense {
    pub id: i64,
    pub payee: String,
    pub amount_cents: i64,
    pub spent_on: String,
    pub category: String,
}

impl From<core::Expense> for NativeExpense {
    fn from(expense: core::Expense) -> Self {
        Self {
            id: expense.id,
            payee: expense.payee,
            amount_cents: expense.amount_cents,
            spent_on: expense.spent_on,
            category: expense.category,
        }
    }
}

#[derive(uniffi::Error, Debug)]
pub enum NativeError {
    EmptyPayee,
    AmountNotPositive,
    BadDate,
    EmptyCategory,
    Storage { detail: String },
}

impl From<core::LedgerError> for NativeError {
    fn from(err: core::LedgerError) -> Self {
        match err {
            core::LedgerError::EmptyPayee => NativeError::EmptyPayee,
            core::LedgerError::AmountNotPositive => NativeError::AmountNotPositive,
            core::LedgerError::BadDate => NativeError::BadDate,
            core::LedgerError::EmptyCategory => NativeError::EmptyCategory,
            core::LedgerError::Storage(detail) => NativeError::Storage { detail },
        }
    }
}

impl std::fmt::Display for NativeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NativeError::EmptyPayee => write!(formatter, "O favorecido não pode ser vazio"),
            NativeError::AmountNotPositive => {
                write!(formatter, "O valor tem de ser maior que zero")
            }
            NativeError::BadDate => write!(formatter, "O dia tem de estar em AAAA-MM-DD"),
            NativeError::EmptyCategory => write!(formatter, "A categoria não pode ser vazia"),
            NativeError::Storage { detail } => write!(formatter, "Erro de persistência: {detail}"),
        }
    }
}

impl std::error::Error for NativeError {}

#[derive(uniffi::Object)]
pub struct NativeLedger {
    inner: Mutex<core::Ledger>,
}

#[uniffi::export]
impl NativeLedger {
    #[uniffi::constructor]
    pub fn in_memory() -> Result<Self, NativeError> {
        let ledger = core::Ledger::in_memory().map_err(NativeError::from)?;
        Ok(Self {
            inner: Mutex::new(ledger),
        })
    }

    #[uniffi::constructor]
    pub fn open(path: String) -> Result<Self, NativeError> {
        let ledger = core::Ledger::open(&path).map_err(NativeError::from)?;
        Ok(Self {
            inner: Mutex::new(ledger),
        })
    }

    pub fn add(
        &self,
        payee: String,
        amount_reais: String,
        spent_on: String,
        category: String,
    ) -> Result<NativeExpense, NativeError> {
        let amount_cents = core::parse_amount_reais(&amount_reais).map_err(NativeError::from)?;
        let ledger = self.inner.lock().expect("ledger lock");
        ledger
            .add(&payee, amount_cents, &spent_on, &category)
            .map(NativeExpense::from)
            .map_err(NativeError::from)
    }

    pub fn list(&self) -> Result<Vec<NativeExpense>, NativeError> {
        let ledger = self.inner.lock().expect("ledger lock");
        ledger
            .list()
            .map(|expenses| expenses.into_iter().map(NativeExpense::from).collect())
            .map_err(NativeError::from)
    }
}
