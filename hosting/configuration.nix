<<<<<<< HEAD
let
  domain = "ankiquest.org";

  # The address before ankiquest.org. Released apps saved it and move to
  # `domain` once /api/capabilities names it as public_url; until then their
  # API calls are answered here. Browsers go to `domain`, where the server's
  # Origin check expects them. nginx gets its certificate itself.
  oldDomain = "ankiquest.rationality-munich.com";
in
  {
    config,
    paths,
    modulesPath,
    lib,
    inputs,
    ...
  }: {
    # The public AnkiQuest server: an EC2 instance, booted from the official
    # NixOS AMI. It is too small to build itself. float3/nixos adds the
    # private settings and deploys it (see the README).
    imports = [
      (modulesPath + "/virtualisation/amazon-image.nix")
      "${paths.roles}/base.nix"
      inputs.ankiquest.nixosModules.default
    ];

    # EC2 configures its interface over DHCP; NetworkManager would fight it,
    # and there is no hardware to need firmware for.
    networking.networkmanager.enable = lib.mkForce false;
    hardware.enableAllFirmware = lib.mkForce false;

    # Configured from this flake, not from instance user data.
    virtualisation.amazon-init.enable = false;

    networking.firewall.allowedTCPPorts = [80 443];

    # A t3.micro has about 930 MB and only zram behind it. On 2026-11-01 one
    # `nix eval` over SSH took all of it, and nginx, AnkiQuest and sshd stopped
    # answering until a reboot from the console. Logins and Nix now get a
    # share of the box each, and whatever runs over it dies alone inside its
    # cgroup; the services that make this a server go last if it comes to that.
    systemd = {
      slices."user-" = {
        overrideStrategy = "asDropin";
        sliceConfig = {
          MemoryHigh = "400M";
          MemoryMax = "500M";
          MemorySwapMax = "250M";
        };
      };
      services = {
        nix-daemon.serviceConfig = {
          MemoryHigh = "400M";
          MemoryMax = "500M";
          MemorySwapMax = "250M";
        };
        ankiquest.serviceConfig.OOMScoreAdjust = -900;
        nginx.serviceConfig.OOMScoreAdjust = -900;
        sshd.serviceConfig.OOMScoreAdjust = -900;
      };
    };

    services = {
      # Steps in before the kernel starts thrashing zram, which is when the box
      # stops answering: Nix is killed first, the services only once nothing
      # else is left.
      earlyoom = {
        enable = true;
        extraArgs = [
          "--prefer"
          "^(nix|nix-daemon)$"
          "--avoid"
          "^(ankiquest|nginx|sshd)$"
        ];
      };
      ankiquest = {
        enable = true;
        inherit domain;
        registration = true;
        ntfy = "https://ntfy.sh";
        streakMinutes = 10;
      };
      # nginx logs visitor IPs. Keep a week, as the privacy notice says.
      logrotate.settings.nginx = {
        frequency = "daily";
        rotate = 6; # plus today's log: 7 days
      };
      nginx = {
        enable = true;
        recommendedTlsSettings = true;
        recommendedOptimisation = true;
        recommendedProxySettings = true;
        recommendedGzipSettings = true;
        # Ten requests a second per address, with room for a page and all its
        # profile pictures at once; past that nginx answers 429 before
        # AnkiQuest sees the request.
        appendHttpConfig = ''
          limit_req_zone $binary_remote_addr zone=ankiquest:10m rate=10r/s;
          limit_req_status 429;
        '';
        virtualHosts = {
          ${domain}.locations."/".extraConfig = "limit_req zone=ankiquest burst=100 nodelay;";
          ${oldDomain} = {
            forceSSL = true;
            enableACME = true;
            locations = {
              "/api/" = config.services.nginx.virtualHosts.${domain}.locations."/";
              "/".return = "301 https://${domain}$request_uri";
            };
          };
        };
      };
    };

    security.acme = {
      acceptTerms = true;
      defaults.email = "contact@ankiquest.org";
    };

    system.stateVersion = "26.11";
  }
