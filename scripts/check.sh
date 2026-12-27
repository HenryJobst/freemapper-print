#!/usr/bin/env bash
# The gates that CI and a commit run over this repository (ADR 0070).
#
#   scripts/check.sh                 # all cheap gates
#   scripts/check.sh typos links     # only these
#   scripts/check.sh spdx --fix      # write the licence line into files that lack it
#   scripts/check.sh tests --fix     # rewrite the test count in docs/tests.json
#   scripts/check.sh sbom --fix      # rewrite docs/sbom.cdx.json
#   scripts/check.sh mutants-plan    # print the shards CI splits `mutants` into, as JSON, and run nothing
#
# Gates:
#   spdx       every Rust file starts with the licence line
#   typos      the English documents carry no misspelling (typos, `_typos.toml`)
#   links      internal links and anchors resolve (lychee, offline)
#   secrets    no secret in the history (gitleaks, `.gitleaks.toml`)
#   machete    no dependency is declared and never used
#   actions    every action in `.github/workflows` hangs on a commit
#   adr        `docs/adr/README.md` lists exactly the ADRs that exist
#   changelog  `CHANGELOG.md` and `CHANGELOG.en.md` match `Cargo.toml`
#   badges     the README badges match the repository's data
#   tests      `docs/tests.json` names the number of tests the sources declare (`tests --fix` rewrites it)
#   budget     the timed test run (`TEST_SECONDS`) stays within `budget_seconds` of `docs/tests.json`
#   sbom       `docs/sbom.cdx.json` is the CycloneDX list of the CLI's dependencies
#   architecture the library crate depends on neither the CLI nor a front-end or network crate
#   badges     the README badges match the data in the repository
#   doc        rustdoc builds without warnings
#   coverage   line coverage is not below its floor or its snapshot
#   msrv       the workspace builds with the documented MSRV
#   complexity no function is more complex than the baseline in `clippy.toml`
#   hack       the workspace checks with each feature alone and with none
#   mutants    every mutant of the changed lines is caught by a test
#
# `coverage`, `doc`, `msrv`, `complexity`, `hack` and `mutants` build the
# workspace and stay out of the default run; CI gives each its own job.
# `mutants` reads the diff against `$MUTANTS_BASE` (default `github/main`). With `$MUTANTS_SHARD` (`k/n`, k from 0)
# it tests that part of the mutants, without it all of them.
# `sbom --fix` rewrites the committed list. The tools installed on the runner are pinned
# in `.github/workflows/ci.yml`; locally, `cargo install` or a release archive
# of the same version does the job.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

header='// SPDX-License-Identifier: AGPL-3.0-or-later'

# Floor of the line coverage in tenths of a percent. It catches a drop and is
# raised by hand once the code has grown into it; `docs/coverage.json` is the
# snapshot that follows the last measurement upwards.
#
# Coverage instrumentation differs between platforms and compiler patches: the
# same code measured 96.6 % on macOS and 96.3 % on Linux. A difference within
# this many tenths of a percent is noise, not a drop, and does not rewrite the
# snapshot.
coverage_tolerance=3

coverage_floor=950

failed=0

report() {
  echo "check.sh: $*" >&2
  failed=1
}

# Every Rust file in the repository, so a build script or example cannot slip
# past the header.
rust_files() {
  git ls-files '*.rs'
}

# The English documents. German documents, examples with German text inside
# their English README, fixtures and the vendor tree are not spell-checked;
# `_typos.toml` holds the German words that stand as quotes in English text.
english_documents() {
  git ls-files '*.md' | grep -Ev \
    '^(examples/|tests/fixtures/|assets/|docs/ai-cost/|docs/manual/de\.md$|docs/glossary\.md$|README\.md$|CHANGELOG\.md$)' |
    grep -E '(\.en\.md$|(^|/)AGENTS\.md$|(^|/)CLAUDE\.md$|^docs/adr/|^docs/superpowers/|/en\.md$)'
}

