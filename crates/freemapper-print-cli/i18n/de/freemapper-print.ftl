# Programmtexte von freemapper-print, Deutsch (ADR 0024).
# Die Variablennamen sind in jeder Sprache gleich. Texte aus der Bibliothek, vom Betriebssystem
# und aus der Kartendatei kommen in $error, $names und $chars an und bleiben unverändert.

## Format

# Das Zeichen zwischen ganzen und Nachkommastellen.
decimal-separator = ,

## Hilfe der Befehlszeile (clap)

cli-about = Druckt fertige Orientierungslaufkarten als PDF im exakten Maßstab
help-lang = Sprache der Programmtexte: de oder en. Ohne Angabe entscheiden FREEMAPPER_LANG, dann LC_ALL, LC_MESSAGES und LANG.
render-about = Schreibt eine Karte als PDF in einem exakten Druckmaßstab.
render-after-size = Im PDF entspricht jeder Millimeter auf dem Papier genau der Kartenstrecke, die der Druckmaßstab vorgibt. In Originalgröße drucken.
render-after-exit-codes = Exit-Codes: 0 bei Erfolg, 1, wenn die Karte nicht gelesen oder gedruckt werden kann, 2, wenn die Befehlszeile falsch ist.
help-map = Die Kartendatei: eine Karte aus OpenOrienteering Mapper (.omap) oder eine OCAD-Datei (.ocd, ab OCAD 12).
help-out = Zu schreibende PDF-Datei. Eine vorhandene Datei wird überschrieben; ihr Ordner muss existieren.
help-scale = Nenner des Druckmaßstabs, z. B. 4000 für 1:4000. Ohne Angabe gilt der Maßstab der Karte.
help-paper = Blattformat.
help-orientation = Ausrichtung der Seite: portrait (Hochformat) oder landscape (Querformat). Auto wählt die Ausrichtung, in der weniger von der Karte fehlt.
help-kind = Kartenart. Nur nötig, wenn das Programm sie weder aus freemapper.toml noch aus der Kartendatei erkennt.
help-view = Lässt eine Klasse von Symbolen weg, für das Training: no-paths, brown-only, no-north-lines, no:<Code>,… oder only:<Code>,…. Informationsblock und Namensnennung bleiben. Mit mehreren --view kombinieren.
help-view-export = Lässt eine Klasse von Symbolen weg, wie render --view, auf jedem Blatt. Ohne --out-dir landen die PDFs in out/<Ansicht>, damit sie die vollständigen Blätter nie ersetzen.
help-show-sheet-objects = Zeichnet auch den Informationsblock von freemapper: Titel, Maßstab, Maßstabsleiste und Namensnennung. Er skaliert mit der Karte, bei einem anderen Druckmaßstab kann sein Maßstabstext deshalb falsch sein.
init-about = Legt die Projektdatei einer Veranstaltung für eine Karte an.
init-after-content = Mit --update muss die Projektdatei schon existieren; der Befehl trägt ein, was die Bahndatei Neues hat, und schreibt seinen Bericht auf stdout. Ohne --update: Die neue Datei hat ein Layout im Kartenmaßstab, auf A4 oder sonst A3, je nachdem, wo die Karte ohne Hinweise Platz findet, einen Titelblock, eine Kontrollstrecke und einen Vorschlag für die Äquidistanz, den Sie prüfen und bestätigen. Die Kartenart kommt aus --kind, aus der freemapper.toml neben der Karte oder aus der Kartendatei.
init-after-exit-codes = Exit-Codes: 0 bei Erfolg, 1, wenn die Karte nicht gelesen werden kann, die Kartenart unbekannt ist oder die Projektdatei schon existiert (mit --update: wenn sich das Projekt oder seine Bahndatei nicht laden oder schreiben lässt), 2, wenn die Befehlszeile falsch ist oder --update eine andere Bahndatei nennt als die des Projekts.
help-init-folder = Ordner für die neue freemapper-print.toml. Fehlt er, wird er angelegt. Mit --update: der Projektordner oder die Projektdatei.
help-init-map = Die Kartendatei: eine Karte aus OpenOrienteering Mapper (.omap) oder eine OCAD-Datei (.ocd, ab OCAD 12). Die Projektdatei speichert ihren Pfad relativ zu sich selbst.
help-init-title = Titel der Veranstaltung auf den Blättern. Ohne Angabe gilt der Dateiname der Karte.
help-init-kind = Kartenart. Nur nötig, wenn keine freemapper.toml neben der Karte sie nennt.
check-about = Zeichnet jedes Layout eines Projekts, mit Bahndatei jede Bahn, ohne eine Datei zu schreiben, und listet die Hinweise auf.
check-after-exit-codes = Exit-Codes: 0, wenn kein Layout und keine Bahn Hinweise hat (Hinweise „Zur Information“ zählen nicht), 1, wenn das Projekt oder seine Bahndatei nicht geladen werden kann oder ein Layout, eine Bahn, die Bahndatei oder das Lesen der Kartendatei Hinweise hat (nur Warnungen, Hinweise „Zur Information“ zählen nicht), 2, wenn die Befehlszeile falsch ist.
help-project = Die Projektdatei freemapper-print.toml oder der Ordner, in dem sie liegt.
export-about = Schreibt je Layout ein PDF, benannt nach der Layout-ID. Mit Bahndatei schreibt es je Bahn ein PDF, benannt nach der Bahn, auf dem Layout, das ihre Zuordnung nennt. Eine Bahn, die in Teilen gedruckt wird, bekommt ein PDF je Teil, und zwei Teile auf Vorder- und Rückseite eines Blatts teilen sich eines.
export-after-exit-codes = Exit-Codes: 0, wenn alle PDFs geschrieben sind, auch mit Hinweisen, 1, wenn das Projekt oder seine Bahndatei nicht geladen werden kann, die Projektdatei eine Variante wählt, die nicht gedruckt werden kann, oder ein PDF nicht gezeichnet oder geschrieben werden kann, 2, wenn die Befehlszeile falsch ist oder ein unbekanntes Layout, eine unbekannte Bahn, einen unbekannten Variantencode oder eine Bahn mit Gabelungen oder Schleifen ohne gewählte Variante nennt.
help-layout = Nur dieses Layout exportieren, ohne Bahnen. Für mehrere wiederholen. Ohne Angabe werden alle Layouts exportiert, bei einem Projekt mit Bahndatei alle Bahnen.
help-course = Nur diese Bahn exportieren. Für mehrere wiederholen. Bei einer Bahn mit Gabelungen oder Schleifen sind das ihre gewählten Varianten, und „<Bahn> <Code>“ exportiert eine Variante. Bei einer Bahn mit Kartenwechseln oder Kartenwenden sind es alle Teile, und „<Bahn>-<n>“ exportiert Teil n. Ohne Angabe werden alle Bahnen der Bahndatei exportiert.
help-variant = Nur diese Varianten der Bahn exportieren, die --course nennt, angegeben durch ihren Code. Braucht genau ein --course; für mehrere Codes wiederholen. Groß- und Kleinschreibung zählt. Die Codes ersetzen für diesen Export die der Projektdatei und der Staffelzuordnung.
help-single-file = Alle Bahnen in ein PDF schreiben, eine Seite je Bahn oder Teil, benannt nach dem Titel der Veranstaltung.
help-out-dir = Ordner für die PDFs. Er muss existieren. Ohne Angabe gilt der Ordner out neben der Projektdatei, der bei Bedarf angelegt wird. Ein PDF gleichen Namens wird überschrieben.
help-check-json = Das Ergebnis als ein JSON-Dokument auf stdout ausgeben, sonst nichts. Der Exit-Code bleibt gleich.
help-export-json = Dateien und Hinweise als ein JSON-Dokument auf stdout ausgeben, sonst nichts. Die PDFs werden weiterhin geschrieben.

## Fehler

error-line = Fehler: { $message }
error-unknown-lang = unbekannte Sprache „{ $lang }“; verfügbar: { $available }
error-read-map = Die Karte { $path } konnte nicht gelesen werden
error-kind-unknown = Die Kartenart lässt sich aus der Datei nicht erkennen; --kind sprint, --kind schoolyard oder --kind forest angeben
error-out-folder-missing = Der Ordner { $path } für das PDF existiert nicht; zuerst anlegen
error-out-is-map = --out zeigt auf die Kartendatei { $path }; einen PDF-Pfad wählen, damit die Karte unversehrt bleibt
error-print = Die Karte konnte nicht gedruckt werden
error-load-project = Das Projekt { $path } konnte nicht geladen werden
error-base-part-hidden = { $path }: Feld `{ $field }`: Der Kartenteil „base“ ist die Grundfläche der Sprintkarte (belaufbare Fläche) und wird immer gedruckt; „base“ aus hide_parts entfernen
error-part-row-zero = { $path }: Feld `{ $field }`: Die Teile einer Bahn zählen ab 1
error-part-row-twice = { $path }: Feld `{ $field }`: Teil { $part } der Bahn „{ $course }“ hat schon eine Zeile
error-part-row-correction-twice = { $path }: Feld `{ $field }`: Teil { $part } der Bahn „{ $course }“ hat schon eine Korrektur für Posten { $control }
error-part-row-split = { $path }: Feld `{ $field }`: split gilt für die ganze Bahn und gehört in ihre Zeile ohne part
error-part-row-variations = { $path }: Feld `{ $field }`: variations gilt für die ganze Bahn und gehört in ihre Zeile ohne part
error-part-row-no-mask-course = { $path }: Feld `{ $field }`: no_mask braucht part. Soll die ganze Bahn ohne diese Abdeckung gedruckt werden, mask weglassen
error-part-row-no-mask-mask = { $path }: Feld `{ $field }`: no_mask = true widerspricht mask; eines von beiden entfernen
error-part-row-layout = { $path }: Feld `{ $field }`: part braucht course; eine Korrektur mit layout gilt für alle Blätter dieses Layouts
error-project-exists = { $path } gibt es schon; init überschreibt die Datei nicht
error-create-folder = Der Ordner { $path } konnte nicht angelegt werden
error-title-control = --title darf keine Zeilenumbrüche, Tabulatoren oder anderen Steuer- oder unsichtbaren Formatzeichen enthalten
error-unknown-layout = Das Projekt hat kein Layout { $id }; vorhanden sind { $known }
error-out-dir-missing = Der Ordner { $path } für die PDFs existiert nicht; zuerst anlegen
error-sheet = Layout { $layout } konnte nicht gezeichnet werden
error-course-sheet = Bahn „{ $course }“ konnte nicht gezeichnet werden
error-courses = Die Bahndatei lässt sich nicht verwenden
error-unknown-course = Die Bahndatei hat keine Bahn „{ $name }“; vorhanden sind { $known }
error-variant-needs-one-course = --variant braucht genau ein --course
error-variant-empty = ein Variantencode ist leer
error-needs-variation = die Bahn „{ $course }“ hat Gabelungen oder Schleifen, deshalb eine ihrer Varianten nennen{ $given ->
        [yes] , etwa „{ $name }“
       *[no] {""}
    }. Ihre ersten Codes sind { $codes }.
error-needs-variation-taken = In Befehlen { $count ->
        [one] meint { $names } eine andere Bahn. Diese Variante lässt sich erst drucken, wenn Sie eine der beiden in Purple Pen umbenennen.
       *[other] meinen { $names } andere Bahnen. Diese Varianten lassen sich erst drucken, wenn Sie sie oder die anderen Bahnen in Purple Pen umbenennen.
    }
error-needs-part = die Bahn „{ $course }“ wird in Teilen gedruckt, deshalb einen davon nennen: { $parts }.
error-needs-part-taken = In Befehlen { $count ->
        [one] meint { $names } eine andere Bahn. Schreiben Sie die Zeilen dieses Teils von Hand in die Projektdatei.
       *[other] meinen { $names } andere Bahnen. Schreiben Sie die Zeilen dieser Teile von Hand in die Projektdatei.
    }
error-variations-plain-course = die Bahn „{ $course }“ hat keine Gabelungen oder Schleifen und damit keine Varianten zum Wählen
error-variations-of-part = „{ $name }“ ist ein Teil der Bahn „{ $course }“. Varianten werden für die ganze Bahn gewählt.
error-variations-part = { $code } nennt einen Teil einer Variante. Von einer gewählten Variante werden alle Teile gedruckt; geben Sie also { $whole } an.
error-variations-too-many = für die Bahn „{ $course }“ sind { $count } Varianten angegeben, in einem Lauf werden aber höchstens { $max } gedruckt
error-variant-plain-course = die Bahn „{ $course }“ hat keine Gabelungen oder Schleifen und damit keine Varianten für --variant
error-variant-refused-course = die Bahn „{ $course }“ hat Gabelungen oder Schleifen, die das Programm nicht lesen kann, deshalb kann keine ihrer Varianten gedruckt werden
error-variant-unknown = die Bahn „{ $course }“ hat keine Variante { $code }; gültige Codes sind unter anderem { $valid }. Groß- und Kleinschreibung zählt.
error-variant-part = --variant nimmt ganze Varianten, und { $code } nennt einen Teil davon. Um nur den Teil „{ $name }“ zu exportieren, nehmen Sie { $option } ohne --variant.{ $hint }
error-variant-sheet = --variant braucht eine Bahn mit Gabelungen oder Schleifen, und „{ $name }“ ist nur ein Teil oder eine Variante. Zum Exportieren nehmen Sie { $option } ohne --variant.{ $hint }
error-variant-sheet-course = Einzelne Varianten der Bahn „{ $course }“ wählen Sie mit { $option } --variant CODE.{ $hint }
error-variant-too-many = --variant verlangt { $count } Varianten der Bahn „{ $course }“, in einem Lauf werden aber höchstens { $max } gedruckt
error-nothing-chosen = die Bahn „{ $course }“ hat { $saturated ->
        [yes] mehr als 18 Trillionen
       *[other] { $count }
    } Varianten, und keine ist gewählt; die ersten Codes sind { $codes }. Gewählt wird mit { $option } --variant CODE oder mit variations = ["…"] in ihrer Zuordnung [[assignments]].{ $hint }
error-variation-choice = { $notes } Es wurde nichts exportiert.
error-no-course-file = --course und --single-file brauchen eine Bahndatei, das Projekt nennt aber keine unter [sources] courses
error-disk-full = nicht genug Speicherplatz für { $path }: Nötig sind { $needed } MB samt 50 MB Reserve, frei sind { $available } MB
error-write-file = { $path } konnte nicht geschrieben werden
error-outside-project = { $path }: Ein Link führt aus dem Projektordner hinaus, deshalb wird dort nichts geschrieben; den Link durch einen echten Ordner ersetzen oder den Zielordner mit --out-dir angeben

## Hinweise und Warnungen nach dem Druck

word-landscape = Querformat
word-portrait = Hochformat
report-summary = { $out } geschrieben: { $paper } { $orientation }, Druckmaßstab 1:{ $print_scale }, Kartenmaßstab 1:{ $map_scale }, Geometriefaktor { $geometry }, Symbolfaktor { $symbol }.
note-sidecar = Hinweis: { $error }. Die Kartenart kommt stattdessen aus der Kartendatei.
warning-non-standard-scale = Warnung: 1:{ $print_scale } ist kein normgerechter Maßstab für { $kind }. Die Karte wird verkleinert, die Symbole behalten ihre Größe im Maßstab 1:{ $base_scale }. Dieser Druck taugt nur fürs Training.
warning-non-standard-scale-enlarged = Warnung: 1:{ $print_scale } ist kein normgerechter Maßstab für { $kind }. Die Norm nennt dafür keine Symbolgröße, daher wachsen die Symbole nach derselben Regel aus ihrer Größe im Maßstab 1:{ $base_scale }. Dieser Druck taugt nur fürs Training.
word-kind-sprint = Sprintkarten
word-kind-schoolyard = Schulhofkarten
word-kind-forest = Waldkarten
overflow-too-wide = { $mm } mm zu breit
overflow-too-tall = { $mm } mm zu hoch
overflow-and = { $first } und { $second }
hint-paper-a3 = Papier im Format A3
hint-other-orientation = die andere Ausrichtung
hint-scale-larger = einen Druckmaßstab mit größerer Zahl
hint-scale-example = einen Druckmaßstab mit größerer Zahl, zum Beispiel 1:{ $next }
hint-scale-example-non-standard = einen Druckmaßstab mit größerer Zahl, zum Beispiel 1:{ $next } (nicht normgerecht, nur fürs Training)
warning-overflow = Warnung: Die Karte passt nicht auf die Seite. Sie ist { $cut } für den bedruckbaren Bereich. Versuchen Sie { $hints } oder { $last }.
warning-overflow-single = Warnung: Die Karte passt nicht auf die Seite. Sie ist { $cut } für den bedruckbaren Bereich. Versuchen Sie { $last }.
note-skipped = Hinweis: { $count ->
        [one] 1 Objekt wird
       *[other] { $count } Objekte werden
    } nicht gezeichnet, weil das Symbol unbekannt oder ausgeblendet ist.
note-unknown-type = Hinweis: { $count ->
        [one] 1 Objekt wird
       *[other] { $count } Objekte werden
    } nicht gezeichnet, weil das Programm ihren Objekttyp nicht kennt.
note-truncated = Hinweis: { $count ->
        [one] 1 Objekt wurde
       *[other] { $count } Objekte wurden
    } vereinfacht oder gekürzt, weil die Datei mehr Details verlangt, als der Renderer zeichnet.
note-page-limit = Hinweis: { $count ->
        [one] 1 Objekt wird
       *[other] { $count } Objekte werden
    } nicht gezeichnet, weil die Seite ihre Zeichengrenze erreicht hat.
note-dropped-pattern = Hinweis: { $count ->
        [one] 1 Objekt wird
       *[other] { $count } Objekte werden
    } ohne Flächenmuster gezeichnet, dessen Abstand unter 0,05 mm liegt oder keine Zahl ist.
note-fonts = Hinweis: Die Schrift Arimo ersetzt { $names }.
note-missing-glyphs = Hinweis: Die eingebettete Schrift kann diese Zeichen nicht darstellen, deshalb fehlen sie im PDF: { $chars }
reminder-actual-size = In Originalgröße drucken: 100 % („Tatsächliche Größe“), „An Seite anpassen“ ausgeschaltet. Jede andere Größe zerstört den Maßstab.

## Projektbefehle: init, check, export

