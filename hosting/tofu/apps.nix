# The commands that run OpenTofu on the generated configuration:
# tofu-plan, tofu-apply, tofu-providers-update and tofu (any other tofu
# command). tofu-plan, tofu-apply and tofu copy config.tf.json and the
# provider lock into a working directory outside the repository, write
# the state's path and the private values there and run `tofu init`
# first. Credentials and private values only ever come from the
# environment or files outside the repository; see the README.
{
  pkgs,
  config,
  lockFile,
  importCheck,
  # The tofu binary the apps run. The tests swap in a stub that records
  # its calls, so they need no providers and no network.
  tofu ? pkgs.opentofu,
}: let
  lib = pkgs.lib;

  # Every platform the checked-in lock has hashes for.
  lockPlatforms = ["linux_amd64" "linux_arm64" "darwin_arm64" "darwin_amd64" "windows_amd64"];

  # The setup every command but tofu-providers-update shares.
  prelude = ''
    need() {
      if [ -z "''${!1:-}" ]; then
        echo "$1 is not set; see the README's OpenTofu section." >&2
        exit 1
      fi
    }

    # Extra arguments from the environment would reach every tofu call,
    # an -auto-approve or a saved plan included.
    unset TF_CLI_ARGS "''${!TF_CLI_ARGS_@}"

    # The state passphrase: TF_VAR_state_passphrase, or the file it lives
    # in outside the repository.
    passphrase_file=''${ANKIQUEST_TOFU_PASSPHRASE_FILE:-''${XDG_CONFIG_HOME:-$HOME/.config}/ankiquest-hosting/state-passphrase}
    if [ -z "''${TF_VAR_state_passphrase:-}" ] && [ -r "$passphrase_file" ]; then
      TF_VAR_state_passphrase=$(<"$passphrase_file")
      export TF_VAR_state_passphrase
    fi

    need TF_VAR_state_passphrase
    need CLOUDFLARE_API_TOKEN
    need CLOUDFLARE_ACCOUNT_ID
    export TF_VAR_cloudflare_account_id=$CLOUDFLARE_ACCOUNT_ID

    # The private values (private.nix): a JSON file outside the
    # repository. Every managed resource needs its live ID there, or
    # apply could create a second copy of it.
    private=''${ANKIQUEST_TOFU_PRIVATE:-''${XDG_CONFIG_HOME:-$HOME/.config}/ankiquest-hosting/private.tfvars.json}
    if [ ! -r "$private" ]; then
      echo "No private values at $private; see the README's OpenTofu section." >&2
      exit 1
    fi
    private=$(realpath -- "$private")
    if ! ${lib.getExe importCheck} ${config} "$private"; then
      echo "Refusing to run: fix import_ids in $private first." >&2
      exit 1
    fi

    # The encrypted state: a file outside the repository and outside the
    # cache below, which may be cleared. Back it up with the passphrase.
    umask 077
    state=''${ANKIQUEST_TOFU_STATE:-''${XDG_STATE_HOME:-$HOME/.local/state}/ankiquest-hosting/terraform.tfstate}
    mkdir -p "$(dirname "$state")"

    # A private working directory for the configuration and providers.
    work=''${ANKIQUEST_TOFU_DIR:-''${XDG_CACHE_HOME:-$HOME/.cache}/ankiquest-hosting/tofu}
    mkdir -p "$work"
    cd "$work"
    install -m 600 ${config} config.tf.json
    install -m 600 ${lockFile} .terraform.lock.hcl
    install -m 600 "$private" private.auto.tfvars.json

    tofu init -input=false -reconfigure -lockfile=readonly -backend-config="path=$state" >&2
  '';

  # `checks` run before the shared setup, so a refused command needs no
  # credentials and touches nothing.
  mkApp = name: checks: body:
    pkgs.writeShellApplication {
      inherit name;
      runtimeInputs = [tofu pkgs.coreutils];
      text = checks + prelude + body;
    };

  # Apply stays manual: the wrapper asks for the confirmation itself, so
  # it needs a terminal and CI can't run it. It takes only options: a
  # saved plan would apply without OpenTofu's own question.
  applyChecks = ''
    if [ ! -t 0 ]; then
      echo "tofu-apply runs only from a terminal." >&2
      exit 1
    fi
    for arg in "$@"; do
      case "$arg" in
        -auto-approve | -auto-approve=* | --auto-approve | --auto-approve=*)
          echo "tofu-apply always asks; -auto-approve is refused." >&2
          exit 1
          ;;
        -*) ;;
        *)
          echo "tofu-apply takes only options, not a saved plan: $arg" >&2
          echo "Write options with a value as -name=value." >&2
          exit 1
          ;;
      esac
    done
  '';

  # tofu-apply plans into a file, shows that plan, asks, and applies
  # exactly that file. Nothing but a typed "yes" reaches the apply.
  applyBody = ''
    plan=$(mktemp -p "$work" plan.XXXXXX)
    trap 'rm -f "$plan"' EXIT

    status=0
    tofu plan -input=false -detailed-exitcode -out="$plan" "$@" || status=$?
    case "$status" in
      0)
        echo "No changes; nothing to apply." >&2
        exit 0
        ;;
      2) ;;
      *) exit "$status" ;;
    esac

    read -r -p "Apply exactly this plan? Only 'yes' applies: " answer
    if [ "$answer" != yes ]; then
      echo "Cancelled; nothing was applied." >&2
      exit 1
    fi

    tofu apply -input=false "$plan"
  '';

  # Everything but apply and destroy, which go through tofu-apply, and the
  # lock updates, which go through tofu-providers-update: here the lock is
  # a throwaway copy.
  # The subcommand comes first: OpenTofu takes global options (-chdir
  # and others) before it, and those would hide it from the check below.
  # A lone -version or -help needs no subcommand.
  passthroughChecks = ''
    case "''${1:-}" in
      -version | --version | -v | -help | --help | -h)
        if [ "$#" -ne 1 ]; then
          echo "Pass $1 alone, or put the subcommand first: tofu <subcommand> [options]." >&2
          exit 1
        fi
        ;;
      -*)
        echo "Put the subcommand first: tofu <subcommand> [options]. Global options are refused: $1" >&2
        exit 1
        ;;
      apply | destroy)
        echo "Use tofu-apply; tofu $1 is refused here." >&2
        exit 1
        ;;
      init)
        echo "Each command runs tofu init itself; to update providers use tofu-providers-update." >&2
        exit 1
        ;;
      providers)
        if [ "''${2:-}" = lock ]; then
          echo "Use tofu-providers-update; tofu providers lock is refused here." >&2
          exit 1
        fi
        ;;
    esac
  '';

  # Updates hosting/tofu/.terraform.lock.hcl in the checkout it runs from. One
  # staging directory holds the providers block of the configuration and
  # a writable copy of the lock for the whole update: the upgrade and the
  # checksums of every platform land in the same file, which is copied
  # back at the end. It needs no credentials: it reads no state.
  providersUpdate = pkgs.writeShellApplication {
    name = "tofu-providers-update";
    runtimeInputs = [tofu pkgs.coreutils pkgs.jq];
    text = ''
      target=''${1:-hosting/tofu/.terraform.lock.hcl}
      if [ ! -f "$target" ]; then
        echo "No $target here; run this from the repository root or pass the lock's path." >&2
        exit 1
      fi

      unset TF_CLI_ARGS "''${!TF_CLI_ARGS@}"
      stage=$(mktemp -d)
      trap 'rm -rf "$stage"' EXIT

      # Only the provider requirements: no backend and no encryption, so
      # init reads no state and needs no passphrase.
      jq '{terraform: {required_providers: .terraform.required_providers}}' ${config} >"$stage/config.tf.json"
      install -m 600 "$target" "$stage/.terraform.lock.hcl"

      tofu -chdir="$stage" init -input=false -backend=false -upgrade >&2
      tofu -chdir="$stage" providers lock ${lib.concatMapStringsSep " " (p: "-platform=${p}") lockPlatforms} >&2

      cp "$stage/.terraform.lock.hcl" "$target"
      echo "Updated $target." >&2
    '';
  };
in {
  tofu-plan = mkApp "tofu-plan" "" ''
    tofu plan -input=false "$@"
  '';

  tofu-apply = mkApp "tofu-apply" applyChecks applyBody;

  tofu-providers-update = providersUpdate;

  tofu = mkApp "tofu" passthroughChecks ''
    tofu "$@"
  '';
}
