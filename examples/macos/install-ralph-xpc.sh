#!/usr/bin/env bash
# Build the ralph XPC service + client in Xcode, install the Mach launchd job,
# and copy ralph-xpc-client to ~/bin.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
ADK_RALPH="$(cd "$SCRIPT_DIR/../.." && pwd)"
MAC_PROJECT="${ADK_RALPH}/../adk-ralph-macOS/ralph"
if [[ ! -d "$MAC_PROJECT" ]]; then
	echo "install-ralph-xpc.sh: expected Xcode project at $MAC_PROJECT" >&2
	exit 1
fi

# Default Rust binary path matches this adk-ralph checkout (see ADK_RALPH above).
RALPH_CLI="${RALPH_CLI:-$ADK_RALPH/target/debug/ralph}"
if [[ ! -x "$RALPH_CLI" ]]; then
	echo "install-ralph-xpc.sh: RALPH_CLI not executable: $RALPH_CLI (build adk-ralph or set RALPH_CLI)" >&2
	exit 1
fi

echo "Using RALPH_CLI=$RALPH_CLI"
cd "$MAC_PROJECT"
xcodebuild -project ralph.xcodeproj -alltargets -configuration "${CONFIGURATION:-Debug}" build

CFG="${CONFIGURATION:-Debug}"
XPC_SRC="$MAC_PROJECT/build/$CFG/ralph.xpc"
CLIENT_SRC="$MAC_PROJECT/build/$CFG/ralph-xpc-client"
if [[ ! -d "$XPC_SRC" ]]; then
	echo "install-ralph-xpc.sh: missing $XPC_SRC (build failed?)" >&2
	exit 1
fi

SUPPORT="$HOME/Library/Application Support/cloud.fronts.ralph"
mkdir -p "$SUPPORT" "$HOME/bin"
rm -rf "$SUPPORT/ralph.xpc"
cp -R "$XPC_SRC" "$SUPPORT/"
install -m 0755 "$CLIENT_SRC" "$HOME/bin/ralph-xpc-client"

EXEC_PATH="$SUPPORT/ralph.xpc/Contents/MacOS/ralph"
MACH_PLIST="$HOME/Library/LaunchAgents/com.cloud.fronts.ralph.mach.plist"
sed -e "s|REPLACE_WITH_RALPH_XPC_EXECUTABLE|$EXEC_PATH|g" \
	"$ADK_RALPH/examples/macos/launchd/com.cloud.fronts.ralph.mach.plist" >"$MACH_PLIST"

launchctl bootout "gui/$(id -u)/com.cloud.fronts.ralph.mach" 2>/dev/null || true
launchctl bootstrap "gui/$(id -u)" "$MACH_PLIST" 2>/dev/null || launchctl load "$MACH_PLIST"

echo "Installed:"
echo "  $SUPPORT/ralph.xpc"
echo "  $HOME/bin/ralph-xpc-client"
echo "  $MACH_PLIST (com.cloud.fronts.ralph.mach)"
echo "Test: $HOME/bin/ralph-xpc-client help"