init-written = { $path } geschrieben, mit einem Layout { $layout }: { $paper }, Passepartout { $margin } mm, Druckmaßstab 1:{ $scale }, für { $kind }.
init-no-fit = Warnung: Weder auf A4 noch auf A3 zeigt ein Blatt die Karte im Maßstab 1:{ $scale } ohne Hinweise oder Fehler, deshalb bleibt das Projekt bei A4. check meldet Folgendes:
init-contour-hint = Das Projekt schlägt eine Äquidistanz von { $value } m vor, üblich für { $kind }. Sehen Sie auf der Karte nach und bestätigen Sie den Wert oder ändern Sie map.contour_interval_m.
init-contour-sidecar-hint = Die Äquidistanz von { $value } m steht in der freemapper.toml neben der Karte; freemapper hat dort eingetragen, womit es die Höhenlinien gerechnet hat. Stimmt sie nicht, ändern Sie map.contour_interval_m.
init-no-contour-hint = Für Schulhofkarten schlägt das Projekt keine Äquidistanz vor. Hat die Karte Höhenlinien, tragen Sie map.contour_interval_m ein; bis dahin meldet check sie als fehlend.
init-next = Als Nächstes freemapper-print check { $path } aufrufen.
init-kind-flag = Kartenart: { $kind }, wie mit --kind angegeben.
init-kind-sidecar = Kartenart: { $kind }, wie in der freemapper.toml neben der Karte angegeben.
init-kind-inferred = Kartenart: { $kind }, abgeleitet aus Symbolsatz und Maßstab der Karte. Stimmt das nicht, ändern Sie map.kind in der Projektdatei.
init-fitting = Suche ein A4- oder A3-Blatt, das die Karte in 1:{ $scale } zeigt …
init-next-with-notes = Als Nächstes freemapper-print check { $path } aufrufen. Es meldet die Hinweise oben, bis das Layout geändert ist.
# Kommentare in der neuen Projektdatei.
init-comment-contour = Vorschlag für { $kind }. An der Karte prüfen und bestätigen.
init-comment-contour-sidecar = Aus der freemapper.toml neben der Karte: die Äquidistanz, mit der die Höhenlinien gerechnet wurden.
init-comment-no-contour = Für Schulhofkarten gibt es keinen Vorschlag. Hat die Karte Höhenlinien, contour_interval_m mit der Äquidistanz in Metern ergänzen.
init-comment-footer = Quellenangaben und Namensnennung stehen in der Fußzeile links unten, unter dem Kartenausschnitt, wenn das Passepartout breit genug ist, sonst im Kartenausschnitt. Ein Element copyright_line oder credit_line verschiebt sie.
check-summary = Layout { $layout }: { $paper } { $orientation }, Druckmaßstab 1:{ $print_scale }, Kartenmaßstab 1:{ $map_scale }, Geometriefaktor { $geometry }, Symbolfaktor { $symbol }.
check-clean = { $count ->
        [one] 1 Layout
       *[other] { $count } Layouts
    } geprüft, keine Hinweise.
check-clean-info-only = { $count ->
        [one] 1 Layout
       *[other] { $count } Layouts
    } geprüft, keine Hinweise außer den Informationen zur Kartendatei.
check-with-notes = Layouts mit Hinweisen: { $count } von { $total }.
report-course-summary = { $out } für Bahn „{ $course }“ auf Layout { $layout } geschrieben: { $paper } { $orientation }, Druckmaßstab 1:{ $print_scale }, Kartenmaßstab 1:{ $map_scale }, Geometriefaktor { $geometry }, Symbolfaktor { $symbol }.
report-flip-pair = { $out } geschrieben: Vorderseite „{ $front }“, Rückseite „{ $back }“.
report-course-page = Seite { $page }, Bahn „{ $course }“ auf Layout { $layout }: { $paper } { $orientation }, Druckmaßstab 1:{ $print_scale }, Kartenmaßstab 1:{ $map_scale }, Geometriefaktor { $geometry }, Symbolfaktor { $symbol }.
report-single-file = { $out } mit { $count ->
        [one] 1 Seite
       *[other] { $count } Seiten
    } geschrieben.
check-course-summary = Bahn „{ $course }“ auf Layout { $layout }: { $paper } { $orientation }, Druckmaßstab 1:{ $print_scale }, Kartenmaßstab 1:{ $map_scale }, Geometriefaktor { $geometry }, Symbolfaktor { $symbol }.
check-courses-clean = { $count ->
        [one] 1 Bahn
       *[other] { $count } Bahnen
    } und { $layouts ->
        [one] 1 Layoutblatt
       *[other] { $layouts } Layoutblätter
    } geprüft, keine Hinweise.
check-courses-clean-info-only = { $count ->
        [one] 1 Bahn
       *[other] { $count } Bahnen
    } und { $layouts ->
        [one] 1 Layoutblatt
       *[other] { $layouts } Layoutblätter
    } geprüft, keine Hinweise außer den Informationen zur Kartendatei.
check-courses-with-notes = Mit Hinweisen: { $count } von { $total ->
        [one] 1 Bahn
       *[other] { $total } Bahnen
    }, { $layouts_with_notes } von { $layouts ->
        [one] 1 Layoutblatt
       *[other] { $layouts } Layoutblättern
    }.
check-variations = { $course }: { $saturated ->
        [yes] mehr als 18 Trillionen
       *[other] { $count }
    } Varianten; gedruckt: { $printed }; erste Codes: { $codes }
check-variations-none = keine
check-course-file-notes = Die Bahndatei selbst hat Hinweise, siehe die Zeilen über der ersten Bahn.
check-map-file-notes = Beim Lesen der Kartendatei ist etwas weggefallen, siehe die Zeilen ganz oben.

## Import notes (OCAD files)

ocd-number-graphic = Grafiken
ocd-number-image = Bilder
ocd-numbers-more = { $list } und { $more } weitere
note-ocd-symbol-unmapped = Hinweis: { $count ->
        [one] 1 Objekt der OCAD-Datei wird
       *[other] { $count } Objekte der OCAD-Datei werden
    } nicht gedruckt. Für diese Symbolnummern kennt das Programm kein passendes Symbol: { $symbols }.
note-ocd-mostly-unmapped = Hinweis: Nur { $percent } % der druckbaren Objekte der OCAD-Datei haben ein Symbol bekommen. Die Karte benutzt vermutlich eigene Symbolnummern. Wer sie in OpenOrienteering Mapper als .omap speichert, kann die .omap-Datei drucken.
note-ocd-object-unsupported = Hinweis: { $count ->
        [one] 1 Objekt der OCAD-Datei wird
       *[other] { $count } Objekte der OCAD-Datei werden
    } nicht oder vereinfacht gedruckt. Das betrifft Grafiken, Bilder, Linientexte, Rechtecke, Objekte der Bahnlegung, Objekte ohne Koordinaten sowie gerahmte oder formatierte Texte, die als einfacher Text erscheinen.
note-ocd-objects-cut = Hinweis: Die OCAD-Datei ist nach { $count ->
        [one] 1 Objekt
       *[other] { $count } Objekten
    } abgeschnitten. Die Objekte danach fehlen.
note-ocd-template-ignored = Zur Information: { $count ->
        [one] Die OCAD-Datei hat 1 Hintergrundkarte. Das Programm druckt sie nicht.
       *[other] Die OCAD-Datei hat { $count } Hintergrundkarten. Das Programm druckt sie nicht.
    }
note-ocd-hidden-ignored = Zur Information: { $count ->
        [one] 1 ausgeblendetes Objekt der OCAD-Datei wird
       *[other] { $count } ausgeblendete Objekte der OCAD-Datei werden
    } nicht gedruckt, wie auch OCAD sie nicht druckt.
note-ocd-sheet-objects-ignored = Zur Information: { $count ->
        [one] 1 Objekt aus freemappers eigenen Blattsymbolen (Titel, Texte, Maßstabsleiste) wird
       *[other] { $count } Objekte aus freemappers eigenen Blattsymbolen (Titel, Texte, Maßstabsleiste) werden
    } nicht gedruckt.
note-ocd-other = Hinweis: Der Import der OCAD-Datei meldet „{ $code }“ für { $count ->
        [one] 1 Objekt
       *[other] { $count } Objekte
    } (Symbole: { $symbols }).
note-ocd-other-info = Zur Information: Der Import der OCAD-Datei meldet „{ $code }“ für { $count ->
        [one] 1 Objekt
       *[other] { $count } Objekte
    } (Symbole: { $symbols }).
note-ocd-forest-symbols = Hinweis: Die Karte ist eine Waldkarte aus einer OCAD-Datei. Das Programm ordnet ihre Symbole den Sätzen für Sprint- und Schulkarten zu (ISSprOM 2019, Schulkarte 2019). Symbole, die nur Waldkarten haben, fehlen, und der Rest wird mit Sprintsymbolen gedruckt. Das Übersetzen von ISOM-Symbolen ist für eine spätere Version geplant. Für einen richtigen Druck die Karte in OpenOrienteering Mapper als .omap speichern.

error-ocd-old-version = Das OCAD-Dateiformat in Version { $version } wird nicht unterstützt. Die Karte in OCAD 12 oder neuer speichern, oder als .omap.
error-ocd-nothing-maps = Kein Symbol dieser OCAD-Datei ({ $list }) gehört zum Satz ISSprOM 2019 oder Schulkarte 2019. Die Karte in OpenOrienteering Mapper als .omap speichern und diese Datei drucken.
error-ocd-only-unsupported = Die OCAD-Datei enthält nur Grafiken, Bilder, Linientexte oder Objekte der Bahnlegung. Das Programm druckt nichts davon.
error-ocd-empty = Die OCAD-Datei enthält keine Kartenobjekte zum Drucken.
error-ocd-no-scale = Die OCAD-Datei hat keinen brauchbaren Maßstabsparameter.
error-ocd-damaged = Die OCAD-Datei ist beschädigt: { $detail }.

## Blatthinweise

list-and = { $first } und { $last }
list-more = { $count } weitere
note-element-outside-page = Hinweis: Das Element { $id } ragt über den Blattrand und wird dort abgeschnitten.
note-footer-outside-page = Hinweis: Die Fußzeile { $content ->
        [copyright] mit den Quellenangaben
        [credit] mit der Namensnennung
       *[both] mit Quellenangaben und Namensnennung
    } ragt über den Blattrand und wird dort abgeschnitten.
note-element-overlaps-map = Hinweis: Das Element { $id } hängt am Blatt und deckt einen Teil des Kartenausschnitts ab, die Karte darunter ist nicht zu sehen.
note-footer-overlaps-map = Hinweis: Das Passepartout ist zu schmal für die Fußzeile { $content ->
        [copyright] mit den Quellenangaben
        [credit] mit der Namensnennung
       *[both] mit Quellenangaben und Namensnennung
    }. Sie steht deshalb auf einem weißen Kasten im Kartenausschnitt und deckt einen Teil der Karte ab. Ein breiteres margin_mm oder ein Element copyright_line oder credit_line verschiebt sie.
note-larger-than-a3 = Hinweis: Das Papier ist größer als A3, das nehmen die meisten Bürodrucker nicht.
note-missing-scale-or-contour = Hinweis: Im Layout { $layout } { $count ->
        [one] fehlt
       *[other] fehlen
    } { $missing }.
missing-print-scale-text = ein Text mit { $name } für den Druckmaßstab
missing-contour-text = ein Text mit { $name } für die Äquidistanz
missing-contour-value = ein Wert für { $name }, die Äquidistanz in Metern
note-north-lines-added = Zur Information: Die Karte hat keine Nordlinien, deshalb { $count ->
        [one] wurde 1 Linie
       *[other] wurden { $count } Linien
    } ergänzt. Sie laufen ohne Unterbrechung über den Kartenausschnitt. Sie an kleinen Objekten wie Steinen oder Wegenden zu unterbrechen, ist Aufgabe des Kartografen im Kartenprogramm.
note-north-lines-without-symbol = Hinweis: Die Karte hat weder Nordlinien noch ein brauchbares Liniensymbol 601, deshalb { $count ->
        [one] wurde 1 schlichte schwarze Linie
       *[other] wurden { $count } schlichte schwarze Linien
    } über die Karte gezeichnet.
note-copyright-truncated = Hinweis: Layout { $layout } zeigt { $shown } von { $total } Quellenangaben. Eine weitere Zeile zählt die übrigen.
note-logo-skipped = Hinweis: Das Logo { $id } fehlt auf dem Blatt: { $reason }
note-logo-simplified = Hinweis: Das Logo { $id } wird vereinfacht gezeichnet: { $reason }
note-unknown-placeholder = Hinweis: Der Text { $id } enthält { $name }. Das ist kein Platzhalter und wird so gedruckt, wie es dasteht.
note-unknown-part = Hinweis: Layout { $layout } blendet den Kartenteil { $name } aus, die Karte hat aber keinen Teil dieses Namens. Groß- und Kleinschreibung zählt.
note-credit-line-moved = Hinweis: Das Element { $id } läge mit der Namensnennung nicht ganz auf dem Blatt. Die Namensnennung bleibt deshalb in der Fußzeile unten links.
note-render-footer-on-map = Hinweis: Die Fußzeile { $content ->
        [copyright] mit den Quellenangaben
        [credit] mit der Namensnennung
       *[both] mit Quellenangaben und Namensnennung
    } steht auf einem weißen Kasten unten links im Druckbereich und deckt einen Teil der Karte ab. In einem Projekt (init, dann export) kann sie unter den Kartenausschnitt rücken.
note-render-copyright-truncated = Hinweis: Die Fußzeile zeigt { $shown } von { $total } Quellenangaben. Eine weitere Zeile zählt die übrigen.

## Warum ein Logo fehlt oder vereinfacht ist (nach „Das Logo … fehlt auf dem Blatt:“ oder „wird vereinfacht gezeichnet:“)

logo-reason-needs-file-and-width = Es braucht file und width_mm.
logo-reason-not-found = { $file } gibt es nicht.
logo-reason-unreadable = { $file } lässt sich nicht lesen ({ $error }).
logo-reason-not-a-file = { $file } ist keine normale Datei.
logo-reason-file-too-large = { $file } ist größer als 10 MB.
logo-reason-unknown-format = { $file } ist keine PNG-, JPEG- oder SVG-Datei.
logo-reason-too-many-pixels = { $file } hat { $width } × { $height } Pixel, mehr als 25 Megapixel. Speichern Sie es mit weniger Pixeln.
logo-reason-too-wide = { $file } ist { $width } × { $height } Pixel groß, breiter oder höher als 65 535 Pixel.
logo-reason-undecodable = { $file } lässt sich nicht dekodieren ({ $error }).
logo-reason-decoder-limit = { $file } ist zu groß zum Dekodieren. Speichern Sie es als 8-Bit-Bild oder mit weniger Pixeln.
logo-reason-svg-not-utf8 = { $file } ist kein UTF-8-Text.
logo-reason-svg-unreadable = { $file } lässt sich nicht als SVG lesen ({ $error }).
logo-reason-svg-unsupported = { $file } nutzt etwas, das ein Logo nicht haben kann: { $detail }. Exportieren Sie das Logo als einfaches SVG mit Formen, Pfaden und Verläufen.
logo-reason-svg-too-complex = { $file } ist zu aufwendig für ein Logo: { $detail }. Vereinfachen Sie das Logo oder exportieren Sie es als einfaches SVG.
logo-reason-cannot-size = Breite oder Höhe von { $file } lassen sich nicht bestimmen.
logo-reason-pixel-budget = Das Blatt trägt schon 50 Megapixel an Logos ({ $file }). Nehmen Sie kleinere Bilder oder weniger Logos.
logo-reason-svg-budget = Die SVG-Logos des Blatts haben ihr Budget von 1 000 000 Einheiten schon aufgebraucht ({ $file }). Vereinfachen Sie sie oder nehmen Sie weniger.
logo-simplified-gradient = Ein Farbverlauf wird in seiner ersten Farbe gezeichnet.
logo-simplified-pattern = Eine Musterfüllung wird schwarz gezeichnet.
logo-simplified-opacity = Transparenz wird ignoriert, das Logo wird deckend gezeichnet.
logo-simplified-dashes = Strichelungen werden als durchgehende Linien gezeichnet.
logo-simplified-image = Ein eingebettetes Bild fehlt.
logo-simplified-text = Text fehlt; wandeln Sie ihn in Pfade um.
logo-simplified-clip-path = Ein Beschneidungspfad wird ignoriert.
note-missing-scale-check-bar = Hinweis: Layout { $layout } hat keine Kontrollstrecke. Ein Element vom Typ scale_check_bar zeigt am Ausdruck, ob der Drucker skaliert hat.
note-footer-covers-element = Hinweis: Die Fußzeile { $content ->
        [copyright] mit den Quellenangaben
        [credit] mit der Namensnennung
       *[both] mit Quellenangaben und Namensnennung
    } unten links deckt einen Teil des Elements { $id } ab. Versetzen Sie das Element, oder verschieben Sie die Zeilen der Fußzeile mit einem Element copyright_line oder credit_line.
error-disk-full-unknown = nicht genug Speicherplatz für { $path }: Nötig sind { $needed } MB samt 50 MB Reserve, wie viel frei ist, meldet der Datenträger nicht
note-copyright-line-cut = Hinweis: Die Quellenangabe „{ $line }“ ist breiter als der Kartenausschnitt und wird mit „…“ gekürzt. Kürzen Sie sie in den Kartennotizen oder in print.copyright.
hint-crop = Für ein Blatt, das nur einen Teil der Karte zeigt, wählt map_frame.centre_map_mm den Teil, und map_frame.crop = true kennzeichnet den Schnitt als gewollt.
note-map-cropped = Zur Information: Die Karte ist { $cut } für den Kartenausschnitt und wird dort mit Absicht beschnitten (map_frame.crop = true).

## Bahnblätter

note-course-outside-frame = Hinweis: Auf dem Blatt der Bahn „{ $course }“ { $count ->
        [one] liegt Posten { $controls }
       *[other] liegen die Posten { $controls }
    } außerhalb des Kartenausschnitts oder auf seinem Rand. Ohne map_frame.centre_map_mm wird der Ausschnitt auf die Bahn zentriert; größeres Papier oder ein Druckmaßstab mit größerer Zahl zeigt mehr.
