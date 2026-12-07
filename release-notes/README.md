# Release-Notizen

Für jedes Release liegt hier eine Datei `vX.Y.Z.md`. Der CI-Job „Publish GitHub release“ nimmt sie, sobald der Tag `vX.Y.Z` existiert:

- Die erste Überschrift `## …` wird zum Titelzusatz: „K.L.A.U.S. Sequencer 58 vX.Y.Z – …“.
- `__SHA__` wird durch die SHA-256 der portablen EXE ersetzt, `__SHA_SETUP__` durch die des Installers.
- Der Tag muss zur Version in `Cargo.toml` passen, sonst bricht der Job ab.

Ablauf für ein Release: Version in `Cargo.toml` erhöhen, CHANGELOG-Abschnitt benennen, Notiz hier anlegen, mergen, Tag setzen. Den Rest erledigt die CI: EXE und Installer bauen, Build-Attestation, Prüfsummen, Release.
