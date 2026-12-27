# Program texts of freemapper-print, English (reference language, ADR 0024).
# Variable names are the same in every language. Texts from the library crate, from the
# operating system and from the map file arrive in $error, $names and $chars and stay as they are.

## Format

# The character between whole and decimal digits.
decimal-separator = .

## Command line help (clap)

cli-about = Prints finished orienteering maps as exact-scale PDFs
help-lang = Language of the program texts: de or en. Without it, FREEMAPPER_LANG, then LC_ALL, LC_MESSAGES and LANG decide.
render-about = Render a map to a PDF at an exact print scale.
render-after-size = The PDF has 1 mm on paper for the exact map distance at the print scale. Print it at actual size.
render-after-exit-codes = Exit codes: 0 on success, 1 when the map cannot be read or printed, 2 when the command line is wrong.
help-map = The map file: an OpenOrienteering Mapper map (.omap) or an OCAD file (.ocd, OCAD 12 or later).
help-out = PDF file to write. An existing file is overwritten; its folder must exist.
help-scale = Print scale denominator, e.g. 4000 for 1:4000. The default is the scale of the map.
help-paper = Paper size.
help-orientation = Page orientation. Auto picks the one that cuts off less of the map.
help-kind = Map kind. Needed only when the program cannot tell it from freemapper.toml or the map file.
help-view = Leave out a class of symbols, for training: no-paths, brown-only, no-north-lines, no:<code>,… or only:<code>,…. The information block and credits stay. Give --view more than once to combine.
help-view-export = Leave out a class of symbols, as render --view does, on every sheet. Without --out-dir the PDFs go to out/<view>, so that they never replace the full sheets.
help-show-sheet-objects = Also draw freemapper's information block: title, scale, scale bar and credits. It scales with the map at another print scale, so its scale text can be wrong then.
init-about = Create the project file of an event for a map.
init-after-content = With --update, the project file must exist already; the command adds what the course file has new and prints its report on stdout. Without it, the new file has one layout at the map scale, on A4 or else A3, whichever shows the map without notes, a title block, a scale check bar and a proposed contour interval to confirm. The map kind comes from --kind, from freemapper.toml next to the map, or from the map file.
init-after-exit-codes = Exit codes: 0 on success, 1 when the map cannot be read, the map kind is unknown or the project file exists already (with --update: when the project or its course file cannot be loaded or written), 2 when the command line is wrong or --update names a course file other than the project's.
help-init-folder = Folder for the new freemapper-print.toml. Created if missing. With --update: the project folder or the project file.
help-init-map = The map file: an OpenOrienteering Mapper map (.omap) or an OCAD file (.ocd, OCAD 12 or later). The project file stores its path relative to itself.
help-init-title = Event title on the sheets. The default is the map's file name.
help-init-kind = Map kind. Needed when no freemapper.toml next to the map names it.
check-about = Draw every layout of a project, or every course when it has a course file, without writing a file, and list the notes.
check-after-exit-codes = Exit codes: 0 when no layout or course has notes (notes marked Info do not count), 1 when the project or its course file cannot be loaded or a layout, a course, the course file or the import of the map file has notes (warnings only; Info notes do not count), 2 when the command line is wrong.
help-project = The project file freemapper-print.toml, or the folder that holds it.
export-about = Write one PDF per layout, named after the layout id. With a course file, write one PDF per course, named after the course, on the layout its assignment names. A course that prints in parts gets one PDF per part, and two parts on the front and back of one sheet share one.
export-after-exit-codes = Exit codes: 0 when every PDF is written, even with notes, 1 when the project or its course file cannot be loaded, the project file chooses a variation that cannot print, or a PDF cannot be drawn or written, 2 when the command line is wrong or names an unknown layout, course or variation code, or a course with forks or loops without a chosen variation.
help-layout = Export only this layout, without courses. Repeat it for more. Without it, export writes every layout, or every course when the project has a course file.
help-course = Export only this course. Repeat it for more. For a course with forks or loops this means its chosen variations, and "<course> <code>" exports one variation. For a course with map exchanges or map flips it means all its parts, and "<course>-<n>" exports part n. Without it, export writes every course of the course file.
help-variant = Export only these variations of the course that --course names, by code. It needs exactly one --course; repeat it for more codes. Upper and lower case count. The codes replace those of the project file and the team table for this export.
help-single-file = Write all courses into one PDF, one page per course or part, named after the event title.
help-out-dir = Folder for the PDFs. It must exist. The default is the folder out next to the project file, created if missing. Export overwrites a PDF of the same name.
help-check-json = Print the result as one JSON document on stdout and nothing else. The exit code stays the same.
help-export-json = Print the files and notes as one JSON document on stdout and nothing else. The PDFs are still written.

## Errors

error-line = Error: { $message }
error-unknown-lang = unknown language "{ $lang }"; available: { $available }
error-read-map = could not read the map { $path }
error-kind-unknown = cannot tell the map kind from the file; pass --kind sprint, --kind schoolyard or --kind forest
error-out-folder-missing = the folder { $path } for the PDF does not exist; create it first
error-out-is-map = --out points at the map file { $path }; choose a PDF path so the map stays safe
error-print = could not print the map
error-load-project = could not load the project { $path }
error-base-part-hidden = { $path }: field `{ $field }`: the map part "base" is the base area of a sprint map (walkable area) and is always printed; remove "base" from hide_parts
error-part-row-zero = { $path }: field `{ $field }`: the parts of a course count from 1
error-part-row-twice = { $path }: field `{ $field }`: part { $part } of course "{ $course }" has a row already
error-part-row-correction-twice = { $path }: field `{ $field }`: part { $part } of course "{ $course }" has a correction for control { $control } already
error-part-row-split = { $path }: field `{ $field }`: split is for the whole course; write it in the course's row without part
error-part-row-variations = { $path }: field `{ $field }`: variations is for the whole course; write it in the course's row without part
error-part-row-no-mask-course = { $path }: field `{ $field }`: no_mask needs part; to print the whole course without this mask, leave out mask
error-part-row-no-mask-mask = { $path }: field `{ $field }`: no_mask = true contradicts mask; remove one of the two
error-part-row-layout = { $path }: field `{ $field }`: part needs course; a correction with layout is for every sheet on that layout
error-project-exists = { $path } exists already; init does not overwrite it
error-create-folder = could not create the folder { $path }
error-title-control = --title must not contain line breaks, tabs or other control or invisible formatting characters
error-unknown-layout = the project has no layout { $id }; its layouts are { $known }
error-out-dir-missing = the folder { $path } for the PDFs does not exist; create it first
error-sheet = could not draw layout { $layout }
error-course-sheet = could not draw course "{ $course }"
error-courses = could not use the course file
error-unknown-course = the course file has no course "{ $name }"; its courses are { $known }
error-variant-needs-one-course = --variant needs exactly one --course
error-variant-empty = a variation code is empty
error-needs-variation = course "{ $course }" has forks or loops, so name one of its variations{ $given ->
        [yes] , such as "{ $name }"
       *[no] {""}
    }. Its first codes are { $codes }.
error-needs-variation-taken = In commands, { $names } { $count ->
        [one] means another course, so that variation cannot print until you rename one of the two in Purple Pen.
       *[other] mean other courses, so those variations cannot print until you rename them or the courses in Purple Pen.
    }
error-needs-part = course "{ $course }" prints in parts, so name one of them: { $parts }.
error-needs-part-taken = In commands, { $names } { $count ->
        [one] means another course. Write the rows of that part into the project file by hand.
       *[other] mean other courses. Write the rows of those parts into the project file by hand.
    }
error-variations-plain-course = course "{ $course }" has no forks or loops, so it has no variations to choose
error-variations-of-part = "{ $name }" is a part of course "{ $course }". Variations are chosen for the whole course.
error-variations-part = { $code } names a part of a variation. All parts of a chosen variation print, so give { $whole }.
error-variations-too-many = { $count } variations of course "{ $course }" are given, and at most { $max } print in one run
error-variant-plain-course = course "{ $course }" has no forks or loops, so it has no variations for --variant
error-variant-refused-course = course "{ $course }" has forks or loops that this program cannot read, so none of its variations can print
error-variant-unknown = course "{ $course }" has no variation { $code }; valid codes include { $valid }. Upper and lower case count.
error-variant-part = --variant takes whole variations, and { $code } names a part of one. To export part "{ $name }" alone, use { $option } without --variant.{ $hint }
error-variant-sheet = --variant needs a course with forks or loops, and "{ $name }" is only a part or a variation. To export it, use { $option } without --variant.{ $hint }
error-variant-sheet-course = For chosen variations of course "{ $course }", use { $option } --variant CODE.{ $hint }
error-variant-too-many = --variant asks for { $count } variations of course "{ $course }", and at most { $max } print in one run
error-nothing-chosen = course "{ $course }" has { $saturated ->
        [yes] more than 18 quintillion
       *[other] { $count }
    } variations and none is chosen; the first codes are { $codes }. Give { $option } --variant CODE, or list codes as variations = ["…"] on its [[assignments]] row.{ $hint }
error-variation-choice = { $notes } Nothing was exported.
error-no-course-file = --course and --single-file need a course file, and the project names none under [sources] courses
error-disk-full = not enough disk space for { $path }: it needs { $needed } MB including a 50 MB reserve, and { $available } MB are free
error-write-file = could not write { $path }
error-outside-project = { $path }: a link leads out of the project folder, so nothing is written there; replace the link with a real folder, or give the folder it leads to with --out-dir

## Notes and warnings after a print

word-landscape = landscape
word-portrait = portrait
report-summary = Wrote { $out }: { $paper } { $orientation }, print scale 1:{ $print_scale }, map scale 1:{ $map_scale }, geometry factor { $geometry }, symbol factor { $symbol }.
note-sidecar = Note: { $error }. The map kind comes from the map file instead.
warning-non-standard-scale = Warning: 1:{ $print_scale } is not a standard scale for { $kind } maps. The map is reduced and the symbols keep their 1:{ $base_scale } size. Use this print for training only.
warning-non-standard-scale-enlarged = Warning: 1:{ $print_scale } is not a standard scale for { $kind } maps. The standard gives no symbol size for it, so the symbols grow from their 1:{ $base_scale } size by the same rule. Use this print for training only.
word-kind-sprint = sprint
word-kind-schoolyard = schoolyard
word-kind-forest = forest
overflow-too-wide = { $mm } mm too wide
overflow-too-tall = { $mm } mm too tall
overflow-and = { $first } and { $second }
hint-paper-a3 = A3 paper
hint-other-orientation = the other orientation
hint-scale-larger = a print scale with a larger number
hint-scale-example = a print scale with a larger number, for example 1:{ $next }
hint-scale-example-non-standard = a print scale with a larger number, for example 1:{ $next } (not standard, for training only)
warning-overflow = Warning: the map does not fit on the page. It is { $cut } for the printable area. Try { $hints }, or { $last }.
warning-overflow-single = Warning: the map does not fit on the page. It is { $cut } for the printable area. Try { $last }.
note-skipped = Note: { $count ->
        [one] 1 object is
       *[other] { $count } objects are
    } not drawn because the symbol is unknown or hidden.
note-unknown-type = Note: { $count ->
        [one] 1 object is
       *[other] { $count } objects are
    } not drawn because the program does not know their object type.
note-truncated = Note: { $count ->
        [one] 1 object was
       *[other] { $count } objects were
    } simplified or cut short because the file asks for more detail than the renderer draws.
note-page-limit = Note: { $count ->
        [one] 1 object is
       *[other] { $count } objects are
    } not drawn because the page reached its drawing limit.
note-dropped-pattern = Note: { $count ->
        [one] 1 object is
       *[other] { $count } objects are
    } drawn without an area pattern whose spacing is below 0.05 mm or not a number.
note-fonts = Note: the font Arimo replaces { $names }.
note-missing-glyphs = Note: the embedded font has no glyph for these characters, so they are missing in the PDF: { $chars }
reminder-actual-size = Print at actual size: 100 %, with "fit to page" switched off. Any other size breaks the scale.

## Project commands: init, check, export