note-default-layout = Zur Information: Die Bahn „{ $course }“ hat keine Zuordnung und wird auf dem ersten Layout gedruckt, { $layout }.
note-no-description-box-iof-xml = Zur Information: Die Bahn „{ $course }“ kommt aus IOF-XML. Das Format kennt keine Postenbeschreibungen, das Blatt hat deshalb keine.
note-no-description-box-no-element = Zur Information: Das Layout der Bahn „{ $course }“ hat kein Element control_descriptions, das Blatt hat deshalb keine Postenbeschreibung.
note-no-description-box-outside-page = Hinweis: Die Postenbeschreibung der Bahn „{ $course }“ würde über den Blattrand reichen und fehlt deshalb. Versetzen Sie sie über ihren Anker oder verkleinern Sie sie mit cell_mm.
note-no-description-box-no-descriptions = Hinweis: Kein Posten der Bahn „{ $course }“ hat in der Bahndatei eine Beschreibung, das Blatt hat deshalb keine Postenbeschreibung. Tragen Sie die Beschreibungen in Purple Pen ein.
note-description-below-standard = Hinweis: Die Postenbeschreibung der Bahn „{ $course }“ hat Zellen von { $cell_mm } mm, kleiner als die üblichen 5 mm. Prüfen Sie, ob sie im Druck lesbar bleibt.
note-description-below-minimum = Hinweis: Die Postenbeschreibung der Bahn „{ $course }“ hat Zellen von { $cell_mm } mm, kleiner als das Minimum von { $min_mm } mm im Projekt. Eine größere Beschreibung passte nicht aufs Blatt.
note-description-omitted = Zur Information: Auf dem Blatt der Bahn „{ $course }“ findet die Postenbeschreibung keinen Platz, das Blatt lässt sie deshalb weg.
note-description-on-back-page = Zur Information: Auf dem Blatt der Bahn „{ $course }“ findet die Postenbeschreibung keinen Platz, sie wird deshalb auf einer Rückseite gedruckt.
note-part-back-taken = Hinweis: Auf dem Blatt des Teils „{ $course }“ findet die Postenbeschreibung keinen Platz, und ihre Ausweichregel ist back. Die andere Seite des Papiers ist aber mit einem anderen Teil der Bahn bedruckt, deshalb gilt hier die Ausweichregel warn.
note-description-covers-element = Hinweis: Auf dem Blatt der Bahn „{ $course }“ deckt die Postenbeschreibung das Element { $id } ab. Verschieben Sie die Beschreibung oder das Element.
note-description-covers-number = Hinweis: Auf dem Blatt { $back ->
        [taken] des Teils
       *[free] der Bahn
    } „{ $course }“ war kein Platz frei, deshalb deckt die Postenbeschreibung { $count ->
        [one] die Nummer des Postens { $controls }
       *[other] die Nummern der Posten { $controls }
    } ab. { $back ->
        [taken] Verschieben Sie die Beschreibung.
       *[free] Verschieben Sie die Beschreibung, oder setzen Sie ihre Ausweichregel auf back, dann kommt sie auf eine Rückseite.
    }
note-element-covers-course = Hinweis: Das Element { $id } deckt { $count ->
        [one] den Posten { $controls }
       *[other] die Posten { $controls }
    } der Bahn ab. Versetzen Sie das Element über seinen Anker, damit die Bahn sichtbar bleibt.
note-unknown-description-symbol = Hinweis: Die Postenbeschreibung der Bahn „{ $course }“ nutzt das Symbol { $id }, das der Beschreibungsstandard der Bahndatei nicht kennt. Sein Kästchen bleibt leer.
note-description-text-language = Hinweis: Die Bahndatei hat für { $count ->
        [one] das Symbol
       *[other] die Symbole
    } { $symbols } in der Postenbeschreibung der Bahn „{ $course }“ eigene Texte, aber keinen in der Sprache des Blatts. Es gelten die eingebauten Texte, und die Legende hat dafür keine Zeile.
note-course-text-placeholder-unknown = Hinweis: Auf dem Blatt der Bahn „{ $course }“ { $count ->
        [one] steht in den Texten aus der Bahndatei { $names }. Das ist kein Platzhalter von Purple Pen und wird so gedruckt, wie es dasteht.
       *[other] stehen in den Texten aus der Bahndatei { $names }. Das sind keine Platzhalter von Purple Pen, und alles wird so gedruckt, wie es dasteht.
    }
note-course-text-value-unknown = Zur Information: Auf dem Blatt der Bahn „{ $course }“ { $count ->
        [one] bleibt der Platzhalter
       *[other] bleiben die Platzhalter
    } { $names } leer. Die Bahndatei hat dafür keinen Wert.
note-course-text-relay = Zur Information: Auf dem Blatt der Bahn „{ $course }“ { $count ->
        [one] steht für den Platzhalter
       *[other] stehen für die Platzhalter
    } { $names } nur Striche. Das Programm druckt ein Blatt je Variante, nicht je Mannschaft und Strecke.
note-description-texts-unread = Hinweis: Die Texte der Postenbeschreibungen in der Bahndatei ließen sich nicht lesen ({ $reason }). Die Beschreibungen zeigen nur Symbole, ohne Textzeilen und Legende.
note-overprint-cut = Hinweis: Der Bahnaufdruck der Bahn „{ $course }“ verlangt mehr Schraffurlinien, Striche oder Kreuze, als ein Blatt zeichnet, deshalb fehlen einige.
note-masks-capped = Hinweis: Die Bahn „{ $course }“ hat { $total } Abdeckungen, ein Blatt wendet höchstens { $applied } an. Die übrigen fehlen, und wo nur sie abdecken würden, ist die Karte zu sehen.
note-overprint-in-masked-area = Hinweis: Auf dem Blatt der Bahn „{ $course }“ { $count ->
        [one] liegt
       *[other] liegen
    } { $objects } ganz oder teilweise dort, wo die Abdeckung die Karte verbirgt. Der Bahnaufdruck wird dort trotzdem gedruckt, nur ohne Karte darunter. Ergänzen oder vergrößern Sie ein Fenster, oder prüfen Sie, ob die Bahn die richtige Abdeckung hat.
masked-marked-route = { $count ->
        [one] eine Pflichtstrecke
       *[other] { $count } Pflichtstrecken
    }
masked-crossing-point = { $count ->
        [one] eine Querungsstelle
       *[other] { $count } Querungsstellen
    }
masked-forbidden-route = { $count ->
        [one] eine verbotene Strecke
       *[other] { $count } verbotene Strecken
    }
masked-boundary = { $count ->
        [one] eine Sperrgebietsgrenze
       *[other] { $count } Sperrgebietsgrenzen
    }
masked-out-of-bounds-area = { $count ->
        [one] ein Sperrgebiet
       *[other] { $count } Sperrgebiete
    }
masked-dangerous-area = { $count ->
        [one] ein Gefahrengebiet
       *[other] { $count } Gefahrengebiete
    }
masked-text = { $count ->
        [one] ein Text aus der Bahndatei
       *[other] { $count } Texte aus der Bahndatei
    }
note-control-in-masked-area = Hinweis: Auf dem Blatt der Bahn „{ $course }“ { $count ->
        [one] liegt
       *[other] liegen
    } { $controls } dort, wo die Abdeckung die Karte verbirgt. Die Läufer finden dort keine Karte. Ergänzen Sie ein Fenster, oder prüfen Sie, ob die Bahn die richtige Abdeckung hat.
note-mask-covers-nothing = Zur Information: Die Abdeckung „{ $mask }“ verbirgt im Kartenausschnitt der Bahn „{ $course }“ nichts. Falls sie es soll, prüfen Sie ihre Punkte. Sie sind Karten-mm mit der y-Achse nach oben, wie das Kartenprogramm sie anzeigt.
note-white-outs-cover-nothing = Zur Information: Im Kartenausschnitt der Bahn „{ $course }“ { $count ->
        [one] verbirgt die Abdeckfläche { $ids } aus der Bahndatei nichts.
       *[other] verbergen die { $count } Abdeckflächen { $ids } aus der Bahndatei nichts.
    }
note-element-covers-window = Hinweis: Auf dem Blatt der Bahn „{ $course }“ deckt das Element { $id } einen Teil der Fenster der Abdeckung „{ $mask }“ ab. Auf einem Blatt mit Abdeckung zeigen nur die Fenster die Karte, und das Element verbirgt einen Teil davon. Versetzen Sie das Element über seinen Anker, oder legen Sie das Fenster anders.
note-mask-leaves-no-window = Hinweis: Die Abdeckung „{ $mask }“ verbirgt den ganzen Kartenausschnitt der Bahn „{ $course }“, das Blatt zeigt also gar keine Karte. Prüfen Sie ihre Fenster und ihre Punkte. Sie sind Karten-mm mit der y-Achse nach oben, wie das Kartenprogramm sie anzeigt.
note-part-mask-uncovers = Hinweis: Auf dem Blatt des Teils „{ $course }“ lässt die Abdeckung die Karte an { $count ->
        [one] einer Stelle sichtbar, die
       *[other] Stellen sichtbar, die
    } nur andere Teile der Bahn anlaufen: { $stops }. Das kann den Läufern den Verlauf der anderen Teile verraten. { $remedy }
note-part-mask-build = Für eine eigene Abdeckung des Teils „{ $name }“ rufen Sie masks window { $option } --assign auf und hängen Sie den Pfad des Projekts an.{ $hint }{ $shared ->
        [yes] {" "}Die Abdeckung gilt für alle Bahnen mit dem Namen „{ $course }“.
       *[no] {""}
    }
agent-note-part-mask-build = Für eine eigene Abdeckung des Teils „{ $name }“ rufen Sie masks_window mit course „{ $name }“ und assign true auf.{ $shared ->
        [yes] {" "}Die Abdeckung gilt für alle Bahnen mit dem Namen „{ $course }“.
       *[no] {""}
    }
note-part-mask-smaller = Der Teil „{ $name }“ hat schon eine eigene Abdeckung, aber sie zeigt zu viel. Kleinere Fenster helfen oder ein schmalerer Korridor. Für neue Fenster rufen Sie masks window { $option } mit einem kleineren --radius auf, oder mit --radius-for für einzelne Posten, und hängen Sie den Pfad des Projekts an. Tragen Sie danach die ID der neuen Abdeckung als mask in die Zeile [[assignments]] für Teil { $n } der Bahn „{ $course }“ ein.{ $hint }{ $shared ->
        [yes] {" "}Die Abdeckung gilt für alle Bahnen mit dem Namen „{ $course }“.
       *[no] {""}
    }
agent-note-part-mask-smaller = Der Teil „{ $name }“ hat schon eine eigene Abdeckung, aber sie zeigt zu viel. Kleinere Fenster helfen oder ein schmalerer Korridor. Für neue Fenster rufen Sie masks_window mit course „{ $name }“ und einem kleineren radius auf, oder mit radius_for für einzelne Posten. Rufen Sie danach assign_mask mit course „{ $name }“ und der ID der neuen Abdeckung auf.{ $shared ->
        [yes] {" "}Die Abdeckung gilt für alle Bahnen mit dem Namen „{ $course }“.
       *[no] {""}
    }
note-part-mask-row = { $taken ->
        [yes] Der Name „{ $name }“ meint in Befehlen eine andere Bahn,
       *[no] Es gibt eine weitere Bahn „{ $course }“, und Befehle meinen nur diese,
    } deshalb lässt sich für diesen Teil keine Abdeckung über seinen Namen bauen. Er braucht in der Projektdatei eine eigene Zeile [[assignments]] mit der Bahn „{ $course }“ als course, mit part = { $n }, seinem layout und einer eigenen mask.{ $shared ->
        [yes] {" "}Die Zeile gilt für alle Bahnen mit dem Namen „{ $course }“.
       *[no] {""}
    }
note-part-mask-edit = Der Teil hat schon eine eigene Abdeckung, aber sie zeigt zu viel. Verkleinern Sie in ihrem Eintrag [[masks]] der Projektdatei die Fenster oder den Korridor. { $taken ->
        [yes] Der Name „{ $name }“ meint in Befehlen eine andere Bahn,
       *[no] Es gibt eine weitere Bahn „{ $course }“, und Befehle meinen nur diese,
    } deshalb lässt sich für diesen Teil keine Abdeckung über seinen Namen bauen.{ $shared ->
        [yes] {" "}Die Abdeckung gilt für alle Bahnen mit dem Namen „{ $course }“.
       *[no] {""}
    }
note-command-placeholder = { $placeholder } steht für „{ $value }“. Darin sind Zeichen, die eine Shell deuten kann. Setzen Sie den Text so ein, wie Ihre Shell ihn wörtlich nimmt.
note-mask-check-limited = Hinweis: Auf dem Blatt der Bahn „{ $course }“ hat die Prüfung gegen die Abdeckung ihre Grenze erreicht, ein Teil des Bahnaufdrucks blieb ungeprüft. Suchen Sie auf dem Blatt nach Bahnsymbolen ohne Karte darunter.
note-course-value-unknown = Zur Information: Der Text { $id } nutzt { $name }, die Bahndatei hat für die Bahn „{ $course }“ aber keinen Wert. Der Platzhalter bleibt leer.
note-number-conflict = Hinweis: Auf dem Blatt der Bahn „{ $course }“ überdeckt die Nummer von Posten { $control } { $conflicts }. Sie wird trotzdem dort gedruckt. { $proposal } Um diese Lage zu nutzen, rufen Sie numbers accept mit { $option } und --sheet oder --layout-wide auf.{ $hint }{ $shared ->
        [yes] {" "}Mit --sheet gilt die Korrektur für alle Bahnen mit dem Namen „{ $base }“.
       *[no] {""}
    }
note-number-conflict-row = Hinweis: Auf dem Blatt der Bahn „{ $course }“ überdeckt die Nummer von Posten { $control } { $conflicts }. Sie wird trotzdem dort gedruckt. { $proposal } { $taken ->
        [yes] Der Name „{ $course }“ meint in Befehlen eine andere Bahn.
       *[no] Es gibt eine weitere Bahn „{ $base }“, und Befehle meinen nur diese.
    } Um diese Lage zu nutzen, schreiben Sie in die Projektdatei eine Zeile [[numbers]] mit „{ $base }“ als course, { $n ->
        [0] {""}
       *[other] part = { $n },{" "}
    }„{ $control }“ als control, direction = { $direction } und gap_mm = { $gap }. Gibt es diese Zeile schon, ändern Sie sie.{ $shared ->
        [yes] {" "}Die Zeile gilt für alle Bahnen mit dem Namen „{ $base }“.
       *[no] {""}
    }
note-number-gap-out-of-range = Hinweis: Auf dem Blatt der Bahn „{ $course }“ steht die Nummer von Posten { $control } { $gap } mm vom Kreis entfernt. Das Regelprofil erlaubt { $min } bis { $max } mm. Sie wird trotzdem mit diesem Abstand gedruckt; eine Korrektur unter [[numbers]] in der Projektdatei kann ihn ändern.
number-conflict-symbol = das Symbol von Posten { $control }
number-conflict-leg = die Strecke von { $from } nach { $to }
number-conflict-number = die Nummer von Posten { $control }
number-conflict-element = das Element { $id }
number-conflict-outside = den Rand des Kartenausschnitts
number-conflict-point-symbol = { $count ->
        [one] das Punktsymbol { $code }
       *[other] { $count } Objekte des Punktsymbols { $code }
    } der Karte
number-conflict-line-symbol = { $count ->
        [one] das Liniensymbol { $code }
       *[other] { $count } Objekte des Liniensymbols { $code }
    } der Karte
note-number-conflict-unsearched = Hinweis: Auf dem Blatt der Bahn „{ $course }“ überdeckt die Nummer von Posten { $control } { $conflicts }. Sie wird trotzdem dort gedruckt. Das Blatt hat seine Suchgrenze erreicht, deshalb gibt es keinen Vorschlag. Eine Lage setzen Sie mit numbers accept, --direction und --gap.{ $shared ->
        [yes] {" "}Mit --sheet gilt die Korrektur für alle Bahnen mit dem Namen „{ $base }“.
       *[no] {""}
    }
note-number-conflict-unsearched-row = Hinweis: Auf dem Blatt der Bahn „{ $course }“ überdeckt die Nummer von Posten { $control } { $conflicts }. Sie wird trotzdem dort gedruckt. Das Blatt hat seine Suchgrenze erreicht, deshalb gibt es keinen Vorschlag. { $taken ->
        [yes] Der Name „{ $course }“ meint in Befehlen eine andere Bahn.
       *[no] Es gibt eine weitere Bahn „{ $base }“, und Befehle meinen nur diese.
    } Um eine Lage zu setzen, schreiben Sie in die Projektdatei eine Zeile [[numbers]] mit „{ $base }“ als course, { $n ->
        [0] {""}
       *[other] part = { $n },{" "}
    }„{ $control }“ als control und Werten für direction und gap_mm.{ $shared ->
        [yes] {" "}Die Zeile gilt für alle Bahnen mit dem Namen „{ $base }“.
       *[no] {""}
    }
note-number-search-limited = Hinweis: Auf dem Blatt der Bahn „{ $course }“ hat die Suche nach Plätzen für die Postennummern ihre Grenze erreicht. Die Nummern, zu denen sie nicht mehr kam, bleiben, wo ihre Ebene sie hinsetzt, automatisch gesetzte rechts oben am Kreis, und bekommen keinen Vorschlag. Prüfen Sie das Blatt.
number-proposal-free = Frei ist Richtung { $direction }° mit { $gap } mm Abstand.
number-proposal-none = Einen freien Platz gibt es nicht; am wenigsten verdeckt Richtung { $direction }° mit { $gap } mm Abstand.

## Hinweise zur Bahndatei

note-course-unknown-element = Hinweis: Die Bahndatei enthält das Element { $name }, das diese Version nicht liest. Es fehlt auf den Blättern.
note-course-forked = Zur Information: Die Bahnen { $variants } sind die Varianten der Gabelung „{ $family }“. Jede wird als eigenes Blatt gedruckt.
note-course-alternative-controls = Hinweis: Die Bahn „{ $course }“ bietet an einer Stelle alternative Posten an. Das kann diese Version nicht drucken, die Bahn fehlt deshalb.
note-course-notes-truncated = Zur Information: Die Bahndatei hat mehr Hinweise ergeben, als hier stehen.
note-course-white-out = Zur Information: Die Bahndatei hat Abdeckflächen (White-out). Jede deckt die Karte auf den Bahnen ab, für die sie gilt, außer wenn die Zuordnung einer Bahn eine eigene Abdeckung nennt.
note-course-no-descriptions = Zur Information: Die Bahndatei hat keine Postenbeschreibungen.
note-course-map-issue-as-start = Zur Information: Die Kartenausgabe { $code } dient als Start.
note-course-variations = Hinweis: Die Bahn „{ $course }“ hat { $count } Varianten (Gabelungen oder Schleifen in Purple Pen), und keine ist gewählt, deshalb wird sie nicht gedruckt. Ihre Codes sind { $codes }. Gewählt wird mit variations = ["…"] in der Zuordnung [[assignments]] der Bahn, mit export { $option } --variant CODE oder mit einer Staffelzuordnung unter [sources] assignments.{ $hint }
note-course-variations-many = Hinweis: Die Bahn „{ $course }“ hat { $saturated ->
        [yes] mehr als 18 Trillionen
       *[other] { $count }
    } Varianten (Gabelungen oder Schleifen in Purple Pen), und keine ist gewählt, deshalb wird sie nicht gedruckt. check zeigt die ersten Codes. Gewählt wird mit variations = ["…"] in der Zuordnung [[assignments]] der Bahn, mit export { $option } --variant CODE oder mit einer Staffelzuordnung unter [sources] assignments.{ $hint }
