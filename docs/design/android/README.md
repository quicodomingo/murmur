# Murmur per a Android · paquet per a Claude Code

És a `docs/design/android/`, i el `CLAUDE.md` en porta aquestes normes:

```markdown
## Disseny d'Android
- Per a qualsevol canvi a `mobile/android`, segueix `docs/design/android/ANDROID.md`.
- Referències visuals: `docs/design/android/screens/`. Mides i textos exactes: `docs/design/android/mockups/`.
- Colors només a través de `MurmurPalette` (`ui/Palette.kt`, generat; no l'editis a mà).
- Material 3 vestit amb la paleta de Murmur, sense color dinàmic.
```

Contingut:
- `ANDROID.md`: l'encàrrec. Principis, mides, les 15 pantalles amb el fitxer que toca cadascuna, gest enrere, accessibilitat i fases.
- `screens/`: una imatge per tauler del disseny (sovint mode clar i fosc al costat).
- `mockups/`: les mateixes pantalles en HTML estàtic.

Primer encàrrec suggerit per a Claude Code: "Fes la fase 1 d'`ANDROID.md` (llista i FAB) i un commit."