init-written = Wrote { $path } with one layout, { $layout }: { $paper }, passe-partout { $margin } mm, print scale 1:{ $scale }, for { $kind } maps.
init-no-fit = Warning: no A4 or A3 sheet shows the map at 1:{ $scale } without notes or errors, so the project keeps A4. check reports this:
init-contour-hint = The project proposes a contour interval of { $value } m, common for { $kind } maps. Look it up on the map and confirm it, or change map.contour_interval_m.
init-contour-sidecar-hint = The contour interval of { $value } m comes from the freemapper.toml next to the map, where freemapper wrote the interval it computed the contours with. If it is wrong, change map.contour_interval_m.
init-no-contour-hint = Schoolyard maps get no proposed contour interval. If the map has contours, set map.contour_interval_m; until then check reports it as missing.
init-next = Run freemapper-print check { $path } next.
init-kind-flag = Map kind: { $kind } maps, as --kind says.
init-kind-sidecar = Map kind: { $kind } maps, as freemapper.toml next to the map says.
init-kind-inferred = Map kind: { $kind } maps, inferred from the map's symbol set and scale. If that is wrong, change map.kind in the project file.
init-fitting = Looking for an A4 or A3 sheet that shows the map at 1:{ $scale } …
init-next-with-notes = Run freemapper-print check { $path } next. It lists the notes above until the layout changes.
# Comments in the new project file.
init-comment-contour = Proposed for { $kind } maps. Confirm it against the map.
init-comment-contour-sidecar = From the freemapper.toml next to the map: the interval the contours were computed with.
init-comment-no-contour = No contour interval is proposed for schoolyard maps. If the map has contours, add contour_interval_m with the interval in metres.
init-comment-footer = The copyright and credit lines go in the footer at the bottom left, below the map frame if the passe-partout is wide enough, else inside it. A copyright_line or credit_line element moves them.
check-summary = Layout { $layout }: { $paper } { $orientation }, print scale 1:{ $print_scale }, map scale 1:{ $map_scale }, geometry factor { $geometry }, symbol factor { $symbol }.
check-clean = Checked { $count ->
        [one] 1 layout
       *[other] { $count } layouts
    }, no notes.
check-clean-info-only = Checked { $count ->
        [one] 1 layout
       *[other] { $count } layouts
    }, no notes besides the info about the map file.
check-with-notes = Layouts with notes: { $count } of { $total }.
report-course-summary = Wrote { $out } for course "{ $course }" on layout { $layout }: { $paper } { $orientation }, print scale 1:{ $print_scale }, map scale 1:{ $map_scale }, geometry factor { $geometry }, symbol factor { $symbol }.
report-flip-pair = Wrote { $out }: front "{ $front }", back "{ $back }".
report-course-page = Page { $page }, course "{ $course }" on layout { $layout }: { $paper } { $orientation }, print scale 1:{ $print_scale }, map scale 1:{ $map_scale }, geometry factor { $geometry }, symbol factor { $symbol }.
report-single-file = Wrote { $out } with { $count ->
        [one] 1 page
       *[other] { $count } pages
    }.
check-course-summary = Course "{ $course }" on layout { $layout }: { $paper } { $orientation }, print scale 1:{ $print_scale }, map scale 1:{ $map_scale }, geometry factor { $geometry }, symbol factor { $symbol }.
check-courses-clean = Checked { $count ->
        [one] 1 course
       *[other] { $count } courses
    } and { $layouts ->
        [one] 1 layout sheet
       *[other] { $layouts } layout sheets
    }, no notes.
check-courses-clean-info-only = Checked { $count ->
        [one] 1 course
       *[other] { $count } courses
    } and { $layouts ->
        [one] 1 layout sheet
       *[other] { $layouts } layout sheets
    }, no notes besides the info about the map file.
check-courses-with-notes = With notes: { $count } of { $total ->
        [one] 1 course
       *[other] { $total } courses
    }, { $layouts_with_notes } of { $layouts ->
        [one] 1 layout sheet
       *[other] { $layouts } layout sheets
    }.
check-variations = { $course }: { $saturated ->
        [yes] more than 18 quintillion
       *[other] { $count }
    } variations; printed: { $printed }; first codes: { $codes }
check-variations-none = none
check-course-file-notes = The course file itself has notes: see the lines above the first course.
check-map-file-notes = Reading the map file left something out, see the lines at the top.

## Import notes (OCAD files)

# The symbol numbers are the ones OCAD shows, with three decimals. $symbols is a list of them.
ocd-number-graphic = graphics
ocd-number-image = images
ocd-numbers-more = { $list } and { $more } more
note-ocd-symbol-unmapped = Note: { $count ->
        [one] 1 object of the OCAD file is
       *[other] { $count } objects of the OCAD file are
    } not printed. The program has no matching symbol for these numbers: { $symbols }.
note-ocd-mostly-unmapped = Note: Only { $percent } % of the printable objects of the OCAD file got a symbol, so the map probably uses its own symbol numbers. Save it as .omap in OpenOrienteering Mapper and print that file.
note-ocd-object-unsupported = Note: { $count ->
        [one] 1 object of the OCAD file is
       *[other] { $count } objects of the OCAD file are
    } not printed or print in a simpler form. This covers graphics, images, line texts, rectangles, course-setting objects, objects without coordinates, and framed or formatted texts, which print as plain text.
note-ocd-objects-cut = Note: The OCAD file is cut off after { $count ->
        [one] 1 object
       *[other] { $count } objects
    }. Objects after that point are missing.
note-ocd-template-ignored = Info: { $count ->
        [one] The OCAD file has 1 background map. The program does not print it.
       *[other] The OCAD file has { $count } background maps. The program does not print them.
    }
note-ocd-hidden-ignored = Info: { $count ->
        [one] 1 hidden object of the OCAD file is left out, as OCAD leaves it out of its own print.
       *[other] { $count } hidden objects of the OCAD file are left out, as OCAD leaves them out of its own print.
    }
note-ocd-sheet-objects-ignored = Info: { $count ->
        [one] 1 object of freemapper's own sheet symbols (title, texts, scale bar) in the OCAD file is left out.
       *[other] { $count } objects of freemapper's own sheet symbols (title, texts, scale bar) in the OCAD file are left out.
    }
note-ocd-other = Note: The import of the OCAD file reports "{ $code }" for { $count ->
        [one] 1 object
       *[other] { $count } objects
    } (symbols: { $symbols }).
note-ocd-other-info = Info: The import of the OCAD file reports "{ $code }" for { $count ->
        [one] 1 object
       *[other] { $count } objects
    } (symbols: { $symbols }).
note-ocd-forest-symbols = Note: The map is a forest map read from an OCAD file. The program matches its symbols against the sprint and school map sets (ISSprOM 2019, school map 2019), so symbols that only forest maps have are missing and the rest print with sprint symbols. Translating ISOM symbols is planned for a later version. For a correct print, save the map as .omap in OpenOrienteering Mapper.

error-ocd-old-version = OCAD file format version { $version } is not supported. Save the map in OCAD 12 or later, or as .omap.
error-ocd-nothing-maps = None of the symbols in this OCAD file ({ $list }) is in the ISSprOM 2019 or school map 2019 set. Save the map as .omap in OpenOrienteering Mapper and print that file.
error-ocd-only-unsupported = The OCAD file holds only graphics, images, line texts or course-setting objects. The program prints none of these.
error-ocd-empty = The OCAD file has no map objects to print.
error-ocd-no-scale = The OCAD file has no usable scale parameter.
error-ocd-damaged = The OCAD file is damaged: { $detail }.

## Sheet notes

list-and = { $first } and { $last }
list-more = { $count } more
note-element-outside-page = Note: the element { $id } reaches past the page edge and is cut off there.
note-footer-outside-page = Note: the footer with { $content ->
        [copyright] the copyright lines
        [credit] the credit line
       *[both] the copyright and credit lines
    } reaches past the page edge and is cut off there.
note-element-overlaps-map = Note: the element { $id } hangs on the page and covers part of the map frame, so the map beneath it does not show.
note-footer-overlaps-map = Note: the passe-partout is too narrow for the footer with { $content ->
        [copyright] the copyright lines
        [credit] the credit line
       *[both] the copyright and credit lines
    }. The footer sits inside the map frame on a white box and covers part of the map. A wider margin_mm or a copyright_line or credit_line element moves it.
note-larger-than-a3 = Note: the paper is larger than A3, which most office printers cannot take.
note-missing-scale-or-contour = Note: layout { $layout } { $count ->
        [one] lacks
       *[other] lacks
    } { $missing }.
missing-print-scale-text = a text with { $name } for the print scale
missing-contour-text = a text with { $name } for the contour interval
missing-contour-value = a value for { $name }, the contour interval in metres
note-north-lines-added = Info: the map has no north lines, so { $count ->
        [one] 1 line was
       *[other] { $count } lines were
    } added. They run unbroken across the map frame. Breaking them at small features such as boulders or path ends is the mapper's job in the mapping program.
note-north-lines-without-symbol = Note: the map has neither north lines nor a usable line symbol 601, so { $count ->
        [one] 1 plain black line was
       *[other] { $count } plain black lines were
    } drawn over the map.
note-copyright-truncated = Note: layout { $layout } shows { $shown } of { $total } copyright lines. One more line counts the rest.
note-logo-skipped = Note: the logo { $id } is left out: { $reason }
note-logo-simplified = Note: the logo { $id } is drawn simplified: { $reason }
note-unknown-placeholder = Note: the text { $id } contains { $name }, which is no placeholder, so it is printed as written.
note-unknown-part = Note: layout { $layout } hides the map part { $name }, but the map has no part of that name. Upper and lower case count.
note-credit-line-moved = Note: the credit line element { $id } would not lie wholly on the page, so the credit line stays in the footer at the bottom left.
note-render-footer-on-map = Note: the footer with { $content ->
        [copyright] the copyright lines
        [credit] the credit line
       *[both] the copyright and credit lines
    } sits on a white box in the bottom-left corner of the printable area and covers part of the map. In a project (init, then export) it can go below the map frame.
note-render-copyright-truncated = Note: the footer shows { $shown } of { $total } copyright lines. One more line counts the rest.

## Why a logo is left out or drawn simpler (after "the logo … is left out:" or "drawn simplified:")

logo-reason-needs-file-and-width = it needs both file and width_mm.
logo-reason-not-found = { $file } does not exist.
logo-reason-unreadable = { $file } cannot be read ({ $error }).
logo-reason-not-a-file = { $file } is not a regular file.
logo-reason-file-too-large = { $file } is larger than 10 MB.
logo-reason-unknown-format = { $file } is not a PNG, JPEG or SVG file.
logo-reason-too-many-pixels = { $file } has { $width } × { $height } pixels, more than 25 megapixels. Save it with fewer pixels.
logo-reason-too-wide = { $file } is { $width } × { $height } pixels, wider or higher than 65 535 pixels.
logo-reason-undecodable = { $file } cannot be decoded ({ $error }).
logo-reason-decoder-limit = { $file } is too large to decode. Save it as an 8-bit image or with fewer pixels.
logo-reason-svg-not-utf8 = { $file } is not UTF-8 text.
logo-reason-svg-unreadable = { $file } cannot be read as SVG ({ $error }).
logo-reason-svg-unsupported = { $file } uses something a logo cannot have: { $detail }. Export the logo as a plain SVG with shapes, paths and gradients.
logo-reason-svg-too-complex = { $file } is too complex for a logo: { $detail }. Simplify the logo or export it as a plain SVG.
logo-reason-cannot-size = the width or height of { $file } cannot be worked out.
logo-reason-pixel-budget = the sheet holds 50 megapixels of logos already ({ $file }). Use smaller images or fewer logos.
logo-reason-svg-budget = the SVG logos of the sheet have used up their budget of 1 000 000 units already ({ $file }). Simplify them or use fewer.
logo-simplified-gradient = a gradient is drawn in its first colour.
logo-simplified-pattern = a pattern fill is drawn in black.
logo-simplified-opacity = transparency is ignored, the logo is drawn opaque.
logo-simplified-dashes = dashes are drawn as solid lines.
logo-simplified-image = an embedded image is left out.
logo-simplified-text = text is left out; convert it to paths.
logo-simplified-clip-path = a clip path is ignored.
note-missing-scale-check-bar = Note: layout { $layout } has no scale check bar. An element of kind scale_check_bar shows on the print whether the printer scaled it.
note-footer-covers-element = Note: the footer with { $content ->
        [copyright] the copyright lines
        [credit] the credit line
       *[both] the copyright and credit lines
    } at the bottom left covers part of the element { $id }. Move the element, or move the footer lines with a copyright_line or credit_line element.
error-disk-full-unknown = not enough disk space for { $path }: it needs { $needed } MB including a 50 MB reserve, and the disk does not say how much is free
note-copyright-line-cut = Note: the copyright line "{ $line }" is wider than the map frame and is cut short, ending in "…". Shorten it in the map notes or in print.copyright.
hint-crop = For a sheet that shows only part of the map, map_frame.centre_map_mm picks the part and map_frame.crop = true marks the cut as intended.
note-map-cropped = Info: the map is { $cut } for the map frame and is cut there on purpose (map_frame.crop = true).

## Course sheets

note-course-outside-frame = Note: on the sheet of course "{ $course }", { $count ->
        [one] control { $controls } lies
       *[other] controls { $controls } lie
    } outside the map frame or across its edge. Without map_frame.centre_map_mm the frame centres on the course; larger paper or a print scale with a larger number shows more.
