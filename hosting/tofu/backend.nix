# Providers, the state backend and state encryption.
{
  variable = {
    # Not committed: tofu-plan and tofu-apply take it from
    # CLOUDFLARE_ACCOUNT_ID. It names the zones' account.
    cloudflare_account_id = {
      type = "string";
      sensitive = true;
    };

    # The passphrase the state is encrypted with, at least 16 characters.
    # It lives outside the repository; see the README.
    state_passphrase = {
      type = "string";
      sensitive = true;
    };
  };

  terraform = {
    required_version = ">= 1.10";

    required_providers = {
      aws = {
        source = "hashicorp/aws";
        version = "~> 6.0";
      };
      cloudflare = {
        source = "cloudflare/cloudflare";
        version = "~> 5.0";
      };
    };

    # The state is a local file outside the repository, so it costs
    # nothing and needs no storage credentials. tofu-plan and tofu-apply
    # pass its path to `tofu init`; see apps.nix.
    backend.local = {};

    # OpenTofu encrypts the state and saved plans before writing them,
    # with a key derived from state_passphrase. Unencrypted state
    # is refused. `keys` and `method` take a plain reference, written in
    # JSON without ${ }; a template there is rejected.
    encryption = {
      key_provider.pbkdf2.main.passphrase = "\${var.state_passphrase}";
      method.aes_gcm.main.keys = "key_provider.pbkdf2.main";
      state = {
        method = "method.aes_gcm.main";
        enforced = true;
      };
      plan = {
        method = "method.aes_gcm.main";
        enforced = true;
      };
    };
  };

  # Credentials come from the environment: the usual AWS chain (profile or
  # keys) and CLOUDFLARE_API_TOKEN. The region is a private value.
  provider = {
    aws.region = "\${var.aws_region}";
    cloudflare = {};
  };
}
