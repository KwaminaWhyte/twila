#!/bin/sh
# The agent eval suite: see evals/README.md. Options: scripts/eval.sh --help
exec python3 "$(dirname "$0")/eval.py" "$@"