note-default-layout = Info: course "{ $course }" has no assignment and prints on the first layout, { $layout }.
note-no-description-box-iof-xml = Info: course "{ $course }" comes from IOF XML, which has no control descriptions, so its sheet has no description box.
note-no-description-box-no-element = Info: the layout of course "{ $course }" has no control_descriptions element, so its sheet has no description box.
note-no-description-box-outside-page = Note: the description box of course "{ $course }" would reach past the page edge, so the sheet leaves it out. Move it with its anchor or make it smaller with cell_mm.
note-no-description-box-no-descriptions = Note: no control of course "{ $course }" has descriptions in the course file, so its sheet has no description box. Enter them in Purple Pen.
note-description-below-standard = Note: the description box of course "{ $course }" has cells of { $cell_mm } mm, under the standard 5 mm. Check that it stays readable in print.
note-description-below-minimum = Note: the description box of course "{ $course }" has cells of { $cell_mm } mm, under the minimum of { $min_mm } mm set in the project. No larger size fitted the sheet.
note-description-omitted = Info: no spot on the sheet of course "{ $course }" fits the description box, so the sheet leaves it out.
note-description-on-back-page = Info: no spot on the sheet of course "{ $course }" fits the description box, so it prints on a back page.
note-part-back-taken = Note: no spot on the sheet of part "{ $course }" fits the description box, and its fallback is back. The other side of the paper already holds another part of the course, so the fallback warn applies here.
note-description-covers-element = Note: on the sheet of course "{ $course }", the description box covers the element { $id }. Move the description or the element.
note-description-covers-number = Note: no spot on the sheet of { $back ->
        [taken] part
       *[free] course
    } "{ $course }" was free, so the description box covers the { $count ->
        [one] number of control { $controls }
       *[other] numbers of controls { $controls }
    }. { $back ->
        [taken] Move the description.
       *[free] Move the description, or set its fallback to back to print it on a back page.
    }
note-element-covers-course = Note: the element { $id } covers { $count ->
        [one] control { $controls }
       *[other] controls { $controls }
    } of the course. Move the element with its anchor so that runners can see the course.
note-unknown-description-symbol = Note: the descriptions of course "{ $course }" use symbol { $id }, which the course file's description standard does not have. Its cell in the description box stays empty.
note-description-text-language = Note: the course file has texts of its own for { $count ->
        [one] symbol
       *[other] symbols
    } { $symbols } in the control description of course "{ $course }", but none in the language of the sheet. The built-in texts are used, and the key has no line for them.
note-course-text-placeholder-unknown = Note: on the sheet of course "{ $course }" the texts from the course file contain { $names }. { $count ->
        [one] Purple Pen has no such placeholder, so it is printed as written.
       *[other] Purple Pen has no such placeholders, so they are printed as written.
    }
note-course-text-value-unknown = Info: on the sheet of course "{ $course }" the { $count ->
        [one] placeholder { $names } stays
       *[other] placeholders { $names } stay
    } empty. The course file has no value for it.
note-course-text-relay = Info: on the sheet of course "{ $course }" the { $count ->
        [one] placeholder { $names } prints
       *[other] placeholders { $names } print
    } as dashes. The program prints one sheet per variation, not one per relay team and leg.
note-description-texts-unread = Note: the texts of the control descriptions in the course file could not be read ({ $reason }). The descriptions print symbols only, without text lines and key.
note-overprint-cut = Note: the course overprint of course "{ $course }" asks for more hatch lines, dashes or crosses than one sheet draws, so some are left out.
note-masks-capped = Note: course "{ $course }" has { $total } masks, and a sheet applies at most { $applied }. The others are left out, so the map shows where only they would hide it.
note-overprint-in-masked-area = Note: on the sheet of course "{ $course }", { $objects } { $count ->
        [one] lies
       *[other] lie
    } wholly or in part where the mask hides the map. The overprint is printed there all the same, with no map under it. Add or widen a window, or check that the course has the right mask.
masked-marked-route = { $count ->
        [one] a marked route
       *[other] { $count } marked routes
    }
masked-crossing-point = { $count ->
        [one] a crossing point
       *[other] { $count } crossing points
    }
masked-forbidden-route = { $count ->
        [one] a forbidden route
       *[other] { $count } forbidden routes
    }
masked-boundary = { $count ->
        [one] an out-of-bounds boundary
       *[other] { $count } out-of-bounds boundaries
    }
masked-out-of-bounds-area = { $count ->
        [one] an out-of-bounds area
       *[other] { $count } out-of-bounds areas
    }
masked-dangerous-area = { $count ->
        [one] a dangerous area
       *[other] { $count } dangerous areas
    }
masked-text = { $count ->
        [one] a text from the course file
       *[other] { $count } texts from the course file
    }
note-control-in-masked-area = Note: on the sheet of course "{ $course }", { $controls } { $count ->
        [one] lies
       *[other] lie
    } where the mask hides the map, so runners find no map there. Add a window, or check that the course has the right mask.
note-mask-covers-nothing = Info: the mask "{ $mask }" hides nothing in the map frame of course "{ $course }". If it should, check its points. They are map mm with y pointing up, as the mapping program shows them.
note-white-outs-cover-nothing = Info: in the map frame of course "{ $course }", { $count ->
        [one] the white-out area { $ids } of the course file hides nothing.
       *[other] the { $count } white-out areas { $ids } of the course file hide nothing.
    }
note-element-covers-window = Note: on the sheet of course "{ $course }", the element { $id } covers part of the windows of the mask "{ $mask }". On a masked sheet only the windows show the map, and the element hides part of it. Move the element by its anchor, or place the window elsewhere.
note-mask-leaves-no-window = Note: the mask "{ $mask }" hides the whole map frame of course "{ $course }", so the sheet shows no map at all. Check its windows and its points. They are map mm with y pointing up, as the mapping program shows them.
note-part-mask-uncovers = Note: on the sheet of part "{ $course }" the mask leaves the map visible at { $count ->
        [one] a place
       *[other] places
    } that only other parts of the course visit: { $stops }. This can show runners where the other parts go. { $remedy }
note-part-mask-build = For a mask for part "{ $name }" alone, run masks window { $option } --assign and add the path of the project at the end.{ $hint }{ $shared ->
        [yes] {" "}The mask applies to every course named "{ $course }".
       *[no] {""}
    }
agent-note-part-mask-build = For a mask for part "{ $name }" alone, call masks_window with course "{ $name }" and assign true.{ $shared ->
        [yes] {" "}The mask applies to every course named "{ $course }".
       *[no] {""}
    }
note-part-mask-smaller = Part "{ $name }" has a mask of its own already, but it shows too much. Smaller windows help, or a narrower corridor. For new windows, run masks window { $option } with a smaller --radius, or with --radius-for for single controls, and add the path of the project at the end. Then enter the id of the new mask as mask in the [[assignments]] row for part { $n } of course "{ $course }".{ $hint }{ $shared ->
        [yes] {" "}The mask applies to every course named "{ $course }".
       *[no] {""}
    }
agent-note-part-mask-smaller = Part "{ $name }" has a mask of its own already, but it shows too much. Smaller windows help, or a narrower corridor. For new windows, call masks_window with course "{ $name }" and a smaller radius, or with radius_for for single controls. Then call assign_mask with course "{ $name }" and the id of the new mask.{ $shared ->
        [yes] {" "}The mask applies to every course named "{ $course }".
       *[no] {""}
    }
note-part-mask-row = { $taken ->
        [yes] In commands the name "{ $name }" means another course,
       *[no] There is another course "{ $course }", and commands take only that one,
    } so no mask can be built for this part by its name. It needs an [[assignments]] row of its own in the project file, with "{ $course }" as course, part = { $n }, its layout and a mask of its own.{ $shared ->
        [yes] {" "}The row applies to every course named "{ $course }".
       *[no] {""}
    }
note-part-mask-edit = The part has a mask of its own already, but it shows too much. Make its windows smaller, or its corridor narrower, in its [[masks]] entry in the project file. { $taken ->
        [yes] In commands the name "{ $name }" means another course,
       *[no] There is another course "{ $course }", and commands take only that one,
    } so no mask can be built for this part by its name.{ $shared ->
        [yes] {" "}The mask applies to every course named "{ $course }".
       *[no] {""}
    }
note-command-placeholder = { $placeholder } stands for "{ $value }". That text has characters a shell may act on. Enter it so that your shell takes it literally.
note-mask-check-limited = Note: on the sheet of course "{ $course }" the check against the mask reached its limit, so part of the overprint was not checked. Look at the sheet for course symbols with no map under them.
note-course-value-unknown = Info: the text { $id } uses { $name }, but the course file has no value for course "{ $course }", so it prints empty.
note-number-conflict = Note: on the sheet of course "{ $course }" the number of control { $control } covers { $conflicts }. It is printed there all the same. { $proposal } To use that position, run numbers accept with { $option } and --sheet or --layout-wide.{ $hint }{ $shared ->
        [yes] {" "}With --sheet the correction applies to every course named "{ $base }".
       *[no] {""}
    }
note-number-conflict-row = Note: on the sheet of course "{ $course }" the number of control { $control } covers { $conflicts }. It is printed there all the same. { $proposal } { $taken ->
        [yes] In commands the name "{ $course }" means another course.
       *[no] There is another course "{ $base }", and commands take only that one.
    } To use that position, write a [[numbers]] row into the project file with "{ $base }" as course, { $n ->
        [0] {""}
       *[other] part = { $n },{" "}
    }"{ $control }" as control, direction = { $direction } and gap_mm = { $gap }. If the file has such a row already, change it.{ $shared ->
        [yes] {" "}The row applies to every course named "{ $base }".
       *[no] {""}
    }
note-number-gap-out-of-range = Note: on the sheet of course "{ $course }" the number of control { $control } is { $gap } mm from its circle. The rule profile allows { $min } to { $max } mm. It is printed with this gap all the same; a correction under [[numbers]] in the project file can change it.
number-conflict-symbol = the symbol of control { $control }
number-conflict-leg = the leg from { $from } to { $to }
number-conflict-number = the number of control { $control }
number-conflict-element = the element { $id }
number-conflict-outside = the edge of the map frame
number-conflict-point-symbol = { $count ->
        [one] the point symbol { $code }
       *[other] { $count } objects of the point symbol { $code }
    } of the map
number-conflict-line-symbol = { $count ->
        [one] the line symbol { $code }
       *[other] { $count } objects of the line symbol { $code }
    } of the map
note-number-conflict-unsearched = Note: on the sheet of course "{ $course }" the number of control { $control } covers { $conflicts }. It is printed there all the same. The sheet reached its search limit, so there is no proposal. Set a position with numbers accept, --direction and --gap.{ $shared ->
        [yes] {" "}With --sheet the correction applies to every course named "{ $base }".
       *[no] {""}
    }
note-number-conflict-unsearched-row = Note: on the sheet of course "{ $course }" the number of control { $control } covers { $conflicts }. It is printed there all the same. The sheet reached its search limit, so there is no proposal. { $taken ->
        [yes] In commands the name "{ $course }" means another course.
       *[no] There is another course "{ $base }", and commands take only that one.
    } To set a position, write a [[numbers]] row into the project file with "{ $base }" as course, { $n ->
        [0] {""}
       *[other] part = { $n },{" "}
    }"{ $control }" as control, and values for direction and gap_mm.{ $shared ->
        [yes] {" "}The row applies to every course named "{ $base }".
       *[no] {""}
    }
note-number-search-limited = Note: on the sheet of course "{ $course }" the search for number positions reached its limit. The numbers it did not get to stay where their level puts them, automatic ones to the upper right of their circle, and get no proposal. Check the sheet.
number-proposal-free = A free position is direction { $direction }° with a gap of { $gap } mm.
number-proposal-none = There is no free place; the least covered one is direction { $direction }° with a gap of { $gap } mm.

## Notes on the course file

note-course-unknown-element = Note: the course file contains the element { $name }, which this version does not read. It is left out.
note-course-forked = Info: courses { $variants } are the variants of fork "{ $family }". Each prints as a sheet of its own.
note-course-alternative-controls = Note: course "{ $course }" offers alternative controls at one stop. This version cannot print that, so the course is left out.
note-course-notes-truncated = Info: the course file gave more notes than are listed here.
note-course-white-out = Info: the course file has white-out areas. Each one hides the map on the courses it belongs to, unless a course's assignment names a mask of its own.
note-course-no-descriptions = Info: the course file has no control descriptions.
note-course-map-issue-as-start = Info: the map issue point { $code } is used as the start.
note-course-variations = Note: course "{ $course }" has { $count } variations (forks or loops in Purple Pen) and none is chosen, so it does not print. Its codes are { $codes }. Choose codes with variations = ["…"] on the course's [[assignments]] row, with export { $option } --variant CODE, or with a team table under [sources] assignments.{ $hint }
note-course-variations-many = Note: course "{ $course }" has { $saturated ->
        [yes] more than 18 quintillion
       *[other] { $count }
    } variations (forks or loops in Purple Pen) and none is chosen, so it does not print. check shows its first codes. Choose codes with variations = ["…"] on the course's [[assignments]] row, with export { $option } --variant CODE, or with a team table under [sources] assignments.{ $hint }
