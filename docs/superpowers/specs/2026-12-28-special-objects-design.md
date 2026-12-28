# Special objects on course sheets, three corrections: design

Date: 2026-12-28
Status: Accepted by the user on 2026-12-28

## Intent
Three faults found while building the course parts (issue #35) concern the special objects of a Purple Pen file. Each was
reproduced with the program before this design.

## Corrections
1. **Page size.** `fits_frame` takes the page that prints (`LayoutSpec::portrait_mm`) instead of the nominal paper. An A3
   page given as `page_mm = [297.0, 420.0]` then centres like `paper = "A3"`. Existing sheets with `page_mm` and special
   objects can move; the changelog says so under "Changed".
2. **Objects of another course.** A printed variation takes only the objects of its own course, also when another course
   with forks, or a refused one, has its name.
3. **Memory.** The variation names added to special objects are paid from a budget of 16 MiB. Past it the course file is
   refused with a message.

## Non-goals
- No change to freemapper-core and none to the project file.
- Two courses of the same name still share their objects, because the file links them by name after reading.

## Approaches
1. **Correct all three in print (picked).** One function replaces the calls to core's `share_specials`.
2. Change `share_specials` in core. This needs a core release and touches courseplan for a function only print calls.
3. A setting that keeps the old centring for existing projects. It would keep the fault; `centre_map_mm` already fixes the
   centre of a sheet.
