# The EC2 machine that serves ankiquest.org (../configuration.nix): a
# t3.micro from the official NixOS AMI in the default VPC, a 20 GB gp3
# root volume kept on termination, an Elastic IP and a security group for
# SSH, HTTP and HTTPS. The host has no IAM role
# or instance profile and no Route 53 zone; Cloudflare holds the DNS.
let
  name = "ankiquest";
  tags.Name = name;

  sshPort = 22;
  webPorts = [80 443];

  # Who may reach HTTP and HTTPS:
  # - anywhere: every address. Needed while the old address
  #   ankiquest.rationality-munich.com, whose DNS is not behind
  #   Cloudflare, still serves released apps and renews its certificate
  #   over HTTP.
  # - cloudflare: only Cloudflare's proxy (../cloudflare-ips.nix), so
  #   nothing reaches the machine around Cloudflare.
  webIngress = "anywhere";

  cloudflareIps = import ../cloudflare-ips.nix;
  webSources =
    {
      anywhere = {
        ipv4 = ["0.0.0.0/0"];
        ipv6 = ["::/0"];
      };
      cloudflare = cloudflareIps;
    }.${
      webIngress
    };

  # One inbound TCP rule.
  rule = port: ipv4: ipv6: {
    from_port = port;
    to_port = port;
    protocol = "tcp";
    cidr_blocks = ipv4;
    ipv6_cidr_blocks = ipv6;
    description = "";
    prefix_list_ids = [];
    security_groups = [];
    self = false;
  };
in {
  data = {
    aws_vpc.default.default = true;

    # Only for a fresh launch: the instance ignores later AMIs, since
    # NixOS updates itself from the flake, not from the image.
    aws_ami.nixos = {
      owners = ["\${var.nixos_ami_owner}"];
      most_recent = true;
      filter = [
        {
          name = "name";
          values = ["nixos/*-x86_64-linux"];
        }
        {
          name = "architecture";
          values = ["x86_64"];
        }
      ];
    };
  };

  variable = {
    deploy_public_key = {
      type = "string";
      default = "";
      description = "SSH public key EC2 installs on a fresh launch. Only creation reads it; NixOS sets the authorized keys after that.";
    };

    # Where SSH may come from. The defaults are today's: anywhere. Narrow
    # them in the private values file, since they name private addresses.
    # They must keep every deploying machine and every admin, or the next
    # deploy fails and only the EC2 console is left.
    ssh_ipv4_cidrs = {
      type = "list(string)";
      default = ["0.0.0.0/0"];
      description = "IPv4 ranges allowed to reach SSH.";
      validation = [
        {
          condition = "\${length(var.ssh_ipv4_cidrs) + length(var.ssh_ipv6_cidrs) > 0}";
          error_message = "SSH needs at least one allowed range, or nobody can deploy.";
        }
      ];
    };
    ssh_ipv6_cidrs = {
      type = "list(string)";
      default = ["::/0"];
      description = "IPv6 ranges allowed to reach SSH.";
    };
  };

  resource = {
    aws_key_pair.deploy = {
      key_name = name;
      public_key = "\${var.deploy_public_key}";
      inherit tags;
      lifecycle.ignore_changes = ["public_key"];
    };

    aws_security_group.ankiquest = {
      inherit name tags;
      description = "ssh, http, https";
      vpc_id = "\${data.aws_vpc.default.id}";

      ingress =
        [(rule sshPort "\${var.ssh_ipv4_cidrs}" "\${var.ssh_ipv6_cidrs}")]
        ++ map (port: rule port webSources.ipv4 webSources.ipv6) webPorts;

      # The VPC's default rule; a security group declared here without it
      # would lose it.
      egress = [
        {
          from_port = 0;
          to_port = 0;
          protocol = "-1";
          cidr_blocks = ["0.0.0.0/0"];
          ipv6_cidr_blocks = [];
          description = "";
          prefix_list_ids = [];
          security_groups = [];
          self = false;
        }
      ];
    };

    aws_instance.ankiquest = {
      ami = "\${data.aws_ami.nixos.id}";
      instance_type = "t3.micro";
      key_name = "\${aws_key_pair.deploy.key_name}";
      vpc_security_group_ids = ["\${aws_security_group.ankiquest.id}"];
      inherit tags;

      metadata_options.http_tokens = "required";

      root_block_device = {
        volume_size = 20;
        volume_type = "gp3";
        delete_on_termination = false;
        inherit tags;
      };

      lifecycle = {
        prevent_destroy = true;
        ignore_changes = ["ami" "user_data" "key_name"];
      };
    };

    aws_eip.ankiquest = {
      domain = "vpc";
      inherit tags;
      lifecycle.prevent_destroy = true;
    };

    aws_eip_association.ankiquest = {
      instance_id = "\${aws_instance.ankiquest.id}";
      allocation_id = "\${aws_eip.ankiquest.id}";
    };
  };
}