note-course-variations-left-out = Note: course "{ $course }" has forks or loops (Purple Pen variations), so it is left out.
note-course-variations-unreadable = Note: course "{ $course }" has forks or loops that this program cannot read, so it does not print: { $reason }.
note-variation-reason-unknown-kind = a course control has the variation type "{ $value }", which is neither fork nor loop
note-variation-reason-missing-end = a fork or loop has no end
note-variation-reason-missing-branches = a fork or loop has no usable list of branches
note-variation-reason-branches-without-variation = a course control lists branches but is no fork or loop
note-variation-reason-undefined = the course uses a course control that the file does not define
note-variation-reason-mismatch = the branches of a fork or loop disagree on kind, end or list
note-variation-reason-unreachable = a branch never reaches the end of its fork or loop
note-variation-reason-used-twice = a course control is used twice
note-variation-reason-too-many-branches = the course has more than { $max } branches
note-variation-reason-too-deep = forks and loops are nested more than { $max } levels deep
note-variation-reason-unverified = the letters Purple Pen gives to { $shape } are not checked yet
note-variation-reason-score = a score course cannot have forks or loops
note-variation-reason-control = a control of the course is not defined or has no location
note-variation-reason-too-many-stops = the course has more than { $max } stops
note-variation-reason-too-large = the course is too large to read together with the others
note-variation-shape-loop-in-loop = a loop inside a loop
note-variation-shape-two-forks-in-loop = two forks in one loop
note-variation-shape-split-in-fork-in-loop = a fork or loop inside a fork inside a loop
note-variation-shape-deep-nesting = forks and loops nested deeper than in Purple Pen's samples
note-variation-shape-loop-at-end = a loop at the end of the course
note-variation-shape-loop-at-start = a loop at the start of the course
note-variation-unknown = Error: the project file chooses variation { $code } of course "{ $course }", and the course has no such variation. Valid codes include { $valid }; upper and lower case count. Nothing is exported until the code is fixed.
note-variation-too-many = Error: { $count } variations of course "{ $course }" are chosen, and at most { $max } print in one run, so none of them prints.
note-variation-assignments-unmatched = Note: the team table assigns { $names }, and course "{ $course }" has no such variation. The other variations print, but a team may run a variation that has no map.
note-variation-family-unknown = Info: the team table names { $more ->
        [0] { $families }
       *[other] { $families } and { $more } more
    } as courses with forks or loops, and the course file has no such course, so the program ignores those rows.
note-variation-team-rows-unmatched = Note: the team table has { $rows ->
        [one] one row
       *[other] { $rows } rows
    } without a variation of a course with forks or loops: { $names }. A team may run that leg without a map.
note-variation-too-many-in-all = Error: { $count } variations are chosen over all courses together, and at most { $max } print in one run, so none of them prints.
note-variation-name-taken = Error: variation "{ $name }" of course "{ $course }" has the same name as another course of the course file, so it does not print. Rename one of them in Purple Pen.
note-variation-control-not-visited = Info: variation "{ $course }" does not visit control { $control }, so the number correction of its course for that control has no effect on it.

# Parts of a course
note-course-parts = Info: course "{ $course }" has map exchanges or map flips and prints in { $count } parts. Files: { $files }. For one sheet with the whole course, set split = false in the [[assignments]] row of course "{ $row }".
note-part-flip-page-differs = Note: parts { $first } and { $second } of course "{ $course }" are front and back of one sheet of paper, but their layouts have different page sizes or orientations. Give both parts layouts with the same page size and orientation.
note-part-flip-third-side = Note: a map flip comes before part { $n } of course "{ $course }", but the sheet of paper before it is already printed on both sides. Part { $n } therefore begins a new sheet, and runners have to change maps there.
note-parts-too-many = Note: course "{ $course }" has { $count } parts (map exchanges and map flips both count). One run prints at most { $max } parts of a course and { $max_all } parts in all, so this course prints whole, on one sheet.

# Appearance settings of the course file (ADR 0096)
note-appearance = Info: the appearance settings of the course file differ from the standard, and the sheets follow them: { $differences }. For the standard, set course_appearance = "standard" under [sources].
note-appearance-unused = Info: the course file has appearance settings of its own ({ $differences }). The sheets follow the standard, because the project file says course_appearance = "standard".
note-appearance-range-circle = Note: the course file sets the circle size to { $value } times the standard. { $min } to { $max } times is allowed, so the standard size applies.
note-appearance-range-line = Note: the course file sets the line width to { $value } times the standard. { $min } to { $max } times is allowed, so the standard width applies.
note-appearance-range-number = Note: the course file sets the height of the control numbers to { $value } times the standard. { $min } to { $max } times is allowed, so the standard height applies.
note-appearance-range-outline = Note: the course file gives the control numbers an outline of { $value } mm. { $min } to { $max } mm is allowed, so they have none.
note-appearance-range-dot = Note: the course file puts a centre dot of { $value } mm into the control circles. { $min } to { $max } mm is allowed, so it is left out.
note-appearance-range-purple = Note: the purple of the course file has a colour part of { $value }. { $min } to { $max } is allowed, so the purple of the standard applies.
note-appearance-unread = Note: the appearance settings of the course file could not be read ({ $reason }). None of them applies, and the sheets follow the standard.
appearance-circle = circle { $percent } %
appearance-line = line { $percent } %
appearance-number = numbers { $percent } %
appearance-bold = bold numbers
appearance-outline = numbers with a { $size } mm outline
appearance-dot = centre dot { $size } mm
appearance-purple = purple CMYK { $cmyk }
note-fit-y-up = Info: the course file's y axis points up; the program turned it to match the map.
note-fit-orientation-assumed = Note: the course fits the map with its y axis pointing up and pointing down, and nothing in the file decides, so the program assumes it points up. Check a sheet, then set course_y_axis = "up" or "down" under [sources] in the project file.
note-fit-axis-against-format = Note: the project file sets course_y_axis = "{ $set }" under [sources], but Purple Pen always writes the y axis pointing up, so the course prints mirrored. If the file comes from Purple Pen, delete the line.
note-fit-scale-unchecked = Info: the course file states no map scale, so it was not compared with the map's scale.
note-fit-georef-checked = Info: { $count ->
        [one] 1 control has
       *[other] { $count } controls have
    } a map position and latitude and longitude. They differ by { $metres } m at most.
note-fit-georef-skipped = Info: latitude and longitude were not checked, because { $reason }.
fit-skip-not-georeferenced = the map is not georeferenced
fit-skip-unsupported-crs = the map's coordinate system { $crs } is not UTM, the only one the program supports
fit-skip-no-lat-lng = no control has both a map position and latitude and longitude
fit-skip-check-off = the project file switches the check off
note-fit-georef-check-off = Info: the project file switches the check against latitude and longitude off (course_georef_check = false), so the program ignored them.
note-fit-placed-by-georef = Info: { $count ->
        [one] control { $controls } has
       *[other] controls { $controls } have
    } only latitude and longitude. The map's georeferencing placed them.
note-stale-assignment = Note: the project file assigns course "{ $course }" to a layout, but the course file has no such course. The assignment stays in the project file.
note-stale-correction = Note: the project file corrects the number of control { $control } for { $scope }, but the course file has no such control there. The correction stays in the project file.
stale-scope-layout = layout { $name }
stale-scope-course = course "{ $name }"
stale-scope-part = part { $n } of course "{ $name }"

# The course or part a row of the project file is for: inside a sentence, at its start, and after "of".
row-owner = { $part ->
        [0] course
       *[other] part { $part } of course
    } "{ $course }"
row-owner-of = { $part ->
        [0] course
       *[other] part { $part } of course
    } "{ $course }"
row-owner-start = { $part ->
        [0] Course
       *[other] Part { $part } of course
    } "{ $course }"
note-stale-changed-base = Note: the course file has moved the number of control { $control } since the project file corrected it. Check whether the correction still fits.
note-stale-mask = Note: the project file gives course "{ $course }" the mask "{ $mask }", but the course file has no such white-out area. The course prints without a mask; the assignment stays in the project file.
note-stale-variation-row = Note: the project file has a { $table } row for "{ $course }", a variation of course "{ $base }". A variation has no rows of its own, so the program ignores this row. Write it for course "{ $base }" instead.
note-stale-part-row = Note: the project file has a { $table } row for part { $n } of course "{ $course }"{ $row ->
        [control] {" "}(control { $control })
       *[plain] {""}
    }, but the course { $last ->
        [0] prints whole, on one sheet.
       *[other] has only { $last } parts.
    } The row has no effect and stays in the project file.
note-stale-variations = Note: the [[assignments]] row of course "{ $course }" has variations = […], but the course has no forks or loops, so the program ignores those codes.
note-mask-unused = Info: no course uses the mask "{ $id }". Name it in an assignment with mask = "{ $id }", or delete its [[masks]] entry.
note-white-out-by-number = Info: course "{ $course }" prints with the white-out area { $id } of the course file, which lies around { $x }, { $y } (map mm, y up). The number counts the white-out areas in course file order. If you delete one in Purple Pen or their order changes, the same number means another area, so check the assignment then.
note-white-out-stand-in = Info: on the sheet of course "{ $course }", the [[masks]] table with the id { $id } takes the place of the white-out area of the course file that lies around { $x }, { $y } (map mm, y up). The number counts the white-out areas in course file order. If you delete one in Purple Pen or their order changes, the table replaces another area, so check its id then.
note-map-cropped-to-course = Info: the map is { $cut } for the map frame. A course sheet shows the part around the course, so the rest is cut off on purpose.
note-course-placeholder-not-filled = Info: the text { $id } uses { $name }, which is only filled on course sheets. On this sheet it stays empty.
note-no-courses-to-export = Note: the course file has no course to export, so no PDF was written.
quoted = "{ $text }"

# ---- init --courses, numbers accept (M3 Task 11) ----
help-init-courses = The course file, .ppen (Purple Pen) or .xml (IOF XML 3.0). The project stores its path relative to the project file. A .ppen gets one layout per print scale in the file, an assignment per course and a description box; IOF XML gets one layout at the map scale.
numbers-about = Change the positions of control numbers in the project file.
numbers-accept-about = Add a correction for one control number to the project file. Without --direction and --gap it takes the proposal that check shows for that control.
numbers-accept-after-content = The new [[numbers]] table goes to the end of the file as text. Everything before it stays as it is, comments included. The program then loads the file again; if that fails, it puts the old content back.
numbers-accept-after-exit-codes = Exit codes: 0 when the correction is written, 1 when the project or its course file cannot be loaded or written, or the changed file does not load (the old content is put back), 2 when the command line is wrong, the course or control is unknown, check shows no proposal for the control, or the file has a correction for the same control and scope already.
help-numbers-course = Name of the course, as in the course file. For a course that prints in parts, name one part: "<course>-<n>".
help-numbers-control = Code of the control.
help-numbers-layout-wide = The correction counts for every course that prints on the course's layout.
help-numbers-sheet = The correction counts for this course or part. Other variations of the course and other courses of the same name share it. It beats a layout-wide one.
help-numbers-direction = Direction in degrees, 0 is east, counter-clockwise. Needs --gap. Written with one decimal.
help-numbers-gap = Gap between number and circle in print mm, above 0 and at most 10. Needs --direction. Written with two decimals.
init-courses-read = Read the course file { $path }: { $count ->
        [one] 1 course
       *[other] { $count } courses
    }, fitted to the map.
init-courses-scales-ppen = Print scales come from the course file, one layout per scale. A course without a print scale gets the map scale, 1:{ $scale }.
init-courses-scales-iof = The course file is IOF XML. It has no print scales, so all courses print on one layout at the map scale, 1:{ $scale }. It has no control descriptions either, so the layout gets no description box.
init-courses-description-box = Each layout has a description box in the top-right corner of the map frame, with the cell size of the rule profile.
init-courses-crop = A course sheet cuts the map to the course on purpose, so the layouts have map_frame.crop = true.
init-written-courses = Wrote { $path } with { $layouts ->
        [one] one layout
       *[other] { $layouts } layouts
    } and { $assignments ->
        [one] one course assignment
       *[other] { $assignments } course assignments
    }, for { $kind } maps.
