# Shows a prompt while the user's startup files run, then removes it.
typeset -ga precmd_functions

_asteriden_tty_mtime() {
  emulate -L zsh
  local -A tty_stat
  zmodload -F zsh/stat b:zstat 2>/dev/null &&
    zstat -H tty_stat -f 1 -F '%s.%N' +mtime 2>/dev/null
  typeset -g REPLY=$tty_stat[mtime]
}

_asteriden_show_startup_prompt() {
  emulate -L zsh
  local REPLY
  precmd_functions+=(_asteriden_startup_finished)
  # Powerlevel10k already draws its own instant prompt.
  [[ -r ${XDG_CACHE_HOME:-$HOME/.cache}/p10k-instant-prompt-${(%):-%n}.zsh ]] && return
  # Before the first precmd zsh pads the line because of this option, which would
  # look like output of the startup files. It comes back with the real prompt.
  unsetopt local_options prompt_sp
  typeset -g _asteriden_startup_prompt=${(%):-'%n@%m %1~ %# '}
  print -rn -- $'\e[H\e[J'$_asteriden_startup_prompt
  _asteriden_tty_mtime
  typeset -g _asteriden_startup_mtime=$REPLY
}

_asteriden_startup_finished() {
  emulate -L zsh
  local REPLY
  if (( $+_asteriden_startup_prompt )); then
    unsetopt local_options
    setopt prompt_sp
    _asteriden_tty_mtime
    if [[ -n $REPLY && $REPLY == $_asteriden_startup_mtime ]]; then
      # What was typed meanwhile was echoed by the tty, and the line editor is
      # about to show it again.
      print -n '\e[H\e[J'
    else
      # The startup files printed something: remove only our characters.
      print -n "\e7\e[H\e[${(m)#_asteriden_startup_prompt}P\e8\r"
    fi
  fi
  precmd_functions=(${precmd_functions:#_asteriden_startup_finished})
  _asteriden_setup_completion
  unset _asteriden_startup_prompt _asteriden_startup_mtime _asteriden_dir
  unfunction _asteriden_tty_mtime _asteriden_show_startup_prompt _asteriden_startup_finished
}
