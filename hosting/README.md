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
