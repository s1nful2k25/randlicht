# Randlicht

[English](README.md) · **Deutsch**

Live-Ambilight für einen oder zwei Monitore an einem WLED-Controller. Du brauchst die lokale IPv4-Adresse des Controllers und die Anzahl der **einzeln adressierbaren LEDs pro Seite**. Bei Streifen mit Gruppen zählt eine gemeinsam angesteuerte Gruppe als eine LED.

## Downloads

[Android TV · APK](https://github.com/s1nful2k25/randlicht/releases/latest/download/Randlicht-TV.apk) · [MS2130 USB · YUY2 640 × 480 @ 30 FPS · Experimentell](https://github.com/s1nful2k25/randlicht/tree/main/tv)

[Windows x64 · Randlicht.exe](https://github.com/s1nful2k25/randlicht/releases/latest/download/Randlicht.exe) · [macOS Universal · ZIP](https://github.com/s1nful2k25/randlicht/releases/latest/download/Randlicht-macOS-Universal.zip) · [Alle Releases und Prüfsummen](https://github.com/s1nful2k25/randlicht/releases)

## Schnellstart

Öffne **Randlicht.exe** unter Windows. Nach der Einrichtung reicht bei jedem Start ein Klick auf **Live starten**. Beim Minimieren oder Schließen des Fensters läuft die Ausgabe im Hintergrund weiter. Mit **Stoppen** hältst du die Ausgabe an.

- Trage die WLED-Adresse ein und wähle einen oder zwei Ausgänge. Die Monitorauswahl steht direkt neben jedem Ausgang. Beim Tausch der Monitore wechselt die andere Zuordnung mit.
- Klicke auf die Zahlen rund um die beiden Illustrationen, um die LED-Anzahl je Seite zu ändern. Eine 0 lässt die Seite frei. Die farbigen Punkte markieren die bestückten Seiten. Die Illustrationen sind Beispielbilder.
- Klicke auf einen der vier Eckpunkte, um die erste LED festzulegen. Ein Klick setzt den Versatz auf 0. Stelle die Laufrichtung und bei Bedarf den Versatz ein. Der kleine Pfeil folgt der ersten LED.
- Unter **Profil anpassen** findest du Bildrate, Randtiefe, Glättung, Schwarzschwelle und den lokalen Leistungstest. Die Helligkeit lässt sich je Ausgang auch während der Übertragung ändern.
- Die Statuszeile unten rechts bestätigt das Speichern. Gültige Einstellungen werden automatisch in **Randlicht.json** gespeichert. Unter Windows liegt sie neben der EXE, für die Mac-App im Benutzerordner unter `Library/Application Support/Randlicht`. Leere oder ungültige Eingaben werden nicht übernommen. Die bisherige **Randlicht.ini** wird beim ersten Start eingelesen, wenn die JSON-Datei fehlt. Sie bleibt unverändert. Danach gilt die JSON-Datei.
- Zum Umziehen auf einen anderen Rechner die JSON-Datei in den jeweiligen Konfigurationsordner kopieren und die Bildschirmzuordnung prüfen. Das ZIP enthält keine persönliche WLED-Adresse.

## Infobereich und Menüleiste

**Windows** zeigt das Randlicht-Symbol neben der Uhr oder unter dem Pfeil für ausgeblendete Symbole. Ein Linksklick öffnet das Fenster, ein Rechtsklick das Menü. Ein erneuter Start der EXE zeigt das bestehende Fenster. Bei laufendem Autostart bleibt die Taskleiste frei.

**macOS** zeigt ein Monitor-Symbol in der Menüleiste. Öffne es, um Randlicht zu steuern.

Auf beiden Plattformen bietet das Menü **Randlicht öffnen**, **Live starten** bzw. **Ausgabe stoppen** und **Beenden**. Wenn das System kein Symbol bereitstellen kann, beendet das Schließen des Fensters die App. Nach einem manuellen Stopp startet das Aufwachen die Ausgabe nicht von selbst.

### Arbeitsspeicher im Hintergrund

Seit Version 0.4.1 startet Randlicht bei der Anmeldung ohne Webansicht. Die App lädt die Oberfläche erst beim Öffnen der Einstellungen und gibt sie beim Schließen oder Minimieren wieder frei. Die Lichtsteuerung und das Menü bleiben aktiv. Beim erneuten Öffnen siehst du das aktuelle Profil und den Status der Übertragung.

## Profile

Wähle ein Profil im Hauptfenster. **Profil anpassen** öffnet die Werte des gewählten Profils. Auch bei laufender Ausgabe kannst du das Profil wechseln, die Regler bewegen und die Balkenerkennung umschalten. Die Aufnahme kann sich dabei kurz neu einrichten.

| Profil | FPS | Randtiefe | Glättung | Schwarzschwelle | Balkenerkennung |
|---|---:|---:|---:|---:|---|
| Allround | 60 | 7 % | 20 % | 5 | An |
| Gaming | 60 | 5 % | 0 % | 3 | Aus |
| Filme | 60 | 12 % | 40 % | 8 | An |
| Arbeiten | 30 | 8 % | 60 % | 5 | Aus |

Bei der Übernahme einer älteren Konfiguration erhält Allround die bisherigen Bildwerte. Alle vier Profile beginnen mit den vorhandenen Helligkeiten. Danach merkt sich jedes Profil die Helligkeit je Ausgang getrennt. **Standardwerte** setzt die Bildfilter, Zielrate und Balkenerkennung nur im aktuellen Profil zurück. Die Helligkeiten bleiben erhalten.

Die Montage ist für alle Profile gleich. Sie umfasst Controller-Adresse, Monitore, Anzahl der LEDs, Startpunkte, Laufrichtung und Versatz. Im JSON entspricht `active` der Zeilennummer ab 0. `profiles` enthält die vier Bildprofile. Unter `strips` stehen die Montage und die aktuell verwendeten Helligkeiten.

**Schwarze Balken erkennen** sucht pro Monitor getrennt nach annähernd gleich breiten dunklen Rändern auf gegenüberliegenden Seiten. Die Erkennung erfasst Balken oben und unten sowie links und rechts von etwa 1,6 bis 24 Prozent je Kante. Sie passt die LED-Zonen dem verbleibenden Bild an. Die Randtiefe bezieht sich dann auf diesen Bildausschnitt. Mehrere Messungen stabilisieren Änderungen. Ganz dunkle Bilder behalten den letzten Ausschnitt. Bei Filmen im Fenster, sehr dunklen Spielszenen oder dauerhaft eingeblendeten Menüs kann die Automatik irren. Dann lässt sie sich im aktuellen Profil ausschalten.

## Autostart und Standby

Der Schalter **Autostart** registriert den aktuellen Programmpfad für dein Benutzerkonto. Randlicht startet bei der Anmeldung im Hintergrund mit dem zuletzt aktiven Profil und beginnt die Liveübertragung. Eine normale manuelle Öffnung startet im Bereitschaftsmodus. Halte die EXE und ihre JSON-Datei gemeinsam im selben Ordner. Wenn du das Programm verschiebst, schalte den Autostart vor dem Umzug aus und am neuen Ort wieder ein.

- Windows verwendet den Eintrag `Randlicht` unter `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. Der Desktop wird nach der Anmeldung verfügbar.
- Auf dem Mac richtet der Schalter einen Benutzer-LaunchAgent in `~/Library/LaunchAgents/local.randlicht.plist` ein. Zuerst muss die Bildschirmaufnahme erlaubt sein. Auf beiden Systemen ist der tatsächliche Autostart im Betriebssystem hinterlegt.
- Im Livemodus pausiert die Anwendung beim Systemruhezustand und beim Abschalten der Bildschirme. Sie richtet die Bildschirmaufnahme beim Aufwachen neu ein. Sind Netzwerk oder Monitore noch nicht bereit, versucht sie es erneut. Ein manueller Stopp bleibt bis zum nächsten Start erhalten.
- Während der Liveübertragung setzt Randlicht die WLED-Hintergrundbeleuchtung vorübergehend auf Aus. WLED nutzt für die Livefarben die zuletzt eingestellte Helligkeit. Wenn im Standby keine Daten mehr eintreffen, gehen die LEDs spätestens mit dem WLED-Echtzeit-Timeout aus. Der zuvor eingeschaltete Hintergrund wird beim regulären Stoppen wieder eingeschaltet. Bei einem abrupten Programmabbruch kann der Hintergrund ausgeschaltet bleiben.
- Für diesen Ablauf braucht Randlicht Zugriff auf die WLED-Statusschnittstelle über HTTP-Port 80 und auf DDP über UDP-Port 4048. Verwende eine lokale IPv4-Adresse. WLED-Farbwiedergabe und Rückfall auf Aus wurden mit Version 0.14.4 geprüft. Die Strombegrenzung und die WLED-Startvorgaben bleiben unverändert.
- Ab Version 0.3.1 verarbeitet Randlicht den WLED-Status, sobald die angekündigte Antwort vollständig ist. So kann die Liveübertragung auch dann beginnen, wenn der ESP32 die HTTP-Verbindung offen hält.

## WLED einrichten

1. **WLED einrichten.** Unter *Config → LED Preferences* beide Ausgänge mit den richtigen Längen eintragen. Der erste beginnt bei Index 0, der zweite direkt dahinter. Bei 124 LEDs am ersten Ausgang startet der zweite bei 124. Keine Lücken, keine zusätzliche Umkehrung und kein eigenes LED-Mapping verwenden. Die GPIOs hängen vom konkreten Board ab. Randlicht schreibt keine dauerhafte Hardwarekonfiguration am ESP32.
2. **Empfang prüfen.** In den Sync-Einstellungen von WLED den Echtzeitempfang zulassen, einen etwaigen Override ausschalten und den Empfang auf die gesamte Leiste anwenden. Den Startkanal auf dem Standardwert 1 lassen. Randlicht nutzt RGB über DDP, UDP-Port 4048. Rechner und ESP32 müssen einander im lokalen Netz erreichen können.
3. **Lichttest.** Ein Klick auf **Lichttest** zeigt zuerst drei Sekunden lang Ausgang 1 in Rot und Ausgang 2 in Blau. Anschließend leuchtet die Oberkante rot, rechts grün, unten blau und links gelb. Die erste LED bleibt weiß markiert. Ein weißer Punkt wandert in Datenrichtung. Der Test begrenzt die Softwarehelligkeit auf 35 %. Bei Helligkeit 0 bleibt der betreffende Ausgang dunkel.
4. **Live starten.** Prüfe zuerst die Farbzuordnung. Nach dem Stoppen übernimmt WLED die Ausgabe wieder, sobald sein Echtzeit-Timeout abgelaufen ist.

## Wo beginnt die erste LED?

Betrachte den Monitor von deinem Sitzplatz aus. Richte dich nach den Pfeilen auf dem Streifen vom Dateneingang zum Ende.

~~~text
           oben
     1 +----------+ 2
 links |          | rechts
     4 +----------+ 3
           unten
~~~

Gib die LED-Zahlen immer in der Reihenfolge **oben rechts unten links** ein. Beispielwerte für drei mögliche Montagen sind in der Tabelle aufgeführt.

| Montage | Zahlen | Ecke | Richtung | Versatz |
|---|---|---|---|---|
| Oben links beginnend nach rechts | 40 22 40 22 | 1 | im Uhrzeigersinn | 0 |
| Unten mittig beginnend nach links | 40 22 40 22 | 3 | im Uhrzeigersinn | 20 |
| Unten links beginnend nach oben, Unterkante frei | 40 22 0 22 | 4 | im Uhrzeigersinn | 0 |

Jede Eck-LED nur einmal zählen. Der Versatz ist die Zahl der LED-Positionen, die von der gewählten Ecke aus in Laufrichtung bis zum tatsächlichen Anfang übersprungen werden. Beim Beispiel mit 40 LEDs unten überspringst du von rechts unten aus die ersten 20.

## Bild und Geschwindigkeit

| Einstellung | Startwert | Wirkung |
|---|---:|---|
| Zielrate | 60 Hz | 10 bis 120 Durchläufe pro Sekunde. Bei Rucklern zunächst 30 oder 45 probieren. |
| Randtiefe | 7 % | Für jede Kante der Anteil des Bildes, der senkrecht zur Kante abgetastet wird. Bei Filmen zuerst die Balkenerkennung aktivieren. |
| Glättung | 20 % | Bei 0 % reagiert das Licht unmittelbar. |
| Schwarzschwelle | 5 | Sind alle RGB-Kanäle höchstens so hell, wird die Zone schwarz. |
| Helligkeit | 65 % | Für jeden Monitor getrennt. WLED kann die Ausgabe zusätzlich begrenzen. |

Bei einer Zielrate von 60 Hz beginnt ungefähr alle 16,7 ms ein Durchlauf. **Profil anpassen → Leistung testen** misst fünf Sekunden lang die lokale Verarbeitung mit echten Bildschirmen ohne Netzwerk. Die Zeit umfasst das Abfragen und Auswerten neuer Bilder. Wartezeit bis zur nächsten Abtastung, Netzwerk, WLED und LEDs kommen für die gesamte Verzögerung hinzu. Bei statischem Bild kann ein Monitor nur ein neues Bild liefern. Seine letzte Farbe bleibt erhalten.

Wenn dein Controller per Ethernet verbunden ist, kannst du seine LAN-IP direkt verwenden. Bei Aussetzern die Zielrate verringern. WLED empfängt UDP ohne Empfangsbestätigung. Bei vertauschten Monitoren die Zuordnung ändern. Bei falschen Grundfarben im Test die Farbreihenfolge in WLED prüfen. Geschützte Videoinhalte können schwarz bleiben, HDR-Farben können abweichen. Nach dem Umstecken die Bildschirmzuordnung prüfen.

## Windows

Die mitgelieferte EXE ist für Windows 10/11 x64 mit Direct3D 11 vorgesehen. Das Fenster nutzt die Microsoft Edge WebView2 Runtime. Es lädt die Oberfläche direkt aus der EXE und startet keinen HTTP-Server. WebView2 kann eigene temporäre Profildaten im lokalen App-Datenordner anlegen. Die EXE benötigt keine Rust-Installation und ist nicht digital signiert. Für einen eigenen Build mit einer aktuellen stabilen Rust-Version, MSVC und Windows SDK im Projektordner `cargo build --release --locked` ausführen. Die Datei entsteht in `target/release/randlicht.exe`.

## macOS ab 13

Die Universal-App für Apple Silicon und Intel aus den Releases herunterladen und **Randlicht-macOS-Universal.zip** entpacken. Die App in den Programme-Ordner ziehen, öffnen und für die Liveübertragung Bildschirmaufnahme sowie Zugriff aufs lokale Netzwerk erlauben. Die App ist ad hoc signiert und nicht von Apple notarisiert. macOS kann beim ersten Öffnen eine Bestätigung verlangen. Die App speichert die Einstellungen unter `~/Library/Application Support/Randlicht/Randlicht.json`.

Der Workflow führt die Tests aus, baut beide Architekturen und prüft Signatur und Start der Kommandozeile. Die Aufnahme mit echten Monitoren und WLED muss auf einem Mac separat getestet werden.

Für den eigenen Build werden eine aktuelle stabile [Rust-Installation](https://rustup.rs/) und die Xcode Command Line Tools mit einem macOS-SDK ab Version 13 benötigt. Fehlende Apple-Werkzeuge lassen sich mit `xcode-select --install` anfordern.

Öffne im entpackten Projektordner ein Terminal und starte das Skript mit folgendem Befehl.

~~~sh
sh Mac-Start.command
~~~

Das Skript baut für die lokale Architektur und legt `Randlicht` im Projektordner ab. Danach genügt `./Randlicht`. Für die erste Aufnahme unter *Systemeinstellungen → Datenschutz & Sicherheit* die Bildschirmaufnahme für das angezeigte Programm bzw. Terminal erlauben. Falls erforderlich das Terminal ganz beenden und neu öffnen. Der Lichttest braucht keine Bildschirmaufnahme.

## Startoptionen

Die grafische Oberfläche wird ohne Startoptionen geöffnet. Für das Konsolenmenü gibt es `--console`. Für zwei Rechner die Monitorzuordnung jeweils lokal prüfen. Nur einen Sender gleichzeitig starten.

| Option | Funktion |
|---|---|
| `--autostart` | Im Hintergrund mit dem letzten Profil live starten |
| `--enable-autostart` | Automatischen Start für dieses Benutzerkonto einrichten |
| `--disable-autostart` | Automatischen Start deaktivieren |
| `--list` | Bildschirme anzeigen |
| `--setup` | Einstellungen abfragen und speichern |
| `--test` | Zehn Sekunden Lichttest, ohne Bildschirmaufnahme |
| `--run` | Sofort live starten |
| `--bench` | Lokaler Test ohne Netzwerk, auch ohne Konfiguration |
| `--config DATEI` | Nach einer Option angeben, um eine eigene Konfigurationsdatei zu wählen |

In PowerShell kannst du die Ausgabe über `Start-Process -FilePath .\Randlicht.exe -ArgumentList --run -NoNewWindow -Wait` direkt starten. Zum Beenden im Terminal Strg+C drücken.

## Technik und Datenschutz

Rust übernimmt Konfiguration, Zuordnung, Filterung, Taktung und UDP-Ausgabe. Unter Windows verarbeitet ein Direct3D-Compute-Shader die Bildränder direkt auf der GPU. Unter macOS liefert eine kleine Objective-C-Anbindung an ScreenCaptureKit verkleinerte Bilder an Rust. Pro LED werden 64 Abtastpunkte gemittelt. Die Software speichert keine Screenshots. Zum Controller gehen die RGB-Farben und DDP-Steuerdaten. Über die lokale WLED-Statusschnittstelle fragt die App außerdem den Schaltzustand ab und setzt ihn für die Standby-Funktion. Ein Paket enthält bis zu 480 LEDs. Bei mehreren Paketen setzt erst das letzte das Push-Flag. Die beiden Ausgänge bilden einen zusammenhängenden LED-Adressraum.

Mit `cargo test --locked` lassen sich die Tests für Konfiguration, Anordnung, Filter, BGRA-Abtastung, Balkenerkennung, Energieereignisse und DDP ausführen. Die Tests schalten keine LEDs ein.

Weitere Informationen bieten die [WLED-Dokumentation zu mehreren Ausgängen](https://kno.wled.ge/features/multi-strip/), die [DDP-Schnittstelle](https://kno.wled.ge/interfaces/ddp/), [Microsofts Desktop Duplication API](https://learn.microsoft.com/en-us/windows/win32/direct3ddxgi/desktop-dup-api) und [Apples ScreenCaptureKit](https://developer.apple.com/documentation/screencapturekit/capturing-screen-content-in-macos).

## Eine neue Version veröffentlichen

Bei jedem Push auf `main` baut und testet [GitHub Actions](https://github.com/s1nful2k25/randlicht/actions/workflows/build.yml) Windows x64, macOS Universal und Android TV. Für ein Release die Paketversion in `Cargo.toml` erhöhen, mit `cargo check` die `Cargo.lock` aktualisieren und beide Dateien zusammen mit den Änderungen pushen. Nach erfolgreichen Builds erzeugt der Workflow den Tag `v<Version>` und veröffentlicht alle drei Downloads samt Anleitung, Lizenzhinweisen und SHA-256-Prüfsummen.

Gleiche Versionen behalten ihre Downloads. Versionen wie `0.5.0-beta.1` werden als Vorabversion veröffentlicht. Manuell gestartete Builds erzeugen nur Actions-Artefakte. Ein bestehender Entwurf oder ein abweichender Tag muss vor einem neuen Versuch geprüft werden.
