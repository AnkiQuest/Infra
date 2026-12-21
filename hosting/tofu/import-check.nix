# Checks the private values against a config.tf.json: every managed
# resource has a non-empty ID in import_ids, and every ID names a managed
# resource. tofu-plan and tofu-apply run it first, so apply can't create
# a second copy of a resource that already exists. Prints what is wrong
# and fails, or prints nothing.
{pkgs}:
pkgs.writeShellApplication {
  name = "tofu-import-check";
  runtimeInputs = [pkgs.jq pkgs.coreutils pkgs.gnused];
  text = ''
    config=$1
    private=$2

    # The non-empty arguments, one per line.
    lines() {
      printf '%s\n' "$@" | sed '/^$/d'
    }

    # Addresses as <type>.<name>, one per line.
    mapfile -t managed < <(jq -r '(.resource // {}) | to_entries[] | "\(.key).\(.value | keys[])"' "$config" | sort)
    mapfile -t known < <(jq -r '(.import_ids // {}) | keys[]' "$private" | sort)
    mapfile -t empty < <(jq -r '(.import_ids // {}) | to_entries[] | select((.value // "") == "") | .key' "$private")
    mapfile -t missing < <(comm -23 <(lines "''${managed[@]}") <(lines "''${known[@]}"))
    mapfile -t unknown < <(comm -13 <(lines "''${managed[@]}") <(lines "''${known[@]}"))

    failed=0
    report() {
      local what=$1
      shift
      if [ $# -eq 0 ]; then
        return
      fi
      echo "$what:" >&2
      printf '  %s\n' "$@" >&2
      failed=1
    }

    report "Managed resources without an ID in import_ids" "''${missing[@]}"
    report "Empty IDs in import_ids" "''${empty[@]}"
    report "IDs in import_ids for resources the configuration doesn't manage" "''${unknown[@]}"

    if [ "''${#managed[@]}" -eq 0 ]; then
      echo "The configuration manages no resources; is this the right file?" >&2
      failed=1
    fi

    exit "$failed"
  '';
}
