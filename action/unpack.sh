# unpack FILE FOLDER : opens a .tar.gz or a .zip; FILE with its whole path. Read by action/run.sh and tools/pack.sh.
# Git for Windows brings no unzip any more. 7z lies on the computers of GitHub, and the tar of Windows itself opens a .zip, too;
# the tar of Git, which comes first in the PATH, does not.
unpack() {
  mkdir -p "$2" || return 1
  case "$1" in
    *.zip)
      if command -v unzip > /dev/null; then unzip -q "$1" -d "$2"
      elif command -v 7z > /dev/null; then (cd "$2" && 7z x -bso0 "$1")
      else "$(cygpath -u "${SYSTEMROOT:-C:/Windows}")/System32/tar.exe" -xf "$(cygpath -w "$1")" -C "$(cygpath -w "$2")"; fi ;;
    *) tar -xzf "$1" -C "$2" ;;
  esac
}
