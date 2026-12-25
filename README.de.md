# WingView

Eine Infoanzeige für Star Citizen auf dem zweiten Bildschirm deines PCs: Schiff und Spieler auf einen Blick, ohne Bedienelemente. Englisch: [README.md](README.md)

Dieses Projekt ist inoffiziell und unabhängig. Roberts Space Industries und Cloud Imperium Games unterstützen es nicht und haben es nicht freigegeben.

## Was angezeigt wird

- **Flug:** Kurs, Tempo, Höhe, Steigen, G-Kraft, Atmosphäre, Boost, Fahrwerk, VTOL, Licht, Hauptmodus.
- **Schiff:** Schilde je Seite, Hülle, Wasserstoff und Quantum-Treibstoff, Türen, Warnlampen, Strom für neun Systeme, Flugassistenz.
- **Quantum-Antrieb und Waffen:** Ziel, Ankunft, Entfernung, Hochfahren und Kalibrieren; jede Waffe mit Zustand, Täuschkörper und Störkörper.
- **Spieler:** Gesundheit, Sauerstoff, Nahrung, Wasser, Puls, Temperaturen, Luft, Strahlung, Ort, Zuständigkeit, Waffenruhe, Geld, CrimeStat, verfolgter Auftrag.
- **Computer:** Bildrate, Ping, Paketverlust, Serverleistung, Grafikspeicher, Shard.
- **Alarme:** ein pulsierender Rahmen bei Raketen, Treffern, schwachen Schilden und kurz vor dem Ende eines Quantum-Sprungs.

Zu Fuß füllen die Spielerdaten den ganzen Bildschirm. Die Anzeige passt sich jeder Fenstergröße an, quer und hochkant.

## Voraussetzungen

- Windows 10 oder neuer mit OpenGL 2.1 oder neuer.
- Eine Star-Citizen-Version mit Telemetrie-Dienst (gebaut gegen die SDK-Version `sc-5.0.4`).

## Einrichten

1. Öffne im Spiel **Options > Comms, FOIP, VR & Head Tracking** und scrolle ganz nach unten.
2. Stelle **Game Telemetry** auf **Yes**. Für Bildrate und Ping stelle auch **Game Telemetry Debug Info** auf **Yes**.
3. Klicke auf **Game Telemetry Passphrase**, um die Passphrase zu kopieren.
4. Starte `wingview.exe`, füge die Passphrase ein und klicke auf **Speichern und verbinden**.

**Game Telemetry Actions** und **Local Services Access** können bleiben, wie sie sind. Das Programm ist nicht signiert, deshalb warnt Windows beim ersten Start möglicherweise.

| Eingabe | Wirkung |
| --- | --- |
| Rechtsklick | Menü |
| F11 oder Doppelklick | Vollbild |
| F2 | Einstellungen |

`wingview.exe --demo` zeigt einen erfundenen Flug ohne das Spiel.

## Grenzen und Daten

- WingView liest nur mit. Es sendet nie eine Aktion an das Spiel.
- Die Telemetrie wird angezeigt und weder gespeichert noch weitergegeben. Es gibt kein Konto, keinen Server und kein Tracking.
- Windows verschlüsselt die Passphrase mit deinem Benutzerkonto. Sie liegt in `%APPDATA%\wingview`. Lösche diesen Ordner, um alle Daten zu entfernen.
- Das Spiel verschlüsselt die Verbindung nicht. WingView lehnt öffentliche Adressen ab.
- Version 0.1.0 ist gegen ein nachgebautes Spiel und unter Wine getestet, nicht gegen das echte Spiel.
- Bevor du das Programm weitergibst, nenne hier einen Kontakt für Hilfe und Datenschutz. Das verlangen die Entwicklerbedingungen des Spiels.

## Bauen

Siehe [docs/operations.md](docs/operations.md).

```bash
make test
make build     # target/x86_64-pc-windows-gnu/release/wingview.exe
make demo
```

## Lizenz

Eigener Code: [MIT](LICENSE). Das Star-Citizen-SDK, das im Programm steckt, steht unter der [Star Citizen Developer Terms and Licence](third_party/star-citizen/LICENSE). Sie erlaubt nur kostenlose, nicht kommerzielle Star-Citizen-Projekte. Die Schrift Saira steht unter der [SIL Open Font License](third_party/saira/OFL.txt). Lizenzen der enthaltenen Rust-Pakete: [third_party/CRATES.txt](third_party/CRATES.txt).
