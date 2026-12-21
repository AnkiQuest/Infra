# The values that stay out of this public repository. They come from a
# JSON file outside it (see the README's OpenTofu section), which the
# apps copy into the working directory as private.auto.tfvars.json.
{
  variable = {
    aws_region = {
      type = "string";
      description = "The AWS region the machine runs in.";
    };

    nixos_ami_owner = {
      type = "string";
      description = "The AWS account that publishes the official NixOS AMIs. Only a fresh launch reads it.";
    };

    # The live ID of every managed resource, keyed by its address
    # (<type>.<name>), so OpenTofu takes it over instead of creating it.
    # Formats:
    #   aws_instance             i-...
    #   aws_security_group       sg-...
    #   aws_key_pair             the key pair's name
    #   aws_eip                  eipalloc-...
    #   aws_eip_association      eipassoc-...
    #   cloudflare_zone          <zone ID>
    #   cloudflare_dns_record    <zone ID>/<record ID>
    #   cloudflare_ruleset       zones/<zone ID>/<ruleset ID>
    #   cloudflare_zone_setting  <zone ID>/<setting>
    #   cloudflare_email_routing_settings, cloudflare_email_routing_catch_all
    #                            <zone ID>
    #   cloudflare_email_routing_rule  <zone ID>/<rule ID>
    import_ids = {
      type = "map(string)";
      validation = [
        {
          condition = "\${alltrue([for id in values(var.import_ids) : id != \"\"])}";
          error_message = "Every import ID must be non-empty.";
        }
      ];
    };

    # The ID (`ref`) of the one rule in each ruleset in cloudflare.nix,
    # keyed by the ruleset's name, so OpenTofu keeps the live rule instead
    # of replacing it.
    rule_refs.type = "map(string)";

    mail_destinations = {
      type = "object({ hill = string, aldana = string })";
      description = "Where Email Routing forwards: aldana@ to aldana, every other address to hill.";
    };

    verification_txt = {
      type = "string";
      description = "The site verification TXT value at the apex of ankiquest.org, without quotes.";
    };
  };
}
