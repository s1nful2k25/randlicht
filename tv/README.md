# Randlicht TV · Experimental

Android TV 8+ on ARM, with USB host support. The German TV interface uses native Android views. Rust samples 64 points per LED directly in YUY2 and sends DDP over UDP 4048. Only RGB values and packet headers leave the device. No frame recording, audio capture or screen capture. The illustration is static.

## Einrichtung

1. Schließe die MS2130 (USB-ID 345f:2130) über einen mit Strom versorgten USB-Hub an den Streamer an. Zum Testen eignet sich ein eigenes, frei aufnehmbares HDMI-Video. Geschützte Inhalte können schwarz bleiben. Randlicht verarbeitet nur das Signal der Capture-Card.
2. Installiere [Randlicht-TV.apk](https://github.com/s1nful2k25/randlicht/releases/latest/download/Randlicht-TV.apk) auf dem Streamer. Öffne Randlicht TV und gib die lokale IPv4-Adresse von WLED ein. Stoppe andere DDP-Sender für denselben Controller.
3. Stelle die LED-Zahlen aus Sicht des Zuschauers ein. Links und rechts ändern den Wert. Halten beschleunigt die Eingabe. Trage für freie Seiten 0 ein. Alle Ausgänge von WLED bilden eine fortlaufende Kette ab LED 0. Prüfe Richtung und Startpunkt mit **LED-Anordnung testen**. Der Test läuft sieben Sekunden ohne USB.
4. Wähle **Live starten** und erlaube Kamera- und USB-Zugriff. Prüfe die gemessenen FPS und wechsle mit Home zur Wiedergabe. Die App fordert genau 640 × 480 YUY2 bei 30 FPS an. Nach vier Sekunden ohne erfolgreiche Ausgabe meldet sie einen Fehler. Die FPS zählen vollständige Bilder mit erfolgreichem Netzwerkversand. Sie bestätigen weder wechselnde Bildinhalte noch den Empfang durch WLED.
5. Die Einstellungen bleiben lokal gespeichert. Stoppe und starte die Ausgabe, um Änderungen anzuwenden. Nach USB-Trennung oder Neustart des Streamers erneut starten. Beim Stoppen endet der DDP-Versand. WLED kehrt nach dem Echtzeit-Timeout zu seinem vorherigen Zustand zurück.

USB-Zugriff, Dauerbetrieb im Hintergrund und parallele 4K-Wiedergabe müssen auf dem jeweiligen Streamer geprüft werden. Der PC-Test der Karte allein bestätigt diese Funktionen nicht.

## Build

On Ubuntu x86-64 use JDK 17, Python 3.11+, Rust with aarch64-linux-android and armv7-linux-androideabi, Android SDK 35, build tools 35.0.0 and NDK 27.3.13750724. Set ANDROID_HOME and run `bash tv/build.sh` from the repository root. Sign tv/out/unsigned.apk with apksigner and your own key for development. Manual Actions runs use disposable keys. Main pushes use repository signing secrets. Android version codes use major × 1,000,000 + minor × 1,000 + patch.

The build links [libusb](https://github.com/libusb/libusb/tree/a61afe5f75d969c4561a1d0ad753aa23cee6329a) dynamically under LGPL 2.1 or later. Each release includes its source. To replace it, build a compatible libusb.so for each ABI, replace the libraries before packaging and sign your build. The UVC adapter uses [libuvc](https://github.com/libuvc/libuvc/tree/e0ecfb897c030c797ddf191b97854f31da4202db). See APK assets for notices.