init-courses-layout = Layout { $layout } at 1:{ $scale }: { $paper }, passe-partout { $margin } mm, for { $courses }.
init-courses-no-fit = Warning: no A4 or A3 sheet shows the map at 1:{ $scale } without notes or errors, so layout { $layout } keeps A4. check reports this.
error-read-courses = could not read the course file { $path }
error-numbers-no-course-file = numbers accept needs a course file, and the project names none under [sources] courses
error-unknown-control = the course "{ $course }" has no control { $control }; its controls are { $known }
error-numbers-no-proposal = there is no proposal for control { $control } on the sheet of course "{ $course }": its number has no conflict. Give --direction and --gap to set a position yourself.
error-numbers-layout-conflict = the proposal for control { $control } (direction { $direction }° with a gap of { $gap } mm) comes from the sheet of course "{ $course }" and is not free for every course on layout { $layout }: it has a conflict on the sheets of { $courses }. Use --sheet to correct this course or part instead of the whole layout (other variations of the course and other courses of the same name share that correction), or give a position for all with --direction and --gap. The project file was left unchanged.
error-numbers-exists = the project file has a correction for control { $control } for { $scope } already. Edit the file to change it; numbers accept only adds new ones.
error-numbers-value = --direction needs a finite number, and --gap must be above 0 and at most { $max } mm
numbers-accepted = Added a correction for the number of control { $control } for { $scope } to { $path }: direction { $direction }° with a gap of { $gap } mm. Run check to see the result.
descriptions-about = Show or change where the control description of each course is printed.
descriptions-after-content = Without a subcommand the command lists the courses, as descriptions list does. A project folder named list, set or accept needs ./ in front (./set), or the command takes it for the subcommand. A course without a placement row prints its description where the layout's control_descriptions element puts it.
descriptions-list-about = List the courses with their placement row, where the description box went and how large its cells are, and the notes about it.
descriptions-set-about = Write the placement row of one course: where its description goes, what happens when no spot is free, and the cell size to start from.
descriptions-set-after-content = The row is a [[description_placements]] table. A new one goes to the end of the file as text; an existing one changes only the keys given. Everything else stays as it is, comments included. The program then loads the file again; if that fails, it puts the old content back. The fallback only counts for auto. A fixed position never falls back.
descriptions-after-exit-codes = Exit codes: 0 when the row is written (or, with --dry-run, worked out), 1 when the project or its course file cannot be loaded or written, 2 when the command line is wrong, the course is unknown or the project has no course file.
descriptions-accept-about = Replace the automatic spot of a course with a fixed position at the page corner nearest to it, so the sheet looks the same but no longer moves when the map or the course changes.
descriptions-accept-after-content = The course needs a row with at = "auto" for which the automatic found a free spot. The row then gets a fixed at (the page, the nearest corner and the distance from it) and the cell size the automatic used. Its fallback stays.
descriptions-accept-after-exit-codes = Exit codes: 0 when the row is written (or, with --dry-run, worked out), 1 when the project or its course file cannot be loaded or written, 2 when the command line is wrong, the course is unknown, the project has no course file, or there is nothing to accept (no row, a fixed row, or no free spot).
help-descriptions-course = Name of the course, as in the course file, or "<course>-<n>" for part n. set also takes a course that prints in parts, and accept needs one part of it.
help-descriptions-course-list = Only this course, with all its parts, or only the part "<course>-<n>". Default: every course of the course file.
help-descriptions-at = Where the description goes: auto, or CORNER[:X,Y][:page|:frame], for example top_right:5,5:frame. X and Y are mm inward from the corner, 0 when left out. The page is the default; frame is the map frame. Corners: top_left, top, top_right, left, centre, right, bottom_left, bottom, bottom_right. Default: auto for a new row, else the row's value.
help-descriptions-fallback = What auto does when no spot is free: warn prints the box anyway where it covers the least map detail, even over the course or another element, and warns; omit leaves the description out; back prints it on a back page.
help-descriptions-cell-mm = Cell size to start from, in mm on paper, 4 to 10. The automatic goes down from there when the box does not fit.
help-descriptions-columns = Columns the rows are spread over, 1 to 4. A wider, lower box suits a long course. Without it the element of the layout decides.
help-descriptions-dry-run = Work out the row and print it, with every check of the write, but write nothing.
descriptions-at-auto = automatic
descriptions-at-fixed = { $corner ->
        [top_left] at the top left corner
        [top] at the top edge
        [top_right] at the top right corner
        [left] at the left edge
        [centre] at the centre
        [right] at the right edge
        [bottom_left] at the bottom left corner
        [bottom] at the bottom edge
       *[bottom_right] at the bottom right corner
    } of the { $to ->
        [map_frame] map frame
       *[page] page
    }, { $x } mm and { $y } mm inward
descriptions-row-cell = , start cell { $cell } mm
descriptions-row-columns = , { $count ->
        [one] { $count } column
       *[other] { $count } columns
    }
descriptions-row = position { $at }, fallback { $fallback }{ $cell }{ $columns }
descriptions-added = Added the placement of { row-owner-of } to { $path }: { $row }. Run check to see the result.
descriptions-changed = Changed the placement of { row-owner-of } in { $path }: { $row }. Run check to see the result.
descriptions-unchanged = { row-owner-start } in { $path } already has this placement: { $row }.
descriptions-dry-run-added = Dry run, nothing written. { row-owner-start } would get a placement row in { $path }: { $row }.
descriptions-dry-run-changed = Dry run, nothing written. The placement of { row-owner-of } in { $path } would change to: { $row }.
descriptions-dry-run-unchanged = Dry run, nothing written. { row-owner-start } in { $path } already has this placement: { $row }.
descriptions-accepted = Pinned the description of { row-owner-of } in { $path } where the automatic put it: { $row }. Run check to see the result.
descriptions-line-box = Course "{ $course }" ({ $mode }): box { $width } by { $height } mm at { $x } mm, { $y } mm from the top left of the page, cells of { $cell } mm.
descriptions-line-box-warn = Course "{ $course }" ({ $mode }): no spot was free, so the box is printed anyway where it covers the least map detail, { $width } by { $height } mm at { $x } mm, { $y } mm from the top left of the page, cells of { $cell } mm.
descriptions-line-no-row = Course "{ $course }": no placement row, so the layout's control_descriptions element places the box.
descriptions-line-no-box = Course "{ $course }" ({ $mode }): no box on this sheet.
error-descriptions-no-course-file = descriptions needs a course file, and the project names none under [sources] courses
error-descriptions-no-project = descriptions needs the project file or its folder, or one of the subcommands list, set and accept
error-descriptions-cell = --cell-mm must be a number from { $min } to { $max } mm
error-descriptions-columns = --columns must be a whole number from 1 to { $max }
error-descriptions-at = --at takes auto or CORNER[:X,Y][:page|:frame], and "{ $text }" is neither. The corners are top_left, top, top_right, left, centre, right, bottom_left, bottom and bottom_right.
error-descriptions-no-row = nothing to accept: the project has no placement row for { row-owner }. Run descriptions set with --at auto first.
error-descriptions-fixed = nothing to accept: the position of { row-owner-of } is fixed already
error-descriptions-no-spot = nothing to accept: the automatic found no free spot for the description of { row-owner-of }. Run descriptions to see the notes.
error-load-changed-project = the project { $path } does not load with the new correction, so it was left as it was

# ---- masks window, masks corridor (M4 Task 4) ----
masks-about = Add masks for window and corridor orienteering to the project file.
masks-window-about = Add a mask for window orienteering: the map shows only in a circle around each control of a course.
masks-window-after-content = The radius is print mm on the sheet, at the print scale of the layout the course prints on, so a window looks the same at every scale. The mask stores it in map mm, though. After changing the print scale, delete the mask and run the command again. Without --controls every control of the course gets a window. --controls takes control codes separated by commas (31,32,35), or two control numbers joined by a dash (3-6) for the controls numbered 3 to 6 on the sheet; start and finish are not counted. The start and the finish always get a window, unless --no-start or --no-finish leaves it out. The windows do not overlap: at least the gap of --gap stays free between two of them. Two windows too close for that both get smaller, each in proportion to the radius it was asked for, and the command names them. No window shrinks below 5 mm radius; if the gap needs that, the command names the two controls and writes nothing. The new [[masks]] table goes to the end of the file as text, with a comment that says how it was made; with --assign the course's assignment gets the mask, or a new assignment follows the table. Everything before stays as it is, comments included. The program then loads the file again; if that fails, it puts the old content back.
masks-after-exit-codes = Exit codes: 0 when the mask is written, 1 when the project, its map or its course file cannot be loaded or written, or the changed file does not load (the old content is put back), 2 when the command line is wrong: an unknown course or control, a value out of range, a mask id the file has already, a course that has another mask, two windows too close for the gap, or a corridor that turns too sharply for its width.
masks-corridor-about = Add a mask for corridor orienteering: the map shows only in a corridor along a polyline you give. No rule says where a corridor goes, so the program does not draw one by itself.
masks-corridor-after-content = The points are map mm with y pointing up, as the status bar of the mapping program shows them, the same as centre_map_mm and the points under [[masks]]. The width is print mm on the sheet: at the print scale of the course's layout with --course, otherwise at the print scale all layouts share. The mask stores it in map mm, though. After changing the print scale, delete the mask and run the command again. The corridor runs half the width to each side of the polyline. Its ends are cut square, and turns up to 120° keep a pointed corner while sharper ones are cut off. The program refuses a corridor that turns back on itself, has a segment too short for the turn at its end, or comes back across itself; simplify the polyline there or reduce the width. The new [[masks]] table goes to the end of the file as text, as for masks window.
help-masks-window-course = Name of the course, as in the course file. For a course that prints in parts, name one part: "<course>-<n>". Its controls get the windows, and its layout gives the print scale.
help-masks-controls = Which controls get a window: codes separated by commas (31,32,35) or control numbers as a range (3-6). Default: every control. The start and the finish get their window either way.
help-masks-radius = Radius of every window in print mm, from 1 to 100. Default: 15.
help-masks-radius-for = Radius for one control, CODE=MM, such as 35=20; the start usually has the code STA1, the finish FIN1. Can be given more than once.
help-masks-gap = Smallest gap between the edges of two windows in print mm, from 1 to 100. Default: 3. Windows too close for it get a smaller radius.
help-masks-no-start = The start gets no window.
help-masks-no-finish = The finish gets no window.
help-masks-window-id = Id of the new mask. Default: window-<course>, with a number added when that is taken.
help-masks-window-assign = The course or part prints with the new mask: its assignment gets it, or a new assignment is added.
help-masks-points = The polyline as x,y;x,y;… in map mm with y up, decimals with a point, at least 2 points.
help-masks-width = Width of the corridor in print mm, from 1 to 100. Default: 10.
help-masks-corridor-id = Id of the new mask. Default: corridor-<n>, the first number not taken.
help-masks-corridor-assign = The course or part of --course prints with the new mask. Needs --course.
help-masks-corridor-course = The course, or the part "<course>-<n>", whose layout gives the print scale for the width.
error-masks-no-course-file = masks window and masks corridor --course need a course file, and the project names none under [sources] courses
error-bad-view-name = "{ $part }" is no view. Use no-paths, brown-only, no-north-lines, no:<code>,… or only:<code>,….
error-bad-view-empty = "{ $part }" lists no symbol code
error-bad-view-code = "{ $part }" is no symbol code such as 505 or 501.6
error-masks-map-scale = the map states no scale, so print mm cannot be turned into map mm
error-masks-id = a mask id needs 1 to { $max } characters and no control characters
error-masks-id-taken = the project file has a mask "{ $id }" already. Choose another id with --id, or change the mask in the file.
error-masks-course-has-mask = { $part ->
        [0] course
       *[other] part { $part } of course
    } "{ $course }" prints with the mask "{ $mask }" already. Change its assignment in the project file to use another one; the program does not replace it.
error-masks-part-no-mask = the assignment of part { $part } of course "{ $course }" has no_mask = true, so that part prints without a mask. Remove no_mask from this row in the project file and run the command again.
error-masks-assignment-inline = the assignment of { $part ->
        [0] course
       *[other] part { $part } of course
    } "{ $course }" is not written as a table [[assignments]] of its own, so the program cannot add the mask to it. Add mask = "{ $id }" to it by hand. The project file was left unchanged.
error-masks-assignments-inline = the assignments are not written as tables [[assignments]] in the file, so the program cannot add one for { $part ->
        [0] course
       *[other] part { $part } of course
    } "{ $course }". Add an assignment with mask = "{ $id }" by hand. The project file was left unchanged.
error-masks-radius-for = --radius-for takes CODE=MM, such as 35=20, and "{ $text }" is not written that way
error-masks-size = { $value } mm is outside { $min } to { $max } mm; radius, width and gap are print mm on the sheet
error-masks-selection = --controls takes control codes separated by commas (31,32,35) or a range of control numbers (3-6), and "{ $text }" is neither
error-masks-range = course "{ $course }" has the control numbers 1 to { $count }, so the range { $from }-{ $to } does not fit
error-masks-radius-unselected = control { $control } gets no window, so --radius-for cannot set its radius
error-masks-windows-too-close = { $stops } are { $distance } mm apart on paper, too close for two windows of at least { $min } mm radius with { $gap } mm between them. { $leave ->
        [start] Leave out the start with --no-start, or the control by listing the others with --controls
        [finish] Leave out the finish with --no-finish, or the control by listing the others with --controls
        [start-finish] Leave out the start with --no-start or the finish with --no-finish
       *[controls] Leave out one of them by listing the others with --controls
    }{ $max_gap ->
        [none] .
       *[other] , or give --gap { $max_gap } or less.
    }