note-course-variations-left-out = Hinweis: Die Bahn „{ $course }“ hat Gabelungen oder Schleifen (Varianten in Purple Pen) und fehlt deshalb.
note-course-variations-unreadable = Hinweis: Die Bahn „{ $course }“ hat Gabelungen oder Schleifen, die das Programm nicht lesen kann, deshalb wird sie nicht gedruckt: { $reason }.
note-variation-reason-unknown-kind = ein Bahnposten hat die Variantenart „{ $value }“, die weder Gabelung noch Schleife ist
note-variation-reason-missing-end = eine Gabelung oder Schleife hat kein Ende
note-variation-reason-missing-branches = eine Gabelung oder Schleife hat keine brauchbare Liste von Zweigen
note-variation-reason-branches-without-variation = ein Bahnposten nennt Zweige, ist aber keine Gabelung oder Schleife
note-variation-reason-undefined = die Bahn nutzt einen Bahnposten, den die Datei nicht festlegt
note-variation-reason-mismatch = die Zweige einer Gabelung oder Schleife nennen verschiedene Arten, Enden oder Listen
note-variation-reason-unreachable = ein Zweig erreicht das Ende seiner Gabelung oder Schleife nie
note-variation-reason-used-twice = ein Bahnposten kommt zweimal vor
note-variation-reason-too-many-branches = die Bahn hat mehr als { $max } Zweige
note-variation-reason-too-deep = Gabelungen und Schleifen sind tiefer als { $max } Ebenen verschachtelt
note-variation-reason-unverified = für { $shape } ist noch nicht geprüft, welche Buchstaben Purple Pen vergibt
note-variation-reason-score = eine Score-Bahn kann keine Gabelungen oder Schleifen haben
note-variation-reason-control = ein Posten der Bahn ist nicht festgelegt oder hat keine Lage
note-variation-reason-too-many-stops = die Bahn hat mehr als { $max } Posten
note-variation-reason-too-large = die Bahn ist zu groß, um sie zusammen mit den anderen zu lesen
note-variation-shape-loop-in-loop = eine Schleife in einer Schleife
note-variation-shape-two-forks-in-loop = zwei Gabelungen in einer Schleife
note-variation-shape-split-in-fork-in-loop = eine Gabelung oder Schleife in einer Gabelung in einer Schleife
note-variation-shape-deep-nesting = Gabelungen und Schleifen, die tiefer verschachtelt sind als in den Beispielen von Purple Pen
note-variation-shape-loop-at-end = eine Schleife am Ende der Bahn
note-variation-shape-loop-at-start = eine Schleife am Anfang der Bahn
note-variation-unknown = Fehler: Die Projektdatei wählt die Variante { $code } der Bahn „{ $course }“, aber die Bahn hat keine solche Variante. Gültige Codes sind unter anderem { $valid }; Groß- und Kleinschreibung zählt. Exportiert wird erst, wenn der Code berichtigt ist.
note-variation-too-many = Fehler: Von der Bahn „{ $course }“ sind { $count } Varianten gewählt, in einem Lauf werden aber höchstens { $max } gedruckt, deshalb wird keine gedruckt.
note-variation-assignments-unmatched = Hinweis: Die Staffelzuordnung nennt { $names }, aber die Bahn „{ $course }“ hat keine solche Variante. Die anderen Varianten werden gedruckt, doch eine Mannschaft läuft womöglich eine Variante ohne Karte.
note-variation-family-unknown = Zur Information: Die Staffelzuordnung nennt { $more ->
        [0] { $families }
       *[other] { $families } und { $more } weitere
    } als Bahnen mit Gabelungen oder Schleifen, aber die Bahndatei hat keine solche Bahn. Das Programm übergeht diese Einträge.
note-variation-team-rows-unmatched = Hinweis: Die Staffelzuordnung hat { $rows ->
        [one] einen Eintrag
       *[other] { $rows } Einträge
    } ohne Variante einer Bahn mit Gabelungen oder Schleifen: { $names }. Eine Mannschaft läuft womöglich diese Strecke ohne Karte.
note-variation-too-many-in-all = Fehler: Über alle Bahnen zusammen sind { $count } Varianten gewählt, in einem Lauf werden aber höchstens { $max } gedruckt, deshalb wird keine gedruckt.
note-variation-name-taken = Fehler: Die Variante „{ $name }“ der Bahn „{ $course }“ heißt wie eine andere Bahn der Bahndatei und wird deshalb nicht gedruckt. Eine der beiden in Purple Pen umbenennen.
note-variation-control-not-visited = Zur Information: Die Variante „{ $course }“ läuft Posten { $control } nicht an, deshalb wirkt die Nummernkorrektur ihrer Bahn für diesen Posten bei ihr nicht.

# Teile einer Bahn
note-course-parts = Zur Information: Die Bahn „{ $course }“ hat Kartenwechsel oder Kartenwenden und wird in { $count } Teilen gedruckt. Dateien: { $files }. Für ein einziges Blatt mit der ganzen Bahn setzen Sie split = false in der Zeile [[assignments]] der Bahn „{ $row }“.
note-part-flip-page-differs = Hinweis: Die Teile { $first } und { $second } der Bahn „{ $course }“ sind Vorder- und Rückseite eines Blatts Papier, ihre Layouts haben aber verschiedene Seitengrößen oder Ausrichtungen. Geben Sie beiden Teilen Layouts mit gleicher Seitengröße und Ausrichtung.
note-part-flip-third-side = Hinweis: Vor Teil { $n } der Bahn „{ $course }“ steht eine Kartenwende, aber das Blatt Papier davor ist schon auf beiden Seiten bedruckt. Mit Teil { $n } beginnt deshalb ein neues Blatt, und die Läufer müssen dort die Karte wechseln.
note-parts-too-many = Hinweis: Die Bahn „{ $course }“ hat { $count } Teile (Kartenwechsel und Kartenwenden zählen beide). In einem Lauf werden höchstens { $max } Teile einer Bahn und { $max_all } Teile insgesamt gedruckt, deshalb kommt diese Bahn ungeteilt auf ein Blatt.

# Darstellungseinstellungen der Bahndatei (ADR 0096)
note-appearance = Zur Information: Die Bahndatei weicht mit ihren Darstellungseinstellungen von der Norm ab, und die Blätter folgen ihr: { $differences }. Für die Norm setzen Sie course_appearance = "standard" unter [sources].
note-appearance-unused = Zur Information: Die Bahndatei hat eigene Darstellungseinstellungen ({ $differences }). Die Blätter folgen der Norm, weil in der Projektdatei course_appearance = "standard" steht.
note-appearance-range-circle = Hinweis: Die Bahndatei setzt die Kreisgröße auf das { $value }fache der Norm. Erlaubt ist das { $min }- bis { $max }fache, deshalb gilt das Normmaß.
note-appearance-range-line = Hinweis: Die Bahndatei setzt die Linienbreite auf das { $value }fache der Norm. Erlaubt ist das { $min }- bis { $max }fache, deshalb gilt das Normmaß.
note-appearance-range-number = Hinweis: Die Bahndatei setzt die Höhe der Postennummern auf das { $value }fache der Norm. Erlaubt ist das { $min }- bis { $max }fache, deshalb gilt das Normmaß.
note-appearance-range-outline = Hinweis: Die Bahndatei gibt den Postennummern eine Umrandung von { $value } mm. Erlaubt sind { $min } bis { $max } mm, deshalb haben sie keine.
note-appearance-range-dot = Hinweis: Die Bahndatei setzt in die Postenkreise einen Mittelpunkt von { $value } mm. Erlaubt sind { $min } bis { $max } mm, deshalb fehlt er.
note-appearance-range-purple = Hinweis: Im Violett der Bahndatei steht der Farbanteil { $value }. Erlaubt ist { $min } bis { $max }, deshalb gilt das Violett der Norm.
note-appearance-unread = Hinweis: Die Darstellungseinstellungen der Bahndatei ließen sich nicht lesen ({ $reason }). Keine davon gilt, die Blätter folgen der Norm.
appearance-circle = Kreis { $percent } %
appearance-line = Linie { $percent } %
appearance-number = Nummern { $percent } %
appearance-bold = fette Nummern
appearance-outline = Nummern mit { $size } mm Umrandung
appearance-dot = Mittelpunkt { $size } mm
appearance-purple = Violett CMYK { $cmyk }
note-fit-y-up = Zur Information: Die y-Achse der Bahndatei zeigt nach oben; das Programm hat sie zur Karte passend gedreht.
note-fit-orientation-assumed = Hinweis: Die Bahn passt mit der y-Achse nach oben und nach unten auf die Karte, und nichts in der Datei entscheidet. Das Programm hat „oben“ genommen. Prüfen Sie ein Blatt und tragen Sie dann in der Projektdatei unter [sources] course_y_axis = "up" oder "down" ein.
note-fit-axis-against-format = Hinweis: Die Projektdatei setzt unter [sources] course_y_axis = "{ $set }", aber Purple Pen schreibt die y-Achse immer nach oben. So steht die Bahn gespiegelt auf dem Blatt. Stammt die Datei aus Purple Pen, löschen Sie die Zeile.
note-fit-scale-unchecked = Zur Information: Die Bahndatei nennt keinen Kartenmaßstab, deshalb wurde er nicht mit dem der Karte verglichen.
note-fit-georef-checked = Zur Information: { $count ->
        [one] 1 Posten hat
       *[other] { $count } Posten haben
    } eine Kartenposition und geografische Koordinaten. Beide weichen höchstens { $metres } m voneinander ab.
note-fit-georef-skipped = Zur Information: Die geografischen Koordinaten wurden nicht geprüft, denn { $reason }.
fit-skip-not-georeferenced = die Karte ist nicht georeferenziert
fit-skip-unsupported-crs = die Karte nutzt das Koordinatensystem { $crs }, das Programm unterstützt aber nur UTM
fit-skip-no-lat-lng = kein Posten hat sowohl eine Kartenposition als auch geografische Koordinaten
fit-skip-check-off = die Projektdatei schaltet die Prüfung ab
note-fit-georef-check-off = Zur Information: Die Projektdatei schaltet die Prüfung mit geografischen Koordinaten ab (course_georef_check = false), das Programm hat sie deshalb nicht beachtet.
note-fit-placed-by-georef = Zur Information: { $count ->
        [one] Posten { $controls } hat
       *[other] Die Posten { $controls } haben
    } nur geografische Koordinaten. Die Georeferenzierung der Karte hat sie platziert.
note-stale-assignment = Hinweis: Die Projektdatei ordnet die Bahn „{ $course }“ einem Layout zu, die Bahndatei hat aber keine solche Bahn. Die Zuordnung bleibt in der Projektdatei.
note-stale-correction = Hinweis: Die Projektdatei korrigiert die Nummer von Posten { $control } für { $scope }, die Bahndatei hat dort aber keinen solchen Posten. Die Korrektur bleibt in der Projektdatei.
stale-scope-layout = Layout { $name }
stale-scope-course = Bahn „{ $name }“
stale-scope-part = Teil { $n } der Bahn „{ $name }“

# Die Bahn oder der Teil, für den eine Zeile der Projektdatei gilt: im Satz, am Satzanfang und im Genitiv.
row-owner = { $part ->
        [0] die Bahn
       *[other] Teil { $part } der Bahn
    } „{ $course }“
row-owner-start = { $part ->
        [0] Die Bahn
       *[other] Teil { $part } der Bahn
    } „{ $course }“
row-owner-of = { $part ->
        [0] der Bahn
       *[other] von Teil { $part } der Bahn
    } „{ $course }“
note-stale-changed-base = Hinweis: Die Bahndatei hat die Nummer von Posten { $control } verschoben, seit die Projektdatei sie korrigiert. Prüfen Sie, ob die Korrektur noch passt.
note-stale-mask = Hinweis: Die Projektdatei gibt der Bahn „{ $course }“ die Abdeckung „{ $mask }“, aber die Bahndatei hat keine solche Abdeckfläche (White-out). Die Bahn wird ohne Abdeckung gedruckt; die Zuordnung bleibt in der Projektdatei.
note-stale-variation-row = Hinweis: Die Projektdatei hat eine Zeile { $table } für „{ $course }“, eine Variante der Bahn „{ $base }“. Eine Variante hat keine eigenen Einträge, deshalb übergeht das Programm diese Zeile. Sie gehört zur Bahn „{ $base }“.
note-stale-part-row = Hinweis: Die Projektdatei hat eine Zeile { $table } für Teil { $n } der Bahn „{ $course }“{ $row ->
        [control] {" "}(Posten { $control })
       *[plain] {""}
    }, { $last ->
        [0] die Bahn wird aber ungeteilt auf ein Blatt gedruckt.
       *[other] die Bahn hat aber nur { $last } Teile.
    } Die Zeile hat keine Wirkung; sie bleibt in der Projektdatei.
note-stale-variations = Hinweis: Die Zeile [[assignments]] der Bahn „{ $course }“ hat variations = […], die Bahn hat aber keine Gabelungen oder Schleifen. Das Programm übergeht diese Codes.
note-mask-unused = Zur Information: Keine Bahn nutzt die Abdeckung „{ $id }“. Nennen Sie sie in einer Zuordnung mit mask = "{ $id }", oder löschen Sie ihren Eintrag [[masks]].
note-white-out-by-number = Zur Information: Die Bahn „{ $course }“ wird mit der Abdeckfläche { $id } aus der Bahndatei gedruckt, die um { $x }, { $y } liegt (Karten-mm, y nach oben). Die Nummer zählt die Abdeckflächen in der Reihenfolge der Bahndatei. Löschen Sie in Purple Pen eine Abdeckfläche oder ändert sich ihre Reihenfolge, meint dieselbe Nummer eine andere Fläche. Prüfen Sie dann die Zuordnung.
note-white-out-stand-in = Zur Information: Auf dem Blatt der Bahn „{ $course }“ tritt die Tabelle [[masks]] mit der ID { $id } an die Stelle der Abdeckfläche aus der Bahndatei, die um { $x }, { $y } liegt (Karten-mm, y nach oben). Die Nummer zählt die Abdeckflächen in der Reihenfolge der Bahndatei. Löschen Sie in Purple Pen eine Abdeckfläche oder ändert sich ihre Reihenfolge, ersetzt die Tabelle eine andere Fläche. Prüfen Sie dann ihre ID.
note-map-cropped-to-course = Zur Information: Die Karte ist { $cut } für den Kartenausschnitt. Ein Bahnblatt zeigt den Teil um die Bahn, der Rest wird mit Absicht abgeschnitten.
note-course-placeholder-not-filled = Zur Information: Der Text { $id } nutzt { $name }, der nur auf Bahnblättern gefüllt wird. Auf diesem Blatt bleibt er leer.
note-no-courses-to-export = Hinweis: Die Bahndatei hat keine Bahn zum Exportieren, deshalb wurde kein PDF geschrieben.
quoted = „{ $text }“

# ---- init --courses, numbers accept (M3 Task 11) ----
help-init-courses = Die Bahndatei, .ppen (Purple Pen) oder .xml (IOF-XML 3.0). Die Projektdatei speichert ihren Pfad relativ zu sich selbst. Aus einer .ppen entstehen ein Layout je Druckmaßstab der Datei, eine Zuordnung je Bahn und ein Beschreibungskasten; aus IOF-XML ein Layout im Kartenmaßstab.
numbers-about = Ändert die Lage der Postennummern in der Projektdatei.
numbers-accept-about = Fügt der Projektdatei eine Korrektur für eine Postennummer hinzu. Ohne --direction und --gap nimmt es den Vorschlag, den check für diesen Posten zeigt.
numbers-accept-after-content = Die neue Tabelle [[numbers]] kommt als Text ans Ende der Datei. Alles davor bleibt unverändert, auch die Kommentare. Danach lädt das Programm die Datei neu; schlägt das fehl, stellt es den alten Inhalt wieder her.
numbers-accept-after-exit-codes = Rückgabewerte: 0, wenn die Korrektur geschrieben ist; 1, wenn sich das Projekt oder seine Bahndatei nicht laden oder schreiben lässt oder die geänderte Datei nicht lädt (der alte Inhalt wird wiederhergestellt); 2, wenn die Befehlszeile falsch ist, die Bahn oder der Posten unbekannt ist, check für den Posten keinen Vorschlag zeigt oder die Datei für denselben Posten und Geltungsbereich schon eine Korrektur hat.
help-numbers-course = Name der Bahn, wie in der Bahndatei. Bei einer Bahn, die in Teilen gedruckt wird, einen Teil nennen: „<Bahn>-<n>“.
help-numbers-control = Code des Postens.
help-numbers-layout-wide = Die Korrektur gilt für alle Bahnen, die auf dem Layout dieser Bahn gedruckt werden.
help-numbers-sheet = Die Korrektur gilt für diese Bahn oder diesen Teil. Andere Varianten der Bahn und andere Bahnen gleichen Namens teilen sie. Sie geht einer Layout-Korrektur vor.
help-numbers-direction = Richtung in Grad, 0 ist Osten, gegen den Uhrzeigersinn. Braucht --gap. Wird mit einer Nachkommastelle geschrieben.
help-numbers-gap = Abstand zwischen Nummer und Kreis in Druck-mm, größer als 0 und höchstens 10. Braucht --direction. Wird mit zwei Nachkommastellen geschrieben.
init-courses-read = Bahndatei { $path } gelesen: { $count ->
        [one] 1 Bahn
       *[other] { $count } Bahnen
    }, an die Karte angepasst.
init-courses-scales-ppen = Die Druckmaßstäbe stammen aus der Bahndatei, ein Layout je Maßstab. Eine Bahn ohne Druckmaßstab bekommt den Kartenmaßstab 1:{ $scale }.
init-courses-scales-iof = Die Bahndatei ist IOF-XML. Sie hat keine Druckmaßstäbe, deshalb werden alle Bahnen auf einem Layout im Kartenmaßstab 1:{ $scale } gedruckt. Sie hat auch keine Postenbeschreibungen, das Layout bekommt also keinen Beschreibungskasten.
init-courses-description-box = Jedes Layout hat einen Beschreibungskasten in der oberen rechten Ecke des Kartenausschnitts, mit der Zellengröße des Regelprofils.
init-courses-crop = Ein Bahnblatt schneidet die Karte mit Absicht auf die Bahn zu, deshalb haben die Layouts map_frame.crop = true.
init-written-courses = { $path } geschrieben mit { $layouts ->
        [one] einem Layout
       *[other] { $layouts } Layouts
    } und { $assignments ->
        [one] einer Bahnzuordnung
       *[other] { $assignments } Bahnzuordnungen
    }, für { $kind }.
