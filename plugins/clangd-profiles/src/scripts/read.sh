[ ! -f "$1" ] || cat "$1"
printf '\036'
file=$2
case $file in "~/"*) file=$HOME/${file#??} ;; esac
[ ! -f "$file" ] || cat "$file"
