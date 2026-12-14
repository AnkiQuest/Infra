# Provider-free tests of the import check and of tofu-apply. They run in
# `nix flake check`, with no credentials and no network.
{
  pkgs,
  config,
  lockFile,
  importCheck,
}: let
  lib = pkgs.lib;
  check = lib.getExe importCheck;

  # A tofu that only records its arguments in $TOFU_LOG. `plan` reports
  # changes (exit 2) and writes the -out file; `apply` writes nothing
  # else. It fails if extra arguments from the environment reach it.
  stubTofu = pkgs.writeShellScriptBin "tofu" ''
    if [ -n "''${TF_CLI_ARGS:-}''${TF_CLI_ARGS_apply:-}''${TF_CLI_ARGS_plan:-}" ]; then
      echo "stub tofu: TF_CLI_ARGS reached tofu" >&2
      exit 99
    fi
    echo "$*" >>"$TOFU_LOG"
    if [ "$1" = plan ]; then
      for arg in "$@"; do
        case "$arg" in
          -out=*) echo stub-plan >"''${arg#-out=}" ;;
        esac
      done
      echo "stub plan: 1 to change"
      exit 2
    fi
  '';

  # Private values with a made-up ID for every managed resource.
  private = pkgs.runCommand "private.tfvars.json" {nativeBuildInputs = [pkgs.jq];} ''
    jq '{import_ids: ([(.resource | to_entries[] | .key as $type | .value | keys[] | "\($type).\(.)")] | map({(.): "test-id"}) | add)}' ${config} >$out
  '';

  stubApps = import ./apps.nix {
    inherit pkgs config lockFile importCheck;
    tofu = stubTofu;
  };
  apply = lib.getExe stubApps.tofu-apply;
  passthrough = lib.getExe stubApps.tofu;