init-courses-layout = Layout { $layout } bei 1:{ $scale }: { $paper }, Passepartout { $margin } mm, für { $courses }.
init-courses-no-fit = Warnung: Kein A4- oder A3-Blatt zeigt die Karte bei 1:{ $scale } ohne Hinweise oder Fehler, deshalb bleibt Layout { $layout } bei A4. check meldet das.
error-read-courses = die Bahndatei { $path } ließ sich nicht lesen
error-numbers-no-course-file = numbers accept braucht eine Bahndatei, das Projekt nennt aber keine unter [sources] courses
error-unknown-control = die Bahn „{ $course }“ hat keinen Posten { $control }; ihre Posten sind { $known }
error-numbers-no-proposal = für Posten { $control } auf dem Blatt der Bahn „{ $course }“ gibt es keinen Vorschlag, denn seine Nummer hat keinen Konflikt. Mit --direction und --gap setzen Sie eine Lage selbst.
error-numbers-layout-conflict = der Vorschlag für Posten { $control } (Richtung { $direction }° mit { $gap } mm Abstand) stammt vom Blatt der Bahn „{ $course }“ und ist auf dem Layout { $layout } nicht für jede Bahn frei: Er hat einen Konflikt auf den Blättern von { $courses }. Nehmen Sie --sheet, um statt des ganzen Layouts diese Bahn oder diesen Teil zu korrigieren (andere Varianten der Bahn und andere Bahnen gleichen Namens teilen diese Korrektur), oder geben Sie mit --direction und --gap eine Lage für alle selbst an. Die Projektdatei blieb unverändert.
error-numbers-exists = die Projektdatei hat für Posten { $control } schon eine Korrektur für { $scope }. Ändern Sie sie in der Datei; numbers accept legt nur neue an.
error-numbers-value = --direction braucht eine endliche Zahl, und --gap muss größer als 0 und höchstens { $max } mm sein
numbers-accepted = Korrektur für die Nummer von Posten { $control } für { $scope } in { $path } eingetragen: Richtung { $direction }° mit einem Abstand von { $gap } mm. Mit check sehen Sie das Ergebnis.
descriptions-about = Zeigt oder ändert, wo die Postenbeschreibung jeder Bahn gedruckt wird.
descriptions-after-content = Ohne Unterbefehl listet der Befehl die Bahnen auf, wie descriptions list. Ein Projektordner namens list, set oder accept braucht ./ davor (./set), sonst hält der Befehl ihn für den Unterbefehl. Eine Bahn ohne Platzierungszeile druckt ihre Beschreibung dort, wo das Element control_descriptions des Layouts sie hinsetzt.
descriptions-list-about = Listet die Bahnen mit ihrer Platzierungszeile auf, mit Lage und Zellgröße ihres Beschreibungskastens und den Hinweisen dazu.
descriptions-set-about = Schreibt die Platzierungszeile einer Bahn: wohin die Beschreibung kommt, was geschieht, wenn kein Platz frei ist, und mit welcher Zellgröße die Suche beginnt.
descriptions-set-after-content = Die Zeile ist eine Tabelle [[description_placements]]. Eine neue kommt als Text ans Ende der Datei; eine vorhandene ändert nur die angegebenen Schlüssel. Alles andere bleibt, wie es ist, Kommentare eingeschlossen. Danach lädt das Programm die Datei erneut; schlägt das fehl, stellt es den alten Inhalt wieder her. Die Ausweichregel gilt nur für auto. Eine feste Lage weicht nie aus.
descriptions-after-exit-codes = Exit-Codes: 0, wenn die Zeile geschrieben ist (mit --dry-run: ermittelt), 1, wenn sich das Projekt oder seine Bahndatei nicht laden oder schreiben lässt, 2, wenn die Befehlszeile falsch ist, die Bahn unbekannt ist oder das Projekt keine Bahndatei hat.
descriptions-accept-about = Ersetzt die automatische Lage einer Bahn durch eine feste Position an der nächsten Seitenecke. Das Blatt sieht gleich aus, springt aber nicht mehr, wenn sich Karte oder Bahn ändern.
descriptions-accept-after-content = Die Bahn braucht eine Zeile mit at = "auto", für die die Automatik einen freien Platz gefunden hat. Die Zeile bekommt dann ein festes at (die Seite, die nächste Ecke und den Abstand von ihr) und die Zellgröße, die die Automatik verwendet hat. Ihre Ausweichregel bleibt.
descriptions-accept-after-exit-codes = Exit-Codes: 0, wenn die Zeile geschrieben ist (mit --dry-run: ermittelt), 1, wenn sich das Projekt oder seine Bahndatei nicht laden oder schreiben lässt, 2, wenn die Befehlszeile falsch ist, die Bahn unbekannt ist, das Projekt keine Bahndatei hat oder es nichts zu übernehmen gibt (keine Zeile, eine feste Zeile oder kein freier Platz).
help-descriptions-course = Name der Bahn, wie in der Bahndatei, oder „<Bahn>-<n>“ für Teil n. set nimmt auch eine Bahn, die in Teilen gedruckt wird, accept braucht einen Teil davon.
help-descriptions-course-list = Nur diese Bahn mit allen Teilen, oder nur den Teil „<Bahn>-<n>“. Voreinstellung: jede Bahn der Bahndatei.
help-descriptions-at = Wohin die Beschreibung kommt: auto, oder ECKE[:X,Y][:page|:frame], zum Beispiel top_right:5,5:frame. X und Y sind mm von der Ecke nach innen, 0, wenn sie fehlen. Voreinstellung ist die Seite; frame ist der Kartenrahmen. Ecken: top_left, top, top_right, left, centre, right, bottom_left, bottom, bottom_right. Voreinstellung: auto für eine neue Zeile, sonst der Wert der Zeile.
help-descriptions-fallback = Was auto tut, wenn kein Platz frei ist: warn druckt den Kasten trotzdem dort, wo er am wenigsten Kartendetail verdeckt, auch über der Bahn oder einem anderen Element, und warnt; omit lässt die Beschreibung weg; back druckt sie auf eine Rückseite.
help-descriptions-cell-mm = Zellgröße, mit der die Suche beginnt, in mm auf dem Papier, 4 bis 10. Die Automatik geht von da aus herunter, wenn der Kasten nicht passt.
help-descriptions-columns = Spalten, auf die sich die Zeilen verteilen, 1 bis 4. Für eine lange Bahn wird der Kasten so breiter und niedriger. Ohne die Angabe entscheidet das Element des Layouts.
help-descriptions-dry-run = Die Zeile mit allen Prüfungen des Schreibens ermitteln und ausgeben, aber nichts schreiben.
descriptions-at-auto = automatisch
descriptions-at-fixed = { $corner ->
        [top_left] an der linken oberen Ecke
        [top] an der oberen Kante
        [top_right] an der rechten oberen Ecke
        [left] an der linken Kante
        [centre] in der Mitte
        [right] an der rechten Kante
        [bottom_left] an der linken unteren Ecke
        [bottom] an der unteren Kante
       *[bottom_right] an der rechten unteren Ecke
    } { $to ->
        [map_frame] des Kartenrahmens
       *[page] der Seite
    }, { $x } mm und { $y } mm nach innen
descriptions-row-cell = , Startzelle { $cell } mm
descriptions-row-columns = , { $count ->
        [one] { $count } Spalte
       *[other] { $count } Spalten
    }
descriptions-row = Lage { $at }, Ausweichregel { $fallback }{ $cell }{ $columns }
descriptions-added = Platzierung { row-owner-of } in { $path } eingetragen: { $row }. Mit check sehen Sie das Ergebnis.
descriptions-changed = Platzierung { row-owner-of } in { $path } geändert: { $row }. Mit check sehen Sie das Ergebnis.
descriptions-unchanged = { row-owner-start } hat in { $path } schon diese Platzierung: { $row }.
descriptions-dry-run-added = Probelauf, nichts geschrieben. { row-owner-start } bekäme in { $path } eine Platzierungszeile: { $row }.
descriptions-dry-run-changed = Probelauf, nichts geschrieben. Die Platzierung { row-owner-of } in { $path } würde so geändert: { $row }.
descriptions-dry-run-unchanged = Probelauf, nichts geschrieben. { row-owner-start } hat in { $path } schon diese Platzierung: { $row }.
descriptions-accepted = Beschreibung { row-owner-of } in { $path } dort festgelegt, wo die Automatik sie hingesetzt hat: { $row }. Mit check sehen Sie das Ergebnis.
descriptions-line-box = Bahn „{ $course }“ ({ $mode }): Kasten { $width } mal { $height } mm bei { $x } mm, { $y } mm von der linken oberen Ecke der Seite, Zellen von { $cell } mm.
descriptions-line-box-warn = Bahn „{ $course }“ ({ $mode }): Kein Platz war frei, deshalb steht der Kasten trotzdem dort, wo er am wenigsten Kartendetail verdeckt, { $width } mal { $height } mm bei { $x } mm, { $y } mm von der linken oberen Ecke der Seite, Zellen von { $cell } mm.
descriptions-line-no-row = Bahn „{ $course }“: keine Platzierungszeile, das Element control_descriptions des Layouts setzt den Kasten.
descriptions-line-no-box = Bahn „{ $course }“ ({ $mode }): kein Kasten auf diesem Blatt.
error-descriptions-no-course-file = descriptions braucht eine Bahndatei, und das Projekt nennt keine unter [sources] courses
error-descriptions-no-project = descriptions braucht die Projektdatei oder ihren Ordner oder einen der Unterbefehle list, set und accept
error-descriptions-cell = --cell-mm muss eine Zahl von { $min } bis { $max } mm sein
error-descriptions-columns = --columns muss eine ganze Zahl von 1 bis { $max } sein
error-descriptions-at = --at nimmt auto oder ECKE[:X,Y][:page|:frame], und „{ $text }“ ist keins von beiden. Die Ecken sind top_left, top, top_right, left, centre, right, bottom_left, bottom und bottom_right.
error-descriptions-no-row = nichts zu übernehmen: Das Projekt hat keine Platzierungszeile für { row-owner }. Rufen Sie zuerst descriptions set mit --at auto auf.
error-descriptions-fixed = nichts zu übernehmen: Die Lage { row-owner-of } ist schon fest
error-descriptions-no-spot = nichts zu übernehmen: Die Automatik hat für die Beschreibung { row-owner-of } keinen freien Platz gefunden. Mit descriptions sehen Sie die Hinweise.
error-load-changed-project = das Projekt { $path } lässt sich mit der neuen Korrektur nicht laden, deshalb blieb es unverändert

# ---- masks window, masks corridor (M4 Task 4) ----
masks-about = Fügt der Projektdatei Abdeckungen für Fenster- und Korridor-OL hinzu.
masks-window-about = Fügt eine Abdeckung für Fenster-OL hinzu: Die Karte bleibt nur in einem Kreis um jeden Posten einer Bahn sichtbar.
masks-window-after-content = Der Radius ist in Druck-mm auf dem Blatt angegeben, im Druckmaßstab des Layouts, auf dem die Bahn gedruckt wird. So sieht ein Fenster in jedem Maßstab gleich aus. Die Abdeckung speichert ihn aber in Karten-mm. Ändern Sie später den Druckmaßstab, löschen Sie die Abdeckung und rufen Sie den Befehl noch einmal auf. Ohne --controls bekommt jeder Posten der Bahn ein Fenster. --controls nimmt Postencodes mit Kommas dazwischen (31,32,35) oder zwei Postennummern mit einem Bindestrich (3-6) für die Posten, die auf dem Blatt die Nummern 3 bis 6 tragen; Start und Ziel zählen dabei nicht mit. Start und Ziel bekommen immer ein Fenster, außer mit --no-start und --no-finish. Die Fenster überlappen nicht: Zwischen zweien bleibt mindestens der Abstand von --gap frei. Liegen zwei Fenster dafür zu nah, werden beide kleiner, jedes im Verhältnis zu seinem gewünschten Radius, und der Befehl nennt sie. Kein Fenster wird kleiner als 5 mm Radius; bräuchte der Abstand das, nennt der Befehl die beiden Posten und schreibt nichts. Die neue Tabelle [[masks]] kommt als Text ans Ende der Datei, mit einem Kommentar, wie sie entstand; mit --assign bekommt die Zuordnung der Bahn die Abdeckung, oder nach der Tabelle folgt eine neue Zuordnung. Alles davor bleibt unverändert, auch die Kommentare. Danach lädt das Programm die Datei neu; schlägt das fehl, stellt es den alten Inhalt wieder her.
masks-after-exit-codes = Rückgabewerte: 0, wenn die Abdeckung geschrieben ist; 1, wenn sich das Projekt, seine Karte oder seine Bahndatei nicht laden oder schreiben lässt oder die geänderte Datei nicht lädt (der alte Inhalt wird wiederhergestellt); 2, wenn die Befehlszeile falsch ist: eine unbekannte Bahn oder ein unbekannter Posten, ein Wert außerhalb des Bereichs, eine ID, die die Datei schon hat, eine Bahn mit einer anderen Abdeckung, zwei Fenster, die für den Abstand zu nah liegen, oder ein Korridor, der für seine Breite zu scharf abbiegt.
masks-corridor-about = Fügt eine Abdeckung für Korridor-OL hinzu: Die Karte bleibt nur in einem Korridor entlang einer Linie sichtbar, die Sie angeben. Keine Regel legt fest, wo ein Korridor verläuft, deshalb zeichnet das Programm keinen von sich aus.
masks-corridor-after-content = Die Punkte sind Karten-mm mit der y-Achse nach oben, wie die Statusleiste des Kartenprogramms sie zeigt, genau wie centre_map_mm und die Punkte unter [[masks]]. Die Breite ist in Druck-mm auf dem Blatt angegeben: mit --course im Druckmaßstab des Layouts dieser Bahn, sonst im Druckmaßstab, den alle Layouts gemeinsam haben. Die Abdeckung speichert sie aber in Karten-mm. Ändern Sie später den Druckmaßstab, löschen Sie die Abdeckung und rufen Sie den Befehl noch einmal auf. Der Korridor reicht die halbe Breite zu jeder Seite der Linie. Seine Enden sind gerade abgeschnitten; Knicke bis 120° behalten eine spitze Ecke, schärfere werden abgeschrägt. Das Programm lehnt einen Korridor ab, der auf sich selbst zurückläuft, ein Stück hat, das für den Knick an seinem Ende zu kurz ist, oder sich selbst kreuzt; vereinfachen Sie dann die Linie dort oder verringern Sie die Breite. Die neue Tabelle [[masks]] kommt als Text ans Ende der Datei, wie bei masks window.
help-masks-window-course = Name der Bahn, wie in der Bahndatei. Bei einer Bahn, die in Teilen gedruckt wird, einen Teil nennen: „<Bahn>-<n>“. Ihre Posten bekommen die Fenster, und ihr Layout gibt den Druckmaßstab vor.
help-masks-controls = Welche Posten ein Fenster bekommen: Codes mit Kommas dazwischen (31,32,35) oder Postennummern als Bereich (3-6). Ohne Angabe jeder Posten. Start und Ziel bekommen ihr Fenster in jedem Fall.
help-masks-radius = Radius jedes Fensters in Druck-mm, von 1 bis 100. Ohne Angabe 15.
help-masks-radius-for = Radius für einen Posten, CODE=MM, etwa 35=20; der Start hat meist den Code STA1, das Ziel FIN1. Darf mehrmals angegeben werden.
help-masks-gap = Kleinster Abstand zwischen den Rändern zweier Fenster in Druck-mm, von 1 bis 100. Ohne Angabe 3. Fenster, die dafür zu nah liegen, bekommen einen kleineren Radius.
help-masks-no-start = Der Start bekommt kein Fenster.
help-masks-no-finish = Das Ziel bekommt kein Fenster.
help-masks-window-id = ID der neuen Abdeckung. Ohne Angabe window-<Bahn>, mit angehängter Nummer, wenn es die schon gibt.
help-masks-window-assign = Die Bahn oder der Teil wird mit der neuen Abdeckung gedruckt: Die Zuordnung bekommt sie, oder eine neue Zuordnung kommt hinzu.
help-masks-points = Die Linie als x,y;x,y;… in Karten-mm mit y nach oben, Dezimalstellen mit Punkt, mindestens 2 Punkte.
help-masks-width = Breite des Korridors in Druck-mm, von 1 bis 100. Ohne Angabe 10.
help-masks-corridor-id = ID der neuen Abdeckung. Ohne Angabe corridor-<n> mit der ersten freien Nummer.
help-masks-corridor-assign = Die Bahn oder der Teil aus --course wird mit der neuen Abdeckung gedruckt. Braucht --course.
help-masks-corridor-course = Die Bahn, oder der Teil „<Bahn>-<n>“, deren Layout den Druckmaßstab für die Breite vorgibt.
error-masks-no-course-file = masks window und masks corridor --course brauchen eine Bahndatei, das Projekt nennt aber keine unter [sources] courses
error-bad-view-name = „{ $part }“ ist keine Ansicht. Erlaubt sind no-paths, brown-only, no-north-lines, no:<Code>,… und only:<Code>,….
error-bad-view-empty = „{ $part }“ nennt keinen Symbolcode
error-bad-view-code = „{ $part }“ ist kein Symbolcode wie 505 oder 501.6
error-masks-map-scale = die Karte nennt keinen Maßstab, deshalb lassen sich Druck-mm nicht in Karten-mm umrechnen
error-masks-id = eine Abdeckungs-ID braucht 1 bis { $max } Zeichen und keine Steuerzeichen
error-masks-id-taken = die Projektdatei hat schon eine Abdeckung „{ $id }“. Wählen Sie mit --id eine andere ID, oder ändern Sie die Abdeckung in der Datei.
error-masks-course-has-mask = { $part ->
        [0] die Bahn
       *[other] Teil { $part } der Bahn
    } „{ $course }“ wird schon mit der Abdeckung „{ $mask }“ gedruckt. Ändern Sie { $part ->
        [0] ihre Zuordnung in der Projektdatei, wenn sie
       *[other] seine Zuordnung in der Projektdatei, wenn er
    } eine andere nutzen soll; das Programm ersetzt sie nicht.
error-masks-part-no-mask = die Zuordnung von Teil { $part } der Bahn „{ $course }“ hat no_mask = true, dieser Teil wird also ohne Abdeckung gedruckt. Nehmen Sie no_mask in der Projektdatei aus dieser Zeile und rufen Sie den Befehl noch einmal auf.
error-masks-assignment-inline = die Zuordnung { $part ->
        [0] der Bahn
       *[other] von Teil { $part } der Bahn
    } „{ $course }“ steht nicht als eigene Tabelle [[assignments]] in der Datei, deshalb kann das Programm ihr die Abdeckung nicht hinzufügen. Tragen Sie mask = "{ $id }" von Hand ein. Die Projektdatei blieb unverändert.
error-masks-assignments-inline = die Zuordnungen stehen nicht als Tabellen [[assignments]] in der Datei, deshalb kann das Programm für { $part ->
        [0] die Bahn
       *[other] Teil { $part } der Bahn
    } „{ $course }“ keine neue anhängen. Tragen Sie eine Zuordnung mit mask = "{ $id }" von Hand ein. Die Projektdatei blieb unverändert.
