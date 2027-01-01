# Randlicht TV · Experimental

Android TV 8+ on ARM, with USB host support. The German TV interface uses native Android views. Rust samples 64 points per LED directly in YUY2 and sends DDP over UDP 4048. Only LED data and local WLED power commands are sent. No frame recording, audio capture or screen capture. The illustration is static.

## Einrichtung

1. Schließe die MS2130 (USB-ID 345f:2130) über einen mit Strom versorgten USB-Hub an den Streamer an. Zum Testen eignet sich ein eigenes, frei aufnehmbares HDMI-Video. Geschützte Inhalte können schwarz bleiben. Randlicht verarbeitet nur das Signal der Capture-Card.
2. Installiere [Randlicht-TV.apk](https://github.com/s1nful2k25/randlicht/releases/latest/download/Randlicht-TV.apk) auf dem Streamer. Öffne Randlicht TV und gib die lokale IPv4-Adresse von WLED ein. Stoppe andere DDP-Sender für denselben Controller.
3. Stelle die LED-Zahlen aus Sicht des Zuschauers ein. Links und rechts ändern den Wert. Halten beschleunigt die Eingabe. Trage für freie Seiten 0 ein. Alle Ausgänge von WLED bilden eine fortlaufende Kette ab LED 0. Prüfe Richtung und Startpunkt mit **LED-Anordnung testen**. Der Test läuft sieben Sekunden ohne USB.
4. Wähle **Live starten** und erlaube Kamera- und USB-Zugriff. Prüfe die gemessenen FPS und wechsle mit Home zur Wiedergabe. Die App fordert 640 × 480 YUY2 an. Nach vier Sekunden ohne erfolgreiche Ausgabe meldet sie einen Fehler. Die FPS zählen vollständige Bilder mit erfolgreichem Netzwerkversand. Sie bestätigen weder wechselnde Bildinhalte noch den Empfang durch WLED.
5. Die Einstellungen bleiben lokal gespeichert. Stoppe und starte die Ausgabe, um Änderungen anzuwenden. Beim manuellen Stoppen endet der DDP-Versand und Randlicht merkt sich den Stopp bis zum nächsten Live-Start. WLED kehrt nach dem Echtzeit-Timeout zu seinem vorherigen Zustand zurück.

## Wiedergabemodus ab 0.6.1

Unter **Stoppen** bzw. **Live starten** wechselt OK den Modus. Die Wahl wird sofort übernommen und lokal gespeichert.

- **Adaptiv** ist voreingestellt. Ohne Medienwiedergabe fordert Randlicht 10 FPS an. Wenn die Karte diesen Modus nicht anbietet, verarbeitet die App jedes dritte Bild des 30-FPS-Streams. Bei Wiedergabe wechselt sie auf 30 FPS.
- **Kino** schließt im Leerlauf die USB-Aufnahme und schaltet den gesamten WLED-Controller aus. Bei Wiedergabe aktiviert die App WLED und die Aufnahme wieder. Für diese Funktion muss WLED im lokalen Netzwerk per HTTP erreichbar sein.
- **Dauerbetrieb** verwendet immer 30 FPS, auch in Menüs oder bei Inhalten ohne Ton.

Android meldet über AudioManager.isMusicActive, ob Medienton aktiv ist. Randlicht liest keine Audiodaten. Ein Filter wartet vor dem Start mindestens 1,5 Sekunden auf durchgehenden Medienton. Auch Musik und Videos in Vorschauen können die Aufnahme aktivieren. Kurze Pausen bis etwa 3,5 Sekunden werden überbrückt. Beim Wechsel der USB-Bildrate kann das Licht kurz stehen bleiben.

USB-Arbeit läuft mit Hintergrundpriorität. Die App prüft die erfolgreiche Bildausgabe sekündlich. Bleibt die Rate sechs Messintervalle unter der Hälfte des Sollwerts, öffnet sie die Karte erneut. Dieser Eingriff erfolgt höchstens einmal pro Minute. Bei vier Sekunden ohne erfolgreiche Ausgabe greift weiterhin die Ausfallerkennung.

## Start und Standby ab 0.6.0

Starte nach der ersten Installation oder dem Wechsel von 0.5.0 einmal die Live-Ausgabe. Unter **04 · Start und Standby** sind Autostart, WLED im Standby ausschalten, nach Standby fortsetzen und USB erneut verbinden standardmäßig aktiv. Mit OK lässt sich die Verzögerung in Fünf-Sekunden-Schritten von 0 bis 30 Sekunden einstellen.

- Beim Systemstart und nach Updates kann Randlicht die zuletzt gestartete Ausgabe wieder aufnehmen. Android kann nach einem Neustart oder erneutem Anstecken die USB-Freigabe verlangen. Auf dem getesteten Google TV Streamer mit Android 14 war nach einem Neustart eine Bestätigung erforderlich. Danach lief die Ausgabe ohne Öffnen der App wieder mit 30 FPS.
- Der Standby des Streamers pausiert die USB-Aufnahme. Nach standardmäßig fünf Sekunden schaltet Randlicht den gesamten WLED-Controller per HTTP über /json/state aus. Beim Aufwachen schaltet es ihn wieder ein. Dazu muss die lokale WLED-API erreichbar sein. Bei einem Stromausfall oder wenn nur der Fernseher ausgeht, erhält der Streamer eventuell kein Standby-Signal.
- Bei fehlendem Netzwerk wartet die App auf die Verbindung. Bei USB-Trennung sucht sie erneut nach der MS2130. Ein manueller Stopp bleibt über Standby und Neustart erhalten. Zum Fortsetzen **Live starten** wählen. Nach verweigerter USB-Freigabe stoppen und erneut starten.
- Im Praxistest bestätigte WLED 0.14.4 den Wechsel von DDP zu Aus und zurück. Die Freigaben können je nach Gerät und Android-Version abweichen.

## Build

On Ubuntu x86-64 use JDK 17, Python 3.11+, Rust with aarch64-linux-android and armv7-linux-androideabi, Android SDK 35, build tools 35.0.0 and NDK 27.3.13750724. Set ANDROID_HOME and run `bash tv/build.sh` from the repository root. Sign tv/out/unsigned.apk with apksigner and your own key for development. Manual Actions runs use disposable keys. Main pushes use repository signing secrets. Android version codes use major × 1,000,000 + minor × 1,000 + patch.

The build links [libusb](https://github.com/libusb/libusb/tree/a61afe5f75d969c4561a1d0ad753aa23cee6329a) dynamically under LGPL 2.1 or later. Each release includes its source. To replace it, build a compatible libusb.so for each ABI, replace the libraries before packaging and sign your build. The UVC adapter uses [libuvc](https://github.com/libuvc/libuvc/tree/e0ecfb897c030c797ddf191b97854f31da4202db). See APK assets for notices.