=======
let
  domain = "ankiquest.org";

  # The address before ankiquest.org. Released apps saved it and move to
  # `domain` once /api/capabilities names it as public_url; until then their
  # API calls are answered here. Browsers go to `domain`, where the server's
  # Origin check expects them. nginx gets its certificate itself.
  oldDomain = "ankiquest.rationality-munich.com";
in
  {
    config,
    paths,
    modulesPath,
    lib,
    inputs,
    ...
  }: {
    # The public AnkiQuest server: an EC2 instance, booted from the official
    # NixOS AMI. It is too small to build itself. float3/nixos adds the
    # private settings and deploys it (see the README).
    imports = [
      (modulesPath + "/virtualisation/amazon-image.nix")
      "${paths.roles}/base.nix"
      inputs.ankiquest.nixosModules.default
    ];

    # EC2 configures its interface over DHCP; NetworkManager would fight it,
    # and there is no hardware to need firmware for.
    networking.networkmanager.enable = lib.mkForce false;
    hardware.enableAllFirmware = lib.mkForce false;

    # Configured from this flake, not from instance user data.
    virtualisation.amazon-init.enable = false;

    networking.firewall.allowedTCPPorts = [80 443];

    # A t3.micro has about 930 MB and only zram behind it. On 2026-11-01 one
    # `nix eval` over SSH took all of it, and nginx, AnkiQuest and sshd stopped
    # answering until a reboot from the console. Logins and Nix now get a
    # share of the box each, and whatever runs over it dies alone inside its
    # cgroup; the services that make this a server go last if it comes to that.
    systemd = {
      slices."user-" = {
        overrideStrategy = "asDropin";
        sliceConfig = {
          MemoryHigh = "400M";
          MemoryMax = "500M";
          MemorySwapMax = "250M";
        };
      };
      services = {
        nix-daemon.serviceConfig = {
          MemoryHigh = "400M";
          MemoryMax = "500M";
          MemorySwapMax = "250M";
        };
        ankiquest.serviceConfig.OOMScoreAdjust = -900;
        nginx.serviceConfig.OOMScoreAdjust = -900;
        sshd.serviceConfig.OOMScoreAdjust = -900;
      };
    };

    services = {
      # Steps in before the kernel starts thrashing zram, which is when the box
      # stops answering: Nix is killed first, the services only once nothing
      # else is left.
      earlyoom = {
        enable = true;
        extraArgs = [
          "--prefer"
          "^(nix|nix-daemon)$"
          "--avoid"
          "^(ankiquest|nginx|sshd)$"
        ];
      };
      ankiquest = {
        enable = true;
        deviceIdleDays = 180;
        inherit domain;
        registration = true;
        ntfy = "https://ntfy.sh";
        streakMinutes = 5;
        reviewWeighting = "diminishing";
      };
      # nginx logs visitor IPs. Keep a week, as the privacy notice says.
      logrotate.settings.nginx = {
        frequency = "daily";
        rotate = 6; # plus today's log: 7 days
      };
      nginx = {
        enable = true;
        recommendedTlsSettings = true;
        recommendedOptimisation = true;
        recommendedProxySettings = true;
        recommendedGzipSettings = true;
        # Ten requests a second per address, with room for a page and all its
        # profile pictures at once; past that nginx answers 429 before
        # AnkiQuest sees the request.
        appendHttpConfig = ''
          limit_req_zone $binary_remote_addr zone=ankiquest:10m rate=10r/s;
          limit_req_status 429;
        '';
        virtualHosts = {
          ${domain}.locations."/".extraConfig = "limit_req zone=ankiquest burst=100 nodelay;";
          ${oldDomain} = {
            forceSSL = true;
            enableACME = true;
            locations = {
              "/api/" = config.services.nginx.virtualHosts.${domain}.locations."/";
              "/".return = "301 https://${domain}$request_uri";
            };
          };
        };
      };
    };

    security.acme = {
      acceptTerms = true;
      defaults.email = "contact@ankiquest.org";
    };

    system.stateVersion = "26.11";
  }
>>>>>>> origin/master