error-masks-radius-for = --radius-for nimmt CODE=MM, etwa 35=20, und „{ $text }“ ist nicht so geschrieben
error-masks-size = { $value } mm liegt außerhalb von { $min } bis { $max } mm; Radius, Breite und Abstand sind Druck-mm auf dem Blatt
error-masks-selection = --controls nimmt Postencodes mit Kommas dazwischen (31,32,35) oder einen Bereich von Postennummern (3-6), und „{ $text }“ ist keins von beidem
error-masks-range = die Bahn „{ $course }“ hat die Postennummern 1 bis { $count }, deshalb passt der Bereich { $from }-{ $to } nicht
error-masks-radius-unselected = Posten { $control } bekommt kein Fenster, deshalb kann --radius-for seinen Radius nicht setzen
error-masks-windows-too-close = { $stops } liegen auf dem Papier nur { $distance } mm auseinander, zu nah für zwei Fenster mit mindestens { $min } mm Radius und { $gap } mm Abstand dazwischen. { $leave ->
        [start] Lassen Sie den Start mit --no-start weg oder den Posten, indem Sie mit --controls nur die anderen nennen
        [finish] Lassen Sie das Ziel mit --no-finish weg oder den Posten, indem Sie mit --controls nur die anderen nennen
        [start-finish] Lassen Sie den Start mit --no-start oder das Ziel mit --no-finish weg
       *[controls] Lassen Sie einen der beiden weg, indem Sie mit --controls nur die anderen nennen
    }{ $max_gap ->
        [none] .
       *[other] , oder geben Sie --gap { $max_gap } oder weniger an.
    }
error-masks-no-controls = die Bahn „{ $course }“ hat keinen Posten, um den ein Fenster passt
error-masks-no-position = Posten { $control } hat keine Lage auf der Karte
error-masks-too-many-points = die Abdeckung hätte mehr als { $max } Punkte. Nehmen Sie weniger Fenster oder einen kleineren Radius.
error-masks-points = --points nimmt Punkte als x,y;x,y;… in Karten-mm mit y nach oben, Dezimalstellen mit Punkt, und „{ $text }“ ist keine solche Liste
error-masks-too-few-points = ein Korridor braucht mindestens 2 verschiedene Punkte
error-masks-too-many-corridor-points = ein Korridor nimmt höchstens { $max } Punkte
error-masks-point-out-of-reach = der Punkt { $x }, { $y } liegt jenseits von ±2 000 000 mm, der Reichweite einer OOM-Karte
error-masks-sharp-turn = der Korridor knickt bei { $x }, { $y } für seine Breite zu scharf ab, seine Ränder würden sich kreuzen. Vereinfachen Sie die Linie dort oder verringern Sie die Breite.
error-masks-self-intersecting = der Korridor kreuzt sich selbst bei { $x }, { $y }. Vereinfachen Sie die Linie oder verringern Sie die Breite.
error-masks-invalid = die erzeugte Abdeckung besteht die Prüfung der Projektdatei nicht ({ $problem }). Das ist ein Fehler im Programm; bitte melden Sie ihn.
error-masks-scales = die Layouts drucken in verschiedenen Maßstäben ({ $scales }), und die Breite ist in Druck-mm angegeben. Geben Sie --course an, damit die Breite dem Layout dieser Bahn folgt.
error-load-changed-mask = das Projekt { $path } lässt sich mit der neuen Abdeckung nicht laden, deshalb blieb es unverändert
stop-start = der Start
stop-start-acc = den Start
stop-finish = das Ziel
stop-controls = { $count ->
        [one] Posten { $codes }
       *[other] die Posten { $codes }
    }
stop-start-code = Start ({ $code })
stop-finish-code = Ziel ({ $code })
masks-window-comment = Fenster mit { $radius } mm Radius auf dem Papier bei 1:{ $scale } um { $controls } der Bahn „{ $course }“, mindestens { $gap } mm auseinander, erzeugt mit masks window.
masks-window-radius-for = { $kind ->
        [start] Der Start hat
        [finish] Das Ziel hat
       *[control] Posten { $control } hat
    } ein Fenster mit { $radius } mm Radius.
masks-window-written = Abdeckung „{ $id }“ in { $path } eingetragen: { $count ->
        [one] ein Fenster
       *[other] { $count } Fenster
    } mit { $radius } mm Radius auf dem Papier bei 1:{ $scale } um { $controls } der Bahn „{ $course }“, mindestens { $gap } mm auseinander.
masks-window-reduced = { $kind ->
        [start] Der Start hat
        [finish] Das Ziel hat
       *[control] Posten { $control } hat
    } ein Fenster mit { $radius } mm Radius statt { $requested } mm, damit der Abstand bleibt.
masks-no-start-finish = { $which ->
        [start] Der Start hat kein Fenster, deshalb nennt check ihn. Ohne --no-start bekommt er eins.
        [finish] Das Ziel hat kein Fenster, deshalb nennt check es. Ohne --no-finish bekommt es eins.
       *[both] Start und Ziel haben kein Fenster, deshalb nennt check sie. Ohne --no-start und --no-finish bekommen sie eins.
    }
masks-corridor-comment = Korridor { $width } mm breit auf dem Papier bei 1:{ $scale }, erzeugt mit masks corridor aus diesen Punkten:
masks-corridor-written = Abdeckung „{ $id }“ in { $path } eingetragen: ein Korridor { $width } mm breit auf dem Papier bei 1:{ $scale } entlang { $count } Punkten.
masks-assigned = { row-owner-start } wird jetzt damit gedruckt, auf Layout { $layout }.
masks-not-assigned = Noch nutzt keine Bahn sie. Nennen Sie sie in einer Zuordnung mit mask = "{ $id }", oder rufen Sie den Befehl noch einmal mit --assign auf.
masks-run-check = Mit check sehen Sie das Ergebnis.

# ---- mcp (M5 Task 2) ----
mcp-about = Stellt die Projektwerkzeuge einem KI-Agenten über MCP auf Standardein- und -ausgabe bereit.
mcp-after-content = Der Server liest JSON-RPC-Nachrichten von der Standardeingabe und antwortet auf der Standardausgabe, bis die Standardeingabe endet. Fehler gehen auf die Standardfehlerausgabe. Pfade in Werkzeugaufrufen müssen absolut sein. --lang legt die Sprache der Meldungen in den Ergebnissen fest; ein Werkzeugaufruf kann mit seinem Argument lang eine andere wählen.
mcp-after-exit-codes = Exit-Codes: 0, wenn der Client die Standardeingabe schließt, 1, wenn der Server nicht starten kann oder die Verbindung abbricht, 2, wenn die Befehlszeile falsch ist.
mcp-error-relative-path = { $path } ist ein relativer Pfad; einen absoluten Pfad angeben, denn der Server kennt den Arbeitsordner des Agenten nicht
mcp-error-empty-path = Der Pfad ist leer; einen absoluten Pfad angeben
mcp-error-nul-path = Der Pfad { $path } enthält ein NUL-Zeichen
mcp-error-internal = Interner Fehler: { $error }

# ---- MCP-Werkzeuge, die schreiben (M5 Task 3) ----
error-assign-no-course-file = assign_mask braucht eine Bahndatei, das Projekt nennt aber keine unter [sources] courses
error-update-courses-differ = Die Bahndatei {$given} ist nicht die des Projekts ({$project}). Ändern Sie [sources] courses in der Projektdatei von Hand, wenn die Datei wechseln soll.
error-update-no-course-file = Das Projekt nennt keine Bahndatei unter [sources] courses; geben Sie sie mit --courses an.
error-init-dry-run-needs-update = --dry-run gibt es nur mit --update.
error-unknown-mask = Das Projekt hat keine Abdeckungsvariante „{ $id }“; vorhanden sind { $known }
error-unknown-mask-none = Das Projekt hat keine Abdeckungsvariante „{ $id }“: Die Projektdatei hat keine [[masks]], und die Bahndatei hat keine Abdeckflächen
error-edit-project = Das Projekt { $path } wurde nicht geändert
error-not-editable-layout = Das Projekt { $path } wurde nicht geändert: Das Layout „{ $name }“ steht nicht als eigene Tabelle [[layouts]] in der Datei, deshalb kann das Programm es nicht ändern. Ändern Sie es von Hand.
error-not-editable-elements = Das Projekt { $path } wurde nicht geändert: Die Elemente des Layouts „{ $name }“ stehen nicht als eigene Tabellen [[layouts.elements]] in der Datei, deshalb kann das Programm sie nicht ändern. Ändern Sie sie von Hand.
error-not-editable-shared = Das Projekt { $path } wurde nicht geändert: Die gemeinsamen Elemente stehen nicht als eigene Tabellen [[shared]] in der Datei, deshalb kann das Programm sie nicht ändern. Ändern Sie sie von Hand.
error-not-editable-sources = Das Projekt { $path } wurde nicht geändert: [sources] steht nicht als eigene Tabelle in der Datei, deshalb kann das Programm die Bahndatei dort nicht eintragen. Tragen Sie courses von Hand ein.
error-not-editable-assignment = Das Projekt { $path } wurde nicht geändert: Die Zuordnung { $part ->
        [0] der Bahn
       *[other] von Teil { $part } der Bahn
    } „{ $name }“ steht nicht als eigene Tabelle [[assignments]] in der Datei, deshalb kann das Programm sie nicht ändern. Ändern Sie sie von Hand.
error-not-editable-description-placement = Das Projekt { $path } wurde nicht geändert: Die Zeile, die die Beschreibung { $part ->
        [0] der Bahn
       *[other] von Teil { $part } der Bahn
    } „{ $name }“ platziert, steht nicht als eigene Tabelle [[description_placements]] in der Datei, etwa weil die Zeilen als Liste in eckigen Klammern stehen. Deshalb kann das Programm sie nicht ändern. Ändern Sie sie von Hand.
mcp-error-corridor-assign = assign braucht eine Bahn; course muss die Bahn nennen, auf deren Blatt der Korridor gedruckt wird
mcp-error-numbers-position = direction und gap gehören zusammen; beide angeben oder beide weglassen, dann gilt der Vorschlag von check_project
mcp-error-descriptions-accept-alone = accept nimmt kein at, fallback, cell_mm oder columns; schicken Sie diese in einem eigenen Aufruf
mcp-error-project-link = { $path } ist ein Link, und der Server ändert keine Projektdatei über einen Link; den Pfad der Datei angeben, auf die er zeigt
mcp-error-cancelled = Der Client hat den Aufruf abgebrochen, bevor er begann; es wurde nichts geschrieben

# ---- MCP-Export (M5 Task 4) ----
error-export-stopped = { $count ->
    [0] Der Export endete vor dem nächsten Blatt, weil der Client den Aufruf abgebrochen oder die Verbindung geschlossen hat; es wurde kein PDF geschrieben, und keine Teildatei bleibt zurück
    [one] Der Export endete vor dem nächsten Blatt, weil der Client den Aufruf abgebrochen oder die Verbindung geschlossen hat; das zuvor geschriebene PDF bleibt, und keine Teildatei bleibt zurück
   *[other] Der Export endete vor dem nächsten Blatt, weil der Client den Aufruf abgebrochen oder die Verbindung geschlossen hat; die { $count } zuvor geschriebenen PDFs bleiben, und keine Teildatei bleibt zurück
}
mcp-error-export-layouts = layouts exportiert die Layouts ohne Bahnen und passt deshalb nicht zu courses oder single_file; eines davon weglassen
mcp-error-export-written = { $error }. { $count ->
    [one] Das zuvor geschriebene PDF bleibt: { $files }
   *[other] Die { $count } zuvor geschriebenen PDFs bleiben: { $files }
}

# ---- Wortlaut für einen KI-Agenten (M5 Task 5): agent-<id> ersetzt <id> in den Ergebnissen des MCP-Servers, wo
# ---- der CLI-Text Optionen oder Befehle nennt. Nur Variablen von <id>.
agent-error-kind-unknown = Die Kartenart lässt sich aus der Datei nicht erkennen; kind als sprint, schoolyard oder forest angeben
agent-error-title-control = Der Titel darf keine Zeilenumbrüche, Tabulatoren oder anderen Steuer- oder unsichtbaren Formatzeichen enthalten
agent-error-no-course-file = courses und single_file brauchen eine Bahndatei, das Projekt nennt aber keine unter [sources] courses
agent-error-update-no-course-file = Das Projekt nennt keine Bahndatei unter [sources] courses; geben Sie sie als courses an.
agent-error-outside-project = { $path }: Ein Link führt aus dem Projektordner hinaus, deshalb wird dort nichts geschrieben; den Link durch einen echten Ordner ersetzen oder den Zielordner als out_dir angeben
agent-error-project-exists = { $path } gibt es schon; init_project überschreibt die Datei nicht
agent-init-kind-flag = Kartenart: { $kind }, wie mit kind angegeben.
agent-init-no-fit = Warnung: Weder auf A4 noch auf A3 zeigt ein Blatt die Karte im Maßstab 1:{ $scale } ohne Hinweise oder Fehler, deshalb bleibt das Projekt bei A4. check_project meldet Folgendes:
agent-init-courses-no-fit = Warnung: Kein A4- oder A3-Blatt zeigt die Karte bei 1:{ $scale } ohne Hinweise oder Fehler, deshalb bleibt Layout { $layout } bei A4. check_project meldet das.
agent-init-next = Als Nächstes check_project für { $path } aufrufen.
agent-init-next-with-notes = Als Nächstes check_project für { $path } aufrufen. Es meldet die Hinweise oben, bis das Layout geändert ist.
agent-note-number-conflict = Hinweis: Auf dem Blatt der Bahn „{ $course }“ überdeckt die Nummer von Posten { $control } { $conflicts }. Sie wird trotzdem dort gedruckt. { $proposal } Um diese Lage zu nutzen, rufen Sie numbers_accept mit course „{ $course }“, control „{ $control }“ und scope sheet oder layout_wide auf.{ $shared ->
        [yes] {" "}Mit scope sheet gilt die Korrektur für alle Bahnen mit dem Namen „{ $base }“.
       *[no] {""}
    }
agent-note-number-conflict-unsearched = Hinweis: Auf dem Blatt der Bahn „{ $course }“ überdeckt die Nummer von Posten { $control } { $conflicts }. Sie wird trotzdem dort gedruckt. Das Blatt hat seine Suchgrenze erreicht, deshalb gibt es keinen Vorschlag. Eine Lage setzen Sie mit numbers_accept, direction und gap.{ $shared ->
        [yes] {" "}Mit scope sheet gilt die Korrektur für alle Bahnen mit dem Namen „{ $base }“.
       *[no] {""}
    }
agent-error-numbers-no-course-file = numbers_accept braucht eine Bahndatei, das Projekt nennt aber keine unter [sources] courses
agent-error-numbers-no-proposal = für Posten { $control } auf dem Blatt der Bahn „{ $course }“ gibt es keinen Vorschlag, denn seine Nummer hat keinen Konflikt. Mit direction und gap setzen Sie eine Lage selbst.
agent-error-numbers-layout-conflict = der Vorschlag für Posten { $control } (Richtung { $direction }° mit { $gap } mm Abstand) stammt vom Blatt der Bahn „{ $course }“ und ist auf dem Layout { $layout } nicht für jede Bahn frei: Er hat einen Konflikt auf den Blättern von { $courses }. Nehmen Sie scope sheet, um statt des ganzen Layouts diese Bahn oder diesen Teil zu korrigieren (andere Varianten der Bahn und andere Bahnen gleichen Namens teilen diese Korrektur), oder geben Sie mit direction und gap eine Lage für alle selbst an. Die Projektdatei blieb unverändert.
agent-error-numbers-exists = die Projektdatei hat für Posten { $control } schon eine Korrektur für { $scope }. Ändern Sie sie in der Datei; numbers_accept legt nur neue an.
agent-error-numbers-value = direction braucht eine endliche Zahl, und gap muss größer als 0 und höchstens { $max } mm sein
agent-numbers-accepted = Korrektur für die Nummer von Posten { $control } für { $scope } in { $path } eingetragen: Richtung { $direction }° mit einem Abstand von { $gap } mm. Mit check_project sehen Sie das Ergebnis.
agent-descriptions-added = Platzierung { row-owner-of } in { $path } eingetragen: { $row }. Mit check_project sehen Sie das Ergebnis.
agent-descriptions-changed = Platzierung { row-owner-of } in { $path } geändert: { $row }. Mit check_project sehen Sie das Ergebnis.
agent-descriptions-accepted = Beschreibung { row-owner-of } in { $path } dort festgelegt, wo die Automatik sie hingesetzt hat: { $row }. Mit check_project sehen Sie das Ergebnis.
agent-error-descriptions-no-course-file = set_description_placement braucht eine Bahndatei, und das Projekt nennt keine unter [sources] courses
agent-error-descriptions-cell = cell_mm muss eine Zahl von { $min } bis { $max } mm sein
agent-error-descriptions-columns = columns muss eine ganze Zahl von 1 bis { $max } sein
agent-error-descriptions-at = at nimmt „auto“, den Text ECKE[:X,Y][:page|:frame] oder ein Objekt mit to, corner und offset_mm, und „{ $text }“ ist nichts davon. Die Ecken sind top_left, top, top_right, left, centre, right, bottom_left, bottom und bottom_right.
agent-error-descriptions-no-row = nichts zu übernehmen: Das Projekt hat keine Platzierungszeile für { row-owner }. Rufen Sie zuerst set_description_placement mit at auto auf.
agent-error-descriptions-no-spot = nichts zu übernehmen: Die Automatik hat für die Beschreibung { row-owner-of } keinen freien Platz gefunden. Mit check_project sehen Sie die Hinweise.
agent-error-masks-no-course-file = masks_window, und masks_corridor mit einer Bahn, brauchen eine Bahndatei, das Projekt nennt aber keine unter [sources] courses
agent-error-masks-id-taken = die Projektdatei hat schon eine Abdeckung „{ $id }“. Wählen Sie eine andere id, oder ändern Sie die Abdeckung in der Datei.
agent-error-masks-course-has-mask = { $part ->
        [0] die Bahn
       *[other] Teil { $part } der Bahn
    } „{ $course }“ wird schon mit der Abdeckung „{ $mask }“ gedruckt. assign_mask gibt { $part ->
        [0] ihr
       *[other] ihm
    } eine andere; masks_window und masks_corridor ersetzen sie nicht.
agent-error-masks-part-no-mask = die Zuordnung von Teil { $part } der Bahn „{ $course }“ hat no_mask = true, dieser Teil wird also ohne Abdeckung gedruckt. Rufen Sie das Werkzeug ohne assign auf und geben Sie dem Teil danach mit assign_mask die neue Abdeckung.
agent-error-masks-radius-for = jeder Eintrag von radius_for hat die Form CODE=MM, etwa 35=20, und „{ $text }“ ist nicht so geschrieben
agent-error-masks-selection = controls nimmt Postencodes mit Kommas dazwischen (31,32,35) oder einen Bereich von Postennummern (3-6), und „{ $text }“ ist keins von beidem
agent-error-masks-radius-unselected = Posten { $control } bekommt kein Fenster, deshalb kann radius_for seinen Radius nicht setzen
agent-error-masks-windows-too-close = { $stops } liegen auf dem Papier nur { $distance } mm auseinander, zu nah für zwei Fenster mit mindestens { $min } mm Radius und { $gap } mm Abstand dazwischen. { $leave ->
        [start] Lassen Sie den Start mit no_start weg oder den Posten, indem Sie in controls nur die anderen nennen
        [finish] Lassen Sie das Ziel mit no_finish weg oder den Posten, indem Sie in controls nur die anderen nennen
        [start-finish] Lassen Sie den Start mit no_start oder das Ziel mit no_finish weg
       *[controls] Lassen Sie einen der beiden weg, indem Sie in controls nur die anderen nennen
    }{ $max_gap ->
        [none] .
       *[other] , oder setzen Sie gap auf { $max_gap } oder weniger.
    }
