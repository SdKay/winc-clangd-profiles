find . -maxdepth 5 -name compile_commands.json -type f ! -path '*/.cache/*' 2>/dev/null | sed 's|^\./||' | sort | head -n 30