in {
  # Every managed resource has an import block; an ID for each passes the
  # check, and dropping one, emptying one or adding one for an unmanaged
  # resource fails.
  tofu-imports = pkgs.runCommand "tofu-imports" {nativeBuildInputs = [pkgs.jq];} ''
    managed=$(jq '[.resource | to_entries[] | .value | keys[]] | length' ${config})
    imports=$(jq '.import | length' ${config})
    if [ "$managed" -ne "$imports" ]; then
      echo "FAIL: $managed managed resources but $imports import blocks" >&2
      exit 1
    fi

    ${check} ${config} ${private}

    jq '.import_ids |= del(.[keys[0]])' ${private} >dropped.json
    if ${check} ${config} dropped.json; then
      echo "FAIL: private values missing one ID passed the check" >&2
      exit 1
    fi

    jq '.import_ids |= (.[keys[0]] = "")' ${private} >empty.json
    if ${check} ${config} empty.json; then
      echo "FAIL: private values with an empty ID passed the check" >&2
      exit 1
    fi

    jq '.import_ids["aws_instance.unmanaged"] = "test-id"' ${private} >unknown.json
    if ${check} ${config} unknown.json; then
      echo "FAIL: an ID for an unmanaged resource passed the check" >&2
      exit 1
    fi

    touch $out
  '';

  # tofu-apply from a terminal (script gives it one): only "yes" reaches
  # `tofu apply`, and a saved plan or -auto-approve is refused before
  # tofu runs at all.
  tofu-apply-confirm = pkgs.runCommand "tofu-apply-confirm" {nativeBuildInputs = [pkgs.util-linux pkgs.gnugrep];} ''
    export HOME=$TMPDIR ANKIQUEST_TOFU_DIR=$TMPDIR/work ANKIQUEST_TOFU_STATE=$TMPDIR/state/terraform.tfstate
    export TF_VAR_state_passphrase=test-passphrase-0123 CLOUDFLARE_API_TOKEN=test
    export CLOUDFLARE_ACCOUNT_ID=test ANKIQUEST_TOFU_PRIVATE=${private}
    export TF_CLI_ARGS_apply=-auto-approve

    # Runs tofu-apply on a terminal, typing $1; the rest are its arguments.
    run() {
      local answer=$1
      shift
      export TOFU_LOG=$TMPDIR/log
      : >"$TOFU_LOG"
      printf '%s\n' "$answer" | script -qec "${apply} $*" /dev/null >output 2>&1 || true
      cat output
    }

    run no
    if grep -q '^apply' "$TOFU_LOG"; then
      echo "FAIL: tofu apply ran after the answer no" >&2
      exit 1
    fi
    grep -q '^plan ' "$TOFU_LOG" || { echo "FAIL: no plan before the question" >&2; exit 1; }
    grep -qF "init -input=false -reconfigure -lockfile=readonly -backend-config=path=$TMPDIR/state/terraform.tfstate" "$TOFU_LOG" || { echo "FAIL: init didn't get the state's path" >&2; exit 1; }
    [ -d "$TMPDIR/state" ] || { echo "FAIL: the state's directory wasn't created" >&2; exit 1; }
    grep -q 'Cancelled' output || { echo "FAIL: no cancellation message" >&2; exit 1; }

    run yes
    grep -q '^apply -input=false .*/plan\.' "$TOFU_LOG" || { echo "FAIL: yes didn't apply the saved plan" >&2; exit 1; }

    run yes saved.tfplan
    if [ -s "$TOFU_LOG" ]; then
      echo "FAIL: tofu ran for a saved plan argument" >&2
      exit 1
    fi

    run yes -auto-approve
    if [ -s "$TOFU_LOG" ]; then
      echo "FAIL: tofu ran with -auto-approve" >&2
      exit 1
    fi

    touch $out
  '';

  # The generic tofu launcher passes ordinary subcommands through, and
  # refuses a global option ahead of the subcommand before tofu runs, so
  # `-chdir=x apply` can't get past the subcommand check.
  tofu-passthrough = pkgs.runCommand "tofu-passthrough" {nativeBuildInputs = [pkgs.gnugrep];} ''
    export HOME=$TMPDIR ANKIQUEST_TOFU_DIR=$TMPDIR/work ANKIQUEST_TOFU_STATE=$TMPDIR/state/terraform.tfstate
    export TF_VAR_state_passphrase=test-passphrase-0123 CLOUDFLARE_API_TOKEN=test
    export CLOUDFLARE_ACCOUNT_ID=test ANKIQUEST_TOFU_PRIVATE=${private}
    export TOFU_LOG=$TMPDIR/log

    # Runs the launcher with the given arguments and records whether it
    # succeeded; the log shows what reached tofu.
    run() {
      : >"$TOFU_LOG"
      status=0
      ${passthrough} "$@" >output 2>&1 || status=$?
    }

    run version
    [ "$status" = 0 ] || { cat output; echo "FAIL: tofu version was refused" >&2; exit 1; }
    grep -qx version "$TOFU_LOG" || { echo "FAIL: tofu version didn't reach tofu" >&2; exit 1; }

    run -version
    [ "$status" = 0 ] || { cat output; echo "FAIL: a lone -version was refused" >&2; exit 1; }
    grep -qx -- -version "$TOFU_LOG" || { echo "FAIL: -version didn't reach tofu" >&2; exit 1; }

    for args in "-chdir=$TMPDIR version" "-chdir=$TMPDIR apply" "-version apply" "-help destroy"; do
      # shellcheck disable=SC2086
      run $args
      if [ "$status" = 0 ] || [ -s "$TOFU_LOG" ]; then
        echo "FAIL: tofu ran for a leading global option: $args" >&2
        exit 1
      fi
    done

    run apply
    if [ "$status" = 0 ] || [ -s "$TOFU_LOG" ]; then
      echo "FAIL: tofu apply got through the launcher" >&2
      exit 1
    fi

    touch $out
  '';
}
