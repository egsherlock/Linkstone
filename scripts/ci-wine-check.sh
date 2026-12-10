#!/usr/bin/env bash
# Live Wine checks for the Linux build (DECISIONS 2026-12-10 night, items 6 and 8).
# CI only: it refuses to run outside GitHub Actions. Everything Wine makes lives in a fresh
# folder under the runner's temp folder; nothing in the repo is touched except Cargo's
# target folder. Nothing is deleted.
#
#   bash scripts/ci-wine-check.sh process   a Windows program named Wow.exe runs under Wine;
#                                           Linkstone's own test must see it, then not see it
#   bash scripts/ci-wine-check.sh link      a Windows program writes and replaces files through
#                                           a relative symbolic link; checked from Linux
#
# Needs wine (64-bit), xvfb-run and cargo on PATH. Run "process" first: it makes the prefix.
set -euo pipefail

if [ "${GITHUB_ACTIONS:-}" != "true" ] || [ -z "${RUNNER_TEMP:-}" ]; then
  echo "This script runs only on a GitHub Actions runner." >&2
  exit 2
fi

base="${RUNNER_TEMP}/linkstone-wine"
export WINEPREFIX="${base}/prefix"
export WINEARCH=win64
export WINEDEBUG=-all
# No Mono or Gecko install prompts (nothing is downloaded).
export WINEDLLOVERRIDES="mscoree,mshtml="
program="Wow.exe"
test_file="crates/linkstone-scan/tests/wine_live.rs"

# Ubuntu's wine package does not always put wineserver on PATH: find it once. Without it,
# "wait" and "kill" fall back to watching and ending the wineserver process by name.
WINESERVER_BIN="$(command -v wineserver 2>/dev/null || true)"
if [ -z "${WINESERVER_BIN}" ]; then
  WINESERVER_BIN="$(find /usr/lib /usr/bin /opt -type f \( -name 'wineserver' -o -name 'wineserver64' \) 2>/dev/null | head -n 1 || true)"
fi
wineserver() {
  if [ -n "${WINESERVER_BIN}" ]; then
    "${WINESERVER_BIN}" "$@"
    return $?
  fi
  case "${1:-}" in
    -w) local i=0; while pgrep -f 'wineserver' >/dev/null 2>&1 && [ "${i}" -lt 120 ]; do sleep 1; i=$((i + 1)); done ;;
    -k) pkill -f 'wineserver' 2>/dev/null || true ;;
    *) echo "wineserver not found for: $*" >&2; return 127 ;;
  esac
}

fail() { echo "::error::$*"; exit 1; }

# Prints "pid" for every process whose short name, or the last part (after / or \) of
# the first word of its command line, is Wow.exe without regard to case.
find_program_pids() {
  local d pid comm first last
  for d in /proc/[0-9]*; do
    pid="${d#/proc/}"
    comm="$(cat "${d}/comm" 2>/dev/null || true)"
    first="$(tr '\0' '\n' < "${d}/cmdline" 2>/dev/null | head -n 1 || true)"
    last="${first##*/}"
    last="${last##*\\}"
    if [ "${comm,,}" = "${program,,}" ] || [ "${last,,}" = "${program,,}" ]; then
      echo "${pid}"
    fi
  done
}

show_process() {
  local pid="$1"
  echo "  pid ${pid}"
  echo "  /proc/${pid}/comm:                 '$(cat "/proc/${pid}/comm" 2>/dev/null || echo '?')'"
  echo "  first word of /proc/${pid}/cmdline: '$(tr '\0' '\n' < "/proc/${pid}/cmdline" 2>/dev/null | head -n 1 || echo '?')'"
  echo "  /proc/${pid}/exe:                  '$(readlink "/proc/${pid}/exe" 2>/dev/null || echo '?')'"
}

run_live_test() {
  # $1: the variable to set (LINKSTONE_LIVE_WINE_PROGRAM or LINKSTONE_LIVE_WINE_ABSENT)
  if [ ! -f "${test_file}" ]; then
    echo "::warning::${test_file} does not exist yet: Linkstone's own Wine test was NOT run (${1})."
    echo "################################################################################"
    echo "#  NOT RUN: ${test_file} is missing. Only the process evidence above was taken. #"
    echo "################################################################################"
    return 0
  fi
  echo "--- cargo test -p linkstone-scan --test wine_live -- --ignored, with ${1}=${program}"
  env "${1}=${program}" cargo test -p linkstone-scan --test wine_live -- --ignored
}

wait_until_gone() {
  local i
  for i in $(seq 1 30); do
    if [ -z "$(find_program_pids)" ]; then return 0; fi
    sleep 1
  done
  return 1
}

