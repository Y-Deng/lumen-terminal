# Restore the user's startup directory before zsh reads /etc/zshrc and .zshrc.
if (( ${+LUMEN_USER_ZDOTDIR} )); then
  export ZDOTDIR="$LUMEN_USER_ZDOTDIR"
  unset LUMEN_USER_ZDOTDIR
else
  unset ZDOTDIR
fi
if [[ -r "${ZDOTDIR-$HOME}/.zshenv" && "${ZDOTDIR-$HOME}/.zshenv" != "${(%):-%x}" ]]; then
  builtin source "${ZDOTDIR-$HOME}/.zshenv"
fi

# Homebrew and shell frameworks often prepend to PATH in .zshrc. Apply the
# bundle priority once at the first prompt, after those files have finished.
_lumen_first_prompt() {
  emulate -L zsh
  path=("$LUMEN_HOME/bin" "${(@)path:#"$LUMEN_HOME/bin"}")
  precmd_functions=("${(@)precmd_functions:#_lumen_first_prompt}")
  unfunction _lumen_first_prompt
}
precmd_functions+=(_lumen_first_prompt)
