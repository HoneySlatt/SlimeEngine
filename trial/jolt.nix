{ pkgs ? import <nixpkgs> {} }:
pkgs.fetchFromGitHub { owner = "jrouwe"; repo = "JoltPhysics"; rev = "v5.7.0"; hash = "sha256-Kld0Mf9VBjMfIlv2ehtRLcoLzeWELnFa7/PZiAdTfj8="; }