gate_spdx() {
  local fix=$1
  local file first tmp

  while IFS= read -r file; do
    first=$(head -n 1 "$file")

    if [ "$first" = "$header" ]; then
      continue
    fi

    if [ "$fix" = 1 ]; then
      tmp=$(mktemp)
      { printf '%s\n\n' "$header"; cat "$file"; } >"$tmp"
      mv "$tmp" "$file"
      continue
    fi

    report "no licence line in $file"
  done < <(rust_files)
}

gate_typos() {
  local files
  files=$(english_documents)

  if [ -z "$files" ]; then
    report "no English document found; the pattern in scripts/check.sh is stale"
    return
  fi

  # The file list goes through the config so that `--force-exclude` applies.
  echo "$files" | typos --config _typos.toml --force-exclude --format brief --file-list -
}

gate_links() {
  # Offline and with fragments: the check looks at this repository, not at the
  # internet, and `#anchor` links are half of the cross-references here. The
  # plans and specs under `docs/superpowers/` are a record of how the code
  # came to be, not living documents: they name files as they stood then.
  lychee --offline --no-progress --include-fragments \
    $(git ls-files '*.md' | grep -Ev '^(tests/fixtures/|docs/superpowers/)') ||
    report "a link does not resolve"
}

gate_secrets() {
  # The whole history: a token that left the working tree must still surface.
  gitleaks git --config .gitleaks.toml --redact --no-banner --exit-code 1 ||
    report "gitleaks found a secret"
}

gate_machete() {
  cargo machete || report "a dependency is declared and never used"
}

