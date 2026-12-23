# Loaded by zsh as $ZDOTDIR/.zshenv. ZDOTDIR is given back to the user before
# anything else, so that zsh reads the remaining startup files, and picks the
# history file, exactly as it does in any other terminal.
'builtin' 'typeset' -g _asteriden_dir="$ZDOTDIR"
if [[ -n "${ASTERIDEN_USER_ZDOTDIR+set}" ]]; then
  'builtin' 'export' ZDOTDIR="$ASTERIDEN_USER_ZDOTDIR"
  'builtin' 'unset' ASTERIDEN_USER_ZDOTDIR
else
  'builtin' 'unset' ZDOTDIR
fi

# Our functions are parsed before the user's files so that no alias of theirs
# can end up inside them.
if [[ -o interactive && -t 1 ]]; then
  'builtin' 'source' "$_asteriden_dir/startup.zsh"
  'builtin' 'source' "$_asteriden_dir/completion.zsh"
  _asteriden_show_startup_prompt
fi

if [[ -r "${ZDOTDIR-$HOME}/.zshenv" ]]; then
  'builtin' 'source' "${ZDOTDIR-$HOME}/.zshenv"
fi
