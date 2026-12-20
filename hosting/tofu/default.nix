# The cloud setup of ankiquest.org: the AWS machine that runs it and the
# Cloudflare zones in front of it. config.tf.json is built from these
# modules; see hosting/README.md's OpenTofu section.
{
  imports = [
    ./backend.nix
    ./aws.nix
    ./cloudflare.nix
    ./private.nix
    ./imports.nix
  ];
}
