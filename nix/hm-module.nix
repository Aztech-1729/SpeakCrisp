# Home-manager module for SpeakCrisp speech-to-text
#
# Provides a systemd user service for autostart.
# Usage: imports = [ speakcrisp.homeManagerModules.default ];
#        services.speakcrisp.enable = true;
{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.services.speakcrisp;
in
{
  options.services.speakcrisp = {
    enable = lib.mkEnableOption "SpeakCrisp speech-to-text user service";

    package = lib.mkOption {
      type = lib.types.package;
      defaultText = lib.literalExpression "speakcrisp.packages.\${system}.speakcrisp";
      description = "The SpeakCrisp package to use.";
    };
  };

  config = lib.mkIf cfg.enable {
    systemd.user.services.speakcrisp = {
      Unit = {
        Description = "SpeakCrisp speech-to-text";
        After = [ "graphical-session.target" ];
        PartOf = [ "graphical-session.target" ];
      };
      Service = {
        ExecStart = "${cfg.package}/bin/speakcrisp";
        Restart = "on-failure";
        RestartSec = 5;
      };
      Install.WantedBy = [ "graphical-session.target" ];
    };
  };
}
