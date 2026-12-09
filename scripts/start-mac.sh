#!/bin/sh
# Downloaded with a browser, the package carries macOS's quarantine flag, and Gatekeeper refuses to run the unsigned
# launcher. Clear it, then start. Node.js is downloaded by the launcher itself, which leaves no such flag.
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)" || exit 1
mkdir -p "$SCRIPT_DIR/bin/llbot" 2>/dev/null || true

CLI_BIN=""
for candidate in "$SCRIPT_DIR/bin/"*; do
    [ -f "$candidate" ] || continue
    case "$(basename "$candidate")" in
        *.bak) continue ;;
    esac
    CLI_BIN="$candidate"
    break
done

if [ -z "$CLI_BIN" ] && [ -f "$SCRIPT_DIR/LuckyLillia" ]; then
    CLI_BIN="$SCRIPT_DIR/LuckyLillia"
fi

if [ -z "$CLI_BIN" ]; then
    echo "错误: 未在 $SCRIPT_DIR/bin/ 下找到 CLI 可执行文件" >&2
    exit 1
fi

chmod u+x "$CLI_BIN" 2>/dev/null || true
xattr -cr "$CLI_BIN" 2>/dev/null || true
exec "$CLI_BIN" "$@"
