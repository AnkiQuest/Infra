# The EC2 machine that serves ankiquest.org (../configuration.nix): a
# t3.micro from the official NixOS AMI in the default VPC, a 20 GB gp3
# root volume kept on termination, an Elastic IP and a security group for
# SSH, HTTP and HTTPS. The host has no IAM role
# or instance profile and no Route 53 zone; Cloudflare holds the DNS.
let
  name = "ankiquest";
  tags.Name = name;

  ports = [22 80 443];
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

  variable.deploy_public_key = {
    type = "string";
    default = "";
    description = "SSH public key EC2 installs on a fresh launch. Only creation reads it; NixOS sets the authorized keys after that.";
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
        map (port: {
          from_port = port;
          to_port = port;
          protocol = "tcp";
          cidr_blocks = ["0.0.0.0/0"];
          ipv6_cidr_blocks = ["::/0"];
          description = "";
          prefix_list_ids = [];
          security_groups = [];
          self = false;
        })
        ports;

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
