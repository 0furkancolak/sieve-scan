<div align="center">

<img src="assets/logo/logo.svg" width="112" alt="">

<h1>Sieve Scan</h1>

Findet vergessene Passwörter und Schlüssel in Ihrem Code, in den Dateien vor dem nächsten Commit und im gesamten Git-Verlauf.

[Website (Englisch)](https://sieve-scan.nafru.com/en/) | [Download](https://github.com/0furkancolak/sieve-scan/releases/latest) | [Sponsern](https://github.com/sponsors/nafrucom)

[English](README.md) | [Türkçe](README.tr.md) | Deutsch

[![Version](https://img.shields.io/github/v/release/0furkancolak/sieve-scan)](https://github.com/0furkancolak/sieve-scan/releases/latest)
[![CI](https://github.com/0furkancolak/sieve-scan/actions/workflows/ci.yml/badge.svg)](https://github.com/0furkancolak/sieve-scan/actions/workflows/ci.yml)
[![Lizenz](https://img.shields.io/badge/Lizenz-Apache--2.0-blue)](LICENSE)

</div>

![Sieve Scan listet drei Funde mit maskierten Werten und erklärt dann, was nach dem Verlust eines GitHub-Tokens zu tun ist](docs/ekran.png)

## Warum

Für einen schnellen Test schreiben Sie einen API-Schlüssel in den Code und vergessen ihn. Wird das Repository öffentlich oder gibt jemand ein Backup weiter, geht der Schlüssel mit. Die Zeile zu löschen genügt nicht, denn Git bewahrt die alte Fassung auf.

Sieve Scan fängt ein Geheimnis vor dem Commit ab und findet auch die, die schon im Verlauf stehen. Jeder gemeldete Wert wird maskiert und nichts wird irgendwohin gesendet. So wird der Scan nicht selbst zum nächsten Leck.

## Funktionen

- **Gibt einen Wert nie vollständig aus.** Ein Fund sieht aus wie `ghp_****`. Werte unter 20 Byte werden ganz verborgen.
- **Sucht dort, wo Sie es brauchen.** In einem Verzeichnis, einer einzelnen Datei, der Standardeingabe, den vorgemerkten Dateien, den neuen Zeilen eines Branches oder im ganzen Verlauf samt Commit-Nachrichten.
- **Kennt 87 Arten von Geheimnissen.** Schlüssel von Cloud-, Zahlungs-, Paket- und Nachrichtendiensten, private Schlüssel, Passwörter in URLs, zugewiesene Werte und zufälligen Text. Das Schlüsselformat Ihres Unternehmens können Sie ergänzen.
- **Nennt den nächsten Schritt.** `sieve-scan explain` beschreibt, was eine Regel findet und was nach einem Leck zu tun ist.
- **Eignet sich für ältere Projekte.** Eine Baseline akzeptiert die heutigen Funde mit Begründung und Ablaufdatum, sodass nur neue Funde die Prüfung scheitern lassen.
- **Macht Ausnahmen sichtbar.** Ein Kommentar nimmt eine Zeile aus, `.sieve-scan-allow` gilt für Pfade und Regeln.
- **Berichtet für Menschen und für die CI.** Text, JSON, SARIF, HTML und GitHub-Anmerkungen. Mit `--fail-on high` führen nur schwere Funde zu Exit-Code 1.

## Installation

**macOS und Linux** mit [Homebrew](https://brew.sh):

```sh
brew install 0furkancolak/tap/sieve-scan
```

**Windows** mit [Scoop](https://scoop.sh):

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install sieve-scan
```

**Installationsprogramme und Archive** finden Sie auf [der Seite der neuesten Version](https://github.com/0furkancolak/sieve-scan/releases/latest):

| System | Datei |
| --- | --- |
| Windows (x86_64) | `-setup.exe`, installiert nur für Ihr Benutzerkonto und trägt das Programm in `PATH` ein, oder `.zip` |
| Debian und Ubuntu (x86_64) | `.deb` |
| Andere Linux-Systeme (x86_64, glibc 2.35 oder neuer) | `.tar.gz` |
| macOS (Apple Silicon und Intel) | `.zip` |

Das Mac-Paket ist signiert und von Apple beglaubigt. Die Windows-Dateien sind nicht signiert, deshalb warnt Windows, wenn Sie eine von Hand heruntergeladene Datei öffnen. Ob ein Download unbeschädigt ist, können Sie mit der Datei `SHA256SUMS` auf derselben Seite prüfen. Die Git-Optionen brauchen `git`.

**Aus dem Quellcode** mit Rust 1.89 oder neuer:

```sh
git clone https://github.com/0furkancolak/sieve-scan
cd sieve-scan
cargo install --locked --path .
```

## Schnellstart

```sh
sieve-scan                             # das aktuelle Verzeichnis prüfen
sieve-scan --staged                    # prüfen, was in den nächsten Commit kommt
sieve-scan --diff origin/main          # die neuen Zeilen Ihres Branches prüfen
sieve-scan --history                   # jeden Commit aller Branches und Tags prüfen
sieve-scan explain github-token        # was die Regel findet und was nach einem Leck zu tun ist
```

Der Exit-Code ist 0 ohne Fund, 1 bei Funden und 2, wenn etwas nicht geprüft werden konnte.

Um jeden Commit zu prüfen, legen Sie `.git/hooks/pre-commit` mit diesem Inhalt an und machen die Datei mit `chmod +x .git/hooks/pre-commit` ausführbar:

```sh
#!/bin/sh
exec sieve-scan --staged
```

Hat ein Projekt bereits Funde, akzeptieren Sie diese einmal und lassen danach nur noch neue melden:

```sh
sieve-scan --write-baseline .sieve-scan-baseline
sieve-scan --baseline .sieve-scan-baseline
```

## Grenzen

- **Nicht jedes Geheimnis wird gefunden.** Die Regeln suchen nach Mustern. Sie können einen Wert übersehen oder harmlosen Text melden. Über mehrere Zeilen verteilte Werte werden nicht zusammengesetzt.
- **Ein Schlüssel im Verlauf gilt als bekannt geworden.** Widerrufen Sie ihn beim jeweiligen Dienst, auch wenn die Datei längst gelöscht ist. Sieve Scan prüft nicht, ob ein Schlüssel noch funktioniert.
- **Die Baseline schützt kurze Passwörter nicht vollständig.** Sie enthält statt des Wertes einen Argon2id-Fingerabdruck mit Salt. Wer die Datei besitzt, kann verbreitete Passwörter trotzdem durchprobieren. Für zufällig erzeugte Schlüssel besteht diese Gefahr nicht.
- Die Formate der Dienste stammen aus Dokumentationen, bekannten Beispielen und den Regeln von Gitleaks. Ausprobiert wurden sie mit erfundenen Werten, nicht mit echten Schlüsseln.
- In einem flachen Klon, wie er in der CI üblich ist, fehlen alte Commits. `--history` warnt davor, und `--diff` funktioniert dort unter Umständen nicht.
- Dateien über 5 MiB werden mit einer Warnung übersprungen. Mit `--max-size` ändern Sie diese Grenze. Archive werden nur mit `--archives` geöffnet.
- **Unter Windows hat es noch niemand von Hand benutzt.** Die Tests laufen dort auf einem Rechner von GitHub mit Windows Server 2022. Der Intel-Teil des Mac-Pakets lief mit Rosetta, nicht auf einem echten Intel-Mac.

Was die einzelnen Regelarten auslassen, steht in der [vollständigen Liste](docs/usage.md#limits).

## Dokumentation

- [Referenz auf Englisch](docs/usage.md): alle Befehle und Optionen, Schweregrade, die Baseline-Datei, die Ausnahmeliste, eigene Regeln, alle eingebauten Regeln und sämtliche Grenzen. Eine deutsche Fassung gibt es nicht.
- [Änderungen](CHANGELOG.md) (Englisch)
- [Sicherheit](SECURITY.md) (Englisch)

## Mitmachen

Fehler und Ideen können Sie als [Issue](https://github.com/0furkancolak/sieve-scan/issues) melden. Bevor Sie eine Änderung einreichen, sollten `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` und `cargo test --locked` fehlerfrei durchlaufen. Sicherheitslücken gehören nicht in ein öffentliches Issue. Wie Sie sie vertraulich melden, steht in [SECURITY.md](SECURITY.md).

## Unterstützen

Sieve Scan ist kostenlos. Wenn Ihnen das Programm hilft, können Sie die Arbeit über [GitHub Sponsors](https://github.com/sponsors/nafrucom) unterstützen. Alle Funktionen bleiben in jedem Fall kostenlos.

## Lizenz

[Apache-2.0](LICENSE). Die Muster einiger Dienstregeln stammen in angepasster Form aus [Gitleaks](https://github.com/gitleaks/gitleaks) (MIT). Die Lizenzen der enthaltenen Bibliotheken stehen in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).

Entwickelt von [Nafru](https://nafru.com). Für alles andere gibt es die [Kontaktseite](https://nafru.com/de/kontakt).