process_check() {
  mkdir "${base}" # fails if it exists: always a fresh folder
  mkdir "${base}/game"
  echo "--- Wine: $(wine --version)"

  echo "--- Making a fresh 64-bit prefix at ${WINEPREFIX}"
  xvfb-run -a wineboot -i
  wineserver -w

  # A harmless Windows program from Wine itself that stays open until closed.
  local src=""
  for c in "${WINEPREFIX}/drive_c/windows/system32/notepad.exe" \
           $(find /usr/lib -path '*x86_64-windows/notepad.exe' 2>/dev/null || true)            $(find /usr/lib /opt -name 'notepad.exe' -path '*wine*' 2>/dev/null || true); do
    if [ -f "${c}" ]; then src="${c}"; break; fi
  done
  [ -n "${src}" ] || fail "No notepad.exe found in the Wine install"
  echo "--- Copying ${src} to ${base}/game/${program}"
  cp "${src}" "${base}/game/${program}"

  if [ -f "${test_file}" ]; then
    echo "--- Building the test before Wine starts"
    cargo test -p linkstone-scan --test wine_live --no-run
  fi

  echo "--- Starting ${program} under Wine (background)"
  WINEDEBUG="-all,err+module" xvfb-run -a wine "${base}/game/${program}" > "${base}/wine-program.log" 2>&1 &
  local launcher=$!

  local pids="" i
  for i in $(seq 1 90); do
    pids="$(find_program_pids)"
    if [ -n "${pids}" ]; then break; fi
    if ! kill -0 "${launcher}" 2>/dev/null; then break; fi
    sleep 1
  done
  if [ -z "${pids}" ]; then
    echo "--- Wine's output:"; cat "${base}/wine-program.log" || true
    echo "--- Processes:"; ps -eo pid,comm,args | grep -iE 'wine|wow' | grep -v grep || true
    fail "${program} did not show up as a process within 90 seconds"
  fi
  sleep 3 # let it settle into its window
  echo "--- Evidence: what Linux says about the process Wine runs"
  for p in ${pids}; do show_process "${p}"; done
  ps -o pid,comm,args -p "$(echo ${pids} | tr ' ' ',')" || true

  run_live_test LINKSTONE_LIVE_WINE_PROGRAM

  echo "--- Stopping Wine"
  wineserver -k || true
  wait "${launcher}" 2>/dev/null || true
  wait_until_gone || fail "${program} was still running 30 seconds after wineserver -k"
  echo "  no process named ${program} is left"

  run_live_test LINKSTONE_LIVE_WINE_ABSENT
}

link_check() {
  [ -d "${WINEPREFIX}/drive_c" ] || fail "No prefix at ${WINEPREFIX}: run the process check first"
  local t="${WINEPREFIX}/drive_c/t"
  mkdir "${t}"
  mkdir -p "${t}/main/SavedVariables" "${t}/alt"
  ln -s "../main/SavedVariables" "${t}/alt/SavedVariables"
  local main_sv="${t}/main/SavedVariables" alt_sv="${t}/alt/SavedVariables"
  local bad=0
  check() { # $1 description, rest: a test command
    local what="$1"; shift
    if "$@"; then echo "  ok    ${what}"; else echo "  WRONG ${what}"; bad=1; fi
  }

  echo "--- What Wine sees at C:\\t\\alt"
  wine cmd /c 'dir C:\t\alt' || true

  echo "--- A Windows program writes a file through the link"
  wine cmd /c 'echo x> C:\t\alt\SavedVariables\a.lua'
  echo "--- It replaces that file the way a save does: write a .tmp, then move /y over it"
  wine cmd /c 'echo y> C:\t\alt\SavedVariables\a.lua.tmp'
  wine cmd /c 'move /y C:\t\alt\SavedVariables\a.lua.tmp C:\t\alt\SavedVariables\a.lua'
  echo "--- And a second file written as .tmp and moved into a new name"
  wine cmd /c 'echo z> C:\t\alt\SavedVariables\b.lua.tmp'
  wine cmd /c 'move /y C:\t\alt\SavedVariables\b.lua.tmp C:\t\alt\SavedVariables\b.lua'
  wineserver -w || true

  echo "--- From Linux:"
  ls -la "${t}/main" "${t}/alt" "${main_sv}"
  check "the link is still a symbolic link" test -L "${alt_sv}"
  check "it still points at ../main/SavedVariables" test "$(readlink "${alt_sv}")" = "../main/SavedVariables"
  check "main/SavedVariables is a real folder" eval '[ -d "${main_sv}" ] && [ ! -L "${main_sv}" ]'
  check "a.lua landed in main as a plain file" eval '[ -f "${main_sv}/a.lua" ] && [ ! -L "${main_sv}/a.lua" ]'
  check "a.lua holds the replaced text (y)" eval '[ "$(head -c 1 "${main_sv}/a.lua")" = "y" ]'
  check "b.lua landed in main and holds z" eval '[ "$(head -c 1 "${main_sv}/b.lua" 2>/dev/null)" = "z" ]'
  check "no .tmp file is left" eval '[ -z "$(find "${t}" -name "*.tmp")" ]'
  check "nothing else appeared in alt" eval '[ "$(ls -A "${t}/alt")" = "SavedVariables" ]'
  wineserver -k || true
  [ "${bad}" -eq 0 ] || fail "Writing through a symbolic link under Wine did not behave as expected"
}

case "${1:-}" in
  process) process_check ;;
  link) link_check ;;
  *) echo "usage: $0 process|link" >&2; exit 2 ;;
esac
