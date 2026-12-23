# Tab opens a menu with commands from the history followed by the completions.
_asteriden_setup_completion() {
  emulate -L zsh
  unfunction _asteriden_setup_completion
  [[ $TERM == dumb ]] && return
  # Any other binding means that the user, or a plugin such as fzf-tab, has
  # already chosen what Tab does.
  [[ ${$(bindkey '^I')[2]} == (expand-or-complete|complete-word) ]] || return
  zstyle -t ':completion:asteriden-tab:::default' menu no false off 0 && return

  zmodload zsh/complist zsh/parameter 2>/dev/null || return
  if (( ! $+functions[_main_complete] )); then
    autoload -Uz compinit
    compinit -i -d "$_asteriden_dir/zcompdump-$ZSH_VERSION"
  fi

  local style
  zstyle -s ':completion:asteriden-tab::::descriptions' format style ||
    zstyle ':completion:asteriden-tab:*:descriptions' format '%F{8}%d%f'
  zstyle -s ':completion:asteriden-tab::::' group-name style ||
    zstyle ':completion:asteriden-tab:*' group-name ''

  zle -C _asteriden-menu menu-select _asteriden_complete
  zle -N _asteriden-tab _asteriden_tab
  bindkey '^I' _asteriden-tab
  # accept-line inside the menu only accepts the choice, it does not run it.
  [[ ${$(bindkey -M menuselect '^I')[2]} == (complete-word|undefined-key) ]] &&
    bindkey -M menuselect '^I' accept-line
  [[ ${$(bindkey -M menuselect '^[')[2]} == undefined-key ]] &&
    bindkey -M menuselect '^[' send-break
  # Esc is also the first byte of the arrow keys, and zsh waits this long to tell
  # them apart. Vi users may rely on the default for mappings such as "jk".
  if [[ $KEYTIMEOUT == 40 && $(bindkey -lL main) == *emacs* ]]; then
    KEYTIMEOUT=10
  fi
}

_asteriden_tab() {
  local -i _asteriden_found=0 cursor=$CURSOR
  local _asteriden_typed=$BUFFER
  zle _asteriden-menu

  if (( _asteriden_found )); then
    # KEYS holds the last key read, which here is the one that closed the menu.
    # zsh would leave the choice in the line and the list on the screen.
    if [[ $KEYS == $'\e' ]]; then
      BUFFER=$_asteriden_typed CURSOR=$cursor
      zle -Rc
    fi
  elif [[ -n ${BUFFER//[[:space:]]/} ]]; then
    zle expand-or-complete
  fi
}

_asteriden_complete() {
  local curcontext="asteriden-tab:::"
  # On an empty line zsh proposes to insert a tab instead of completing.
  compstate[insert]=${compstate[insert]//tab /}
  _asteriden_complete_history && _asteriden_found=1
  if [[ -n ${BUFFER//[[:space:]]/} ]]; then
    _main_complete && _asteriden_found=1
  fi
  (( _asteriden_found ))
}

_asteriden_complete_history() {
  emulate -L zsh
  setopt extended_glob
  [[ -z $RBUFFER ]] || return 1
  # LBUFFER leaves out an open quote while completing, the saved line does not.
  local typed=${_asteriden_typed##[[:space:]]#}
  local word=$IPREFIX$PREFIX
  [[ $typed == *$word ]] || return 1
  local -i kept=$(( $#typed - $#word ))

  # The history parameter is ordered from the most recent command.
  local -aU commands
  commands=(${history[(R)${(b)typed}?*]})
  commands=(${${commands:#*[[:cntrl:]]*}[1,8]})
  (( $#commands )) || return 1

  local command
  local -a insertions
  for command in $commands; do
    insertions+=("${command[kept+1,-1]}")
  done
  IPREFIX= PREFIX=$word
  compadd -Q -U -l -S '' -V asteriden-history -X '%F{8}history%f' \
    -d commands -a insertions
}
