set -eu
begin='# >>> clangd-profiles >>>'
end='# <<< clangd-profiles <<<'
if [ -f .clangd ] && grep -qxF "$begin" .clangd && ! grep -qxF "$end" .clangd; then
    echo ".clangd 里缺少结束标记 $end，请先手动修复" >&2
    exit 1
fi
cache=${1-}
json=${2-}
remove=${3-}
if [ -n "$cache" ]; then
    case $cache in "~/"*) cache=$HOME/${cache#??} ;; esac
    case $json in "~/"*) json=$HOME/${json#??} ;; /*) ;; *) json=$PWD/$json ;; esac
    mkdir -p "$cache"
    link=$cache/compile_commands.json
    # A json that already lives in the cache directory needs no link, even before it is built.
    if ! { [ "${json##*/}" = compile_commands.json ] && [ "${json%/*}" -ef "$cache" ]; } && ! [ "$link" -ef "$json" ]; then
        if [ -e "$link" ] && ! [ -L "$link" ]; then
            echo "$link 是一个普通文件，不会覆盖它" >&2
            exit 1
        fi
        ln -sfn "$json" "$link"
    fi
fi
tmp=$(mktemp)
trap 'rm -f "$tmp"' EXIT
if [ -f .clangd ]; then
    awk -v b="$begin" -v e="$end" '$0==b{skip=1} !skip{print} $0==e{skip=0}' .clangd > "$tmp"
fi
if [ -n "$cache" ]; then
    quoted=$(printf '%s' "$cache" | sed "s/'/''/g")
    printf '%s\n' "$begin" '---' 'CompileFlags:' "  CompilationDatabase: '$quoted'" >> "$tmp"
    if [ -n "$remove" ]; then printf '  Remove: %s\n' "$remove" >> "$tmp"; fi
    printf '%s\n' "$end" >> "$tmp"
fi
if [ -f .clangd ] || [ -s "$tmp" ]; then
    cat "$tmp" > .clangd
fi
if [ -n "$cache" ] && ! [ -f "$json" ]; then
    echo missing
fi