error-masks-no-controls = course "{ $course }" has no control to put a window around
error-masks-no-position = control { $control } has no position on the map
error-masks-too-many-points = the mask would have more than { $max } points. Use fewer windows or a smaller radius.
error-masks-points = --points takes points as x,y;x,y;… in map mm with y up, decimals with a point, and "{ $text }" is not such a list
error-masks-too-few-points = a corridor needs at least 2 different points
error-masks-too-many-corridor-points = a corridor takes at most { $max } points
error-masks-point-out-of-reach = the point { $x }, { $y } lies beyond ±2 000 000 mm, the reach of an OOM map
error-masks-sharp-turn = the corridor turns too sharply at { $x }, { $y } for its width, so its edges would cross. Simplify the polyline there or reduce the width.
error-masks-self-intersecting = the corridor crosses itself near { $x }, { $y }. Simplify the polyline or reduce the width.
error-masks-invalid = the generated mask does not pass the check of the project file ({ $problem }). This is a bug; please report it.
error-masks-scales = the layouts print at different scales ({ $scales }), and the width is print mm. Give --course, so that the width follows the layout of that course.
error-load-changed-mask = the project { $path } does not load with the new mask, so it was left as it was
stop-start = the start
stop-start-acc = the start
stop-finish = the finish
stop-controls = { $count ->
        [one] control { $codes }
       *[other] controls { $codes }
    }
stop-start-code = start ({ $code })
stop-finish-code = finish ({ $code })
masks-window-comment = Windows of { $radius } mm radius on paper at 1:{ $scale } around { $controls } of course "{ $course }", at least { $gap } mm apart, made by masks window.
masks-window-radius-for = { $kind ->
        [start] The start has
        [finish] The finish has
       *[control] Control { $control } has
    } a window of { $radius } mm radius.
masks-window-written = Added the mask "{ $id }" to { $path }: { $count ->
        [one] one window
       *[other] { $count } windows
    } of { $radius } mm radius on paper at 1:{ $scale } around { $controls } of course "{ $course }", at least { $gap } mm apart.
masks-window-reduced = { $kind ->
        [start] The start has
        [finish] The finish has
       *[control] Control { $control } has
    } a window of { $radius } mm radius instead of { $requested } mm, to keep the gap.
masks-no-start-finish = { $which ->
        [start] The start has no window, so check names it. Without --no-start it gets one.
        [finish] The finish has no window, so check names it. Without --no-finish it gets one.
       *[both] The start and the finish have no window, so check names them. Without --no-start and --no-finish they get one.
    }
masks-corridor-comment = Corridor { $width } mm wide on paper at 1:{ $scale }, made by masks corridor from these points:
masks-corridor-written = Added the mask "{ $id }" to { $path }: a corridor { $width } mm wide on paper at 1:{ $scale } along { $count } points.
masks-assigned = { row-owner-start } prints with it now, on layout { $layout }.
masks-not-assigned = No course uses it yet. Name it in an assignment with mask = "{ $id }", or run the command again with --assign.
masks-run-check = Run check to see the result.

# ---- mcp (M5 Task 2) ----
mcp-about = Serve the project tools to an AI agent over MCP on standard input and output.
mcp-after-content = The server reads JSON-RPC messages from standard input and answers on standard output until standard input closes. Errors go to standard error. Paths in tool calls must be absolute. --lang sets the language of the messages in the results; a tool call can choose another one with its lang argument.
mcp-after-exit-codes = Exit codes: 0 when the client closes standard input, 1 when the server cannot start or the connection breaks, 2 when the command line is wrong.
mcp-error-relative-path = { $path } is a relative path; give an absolute path, because the server does not know the working folder of the agent
mcp-error-empty-path = the path is empty; give an absolute path
mcp-error-nul-path = the path { $path } contains a NUL character
mcp-error-internal = internal error: { $error }

# ---- MCP write tools (M5 Task 3) ----
error-assign-no-course-file = assign_mask needs a course file, and the project names none under [sources] courses
error-update-courses-differ = The course file {$given} is not the project's ({$project}). Edit [sources] courses in the project file by hand if the file should change.
error-update-no-course-file = The project names no course file under [sources] courses; pass one with --courses.
error-init-dry-run-needs-update = --dry-run works only with --update.
error-unknown-mask = the project has no mask variant "{ $id }"; it has { $known }
error-unknown-mask-none = the project has no mask variant "{ $id }": the project file has no [[masks]], and the course file has no white-out areas
error-edit-project = the project { $path } was not changed
error-not-editable-layout = the project { $path } was not changed: layout "{ $name }" is not written as a table [[layouts]] of its own, so the program cannot change it. Change it by hand.
error-not-editable-elements = the project { $path } was not changed: the elements of layout "{ $name }" are not written as tables [[layouts.elements]] of their own, so the program cannot change them. Change them by hand.
error-not-editable-shared = the project { $path } was not changed: the shared elements are not written as tables [[shared]] of their own, so the program cannot change them. Change them by hand.
error-not-editable-sources = the project { $path } was not changed: [sources] is not written as a table of its own, so the program cannot add the course file there. Add courses by hand.
error-not-editable-assignment = the project { $path } was not changed: the assignment of { $part ->
        [0] course
       *[other] part { $part } of course
    } "{ $name }" is not written as a table [[assignments]] of its own, so the program cannot change it. Change it by hand.
error-not-editable-description-placement = the project { $path } was not changed: the placement row of { $part ->
        [0] course
       *[other] part { $part } of course
    } "{ $name }" is not written as a table [[description_placements]] of its own (the rows may be a list in square brackets), so the program cannot change it. Change it by hand.
mcp-error-corridor-assign = assign needs a course; give the course whose sheet prints the corridor
mcp-error-numbers-position = direction and gap go together; give both, or leave both out to take the proposal of check_project
mcp-error-descriptions-accept-alone = accept takes no at, fallback, cell_mm or columns; send those in a call of their own
mcp-error-project-link = { $path } is a link, and the server does not change a project file through a link; give the path of the file it points to
mcp-error-cancelled = the client cancelled the call before it began, so nothing was written

# ---- MCP export (M5 Task 4) ----
error-export-stopped = { $count ->
    [0] the export stopped before the next sheet because the client cancelled the call or closed the connection; no PDF was written, and no partial file is left
    [one] the export stopped before the next sheet because the client cancelled the call or closed the connection; the PDF written before stays, and no partial file is left
   *[other] the export stopped before the next sheet because the client cancelled the call or closed the connection; the { $count } PDFs written before stay, and no partial file is left
}
mcp-error-export-layouts = layouts exports the layouts without courses, so it does not go with courses or single_file; leave out one or the other
mcp-error-export-written = { $error }. { $count ->
    [one] The PDF written before it stays: { $files }
   *[other] The { $count } PDFs written before it stay: { $files }
}

# ---- Wording for an AI agent (M5 Task 5): agent-<id> replaces <id> in the MCP server's results where the
# ---- CLI text names flags or commands. It uses only variables of <id>.
agent-error-kind-unknown = cannot tell the map kind from the file; give kind as sprint, schoolyard or forest
agent-error-title-control = the title must not contain line breaks, tabs or other control or invisible formatting characters
agent-error-no-course-file = courses and single_file need a course file, and the project names none under [sources] courses
agent-error-update-no-course-file = The project names no course file under [sources] courses; give one as courses.
agent-error-outside-project = { $path }: a link leads out of the project folder, so nothing is written there; replace the link with a real folder, or give the folder it leads to as out_dir
agent-error-project-exists = { $path } exists already; init_project does not overwrite it
agent-init-kind-flag = Map kind: { $kind } maps, as kind says.
agent-init-no-fit = Warning: no A4 or A3 sheet shows the map at 1:{ $scale } without notes or errors, so the project keeps A4. check_project reports this:
agent-init-courses-no-fit = Warning: no A4 or A3 sheet shows the map at 1:{ $scale } without notes or errors, so layout { $layout } keeps A4. check_project reports this.
agent-init-next = Call check_project on { $path } next.
agent-init-next-with-notes = Call check_project on { $path } next. It lists the notes above until the layout changes.
agent-note-number-conflict = Note: on the sheet of course "{ $course }" the number of control { $control } covers { $conflicts }. It is printed there all the same. { $proposal } To use that position, call numbers_accept with course "{ $course }", control "{ $control }" and scope sheet or layout_wide.{ $shared ->
        [yes] {" "}With scope sheet the correction applies to every course named "{ $base }".
       *[no] {""}
    }
agent-note-number-conflict-unsearched = Note: on the sheet of course "{ $course }" the number of control { $control } covers { $conflicts }. It is printed there all the same. The sheet reached its search limit, so there is no proposal. Set a position with numbers_accept, direction and gap.{ $shared ->
        [yes] {" "}With scope sheet the correction applies to every course named "{ $base }".
       *[no] {""}
    }
agent-error-numbers-no-course-file = numbers_accept needs a course file, and the project names none under [sources] courses
agent-error-numbers-no-proposal = there is no proposal for control { $control } on the sheet of course "{ $course }": its number has no conflict. Give direction and gap to set a position yourself.
agent-error-numbers-layout-conflict = the proposal for control { $control } (direction { $direction }° with a gap of { $gap } mm) comes from the sheet of course "{ $course }" and is not free for every course on layout { $layout }: it has a conflict on the sheets of { $courses }. Use scope sheet to correct this course or part instead of the whole layout (other variations of the course and other courses of the same name share that correction), or give a position for all with direction and gap. The project file was left unchanged.
agent-error-numbers-exists = the project file has a correction for control { $control } for { $scope } already. Edit the file to change it; numbers_accept only adds new ones.
agent-error-numbers-value = direction needs a finite number, and gap must be above 0 and at most { $max } mm
agent-numbers-accepted = Added a correction for the number of control { $control } for { $scope } to { $path }: direction { $direction }° with a gap of { $gap } mm. Call check_project to see the result.
agent-descriptions-added = Added the placement of { row-owner-of } to { $path }: { $row }. Call check_project to see the result.
agent-descriptions-changed = Changed the placement of { row-owner-of } in { $path }: { $row }. Call check_project to see the result.
agent-descriptions-accepted = Pinned the description of { row-owner-of } in { $path } where the automatic put it: { $row }. Call check_project to see the result.
agent-error-descriptions-no-course-file = set_description_placement needs a course file, and the project names none under [sources] courses
agent-error-descriptions-cell = cell_mm must be a number from { $min } to { $max } mm
agent-error-descriptions-columns = columns must be a whole number from 1 to { $max }
agent-error-descriptions-at = at takes "auto", the text CORNER[:X,Y][:page|:frame] or an object with to, corner and offset_mm, and "{ $text }" is none of these. The corners are top_left, top, top_right, left, centre, right, bottom_left, bottom and bottom_right.
agent-error-descriptions-no-row = nothing to accept: the project has no placement row for { row-owner }. Call set_description_placement with at auto first.
agent-error-descriptions-no-spot = nothing to accept: the automatic found no free spot for the description of { row-owner-of }. Call check_project to see the notes.
agent-error-masks-no-course-file = masks_window, and masks_corridor with a course, need a course file, and the project names none under [sources] courses
agent-error-masks-id-taken = the project file has a mask "{ $id }" already. Choose another id, or change the mask in the file.
agent-error-masks-course-has-mask = { $part ->
        [0] course
       *[other] part { $part } of course
    } "{ $course }" prints with the mask "{ $mask }" already. assign_mask gives it another one; masks_window and masks_corridor do not replace it.
agent-error-masks-part-no-mask = the assignment of part { $part } of course "{ $course }" has no_mask = true, so that part prints without a mask. Call the tool without assign, then give the part the new mask with assign_mask.
agent-error-masks-radius-for = each entry of radius_for is CODE=MM, such as 35=20, and "{ $text }" is not written that way
agent-error-masks-selection = controls takes control codes separated by commas (31,32,35) or a range of control numbers (3-6), and "{ $text }" is neither
agent-error-masks-radius-unselected = control { $control } gets no window, so radius_for cannot set its radius
agent-error-masks-windows-too-close = { $stops } are { $distance } mm apart on paper, too close for two windows of at least { $min } mm radius with { $gap } mm between them. { $leave ->
        [start] Leave out the start with no_start, or the control by listing the others in controls
        [finish] Leave out the finish with no_finish, or the control by listing the others in controls
        [start-finish] Leave out the start with no_start or the finish with no_finish
       *[controls] Leave out one of them by listing the others in controls
    }{ $max_gap ->
        [none] .
       *[other] , or set gap to { $max_gap } or less.
    }
agent-error-masks-points = points takes points as x,y;x,y;… in map mm with y up, decimals with a point, and "{ $text }" is not such a list
agent-error-masks-scales = the layouts print at different scales ({ $scales }), and the width is print mm. Give course, so that the width follows the layout of that course.
agent-masks-no-start-finish = { $which ->
        [start] The start has no window, so check_project names it. Without no_start it gets one.
        [finish] The finish has no window, so check_project names it. Without no_finish it gets one.
       *[both] The start and the finish have no window, so check_project names them. Without no_start and no_finish they get one.
    }
agent-masks-not-assigned = No course uses it yet. assign_mask assigns it to a course.
agent-masks-run-check = Call check_project to see the result.
agent-note-mask-unused = Info: no course uses the mask "{ $id }". assign_mask assigns it to a course; to drop it, delete its [[masks]] entry from the project file.

# ---- edit (M6 Task 2) ----
edit-about = Open a project for editing in a page in your browser.
edit-no-browser = Print the address and do not open the browser.
edit-listening = The editor is running at { $url }. Press Ctrl+C or click Done in the browser to stop it.
help-edit-port = Port on 127.0.0.1; 0 picks a free one.
error-serve = the editor could not start or stopped with an error

