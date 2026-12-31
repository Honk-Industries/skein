# Completion for bash. As in _skein for zsh, everything is read from skein and its directories, so
# there is no list to maintain here. These calls send no model request.
_skein() {
  local word=${COMP_WORDS[COMP_CWORD]} cmd=${COMP_WORDS[1]} config=~/.config/skein all i n=0
  names() { local f; for f in "$config/$1"/*.json; do [[ -e $f ]] && f=${f##*/} && echo "${f%.json}"; done; }
  roles() { skein role 2>/dev/null | sed 's/ .*//'; }
  if ((COMP_CWORD == 1)); then
    all=$(skein -h 2>/dev/null | sed -n 's/^ *skein \([a-z][a-z-]*\).*/\1/p')
  elif [[ $word == -* ]]; then
    all=$(skein "$cmd" -h 2>/dev/null | grep -oE -- '-(-[a-z-]+|[a-zA-Z]+)' | sed 's/^-\([a-z][a-z]*\)$/\1/' | while read -r f; do
      [[ $f == -* ]] && echo "$f" || for ((i = 0; i < ${#f}; i++)); do echo "-${f:i:1}"; done
    done)
  else
    case ${COMP_WORDS[COMP_CWORD - 1]} in
      -m) all=$(names routes) ;;
      -w) all="$(names routes) $(roles | sed 's/^/@/')" ;;
      -r) all=$(roles) ;;
      -s) all="files= model= also_read= web= search= clarify= mcp= tools= tool_guidance= subagents= prompts= effort= delegation= requests= commands= seconds= command_seconds= output_bytes= subagent_requests= searches= concurrency= warn= stop= system_prompt= about=" ;;
      -e) [[ $cmd == role ]] && all=$(roles) || all="none minimal low medium high xhigh max" ;;
      -p) COMPREPLY=($(compgen -f -- "$word")); return ;;
      -C) COMPREPLY=($(compgen -d -- "$word")); return ;;
      -n) return ;;
      *)
        # The index of this operand, without options and their values.
        for ((i = 2; i < COMP_CWORD; i++)); do
          case ${COMP_WORDS[i]} in
            -[emnprwC]) ((i++)) ;;
            -*) ;;
            *) ((n++)) ;;
          esac
        done
        case $cmd:$n in
          add:0 | refresh:0 | model:1) all=$(names routes) ;;
          effort:1) all="none minimal low medium high xhigh max default" ;;
          login:0) all="claude chatgpt openrouter" ;;
          mcp:0) all="list show add discover approve revoke rm" ;;
          tools:0) all="list show add approve revoke rm" ;;
          role:0) all=$(roles) ;;
          answer:0 | diff:0 | effort:0 | fork:0 | list:0 | model:0 | name:0 | put-away:0 | reply:0 | retry:0 | rm:0 | shorten:0 | show:0 | stop:0 | undo:0 | unsend:0)
            all=$(skein list -a 2>/dev/null | sed 's/ .*//') ;;
          ask:* | reply:*) COMPREPLY=($(compgen -f -- "$word")); return ;;
        esac ;;
    esac
  fi
  # Add words one at a time because `compgen -W` would run a command substitution in a name.
  COMPREPLY=()
  while read -r all; do
    [[ $all =~ ^[A-Za-z0-9:/@=_-]+$ && $all == "$word"* ]] && COMPREPLY+=("$all")
  done <<<"$(tr -s '[:space:]' '\n' <<<"$all")"
}
complete -o filenames -F _skein skein
