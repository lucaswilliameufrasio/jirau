# Caderno de gastos

Uma pessoa anota, no próprio aparelho, quem recebeu o dinheiro, o valor e a categoria. O núcleo Rust abre o SQLite com dois SQL timestamped. O primeiro cria `expense`. O segundo acrescenta `category` com o padrão `geral`. Um arquivo que já tinha a primeira versão conserva a linha e passa a mostrar `geral`.

O SQL é o mesmo de `database-migrator/examples/local-ledger/phone`. Os checksums estão em `crates/local-ledger-core/sql/ledger-head.txt`.

Este diretório nasceu de `jirau new` com o template starter. O caderno está nos arquivos do app. O snapshot `.jirau/template-base/` continua sendo o starter, para o `jirau upgrade`.

```sh
cargo test
cargo run -p local-ledger-desktop
```

Android e iOS usam `jirau run android` e `jirau run ios`. O Gradle do Android compila o núcleo deste app. Isso não é o plugin Flutter.
