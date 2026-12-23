# Asteriden: regole di progetto

Fork di Zed (Rust, GPUI) pensato per Flutter, web e React Native: l'esperienza di Android Studio con molta meno RAM.
Le convenzioni Rust e GPUI del repository restano valide: @AGENTS.md
Per qualsiasi modifica visiva segui [DESIGN.md](DESIGN.md).

## Architettura

Clean architecture organizzata per feature. Ogni feature è un crate in `crates/<feature>`, con tre livelli:

| Livello | Contiene | Può dipendere da |
| --- | --- | --- |
| `domain` | Tipi e regole pure, senza I/O né GPUI | nulla |
| `application` | Casi d'uso e stato (`Entity`), orchestrazione | `domain`, `infrastructure` |
| `infrastructure` | Processi (`adb`, `simctl`, `flutter`), file system, parser | `domain` |
| `ui` | Pannelli, toolbar, menu | `application`, `domain` |

- Il codice dei crate originali di Zed si tocca il meno possibile: solo i punti di aggancio. Così gli aggiornamenti da upstream restano facili.
- Una feature non importa i moduli interni di un'altra: usa ciò che l'altra espone nel file radice del crate.
- Niente `mod.rs`: il modulo `domain` sta in `src/domain.rs`, i suoi file in `src/domain/`.

## File

- Massimo **150 righe per file**, test compresi. Se un file cresce, dividilo per responsabilità.
- La regola vale per i file nuovi. Quelli già esistenti non vanno rifattorizzati solo per rispettarla.
- Un file, una responsabilità, con un nome che la descrive.

## Prestazioni

- Mai bloccare il thread della UI: I/O e processi vanno in `background_spawn`.
- Niente polling quando il pannello non è visibile. Preferisci eventi e aggiornamenti su richiesta.
- Ogni processo esterno ha un timeout e un errore leggibile in interfaccia.
- Nei progetti a più moduli analizza solo i pacchetti dei file aperti.
- Un'ottimizzazione si dichiara solo dopo averla misurata.

## Qualità

- I parser degli output esterni sono funzioni pure con test su output reali.
- Prima di chiudere un lavoro: `cargo test -p <crate>` e `./script/clippy -p <crate>`.
- Le modifiche alla UI si provano nell'app, in tema chiaro e scuro.
- Non scrivere mai nei progetti aperti dall'utente se non lo chiede.

## Comandi

```bash
CARGO_PROFILE_DEV_DEBUG=0 cargo run -p zed --features gpui_platform/runtime_shaders -- --user-data-dir /tmp/ide-dev
cargo test -p device_panel
```

## Commit

- Messaggi all'imperativo, senza prefissi `feat:` o `fix:`.
- Nessuna riga `Co-authored-by` o riferimento a strumenti AI: compare solo il nome dell'autore.
