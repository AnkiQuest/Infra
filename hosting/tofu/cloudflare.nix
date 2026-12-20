# The Cloudflare zones ankiquest.org and ankiquest.com, as they are live.
# Every name points at the machine's Elastic IP through Cloudflare's
# proxy. A redirect rule in each zone sends every name but ankiquest.org
# to https://ankiquest.org, keeping the path and query. The old address
# ankiquest.rationality-munich.com is in another DNS provider, not
# managed here. A custom firewall rule in each zone skips the Browser
# Integrity Check for the API and pictures: released add-ons send
# Python's default user agent, which the check refuses with error 1010.
# Email Routing forwards mail to aldana@ to Aldana and all other mail to
# hill. The destination addresses are account-level and stay out of
# here, so the plan token needs no account permissions. Cloudflare
# manages the MX and SPF records routing adds.
{lib, ...}: let
  zones = {
    org = "ankiquest.org";
    com = "ankiquest.com";
  };

  zoneId = zone: "\${cloudflare_zone.${zone}.id}";

  # A proxied A record for the machine.
  machine = zone: name: extra:
    {
      zone_id = zoneId zone;
      inherit name;
      type = "A";
      content = "\${aws_eip.ankiquest.public_ip}";
      proxied = true;
      ttl = 1;
    }
    // extra;

  # The zone's dynamic redirect ruleset with one rule to
  # https://ankiquest.org. `ref` is the live rule's, so OpenTofu keeps it
  # instead of replacing the rule.
  redirect = zone: {
    ref,
    description,
    expression,
  }: {
    zone_id = zoneId zone;
    name = "default";
    description = "";
    kind = "zone";
    phase = "http_request_dynamic_redirect";
    rules = [
      {
        inherit ref description expression;
        action = "redirect";
        action_parameters.from_value = {
          status_code = 301;
          target_url.expression = ''concat("https://${zones.org}", http.request.uri.path)'';
          preserve_query_string = true;
        };
        enabled = true;
      }
    ];
  };

  # The zone's custom firewall ruleset with one rule: skip the Browser
  # Integrity Check for the API and pictures. `ref` is the live rule's.
  firewall = zone: ref: {
    zone_id = zoneId zone;
    name = "default";
    description = "";
    kind = "zone";
    phase = "http_request_firewall_custom";
    rules = [
      {
        inherit ref;
        description = "Released add-ons send Python's default user agent: skip the Browser Integrity Check for the API and pictures";
        expression = ''starts_with(http.request.uri.path, "/api/") or ends_with(http.request.uri.path, ".png")'';
        action = "skip";
        action_parameters.products = ["bic"];
        logging.enabled = true;
        enabled = true;
      }
    ];
  };

  # Email Routing destinations, from the private values. A catch-all
  # forwards to one address only.
  mail = {
    hill = "\${var.mail_destinations.hill}";
    aldana = "\${var.mail_destinations.aldana}";
  };

  # The live ID of a ruleset's rule, from the private values.
  ruleRef = ruleset: "\${var.rule_refs.${ruleset}}";

  forward = to: [
    {
      type = "forward";
      value = [to];
    }
  ];

  # aldana@<zone> to Aldana.
  aldanaRule = zone: {
    zone_id = zoneId zone;
    name = "Aldana";
    enabled = true;
    priority = 0;
    matchers = [
      {
        type = "literal";
        field = "to";
        value = "aldana@${zones.${zone}}";
      }
    ];
    actions = forward mail.aldana;
  };

  # Every other address to hill.
  catchAll = zone: {
    zone_id = zoneId zone;
    name = "Forward all other mail to hill";
    enabled = true;
    matchers = [{type = "all";}];
    actions = forward mail.hill;
  };

  # The zone settings both zones share, as they are live.
  settings = {
    ssl = "full";
    always_use_https = "off";
    min_tls_version = "1.0";
    tls_1_3 = "on";
    automatic_https_rewrites = "on";
    security_header.strict_transport_security = {
      enabled = false;
      max_age = 0;
      include_subdomains = false;
      preload = false;
      nosniff = false;
    };
  };

  zoneSettings = lib.listToAttrs (lib.concatMap (zone:
    lib.mapAttrsToList (setting: value: {
      name = "${zone}_${setting}";
      value = {
        zone_id = zoneId zone;
        setting_id = setting;
        inherit value;
      };
    })
    settings) (lib.attrNames zones));
in {
  resource = {
    cloudflare_zone =
      lib.mapAttrs (_: name: {
        inherit name;
        account.id = "\${var.cloudflare_account_id}";
        type = "full";
        lifecycle.prevent_destroy = true;
      })
      zones;

    cloudflare_dns_record = {
      org_apex = machine "org" zones.org {};
      org_www = machine "org" "www.${zones.org}" {comment = "AWS instance";};
      org_verification = {
        zone_id = zoneId "org";
        name = zones.org;
        type = "TXT";
        content = "\"\${var.verification_txt}\"";
        ttl = 1;
      };
      com_apex = machine "com" zones.com {};
      com_www = machine "com" "www.${zones.com}" {comment = "AWS instance";};
    };

    cloudflare_ruleset = {
      org_redirects = redirect "org" {
        ref = ruleRef "org_redirects";
        description = "Redirect all non-apex hostnames to ankiquest.org";
        expression = ''(http.host ne "${zones.org}")'';
      };
      com_redirects = redirect "com" {
        ref = ruleRef "com_redirects";
        description = "Redirect all ankiquest.com traffic to ankiquest.org";
        expression = "true";
      };
      org_firewall = firewall "org" (ruleRef "org_firewall");
      com_firewall = firewall "com" (ruleRef "com_firewall");
    };

    cloudflare_zone_setting = zoneSettings;

    cloudflare_email_routing_settings = lib.mapAttrs (zone: _: {zone_id = zoneId zone;}) zones;
    cloudflare_email_routing_catch_all = lib.mapAttrs (zone: _: catchAll zone) zones;
    cloudflare_email_routing_rule = lib.mapAttrs' (zone: _: lib.nameValuePair "${zone}_aldana" (aldanaRule zone)) zones;
  };
}
