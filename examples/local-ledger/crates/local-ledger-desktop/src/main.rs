use local_ledger_core as core;
use rune::tok::{self, type_};
use rune::{AppSpec, Cx, El, col, el, row, text};

struct DesktopState {
    ledger: core::Ledger,
    expenses: Vec<core::Expense>,
    status: String,
}

impl Default for DesktopState {
    fn default() -> Self {
        let directory = std::env::current_dir().expect("diretório atual");
        let directory = directory.canonicalize().expect("diretório atual");
        let path = directory.join("ledger.sqlite");
        let path = path.to_str().expect("caminho unicode");
        let ledger = core::Ledger::open(path).expect("abrir caderno");
        let expenses = ledger.list().unwrap_or_default();
        Self {
            ledger,
            expenses,
            status: "Caderno aberto neste diretório".to_string(),
        }
    }
}

fn record(state: &mut DesktopState, payee: &str, amount_cents: i64, category: &str) {
    match state
        .ledger
        .add(payee, amount_cents, &today_utc(), category)
    {
        Ok(expense) => {
            state.status = format!("Registrei {} em {}", expense.payee, expense.spent_on);
            state.expenses = state.ledger.list().unwrap_or_default();
        }
        Err(error) => state.status = error.to_string(),
    }
}

fn view(state: &DesktopState, _: &mut Cx<DesktopState>) -> El {
    let theme = tok::theme(true);
    let mut lines = Vec::new();
    if state.expenses.is_empty() {
        lines.push("Nenhum gasto registrado.".to_string());
    }
    for expense in &state.expenses {
        lines.push(format!(
            "{}  {}  {}  {}",
            expense.spent_on,
            expense.payee,
            format_cents(expense.amount_cents),
            expense.category
        ));
    }
    let mut list = col().gap(6.0);
    for line in lines {
        list = list.child(text(line).font(type_::LABEL).color(theme.text));
    }

    let padaria = el()
        .role("button")
        .focusable(true)
        .px(16.0)
        .py(10.0)
        .radius(8.0)
        .fill(tok::accent(0, true))
        .on_press(|state: &mut DesktopState| record(state, "Padaria", 1250, "alimentacao"))
        .child(text("Padaria, R$ 12,50").color(theme.text));
    let bus = el()
        .role("button")
        .focusable(true)
        .px(16.0)
        .py(10.0)
        .radius(8.0)
        .fill(theme.control_off)
        .on_press(|state: &mut DesktopState| record(state, "Ônibus", 450, "transporte"))
        .child(text("Ônibus, R$ 4,50").color(theme.text));

    col()
        .w_full()
        .h_full()
        .gap(16.0)
        .padding(24.0)
        .fill(theme.bg)
        .child(
            text("Caderno de gastos")
                .font(type_::TITLE)
                .color(theme.text),
        )
        .child(
            text("O núcleo Rust aplica o SQL na abertura e guarda o arquivo local.")
                .font(type_::LABEL)
                .color(theme.text_secondary),
        )
        .child(row().gap(12.0).child(padaria).child(bus))
        .child(
            text(&state.status)
                .font(type_::LABEL)
                .color(theme.text_secondary),
        )
        .child(list)
}

fn format_cents(cents: i64) -> String {
    let whole = cents / 100;
    let fraction = cents.rem_euclid(100);
    format!("R$ {whole},{fraction:02}")
}

fn today_utc() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0);
    let days = seconds.div_euclid(86_400);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let year = yoe as i64 + era * 400;
    let day_of_year = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let month_part = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_part + 2) / 5 + 1;
    let month = if month_part < 10 {
        month_part + 3
    } else {
        month_part - 9
    };
    let year = if month <= 2 { year + 1 } else { year };
    format!("{year:04}-{month:02}-{day:02}")
}

fn main() {
    rune::run(AppSpec::new(
        "Caderno de gastos",
        (520.0, 720.0),
        DesktopState::default,
        view,
    ));
}
