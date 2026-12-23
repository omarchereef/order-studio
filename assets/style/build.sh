#!/bin/sh
# Rebuild app.css after using a new class in src/ui. The result is kept in the repository, so building the app does not need Node.
cd "$(dirname "$0")/../.." && npx --yes tailwindcss@3.4.17 -c assets/style/tailwind.config.js -i assets/style/index.css -o assets/style/app.css --minify