gate_actions() {
  local file value ref

  while IFS= read -r file; do
    while IFS= read -r line; do
      value=${line#*uses:}
      value=${value%%#*}
      value=$(printf '%s' "$value" | tr -d "[:space:]\"'")

      # A local action stands in this repository and needs no pin.
      case "$value" in
      ./* | '') continue ;;
      esac

      ref=${value##*@}

      if [ "$ref" = "$value" ] || ! [[ "$ref" =~ ^[0-9a-f]{40}$ ]]; then
        report "$file: '$value' hangs on a tag, not on a commit"
      fi
    done < <(grep -E '^[[:space:]]*(-[[:space:]]*)?uses:' "$file")
  done < <(git ls-files '.github/workflows/*.yml')
}

gate_adr() {
  local table=docs/adr/README.md
  local file name

  while IFS= read -r file; do
    name=$(basename "$file")

    if ! grep -qF "]($name)" "$table"; then
      report "$table has no row for $name"
    fi
  done < <(git ls-files 'docs/adr/[0-9]*.md')

  while IFS= read -r name; do
    if [ ! -f "docs/adr/$name" ]; then
      report "$table names docs/adr/$name, which does not exist"
    fi
  done < <(grep -oE '\]\([0-9]{4}-[^)]*\.md\)' "$table" | sed -e 's/^](//' -e 's/)$//' | sort -u)
}

gate_changelog() {
  local version headings_de headings_en

  version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)

  if [ -z "$version" ]; then
    report "no version in Cargo.toml"
    return
  fi

  grep -q "^## \[$version\]" CHANGELOG.md || report "CHANGELOG.md has no section for $version"
  grep -q "^## \[$version\]" CHANGELOG.en.md || report "CHANGELOG.en.md has no section for $version"

  # The section for the next change is optional, because a release turns it into
  # the released one; it must stand in both files or in neither.
  if [ "$(grep -c '^## \[Unveröffentlicht\]' CHANGELOG.md)" -ne \
    "$(grep -c '^## \[Unreleased\]' CHANGELOG.en.md)" ]; then
    report "one changelog has an open section for the next change, the other has not"
  fi

  headings_de=$(grep -E '^## \[' CHANGELOG.md | sed -e 's/^## \[Unveröffentlicht\]/## [Unreleased]/' -e 's/ - .*//')
  headings_en=$(grep -E '^## \[' CHANGELOG.en.md | sed -e 's/ - .*//')

  if [ "$headings_de" != "$headings_en" ]; then
    report "CHANGELOG.md and CHANGELOG.en.md name different versions"
  fi
}

gate_badges() {
  # Called through `bash` so the gate works before the file carries its
  # executable bit.
  bash scripts/badges.sh --check || report "the README badges are out of date; run scripts/badges.sh"
}

gate_doc() {
  RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps || report "rustdoc warns"
}

gate_coverage() {
  local measured tenths snapshot floor

  cargo llvm-cov --workspace --all-features --json --summary-only \
    --output-path target/coverage.json >/dev/null || {
    report "cargo llvm-cov failed"
    return
  }

  measured=$(python3 - <<'PY'
import json
data = json.load(open("target/coverage.json"))
print(data["data"][0]["totals"]["lines"]["percent"])
PY
)

  tenths=$(python3 -c "print(round(float('$measured') * 10))")

  # The first run writes the snapshot; every later run compares against it.
  if [ ! -f docs/coverage.json ]; then
    snapshot=0
  else
    snapshot=$(python3 - <<'PY'
import json
print(round(float(json.load(open("docs/coverage.json"))["lines"]) * 10))
PY
)
  fi
  floor=${MERGEWARDEN_COVERAGE_FLOOR:-$coverage_floor}

  echo "check.sh: line coverage $((tenths / 10)).$((tenths % 10)) % (floor $((floor / 10)).$((floor % 10)) %, snapshot $((snapshot / 10)).$((snapshot % 10)) %)"

  if [ "$tenths" -lt "$floor" ]; then
    report "line coverage is $((tenths / 10)).$((tenths % 10)) %, below the floor of $((floor / 10)).$((floor % 10)) %"
    return
  fi

  if [ $((tenths + coverage_tolerance)) -lt "$snapshot" ]; then
    report "line coverage dropped to $((tenths / 10)).$((tenths % 10)) %, below the snapshot of $((snapshot / 10)).$((snapshot % 10)) %; add tests, or lower docs/coverage.json deliberately"
    return
  fi

  if [ $((tenths - coverage_tolerance)) -gt "$snapshot" ]; then
    printf '{\n  "lines": "%s.%s"\n}\n' "$((tenths / 10))" "$((tenths % 10))" >docs/coverage.json
    echo "check.sh: snapshot raised to $((tenths / 10)).$((tenths % 10)) % in docs/coverage.json; commit it"
  fi
}

gate_msrv() {
  local msrv
  msrv=$(sed -n 's/^rust-version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)

  if [ -z "$msrv" ]; then
    report "no rust-version in Cargo.toml"
    return
  fi

  # `rust-version` names the minor ("1.88"); the toolchain wants the patch.
  case "$msrv" in
  *.*.*) ;;
  *) msrv="$msrv.0" ;;
  esac

  rustup run "$msrv" cargo check --workspace --all-features --locked ||
    report "the workspace does not build with the documented MSRV $msrv"
}

# The SBOM of the CLI is the list that ships. The tool writes a random serial
# number, a time stamp, the build host and absolute paths into it; they are
# dropped so that the same dependencies give the same file (ADR 0072).
sbom_file=docs/sbom.cdx.json

sbom_render() {
  local out=$1 raw
  raw=$(mktemp -d)

  cargo cyclonedx --manifest-path crates/freemapper-print-cli/Cargo.toml \
    --format json --spec-version 1.5 --all-features --target all --override-filename sbom \
    >/dev/null 2>&1 || return 1
  mv crates/freemapper-print-cli/sbom.json "$raw/sbom.json"
  # The tool writes one file per workspace member; only the CLI is the product.
  rm -f crates/*/sbom.json

  python3 - "$raw/sbom.json" "$root" "$out" <<'PY'
import json
import sys

source, root, target = sys.argv[1:4]
text = open(source).read().replace(root, ".")
data = json.loads(text)
data.pop("serialNumber", None)
data["metadata"].pop("timestamp", None)
data.pop("properties", None)
with open(target, "w") as handle:
    json.dump(data, handle, indent=2, sort_keys=True)
    handle.write("\n")
PY
  rm -rf "$raw"
}

gate_sbom() {
  local fix=$1
  local fresh
  fresh=$(mktemp)

  sbom_render "$fresh" || {
    report "cargo cyclonedx failed"
    return
  }

  if [ "$fix" = 1 ]; then
    cp "$fresh" "$sbom_file"
  elif ! diff -q "$fresh" "$sbom_file" >/dev/null 2>&1; then
    diff "$sbom_file" "$fresh" | head -n 40 >&2 || true
    report "$sbom_file is out of date; run scripts/check.sh sbom --fix"
  fi
  rm -f "$fresh"
}

# The threshold in `clippy.toml` is the highest complexity the code had when
# the gate came (35); the lint is off elsewhere, so only this gate enforces it.
gate_complexity() {
  cargo clippy --locked --workspace --all-targets -- -D clippy::cognitive_complexity ||
    report "a function is more complex than the threshold in clippy.toml"
}

gate_hack() {
  # No `--no-dev-deps`: it rewrites the manifests and with them the lock file, which `--locked` forbids.
  cargo hack check --locked --workspace --each-feature ||
    report "the workspace does not check with each feature alone"
}

# Mutation testing on the diff only: a whole-workspace run would take hours.
# `cargo-mutants` copies the tree without `.git`, so a test that reads the
# repository's own history fails the baseline there (ADR 0072); the tests of
# this workspace read their fixtures from the tree and need no history.
mutants_base=${MUTANTS_BASE:-github/main}
mutants_diff=target/mutants.diff

# Writes the diff that `mutants` and `mutants-plan` read.
write_mutants_diff() {
  mkdir -p target
  git diff "$mutants_base"...HEAD -- '*.rs' >"$mutants_diff"
}

# The shards for the CI matrix as a JSON list: one per started 50 mutants, at least 1 and at most 16
# (ADR 0072). An error of git or cargo-mutants ends the script, so a failed count never looks like
# "nothing to test".
mutants_plan() {
  local list=target/mutants.list
  write_mutants_diff
  : >"$list"
  if [ -s "$mutants_diff" ]; then
    cargo mutants --list --in-diff "$mutants_diff" >"$list"
  fi

  local count shards
  count=$(wc -l <"$list")
  shards=$(((count + 49) / 50))
  [ "$shards" -ge 1 ] || shards=1
  [ "$shards" -le 16 ] || shards=16
  echo "check.sh: $((count)) mutants, $shards shards" >&2

  local k plan=
  for ((k = 0; k < shards; k++)); do
    plan+="${plan:+,}\"$k/$shards\""
  done
  echo "[$plan]"
}

gate_mutants() {
  write_mutants_diff
  if [ ! -s "$mutants_diff" ]; then
    echo "check.sh: no Rust change against $mutants_base, nothing to mutate"
    return
  fi

  local shard=()
  if [ -n "${MUTANTS_SHARD:-}" ]; then
    shard=(--shard "$MUTANTS_SHARD")
  fi

  # Exit code 2 is a missed mutant, 3 a timeout: a mutant that makes a loop
  # endless was stopped by the clock, which is how a test catches it. With both,
  # cargo-mutants returns 3, so only an empty `missed.txt` proves that none was missed.
  local status=0 missed=mutants.out/missed.txt
  # Bash 3.2 of macOS takes an empty array for an unset variable, hence the `+`.
  cargo mutants --in-diff "$mutants_diff" ${shard[@]+"${shard[@]}"} --jobs 2 --timeout-multiplier 5 --no-shuffle ||
    status=$?
  case "$status" in
  0) ;;
  3)
    echo "check.sh: some mutants ran into the timeout; they count as caught" >&2
    if [ ! -r "$missed" ]; then
      report "cannot read $missed, so nothing shows whether other mutants survived"
    elif [ -s "$missed" ]; then
      report "a mutant of the changed lines survived; see $missed"
    fi
    ;;
  *) report "a mutant of the changed lines survived or the baseline failed; see mutants.out/" ;;
  esac
}

# The library is the part of freemapper-print other programs may build on: it reads, draws and
# writes, and it knows no command line, no server, no network client and no user settings.
# Those belong to the CLI, which depends on the library and never the other way round (ADR 0073).
# Every workspace member must be placed in a layer here, so a new crate is a decision.
gate_architecture() {
  cargo metadata --format-version 1 --no-deps --locked | python3 -c '
import json
import sys

LAYERS = {"freemapper-print": "library", "freemapper-print-cli": "driver"}
# What only the driver may use: argument parsing, the MCP and web servers, the async runtime,
# the update client and its settings folders, and the CLI texts.
DRIVER_ONLY = {
    "anyhow", "axum", "clap", "dirs", "fluent-bundle", "freemapper-text", "freemapper-update",
    "rmcp", "rust-embed", "schemars", "tokio", "ureq",
}

problems = []
for package in json.load(sys.stdin)["packages"]:
    name = package["name"]
    layer = LAYERS.get(name)
    if layer is None:
        problems.append(f"{name} is in no layer; place it in LAYERS in gate_architecture")
        continue
    if layer != "library":
        continue
    for dependency in package["dependencies"]:
        if dependency["kind"] == "dev":
            continue
        target = dependency["name"]
        if LAYERS.get(target) == "driver":
            problems.append(f"{name} depends on the driver {target}")
        elif target in DRIVER_ONLY:
            problems.append(f"{name} depends on {target}, which only the driver may use")

for problem in problems:
    print(problem, file=sys.stderr)
sys.exit(1 if problems else 0)
' || report "the crate layers are violated (ADR 0073)"
}

# The tests the sources declare: every `#[test]` and `#[tokio::test]`, counted over the tracked
# Rust files. It needs no build and reads the same on every system, which a run does not
# (tests for one platform only); doc tests are not counted (ADR 0074).
tests_declared() {
  git ls-files -z '*.rs' | xargs -0 grep -hE '^[[:space:]]*#\[(tokio::)?test\b' | wc -l | tr -d ' ' || true
}

gate_tests() {
  local fix=$1
  local declared
  declared=$(tests_declared)

  if [ "$fix" = 1 ]; then
    python3 - "$declared" <<'PY'
import json
import sys

path = "docs/tests.json"
with open(path) as handle:
    data = json.load(handle)
data["tests"] = int(sys.argv[1])
with open(path, "w") as handle:
    json.dump(data, handle, indent=2)
    handle.write("\n")
PY
    return
  fi

  local recorded
  recorded=$(python3 -c 'import json; print(json.load(open("docs/tests.json"))["tests"])') ||
    {
      report "docs/tests.json is missing or unreadable"
      return
    }
  if [ "$declared" != "$recorded" ]; then
    report "the sources declare $declared tests, docs/tests.json says $recorded; run scripts/check.sh tests --fix"
  fi
}

# CI times its main test run on Linux and passes the seconds in `TEST_SECONDS`. The budget is
# set by hand with room above the measured time and is raised only with a reason in the commit.
gate_budget() {
  local seconds=${TEST_SECONDS:-}
  local budget

  if [ -z "$seconds" ]; then
    report "budget needs the seconds of the test run in TEST_SECONDS"
    return
  fi
  budget=$(python3 -c 'import json; print(json.load(open("docs/tests.json"))["budget_seconds"])') ||
    {
      report "docs/tests.json is missing or unreadable"
      return
    }
  echo "check.sh: the tests took $seconds s of a budget of $budget s"
  if [ "$seconds" -gt "$budget" ]; then
    report "the test run took $seconds s, over the budget of $budget s in docs/tests.json"
  fi
}

cheap=(spdx typos links secrets machete actions adr changelog badges sbom architecture tests)
gates=()
spdx_fix=0

for argument in "$@"; do
  case "$argument" in
  --fix) spdx_fix=1 ;;
  *) gates+=("$argument") ;;
  esac
done

# No gate: it checks nothing, and its output is for a program.
if [ "${gates[*]:-}" = mutants-plan ]; then
  mutants_plan
  exit
fi

if [ ${#gates[@]} -eq 0 ]; then
  gates=("${cheap[@]}")
fi

for gate in "${gates[@]}"; do
  case "$gate" in
  spdx) gate_spdx "$spdx_fix" ;;
  tests) gate_tests "$spdx_fix" ;;
  sbom) gate_sbom "$spdx_fix" ;;
  typos | links | secrets | machete | actions | adr | changelog | badges | budget | architecture | doc | coverage | msrv | complexity | hack | mutants)
    "gate_$gate"
    ;;
  *)
    echo "check.sh: unknown gate '$gate'" >&2
    exit 2
    ;;
  esac
done

if [ "$failed" -ne 0 ]; then
  echo "check.sh: failed" >&2
  exit 1
fi

echo "check.sh: ok"
