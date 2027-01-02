# Änderungen

[English version](CHANGELOG.md) · [Handbuch](docs/manual/de.md)

Hier stehen alle wichtigen Änderungen an freemapper-print, die neueste zuerst. Das Format folgt
[Keep a Changelog](https://keepachangelog.com/de/1.1.0/).

## [Unveröffentlicht]

### Geändert

- Die READMEs verlinken die freemapper-Konten auf Instagram und Facebook.
- Die README hat einen Badge, um das Projekt über GitHub Sponsors oder Ko-fi zu unterstützen.
- Englisch steht vorn: `README.md`, `CHANGELOG.md` und die übrigen Dokumente sind englisch, Deutsch steht in `X.de.md`.
- freemapper-core v0.59.0 (vorher: v0.56.0). OCAD-Karten in NZTM2000 (EPSG:2193, das Gitter Neuseelands) sowie in UTM 35N und 36N werden mit ihrem Koordinatensystem gelesen.

### Behoben

- Die Seite des Editors begrenzt die Zahl offener Verbindungen und die Zeit, in der eine Anfrage ihre Kopfzeilen schicken muss.
- Unter Windows versuchen `update` und `update --rollback` es erneut, wenn ein anderes Programm, etwa ein Virenscanner, die Datei noch festhält.

## [0.23.0] - 2026-12-28

### Geändert

- Bestehende Projekte ändern sich: Eine Bahn aus Purple Pen mit Kartenwechseln oder Kartenwenden wird jetzt in Teilen gedruckt, eine Seite je Teil. Bisher stand die ganze Bahn auf einem Blatt; mit `split = false` in der Zeile `[[assignments]]` der Bahn bleibt es dabei. Bei einem Kartenwechsel oder mehr als einer Kartenwende entstehen statt `X.pdf` mehrere Dateien, etwa `X-1.pdf` und `X-2.pdf`. Eine `X.pdf` aus einem früheren Export bleibt dann im Ordner und zeigt weiter die ganze Bahn; löschen Sie sie. Eine Bahn mit einer einzigen Kartenwende behält `X.pdf`, jetzt mit Vorder- und Rückseite, und ein neuer Export ersetzt die alte Datei (#35, ADR 0099).
- `export --variant` und `variants` in `export_project` brauchen die Bahn mit Gabelungen oder Schleifen selbst. Steht in `--course` oder `courses` eine Variante oder ein Teil, ist das ein Fehler, in der Befehlszeile mit Exit-Code 2. Bisher druckte `--course "Gabel A" --variant B` die Variante A und überging das B (#35, ADR 0099).
- `$(CoursePart)` in Texten aus Purple Pen druckt die Nummer des Teils. Auf einem Blatt mit der ganzen Bahn bleibt es leer (#35, ADR 0099).
- Der Editor verschiebt kein Element und keine Nummer und legt keine Maske an, wenn sich die Karte, die Bahndatei oder eine andere Datei des Projekts geändert hat, seit das Blatt gezeichnet wurde. Er zeichnet das Blatt neu, und Sie wiederholen die Änderung (#35, ADR 0099).
- Bahnblätter mit eigenem Seitenmaß (`page_mm`) können einen anderen Kartenausschnitt bekommen. Ob ein Sonderobjekt aus Purple Pen, etwa eine Getränkestelle, mit auf das Blatt passt, prüft das Programm jetzt an der wirklichen Seite. Bisher nahm es das Papierformat, ohne Angabe A4. `centre_map_mm` legt die Mitte der Karte fest (ADR 0099).
- freemapper-core steigt auf v0.56.0.
- CI teilt die Mutationstests eines Pull Requests auf bis zu 16 parallele Jobs auf, einen je angefangene 50 Mutanten (Ergänzung zu ADR 0072).

### Hinzugefügt

- Jeder Teil einer Bahn hat seinen eigenen Kartenausschnitt, seine Posten, Postennummern und Postenbeschreibung. Zwei Teile, die eine Kartenwende verbindet, sind Vorder- und Rückseite eines PDFs mit zwei Seiten in gleicher Ausrichtung (#35, ADR 0099).
- `part = n` in `[[assignments]]`, `[[numbers]]` und `[[description_placements]]` gibt einem Teil ein eigenes Layout, eine eigene Abdeckung, Nummernkorrektur oder Platzierung der Beschreibung. `no_mask = true` druckt einen Teil ohne die Abdeckung seiner Bahn (#35, ADR 0099).
- Befehle und MCP-Werkzeuge nehmen einen Teil beim Namen, etwa `export --course "X-2"` oder `--course "Gabel A-2"` für einen Teil einer Variante. Der Editor führt die Teile auf und bearbeitet ihre Zeilen (#35, ADR 0099).
- `check` und `export` nennen die Teile und Dateien einer Bahn (`course_parts`). `check` warnt bei Vorder- und Rückseite in verschiedener Größe, einer zweiten Kartenwende nacheinander, zu vielen Teilen, einer Abdeckung, die Posten anderer Teile zeigt, einer belegten Rückseite und Zeilen für Teile, die es nicht gibt (#35, ADR 0099).
- `check --json`, `export --json` und die MCP-Werkzeuge haben für einen Teil die Felder `base_course` und `part`. In `export --json` und `export_project` haben Vorder- und Rückseite dazu `page` (#35, ADR 0099).

### Behoben

- Hat neben `Gabel` auch eine Bahn `Gabel A` Gabelungen, erscheinen ihre Sonderobjekte nicht mehr auf der Variante A von `Gabel`. Das gilt auch, wenn das Programm die Gabelungen von `Gabel A` nicht lesen kann (ADR 0099).
- Eine präparierte Bahndatei mit sehr vielen Sonderobjekten und Varianten konnte mehrere Gigabyte Arbeitsspeicher belegen. Das Programm lehnt sie jetzt mit einer Meldung ab (ADR 0099).
- Editor: Ein Korridor, auf dem Blatt einer Bahn gezeichnet und einer anderen zugewiesen, lag an der falschen Stelle (#35, ADR 0099).
- Editor: Ein Formular, das offen blieb, während Sie ein anderes Blatt wählten, schrieb auf das vorige Blatt (#35, ADR 0099).
- Haben zwei Bahnen denselben Namen, meldet `check` eine Zeile `[[numbers]]` für einen Posten, den nur die zweite Bahn anläuft, nicht mehr als wirkungslos (#35).
- Haben mehrere Bahnen denselben Namen, sagt der Hinweis zu einer Postennummer, dass eine Korrektur für das Blatt bei allen gilt. Das sagen auch der Editor und die Fehlermeldung von `numbers accept --layout-wide` (#35).

## [0.22.1] - 2026-12-26

### Behoben

- Sprintkarten in 1:1000, die freemapper als OCAD-Datei geschrieben hat, druckt das Programm mit Symbolen in Normgröße. Bisher waren sie nur ein Viertel so groß (core ADR 0051).
- Sprintkarten, die freemapper als OCAD-Datei geschrieben hat, drucken dieselben Flächen und Linien wie die `.omap`. Bisher fehlten die beige Grundfläche und je nach Karte Wasserflächen, Uferlinien und befestigte Flächen. Das gilt auch für früher geschriebene Dateien. Flächen, die über den Zeichenbereich von OCAD hinausreichen, schreibt freemapper nicht in die Datei; sie fehlen weiterhin. OCAD-Dateien aus anderen Programmen werden wie bisher gelesen (#46, core ADR 0051).
- freemapper-core wechselt auf v0.55.2.

## [0.22.0] - 2026-12-24

### Hinzugefügt

- Die Postenbeschreibung druckt die Textzeilen, die in Purple Pen über und unter einem Posten stehen, und eine Legende für Symbole mit eigenem Text (#33, ADR 0097).
- Die Postenbeschreibung kann Texte zeigen, statt der Symbole oder in einer Spalte daneben, auf Deutsch oder Englisch. Es gilt, was in Purple Pen für die Bahn eingestellt ist; der Schlüssel `content` am Element legt es für ein Layout fest (#33, ADR 0097).
- `columns` verteilt die Postenbeschreibung auf bis zu vier Spalten, am Element des Layouts oder für eine Bahn mit `descriptions set --columns` (#33, ADR 0097).
- `check` meldet, wenn die Texte der Postenbeschreibungen nicht lesbar sind (`description_texts_unread`) oder eigene Symboltexte nur in einer anderen Sprache vorliegen (`description_text_language`).
- Platzhalter in Texten aus Purple Pen wie `$(CourseName)` oder `$(PrintScale)` füllt das Programm für jedes Bahnblatt aus. Bisher standen sie wörtlich auf der Karte. `$(RelayTeam)` und `$(RelayLeg)` werden zu Strichen. `check` nennt unbekannte Platzhalter und fehlende Werte (#44, ADR 0098).

### Geändert

- Bahnblätter übernehmen die Darstellungseinstellungen aus Purple Pen: Größe der Postenkreise, Linienbreite, Höhe, Fettdruck und Umrandung der Postennummern, Mittelpunkt und Violett. Blätter, deren Bahndatei hier von der Norm abweicht, sehen deshalb anders aus als bisher; `check` nennt die Abweichungen als Information. `course_appearance = "standard"` unter `[sources]` stellt auf die Normmaße zurück. Werte außerhalb der Grenzen gelten nicht, und `check` warnt (#32, ADR 0096).
- freemapper-core wechselt auf v0.53.0 (core ADR 0064, 0065).

### Behoben

- Eine Strecke, die nur am Anfang abgeflaggt ist, hat in der Postenbeschreibung das Symbol 13.1 wie in Purple Pen. Vorher stand dort 13.2, das Symbol für eine ganz abgeflaggte Strecke.

## [0.21.0] - 2026-12-23

### Hinzugefügt

- Eine Kartenausgabe aus Purple Pen druckt als Querstrich über der Pflichtstrecke zum Start, auch in der Mitte dieser Strecke. Die Postenbeschreibung nennt sie in einer eigenen Zeile mit der Länge bis zum Start. Vorher erschien sie als zweiter Start. Der Hinweis, die Kartenausgabe diene als Start, entfällt (#30, ADR 0093).
- Die Postenbeschreibung hat eine Zeile für eine Strecke, die nur am Anfang abgeflaggt ist, mit der Länge dieses Teils. Ist die letzte Strecke nur am Ende abgeflaggt, steht beim Ziel das Symbol 14.2. `check` meldet auch abgeflaggte Teile einer Strecke, die unter einer Abdeckung liegen (#29, ADR 0093).
- Alle Sonderobjekte aus Purple Pen werden gedruckt: neu sind Passermarke, optionale Querungsstelle, temporäres Bauwerk, Bild (PNG und JPEG), Rechteck und Ellipse. `check` nennt nur noch Bilder, die das Programm nicht lesen kann (#31, ADR 0094).
- Linien und Texte aus Purple Pen haben die Farbe, Breite, Linienart und den Schriftschnitt der Bahndatei. Vorher waren sie immer einfach violett. `check` nennt Schriften, die Arimo ersetzt (#31, ADR 0094).

### Geändert

- freemapper-core wechselt auf v0.51.0 (core ADR 0059, 0062, 0063).

### Behoben

- Texte aus Purple Pen haben ihre richtige Größe. Vorher waren sie etwa 28 % zu klein, weil das Programm die Ziffernhöhe als Schriftgröße nahm.
- `scripts/e2e.sh` endet auch dann von selbst, wenn ein Namensfilter alle Tests einer Datei auslässt. Vorher blieb ein Chrome offen, und das Skript hing.

## [0.20.1] - 2026-12-23

### Behoben

- `check` und `export` nennen die Sonderobjekte aus Purple Pen, die noch nicht gedruckt werden: Passermarke, optionale Querungsstelle, temporäres Bauwerk und Bild. Seit v0.20.0 fehlten sie ohne Hinweis auf den Blättern. `check` endet bei ihnen wieder mit Exit-Code 1 (ADR 0092).
- Der Editor verliert keine Schritte mehr. Wer ein Element mit den Pfeiltasten verschob und zum nächsten wechselte, während das Blatt noch gezeichnet wurde, verlor die wartenden Schritte des ersten.
- Der Editor zeichnet das Blatt neu, wenn ein Logo oder die Staffelzuordnung neu gespeichert wird. Vorher zeigte die Vorschau das alte Logo, bis sich Projekt-, Karten- oder Bahndatei änderte.
- Die Beschreibung einer Score-Bahn führt die Posten nach Punkten auf, die niedrigsten zuerst, dann nach Code, wie Purple Pen. Vorher zählte nur der Code (ADR 0091).
- Das Handbuch beschreibt, wie eine teilweise abgeflaggte Strecke seit v0.20.0 gedruckt wird.
- Das Handbuch verlinkt TOML auf `https://toml.io/en/`. Die deutsche Adresse `toml.io/de/` gibt es nicht mehr.

## [0.20.0] - 2026-12-15

### Geändert

- Score-Bahnen zeigen die Punkte der Posten. In der Beschreibung stehen sie in der Spalte, die `score-column` der Bahn nennt (A, B, H oder keine), und auf der Karte kann der neue Layout-Schlüssel `score_points` sie hinter den Code schreiben (`33-5` oder `33(5)`; Standard aus). `set_layout` und das Layout-Formular des Editors kennen ihn. freemapper-core wechselt auf v0.46.0 (core ADR 0058), ADR 0091.
- Eine Strecke, die Purple Pen nur am Anfang oder am Ende ausflaggt (`beginning-part`, `end-part`), druckt jetzt ab oder bis zur Biegung gestrichelt wie eine Pflichtstrecke, der Rest bleibt eine durchgezogene Linie. Vorher erschien sie ganz durchgezogen. Das Kartenwechselzeichen in der Streckenmitte wird noch nicht gezeichnet. Dazu wechselt freemapper-core auf v0.45.0 (core ADR 0057).
- Der Editor hat ein eigenes Aussehen (ADR 0090), hell und dunkel: flache Farben mit dem Orange des Postenschirms als Akzent, ein Piktogramm vor jeder Baumzeile und jedem Hinweis, ein silberner Hintergrund hinter dem Blatt, neu gestaltete Menüs und Bedienelemente. Die Knöpfe „Alle Blätter prüfen“ und „Dieses Blatt als PDF“ stehen jetzt auch über dem Blatt. Titelblock, Logo, Maßstabsleiste, Zeilen mit Nachweis oder Urheberrecht und Postenbeschreibung haben je ein eigenes Piktogramm. Das Blatt passt sich neu ein, wenn Hinweise erscheinen oder verschwinden, und wird nicht mehr unten abgeschnitten.
- freemapper-core wechselt auf v0.43.0. Der Look des Editors kommt jetzt aus dem Core (`suite-signage.css`, nur mit der Klasse `signage` auf dem `<body>`, core ADR 0055); die Seite von freemapper und courseplan ändert sich dadurch nicht.
- freemapper-core wechselt auf v0.44.0. `Stop` hat das Feld `points` (Purple Pen `course-control/@points`); Print liest es noch nicht aus.
- freemapper-core wechselt auf v0.42.0. `check` meldet die Purple-Pen-Sonderobjekte Registrierungsmarke, optionaler Übergang, zeitweiliger Bau, Bild und Beschreibung nicht mehr als unbekanntes Element.
- freemapper-core wechselt auf v0.41.1 und serde auf 1.0.230, weil serde 1.0.229 zurückgezogen wurde.
- freemapper-core wechselt auf v0.40.0; daher kommen die freien Maßstabsbereiche und das Lesen einer `.ocd` unter 1:4000 mit vergrößerten Symbolen.
- Druck in freien Maßstäben (ADR 0089): Karten von freemapper in jedem Maßstab von 1:500 bis 1:8000 (Sprint) und von 1:5000 bis 1:25000 (Wald) lassen sich drucken, ohne dass die Symbole doppelt wachsen. Der Symbolfaktor ist die Vergrößerung im Druckmaßstab geteilt durch die im Kartenmaßstab. Ein Maßstab außerhalb des Bereichs wird abgelehnt, und die Meldung nennt den Bereich. Das gilt auch für eine `.ocd`, die freemapper in so einem Maßstab geschrieben hat: freemapper-core liest die Sprintsymbole einer OCAD-Datei mit einer Maßstabszahl unter 4000 jetzt so vergrößert, wie freemapper sie schreibt. Vorher druckte eine solche Datei in 1:3000 die Symbole auf 75 % der Normgröße, in 1:2000 auf 50 %. In 1:1000 bleibt es wie bisher, denn dort ist eine Schulhofkarte ohne Symbol des Schulsatzes von einer Sprintkarte nicht zu unterscheiden.
- Ein Druckmaßstab ohne Zeile in der Tabelle der Norm, der die Symbole vergrößert (etwa Sprint 1:2000), warnt mit eigenem Text, dass die Symbole nach derselben Regel wachsen, statt zu behaupten, die Karte werde verkleinert. Die Kartenart ohne `freemapper.toml` wird im ganzen Bereich erkannt.

### Behoben

- Nach „Fertig“ ersetzt der Editor die Oberfläche durch eine Seite „Der Editor ist beendet“. Vorher blieb ein Editor stehen, der aussah wie bei der Arbeit und nicht mehr antwortete.
- In der Menüleiste des Editors schließt ein zweites geöffnetes Menü das erste. Auch ein Klick daneben, ein Klick auf einen Eintrag und Escape schließen ein offenes Menü.
- Die Postenbeschreibung zählt die Posten ab der ersten Postennummer des Kurses (`control-number` in der `.ppen`), wie die Nummern auf der Karte. Vorher begann sie immer bei 1.

### Sicherheit

- `serde_json` 1.0.157 behebt RUSTSEC-2026-0649, dazu wechselt freemapper-core auf v0.39.0. Das Programm nutzt den betroffenen `RawValue` nicht. Die Version ist jünger als zwei Wochen; Sicherheitskorrekturen sind von dieser Regel ausgenommen (ADR 0089).

## [0.19.0] - 2026-12-06

### Hinzugefügt

- Liest OCAD-Dateien (`.ocd`, OCAD 12 und neuer) in jedem Befehl, der eine `.omap` nahm: `render`, `init`, `check`, `export`, `frames`, den Editor, die Startseite und die MCP-Werkzeuge (ADR 0087, Issue #25). Das Programm erkennt die Datei an den ersten Bytes, nicht am Namen. Die Symbole werden über ihre Nummer den eingebauten Sätzen zugeordnet, ISSprOM 2019 und Schulkarte 2019, und die Karte druckt mit den Farben und Symbolen dieses Satzes. Ein Symbol, das die Sätze nicht kennen, fällt weg und wird genannt, nie geraten. Eine Datei mit einem Format älter als OCAD 12, eine, in der kein Objekt ein Symbol bekommt, und eine beschädigte lehnt das Programm mit einem Satz ab, der sagt, was zu tun ist.
- Importhinweise mit festen Arten: `ocd_symbol_unmapped`, `ocd_mostly_unmapped`, `ocd_object_unsupported`, `ocd_objects_cut` und `ocd_forest_symbols` (Warnungen), `ocd_template_ignored`, `ocd_hidden_ignored` und `ocd_sheet_objects_ignored` (Information), auf Deutsch und Englisch. `check` gibt sie einmal vor den Hinweisen der Blätter aus, `export --json` setzt sie an den Anfang von `notes`, und `check --json` und `check_project` führen sie in der neuen Liste `map_file`, die fehlt, wenn sie leer ist. `version` bleibt 1. Eine Warnung dort setzt `needs_attention`, `check` endet bei einer OCAD-Karte mit nicht zugeordneten Symbolen also mit Exit-Code 1, auch wenn alle Blätter in Ordnung sind. `init` gibt die Hinweise nicht aus: Rufen Sie vor dem ersten `export` `check` auf.
- Grenzen, alle im Handbuch genannt (Kapitel 5): Karten mit eigenen Symbolnummern drucken wenige Objekte oder werden abgelehnt, und eine Waldkarte nach ISOM wird gegen die Sprint- und Schulsätze gelesen und mit Sprintsymbolen gedruckt, deshalb warnt `check` (`ocd_forest_symbols`), wenn die Kartenart `forest` ist; der Ausweg ist in beiden Fällen, die Karte in OpenOrienteering Mapper als `.omap` zu speichern; eine OCAD-Datei hat keine Papierrahmen, `frames` meldet also keine; Hintergrundkarten, Grafiken, Bilder und die Objekte der OCAD-Bahnlegung werden nicht gedruckt; Texte mit Rahmen oder Formatierung werden als einfacher Text gedruckt; gedrehte Flächenmuster werden nicht gelesen. Eine Datei, die freemapper geschrieben hat, druckt ohne ihre Blattobjekte und ohne die Fläche für begehbares Gebiet, und zentrierte oder rechtsbündige Texte verlieren ihre Ausrichtung.

### Geändert

- Die Hilfetexte, die Startseite und die Beschreibungen der MCP-Werkzeuge sagen „Kartendatei“ und nennen `.ocd` neben `.omap`. Die Dateiauswahl listet beide.
- Übernimmt freemapper-core v0.38.0, das OCAD-Dateien liest, nach v0.37.0 (Bahndaten für freemapper-courseplan). Die gedruckten PDFs aller Beispiele bleiben Byte für Byte gleich.

## [0.18.0] - 2026-12-06

### Hinzugefügt

- Bahnen mit Gabelungen und Schleifen aus Purple Pen werden gedruckt (ADR 0086, Issue #22). Jede gewählte Variante wird eine eigene Bahn namens `<Bahn> <Code>`, mit eigenem Blatt und PDF (`Gabel A.pdf`), den Postennummern und der Postenbeschreibung ihres Wegs und ihrer Länge. Die Codes folgen den Buchstaben von Purple Pen; Groß- und Kleinschreibung zählt. Gewählt wird an drei Stellen: `variations = ["A", "B"]` in der Zuordnung `[[assignments]]` der Bahn, eine Staffelzuordnung aus dem IOF-XML-Staffelexport von Purple Pen unter `[sources] assignments` (jede Variante, die eine Mannschaft läuft) oder `export --course Gabel --variant A` für einen Export, das die beiden anderen ersetzt. `--course "Gabel A"` exportiert eine Variante. Eine Variante hat keine eigenen Einträge: Layout, Abdeckung, Platzierung der Beschreibung und Nummernkorrekturen der Bahn gelten für alle ihre Varianten, und `numbers accept`, `descriptions set`/`accept` und `masks window --assign` schreiben bei einer Variante den Eintrag der Bahn. Diese Befehle erreichen auch eine Variante, die die Projektdatei nicht wählt; mit dem Namen der Bahn selbst enden `numbers accept`, `masks window` und `descriptions accept` mit Exit-Code 2 und nennen ihre ersten Codes, und `descriptions --course Gabel` listet die gewählten Varianten. Je Lauf werden von einer Bahn höchstens 500 Varianten gedruckt, von allen Bahnen zusammen höchstens 2000.
- `check` gibt je Bahn mit Gabelungen oder Schleifen eine Zeile aus (Zahl der Varianten, die gedruckten Varianten, die ersten Codes). `check --json` und das MCP-Werkzeug `check_project` haben das Feld `variations`, `list_courses` und `project_info` haben `variation_courses`, und `export_project` nimmt `variants`. Jeder Eintrag hat `count_saturated`, wahr, wenn es zu viele Varianten zum Zählen gibt. Neue Arten von Hinweisen: `course_variations_unreadable`, `variation_unknown`, `variation_too_many`, `variation_too_many_in_all`, `variation_assignments_unmatched`, `variation_team_rows_unmatched`, `variation_family_unknown`, `variation_name_taken`, `variation_control_not_visited`, `stale_variation_row` und `stale_variations`; `version` bleibt 1.
- Das MCP-Werkzeug `set_variations` (`project`, `course`, `codes`, `layout`) schreibt `variations` in die Zuordnung einer Bahn mit Gabelungen oder Schleifen, sodass auch ein Assistent ohne Kommandozeile eine Wahl festhalten kann. Es prüft die Codes an der Bahndatei wie `--variant`. Der Server hat jetzt achtzehn Werkzeuge.
- `check` warnt vor einer Zeile der Projektdatei, die eine Variante nennt, etwa `course = "Gabel A"` in `[[assignments]]`, `[[numbers]]` oder `[[description_placements]]`: Eine Variante hat keine eigenen Einträge, die Zeile wirkt also nicht, und der Hinweis nennt die Bahn, für die sie gehört. Auch `variations` bei einer Bahn ohne Gabelungen oder Schleifen ergibt eine Warnung. Einträge der Staffelzuordnung, die keine Variante ergeben, sind eine Warnung, und Bahnfamilien, die die Bahndatei nicht hat, kommen in einer Zeile zur Information, die die ersten zehn nennt.

### Geändert

- Eine Bahn mit Gabelungen oder Schleifen ohne gewählte Variante fehlt weiterhin, aber der Hinweis `course_variations` nennt jetzt die Zahl ihrer Varianten, die Codes (bis zu 50) und die Wege, sie zu wählen. Eine Bahn, deren Gabelungen oder Schleifen das Programm nicht lesen kann, etwa eine Schleife in einer Schleife, fehlt mit einem Hinweis, der den Grund nennt.
- `export` schreibt nichts und endet mit Exit-Code 1, wenn die Projektdatei eine Variante wählt, die sich nicht drucken lässt: einen unbekannten Code, mehr als 500 Varianten oder eine Variante, die wie eine andere Bahn heißt. Das gilt auch, wenn `--course` eine andere Bahn auswählt. `--variant` mit einem unbekannten oder leeren Code, bei einer Bahn ohne Gabelungen oder Schleifen oder ohne genau ein `--course` endet mit Exit-Code 2, ebenso `--course` mit einer Bahn mit Gabelungen oder Schleifen, von der keine Variante gewählt ist. Ein leerer Code in `variations` verhindert, dass das Projekt lädt. `export_project` lehnt `variants` ohne `courses` ab.
- Der Kern-Pin steigt von freemapper-core v0.34.0 auf v0.36.0, das Gabelungen, Schleifen und die Staffelzuordnung liest.

## [0.17.0] - 2026-12-05

### Hinzugefügt

- `check --json` und `export --json` geben das Ergebnis als ein JSON-Dokument auf der Standardausgabe aus und sonst nichts (ADR 0085, Issue #21), für Programme wie freemapper-courseplan, die freemapper-print aufrufen. Das Dokument ist das Ergebnis der MCP-Werkzeuge `check_project` und `export_project`, mit einem Feld `version` auf oberster Ebene (derzeit 1) und ohne die Grenze von 200 Einträgen. `version` steigt bei einer unverträglichen Änderung; hinzugekommene Felder lassen es unverändert. Codes, Schweregrade und Feldnamen bleiben stabil, die Texte folgen `--lang`. Der Exit-Code bleibt wie ohne `--json`. Ein Fehler bleibt Text auf der Fehlerausgabe, die Standardausgabe ist dann leer. Mit `--json` gehen die Zeilen zum Aktualisieren im Modus `install` auf die Fehlerausgabe.
- `init --update` nimmt neue Druckmaßstäbe und Bahnen aus der Bahndatei in ein bestehendes Projekt auf (ADR 0084, Issue #20). Für jeden Druckmaßstab ohne Layout legt der Befehl ein Layout an, wie `init` es anlegt, und für jede Bahn ohne Zuordnung eine Zuordnung. Alles andere bleibt Byte für Byte, auch Kommentare und von Hand geänderte Layouts. Die Bahndatei kommt aus `[sources] courses`; eine andere Datei mit `--courses` lehnt der Befehl ab (Exit 2), die ändern Sie von Hand. Als Bahnlayout eines Maßstabs zählt nur ein Layout mit `crop = true`; das Layout eines einfachen `init` und die Layouts aus Papierrahmen zählen nicht. Eine Bahn, die schon zugeordnet ist, bleibt auch bei geändertem Maßstab; wie sie ein anderes Layout bekommt, steht im Hinweis. Das Programm probiert vor dem ersten Schreiben alle Änderungen im Speicher durch. Der Bericht nennt, was hinzukam, und als Hinweis Zuordnungen, die zur Bahndatei nicht mehr passen; er entfernt nichts. `--dry-run` rechnet alles und schreibt nichts. Der Bericht von `--update` geht auf die Standardausgabe, die Ergebnisse von `init` und `frames` weiter auf die Fehlerausgabe.
- Das MCP-Werkzeug `update_project` (`project`, `courses`, `dry_run`) tut dasselbe und gibt dieselben Meldungen. Seine Listen enden bei 200 Einträgen, `more_*` zählt den Rest. Der Server hat damit siebzehn Werkzeuge.
- Ein Start ohne Argumente öffnet unter Windows eine Startseite (ADR 0083, Issue #23). Ein Doppelklick auf `freemapper-print.exe` oder ein einfaches `freemapper-print` in der Konsole gibt die Adresse aus und öffnet die Seite im Browser. Dort legen Sie ein Projekt aus einer Karte und, wenn Sie möchten, einer Bahndatei an (das Programm tut, was `init` tut, und zeigt den Editor), öffnen einen Projektordner oder klicken eines der letzten zehn Projekte an. Karten, Bahndateien und Ordner wählen Sie in einer Liste auf der Seite selbst; die Seite braucht keinen Datei-Dialog des Systems. Vorgeschlagen wird der Ordner `Dokumente\freemapper\<Kartenname>-<Datum>` mit dem UTC-Datum. Ein Ordner mit einem Projekt wird zum Öffnen angeboten und nie überschrieben. „Fertig“ beendet das Programm. macOS und Linux zeigen weiter die Hilfe. Der Windows-Build übersetzt den Start und prüft die Regel, die ihn erkennt; den Doppelklick selbst hat noch niemand von Hand ausprobiert.
- Browsertest der Startseite: `scripts/e2e.sh` startet das Programm mit `FREEMAPPER_PRINT_FORCE_START=1` in einem temporären Home-Ordner, legt aus der Lübecker Karte ein Projekt an, beendet das Programm mit „Fertig“, startet es neu und öffnet das Projekt aus der Liste. Weitere Tests prüfen, dass ein Ordner mit einem Projekt zum Öffnen angeboten wird und unberührt bleibt, und dass „Fertig“ auf der Startseite das Programm beendet.

## [0.16.0] - 2026-11-30

### Hinzugefügt

- Die Postenbeschreibung lässt sich je Bahn platzieren (Entscheidung 0081). Eine Zeile `[[description_placements]]` in der Projektdatei gibt einer Bahn eine feste Lage (`at` mit Anker) oder `at = "auto"`: Dann sucht das Programm eine Stelle, an der der Kasten nichts von der Bahn, keine Postennummer, kein anderes Element und möglichst wenig Kartenbild verdeckt. Passt der Kasten nicht, werden seine Zellen schrittweise kleiner (7; 6,5; 6; 5,5; 5; 4 mm), nie unter `[print] min_cell_mm` (Vorgabe 4; Berlin und Brandenburg zum Beispiel verlangen 5). Ist kein Platz frei, entscheidet `fallback`: den Kasten trotzdem mit Warnung drucken (`warn`), weglassen (`omit`) oder auf eine zweite Seite im PDF der Bahn setzen (`back`). Ein Projekt ohne die Tabelle druckt wie bisher.
- Der Befehl `descriptions` listet je Bahn ihre Zeile und wohin ihr Kasten kam; `descriptions set` schreibt eine Zeile, und `descriptions accept` macht aus der gefundenen Stelle eine feste Lage. Beide nehmen `--dry-run`, das alle Prüfungen des Schreibens macht und nichts schreibt. Die MCP-Werkzeuge `list_descriptions` und `set_description_placement` nehmen dieselben Werte und geben dieselben Antworten und Meldungen, und `check_project` meldet jeden Kasten im Feld `description`. Der Editor verschiebt die Beschreibung einer Bahn auf ihrem eigenen Blatt und hat ein Formular für Lage, Ausweichregel und Zellgröße.
- Sechs neue Hinweise: Zellen unter den üblichen 5 mm, Zellen unter `min_cell_mm`, Beschreibung weggelassen, Beschreibung auf der Rückseite, Beschreibung über einem anderen Element und ein Kasten, den `warn` über Postennummern setzen musste.
- Browsertests des Editors (Entscheidung 0082). `scripts/e2e.sh` startet den Editor auf einer Kopie des Lübecker Beispiels und bedient ihn in Chrome mit Maus und Tastatur: Postenbeschreibung wählen und ziehen, Pfeiltasten, Halt am Seitenrand, Rückgängig und Wiederholen, das Formular der Beschreibung, eine Bahn auf einem fremden Layout und Fertig. Jeder Test prüft die Projektdatei auf der Platte. Die Tests brauchen Node 22.12 oder neuer, `playwright-core` 1.65.1 und das installierte Chrome. Sie laufen weder in `cargo test` noch in der CI.

### Geändert

- Im Editor verschiebt Umschalt mit einer Pfeiltaste das gewählte Element um 5 mm statt um 1 mm. Ohne Umschalt bleibt der Schritt 0,5 mm.

## [0.15.0] - 2026-11-28

### Geändert

- Papier: A6, A5 und A2 kommen zu A4 und A3 dazu. Ein Layout nimmt `paper = "A5"`, `render` nimmt `--paper a5`, und das MCP-Werkzeug `set_layout` und der Editor bieten alle fünf an. Die Layouts, die Papierrahmen erzeugen, benutzen ihr Papier statt `page_mm`. Projekte mit einer freien Seite funktionieren weiter (Entscheidung 0080, Core v0.34.0).

## [0.14.0] - 2026-11-27

### Hinzugefügt

- Papierrahmen: `init` und der neue Befehl `frames` (MCP-Werkzeug `add_frame_layouts`, Schaltfläche im Editor) machen aus den Rahmen, die freemapper in `templates/paper-frame.omap` führt (A6 bis A2, quer oder hoch), Layouts, auf den Rahmen zentriert und im Kartenmaßstab gedruckt; A6, A5 und A2 sind freie Seiten. Ein Layout, das einen Rahmen schon druckt, bleibt unberührt (Entscheidung 0079). Die Zusammenfassung von `check` und `export` nennt eine freie Seite nach ihrer Größe, nicht als A4.
- Die README zeigt wie freemapper Version, Downloads, Commits und CI als Badges in drei Gruppen. Ein täglicher Workflow zählt die Downloads der Programm-Archive (ohne Prüfsummen und Update-Dateien) und legt das Ergebnis auf dem Branch `badges` ab (wie freemapper, ADR 0177).
- Issues von Nutzern fallen auf: Ein Workflow setzt auf jedes Issue, das nicht vom Eigentümer oder einem Mitarbeiter stammt, das Label `von-nutzer`; zwei Vorlagen (Fehler, Wunsch) fragen Version, Karte und Ablauf ab (Entscheidung 0078).
- Entscheidung 0077 hält die Erkenntnisse zur Testausführung und zu Mutation-Tests fest: Ein Überlebender wird mit einem Test geschlossen, der den Wert festlegt, `cargo test` läuft in zwei Schritten, der Mutations-Job bleibt beim Diff, `cargo hack` läuft ohne `--locked`, und die Badges entstehen in fester Reihenfolge. Zwei Messungen kommen dazu: `cargo nextest` bringt auf 723 Tests keinen Gewinn (die frühere Zahl stammte aus einem lauten Lauf, die Ablehnung bleibt), und `opt-level = 3` für Abhängigkeiten senkt den Testlauf von 4:03 auf 0:48 min, verlängert aber den Kaltbau von 4:16 auf 13:05 min, deshalb wird kein Profil eingetragen.

### Geändert

- Core-Pin v0.32.0 → v0.33.0 (der Vertrag reserviert die Wörter der Papierrahmen).
- Core-Pin v0.31.1 → v0.32.0 (die Seitenschriften werden dort öffentlich; an den PDFs von freemapper-print ändert sich nichts).
- Das Gate `hack` läuft mit `--locked` und ohne `--no-dev-deps`, das `Cargo.lock` und die Manifeste umschrieb. Es baut dafür auch die Dev-Abhängigkeiten (Entscheidung 0077).
- rmcp wechselt von 3.6.0 auf 3.9.0 (mit `rmcp-macros` 3.9.0; 3.10.0 und neuer sind jünger als zwei Wochen, Entscheidung 0006). Die Version behebt RUSTSEC-2026-0457 und RUSTSEC-2026-0462, `deny.toml` verliert deshalb beide Ausnahmen (Entscheidung 0068, Nachtrag).

## [0.13.0] - 2026-11-20

### Hinzugefügt

- Ein Waldbeispiel, `examples/siebengebirge-views`: eine erzeugte Waldkarte vollständig, als Isohypsen-OL (nur Höhenlinien) und als Ultimate-OL (ohne Wege) gedruckt, mit Vergleichsbild. Das Handbuch zeigt die Trainingsansichten in Kapitel 6 damit (Entscheidung 0075).
- Editor und MCP-Server kennen Trainingsansichten (Entscheidung 0071, Nachtrag): Das Layout-Formular des Editors hat ein Feld für die Ansicht, `set_layout` nimmt `view`, und `export_project` nimmt `views` für einen einzelnen Export, wie `export --view`.
- Zwei Badges in den READMEs: die Zahl der Tests und das Testbudget (10 min). `docs/tests.json` hält beides; `scripts/check.sh tests` zählt die `#[test]` im Quelltext und scheitert bei Abweichung (`tests --fix` schreibt neu), und der Linux-Testlauf in der CI scheitert, wenn er das Budget überschreitet (Entscheidung 0074).

### Geändert

- Die Vorschaubilder der Beispiele und die Abbildungen des Handbuchs sind WebP statt JPEG und PNG, und die READMEs und das Handbuch verweisen darauf (Entscheidung 0076).

## [0.12.1] - 2026-11-20

### Behoben

- Die Trainingsansichten `no-north-lines` und `brown-only` lassen die Nordlinien jetzt wirklich weg: freemapper-core v0.31.1 kennt die Symbole 601.1 bis 601.4, vorher blieben sie stehen (der Fehler steckte im Core ab v0.30.0). freemapper-core wechselt dafür von v0.30.1 auf v0.31.1.

### Geändert

- Die Version 0.12.0 ist getaggt, aber nie veröffentlicht worden, weil der Fehler mit den Nordlinien (siehe oben) beim Release auffiel. Diese Version trägt ihren Inhalt (siehe Eintrag 0.12.0) und die Korrektur.

### Hinzugefügt

- CI mutiert die Rust-Zeilen, die ein Branch ändert (`cargo-mutants --in-diff`, Job `mutants`), und scheitert, wenn kein Test einen Mutanten fängt; ein Job `hack` prüft den Workspace mit jedem Feature allein; `scripts/check.sh complexity` scheitert oberhalb der kognitiven Komplexität 35 (`clippy.toml`); `scripts/check.sh sbom` vergleicht `docs/sbom.cdx.json`, die CycloneDX-Liste der CLI-Abhängigkeiten, mit einer frischen. `cargo-nextest` wurde gemessen und verworfen: Es ist hier langsamer (Entscheidung 0072).
- Ein Property-Test mit `proptest` für den `--points`-Parser: geschriebene Punkte lesen sich unverändert zurück, und jeder Text wird gelesen oder abgewiesen (Entscheidung 0072).

### Geändert

- `scripts/check.sh architecture` scheitert, wenn die Bibliothek `freemapper-print` von der CLI oder von einem Crate abhängt, das nur die CLI nutzen darf (Befehlszeile, Server, Netzwerk-Client, Einstellungsordner); ein neues Crate muss einer Schicht zugeordnet werden (Entscheidung 0073).
- Das Mutations-Gate wertet einen Mutanten, der in die Zeitgrenze läuft (Exit-Code 3, etwa eine Endlosschleife), als gefangen, wie in den anderen drei Repositories; übrig gebliebene Mutanten und eine gescheiterte Basislinie lassen es weiter scheitern (Nachtrag zu Entscheidung 0072).

## [0.12.0] - 2026-11-20

### Hinzugefügt

- Die READMEs tragen Badges für Zeilenabdeckung, MSRV, ADRs, Zahl der Prüfungen und Lizenz. `scripts/badges.sh` schreibt sie aus den Daten im Repository, und die Prüfung scheitert, wenn sie veralten (Nachtrag zu Entscheidung 0070).
- Trainingsansichten (Entscheidung 0071): `render --view` und `export --view` (mehrfach) lassen vor dem Zeichnen eine Klasse von Symbolen weg: `no-paths`, `brown-only`, `no-north-lines` oder eine Liste `no:<Code>,…` und `only:<Code>,…`. Informationsblock, Namensnennung, Kursüberdruck und Abdeckungen bleiben. `export` schreibt die PDFs nach `out/<Ansicht>`, wenn Sie kein `--out-dir` angeben. Ein Layout kann die Ansicht dauerhaft als `view = [...]` in der Projektdatei tragen; eine Ansicht ohne Nordlinien hält auch die erzeugten zurück.
- CI prüft das eigene Haus: `scripts/check.sh` bündelt die Gates für die Lizenzzeile, die Rechtschreibung der englischen Doku, interne Links, Geheimnisse in der Historie, ungenutzte Abhängigkeiten, Action-Pins, den ADR-Index, das Changelog-Paar, rustdoc ohne Warnungen, die Zeilenabdeckung und die MSRV (Entscheidung 0070). `lefthook.yml` ruft die schnellen Gates vor dem Commit und `secrets` vor dem Push.
- Jede Rust-Datei trägt die Zeile `// SPDX-License-Identifier: AGPL-3.0-or-later`.
- Die READMEs, das Handbuch und AGENTS.md verlinken die Website der Suite, https://freemapper.de. Ein Release stößt über einen neuen Job in `release.yml` den Bau der Website an (Entscheidung 0069); ohne das Secret `SITE_DISPATCH_TOKEN` tut der Job nichts.
- `deny.toml` und ein CI-Job, der `cargo deny check` über die Abhängigkeiten laufen lässt: Lizenzen, bekannte Schwachstellen, Quellen (Entscheidung 0068). Zwei Warnungen zum HTTP- und OAuth-Client von rmcp, den print nicht baut, sind mit ihrer Begründung in der Datei ausgenommen.

### Geändert

- freemapper-core wechselt auf v0.30.1 (Trainingsansichten, hier Entscheidung 0071). Die Ausgabe von print bleibt gleich.
- Der Coverage-Job nennt den Messwert in jeder Ausgabe und erkennt auch eine `docs/coverage.json`, die noch nicht versioniert ist; vorher blieb beides unsichtbar.
- `deny.toml` nimmt `RUSTSEC-2026-0543` aus: `chrono` ist nicht mehr gepflegt, kommt aber über rmcp und schemars und ist ohne die beiden nicht zu ersetzen; die Meldung nennt fehlende Pflege, keine Schwachstelle (Nachtrag zu Entscheidung 0068).
- freemapper-core auf v0.29.1 angehoben: Sein Manifest setzt `default-features = false` jetzt am Workspace-Eintrag, damit liest es wieder Cargo vor 1.99. Die MSRV bleibt deshalb 1.88 und wird ab jetzt mit 1.88.0 geprüft (Entscheidung 0070, Nachtrag).
- Die ungenutzten Abhängigkeiten `pdf-writer`, `quick-xml` und `subsetter` entfallen. `schemars` bleibt mit einer Ausnahme für `cargo-machete`, weil das `JsonSchema`-Derive Pfade in die Crate schreibt.
- Die Zeilenabdeckung wird gemessen: 96,6 %. `docs/coverage.json` hält den letzten Messwert, die Schwelle steht bei 95,0 %; ein Lauf darunter scheitert.
- freemapper-core wechselt von v0.28.0 auf v0.29.0: Der Core liest Schriften mit skrifa statt mit dem nicht mehr gepflegten ttf-parser (dort Entscheidung 0037). Die Ausgabe von print bleibt gleich. `deny.toml` verliert die Ausnahme für RUSTSEC-2026-0192.
- Die ungenutzte direkte Abhängigkeit von `ttf-parser` entfällt.

## [0.11.0] - 2026-11-15

### Hinzugefügt

- `init --courses` übernimmt das Datum und den Ausrichter aus einer IOF-XML-Bahndatei (`Event/StartTime/Date`, `Event/Organiser/Name`, wie freemapper-courseplan 0.17.0 sie schreibt) nach `[event]`. `{date}` und `{organiser}` brauchen so keine zweite Eingabe (Entscheidung 0066). Ein Datum, das kein reines `JJJJ-MM-TT` ist, bleibt weg.

### Geändert

- Lizenz: AGPL-3.0-or-later statt GPL-3.0-or-later (ADR 0067), wie freemapper, freemapper-core und das andere Programm. Wer eine geänderte Version als Netzwerkdienst betreibt, muss ihren Quelltext anbieten. Bisherige Veröffentlichungen bleiben GPL-3.0-or-later.
- freemapper-core wechselt von v0.25.0 auf v0.28.0 (dort Entscheidung 0034 für das Datum der Bahndatei; die Lizenz ist AGPL-3.0-or-later, dort Entscheidung 0035). Die Ausgabe von print bleibt gleich.

## [0.10.0] - 2026-11-13

### Geändert

- `init` übernimmt die Äquidistanz aus der `freemapper.toml` neben der Karte, wenn sie dort steht (`[contours] interval_m`; freemapper schreibt sie, wenn die Äquidistanz von der Standardäquidistanz der Kartenart abweicht; Kernvertrag v0.25.0, Entscheidung 0065). Ohne sie bleibt der Vorschlag für die Kartenart. Der Kommentar in der Projektdatei und der Hinweis nach `init` sagen, woher der Wert kommt.
- Der Kern-Pin steigt auf freemapper-core v0.25.0.

## [0.9.0] - 2026-11-13

### Geändert

- Der Kern-Pin steht auf freemapper-core v0.24.0. Ein PDF lässt weg, was der Kartenausschnitt nicht zeigen kann (Kern-Entscheidung 0031), und das PDF eines beschnittenen Blatts wird dadurch kleiner: um 15 bis 42 Prozent bei den Beispielen auf Gleisdreieck, deren Karte viel größer ist als der Ausschnitt, und um höchstens 1 Prozent, wo die Karte fast hineinpasst. Die Ausgabe bleibt bei 150 dpi Pixel für Pixel gleich, nur die Bytes ändern sich. Seit v0.24.0 schreibt ein PDF seine Pfade außerdem kompakt: Koordinaten auf 3 Nachkommastellen gerundet, kleine Formen relativ zu ihrem ersten Punkt (Kern-Entscheidung 0032; die Anpassung an Béziers wurde gemessen und verworfen, sie sparte nur 8 Prozent mehr bei fünffacher Pixelabweichung). Die Beispielblätter werden dadurch um etwa 80 Prozent kleiner, von 25,8 auf 5,4 MB. Die Referenz-PDFs der Tests und die Beispiel-PDFs wurden neu geschrieben, erstere weil die Tests sie Byte für Byte vergleichen.
- Die Beispielprojekte in `examples/` sind neu, sieben auf den Karten „Gleisdreieck“ und „Rummelsburger Bucht“ von Remo Madella (MOO Challenge Berlin 2025): Maßstäbe, Layouts, Wettkampfbahnen (auch als IOF-XML), ein Vereinstraining mit zwei Bahnen, Fenster- und Korridor-OL und eine aufgezeichnete MCP-Sitzung. Jedes bringt seine eigene Kopie der Karte, die Bahnen aus freemapper-courseplan 0.14.1, die PDFs und ein Vorschaubild mit. Die früheren Beispiele auf Lübecker und Berliner Karten sind jetzt Testdaten in `tests/fixtures/examples/`. Das Handbuch verweist auf die neuen Beispiele und gibt ihre Ausgaben wieder (Entscheidung 0064).
- Die Fenster von `masks window` überlappen nicht mehr (Entscheidung 0063). Zwischen zwei Fenstern bleiben mindestens 3 mm auf dem Papier frei, einstellbar mit `--gap` (MCP: `gap`, im Editor ein eigenes Feld). Liegen zwei Posten dafür zu nah, werden beide Fenster im Verhältnis ihres Radius kleiner, und der Befehl nennt sie. Kleiner als 5 mm wird kein Fenster; bräuchte der Abstand das, schreibt der Befehl nichts und sagt, was man weglassen kann. Abdeckungen, die von Hand in der Projektdatei stehen, bleiben, wie sie sind.
- Ein Release braucht eine Freigabe statt zwei (Entscheidung 0061): Nur der Job, der signiert, nutzt die Umgebung `release`. Jedes Release wird mit Updater gebaut und signiert; ohne das Signier-Secret scheitert es, bevor etwas veröffentlicht wird.

### Hinzugefügt

- Das Handbuch zeigt jetzt Abbildungen, in beiden Sprachen an denselben Stellen: Blätter mit Titelblock, Logo und Passepartout, ein Bahnblatt mit Beschreibungskasten, Abdeckungen für Fenster- und Korridor-OL und der Editor im Browser. Sie entstanden aus den Karten von Remo Madella (MOO Challenge Berlin 2025), der bestätigt hat, dass sie als Beispielkarten im öffentlichen Projekt dienen dürfen. Die Bahnen auf den Bahnblättern stammen aus freemapper-courseplan 0.14.1, und die Fenster-Abbildung zeigt die Voreinstellung mit ihrem Abstand. Herkunft und Entstehung stehen in `docs/manual/img/README.md` (Entscheidung 0062).
- Die README zeigt in beiden Sprachen diese Abbildungen als Beispiele, jedes Bild mit dem Kapitel des Handbuchs verlinkt, und oben ein Blatt, das auf die Beispiele verweist. Der Abschnitt „Status“ beginnt mit der aktuellen Version und ihrem Datum, und der Abschnitt zur Suite nennt die festgelegte Version von freemapper-core.
- Ein Test (`tests/examples.rs`) lädt jedes Beispielprojekt und prüft, dass Karte, Bahndatei und Logos da sind und dass jede `ATTRIBUTION.txt` den Kartenautor nennt.

## [0.8.0] - 2026-11-12

### Hinzugefügt

- `freemapper-print update` installiert das neueste Release nach Rückfrage über das laufende Programm (Entscheidung 0060). Es prüft vorher die minisign-Signatur des Aktualisierungsmanifests und die SHA-256-Summe des Programms und installiert nichts, was sich nicht bestätigt. Schalter: `--check` (Exit-Code 10, wenn es eine neuere Version gibt), `--yes`, `--version <X.Y.Z>`, `--rollback` und `--mode notify|install|off`. Die ersetzte Version bleibt neben dem Programm als `freemapper-print.previous`.
- Eine tägliche Prüfung, höchstens einmal in 24 Stunden und mit einer Grenze von 3 Sekunden, läuft nach `init`, `check`, `export` und `render` sowie beim Start von `mcp` und `edit`. Im Modus `notify` (Standard) gibt sie eine Zeile auf der Standardfehlerausgabe aus, wenn es eine neuere Version gibt. Im Modus `install` installiert sie die Version nach einem Befehl, der mit Exit-Code 0 endete, nie in `mcp` oder `edit`. `update --mode off` oder `FREEMAPPER_PRINT_UPDATE=off` stoppt die Prüfung.
- Die Prüfung fragt bei den GitHub-Releases nur das Aktualisierungsmanifest und dessen Signatur ab, mit einem User-Agent, der Programm, Version und Repository nennt, und sendet keine Daten über die Person oder das Projekt. Die Einstellung steht in `settings.toml` im Konfigurationsordner, die Aufzeichnung der letzten Prüfung in `update-check.json` im Zwischenspeicher; `FREEMAPPER_PRINT_CONFIG_DIR` und `FREEMAPPER_PRINT_CACHE_DIR` nennen andere Ordner.
- Der MCP-Server hat zwei Werkzeuge mehr, `check_update` und `install_update` (das installiert nur mit `confirm: true`), und hängt an sein erstes Ergebnis einen Hinweis, wenn es eine neuere Version gibt. Ein aus dem Quellcode gebautes Programm oder eines aus einem Release ohne Signierschlüssel sagt das und nennt die Release-Seite.

### Geändert

- Der MCP-Server hat dreizehn statt elf Werkzeuge. Der Release-Workflow signiert ein Aktualisierungsmanifest mit dem Schlüssel, den auch freemapper nutzt, und veröffentlicht die Programme als einzelne gzip-Dateien neben den Archiven; fehlt das Signiergeheimnis, entsteht ein Release wie bisher, und seine Programme sagen, dass sie sich nicht selbst aktualisieren können.

### Behoben

- Der Editor kürzt einen Logo-Pfad auf den Dateinamen, egal auf welchem System die Projektdatei entstand (`/home/…` auch unter Windows, `C:\…` auch sonst), damit die Seite keine Ordner eines fremden Systems zeigt.

## [0.7.0] - 2026-11-12

### Hinzugefügt

- `freemapper-print edit`: der Editor im Browser (Entscheidung 0059). Er zeigt das Blatt genau so gezeichnet wie im PDF, lässt Elemente mit der Maus oder den Pfeiltasten verschieben, Postennummern ziehen oder in einem Formular setzen, ändert Layouts und Elemente in Formularen und legt Fenster- und Korridormasken an, auch mit getippter Strecke ohne Maus. Der Editor prüft alle Blätter und schreibt die PDFs in einen Ordner, dessen Pfad Sie eintippen; „Anhalten“ beendet den Export nach dem Blatt, das gerade entsteht.
- Jede Änderung steht sofort in der Projektdatei, es gibt keinen Speichern-Knopf. Rückgängig und Wiederholen (Strg+Z) stellen die ganze Datei wieder her. Ändert ein anderes Programm die Datei, zeigt die Seite einen Balken mit „Neu laden“, und Rückgängig schreibt nie über die fremde Änderung.
- Der Editor hört nur auf 127.0.0.1, die Adresse trägt ein zufälliges Kennzeichen. Die Seite spricht Deutsch oder Englisch (`--lang`, `FREEMAPPER_LANG`, sonst der Browser). Das Handbuch hat dafür das neue Kapitel 12.

### Geändert

- Der Kern-Pin steht auf freemapper-core v0.21.1 (`freemapper-web` und die gemeinsamen Seitenbausteine der Suite).

## [0.6.2] - 2026-11-11

### Hinzugefügt

- Ein Layout kann `page_mm = [Breite, Höhe]` (Hochformat, 10 bis 5080 mm je Seite) statt `paper` setzen, für eine Karte, die im Kartenmaßstab größer als A3 ist (Entscheidung 0058). `set_layout` nimmt `page_mm` ebenfalls; `null` geht zurück zum Papier. Eine Seite über A3 bekommt den Hinweis, dass ein Bürodrucker sie nicht annimmt. Der Befehl `render` bleibt bei A4 und A3.

### Geändert

- Der Core-Pin steigt auf freemapper-core v0.20.0 (freie Seitengröße und Quellposition jedes Objekts im Seitenbauer). print nutzt die freie Seitengröße (siehe Hinzugefügt); die Quellpositionen noch nicht.
- Die Kartenart und der Leser von `freemapper.toml` kommen aus freemapper-contract (freemapper-core v0.19.0, Entscheidung 0057), ein Typ für die ganze Suite. Das Verhalten bleibt gleich.
- `AGENTS.md` stellt die Kommandozeile an die erste und MCP an die zweite Stelle: Ein Agent, der Befehle ausführen kann, erledigt die Arbeit mit wenigen blockierenden Aufrufen statt mit einer Runde je Werkzeugaufruf. MCP bleibt der Weg für Assistenten ohne Shell. Der Abschnitt zur Kommandozeile nennt, was nur MCP bietet (`project_info`, `list_courses`, `set_layout`, `set_element`, `assign_mask`), und wie man es stattdessen in der Projektdatei erledigt.

## [0.6.1] - 2026-11-11

### Geändert

- Die Druckregeln (das Profil `iof-print`, die Kartenarten, die Symbolgrößentabelle je Druckmaßstab, die Kurssymbolgrößen) kommen jetzt aus freemapper-core v0.16.0 (Entscheidung 0056). So nutzt freemapper-courseplan dieselben Werte wie das Blatt. Die Ausgabe bleibt unverändert.
- Die Kursüberdruckung (Start, Posten, Ziel, Strecken, Sonderobjekte, Postennummern) kommt jetzt aus freemapper-core v0.15.0 (Entscheidung 0055). So zeichnet der Browser-Editor von freemapper-courseplan dieselben Symbole wie das Blatt. Die Ausgabe bleibt unverändert.

### Hinzugefügt

- `AGENTS.md` erklärt einem KI-Agenten, wie er freemapper-print aus den Release-Archiven installiert und über MCP oder die Kommandozeile bedient, mit den echten Meldungstexten für die häufigen Fehler. Die Datei ist englisch und liegt in jedem Release-Archiv neben den READMEs. Handbuch (Kapitel 3) und README erklären, wie ein Agent das Programm damit einrichtet.

### Behoben

- Eine manipulierte Karte kann die Arbeit eines Seitenaufbaus nicht mehr über Bézier-Kurven vervielfachen: Der Renderer glättet höchstens eine Million Punkte je Pfad (freemapper-core v0.14.1). Normale Karten bleiben unverändert.

## [0.6.0] - 2026-11-11

### Hinzugefügt

- `freemapper-print mcp` startet einen MCP-Server auf Standardein- und -ausgabe, über den ein KI-Agent wie Claude Code mit dem Programm arbeitet (ADR 0004, ADR 0054). Er hat elf Werkzeuge: `project_info`, `check_project` und `list_courses` lesen ein Projekt; `init_project`, `masks_window`, `masks_corridor`, `numbers_accept`, `set_layout`, `set_element` und `assign_mask` schreiben in die Projektdatei und lassen ihre Kommentare bis auf wenige Fälle stehen, die das Handbuch nennt; `export_project` schreibt die PDFs. Pfade müssen absolut sein. Ein Fehler kommt mit der Meldung zurück, die auch die Kommandozeile ausgibt, und die Projektdatei bleibt dann, wie sie war. Scheitert ein Export an einem Blatt, nennt die Meldung die PDFs, die er davor geschrieben hat. Eine Eingabe, die ein Werkzeug nicht kennt, ist ein Fehler, der sie nennt. Schreibende Aufrufe laufen nacheinander, auch wenn der Agent mehrere zugleich schickt. Die Ergebnisse sind JSON. Eine Liste von Dateien, Blättern, Bahnen, Abdeckungen oder Zuordnungen hat höchstens 200 Einträge, dazu kommen höchstens 200 Hinweise; der Rest wird gezählt. Wo eine Meldung der Kommandozeile eine Option nennt, nennt der Server das Werkzeug und seine Eingabe. Kapitel 3 des Handbuchs beschreibt die Einrichtung mit einer `.mcp.json` und jedes Werkzeug.
- `set_layout`, `set_element` und `assign_mask` ändern Layouts, Blattelemente und Zuordnungen in der Projektdatei, ohne dass man sie von Hand bearbeitet. Sie ändern nur die Zeilen, die sich ändern müssen, und prüfen die geänderte Datei, bevor sie sie schreiben.
- Bricht der Agent `export_project` ab oder schließt er die Verbindung, endet der Export nach dem Blatt, an dem er gerade zeichnet. Die PDFs davor bleiben ganz, eine halbe Datei bleibt nicht zurück.
- Beispiel [`rummelsburg-mcp-session`](examples/rummelsburg-mcp-session/README.de.md): eine aufgezeichnete Sitzung, in der ein Agent aus dem Viktoriapark-Training einen Fenster-OL macht, ihn prüft und das PDF schreibt.

### Behoben

- Nennt die `freemapper.toml` eine Kartenart, die das Programm nicht kennt (etwa aus einem neueren freemapper), gilt die Datei nicht mehr als kaputt (ADR 0052). Die Kartenart kommt dann aus der Kartendatei oder aus `--kind`, und `init` übernimmt weiterhin den Titel aus der Datei. Bisher ging der Titel verloren, und es erschien der Hinweis für eine kaputte Datei.

### Geändert

- Die Arbeit der Befehle steckt jetzt in einem Modul `ops`, getrennt von der Ausgabe im Terminal, damit Kommandozeile und MCP-Server dieselben Schritte nutzen. Die Ausgabe der Kommandozeile ist Byte für Byte gleich geblieben, geprüft mit 136 Aufrufen in beiden Sprachen. Die Exportschleifen der Bibliothek können über einen Rückruf zwischen zwei Blättern anhalten (`export::Proceed`); bestehende Aufrufer ändern sich nicht.
- Die gemeinsamen Bausteine kommen aus freemapper-core v0.14.0 (Kandidaten ohne Rundungsrauschen, `MapGrid`, Vertrag der Suite). Die Ausgabe bleibt unverändert.
- Der Seitenaufbau (Karte, Druckmaßstab und Papier ergeben die fertige Seite) kommt aus freemapper-core (ADR 0053). Die Maßstabsregeln bleiben hier; der Aufbau bekommt Symbol- und Geometriefaktor vorgegeben. Die Beispiel-PDFs sind Byte für Byte gleich geblieben.
- Der Renderer (Seitenmodell, Symbolzeichnung, PDF-Schreiber, Schrift Arimo) kommt als `freemapper-render` aus freemapper-core (ADR 0051). Die Beispiel-PDFs sind Byte für Byte gleich geblieben.
- Tests: Jeder Testlauf liest jetzt vier Karten von freemapper (Schulhof 1:1000, Sprint 1:4000, eine Karte von freemapper 0.9.0 und eine mit unbekannter Kartenart) und vergleicht Kartenart, Titel, Randobjekte, Grundfläche und Ausdehnung mit den Erwartungswerten aus `freemapper-contract` (Entscheidung 0050). Ändert freemapper ein Tag oder einen Schlüssel der `freemapper.toml`, schlagen diese Tests fehl, bevor ein Blatt falsch gedruckt wird.

## [0.5.1] - 2026-11-10

### Behoben

- Beispiel `berlin-viktoriapark-training`: neue Bahn von 1,8 km mit 11 Posten auf Gebäudeecken, Ecken offener Flächen und Pfaden statt neun Posten an Gebäudeecken.
- Die Maßstabsleiste aus freemapper v0.9.0 (Tag `freemapper:source=scale-bar`) zählt wie die übrigen Randangaben und wird nicht mehr als Karteninhalt mitgedruckt.
- `init` nimmt den Titel aus der `freemapper.toml` neben der Karte, bevor es auf den Dateinamen zurückfällt.

### Geändert

- Die Beschreibungssymbole aus Purple Pen kommen aus freemapper-core v0.6.0 (ADR 0049); die Ausgabe bleibt gleich.
- Die gemeinsamen Bausteine kommen jetzt aus freemapper-core v0.6.0 (Purple-Pen-Schreiber, Objekt-IDs). Die Ausgabe bleibt unverändert.
- Abdeckflächen aus Purple Pen heißen `whiteout-<n>` mit Purple Pens eigener Nummer statt der Stelle in der Datei, so ändert Löschen oder Umsortieren die Bedeutung anderer nicht. Projektdateien mit `whiteout-1` und so weiter prüfen Sie mit `check` (ADR 0048).

## [0.5.0] - 2026-11-10

### Hinzugefügt

- Abdeckungen für Fenster- und Korridor-OL in der Projektdatei (ADR 0045). Eine Tabelle `[[masks]]` hat eine ID
  und Polygone aus einem Umriss und Löchern, den Fenstern. Die Punkte sind Karten-mm mit der y-Achse nach oben,
  wie OOM sie anzeigt und wie `centre_map_mm` sie nimmt. `mask = "…"` in `[[assignments]]` gibt einer Bahn ihre
  Abdeckung, mehrere Bahnen dürfen dieselbe nutzen. Beim Laden prüft das Programm jede Abdeckung und nennt einen
  Fehler mit Datei, Zeile und Feld, etwa ein Loch außerhalb seines Umrisses oder einen Ring, der sich kreuzt.
- Abdeckungen werden gedruckt. Auf dem Blatt einer Bahn mit Abdeckung fehlt die Karte in der abgedeckten Fläche;
  außerhalb des Umrisses und in den Fenstern ist sie zu sehen, und überlappende Fenster ergeben ein Fenster.
  Bahnaufdruck, Beschreibungskasten, Blattelemente und Fußzeile bleiben ganz sichtbar, auch die Strecken zwischen
  den Fenstern. Ohne eigene Abdeckung gelten die Abdeckflächen (White-out) aus Purple Pen, jede für sich, auch wenn
  sie sich überlappen. Ein Blatt wendet höchstens 1000 Abdeckungen an; hat eine Bahn mehr, fehlen die übrigen, und
  `check` warnt. Blätter ohne Abdeckung bleiben Byte für Byte gleich.
- `masks window` schreibt eine Abdeckung mit runden Fenstern um die Posten einer Bahn (ADR 0047). Der Radius gilt
  in Millimetern auf dem Papier, Vorgabe 15 mm; `--radius-for` gibt einzelnen Posten einen eigenen, `--controls`
  wählt Posten nach Code oder Nummer aus, und `--assign` druckt die Bahn damit. Start und Ziel bekommen ebenfalls
  ein Fenster, außer mit `--no-start` oder `--no-finish`. Die Ausgabe und der Kommentar in der Projektdatei nennen
  Start und Ziel beim Namen, nicht mit den Codes `STA1` und `FIN1`. Die Abdeckung behält die Fenster in Karten-mm;
  nach einem neuen Druckmaßstab ruft man den Befehl noch einmal auf.
- `masks corridor` macht aus einer Linie, die Sie mit `--points` vorgeben, einen Korridor mit der Breite aus
  `--width` (Vorgabe 10 mm auf dem Papier). Einen automatischen Korridor gibt es nicht. Einen Knick, der für die
  Breite zu scharf ist, oder eine Linie, die sich kreuzt, lehnt der Befehl ab und nennt die Stelle, bei einer
  Kreuzung den Punkt, an dem sich die Ränder schneiden.
- Beide Befehle hängen die Tabelle als Text an die Projektdatei an, mit einem Kommentar, wie sie entstand; alles
  davor bleibt unverändert. Eine vorhandene Abdeckung ändern sie nie. Schreibt die Datei ihre Zuordnungen als
  `assignments = [...]`, bricht `--assign` mit Exit-Code 2 ab, und die Datei bleibt, wie sie war.
- `check` prüft Bahnblätter mit Abdeckung (ADR 0046). Es warnt, wenn ein Posten, der Start oder das Ziel dort
  liegt, wo die Abdeckung die Karte verbirgt, und zählt je Art, was vom Bahnaufdruck dort liegt: Pflichtstrecken,
  Querungsstellen, verbotene Strecken, Sperrgebietsgrenzen, Sperr- und Gefahrengebiete, Texte. Gedruckt wird der
  Aufdruck trotzdem. Es warnt auch, wenn eine Abdeckung den ganzen Kartenausschnitt verbirgt, und sagt zur
  Information, wenn sie im Ausschnitt nichts verbirgt oder keine Bahn sie nutzt; Abdeckflächen aus Purple Pen, die
  nichts verbergen, stehen in einer Zeile je Bahn. Es warnt, wenn ein Blattelement oder die Fußzeile einen Teil
  eines Fensters abdeckt. Nennt die Projektdatei eine Abdeckfläche mit ihrer Nummer (`whiteout-<n>`), sagt `check`,
  wo diese Fläche liegt, denn die Nummer folgt der Reihenfolge in der Bahndatei und kann nach einer Änderung in
  Purple Pen eine andere Fläche meinen. Erreicht die Prüfung ihre Grenze, sagt `check`, dass es nur einen Teil
  geprüft hat.
- Zwei Beispiele: `luebeck-training-window` (Fenster-OL mit acht Posten) und `luebeck-training-corridor`
  (Korridor-OL entlang dreier Straßen der Lübecker Altstadt). Das Handbuch hat ein Kapitel 11 über Abdeckungen.

### Geändert

- Der Hinweis auf Abdeckflächen in der Bahndatei beginnt jetzt mit „Zur Information:“ und zählt nicht mehr für den
  Exit-Code von `check`, denn die Abdeckflächen werden gedruckt.
- Das Programm liest eine Projektdatei von höchstens 16 MB. Eine größere lehnt es ab, bevor es sie liest; eine
  Datei innerhalb der Grenzen für Abdeckungen braucht höchstens etwa 4 MB.
- Die letzte Zeile von `check` zählt in der richtigen Zahl: „Mit Hinweisen: 1 von 1 Bahn, 0 von 1 Layoutblatt.“

## [0.4.0] - 2026-11-10

### Geändert

- Programmtexte, Regelprofile und das Schreiben von Dateien kommen jetzt aus freemapper-core
  (`freemapper-text`, `freemapper-rules`, `freemapper-fs`; ADR 0042). Die gedruckten Blätter und alle Ausgaben
  bleiben gleich, die Beispiel-PDFs sind Byte für Byte dieselben.
- Auch Kartenleser, Bahndateien, Einpassung der Bahnen und die Lage der Postennummern kommen jetzt aus
  freemapper-core (`freemapper-omap`, `freemapper-course`, alle Crates in Version v0.3.0; ADR 0043). Das ist
  eine interne Änderung. Für Nutzer ändert sich nichts, die Beispiel-PDFs sind Byte für Byte dieselben.
- Eine Projektdatei, die ein Link (symbolischer Link) ist, ersetzt `numbers accept` beim Schreiben durch eine
  normale Datei. Bisher schrieb es durch den Link in die Zieldatei. Die Datei, auf die er zeigte, behält ihren
  Inhalt; die Rechte der Projektdatei bleiben erhalten (ADR 0041).
- `export` und auch `init` lehnen einen Ordner `out` oder ein `--out-dir` im Projekt ab, der ein Link aus dem
  Projektordner hinaus ist. Das Programm schreibt nichts dorthin und meldet: „…: Ein Link führt aus dem
  Projektordner hinaus, deshalb wird dort nichts geschrieben; den Link durch einen echten Ordner ersetzen oder
  den Zielordner mit --out-dir angeben“. Ein `--out-dir` auf einen Ordner außerhalb des Projekts, auch auf einem
  anderen Laufwerk, geht weiter.
- Die Teildatei beim Schreiben eines PDFs heißt jetzt `<Name>.pdf.<Prozess-ID>.<Zähler>.part` statt
  `<Name>.pdf.part`. Zwei Läufe im selben Ordner teilen sich keine Teildatei mehr. `export` löscht Teildateien im
  `out`-Ordner des Projekts, die älter als eine Stunde sind.
- Ein fehlender `--out-dir` wird wie bisher gemeldet (der Ordner muss vorher existieren).
- Die Karten in den Tests und in allen vier Beispielen stammen jetzt aus freemapper 0.8.0 (Commit `a2b41b4`). Sie
  liegen auf der Grundfläche der Sprintkarte, und Parks sind gelb. Die PDFs und Vorschaubilder der Beispiele sind
  neu erzeugt und zeigen beides. freemapper zeichnet Wege aus festem Kies nicht mehr als Wege der Karte, deshalb
  stehen sechs Posten an neuen Stellen: Posten 36 der Lübecker Bahn A an einer Gebäudeecke (die Bahn ist jetzt
  2,5 km lang statt 2,6 km) und fünf Posten des Trainings im Viktoriapark an Gebäudeecken und an einer Ecke der
  offenen Fläche. Die Kandidaten von freemapper, darunter Postenstandorte und unerreichbare Durchgänge, liegen in
  einer eigenen Vorlage und kommen nicht aufs Blatt. Ein neuer Test prüft das.

### Hinzugefügt

- Die Grundfläche neuerer Sprintkarten von freemapper: eine Fläche in der Farbe „belaufbare Fläche“ im Kartenteil
  `base` unter der ganzen Karte. freemapper-print druckt sie immer mit, beschnitten am Kartenausschnitt. Für die
  Mitte des Kartenausschnitts, den Überstand, die ergänzten Nordlinien und die Lage der Postennummern zählt sie
  nicht, denn sie reicht über die Karte hinaus. `hide_parts = ["base"]` lehnt das Programm ab, mit einer Meldung
  auf Deutsch oder Englisch (ADR 0044). Solche Karten farbig drucken: In Graustufen ist das helle Braun kaum von
  Papierweiß und befestigten Flächen zu unterscheiden.

## [0.3.0] - 2026-11-09

### Hinzugefügt

- Druckregeln als Regelprofil im Format von freemapper-courseplan (ADR 0031). Das eingebettete Profil `iof-print`
  enthält die Tabelle der Symbolgrößen je Maßstab, den Abstand der Nordlinien und die vorgeschlagene Äquidistanz,
  dazu für den Bahnaufdruck die Größen der Bahnsymbole aus ISSprOM 2019-2 und ISOM 2017-2, das Violett 35/85/0/0
  und die Kästchengröße der Postenbeschreibung. Jeder Wert nennt seine Quelle. Die Projektdatei kann in `[print]`
  ein anderes Profil (`rule_profile`) und Aufsätze (`rule_overlays`) nennen; ein unbekannter Name ist ein Fehler
  mit Zeile und Spalte. Die gedruckten Blätter ändern sich nicht.
- Bahnen aus Purple Pen und IOF-XML 3.0 (ADR 0033). Das Programm liest `.ppen`-Dateien (Posten, Bahnen, Knickpunkte
  und Lücken der Strecken, Kreislücken je Maßstab, Beschreibungen, Sperrgebiete, verbotene Strecken,
  Pflichtstrecken, Lage der Nummern, Druckmaßstäbe) und IOF-XML 3.0 `CourseData` (Posten, Bahnen, Positionen, Lage
  der Nummern, Länge und Anstieg). IOF-XML kennt keine Beschreibungen, Sonderobjekte, Knickpunkte und
  Druckmaßstäbe, seine Blätter zeigen deshalb nur Posten, Strecken und Nummern. Der Leser wird nach der Dateiendung
  gewählt. Was das Programm noch nicht drucken kann, lässt es weg und meldet es: Bahnen mit Varianten (Gabelungen
  und Schleifen) oder alternativen Posten und unbekannte Elemente. Das White-out aus Purple Pen wird gelesen und
  gemeldet, aber nicht gedruckt; es wartet auf die Abdeckungen (M4).
- Eine Bahn muss zur Karte passen (ADR 0032). Eine Purple-Pen-Datei liest das Programm mit der y-Achse nach oben,
  wie Purple Pen sie schreibt; passt sie so nicht, ist das ein Fehler, gespiegelt gedruckt wird nie. Bei IOF-XML
  probiert es beide Lesarten der y-Achse und nimmt die, bei der alle Posten auf der Karte liegen. Stehen in der
  Datei Breite und Länge und ist die Karte in UTM georeferenziert, entscheiden sie. Passen beide und entscheidet
  nichts, nimmt es „oben“ an und warnt, bis `course_y_axis` die Achse bestätigt. Ein `course_y_axis = "down"` bei
  einer Purple-Pen-Datei gibt eine Warnung. Ein Kartenmaßstab in der Bahndatei muss dem der Karte entsprechen. Ein
  Posten, der mehr als 20 m von dem Ort entfernt liegt, den seine Breite und Länge angeben, hält die Einpassung an.
  Jeder Fehlschlag ist ein Fehler, der sagt, was zu prüfen ist; aus einer Bahn, die nicht passt, wird nichts
  gedruckt.
- Der Bahnaufdruck (ADR 0034). Das Programm zeichnet Start, Posten, Strecken, Ziel, Sperrgebiete, verbotene
  Strecken, Pflichtstrecken, Querungsstellen, Kartenwechsel, Texte und Nummern im Violett der Bahn, in zwei
  Schichten. Das untere Violett liegt unter Schwarz, Braun und Blau 100 %, das obere über der ganzen Karte. Beide
  werden im Mischmodus `Multiply` gemalt. Die Größen kommen aus dem Regelprofil und haben die Größe, die die Norm
  für den Druckmaßstab vorgibt, den Bahnfaktor: Eine Waldkarte in 1:10000 bekommt Postenkreise von 7,5 mm, in
  1:15000 von 5,0 mm, gleich in welchem Maßstab die Kartendatei gezeichnet ist. Eine verbotene Strecke ist eine
  Reihe von Kreuzen, wie ISOM 2017-2 das Symbol 711 zeichnet.
- Die Projektdatei kann Bahnen einbinden. `[sources] courses` nennt die Bahndatei (`.ppen` oder IOF-XML, relativ
  zur Projektdatei); sie wird bei jeder Prüfung und jedem Export neu gelesen. `course_y_axis` („up“ oder „down“)
  legt die y-Achse der Datei fest (ein Purple-Pen-Projekt braucht das nicht), `course_georef_check = false`
  schaltet die Prüfung mit Breite und Länge ab. `[[assignments]]` ordnet einer Bahn ein Layout zu, ohne Zuordnung
  gilt das erste Layout. `[[numbers]]` korrigiert die Lage einer Postennummer je Layout oder je Bahn. Gibt es eine
  Bahn oder einen Posten der Projektdatei in der Bahndatei nicht mehr, bleibt der Eintrag stehen und `check` meldet
  ihn; die übrigen Bahnen werden trotzdem gelesen.
- Ein Blatt je Bahn. Hat das Projekt eine Bahndatei, schreibt `export` je Bahn ein PDF auf dem Layout, das ihre
  Zuordnung nennt, mit dem Bahnaufdruck in Violett. Die Datei heißt wie die Bahn; Zeichen, die in keinem Dateinamen
  stehen dürfen, werden zu `-`, und Namen, die sich nur in Groß- und Kleinschreibung unterscheiden, bekommen `
  (2)`. Ohne `centre_map_mm` wird der Kartenausschnitt auf die Bahn zentriert. `--course <NAME>` (mehrfach möglich)
  exportiert nur diese Bahnen. `--single-file` schreibt alle Bahnen in ein PDF, „<Veranstaltung> - alle Bahnen.pdf“
  auf deutschen Blättern, eine Seite je Bahn in ihrem Papierformat. Dass die Karte über den Kartenausschnitt
  hinausreicht, ist auf einem Bahnblatt erwartet und nur eine Information. `--layout` exportiert weiter ein Layout
  ohne Bahnen. Texte können `{course}`, `{length_km}`, `{climb_m}` und `{controls}` nutzen. `check` prüft jede Bahn
  und meldet Posten außerhalb des Kartenausschnitts, danach die Layoutblätter, die `export --layout` schreibt.
  Projekte ohne Bahndatei exportieren wie bisher (ADR 0035).
- Die Postenbeschreibung auf Bahnblättern. Ein Layout-Element vom Typ `control_descriptions` zeichnet die
  IOF-Postenbeschreibung der Bahn aus einer `.ppen`-Datei: Veranstaltung, Bahn mit Länge und Steigung, Start, je
  Posten eine Zeile mit Nummer, Code und Symbolen, Zeilen für ausgeflaggte Strecken und Kartenwechsel mit ihrer
  Länge, und das Ziel. Der Zweittitel einer Bahn aus Purple Pen bekommt eine eigene Zeile, das Wenden der Karte
  seine Zeile 15.6, und Score-Bahnen listen ihre Posten wie Purple Pen nach Code. Symbole und Linienstärken folgen
  Purple Pen. Ein Kästchen ist 6 mm groß, `cell_mm` stellt 4 bis 10 mm ein, und die Größe bleibt bei jedem
  Druckmaßstab gleich. Die Beschreibung hängt wie jedes Element an ihrem Anker und liegt auf weißem Grund. Bahnen
  aus IOF-XML haben keine Beschreibungen, ihre Blätter bleiben ohne, und `check` sagt das zur Information. `check`
  warnt, wenn die Beschreibung über den Blattrand reichen würde (das Blatt lässt sie dann weg), wenn kein Posten
  der Bahn eine Beschreibung hat und wenn die Bahndatei ein Symbol nutzt, das der Beschreibungsstandard nicht kennt
  (sein Kästchen bleibt leer). Auf jedem Bahnblatt warnt `check` außerdem, wenn ein Blattelement einen Posten, den
  Start oder das Ziel verdeckt (ADR 0037).
- Postennummern auf Bahnblättern. Eine Nummer steht, wo die Bahndatei sie hinsetzt: bei Purple Pen die Lage je
  Bahn, umgerechnet mit Druckmaßstab und Größenanpassung der Bahn, bei IOF-XML `MapTextPosition`. Eine Korrektur in
  `[[numbers]]` für das Layout oder für die Bahn geht vor; ihr Abstand `gap_mm` liegt über 0 und höchstens bei 10
  mm. Hat die Datei keine Lage, setzt freemapper-print die Nummer selbst: hinter den Posten, in Verlängerung der
  hereinführenden Strecke, und nicht auf Kreise, Strecken, andere Nummern, Blattelemente sowie Punkt- und
  Liniensymbole der Karte. `check` prüft jede Nummer. Liegt sie auf dem Bahnaufdruck, einem Blattelement, über dem
  Rand des Kartenausschnitts oder auf einem Punkt- oder Liniensymbol der Karte, nennt die Warnung, was sie
  verdeckt, Kartensymbole mit ihrem Code, und schlägt Richtung und Abstand vor. Gibt es keinen freien Platz, sagt
  sie das und schlägt den am wenigsten verdeckten vor. Gedruckt wird die Nummer trotzdem an ihrer Stelle,
  verschoben wird nichts. Das Regelprofil legt mit der Regel `number_gap` 0,5 bis 5 mm Abstand fest, wie in
  freemapper-courseplan auf 0,01 mm gerundet; `check` warnt bei Abständen außerhalb. Die Suche nach Plätzen hat
  eine Grenze je Blatt; erreicht ein Blatt sie, sagt es das, und seine übrigen Nummern bleiben ohne Suche. Hat die
  Bahndatei eine Lage geändert, über der eine Korrektur mit `base_seen` steht, meldet `check` das. Bewertung und
  Suche sitzen in einem eigenen Modul, das freemapper-courseplan übernehmen wird (ADR 0038).
- `init --courses <DATEI>` legt ein Projekt aus einer Bahndatei an. Es liest die Datei zuerst und passt sie an die
  Karte an, eine Datei, die nicht zur Karte passt, stoppt `init` also vor dem Schreiben. Aus einer `.ppen`
  entstehen ein Layout je Druckmaßstab der Datei, eine Zuordnung für jede Bahn, ein Beschreibungskasten in der
  oberen rechten Ecke des Kartenausschnitts und `map_frame.crop = true`; eine Bahn ohne Druckmaßstab bekommt den
  Kartenmaßstab. Aus IOF-XML entsteht ein Layout im Kartenmaßstab ohne Beschreibungskasten. Jede Layout-ID nennt
  ihren Druckmaßstab, etwa `a4-4000`. Der Titelblock beginnt mit `{event} · {course}`, so nennt jedes Bahnblatt
  seine Bahn, auch eines aus IOF-XML ohne Beschreibungskasten. `init` sagt, woher jeder Wert stammt.
- `numbers accept <PROJEKT> --course <NAME> --control <CODE> (--layout-wide | --sheet)` trägt eine Nummernkorrektur
  in die Projektdatei ein. Ohne `--direction` und `--gap` nimmt es den Vorschlag, den `check` zeigt. Es hängt eine
  Tabelle `[[numbers]]` an und lässt alles davor unverändert, auch die Kommentare, und lädt die Datei danach neu;
  schlägt das fehl, stellt es den alten Inhalt wieder her. Ein Link auf die Projektdatei bleibt ein Link, die Datei
  behält Rechte und Zeilenenden. Eine Korrektur für denselben Posten und Geltungsbereich lehnt es ab.
  `--layout-wide` übernimmt den Vorschlag nur, wenn er auf jeder Bahn des Layouts frei ist, die die Nummer druckt
  (ADR 0025, ADR 0038).
- Beispiel `examples/luebeck-competition-courses`: der Lübecker Sprint mit drei Bahnen aus einer von Hand
  geschriebenen Purple-Pen-Datei, A und B auf A4 in 1:4000, C auf A3 in 1:3000, mit Postenbeschreibung,
  Sperrgebiet, verbotener Querung, markierter Strecke zum Ziel und einer mit `numbers accept` versetzten Nummer.
  Der Ordner `iof/` druckt dieselben Bahnen aus IOF-XML 3.0, ohne Beschreibung. Der Start steht auf der Straße im
  Westen der Altstadt.
- Beispiel `examples/berlin-viktoriapark-training`: ein Vereinstraining von 1,7 km auf der Viktoriapark-Karte von
  freemapper (Version 0.6.0), eine Bahn aus Purple Pen auf A4 in 1:4000 mit Postenbeschreibung.
- Handbuch-Kapitel 8 „Bahnen“ und die Hinweise und Fehler zu Bahnen in Kapitel 10, auf Deutsch und Englisch. Die
  READMEs nennen, was M3 bringt.

### Behoben

- Erzeugte Nordlinien ohne Nordlinien-Symbol in der Karte (die schlichten schwarzen Linien von 0,14 mm) wuchsen mit
  dem Symbolfaktor und wurden deshalb auf einer Karte, die in einem vergrößerten Maßstab gezeichnet ist, zu dünn
  gedruckt. Sie haben jetzt die Größe, die die Norm für den Druckmaßstab vorgibt, wie die Bahnsymbole (ADR 0018).

## [0.2.0] - 2026-11-09

### Hinzugefügt

- Eine Projektdatei je Veranstaltung, `freemapper-print.toml`, mit drei Befehlen. `init` legt sie für eine
  Karte an: ein Layout im Maßstab der Karte auf A4 oder A3 (das erste, auf dem die Karte ohne Hinweise Platz
  hat), einen Titelblock, eine Kontrollstrecke und einen Vorschlag für die Äquidistanz zum Bestätigen (2 m für
  Sprint-, 5 m für Waldkarten); es sagt, woher die Kartenart kommt. `check`
  zeichnet jedes Layout, ohne etwas zu schreiben, listet die Hinweise und endet mit Exit-Code 1, wenn es welche
  gibt. Zeilen, die nur informieren (ergänzte Nordlinien, gewollter Beschnitt), beginnen mit „Zur Information:“
  und zählen nicht. `export` schreibt je Layout ein PDF, benannt nach der Layout-ID, in den Ordner `out` oder nach
  `--out-dir`; `--layout` wählt einzelne Layouts. Ein Tippfehler in der Projektdatei ist ein Fehler mit Zeile
  und Spalte und wird nicht still übergangen, ebenso ein Wert außerhalb seines Bereichs (etwa eine Schrift über
  200 pt oder ein Passepartout von halber Papierbreite).
- Layouts: beliebig viele je Veranstaltung, jedes mit Papier (A4, A3), Ausrichtung, Druckmaßstab, Passepartout,
  Rahmenlinie und auf Wunsch einem Kartenpunkt in der Mitte des Kartenausschnitts, so angegeben, wie die
  Statusleiste von OOM ihn zeigt. Mit `map_frame.crop = true` beschneidet ein Layout die Karte mit Absicht: Der
  Überstand ist dann nur ein Hinweis, und `check` geht durch. Ein Layout kann Kartenteile und gemeinsame
  Blattelemente ausblenden und eigene Elemente haben.
- Blattelemente, jedes an einer von neun Stellen des Blatts oder des Kartenausschnitts verankert: Titelblock und
  Texte mit Platzhaltern (`{event}`, `{date}`, `{organiser}`, `{print_scale}`, `{map_scale}`,
  `{contour_interval}`, `{layout}`), Logos und eine Kontrollstrecke. Fehlt auf einem Blatt der Maßstab oder
  die Äquidistanz, gibt es einen Hinweis, denn die IOF verlangt beide; ebenso bei einem Layout ohne
  Kontrollstrecke.
- Fußzeile auf jedem Blatt: die Quellenangaben der Karte (oder aus `print.copyright`), eine je Zeile, und
  darunter die Namensnennung „Erstellt mit freemapper-print“ mit der Adresse des Projekts. Die Namensnennung
  lässt sich nicht abschalten: Ein Element `credit_line` verschiebt sie nur, wenn es mindestens 5 pt groß ist und
  ganz auf dem Blatt liegt, und sie liegt auf weißem Kasten über allem anderen. Auch die ganze Fußzeile steht auf
  weißem Kasten, ein dunkles Element darunter kann sie nicht verdecken. Sie steht unter dem Kartenausschnitt,
  wenn sie dort ganz Platz hat, sonst in der Karte, und `check` meldet das und jedes Element, das sie abdeckt,
  und nennt, was die Fußzeile enthält. Höchstens sechs Quellenzeilen erscheinen, eine zu lange wird gekürzt und
  gemeldet.
- Logos als PNG, JPEG oder SVG, so breit wie `width_mm`. PNG und JPEG behalten ihre Transparenz. Ein SVG wird
  in CMYK gedruckt und bleibt in jeder Größe scharf; Verläufe erscheinen in ihrer ersten Farbe, Transparenz
  deckend, und das Programm meldet jede Vereinfachung. Zum Schutz vor Dateien, die Minuten rechnen oder
  Gigabyte Speicher verlangen, nimmt das Programm nur einfache SVGs an: Formen, Verläufe, `use` und einfache
  Beschneidungspfade. Ein Logo mit Text, Masken, Filtern, Mustern, eingebetteten Bildern oder Stilvorlagen, mit
  mehrdeutigen Attributen oder einer aufwendigen DTD wird ausgelassen, und der Hinweis rät, es als einfaches SVG
  zu exportieren. Ebenso eine fehlende, kaputte oder zu große Datei (über 10 MB, 25 Megapixel oder 20 000
  Pfadsegmente). Der Rest des Blatts erscheint trotzdem. Jede Logodatei wird je `check` oder `export` einmal
  dekodiert und je PDF einmal eingebettet; ein Blatt trägt höchstens 50 Megapixel an Logos und 1 000 000
  Einheiten SVG-Arbeit.
- Kontrollstrecke: ein Balken in runder Länge (5 m bis 1000 m, höchstens 50 mm im Druck), beschriftet etwa
  „200 m = 50 mm“. Am Ausdruck lässt sich nachmessen, ob der Drucker skaliert hat.
- Nordlinien für Karten ohne welche: Hat die Karte kein Symbol 601 und das Layout `north_lines = "auto"`,
  ergänzt das Programm senkrechte Linien im Bodenabstand der Kartenart (Sprint 120 m, Wald 300 m, Schulhof
  37,5 m, noch ungeprüft), mit dem Symbol 601 der Karte, sodass sie wie gezeichnete unter Mauern und Zäunen
  liegen. Lücken an kleinen Objekten setzt weiter der Kartograf in OOM. Ohne Nordlinien-Symbol gibt es schwarze
  Linien von 0,14 mm und einen Hinweis.
- Meldungen und Hilfe auf Deutsch und Englisch. Die Sprache kommt aus `--lang de|en`, sonst aus `FREEMAPPER_LANG`
  und der Spracheinstellung des Systems. Auch die Hinweise zu Logos kommen in der Programmsprache.
  Fehlermeldungen zur Projektdatei, Einzelheiten vom System oder einem Bilddecoder in einem Hinweis (etwa der
  Name eines SVG-Elements) und die Überschriften der Hilfe bleiben vorerst Englisch. Die Sprache auf dem Blatt
  (Datum, Dezimalzeichen, Namensnennung) stellt `event.lang` ein.
- Sicheres Schreiben: Vor jedem PDF prüft das Programm, ob die Größe des PDFs und 50 MB Reserve frei sind. Das
  PDF entsteht als `.part`-Datei und bekommt seinen Namen erst, wenn es vollständig geschrieben ist. Ein voller
  Datenträger hinterlässt kein halbes PDF, und die Meldung nennt den nötigen und den freien Platz. Auch ein
  anderer Fehler oder ein Absturz beim Schreiben lässt keine `.part`-Datei zurück.
- Beispiel `examples/luebeck-competition-layouts`: ein Stadtsprint mit einem A4-Blatt in 1:4000 für die
  älteren Klassen und einem A3-Blatt in 1:3000 für die jüngsten, mit Titelblock, zwei erfundenen Logos,
  Kontrollstrecke und Fußzeile, gebaut nur mit `init`, `check` und `export`.

### Geändert

- `render` setzt die Fußzeile nun auch auf sein PDF: die Quellenangaben aus den Kartennotizen und die
  Namensnennung „Erstellt mit freemapper-print“, in der Programmsprache, auf einem weißen Kasten unten links.
  So trägt eine Karte aus OpenStreetMap-Daten die Quellenangabe, die ihre Lizenz verlangt. Die Karte selbst
  verschiebt sich nicht; die PDFs von `luebeck-scales` sind neu erzeugt.
- Die Lübecker Karte in den Tests und im Beispiel `luebeck-scales` stammt jetzt aus freemapper 0.5.0. Sie hat
  die IOF-Farben nach Rev. 4 (etwa Braun 25/75/100/0 statt 0/56/100/18) und Gebäude in Schwarz 50 % statt 60 %.
  Ihre Nordlinien liegen nun im Kartenteil „default part“; „peripheral information“ enthält nur noch den
  Informationsblock. Die PDFs von `luebeck-scales` sind neu erzeugt, Maße und Überstand (4,0 mm auf A4) sind
  gleich geblieben.

### Behoben

- Eine Fehlermeldung wiederholt die Meldung des Systems nicht mehr, wie in „No such file or directory (os
  error 2): No such file or directory (os error 2)“.
- Der PDF-Schreiber lehnt eine Seite mit einer unendlichen oder ungültigen Zahl ab, statt ein ungültiges PDF zu
  schreiben.

## [0.1.0] - 2026-11-08

### Hinzugefügt

- Projektgerüst nach dem Vorbild von freemapper: Rust-Workspace mit Bibliothek und Programm `freemapper-print`
  (bisher nur `--version` und `--help`), CI für Linux, macOS und Windows, Release-Workflow.
- Design, Glossar und Architekturentscheidungen.
- `freemapper-print render <Karte> --out <PDF>` druckt eine OOM-Karte als PDF im exakten Maßstab. Papier (A4,
  A3), Ausrichtung und Druckmaßstab sind wählbar, `--kind` gibt die Kartenart vor, `--show-sheet-objects`
  druckt den Informationsblock von freemapper mit. Die Nordlinien gehören zur Karte und stehen immer im PDF.
  Das Programm meldet, wie viele Millimeter der Karte nicht auf die Seite passen, außerdem nicht gezeichnete,
  vereinfachte oder abgeschnittene Objekte, ersetzte Schriften und fehlende Zeichen. Zum Schluss erinnert es
  ans Drucken in Originalgröße. Steuerzeichen aus der Kartendatei gibt das Programm nur maskiert aus,
  Fehlermeldungen eingeschlossen.
- Die Karte aus OOM (`.omap`) wird gelesen, mit allen Kartenteilen.
  Hintergrundbilder (Vorlagen) bleiben unberücksichtigt.
- Flächenmuster, spitze Linienenden, Strichpunktsymbole, Textrahmen und gedrehter Text werden wie in OOM
  gezeichnet. Kartentexte stehen in der eingebetteten Schrift Arimo, auch mit Umlauten und anderen
  Unicode-Zeichen.
- Die Symbolgrößen folgen den IOF-Normen. Bei einem größeren Druckmaßstab wächst alles im selben Verhältnis:
  eine Sprintkarte in 1:3000 auf 133 %, eine Waldkarte in 1:10000 auf 150 %, in 1:7500 auf 200 % und in 1:5000
  auf 300 %. Einen kleineren Maßstab als den Basismaßstab (Sprint 1:5000, Wald 1:20000) druckt das Programm
  mit Symbolen in Normgröße und warnt, dass der Druck nicht der Norm entspricht und nur fürs Training taugt.
- Beispiel `examples/luebeck-scales`: dieselbe Sprintkarte in 1:4000 auf A4 und in 1:3000 auf A3, mit
  Anleitung zum Nachmessen.
- Ein Test vergleicht die Ausgabe mit dem PDF-Export von OOM.
- Die Release-Archive enthalten die Lizenz der Schrift Arimo als `FONT-LICENSE.txt`.
- Texte in einem Textfeld brechen wie in OOM an der Feldbreite um und richten sich nach den Feldkanten aus.
  Der Absatzabstand der Textsignatur gilt nach jedem Absatz.
- Der Überstand misst, was tatsächlich gedruckt würde, also mit Linienbreiten, Punktsymbolen und Texten. Die
  Seite wird auch danach zentriert.
- Kaputte oder überladene Kartendateien halten das Programm nicht mehr auf: Zu tief verschachteltes XML ist
  ein Fehler, und eine Seite hat ein Zeichenlimit. Das Programm meldet Objekte, die es deshalb nicht oder nur
  zum Teil zeichnet, außerdem Objekte unbekannter Art, verworfene Flächenmuster und eine kaputte
  `freemapper.toml`. Das Limit zählt jeden Punkt, den eine Seite behält, und jeden Umriss, den das PDF
  schreibt. Die schlimmste gemessene präparierte Datei, 500 000 kurze Linien in 134 KB, brauchte etwa 200 MB
  Speicher.
- Eine Textfeldgröße oder Drehung, die keine endliche Zahl ist, und eine negative Textfeldgröße sind
  Lesefehler. Alte Textfelder, deren Koordinaten als `<coord>`-Elemente gespeichert sind, behalten ihr Feld.
