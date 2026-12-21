# An import block for every managed resource, with its live ID from
# var.import_ids. Once a resource is in the state its import block does
# nothing. tofu-plan and tofu-apply run import-check.nix first, which
# names any resource the private values have no ID for.
{
  config,
  lib,
  ...
}: {
  import = lib.concatLists (lib.mapAttrsToList (type: resources:
      map (name: let
        to = "${type}.${name}";
      in {
        inherit to;
        id = "\${var.import_ids[\"${to}\"]}";
      }) (lib.attrNames resources))
    config.resource);
}
