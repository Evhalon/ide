# Design system "Aura"

Riferimento per ogni nuova schermata, pannello o componente dell'IDE.
L'idea: un guscio sfumato e silenzioso, dentro cui galleggiano card arrotondate con il contenuto.

## Principi

1. **Il codice viene prima.** La cornice resta neutra, il colore indica solo stato o azione.
2. **Una superficie per ogni compito.** Editor, pannelli e terminale sono card separate.
3. **Contrasto invertito per ciò che è attivo.** Navy su chiaro, quasi bianco su scuro.
4. **Forme morbide, righe sottili.** Raggi ampi, bordi da 1 px, ombre appena visibili.
5. **Chiaro e scuro hanno pari dignità.** Ogni novità si verifica in entrambi.
6. **Leggerezza reale.** Niente sfocature o animazioni continue: costano CPU, GPU e batteria.

## Token colore

| Ruolo | Chiave del tema | Chiaro | Scuro |
| --- | --- | --- | --- |
| Guscio | `background` | `#dfe8f6` | `#0a0a0a` |
| Card | `surface.background` | `#ffffff` | `#161616` |
| Superficie elevata | `elevated_surface.background` | `#ffffff` | `#1f1f1f` |
| Hover | `element.hover` | `#eef2f8` | `#262626` |
| Selezione | `element.selected` | `#e3eaf5` | `#303030` |
| Premuto | `element.active` | `#d9e2f0` | `#3a3a3a` |
| Bordo | `border` | `#d5dce8` | `#2e2e2e` |
| Bordo leggero | `border.variant` | `#e6eaf1` | `#242424` |
| Testo, fondo attivo | `text` | `#0a1424` | `#ededed` |
| Testo secondario | `text.muted` | `#566278` | `#a6a6a6` |
| Testo tenue | `text.placeholder` | `#6b778c` | `#8c8c8c` |
| Accento, focus | `text.accent` | `#0b5394` | `#7fb2f0` |

| Stato | Testo chiaro | Fondo chiaro | Testo scuro | Fondo scuro |
| --- | --- | --- | --- | --- |
| Successo | `#0f7b43` | `#e2f5e9` | `#5fd08f` | `#12301f` |
| Avviso | `#915b00` | `#fdf0d5` | `#f0b85a` | `#35260c` |
| Errore | `#c4281c` | `#fde8e6` | `#ff8a80` | `#3a1716` |
| Info | `#0b5394` | `#e4eefb` | `#7fb2f0` | `#262626` |

Il testo normale mantiene un contrasto di almeno 4,5:1 sulla card.
Il guscio sfuma a 135° da `background` a `background` con il 16% di `text.accent`.

### Trasparenza

Editor, pannelli, terminale, schede, toolbar, title bar e status bar hanno alpha `00`.
GPUI non ritaglia i figli sugli angoli arrotondati: un fondo opaco coprirebbe quelli della card.
I canali RGB restano quelli della card (`#ffffff00`, `#16161600`), perché alcuni calcoli di
contrasto li leggono. Le righe fisse dell'albero usano `panel.overlay_background`, opaco.

## Raggi

| Elemento | Raggio | GPUI |
| --- | --- | --- |
| Card | 16 px | `rounded_2xl()` |
| Menu, popover | 8 px | `rounded_lg()` |
| Riga di lista | 6 px | `rounded_md()` |
| Pulsante, scheda, badge, campo di ricerca | pieno | `rounded_full()` |

## Spaziatura

- Scala: 4, 8, 12, 16, 24 px. Usa `DynamicSpacing` dove la densità è configurabile.
- Tra card: 8 px. Interno card con contenuto libero: 12 px.
- Selettori: campo alto 44 px con 16 px ai lati; righe a 6 px dal bordo, testo a 8 px dalla riga.
- Barra laterale: 52 px, pulsanti da 36 px a distanza di 8 px.

## Tipografia

- Interfaccia: font UI del tema. Codice e identificativi: font del buffer.
- Gerarchia tramite dimensione e `text.muted`, non con molti pesi diversi.
- Etichette brevi, prima lettera maiuscola, mai tutto maiuscolo.

