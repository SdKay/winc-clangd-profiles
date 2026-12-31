for file; do
    case $file in "~/"*) file=$HOME/${file#??} ;; esac
    if [ -f "$file" ]; then echo 1; else echo 0; fi
done