agent-error-masks-points = points nimmt Punkte als x,y;x,y;… in Karten-mm mit y nach oben, Dezimalstellen mit Punkt, und „{ $text }“ ist keine solche Liste
agent-error-masks-scales = die Layouts drucken in verschiedenen Maßstäben ({ $scales }), und die Breite ist in Druck-mm angegeben. Geben Sie course an, damit die Breite dem Layout dieser Bahn folgt.
agent-masks-no-start-finish = { $which ->
        [start] Der Start hat kein Fenster, deshalb nennt check_project ihn. Ohne no_start bekommt er eins.
        [finish] Das Ziel hat kein Fenster, deshalb nennt check_project es. Ohne no_finish bekommt es eins.
       *[both] Start und Ziel haben kein Fenster, deshalb nennt check_project sie. Ohne no_start und no_finish bekommen sie eins.
    }
agent-masks-not-assigned = Noch nutzt keine Bahn sie. assign_mask ordnet sie einer Bahn zu.
agent-masks-run-check = Mit check_project sehen Sie das Ergebnis.
agent-note-mask-unused = Zur Information: Keine Bahn nutzt die Abdeckung „{ $id }“. assign_mask ordnet sie einer Bahn zu; wer sie nicht mehr braucht, löscht ihren Eintrag [[masks]] in der Projektdatei.

# ---- edit (M6 Task 2) ----
edit-about = Öffnet ein Projekt zum Bearbeiten in einer Seite im Browser.
edit-no-browser = Gibt die Adresse aus und öffnet den Browser nicht.
edit-listening = Der Editor läuft unter { $url }. Zum Beenden Strg+C drücken oder im Browser auf „Fertig“ klicken.
help-edit-port = Port auf 127.0.0.1; bei 0 wählt das System einen freien.
error-serve = der Editor konnte nicht gestartet werden oder ist abgebrochen

# ---- editor page (M6 Task 3); the page gets every editor-* and suite-* message through api/texts ----
suite-banner-dismiss = Schließen
editor-page-title = freemapper-print Editor
editor-pane-tree = Projekt
editor-tree-label = Teile des Projekts
editor-pane-sheet = Blattvorschau
editor-pane-props = Eigenschaften
editor-props-heading = Eigenschaften
editor-props-empty = Nichts ausgewählt.
editor-notices-heading = Hinweise
editor-notices-empty = Keine Hinweise.
editor-toolbar-label = Blatt
editor-menu-file = Datei
editor-menu-edit = Bearbeiten
editor-menu-view = Ansicht
editor-menu-export = Export
editor-menu-done = Fertig
editor-menu-undo = Rückgängig
editor-menu-redo = Wiederholen
editor-menu-zoom-in = Vergrößern
editor-menu-zoom-out = Verkleinern
editor-menu-zoom-fit = Ganze Seite
editor-status-ready = Bereit.
editor-status-closed = Der Editor ist beendet. Das Fenster kann geschlossen werden.
editor-closed-heading = Der Editor ist beendet
editor-status-lost = Die Verbindung zum Editor ist abgebrochen.
editor-status-project = Projekt
editor-status-scale = Maßstab
editor-status-page = Seite

# ---- editor page: project tree and sheet preview (M6 Task 4) ----
editor-tree-sources = Quellen
editor-tree-layouts = Layouts
editor-tree-masks = Masken
editor-tree-shared = Gemeinsame Elemente
editor-tree-assignments = Zuordnungen
editor-source-map = Karte: { $file }
editor-source-courses = Bahnen: { $file }
editor-layout-item = { $id } ({ $paper }, 1:{ $scale })
editor-mask-item-one = { $id } (1 Polygon)
editor-mask-item-other = { $id } ({ $n } Polygone)
editor-element-item = { $id } ({ $kind })
editor-assignment-item = { $course } auf { $layout }
editor-assignment-item-mask = { $course } auf { $layout } mit { $mask }
editor-kind-title-block = Titelblock
editor-kind-text = Text
editor-kind-logo = Logo
editor-kind-scale-check-bar = Maßstabsleiste
editor-kind-credit-line = Namensnennung
editor-kind-copyright-line = Quellenangaben
editor-kind-control-descriptions = Postenbeschreibung
editor-kind-footer = Fußzeile
editor-course-label = Bahn
editor-layout-label = Layout
editor-course-none = Keine Bahn, nur das Layout
editor-no-courses-hint = Das Projekt hat keine Bahndatei. Das Blatt zeigt das Layout ohne Bahn.
editor-sheet-loading = Das Blatt wird gezeichnet.
editor-sheet-drawn = Das Blatt ist gezeichnet.
editor-sheet-failed = Das Blatt konnte nicht gezeichnet werden.
editor-field-id = Kennung
editor-field-paper = Papier
editor-field-orientation = Ausrichtung
editor-field-scale = Druckmaßstab
editor-field-polygons = Polygone
editor-field-layout = Layout
editor-field-course = Bahn
editor-field-controls = Posten
editor-field-masks = Masken
editor-field-file = Datei
editor-pick-element = Element { $id }
editor-pick-number = Nummer des Postens { $id }
editor-pick-map-object = Kartenobjekt Nr. { $id } im Blatt
editor-pick-mask = Maske { $id }
editor-pick-nothing = Hier ist nichts.
editor-status-reloaded = Die Projektdatei hat sich geändert. Die Seite zeigt den neuen Stand.
editor-status-scale-value = 1:{ $scale }

# ---- editor: answers to a write (M6 Task 5) ----
edit-stale = Die Projektdatei hat sich geändert, seit diese Seite sie zuletzt gelesen hat. Laden Sie sie neu, bevor Sie etwas ändern.
edit-sheet-changed = Die Karte, die Bahndatei oder eine andere Datei des Projekts hat sich geändert, seit dieses Blatt gezeichnet wurde. Es wurde nichts geschrieben. Das Blatt wird jetzt neu gezeichnet. Machen Sie die Änderung danach noch einmal.
edit-changed-outside = Die Projektdatei wurde außerhalb des Editors geändert, darum ist hier mit Rückgängig und Wiederholen Schluss. Laden Sie sie neu.
edit-nothing-undo = Es gibt nichts zum Rückgängigmachen.
edit-nothing-redo = Es gibt nichts zum Wiederholen.
edit-logo-outside = Eine Logodatei muss im Projektordner liegen.
edit-no-sheet = Das Projekt hat kein Blatt „{ $name }“ mehr. Die Bahndatei oder die Projektdatei wurde geändert. Wählen Sie ein anderes Blatt.
edit-no-element = Das Blatt hat kein Element { $id }.
edit-no-number = Das Blatt hat keine Nummer für Posten { $id }.

# ---- editor page: edits, forms, moving (M6 Tasks 5 and 6) ----
editor-reload = Neu laden
editor-changed-outside = Die Projektdatei wurde außerhalb des Editors geändert.
editor-status-changed = Geändert.
editor-status-undone = Rückgängig gemacht.
editor-status-redone = Wiederholt.
editor-status-refused = Die Änderung wurde nicht vorgenommen.
editor-form-apply = Übernehmen
editor-form-number-error = Geben Sie eine Zahl ein.
editor-form-scale-error = Geben Sie eine ganze Zahl ein oder lassen Sie das Feld leer für den Kartenmaßstab.
editor-layout-form-heading = Layout { $id }
editor-field-free-page = Freie Seitengröße
editor-field-page-width = Seitenbreite (mm, Hochformat)
editor-field-page-height = Seitenhöhe (mm, Hochformat)
editor-field-margin = Breite des Passepartouts (mm)
editor-field-border = Breite der Rahmenlinie (mm)
editor-field-north-lines = Nordlinien
editor-field-score-points = Punkte in Score-Nummern
editor-option-score-off = Nur Code
editor-option-score-dash = Code-Punkte (33-5)
editor-option-score-parentheses = Code(Punkte) (33(5))
editor-field-view = Trainingsansicht
editor-view-placeholder = ganze Karte; z. B. no-paths+no-north-lines
editor-scale-placeholder = Kartenmaßstab
editor-option-auto = Automatisch
editor-option-never = Nie
editor-option-portrait = Hochformat
editor-option-landscape = Querformat
editor-field-anchor-to = Bezug
editor-anchor-page = Seite
editor-anchor-map-frame = Kartenrahmen
editor-field-corner = Ecke oder Kante
editor-corner-top-left = Oben links
editor-corner-top = Oben
editor-corner-top-right = Oben rechts
editor-corner-left = Links
editor-corner-centre = Mitte
editor-corner-right = Rechts
editor-corner-bottom-left = Unten links
editor-corner-bottom = Unten
editor-corner-bottom-right = Unten rechts
editor-field-offset-x = Abstand quer (mm)
editor-field-offset-y = Abstand senkrecht (mm)
editor-field-lines = Zeilen, eine pro Reihe
editor-field-size = Schriftgröße (pt)
editor-field-box-white = Weißer Kasten hinter dem Text
editor-field-logo-file = Bilddatei, relativ zur Projektdatei
editor-field-logo-width = Gedruckte Breite (mm)
editor-field-cell = Zellengröße (mm)
editor-placeholders-label = Platzhalter:
editor-move-shared-title = Gemeinsames Element verschieben?
editor-move-shared-body = { $id } gehört zu jedem Layout. Wenn Sie es verschieben, verschiebt es sich in allen.
editor-confirm-move = Verschieben
editor-cancel = Abbrechen
editor-pick-footer = Die Fußzeile
editor-description-heading = Postenbeschreibung der Bahn { $course }
editor-description-position = Lage
editor-description-auto = Automatisch
editor-description-auto-none = Automatisch, kein freier Platz gefunden
editor-description-fixed = Fest
editor-description-from-element = Wo das Element des Layouts sie hinsetzt
editor-description-size = Gedruckte Größe
editor-description-size-value = Zellen von { $cell } mm, Kasten { $width } × { $height } mm
editor-description-size-box = Kasten { $width } × { $height } mm
editor-description-not-shown = Nicht auf diesem Blatt
editor-description-on-back = Auf einer Rückseite
editor-description-to-auto = Wieder automatisch
editor-description-find-spot = Automatisch platzieren
editor-description-fallback = Wenn kein Platz frei ist
editor-fallback-warn = Trotzdem drucken und warnen
editor-fallback-omit = Weglassen
editor-fallback-back = Auf eine Rückseite drucken
editor-description-min-cell = Die Automatik verkleinert die Zellen auf nicht weniger als { $mm } mm (min_cell_mm in der Projektdatei).
editor-description-cell = Startgröße der Zellen (mm)
editor-description-hint = Ziehen Sie den Kasten oder verschieben Sie ihn mit den Pfeiltasten, um ihm auf dem Blatt dieser Bahn eine feste Lage zu geben. Das Element des Layouts bleibt, wo es ist.
editor-description-hint-other-layout = Dieses Blatt zeigt die Bahn auf einem anderen Layout. Um ihre Postenbeschreibung zu ziehen, wählen Sie das Layout der Bahn, { $layout }. Die Knöpfe und Felder hier ändern trotzdem die Platzierungszeile der Bahn, und die gilt auf jedem Layout.
editor-description-hint-no-row = Das Element des Layouts setzt diesen Kasten. Damit die Bahn eine eigene Platzierung bekommt, wählen Sie Automatisch platzieren oder ziehen Sie den Kasten. Danach lassen sich die Ausweichregel und die Startgröße der Zellen einstellen.
edit-no-description = Das Blatt der Bahn { $id } hat keine Postenbeschreibung zum Verschieben.
edit-description-other-layout = Die Postenbeschreibung der Bahn { $id } lässt sich nur auf dem Blatt ihres eigenen Layouts verschieben. Wählen Sie zuerst dieses Layout.
editor-tree-layout-elements = Elemente des Layouts { $id }
editor-layout-item-free = { $id } ({ $w } × { $h } mm, 1:{ $scale })
editor-menu-masks = Masken
editor-menu-mask-window = Fenstermaske
editor-menu-mask-corridor = Korridormaske
editor-conflicts-heading = Postennummern im Konflikt
editor-number-accept = Vorschlag annehmen
editor-number-own = Lage eingeben
editor-number-direction = Richtung (Grad, 0 ist Osten, gegen den Uhrzeigersinn)
editor-number-gap = Abstand zum Kreis (mm auf dem Papier)
editor-number-set = Lage setzen
editor-number-hint = Sie können eine Nummer auch auf dem Blatt ziehen. Hier tippen Sie die Lage stattdessen ein.
editor-scope-title = Wofür gilt die Lage?
editor-scope-body = Sie setzen die Nummer von Posten { $control } auf dem Blatt { $sheet }.
editor-scope-label = Gilt für
editor-scope-layout = Alle Blätter des Layouts { $layout }
editor-scope-sheet = Nur dieses Blatt
editor-scope-sheet-part-variations = Teil { $part } jeder gedruckten Variante von { $course }
editor-scope-sheet-variations = Jede gedruckte Variante von { $course }
editor-scope-sheet-namesakes = Alle Bahnen mit dem Namen { $course }
editor-scope-sheet-part-namesakes = Teil { $part } aller Bahnen mit dem Namen { $course }
editor-leave-title = Arbeit verwerfen?
editor-leave-body = Der Maskenmodus enthält Arbeit, die Sie noch nicht angewendet haben, eine Korridorlinie oder gewählte Posten. Wenn Sie weitermachen, geht sie verloren.
editor-leave-discard = Verwerfen
editor-leave-keep = Weiterarbeiten
editor-mask-draw-hint = Gezeichnet wird nur mit der Maus. Ohne Maus nutzen Sie die Felder darunter.
editor-mask-no-course = Keine Bahn
editor-mask-controls = Posten
editor-mask-controls-hint = Codes wie 31,32 oder Plätze wie 2-5. Klicken Sie auf dem Blatt eine Nummer an, um ihren Posten aufzunehmen oder zu entfernen. Leer heißt alle Posten.
editor-mask-radius = Radius (mm auf dem Papier)
editor-mask-radius-for = Eigener Radius, etwa 35=20
editor-mask-gap = Abstand zwischen den Fenstern (mm auf dem Papier)
editor-mask-no-start = Kein Fenster am Start
editor-mask-no-finish = Kein Fenster am Ziel
editor-mask-id = Kennung der Maske (frei)
editor-mask-assign = Bahn mit dieser Maske drucken
editor-mask-window-heading = Fenstermaske
editor-mask-window-add = Fenstermaske anlegen
editor-mask-stop = Beenden
editor-mask-click-number = Klicken Sie die Nummer eines Postens an.
editor-mask-needs-courses = Eine Fenstermaske braucht eine Bahndatei.
editor-mask-corridor-heading = Korridormaske
editor-mask-corridor-add = Korridormaske anlegen
editor-mask-discard = Linie verwerfen
editor-mask-points = Punkte als x,y;x,y in Karten-mm, y nach oben
editor-mask-points-hint = Klicken Sie die Punkte auf dem Blatt an und den letzten doppelt. Oder tippen Sie sie hier ein; getippte Punkte gelten dann statt der gezeichneten.
editor-mask-points-drawn = { $n } Punkte gezeichnet.
editor-mask-points-error = Zeichnen Sie mindestens zwei Punkte oder tippen Sie sie ein.
editor-mask-width = Breite (mm auf dem Papier)
editor-mask-assign-heading = Mit Maske { $id } drucken
editor-mask-assign-button = Der Bahn zuweisen
editor-mask-unassign = Bahn ohne Maske drucken
editor-mask-assign-part = Teil mit dieser Maske drucken
editor-mask-assign-button-part = Dem Teil zuweisen
editor-mask-unassign-part = Teil ohne Maske drucken
editor-sheet-part = { $name } (Teil { $part } von { $course })
editor-sheet-variation = { $name } (Variante { $code } von { $course })
editor-sheet-twin = { $name } (Nr. { $n } dieses Namens)
editor-assignment-part = { $course }, Teil { $part }
editor-assignment-item-no-mask = { $course } auf { $layout } ohne Maske
editor-assignment-item-inherited = { $course } auf { $layout }, aus der Zeile der Bahn
editor-field-part = Teil
editor-value-from-course = { $value }, aus der Zeile der Bahn
editor-value-no-mask = keine
editor-part-applies = Das ändert nur Teil { $part } der Bahn { $course }.
editor-part-applies-namesakes = Das ändert Teil { $part } der Bahn { $course }.
editor-part-applies-variations = Das ändert Teil { $part } in jeder gedruckten Variante der Bahn { $course }.
editor-applies-variations = Das ändert jede gedruckte Variante der Bahn { $course }.
editor-applies-namesakes = In der Bahndatei tragen mehrere Bahnen diesen Namen. Die Änderung gilt für alle.
editor-part-mask-own = Die Zeile des Teils nennt die Maske { $mask }.
editor-part-mask-off = Die Zeile des Teils schaltet die Maske der Bahn aus.
editor-part-mask-inherited = Für den Teil ist keine Maske eingestellt. Er wird mit der Maske { $mask } aus der Zeile der Bahn gedruckt.
editor-part-mask-none = Weder der Teil noch seine Bahn hat eine Maske.
editor-mask-white-outs = Hier gelten die Abdeckflächen der Bahndatei: { $masks }.
editor-mask-dropped = Das Blatt hat sich geändert, darum ist die angefangene Maske verworfen. Beginnen Sie sie neu.
editor-description-heading-part = Postenbeschreibung von Teil { $part } der Bahn { $course }
editor-description-hint-inherited = Diese Platzierung kommt aus der Zeile der Bahn. Ihre erste Änderung hier legt eine Zeile für den Teil an. Die Zeile der Bahn bleibt, wie sie ist.
editor-description-hint-no-row-part = Das Element des Layouts setzt diesen Kasten. Damit der Teil eine eigene Platzierung bekommt, wählen Sie Automatisch platzieren oder ziehen Sie den Kasten. Danach lassen sich die Ausweichregel und die Startgröße der Zellen einstellen.
editor-description-hint-other-layout-part = Dieses Blatt zeigt den Teil auf einem anderen Layout. Um seine Postenbeschreibung zu ziehen, wählen Sie das Layout des Teils, { $layout }. Die Knöpfe und Felder hier ändern trotzdem die Platzierungszeile des Teils, und die gilt auf jedem Layout.
editor-numbers-none = Dieses Blatt hat keine Postennummern.

