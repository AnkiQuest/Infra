<<<<<<< HEAD
# hosting/

The NixOS configuration of the host that serves ankiquest.org.

`configuration.nix` is a NixOS module with what may be public: the
AnkiQuest service, nginx, ACME and the memory limits. float3/nixos
(private) imports it from AnkiQuest/Infra, adds the rest (logins, keys,
secret files, OAuth clients, the privacy notice's details, backups), and
builds and deploys the host. The module takes float3/nixos's `paths` and
`inputs` arguments, so it builds only there; Infra's own flake doesn't
evaluate it.

To change the server: merge the change here, move float3/nixos's
AnkiQuest/Infra input to that commit, and deploy from there (see its
README).

The history before AnkiQuest/Hosting existed comes from float3/nixos. Both
parts are filtered: commits that only changed private values are gone, and
the rest no longer contain them.
=======
# hosting/

The NixOS configuration of the host that serves ankiquest.org.

`configuration.nix` is a NixOS module with what may be public: the
AnkiQuest service, nginx, ACME and the memory limits. float3/nixos
(private) imports it from AnkiQuest/Infra, adds the rest (logins, keys,
secret files, OAuth clients, the privacy notice's details, backups), and
builds and deploys the host. The module takes float3/nixos's `paths` and
`inputs` arguments, so it builds only there; Infra's own flake doesn't
evaluate it. `tofu/` describes the cloud machine and the Cloudflare
zones in front of it; see OpenTofu below.

To change the server: merge the change here, move float3/nixos's
AnkiQuest/Infra input to that commit, and deploy from there (see its
README).

The history before AnkiQuest/Hosting existed comes from float3/nixos. Both
parts are filtered: commits that only changed private values are gone, and
the rest no longer contain them.

## OpenTofu

`tofu/` describes the cloud setup as Nix modules
([terranix](https://terranix.org)) that build `config.tf.json`:

- `aws.nix`: the EC2 instance, its root volume, Elastic IP, security
  group and key pair. The host has no IAM role and no Route 53 zone.
- `cloudflare.nix`: the zones ankiquest.org and ankiquest.com, their DNS
  records, the redirects to https://ankiquest.org, the firewall rule and
  Email Routing.
- `backend.nix`: providers, the state backend and state encryption.
- `private.nix`: the values that stay out of this repository.
- `imports.nix`: an import block for every managed resource, so OpenTofu
  takes the live resource over instead of creating it.

`nix build .#tofu-config` builds `config.tf.json`. The apps run OpenTofu
on it in a working directory outside the repository
(`~/.cache/ankiquest-hosting/tofu`, or `ANKIQUEST_TOFU_DIR`):

```sh
nix run .#tofu-plan                    # read-only
nix run .#tofu-apply                   # plans, shows the plan, applies it only after "yes"
nix run .#tofu-providers-update        # updates hosting/tofu/.terraform.lock.hcl
nix run .#tofu -- state list           # any other tofu command
```

They read credentials and private values from the environment or files
outside the repository, never from it:

| Variable | What |
|---|---|
| `CLOUDFLARE_API_TOKEN` | Cloudflare API token on both zones. `tofu-plan`: Read on Zone, DNS, Zone Settings, Single Redirect, Zone WAF and Email Routing Rules. `tofu-apply`: Edit on the same. |
| `CLOUDFLARE_ACCOUNT_ID` | The Cloudflare account the zones are in. |
| AWS credentials | The usual chain: `AWS_PROFILE`, or `AWS_ACCESS_KEY_ID` and `AWS_SECRET_ACCESS_KEY`. |
| `TF_VAR_state_passphrase` | The state passphrase, at least 16 characters. Or a file: `~/.config/ankiquest-hosting/state-passphrase`, or `ANKIQUEST_TOFU_PASSPHRASE_FILE`. |
| `ANKIQUEST_TOFU_PRIVATE` | The private values file. Default: `~/.config/ankiquest-hosting/private.tfvars.json`. |

The private values file is the JSON form of the variables in
`private.nix`: the region, the NixOS AMI owner, the live ID of every
managed resource (`import_ids`, keyed by address), the live IDs of the
ruleset rules (`rule_refs`), the mail destinations and the verification
TXT value. float3/nixos (private) keeps it. `tofu-plan` and `tofu-apply`
refuse to run while a managed resource has no non-empty ID there, or an
ID names a resource the configuration doesn't manage: applying then could
create a second instance, Elastic IP or DNS record next to the live one.
`nix flake check` tests that check.

State:

- It is a local file outside the repository:
  `~/.local/state/ankiquest-hosting/terraform.tfstate`
  (`$XDG_STATE_HOME` if set), or `ANKIQUEST_TOFU_STATE`. No cloud
  storage, so it costs nothing and needs no storage credentials.
- OpenTofu encrypts it (AES-GCM, key derived from the passphrase with
  PBKDF2) and refuses unencrypted state. Without the passphrase the state
  can't be read; keep it in a password manager.
- Only the machine that holds the file can plan and apply. Back the file
  up; losing it means importing every resource again, which the import
  blocks do on the next run.

Apply:

- Apply stays manual and never runs in CI. `tofu-apply` needs a terminal.
  It saves a plan, shows it, asks, and applies exactly that saved plan
  only after a typed `yes`.
- `tofu-apply` takes only options (`-target=...`, `-var=name=value`). It
  refuses a saved plan argument and `-auto-approve`, and ignores
  `TF_CLI_ARGS`: each would skip the question. `nix run .#tofu -- apply`
  is refused.
- First run: run `tofu-plan` until it shows only imports and no changes,
  then `tofu-apply` once to record the imports in the state.

Providers are pinned in `tofu/.terraform.lock.hcl`. Every other command
uses it read-only. To update them, change the version constraints in
`tofu/backend.nix` if needed and run `nix run .#tofu-providers-update`
from the repository root. It stages the provider requirements and the
lock in one temporary directory, runs `tofu init -upgrade` and
`tofu providers lock` for every platform there, and copies the finished
lock back. It needs no credentials. `nix run .#tofu -- init` and
`providers lock` are refused, since their lock is a throwaway copy.
>>>>>>> origin/master
