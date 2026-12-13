# Claude Code with all permission checks bypassed.
alias cl='claude --dangerously-skip-permissions'

# GLM for omp: ZAI_API_KEY from ginger-dev's zai credential bundle (dev creds: zai).
[ -r ~/.config/ginger/creds/zai.env ] && { set -a; . ~/.config/ginger/creds/zai.env; set +a; }
