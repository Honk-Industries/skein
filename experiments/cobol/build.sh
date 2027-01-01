#!/bin/sh
# Reproducible build for the COBOL experiment (macOS Apple silicon).
set -eu
cd "$(dirname "$0")"
mkdir -p build

cobc -x -fixed -Wcolumn-overflow -o build/json_probe \
  tests/json_probe.cob src/json.cob src/osshim.c
cobc -x -fixed -Wcolumn-overflow -o build/sha_probe \
  tests/sha_probe.cob src/sha256.cob src/osshim.c
cobc -x -fixed -Wcolumn-overflow -o build/journal_probe \
  tests/journal_probe.cob src/journal.cob src/json.cob src/osshim.c
cobc -x -fixed -Wcolumn-overflow -o build/result_probe \
  tests/result_probe.cob src/result.cob src/journal.cob src/json.cob src/osshim.c
cobc -x -fixed -Wcolumn-overflow -o build/history_probe \
  tests/history_probe.cob src/history.cob src/context_usage.cob \
  src/journal.cob src/json.cob src/osshim.c
cobc -x -fixed -Wcolumn-overflow -o build/context_usage_probe \
  tests/context_usage_probe.cob src/context_usage.cob src/journal.cob \
  src/json.cob src/osshim.c
cobc -x -fixed -Wcolumn-overflow -o build/journal_write_probe \
  tests/journal_write_probe.cob src/journal_write.cob src/journal.cob \
  src/json.cob src/osshim.c
cobc -x -fixed -Wcolumn-overflow -o build/recover_probe \
  tests/recover_probe.cob src/recover.cob src/journal.cob \
  src/json.cob src/osshim.c
cobc -x -fixed -Wcolumn-overflow -o build/orchestrator \
  src/orchestrator.cob src/result.cob src/journal.cob src/json.cob \
  src/osshim.c
cobc -x -fixed -Wcolumn-overflow -A "-Wno-deprecated-declarations" \
  -Q "-framework Security -framework CoreFoundation" \
  -o build/provider src/provider.cob src/json.cob src/netshim.c src/osshim.c
cobc -x -fixed -Wcolumn-overflow -A "-Wno-deprecated-declarations" \
  -Q "-framework Security -framework CoreFoundation" \
  -o build/worker src/worker.cob src/provider.cob src/history.cob \
  src/context_usage.cob src/tool.cob src/sandbox.cob \
  src/role_policy.cob src/role.cob src/role_settings.cob \
  src/changes.cob \
  src/lead_policy.cob src/delegate_prepare.cob \
  src/delegate_prompts.c src/result.cob \
  src/config.cob src/role_prompts.c src/journal_write.cob \
  src/journal.cob src/json.cob src/netshim.c src/osshim.c
cobc -x -fixed -Wcolumn-overflow -o build/terminal \
  src/terminal.cob src/termshim.c
cobc -x -fixed -Wcolumn-overflow -o build/sandbox_probe \
  tests/sandbox_probe.cob src/sandbox.cob src/json.cob src/osshim.c
cobc -x -fixed -Wcolumn-overflow -o build/tool_probe \
  tests/tool_probe.cob src/tool.cob src/sandbox.cob src/json.cob \
  src/osshim.c
cobc -x -fixed -Wcolumn-overflow -o build/config_probe \
  tests/config_probe.cob src/config.cob src/json.cob src/osshim.c
cobc -x -fixed -Wcolumn-overflow -o build/role_probe \
  tests/role_probe.cob src/role.cob src/config.cob src/json.cob \
  src/osshim.c src/role_prompts.c
cobc -x -fixed -Wcolumn-overflow -o build/role_policy_probe \
  tests/role_policy_probe.cob src/role_policy.cob src/role.cob \
  src/config.cob src/json.cob src/osshim.c src/role_prompts.c
cobc -x -fixed -Wcolumn-overflow -o build/role_settings_probe \
  tests/role_settings_probe.cob src/role_settings.cob src/role.cob \
  src/config.cob src/json.cob src/osshim.c src/role_prompts.c
cobc -x -fixed -Wcolumn-overflow -o build/delegate_probe \
  tests/delegate_probe.cob src/lead_policy.cob src/role_settings.cob \
  src/role.cob src/config.cob src/json.cob src/osshim.c \
  src/role_prompts.c src/delegate_prompts.c
cobc -x -fixed -Wcolumn-overflow -o build/delegate_prepare_probe \
  tests/delegate_prepare_probe.cob src/delegate_prepare.cob \
  src/role_settings.cob src/result.cob src/journal.cob \
  src/role.cob src/config.cob src/json.cob src/osshim.c \
  src/role_prompts.c

cargo build --offline --manifest-path diff/Cargo.toml
cargo build --offline --release --manifest-path diff/Cargo.toml
