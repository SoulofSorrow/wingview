# WingView

Eine Infoanzeige für Star Citizen auf dem zweiten Bildschirm deines PCs: Schiff und Spieler auf einen Blick, ohne Bedienelemente. Englisch: [README.md](README.md)

Dieses Projekt ist inoffiziell und unabhängig. Roberts Space Industries und Cloud Imperium Games unterstützen es nicht und haben es nicht freigegeben.

## Bilder

| Im Flug | Raketenalarm |
| --- | --- |
| ![Im Flug](docs/images/flight.jpg) | ![Raketenalarm](docs/images/alert.jpg) |
| **Zu Fuß** | **Eigene Deck-Seiten von WingPad bearbeiten** |
| ![Zu Fuß](docs/images/on-foot.jpg) | ![Eigene Deck-Seiten von WingPad bearbeiten](docs/images/own-pages.jpg) |

Alle Bilder zeigen Demo-Daten.

## Was angezeigt wird

- **Flug:** Kurs, Tempo, Höhe, Steigen, G-Kraft, Atmosphäre, Boost, Fahrwerk, VTOL, Licht, Hauptmodus.
- **Schiff:** Schilde je Seite, Hülle, Wasserstoff und Quantum-Treibstoff, Türen, Warnlampen, Strom für neun Systeme, Flugassistenz.
- **Quantum-Antrieb und Waffen:** Ziel, Ankunft, Entfernung, Hochfahren und Kalibrieren; jede Waffe mit Zustand, Täuschkörper und Störkörper.
- **Spieler:** Gesundheit, Sauerstoff, Nahrung, Wasser, Puls, Temperaturen, Luft, Strahlung, Ort, Zuständigkeit, Waffenruhe, Geld, CrimeStat, verfolgter Auftrag.
- **Computer:** Bildrate, Ping, Paketverlust, Serverleistung, Grafikspeicher, Shard.
- **Alarme:** ein pulsierender Rahmen und ein Ton bei Raketen, Treffern, Kampfunfähigkeit, schwachen Schilden, wenig Treibstoff und kurz vor dem Ende eines Quantum-Sprungs.

Zu Fuß füllen die Spielerdaten den ganzen Bildschirm. Die Anzeige passt sich jeder Fenstergröße an, quer und hochkant.

## Voraussetzungen

- Windows 10 oder neuer mit OpenGL 2.1 oder neuer.
- Eine Star-Citizen-Version mit Telemetrie-Dienst (gebaut gegen die SDK-Version `sc-5.0.4`).

## Einrichten

1. Öffne im Spiel **Options > Comms, FOIP, VR & Head Tracking** und scrolle ganz nach unten.
2. Stelle **Game Telemetry** auf **Yes**. Für Bildrate und Ping stelle auch **Game Telemetry Debug Info** auf **Yes**.
3. Klicke auf **Game Telemetry Passphrase**, um die Passphrase zu kopieren.
4. Starte `wingview.exe`, füge die Passphrase ein und klicke auf **Speichern und verbinden**.

**Game Telemetry Actions** und **Local Services Access** können für WingView allein bleiben, wie sie sind. Das Programm ist nicht signiert, deshalb warnt Windows beim ersten Start möglicherweise.

| Eingabe | Wirkung |
| --- | --- |
| Rechtsklick | Menü |
| F11 oder Doppelklick | Vollbild |
| F2 | Einstellungen |

`wingview.exe --demo` zeigt einen erfundenen Flug ohne das Spiel.

## Ton

Öffne mit Rechtsklick **Tonausgabe**, um die Alarmtöne ein- oder auszuschalten und das Gerät zu wählen, das sie abspielt. **Probeton** spielt einen Ton zum Testen. Ist das gewählte Gerät nicht angeschlossen, bleibt WingView stumm. Die Lautstärke stellst du im Lautstärkemixer von Windows ein.

## Zusammen mit WingPad

WingView und WingPad auf dem Tablet können sich die Anzeigen teilen, damit nichts doppelt zu sehen ist.

1. Stelle im Spiel **Local Services Access** auf **External**. Das braucht WingPad auch ohne WingView.
2. Trage in beiden Programmen dieselbe Passphrase ein.
3. Öffne in WingView mit Rechtsklick **Anzeigen verteilen** und schalte **Mit WingPad auf dem Tablet teilen** ein. Fragt die Windows-Firewall, erlaube WingView in privaten Netzwerken (TCP-Port 2943).
4. Wähle für jede Anzeige **PC** oder **Tablet**.

Deine eigenen Deck-Seiten von WingPad bearbeitest du mit Rechtsklick unter **Eigene Seiten bearbeiten**. WingPad muss dabei offen und verbunden sein. Gespeichert werden die Seiten auf dem Tablet.

Solange kein Tablet verbunden ist, zeigt der PC alles. Nötig ist eine WingPad-Version, die das gemeinsame Layout unterstützt.

## Grenzen und Daten

- WingView liest nur mit. Es sendet nie eine Aktion an das Spiel.
- Die Telemetrie wird angezeigt und weder gespeichert noch weitergegeben. Es gibt kein Konto, keinen Server im Internet und kein Tracking.
- Beim Start, höchstens einmal am Tag, fragt WingView bei GitHub nach einer neuen Version. GitHub sieht dabei deine IP-Adresse, aber nichts über dich oder das Spiel. WingView zeigt nur einen Hinweis; der Download öffnet sich im Browser. Mit Rechtsklick und **Nicht mehr nach Updates suchen** schaltest du das ab.
- Teilst du das Layout, erfährt das Tablet nur die Namen der Anzeigen und deine Änderungen an seinen Deck-Seiten. Die Passphrase wird dabei nie übertragen.
- Windows verschlüsselt die Passphrase mit deinem Benutzerkonto. Sie liegt in `%APPDATA%\wingview`. Lösche diesen Ordner, um alle Daten zu entfernen.
- Das Spiel verschlüsselt die Verbindung nicht. WingView lehnt öffentliche Adressen ab.
- Version 0.2.0 ist gegen ein nachgebautes Spiel und unter Wine getestet, nicht gegen das echte Spiel.
- Hilfe und Fragen zum Datenschutz: [Issue auf GitHub öffnen](https://github.com/SoulofSorrow/wingview/issues). Issues sind öffentlich, schreibe dort also nie deine Passphrase hinein.

## Bauen

Siehe [docs/operations.md](docs/operations.md).

```bash
make test
make build     # target/release/wingview.exe, unter Linux target/x86_64-pc-windows-gnu/release/wingview.exe
make demo
```

## Lizenz

Eigener Code: [MIT](LICENSE). Das Star-Citizen-SDK, das im Programm steckt, steht unter der [Star Citizen Developer Terms and Licence](third_party/star-citizen/LICENSE). Sie erlaubt nur kostenlose, nicht kommerzielle Star-Citizen-Projekte. Die Schrift Saira steht unter der [SIL Open Font License](third_party/saira/OFL.txt). Lizenzen der enthaltenen Rust-Pakete: [third_party/CRATES.txt](third_party/CRATES.txt).