# ---- editor page (M6 Task 3); the page gets every editor-* and suite-* message through api/texts ----
suite-banner-dismiss = Dismiss
editor-page-title = freemapper-print editor
editor-pane-tree = Project
editor-tree-label = Parts of the project
editor-pane-sheet = Sheet preview
editor-pane-props = Properties
editor-props-heading = Properties
editor-props-empty = Nothing is selected.
editor-notices-heading = Notes
editor-notices-empty = No notes.
editor-toolbar-label = Sheet
editor-menu-file = File
editor-menu-edit = Edit
editor-menu-view = View
editor-menu-export = Export
editor-menu-done = Done
editor-menu-undo = Undo
editor-menu-redo = Redo
editor-menu-zoom-in = Zoom in
editor-menu-zoom-out = Zoom out
editor-menu-zoom-fit = Fit the page
editor-status-ready = Ready.
editor-status-closed = The editor has ended. You can close this window.
editor-closed-heading = The editor has ended
editor-status-lost = The connection to the editor is gone.
editor-status-project = Project
editor-status-scale = Scale
editor-status-page = Page

# ---- editor page: project tree and sheet preview (M6 Task 4) ----
editor-tree-sources = Sources
editor-tree-layouts = Layouts
editor-tree-masks = Masks
editor-tree-shared = Shared elements
editor-tree-assignments = Assignments
editor-source-map = Map: { $file }
editor-source-courses = Courses: { $file }
editor-layout-item = { $id } ({ $paper }, 1:{ $scale })
editor-mask-item-one = { $id } (1 polygon)
editor-mask-item-other = { $id } ({ $n } polygons)
editor-element-item = { $id } ({ $kind })
editor-assignment-item = { $course } to { $layout }
editor-assignment-item-mask = { $course } to { $layout } with { $mask }
editor-kind-title-block = title block
editor-kind-text = text
editor-kind-logo = logo
editor-kind-scale-check-bar = scale check bar
editor-kind-credit-line = credit line
editor-kind-copyright-line = copyright line
editor-kind-control-descriptions = control descriptions
editor-kind-footer = footer
editor-course-label = Course
editor-layout-label = Layout
editor-course-none = No course, layout only
editor-no-courses-hint = This project has no course file, so the sheet shows the layout without a course.
editor-sheet-loading = Drawing the sheet.
editor-sheet-drawn = The sheet is drawn.
editor-sheet-failed = The sheet could not be drawn.
editor-field-id = Id
editor-field-paper = Paper
editor-field-orientation = Orientation
editor-field-scale = Print scale
editor-field-polygons = Polygons
editor-field-layout = Layout
editor-field-course = Course
editor-field-controls = Controls
editor-field-masks = Masks
editor-field-file = File
editor-pick-element = Element { $id }
editor-pick-number = Number of control { $id }
editor-pick-map-object = Map object no. { $id } in the sheet
editor-pick-mask = Mask { $id }
editor-pick-nothing = Nothing is there.
editor-status-reloaded = The project file changed. The page shows its new state.
editor-status-scale-value = 1:{ $scale }

# ---- editor: answers to a write (M6 Task 5) ----
edit-stale = The project file changed after this page last read it. Load it again before you change anything.
edit-sheet-changed = The map, the course file or another file of the project changed after this sheet was drawn. Nothing was written. The sheet is drawn again now, so make the change once more.
edit-changed-outside = The project file was changed outside the editor, so undo and redo stop here. Load it again.
edit-nothing-undo = There is nothing to undo.
edit-nothing-redo = There is nothing to redo.
edit-logo-outside = A logo file must lie inside the project folder.
edit-no-sheet = The project has no sheet "{ $name }" any more. The course file or the project file changed; choose another sheet.
edit-no-element = The sheet has no element { $id }.
edit-no-number = The sheet has no number for control { $id }.

# ---- editor page: edits, forms, moving (M6 Tasks 5 and 6) ----
editor-reload = Reload
editor-changed-outside = The project file changed outside the editor.
editor-status-changed = Changed.
editor-status-undone = Undone.
editor-status-redone = Redone.
editor-status-refused = The change was not made.
editor-form-apply = Apply
editor-form-number-error = Enter a number.
editor-form-scale-error = Enter a whole number, or leave it empty for the map scale.
editor-layout-form-heading = Layout { $id }
editor-field-free-page = Free page size
editor-field-page-width = Page width (mm, portrait)
editor-field-page-height = Page height (mm, portrait)
editor-field-margin = Passe-partout width (mm)
editor-field-border = Frame line width (mm)
editor-field-north-lines = North lines
editor-field-score-points = Points in score numbers
editor-option-score-off = Code only
editor-option-score-dash = Code-points (33-5)
editor-option-score-parentheses = Code(points) (33(5))
editor-field-view = Training view
editor-view-placeholder = whole map; e.g. no-paths+no-north-lines
editor-scale-placeholder = Map scale
editor-option-auto = Automatic
editor-option-never = Never
editor-option-portrait = Portrait
editor-option-landscape = Landscape
editor-field-anchor-to = Anchored to
editor-anchor-page = Page
editor-anchor-map-frame = Map frame
editor-field-corner = Corner or edge
editor-corner-top-left = Top left
editor-corner-top = Top
editor-corner-top-right = Top right
editor-corner-left = Left
editor-corner-centre = Centre
editor-corner-right = Right
editor-corner-bottom-left = Bottom left
editor-corner-bottom = Bottom
editor-corner-bottom-right = Bottom right
editor-field-offset-x = Distance across (mm)
editor-field-offset-y = Distance down (mm)
editor-field-lines = Lines, one per row
editor-field-size = Text size (pt)
editor-field-box-white = White box behind the text
editor-field-logo-file = Image file, relative to the project file
editor-field-logo-width = Printed width (mm)
editor-field-cell = Cell size (mm)
editor-placeholders-label = Placeholders:
editor-move-shared-title = Move a shared element?
editor-move-shared-body = { $id } belongs to every layout. Moving it moves it in all of them.
editor-confirm-move = Move it
editor-cancel = Cancel
editor-pick-footer = The footer line
editor-description-heading = Control description of course { $course }
editor-description-position = Position
editor-description-auto = Automatic
editor-description-auto-none = Automatic, no free spot found
editor-description-fixed = Fixed
editor-description-from-element = Where the layout's element puts it
editor-description-size = Printed size
editor-description-size-value = Cells of { $cell } mm, box { $width } × { $height } mm
editor-description-size-box = Box { $width } × { $height } mm
editor-description-not-shown = Not on this sheet
editor-description-on-back = On a back page
editor-description-to-auto = Back to automatic
editor-description-find-spot = Place automatically
editor-description-fallback = If no spot is free
editor-fallback-warn = Print it anyway and warn
editor-fallback-omit = Leave it out
editor-fallback-back = Print it on a back page
editor-description-min-cell = Automatic placement shrinks the cells to no less than { $mm } mm (min_cell_mm in the project file).
editor-description-cell = Starting cell size (mm)
editor-description-hint = Drag the box or move it with the arrow keys to give it a fixed position on this course's sheet. The layout's element stays where it is.
editor-description-hint-other-layout = This sheet shows the course on another layout. To drag its description, choose the course's own layout { $layout }. The buttons and fields here still change the course's placement row, which counts on every layout.
editor-description-hint-no-row = The layout's element places this box. To give the course a placement of its own, choose Place automatically or drag the box. After that you can set what happens when no spot is free and the starting cell size.
edit-no-description = The sheet of course { $id } has no description box to move.
edit-description-other-layout = The description of course { $id } can only be moved on the sheet of its own layout. Choose that layout first.
editor-tree-layout-elements = Elements of layout { $id }
editor-layout-item-free = { $id } ({ $w } × { $h } mm, 1:{ $scale })
editor-menu-masks = Masks
editor-menu-mask-window = Window mask
editor-menu-mask-corridor = Corridor mask
editor-conflicts-heading = Control numbers in conflict
editor-number-accept = Accept the proposal
editor-number-own = Enter a position
editor-number-direction = Direction (degrees, 0 is east, counter-clockwise)
editor-number-gap = Gap to the circle (mm on paper)
editor-number-set = Set the position
editor-number-hint = You can also drag a number on the sheet. Here you type the position instead.
editor-scope-title = Where does the position apply?
editor-scope-body = You are placing the number of control { $control } on the sheet { $sheet }.
editor-scope-label = Applies to
editor-scope-layout = All sheets of layout { $layout }
editor-scope-sheet = Only this sheet
editor-scope-sheet-part-variations = Part { $part } of every printed variation of { $course }
editor-scope-sheet-variations = Every printed variation of { $course }
editor-scope-sheet-namesakes = Every course named { $course }
editor-scope-sheet-part-namesakes = Part { $part } of every course named { $course }
editor-leave-title = Throw away your work?
editor-leave-body = The mask mode holds work you have not applied, a corridor line or chosen controls. If you go on, it is lost.
editor-leave-discard = Throw it away
editor-leave-keep = Keep working
editor-mask-draw-hint = Drawing works with the mouse only. Without a mouse, use the fields below.
editor-mask-no-course = No course
editor-mask-controls = Controls
editor-mask-controls-hint = Codes such as 31,32 or places such as 2-5. Click a number on the sheet to add or remove its control. Empty means every control.
editor-mask-radius = Radius (mm on paper)
editor-mask-radius-for = Own radius, such as 35=20
editor-mask-gap = Gap between windows (mm on paper)
editor-mask-no-start = No window at the start
editor-mask-no-finish = No window at the finish
editor-mask-id = Id of the mask (optional)
editor-mask-assign = Print the course with this mask
editor-mask-window-heading = Window mask
editor-mask-window-add = Add the window mask
editor-mask-stop = Stop
editor-mask-click-number = Click the number of a control.
editor-mask-needs-courses = A window mask needs a course file.
editor-mask-corridor-heading = Corridor mask
editor-mask-corridor-add = Add the corridor mask
editor-mask-discard = Throw away the line
editor-mask-points = Points typed as x,y;x,y in map mm, y up
editor-mask-points-hint = Click the points on the sheet, and double-click the last one. Or type them here; typed points are used instead.
editor-mask-points-drawn = { $n } points drawn.
editor-mask-points-error = Draw at least two points or type them.
editor-mask-width = Width (mm on paper)
editor-mask-assign-heading = Print with mask { $id }
editor-mask-assign-button = Assign to the course
editor-mask-unassign = Print the course without a mask
editor-mask-assign-part = Print the part with this mask
editor-mask-assign-button-part = Assign to the part
editor-mask-unassign-part = Print the part without a mask
editor-sheet-part = { $name } (part { $part } of { $course })
editor-sheet-variation = { $name } (variation { $code } of { $course })
editor-sheet-twin = { $name } (no. { $n } of this name)
editor-assignment-part = { $course }, part { $part }
editor-assignment-item-no-mask = { $course } to { $layout } without a mask
editor-assignment-item-inherited = { $course } to { $layout }, from the course's row
editor-field-part = Part
editor-value-from-course = { $value }, from the course's row
editor-value-no-mask = none
editor-part-applies = This changes part { $part } of course { $course } only.
editor-part-applies-namesakes = This changes part { $part } of course { $course }.
editor-part-applies-variations = This changes part { $part } in every printed variation of course { $course }.
editor-applies-variations = This changes every printed variation of course { $course }.
editor-applies-namesakes = The course file has several courses with this name, and the change applies to all of them.
editor-part-mask-own = The row of the part has mask { $mask }.
editor-part-mask-off = The row of the part switches off the mask of the course.
editor-part-mask-inherited = The part has no mask setting of its own and prints with mask { $mask } from the course's row.
editor-part-mask-none = Neither the part nor its course has a mask.
editor-mask-white-outs = The white-out areas of the course file apply here: { $masks }.
editor-mask-dropped = The sheet changed, so the mask you had started is gone. Start it again.
editor-description-heading-part = Control description of part { $part } of course { $course }
editor-description-hint-inherited = The part takes this placement from the course's row. Your first change here writes a row for the part. The row of the course stays as it is.
editor-description-hint-no-row-part = The layout's element places this box. To give the part a placement of its own, choose Place automatically or drag the box. After that you can set what happens when no spot is free and the starting cell size.
editor-description-hint-other-layout-part = This sheet shows the part on another layout. To drag its description, choose the part's own layout { $layout }. The buttons and fields here still change the part's placement row, which counts on every layout.
editor-numbers-none = This sheet has no control numbers.

