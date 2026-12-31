#!/bin/sh
if [ "${1:-}" = "declaration" ]; then
  cat <<'EOF'
{"contract":1,"letter":"s","version":"0.1.0","kinds":[{"kind":"story.arc","brief":{"type":"object"},"styles":[],"presets":{},"determinism":"recorded","needs":[],"marks":[{"id":"beat","kind":"place"}],"rough":true}],"checks":[]}
EOF
  exit 0
fi
echo '{"type":"about:blank","title":"unavailable","status":503,"detail":"stand-in story.arc"}' >&2
exit 1
