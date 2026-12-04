#!/usr/bin/env bash
# Test helper (tests/e2e/test_autostart_mac.py). Builds "Wi-Live Test.app" (bundle id live.wilive.apptest) from target/release/wilive and
# signs it with Wi-Live's release certificate exactly as tools/sign_mac_release.sh does.
set -euo pipefail
dest="${1:?dest dir}"; root="$(cd "$(dirname "$0")/../.." && pwd)"
app="$dest/Wi-Live Test.app"; rm -rf "$app"; mkdir -p "$app/Contents/MacOS"
cp "$root/target/release/wilive" "$app/Contents/MacOS/wilive"
cat > "$app/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Wi-Live Test</string>
<key>CFBundleIdentifier</key><string>live.wilive.apptest</string>
<key>CFBundleExecutable</key><string>wilive</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.0.1</string>
<key>CFBundleVersion</key><string>0.0.1</string>
<key>LSMinimumSystemVersion</key><string>12.3</string>
<key>LSUIElement</key><true/>
</dict></plist>
P
dir=~/.wilive-release; kc="$dir/wilive-macos-signing.keychain-db"
want="$(python3 -c "import json;print(json.load(open('$root/tools/release_keys.json'))['macos_signing']['sha1'].upper())")"
security unlock-keychain -p "$(cat "$dir/wilive-macos-signing.pw")" "$kc"
before=(); while IFS= read -r k; do before+=("$(echo "$k" | tr -d '" ')"); done < <(security list-keychains -d user)
trap 'security list-keychains -d user -s "${before[@]}"' EXIT
security list-keychains -d user -s "${before[@]}" "$kc"
codesign --force --keychain "$kc" --sign "$want" --timestamp=none "$app"
codesign -d -r- "$app" 2>&1 | grep designated