edit-ended = The editor has ended. The project file is { $path }.
editor-export-running = An export is already running. Wait for it or stop it first.
editor-menu-check = Check all sheets
editor-menu-export-single = All courses as one PDF
editor-menu-export-sheet = This sheet as PDF
editor-menu-export-all = All sheets as PDFs
editor-export-title = Export PDFs
editor-export-what-sheet = This sheet: { $name }
editor-export-what-all = All sheets, one PDF each
editor-export-what-single = All courses on the pages of one PDF
editor-export-dir = Folder for the PDFs
editor-export-dir-hint = The full path of a folder that exists, for example /Users/ann/pdfs on a Mac or C:\Users\Ann\pdfs on Windows. The browser cannot pick a folder, so you type it.
editor-export-go = Export
editor-export-stop = Stop
editor-export-close = Close
editor-export-no-dir = Type the folder first.
editor-export-running-status = Exporting: { $pages } done, last { $name }.
editor-export-starting = Exporting.
editor-export-done = Export finished.
editor-export-stopped = Export stopped.
editor-export-failed = The export failed.
editor-export-files = Files in { $dir }
editor-export-file = { $name }, { $kb } KiB
editor-export-file-single = { $name }, { $kb } KiB, { $pages } pages
editor-export-notes = Notes
editor-check-running = Checking the sheets.
editor-check-failed = The check failed.
editor-check-clear = All sheets are fine.
editor-check-attention = Some sheets need a look.
editor-check-file = Course file
editor-check-map-file = Map file
editor-severity-info = Info
editor-severity-warning = Warning
editor-severity-error = Error
editor-export-relative = The folder { $path } is not a full path. Type it from the root, for example /Users/ann/pdfs or C:\Users\Ann\pdfs.

# ---- update (ADR 0060) ----
update-about = Install a newer freemapper-print from the GitHub releases, after asking. A build from source says how to update it instead.
help-update-check = Only check: exit code 10 when a newer version exists, 0 when this one is current.
help-update-yes = Install without asking; needed when the input is not a terminal.
help-update-version = Install this version (x.y.z) instead of the newest one, also an older one.
help-update-rollback = Go back to the version the last update replaced.
help-update-mode = Store what the daily check does when it finds a newer version (default: notify). Works in every build, because it only writes the setting.
update-source-build = This freemapper-print was built from source, or by a release without signed updates. Get the newest version from https://github.com/HenryJobst/freemapper-print/releases/latest, or update the source with git pull and cargo build --release --locked.
update-current = freemapper-print { $version } is up to date.
update-available = freemapper-print { $new } is available (you have { $old }), released { $released }.
update-details =
    Release notes: { $notes }
    Download: { $size } MB
update-decimal-separator = .
update-ask = Install it now? [y/N]
update-not-installed = Nothing was installed.
update-needs-yes = the input is not a terminal, so freemapper-print cannot ask before installing; run freemapper-print update --yes to install without asking
update-installing = downloading and checking freemapper-print { $version }
update-done = freemapper-print updated from { $old } to { $new }. Release notes: { $notes }
update-mcp-needs-confirm = Nothing was installed. Ask the person first, then call install_update with confirm: true once they agree.
agent-update-source-build = This freemapper-print was built from source, or by a release without signed updates, so the update tools cannot install anything. Tell the person to get the newest version from https://github.com/HenryJobst/freemapper-print/releases/latest, or to run git pull and cargo build --release --locked in their clone.
update-mcp-restart = A running MCP server keeps the old version until the AI assistant restarts it.
update-mcp-restart-now = Restart the freemapper-print MCP server now; it still runs the old version.
update-rolled-back = Went back to freemapper-print { $version }. The version you left is kept as { $path }.
update-not-writable = cannot write to the program folder { $path }, and freemapper-print does not ask for administrator rights. Unpack the new release there by hand, or move freemapper-print to a folder you can write to.
update-too-old = freemapper-print { $new } cannot be installed by the self-update of { $old }; install { $needed } or newer by hand, see { $notes }
update-busy = another update or rollback is running in the program folder (lock file { $path }); wait for it to finish and try again
update-bad-signature = the release could not be verified ({ $error }); nothing was installed
update-no-manifest = the newest release cannot install itself (it has no update manifest); download it from { $page }
update-no-manifest-version = release { $version } does not exist or cannot install itself (it has no update manifest); see { $page }
update-no-asset = the release has no program for this system ({ $platform }); nothing was installed. Look for a fitting build on { $page }.
update-no-previous = there is no previous version to go back to ({ $path } is missing)
update-failed = the update failed: { $error }
update-mode-set = Update mode set to { $mode } in { $path }.
update-mode-env = FREEMAPPER_PRINT_UPDATE={ $value } overrides this setting while it is set.
update-mode-failed = could not write { $path }: { $error }
update-notice = freemapper-print { $new } is available (you have { $old }). Update with: freemapper-print update
update-applies-next-start = The new version applies from the next start of freemapper-print.
update-install-failed = Warning: freemapper-print { $new } was not installed: { $error }
update-note-manual = freemapper-print { $new } is available (you have { $old }), but freemapper-print update cannot install it. Install { $needed } or newer by hand, see { $notes }
update-note-bad-signature = Warning: the newest freemapper-print release could not be verified ({ $error }). Nothing was installed.
agent-update-notice = Note for the person: freemapper-print { $new } is available (this is { $old }). Ask them before calling install_update.
agent-update-note-manual = Note for the person: freemapper-print { $new } is available (this is { $old }), but install_update cannot install it. Install { $needed } or newer by hand, see { $notes }
agent-update-note-bad-signature = Note for the person: the newest freemapper-print release could not be verified ({ $error }). Nothing was installed. Tell them, and do not install it some other way.
update-no-config-dir = no configuration folder on this system; set FREEMAPPER_PRINT_CONFIG_DIR

## Paper frames

frames-about = Add a layout for each paper frame freemapper keeps for the map, and report what it did.
frames-after-content = The frames come from templates/paper-frame.omap next to the map. Each one becomes a layout of its paper and orientation, centred on the frame and printed at the map scale, so the printed sheet is the frame. A layout that prints a frame already is left alone; no layout is changed or replaced. Papers other than A4 and A3 become free pages. An OCAD file (.ocd) has no frames, so the command adds no layout for it.
help-frames-dry-run = Only say which layouts would be added; write nothing.
frames-none = The map has no paper frames.
frames-added = Added layout { $layout }: { $width } × { $height } mm in portrait, print scale 1:{ $scale }.
frames-would-add = Would add layout { $layout }: { $width } × { $height } mm in portrait, print scale 1:{ $scale }.
frames-present = Already printed by a layout: { $layouts }.
frames-skipped = Paper frames left out because their tags or their line are unusable: { $count }.
error-read-frames = could not read the paper frames in { $path }
init-frames = The map has paper frames. Added { $count ->
        [one] 1 layout
       *[other] { $count } layouts
    } for them: { $layouts }.
editor-frames-button = Add the paper frames as layouts
editor-frames-hint = Adds a layout for each paper frame freemapper keeps for the map. A layout that prints a frame already stays as it is. Undo takes the new layouts back.
editor-frames-none = The map has no paper frames.
editor-frames-result = { $added ->
        [0] No new layout; every one of the { $found } paper frames is printed already.
        [one] Added 1 layout for the { $found } paper frames: { $layouts }.
       *[other] Added { $added } layouts for the { $found } paper frames: { $layouts }.
    }

start-console-line = The start page is opening in your browser at { $url }. Ctrl+C ends the program.
start-press-enter = Press Enter to close this window.
start-error-relative-path = Give the file and folder paths in full, starting at the root of the drive.
start-error-kind = The map kind must be sprint, schoolyard or forest.
start-error-browse-kinds = The kind of files to list must be omap, courses or folder.
start-error-map-missing = Name the map.
start-browse-not-absolute = The folder path must be absolute.
start-browse-dotted = The folder path must not contain "..".
start-browse-not-folder = This path is not a folder.
start-browse-unreadable = The folder cannot be read.
start-browse-unreadable-why = The folder cannot be read: { $why }.
start-browse-denied = permission denied
start-browse-missing = it does not exist
start-place-documents = Documents
start-place-home = Home
start-recent-write-failed = The list of recent projects could not be saved: { $reason }

# The start view of the editor page (the program started without arguments).
editor-start-heading = Start
editor-start-recent-heading = Recent projects
editor-start-recent-empty = No recent projects yet.
editor-start-open-heading = Open a project
editor-start-open-button = Choose a project folder…
editor-start-create-heading = Create a project
editor-start-map = Map (.omap or .ocd)
editor-start-courses = Courses (optional)
editor-start-folder = Project folder
editor-start-none = Nothing chosen
editor-start-choose = Choose…
editor-start-clear = Remove
editor-start-create = Create project
editor-start-done = Done
editor-start-kind-question = Which kind of map is this?
editor-start-kind-sprint = Sprint
editor-start-kind-schoolyard = Schoolyard
editor-start-kind-forest = Forest
editor-start-exists = This folder holds a project already.
editor-start-open-existing = Open that project
editor-start-picker-omap = Choose a map
editor-start-picker-courses = Choose a course file
editor-start-picker-folder = Choose a folder
editor-start-picker-places = Places
editor-start-picker-up = Up one folder
editor-start-picker-use = Use this folder
editor-start-picker-empty = Nothing to choose here.

## init --update
help-init-update = Add what is new in the course file to the existing project in the folder: a layout for each print scale no course layout has, and an assignment for each course that has none. A new course at a new scale counts as new; a course that is assigned already stays as it is. Nothing else changes. Takes no --map, --title or --kind.
help-init-dry-run = With --update: only say what would be added; write nothing.
update-layout-added = Added layout { $layout }: { $paper }, passe-partout { $margin } mm, print scale 1:{ $scale }.
update-layout-would-add = Would add layout { $layout }: { $paper }, passe-partout { $margin } mm, print scale 1:{ $scale }.
update-assigned = Assigned "{ $course }" to { $layout }.
update-would-assign = Would assign "{ $course }" to { $layout }.
update-present = { $count ->
        [one] One course was assigned already.
       *[other] { $count } courses were assigned already.
    }
update-stale-no-course = Note: the project assigns "{ $course }", but the course file has no such course. Nothing was removed.
update-stale-scale = Note: "{ $course }" prints on { $layout } at 1:{ $layout_scale }, but the course file says 1:{ $file_scale }. Nothing was changed. To give the course another layout, delete its assignment in the project file and run init --update again.
update-nothing-new = Nothing is new: every course has an assignment.
update-dry-run = Dry run, nothing written.
error-update-course-file-missing = The project's course file ({$project}) is missing, and {$given} is another file. Put the old file back, or change [sources] courses in the project file by hand to the new one.
error-update-changed-meanwhile = The project file { $path } changed while it was being updated: a table that init --update was to add is in it now. The program overwrites nothing. Look at the file and run init --update again.
error-update-stopped = The update of { $path } stopped part-way. Written already: { $sources ->
        [yes] [sources] courses, { $layouts } layouts and { $assignments } assignments.
       *[other] { $layouts } layouts and { $assignments } assignments.
    } The file still loads. Cause: { $cause } Fix that and run init --update again; it adds what is missing.
agent-error-update-stopped = The update of { $path } stopped part-way. Written already: { $sources ->
        [yes] [sources] courses, { $layouts } layouts and { $assignments } assignments.
       *[other] { $layouts } layouts and { $assignments } assignments.
    } The file still loads. Cause: { $cause } Fix that and call update_project again; it adds what is missing.
agent-update-stale-scale = Note: "{ $course }" prints on { $layout } at 1:{ $layout_scale }, but the course file says 1:{ $file_scale }. Nothing was changed. To give the course another layout, delete its assignment in the project file and call update_project again.
update-sources-added = Entered the course file under [sources] courses: { $path }.
update-sources-would-add = Would enter the course file under [sources] courses: { $path }.
agent-error-variant-needs-one-course = variants needs exactly one entry in courses
agent-error-variant-part = variants takes whole variations, and { $code } names a part of one. To export that part alone, give "{ $name }" in courses and leave out variants.
agent-error-variant-sheet = variants needs a course with forks or loops, and "{ $name }" is only a part or a variation. To export it, give "{ $name }" in courses and leave out variants.
agent-error-variant-sheet-course = For chosen variations of course "{ $course }", give "{ $course }" in courses and their codes in variants.
agent-error-variant-plain-course = course "{ $course }" has no forks or loops, so it has no variations for variants
agent-error-variant-too-many = variants asks for { $count } variations of course "{ $course }", and at most { $max } print in one run
agent-error-nothing-chosen = course "{ $course }" has { $saturated ->
        [yes] more than 18 quintillion
       *[other] { $count }
    } variations and none is chosen; the first codes are { $codes }. Give variants with "{ $course }" as the one entry in courses, or list codes as variations = ["…"] on its [[assignments]] row.
agent-note-course-variations = Note: course "{ $course }" has { $count } variations (forks or loops in Purple Pen) and none is chosen, so it does not print. Its codes are { $codes }. Choose codes with variations = ["…"] on the course's [[assignments]] row, with export_project (courses "{ $course }" and variants), or with a team table under [sources] assignments.
agent-note-course-variations-many = Note: course "{ $course }" has { $saturated ->
        [yes] more than 18 quintillion
       *[other] { $count }
    } variations (forks or loops in Purple Pen) and none is chosen, so it does not print. check_project shows its first codes. Choose codes with variations = ["…"] on the course's [[assignments]] row, with export_project (courses "{ $course }" and variants), or with a team table under [sources] assignments.
