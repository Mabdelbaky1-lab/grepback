# Read by build.sh and the checks: where things are. Nothing outside of this folder is written, also no list of words.
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"; cd "$root"; lab="$root/lab"; mkdir -p "$lab"
export PATH="$PATH:$HOME/.cargo/bin" XDG_CACHE_HOME="$lab/cache"
gb="$root/target/release/grepback"
# The project of the examples, with its whole history. A copy of your own, because the answers are compared with one state of it.
stdnum="$lab/python-stdnum.git"
# That state. The project itself goes on, so a page that a check knows the numbers of is always made from here.
known=eca9f52222a97270f7774092e6a7765f6e92eaf1
need_stdnum() {
  [ -d "$stdnum" ] && return
  echo "This check needs python-stdnum. Fetch it once: git clone --mirror https://github.com/arthurdejong/python-stdnum lab/python-stdnum.git" >&2; exit 2
}
# Runs one check, says its name and how long it took. The first one that fails ends everything.
step() {
  local name="$1" start=$SECONDS; shift
  if "$@" > "$lab/step.$$.log" 2>&1; then echo "ok     $name ($((SECONDS - start)) s) $(tail -1 "$lab/step.$$.log" | cut -c1-200)"; rm -f "$lab/step.$$.log"
  else local code=$?; cat "$lab/step.$$.log"; rm -f "$lab/step.$$.log"; echo "WRONG  $name (it ended with $code)"; exit 1; fi
}
