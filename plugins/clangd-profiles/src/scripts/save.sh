set -eu
file=$1
case $file in "~/"*) file=$HOME/${file#??} ;; esac
mkdir -p "$(dirname "$file")"
cat > "$file.tmp"
mv "$file.tmp" "$file"