edit-ended = Der Editor ist beendet. Die Projektdatei ist { $path }.
editor-export-running = Es läuft schon ein Export. Warten Sie ab oder halten Sie ihn an.
editor-menu-check = Alle Blätter prüfen
editor-menu-export-single = Alle Bahnen als ein PDF
editor-menu-export-sheet = Dieses Blatt als PDF
editor-menu-export-all = Alle Blätter als PDFs
editor-export-title = PDFs exportieren
editor-export-what-sheet = Dieses Blatt: { $name }
editor-export-what-all = Alle Blätter, je ein PDF
editor-export-what-single = Alle Bahnen auf den Seiten eines PDFs
editor-export-dir = Ordner für die PDFs
editor-export-dir-hint = Der volle Pfad eines Ordners, den es gibt, zum Beispiel /Users/anna/pdfs auf einem Mac oder C:\Users\Anna\pdfs unter Windows. Der Browser kann keinen Ordner wählen, darum tippen Sie ihn ein.
editor-export-go = Exportieren
editor-export-stop = Anhalten
editor-export-close = Schließen
editor-export-no-dir = Tippen Sie zuerst den Ordner ein.
editor-export-running-status = Export läuft: { $pages } fertig, zuletzt { $name }.
editor-export-starting = Export läuft.
editor-export-done = Export fertig.
editor-export-stopped = Export angehalten.
editor-export-failed = Der Export ist fehlgeschlagen.
editor-export-files = Dateien in { $dir }
editor-export-file = { $name }, { $kb } KiB
editor-export-file-single = { $name }, { $kb } KiB, { $pages } Seiten
editor-export-notes = Hinweise
editor-check-running = Die Blätter werden geprüft.
editor-check-failed = Die Prüfung ist fehlgeschlagen.
editor-check-clear = Alle Blätter sind in Ordnung.
editor-check-attention = Einige Blätter brauchen einen Blick.
editor-check-file = Bahndatei
editor-check-map-file = Kartendatei
editor-severity-info = Info
editor-severity-warning = Warnung
editor-severity-error = Fehler
editor-export-relative = Der Ordner { $path } ist kein vollständiger Pfad. Tippen Sie ihn von der Wurzel an, zum Beispiel /Users/anna/pdfs oder C:\Users\Anna\pdfs.

# ---- update (ADR 0060) ----
update-about = Eine neuere freemapper-print-Version aus den GitHub-Releases installieren, nach Rückfrage. Ein aus dem Quellcode gebautes freemapper-print nennt stattdessen den Weg zum Aktualisieren.
help-update-check = Nur prüfen: Exit-Code 10, wenn es eine neuere Version gibt, 0, wenn diese aktuell ist.
help-update-yes = Ohne Rückfrage installieren; nötig, wenn die Eingabe kein Terminal ist.
help-update-version = Diese Version (x.y.z) statt der neuesten installieren, auch eine ältere.
help-update-rollback = Zur Version zurückkehren, die die letzte Aktualisierung ersetzt hat.
help-update-mode = Festlegen, was die tägliche Prüfung tut, wenn sie eine neuere Version findet (Standard: notify). Funktioniert in jedem Build, weil nur die Einstellung geschrieben wird.
update-source-build = Dieses freemapper-print wurde aus dem Quellcode gebaut oder von einem Release ohne signierte Aktualisierungen. Die neueste Version gibt es unter https://github.com/HenryJobst/freemapper-print/releases/latest, oder aktualisieren Sie den Quellcode mit git pull und cargo build --release --locked.
update-current = freemapper-print { $version } ist aktuell.
update-available = freemapper-print { $new } ist verfügbar (Sie haben { $old }), erschienen am { $released }.
update-details =
    Versionshinweise: { $notes }
    Download: { $size } MB
update-decimal-separator = ,
update-ask = Jetzt installieren? [j/N]
update-not-installed = Es wurde nichts installiert.
update-needs-yes = Die Eingabe ist kein Terminal, deshalb kann freemapper-print vor der Installation nicht fragen. Mit freemapper-print update --yes wird ohne Rückfrage installiert.
update-installing = freemapper-print { $version } wird geladen und geprüft
update-done = freemapper-print wurde von { $old } auf { $new } aktualisiert. Versionshinweise: { $notes }
update-mcp-needs-confirm = Es wurde nichts installiert. Fragen Sie zuerst die Person und rufen Sie install_update erst nach ihrer Zustimmung mit confirm: true auf.
agent-update-source-build = Dieses freemapper-print wurde aus dem Quellcode gebaut oder von einem Release ohne signierte Aktualisierungen, deshalb können die Update-Werkzeuge nichts installieren. Sagen Sie der Person, dass sie die neueste Version unter https://github.com/HenryJobst/freemapper-print/releases/latest holen oder in ihrem Klon git pull und cargo build --release --locked ausführen soll.
update-mcp-restart = Ein laufender MCP-Server behält die alte Version, bis der KI-Assistent ihn neu startet.
update-mcp-restart-now = Starten Sie den freemapper-print-MCP-Server jetzt neu, denn er läuft noch mit der alten Version.
update-rolled-back = Zurück zu freemapper-print { $version }. Die verlassene Version liegt als { $path } bereit.
update-not-writable = In den Programmordner { $path } kann nicht geschrieben werden, und freemapper-print fragt nicht nach Administratorrechten. Entpacken Sie die neue Version dort von Hand oder verschieben Sie freemapper-print in einen Ordner, in den Sie schreiben dürfen.
update-too-old = freemapper-print { $new } lässt sich nicht durch die Selbstaktualisierung von { $old } installieren. Installieren Sie { $needed } oder neuer von Hand, siehe { $notes }
update-busy = Im Programmordner läuft schon eine Aktualisierung oder ein Zurücksetzen (Sperrdatei { $path }). Warten Sie, bis der Vorgang beendet ist, und versuchen Sie es dann erneut.
update-bad-signature = Die neue Version ließ sich nicht verifizieren ({ $error }). Es wurde nichts installiert.
update-no-manifest = Die neueste Version kann sich nicht selbst installieren (ihr fehlt das Aktualisierungsmanifest). Laden Sie sie von { $page } herunter.
update-no-manifest-version = Die Version { $version } gibt es nicht, oder sie kann sich nicht selbst installieren (ihr fehlt das Aktualisierungsmanifest); siehe { $page }
update-no-asset = Die neue Version enthält kein Programm für dieses System ({ $platform }). Es wurde nichts installiert. Suchen Sie auf { $page } nach einem passenden Build.
update-no-previous = Es gibt keine vorherige Version, zu der zurückgekehrt werden kann ({ $path } fehlt).
update-failed = Die Aktualisierung ist fehlgeschlagen: { $error }
update-mode-set = Aktualisierungsmodus { $mode } in { $path } gespeichert.
update-mode-env = FREEMAPPER_PRINT_UPDATE={ $value } hat Vorrang vor dieser Einstellung, solange die Variable gesetzt ist.
update-mode-failed = { $path } ließ sich nicht schreiben: { $error }
update-notice = freemapper-print { $new } ist verfügbar (Sie haben { $old }). Aktualisieren mit: freemapper-print update
update-applies-next-start = Die neue Version gilt ab dem nächsten Start von freemapper-print.
update-install-failed = Warnung: freemapper-print { $new } wurde nicht installiert: { $error }
update-note-manual = freemapper-print { $new } ist verfügbar (Sie haben { $old }), aber freemapper-print update kann es nicht installieren. Installieren Sie { $needed } oder neuer von Hand, siehe { $notes }
update-note-bad-signature = Warnung: Die neueste freemapper-print-Version ließ sich nicht verifizieren ({ $error }). Es wurde nichts installiert.
agent-update-notice = Hinweis für die Nutzerin oder den Nutzer: freemapper-print { $new } ist verfügbar (dies ist { $old }). Fragen Sie zuerst nach, bevor Sie install_update aufrufen.
agent-update-note-manual = Hinweis für die Nutzerin oder den Nutzer: freemapper-print { $new } ist verfügbar (dies ist { $old }), aber install_update kann es nicht installieren. Installieren Sie { $needed } oder neuer von Hand, siehe { $notes }
agent-update-note-bad-signature = Hinweis für die Nutzerin oder den Nutzer: Die neueste freemapper-print-Version ließ sich nicht verifizieren ({ $error }). Es wurde nichts installiert. Sagen Sie das der Person, und installieren Sie die Version nicht auf anderem Weg.
update-no-config-dir = Dieses System hat keinen Ordner für Einstellungen; setzen Sie FREEMAPPER_PRINT_CONFIG_DIR.

## Papierrahmen

frames-about = Legt für jeden Papierrahmen, den freemapper zur Karte führt, ein Layout an und meldet, was es getan hat.
frames-after-content = Die Rahmen stehen in templates/paper-frame.omap neben der Karte. Jeder wird zu einem Layout mit seinem Papier und seiner Ausrichtung, auf den Rahmen zentriert und im Kartenmaßstab gedruckt, sodass das gedruckte Blatt der Rahmen ist. Ein Layout, das einen Rahmen schon druckt, bleibt unberührt; kein Layout wird geändert oder ersetzt. Andere Papiere als A4 und A3 werden freie Seiten. Eine OCAD-Datei (.ocd) hat keine Rahmen, der Befehl fügt für sie kein Layout hinzu.
help-frames-dry-run = Nur nennen, welche Layouts angelegt würden; nichts schreiben.
frames-none = Die Karte hat keine Papierrahmen.
frames-added = Layout { $layout } angelegt: { $width } × { $height } mm hoch, Druckmaßstab 1:{ $scale }.
frames-would-add = Würde Layout { $layout } anlegen: { $width } × { $height } mm hoch, Druckmaßstab 1:{ $scale }.
frames-present = Schon von einem Layout gedruckt: { $layouts }.
frames-skipped = Papierrahmen ohne brauchbare Tags oder Linie ausgelassen: { $count }.
error-read-frames = Die Papierrahmen in { $path } konnten nicht gelesen werden
init-frames = Die Karte hat Papierrahmen. Dafür { $count ->
        [one] wurde 1 Layout
       *[other] wurden { $count } Layouts
    } angelegt: { $layouts }.
editor-frames-button = Papierrahmen als Layouts anlegen
editor-frames-hint = Legt für jeden Papierrahmen, den freemapper zur Karte führt, ein Layout an. Ein Layout, das einen Rahmen schon druckt, bleibt unverändert. Mit „Rückgängig“ verschwinden die neuen Layouts wieder.
editor-frames-none = Die Karte hat keine Papierrahmen.
editor-frames-result = { $added ->
        [0] Kein neues Layout; alle { $found } Papierrahmen werden schon gedruckt.
        [one] 1 Layout für die { $found } Papierrahmen angelegt: { $layouts }.
       *[other] { $added } Layouts für die { $found } Papierrahmen angelegt: { $layouts }.
    }

start-console-line = Die Startseite öffnet sich im Browser unter { $url }. Strg+C beendet das Programm.
start-press-enter = Drücken Sie die Eingabetaste, um dieses Fenster zu schließen.
start-error-relative-path = Datei- und Ordnerpfade vollständig angeben, vom Wurzelverzeichnis des Laufwerks an.
start-error-kind = Die Kartenart muss sprint, schoolyard oder forest sein.
start-error-browse-kinds = Die Art der Dateien muss omap, courses oder folder sein.
start-error-map-missing = Geben Sie die Karte an.
start-browse-not-absolute = Der Ordnerpfad muss absolut sein.
start-browse-dotted = Der Ordnerpfad darf kein „..“ enthalten.
start-browse-not-folder = Dieser Pfad ist kein Ordner.
start-browse-unreadable = Der Ordner lässt sich nicht lesen.
start-browse-unreadable-why = Der Ordner lässt sich nicht lesen: { $why }.
start-browse-denied = Zugriff verweigert
start-browse-missing = er existiert nicht
start-place-documents = Dokumente
start-place-home = Persönlicher Ordner
start-recent-write-failed = Die Liste der zuletzt geöffneten Projekte konnte nicht gespeichert werden: { $reason }

# The start view of the editor page (the program started without arguments).
editor-start-heading = Start
editor-start-recent-heading = Zuletzt geöffnet
editor-start-recent-empty = Noch keine zuletzt geöffneten Projekte.
editor-start-open-heading = Projekt öffnen
editor-start-open-button = Projektordner wählen…
editor-start-create-heading = Projekt anlegen
editor-start-map = Karte (.omap oder .ocd)
editor-start-courses = Bahnen (optional)
editor-start-folder = Projektordner
editor-start-none = Nichts gewählt
editor-start-choose = Wählen…
editor-start-clear = Entfernen
editor-start-create = Projekt anlegen
editor-start-done = Fertig
editor-start-kind-question = Welche Art Karte ist das?
editor-start-kind-sprint = Sprint
editor-start-kind-schoolyard = Schulhof
editor-start-kind-forest = Wald
editor-start-exists = In diesem Ordner liegt schon ein Projekt.
editor-start-open-existing = Dieses Projekt öffnen
editor-start-picker-omap = Karte wählen
editor-start-picker-courses = Bahndatei wählen
editor-start-picker-folder = Ordner wählen
editor-start-picker-places = Orte
editor-start-picker-up = Eine Ebene hoch
editor-start-picker-use = Diesen Ordner nehmen
editor-start-picker-empty = Hier gibt es nichts zu wählen.

## init --update
help-init-update = Nimmt auf, was in der Bahndatei neu ist, und trägt es in das vorhandene Projekt im Ordner ein: ein Layout für jeden Druckmaßstab, den noch kein Bahnlayout hat, und eine Zuordnung für jede Bahn, die noch keine hat. Auch eine neue Bahn mit neuem Maßstab ist neu; eine schon zugeordnete Bahn bleibt, wie sie ist. Sonst ändert sich nichts. Ohne --map, --title und --kind.
help-init-dry-run = Mit --update: nur sagen, was hinzukäme; nichts schreiben.
update-layout-added = Layout { $layout } hinzugefügt: { $paper }, Passepartout { $margin } mm, Druckmaßstab 1:{ $scale }.
update-layout-would-add = Würde Layout { $layout } hinzufügen: { $paper }, Passepartout { $margin } mm, Druckmaßstab 1:{ $scale }.
update-assigned = „{ $course }“ ist { $layout } zugewiesen.
update-would-assign = „{ $course }“ würde { $layout } zugewiesen.
update-present = { $count ->
        [one] Eine Bahn war schon zugewiesen.
       *[other] { $count } Bahnen waren schon zugewiesen.
    }
update-stale-no-course = Hinweis: Das Projekt weist „{ $course }“ zu, aber die Bahndatei hat diese Bahn nicht. Nichts wurde entfernt.
update-stale-scale = Hinweis: „{ $course }“ druckt auf { $layout } bei 1:{ $layout_scale }, laut Bahndatei 1:{ $file_scale }. Nichts wurde geändert. Soll die Bahn ein anderes Layout bekommen, löschen Sie ihre Zuordnung in der Projektdatei und rufen Sie init --update noch einmal auf.
update-nothing-new = Nichts ist neu: Jede Bahn hat eine Zuordnung.
update-dry-run = Probelauf, nichts geschrieben.
error-update-course-file-missing = Die Bahndatei des Projekts ({$project}) fehlt, und {$given} ist eine andere Datei. Legen Sie die alte Datei wieder an, oder ändern Sie [sources] courses in der Projektdatei von Hand auf die neue.
error-update-changed-meanwhile = Die Projektdatei { $path } hat sich geändert, während sie aktualisiert wurde: Eine Tabelle, die init --update hinzufügen wollte, steht jetzt schon darin. Das Programm überschreibt nichts. Sehen Sie sich die Datei an und rufen Sie init --update noch einmal auf.
error-update-stopped = Die Aktualisierung von { $path } ist unterwegs stehen geblieben. Schon geschrieben: { $sources ->
        [yes] [sources] courses, { $layouts } Layouts und { $assignments } Zuordnungen.
       *[other] { $layouts } Layouts und { $assignments } Zuordnungen.
    } Die Datei lässt sich weiter laden. Grund: { $cause } Beheben Sie ihn und rufen Sie init --update noch einmal auf; es ergänzt, was fehlt.
agent-error-update-stopped = Die Aktualisierung von { $path } ist unterwegs stehen geblieben. Schon geschrieben: { $sources ->
        [yes] [sources] courses, { $layouts } Layouts und { $assignments } Zuordnungen.
       *[other] { $layouts } Layouts und { $assignments } Zuordnungen.
    } Die Datei lässt sich weiter laden. Grund: { $cause } Beheben Sie ihn und rufen Sie update_project noch einmal auf; es ergänzt, was fehlt.
agent-update-stale-scale = Hinweis: „{ $course }“ druckt auf { $layout } bei 1:{ $layout_scale }, laut Bahndatei 1:{ $file_scale }. Nichts wurde geändert. Soll die Bahn ein anderes Layout bekommen, löschen Sie ihre Zuordnung in der Projektdatei und rufen Sie update_project noch einmal auf.
update-sources-added = Bahndatei unter [sources] courses eingetragen: { $path }.
update-sources-would-add = Würde die Bahndatei unter [sources] courses eintragen: { $path }.
agent-error-variant-needs-one-course = variants braucht genau einen Eintrag in courses
agent-error-variant-part = variants nimmt ganze Varianten, und { $code } nennt einen Teil davon. Um nur diesen Teil zu exportieren, geben Sie „{ $name }“ in courses an und lassen Sie variants weg.
agent-error-variant-sheet = variants braucht eine Bahn mit Gabelungen oder Schleifen, und „{ $name }“ ist nur ein Teil oder eine Variante. Zum Exportieren geben Sie „{ $name }“ in courses an und lassen Sie variants weg.
agent-error-variant-sheet-course = Einzelne Varianten der Bahn „{ $course }“ wählen Sie mit „{ $course }“ in courses und ihren Codes in variants.
agent-error-variant-plain-course = die Bahn „{ $course }“ hat keine Gabelungen oder Schleifen und damit keine Varianten für variants
agent-error-variant-too-many = variants verlangt { $count } Varianten der Bahn „{ $course }“, in einem Lauf werden aber höchstens { $max } gedruckt
agent-error-nothing-chosen = die Bahn „{ $course }“ hat { $saturated ->
        [yes] mehr als 18 Trillionen
       *[other] { $count }
    } Varianten, und keine ist gewählt; die ersten Codes sind { $codes }. Gewählt wird mit variants und „{ $course }“ als einzigem Eintrag in courses oder mit variations = ["…"] in ihrer Zuordnung [[assignments]].
agent-note-course-variations = Hinweis: Die Bahn „{ $course }“ hat { $count } Varianten (Gabelungen oder Schleifen in Purple Pen), und keine ist gewählt, deshalb wird sie nicht gedruckt. Ihre Codes sind { $codes }. Gewählt wird mit variations = ["…"] in der Zuordnung [[assignments]] der Bahn, mit export_project (courses „{ $course }“ und variants) oder mit einer Staffelzuordnung unter [sources] assignments.
agent-note-course-variations-many = Hinweis: Die Bahn „{ $course }“ hat { $saturated ->
        [yes] mehr als 18 Trillionen
       *[other] { $count }
    } Varianten (Gabelungen oder Schleifen in Purple Pen), und keine ist gewählt, deshalb wird sie nicht gedruckt. check_project zeigt die ersten Codes. Gewählt wird mit variations = ["…"] in der Zuordnung [[assignments]] der Bahn, mit export_project (courses „{ $course }“ und variants) oder mit einer Staffelzuordnung unter [sources] assignments.