## Componenti

**Barra laterale.** Pulsanti tondi. In alto i pannelli a sinistra, in fondo quelli a destra e
in basso. Attivo: fondo `text`, icona `surface.background`. Badge in alto a destra, tooltip
con scorciatoia, menu contestuale con posizione e larghezza.

**Card.** Fondo `surface.background`, bordo `border.variant`, ombra 0/2/8 px al 6%.
Mai una card dentro un'altra: per dividere il contenuto usa spazio o una riga sottile.

**Pillola.** Forma predefinita di `Button` e `IconButton`. Una sola azione primaria per vista:
fondo `text` e testo `surface.background`. Le altre sono con contorno o senza fondo.

**Badge.** Pillola piccola con fondo e testo dello stesso stato. Contiene una parola o un numero.

**Controllo segmentato.** Contenitore a pillola con bordo; il segmento attivo ha colori invertiti.
Da due a quattro voci, altrimenti usa un menu.

**Lista.** Una riga per elemento, icona a sinistra, azioni a destra. Dettagli in `text.muted`.

**Menu.** Fondo `elevated_surface.background`, voci raggruppate con separatori, scorciatoie a destra.

**Palette di ricerca.** Cerca file, `Picker::palette()`. È l'unica superficie con sfumatura e ombra
profonda, perché galleggia sopra tutto.
- Raggio 20 px, bordo `text` al 14%, sfumatura verticale da `elevated_surface.background` a
  `surface.background` (su chiaro verso `background`), quasi opaca: GPUI non sfoca lo sfondo.
- Campo alto 60 px con testo da 17,5 px; linee divisorie `text` al 10%.
- Righe da 54 px: icona in un riquadro, nome in semigrassetto, percorso sotto in `text.muted`.
  Selezione: raggio 14 px, `element.selected`, bordo `border.selected`, tasto invio a destra.
- Ingresso solo all'apertura: 200 ms, dissolvenza e salita di 14 px, righe in cascata ogni 22 ms.
  Con `reduce_motion` compare subito.

## Stati

| Stato | Trattamento |
| --- | --- |
| Hover | Fondo `element.hover` |
| Focus da tastiera | Bordo `border.focused`, sempre visibile |
| Selezionato | Fondo `element.selected` nelle liste, colori invertiti nella barra |
| Disabilitato | `text.disabled`, nessun hover, tooltip con il motivo |
| In corso | Testo che dice cosa succede ("Avvio del simulatore…") |
| Vuoto | Una frase e l'azione per uscirne |
| Errore | Cosa è fallito e come rimediare, accanto al punto in cui è successo |

## Da fare e da evitare

- Sì: colori solo da `cx.theme().colors()` e `cx.theme().status()`.
- Sì: etichetta accessibile e navigazione da tastiera per ogni pulsante con sola icona.
- Sì: affianca sempre testo o icona al colore di stato.
- No: valori esadecimali nel codice Rust.
- No: fondi opachi `editor_background` o `panel_background` attesi dentro una card.
- No: ombre forti (tranne la palette), sfumature dentro le card, più azioni primarie nella stessa vista.

## Dove sta nel codice

| Cosa | File |
| --- | --- |
| Temi Aura Light e Aura Dark | `assets/themes/aura/aura.json` |
| Card, sfumatura, distanze | `crates/workspace/src/card_layout.rs` |
| Barra laterale | `crates/workspace/src/dock/panel_rail.rs` |
| Pulsante e menu della barra | `crates/workspace/src/dock/panel_button.rs`, `panel_button_menu.rs` |
| Palette di ricerca | `crates/picker/src/render/palette.rs`, `crates/file_finder/src/finder_row.rs`, `open_animation.rs` |
| Forma dei pulsanti | `crates/ui/src/components/button/button_like.rs` |

Card e distanze valgono con ogni tema, anche se installato: con un tema opaco la card prende il
colore dell'editor o del pannello e il guscio è a tinta unita. Per fondere un colore con lo sfondo dell'editor usa
`ThemeColors::editor_backdrop()`, che restituisce la card quando l'editor è trasparente.
