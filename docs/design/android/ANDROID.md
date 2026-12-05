# Murmur per a Android · encàrrec de disseny

Aquest document porta a l'app d'Android (`mobile/android`) el disseny de Murmur per a Android. Parteix de la versió d'iPhone (`docs/mockups/mobil.html`) i l'adapta a les maneres d'Android: Material 3, gest enrere, notificació en primer pla, permisos, widgets i plegables.

Fonts de veritat, per ordre:
1. **Aquest document** per a tot el que és propi d'Android.
2. `docs/design/DESIGN.md` per a la marca, els temes, els tokens i el to dels textos.
3. `docs/mockups/mobil.html` per al contingut i el comportament que comparteix amb l'iPhone.

Referències visuals d'aquest paquet: `screens/` (una imatge per tauler, sovint mode clar i fosc al costat) i `mockups/` (el mateix en HTML estàtic, per treure'n mides i textos).

## Principis

- **Mateix producte, maneres d'Android.** El contingut, els textos, els colors dels parlants i la marca Eco són els de l'iPhone. Canvien la navegació, els components i les integracions amb el sistema.
- **Colors només de `MurmurPalette`** (`ui/Palette.kt`, generat per `tools/mobile-theme.mjs`; no l'editis a mà). Cap hexadecimal nou als composables. Si cal un token nou, afegeix-lo a `app/src/murmur-theme.css` i regenera.
- **Material 3 amb la paleta de Murmur.** Fes servir els components de `androidx.compose.material3` (FAB estès, pestanyes, fulls inferiors, diàlegs, snackbar, interruptors, xips) i vesteix-los amb `LocalPalette`. No facis servir el color dinàmic de Material You: Murmur té tema propi (Negre i àcid, Monocrom, Formigó i vermell).
- **Tipografia:** Roboto del sistema per a la interfície; Space Grotesk Bold només per al logotip "murmur". Temps i durades sempre amb xifres tabulars (`Tabular`), mai amb una font monoespaiada.
- **L'àcid (#D4FF3A) mai com a text ni com a línia sobre fons clar.** En clar, només com a fons amb text negre (FAB, "Tu", tessel·la i widget). En fosc pot ser text (marques de temps).
- **Textos en català, sense guions llargs.** Strings a `res/values-ca`, i les traduccions a `values-es`, `values-eu` i `values` (anglès).
- **Edge-to-edge** (ja actiu a `MainActivity`): respecta `systemBarsPadding` i `navigationBarsPadding`.
- **Objectius tàctils de 48 dp** com a mínim, i `contentDescription` a tots els botons d'icona.

## Mides i components de referència

| Element | Especificació |
|---|---|
| Barra superior | 64 dp. Títol a l'esquerra, 20 sp, pes 500. Fletxa enrere a l'esquerra i accions (48 dp) a la dreta |
| Barra de marca (llista) | Icona Eco de 32 dp, "murmur" 24 sp Space Grotesk, ordinador (amb insígnia de reunions per enviar) i configuració a la dreta |
| Cerca | `SearchBar` de 56 dp, radi complet, fons `fillSubtle`, "Cerca a totes les reunions" |
| Targeta de reunió | Radi 16, fons `fillSubtle`, padding 14×16, icona de 40 dp (mòbil o ordinador), títol 16 sp/500, durada a la dreta, meta 13 sp, primera frase 14 sp en una línia |
| Reunió en curs a la llista | Fons `background`, contorn de 2 dp en `textPrimary`, punt vermell amb halo i "REC 12:34" en `recordingLabel` |
| FAB "Grava" | `ExtendedFloatingActionButton` de 56 dp, radi 16, a baix a la dreta (16 dp de marge). Fons `accent`, text `onAccent`, icona de micròfon |
| FAB mentre grava | Fons `recordingPill`, tres barres de nivell àcides, "Gravant 12:34". Torna a la gravació |
| Pestanyes | `PrimaryTabRow`: indicador de 3 dp en `textPrimary`, 48 dp d'alçada |
| Barra de gravació | `HorizontalFloatingToolbar` (Material 3 Expressive): Marca, Foto, Pausa en una píndola de 64 dp (`segmentedTrack`), i al costat Atura, botó de 64 dp, radi 20, `newMeeting`/`onNewMeeting` |
| Atura armat | Mateix botó en vermell (#D70015) amb text "Toca per aturar" durant 3 s |
| Etiqueta de parlant | 12 sp/600, radi 6, `speakerNTint` amb `speakerNText`. "Tu" en `you`/`onYou` |
| Full inferior | `ModalBottomSheet`, radi 28, nansa de 32×4 |
| Diàleg | `AlertDialog`, radi 28, títol 24 sp, botons de text a la dreta |
| Snackbar | Superfície inversa, radi 4, acció en àcid (fosc) o oliva (clar) |
| Interruptor | `Switch` de Material 3: actiu amb pista `toggleOn` i polze amb check |

## Pantalles

Cada apartat diu què ha de fer la pantalla i quin fitxer toca. La imatge de referència és a `screens/`.

### A · Arrencada i benvinguda (`screens/01-arrencada.png`)
- **Arrencada:** `androidx.core:core-splashscreen`. Icona Eco dins el cercle que imposa el sistema, sobre `background`. La icona pot ser un `AnimatedVectorDrawable` (fins a 1 s): l'eco de la "m" es desdobla en tres ressons que s'allunyen i tornen, com a l'iPhone. En sortir (`setOnExitAnimationListener`), la marca s'encongeix i vola fins a la icona de la barra de marca mentre la llista apareix. Uns 1,3 s en total, el temps de carregar el motor (`store.ready`). Amb les animacions desactivades (`Settings.Global.ANIMATOR_DURATION_SCALE` a 0), només un fos.
- Mentre el motor carrega i no hi ha arrencada animada: "Preparant Murmur…" a sota (ja existeix com a `Loading()`).
- **Benvinguda** (només el primer cop): icona de 88 dp, "Benvinguda a Murmur", la frase del producte i "Privat, perquè tot passa al telèfon. Res no surt d'aquí si tu no ho vols." Punts de pàgina a baix a l'esquerra i "Comença" a la dreta. Les pàgines "Què fa" són les de l'iPhone (B a F de `mobil.html`).

### B · Permisos (`screens/02-permisos.png`)
- Abans del primer diàleg del sistema, una pantalla "Abans de gravar" explica els tres permisos amb icona i una frase:
  - **Micròfon** (necessari).
  - **Notificacions** (Android 13+; sense, continua gravant però sense controls a la notificació).
  - **Sense límit de bateria** (opcional).
- "Continua" llança la petició que ja hi ha a `MainActivity.newMeeting()` (`RequestMultiplePermissions`). "Ara no" torna a la llista. Mou aquest flux al final de l'onboarding perquè la primera gravació no comenci amb diàlegs.
- Si el micròfon es denega per sempre, la pantalla de gravar mostra un missatge amb el botó "Obre la configuració" (`ACTION_APPLICATION_DETAILS_SETTINGS`).
- **Bateria:** obre la configuració del sistema (`ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS`) en lloc de demanar `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` directament, perquè Google Play limita aquest permís. Comprova quina via accepta la política de Play abans de publicar.

### 1 · Inici, sense cap reunió (`screens/03-inici-buit.png`)
- Missatge centrat "Grava la primera reunió", la frase i "Per gravar cal el consentiment de tothom qui hi participa." La llum àcida radial del fons, com a l'iPhone.
- Xips a baix a l'esquerra: idioma ("Català + castellà") i gent a la sala ("Només jo"). Obren el mateix selector que a l'iPhone.
- FAB "Grava" a baix a la dreta, a sobre dels xips.
- Fitxer: `HomeScreen.kt` (`Empty()`), i treure el `Dock` centrat.

### 2 · Inici amb reunions, mentre en graves una (`screens/04-inici.png`)
- Barra de marca, cerca, i la llista per dies (Avui, Ahir, Aquesta setmana), com ara.
- La reunió en curs a dalt de tot, perfilada (`LiveCard`).
- El FAB passa a "Gravant 12:34" i torna a la gravació. Substitueix el `Dock` actual, que imita la barra de l'iPhone.
- L'ordinador a la barra de marca porta la insígnia amb les reunions per enviar.

### 3 · Gravant (`screens/05-gravant.png`)
- Barra superior: enrere (torna a la llista, **no atura**), títol de la reunió, menú ⋮ (canvia el nom, idioma, descarta).
- Forma d'ona amb el regle de minuts i el moment actual en vermell, "Gravant · Català + castellà" amb punt vermell, i el temps de 45 sp.
- Pestanyes Transcripció / Notes · N.
- Frases amb l'etiqueta del parlant i el minut. El text provisional en `textSecondary` amb el cursor.
- Barra flotant a baix: Marca, Foto i Pausa a la píndola, Atura al costat (vegeu la taula).
- Fitxer: `RecordingScreen.kt`. Els quadrats actuals (`Square`) passen a la barra flotant.

### 4 · Notes, mentre graves (`screens/06-notes.png`)
- La línia "Gravant · 00:12:52" sota el títol en lloc de la forma d'ona, per deixar lloc al teclat.
- Cada nota amb el minut al marge en `timestamp`. Les fotos queden al minut on es fan.
- Barra de format sobre el teclat (`imePadding`): H1, H2, llista, casella, foto i el minut actual a la dreta. Ja existeix com a `NotesFormatBar`.

### 5 · Aturar i desar (`screens/07-atura.png`)
- Atura demana dos tocs: el primer posa el botó en vermell amb "Toca per aturar" durant 3 s (la notificació ja ho fa amb `stopArmed`).
- En desar, torna a la llista i mostra un `Snackbar` "Reunió desada" amb l'acció "Obre". Res de diàlegs modals.

### 6 · Acabada al mòbil i compartir (`screens/08-acabada.png`)
- Capçalera: dia, hora, durada i veus; títol de 28 sp; xip "+ Etiqueta".
- Avís en targeta: "Quan el telèfon trobi l'ordinador, hi afegirà el títol, el resum i la passada de Whisper. Ara és la transcripció ràpida."
- Compartir (icona a la barra superior) obre el full de compartir del sistema (`Intent.createChooser` amb `ACTION_SEND` i el `FileProvider` que ja hi ha). A dalt del full, xips per triar el format: Text, Markdown, Subtítols .srt, Àudio.
- Fitxer: `MeetingScreen.kt`.

### 7 · Tornada de l'ordinador (`screens/09-resum.png`)
- Pestanyes Resum / Transcripció / Notes.
- "Revisada al MacBook de Quico, fa 5 min" amb punt verd, entradeta, targetes To i Qui ha parlat, Decisions i Tasques amb el minut enllaçat. És la portada de l'ordinador.
- Depèn de la sincronització amb l'ordinador, que encara no existeix a Android (vegeu Fases).

### 8 · Notificació fixa i pantalla bloquejada (`screens/10-notificacio.png`)
- Android no té Live Activity ni Dynamic Island. La gravació és el servei en primer pla que ja existeix (`RecordingService`, tipus `microphone`).
- Notificació: icona Eco monocroma sobre cercle vermell, "Murmur · Gravant", títol de la reunió, temps (ja amb `setUsesChronometer`), l'última frase, una barra de progrés i les accions Marca, Pausa i Atura (ja hi són).
- **Android 16 (Live Updates):** demana que la notificació sigui *promoted ongoing* perquè surti destacada a la pantalla bloquejada i amb un xip a la barra d'estat (xip vermell amb la marca i el temps). Requereix el permís `POST_PROMOTED_NOTIFICATIONS`, `setRequestPromotedOngoing(true)` i un text curt per al xip (`setShortCriticalText`). Comprova els noms exactes a la documentació d'Android 16 i deixa el comportament actual a les versions anteriors.
- Fitxer: `RecordingService.kt`.

### 9 · Configuració ràpida i widgets (`screens/11-acces.png`)
- **Tessel·la de configuració ràpida** (`TileService`): "Murmur · Toca per gravar". Tocar-la comença a gravar (amb els permisos ja donats) i obre la gravació; mentre grava, la tessel·la és activa i diu el temps. En acabar l'onboarding, proposa afegir-la amb `StatusBarManager.requestAddTileService` (Android 13+).
- **Widgets** amb Jetpack Glance (`androidx.glance:glance-appwidget`):
  - 4×2: les reunions d'avui i el botó "Grava".
  - 2×2 mentre grava: "REC", el temps, Pausa i Atura.
  - 2×2: només "Grava", fons àcid amb la marca.
- Els widgets fan servir la paleta del tema triat, no el color dinàmic del fons de pantalla.

### 10 · Els parlants (`screens/12-parlants.png`)
- Tocar l'etiqueta d'un parlant obre un **full inferior** (no un menú desplegable): capçalera amb l'etiqueta i "0:12 · 14 frases", i les opcions "Canvia el nom…", "Aquesta frase és de…" i "Ajunta amb una altra veu". A sota, les veus de la reunió en xips.
- "Canvia el nom" obre un `AlertDialog` amb un camp de text amb contorn i suggeriments en xips.
- Fitxer: `Components.kt` (`SpeakerMenu`, `SpeakerNameDialog`).

### 11 · Seleccionar i eliminar (`screens/13-llista.png`)
- Mantenir premuda una reunió entra en **mode selecció**: la barra superior passa a "N seleccionades" amb tancar, compartir, etiqueta i eliminar; cada targeta seleccionada mostra un check.
- **Lliscar cap a l'esquerra** (`SwipeToDismissBox`) mostra el fons vermell amb "Elimina". En deixar-la anar, s'elimina i surt un snackbar "Reunió eliminada" amb "Desfés". No cal diàleg de confirmació.
- Fitxer: `HomeScreen.kt` (`MeetingCard` ja té `onLongClick`).

### 12 · Connectar amb l'ordinador i configuració (`screens/14-connecta.png`)
- **Connectar:** càmera a pantalla completa (CameraX + escàner de codis), marc amb cantonades àcides, i un full inferior fix amb "Escaneja el codi de l'ordinador" i els tres passos. "Les reunions passaran a l'ordinador quan estigueu a la mateixa xarxa, xifrades. Mai per cap servidor."
- **Configuració:** títol gran (`LargeTopAppBar`), llista amb icones a l'esquerra i encapçalaments de secció: Ordinador (amb "Ara" per sincronitzar i "Envia les reunions soles"), Transcripció (Idioma, La teva veu), Gravació (Micròfon, **Bateria**, Notificacions, que obre la configuració del sistema de l'app), Aparença (Tema i mode).
- Encara no hi ha pantalla de configuració a Android: és nova.

### 13 · Plegables (`screens/15-plegable.png`)
- **Obert** (amplada `EXPANDED` de `WindowSizeClass`): llista i reunió alhora, amb `ListDetailPaneScaffold` de `material3-adaptive`. La llista a l'esquerra (40 %), la reunió o la gravació a la dreta.
- **Mig plegat damunt la taula** (`FoldingFeature` amb `state == HALF_OPENED` i plec horitzontal, via `WindowInfoTracker`): a dalt el temps en gran i l'última frase; a baix Marca, Foto, Pausa i Atura en botons grans, i "Escriu una nota…".
- Substitueix l'iPhone Duo dels mockups de l'iPhone.

## Gest enrere

- Activa la **previsualització del gest enrere** (`android:enableOnBackInvokedCallback="true"` al manifest) i fes servir `PredictiveBackHandler` on hi hagi transició.
- Des de la gravació, enrere torna a la llista i la gravació continua (el FAB ho recorda). No aturis mai una gravació amb el gest enrere.
- Els fulls inferiors i els diàlegs es tanquen amb enrere.

## Accessibilitat

- `contentDescription` a tots els botons d'icona (Marca, Foto, Pausa, Atura, ordinador, configuració, compartir).
- El temps que canvia cada segon no s'ha d'anunciar a TalkBack cada segon: anuncia l'estat ("Gravant", "En pausa") i deixa el temps com a text llegible a demanda.
- Amb les animacions desactivades: sense parpelleig del REC, sense barres de nivell animades i sense cursor parpellejant.
- Contrast de 4,5:1 per al text. Per això l'àcid no és mai text en mode clar.

## Fases suggerides

1. **Llista i FAB:** barra de marca, cerca, targetes, FAB "Grava" i "Gravant", snackbar en desar. Treure el `Dock`.
2. **Gravació:** barra flotant, Atura armat, pestanyes, notes amb la barra de format.
3. **Parlants i llista:** full inferior dels parlants, diàleg de nom, mode selecció i lliscar per eliminar amb "Desfés".
4. **Sistema:** arrencada animada, benvinguda i pantalla de permisos, notificació amb Live Updates a Android 16, gest enrere.
5. **Fora de l'app:** tessel·la de configuració ràpida i widgets amb Glance.
6. **Configuració** (pantalla nova) amb la secció Bateria i el tema.
7. **Ordinador:** connectar amb codi, sincronització i la pantalla de tornada amb el resum. Depèn del protocol que ja fa servir l'iPhone (`app/src-tauri/src/mobile.rs` a l'ordinador).
8. **Plegables:** llista i detall, i el mode taula.

Cada fase s'ha de poder provar sola. Fes un commit per fase.

## Pendent o fora d'abast

- Les pantalles de l'iPhone que a Android són gairebé iguals i no s'han dibuixat de nou: la teva veu, el "…" mentre graves, "Murmur, sóc la Laia" i els estats de sincronització de l'ordinador. Fes-les seguint `mobil.html` amb els components d'aquest document.
- Tauletes: el disseny de plegable obert serveix per a l'amplada `EXPANDED`; no hi ha disseny específic de tauleta.
