{
  config,
  lib,
  pkgs,
  crate2nixTools ? null,
  truesightBuild ? { },
  truesightRustBuild ? null,
  ...
}:
let
  cfg = config.services.truesight;
  bool = lib.boolToString;
in
{
  options.services.truesight = {
    enable = lib.mkEnableOption "Truesight Dota 2 hero rating service";

    package = lib.mkOption {
      type = lib.types.package;
      default =
        if crate2nixTools == null then
          throw "services.truesight.package must be set: import the module through the flake's nixosModules.default or provide a package explicitly"
        else
          pkgs.callPackage ./package.nix {
            inherit crate2nixTools;
            rustBuild = truesightRustBuild;
            gitSha = truesightBuild.gitSha or "unknown";
            buildDate = truesightBuild.buildDate or "unknown";
          };
      defaultText = lib.literalExpression "pkgs.callPackage ./package.nix { inherit crate2nixTools; gitSha = ...; buildDate = ...; }";
      description = "Truesight package to run.";
    };

    user = lib.mkOption {
      type = lib.types.str;
      default = "truesight";
      description = "User that runs the service.";
    };

    group = lib.mkOption {
      type = lib.types.str;
      default = "truesight";
      description = "Group that runs the service.";
    };

    bind = lib.mkOption {
      type = lib.types.str;
      default = "127.0.0.1";
      description = "Address the HTTP server binds to.";
    };

    port = lib.mkOption {
      type = lib.types.port;
      default = 8080;
      description = "Port the HTTP server listens on.";
    };

    openFirewall = lib.mkOption {
      type = lib.types.bool;
      default = false;
      description = "Open `port` in the firewall. Set `bind` to 0.0.0.0 for direct access.";
    };

    logLevel = lib.mkOption {
      type = lib.types.str;
      default = "info,truesight=debug";
      description = "Tracing filter (`RUST_LOG` syntax).";
    };

    dbCacheMb = lib.mkOption {
      type = lib.types.ints.unsigned;
      default = 64;
      description = "redb page cache budget in MiB. redb's own default is 1024 MiB.";
    };

    steamApiKeysFile = lib.mkOption {
      type = lib.types.nullOr lib.types.path;
      default = null;
      description = ''
        File containing one or more Steam Web API keys, separated by commas or
        whitespace. Loaded through systemd credentials, so the secret does not
        appear in the world-readable unit file.
      '';
    };

    collector = {
      enable = lib.mkOption {
        type = lib.types.bool;
        default = true;
        description = "Tail the public ranked match stream.";
      };
      pollIntervalMs = lib.mkOption {
        type = lib.types.ints.positive;
        default = 5000;
        description = "Initial polling interval; used to derive the initial MPM estimate.";
      };
      minPollIntervalMs = lib.mkOption {
        type = lib.types.ints.positive;
        default = 2000;
        description = "Minimum interval clamp for the adaptive collector.";
      };
      maxPollIntervalMs = lib.mkOption {
        type = lib.types.ints.positive;
        default = 30000;
        description = "Maximum interval clamp for the adaptive collector.";
      };
      batchSize = lib.mkOption {
        type = lib.types.ints.between 1 100;
        default = 100;
        description = "Matches requested per Steam call (API maximum is 100).";
      };
      startSeq = lib.mkOption {
        type = lib.types.nullOr lib.types.int;
        default = null;
        description = "Sequence to start from on first boot. Defaults to the newest public match.";
      };
      backfill = {
        enable = lib.mkOption {
          type = lib.types.bool;
          default = true;
          description = "Use spare collector capacity to backfill matches older than the first live match.";
        };
        days = lib.mkOption {
          type = lib.types.ints.positive;
          default = 30;
          description = "How many days of history backfill may cover when initialized.";
        };
      };
      lagReport = {
        enable = lib.mkOption {
          type = lib.types.bool;
          default = false;
          description = "Periodically send the maximum observed collector lag via Telegram.";
        };
        intervalSecs = lib.mkOption {
          type = lib.types.ints.positive;
          default = 86400;
          description = "Seconds between lag reports.";
        };
      };
    };

    telegram = {
      botTokenFile = lib.mkOption {
        type = lib.types.nullOr lib.types.path;
        default = null;
        description = ''
          File containing the Telegram bot token. Loaded through systemd
          credentials so the secret does not appear in the unit file.
        '';
      };
      chatId = lib.mkOption {
        type = lib.types.nullOr lib.types.str;
        default = null;
        description = "Telegram user or chat id that receives reports and collector alerts.";
      };
    };

    ranker = {
      enable = lib.mkOption {
        type = lib.types.bool;
        default = true;
        description = "Periodically fit day/week/month ratings.";
      };
      interval = lib.mkOption {
        type = lib.types.ints.positive;
        default = 300;
        description = "Seconds between rating fits.";
      };
      lambda = lib.mkOption {
        type = lib.types.float;
        default = 1.0;
        description = "L2 regularization strength for Bradley–Terry ratings.";
      };
      minGames = lib.mkOption {
        type = lib.types.ints.unsigned;
        default = 1;
        description = "Minimum games in a window before a hero is published.";
      };
    };

    patch = {
      name = lib.mkOption {
        type = lib.types.str;
        default = "current";
        description = "Patch label stored with rating snapshots.";
      };
      start = lib.mkOption {
        type = lib.types.nullOr lib.types.int;
        default = null;
        description = ''
          Unix timestamp at which the current patch started. When set, every
          window is clipped to this timestamp so ratings never mix patches.
        '';
      };
    };

    snapshotRetentionDays = lib.mkOption {
      type = lib.types.ints.unsigned;
      default = 90;
      description = ''
        Delete rating history older than this many days. 0 keeps history forever.
      '';
    };

    aggregateRetentionDays = lib.mkOption {
      type = lib.types.ints.unsigned;
      default = 90;
      description = ''
        Delete hourly match aggregates older than this many days. 0 keeps aggregates forever.
      '';
    };

    environment = lib.mkOption {
      type = lib.types.attrsOf lib.types.str;
      default = { };
      description = "Extra environment variables for the service.";
    };

    nginx = {
      enable = lib.mkEnableOption "an nginx virtual host in front of Truesight";
      serverName = lib.mkOption {
        type = lib.types.str;
        default = "truesight.local";
        description = "nginx server name.";
      };
      enableACME = lib.mkOption {
        type = lib.types.bool;
        default = false;
        description = "Request a Let's Encrypt certificate.";
      };
      forceSSL = lib.mkOption {
        type = lib.types.bool;
        default = false;
        description = "Redirect HTTP to HTTPS.";
      };
    };
  };

  config = lib.mkIf cfg.enable {
    assertions = [
      {
        assertion =
          !cfg.collector.enable
          || cfg.steamApiKeysFile != null
          || cfg.environment ? TRUESIGHT_STEAM_API_KEYS
          || cfg.environment ? TRUESIGHT_STEAM_API_KEYS_FILE;
        message = ''
          services.truesight.steamApiKeysFile is required when the collector is
          enabled (or provide TRUESIGHT_STEAM_API_KEYS in environment).
        '';
      }
      {
        assertion = cfg.collector.minPollIntervalMs <= cfg.collector.maxPollIntervalMs;
        message = "services.truesight.collector.minPollIntervalMs must be <= maxPollIntervalMs";
      }
      {
        assertion =
          !cfg.collector.lagReport.enable
          || cfg.telegram.botTokenFile != null
          || cfg.environment ? TRUESIGHT_TELEGRAM_BOT_TOKEN
          || cfg.environment ? TRUESIGHT_TELEGRAM_BOT_TOKEN_FILE;
        message = ''
          services.truesight.telegram.botTokenFile is required when lag reports
          are enabled (or provide TRUESIGHT_TELEGRAM_BOT_TOKEN in environment).
        '';
      }
      {
        assertion =
          !cfg.collector.lagReport.enable
          || cfg.telegram.chatId != null
          || cfg.environment ? TRUESIGHT_TELEGRAM_CHAT_ID;
        message = ''
          services.truesight.telegram.chatId is required when lag reports are
          enabled (or provide TRUESIGHT_TELEGRAM_CHAT_ID in environment).
        '';
      }
    ];

    users.users.${cfg.user} = {
      isSystemUser = true;
      group = cfg.group;
      description = "Truesight service user";
    };
    users.groups.${cfg.group} = { };

    systemd.services.truesight = {
      description = "Truesight Dota 2 hero ratings";
      wantedBy = [ "multi-user.target" ];
      wants = [ "network-online.target" ];
      after = [ "network-online.target" ];

      serviceConfig = {
        ExecStart = "${cfg.package}/bin/truesight";
        User = cfg.user;
        Group = cfg.group;
        Restart = "always";
        RestartSec = 5;
        TimeoutStopSec = 20;
        UMask = "0077";
        StateDirectory = "truesight";

        LoadCredential =
          lib.optional (cfg.steamApiKeysFile != null)
            "steam_api_keys:${toString cfg.steamApiKeysFile}"
          ++ lib.optional (cfg.telegram.botTokenFile != null)
            "telegram_bot_token:${toString cfg.telegram.botTokenFile}";

        Environment =
          [
            "TRUESIGHT_BIND=${cfg.bind}:${toString cfg.port}"
            "TRUESIGHT_LOG=${cfg.logLevel}"
            "TRUESIGHT_DB_PATH=/var/lib/truesight/truesight.redb"
            "TRUESIGHT_DB_CACHE_MB=${toString cfg.dbCacheMb}"
            "TRUESIGHT_COLLECTOR_ENABLED=${bool cfg.collector.enable}"
            "TRUESIGHT_POLL_INTERVAL_MS=${toString cfg.collector.pollIntervalMs}"
            "TRUESIGHT_MIN_POLL_INTERVAL_MS=${toString cfg.collector.minPollIntervalMs}"
            "TRUESIGHT_MAX_POLL_INTERVAL_MS=${toString cfg.collector.maxPollIntervalMs}"
            "TRUESIGHT_BATCH_SIZE=${toString cfg.collector.batchSize}"
            "TRUESIGHT_BACKFILL_ENABLED=${bool cfg.collector.backfill.enable}"
            "TRUESIGHT_BACKFILL_DAYS=${toString cfg.collector.backfill.days}"
            "TRUESIGHT_LAG_REPORT_ENABLED=${bool cfg.collector.lagReport.enable}"
            "TRUESIGHT_LAG_REPORT_INTERVAL_SECS=${toString cfg.collector.lagReport.intervalSecs}"
            "TRUESIGHT_RANKER_ENABLED=${bool cfg.ranker.enable}"
            "TRUESIGHT_RANK_INTERVAL_SECS=${toString cfg.ranker.interval}"
            "TRUESIGHT_REGULARIZATION=${toString cfg.ranker.lambda}"
            "TRUESIGHT_MIN_RATED_GAMES=${toString cfg.ranker.minGames}"
            "TRUESIGHT_SNAPSHOT_RETENTION_DAYS=${toString cfg.snapshotRetentionDays}"
            "TRUESIGHT_AGGREGATE_RETENTION_DAYS=${toString cfg.aggregateRetentionDays}"
          ]
          ++ lib.optional (cfg.collector.startSeq != null)
            "TRUESIGHT_START_SEQ=${toString cfg.collector.startSeq}"
          ++ lib.optional (cfg.patch.start != null)
            "TRUESIGHT_PATCH_START=${toString cfg.patch.start}"
          ++ lib.optional (cfg.patch.name != "")
            "TRUESIGHT_PATCH_NAME=${cfg.patch.name}"
          ++ lib.optional (cfg.telegram.chatId != null)
            "TRUESIGHT_TELEGRAM_CHAT_ID=${cfg.telegram.chatId}"
          ++ lib.mapAttrsToList (name: value: "${name}=${value}") cfg.environment;

        NoNewPrivileges = true;
        CapabilityBoundingSet = [ "" ];
        PrivateDevices = true;
        PrivateTmp = true;
        ProtectClock = true;
        ProtectControlGroups = true;
        ProtectHome = true;
        ProtectKernelLogs = true;
        ProtectKernelModules = true;
        ProtectKernelTunables = true;
        ProtectProc = "invisible";
        ProtectSystem = "strict";
        ProcSubset = "pid";
        RestrictAddressFamilies = [
          "AF_INET"
          "AF_INET6"
          "AF_NETLINK"
          "AF_UNIX"
        ];
        RestrictNamespaces = true;
        RestrictRealtime = true;
        RestrictSUIDSGID = true;
        LockPersonality = true;
        MemoryDenyWriteExecute = true;
        RemoveIPC = true;
        SystemCallArchitectures = "native";
        SystemCallFilter = [
          "@system-service"
          "~@privileged"
          "~@resources"
        ];
      };
    };

    networking.firewall.allowedTCPPorts =
      lib.optional cfg.openFirewall cfg.port ++ lib.optionals cfg.nginx.enable [ 80 443 ];

    services.nginx = lib.mkIf cfg.nginx.enable {
      enable = true;
      virtualHosts.${cfg.nginx.serverName} = {
        inherit (cfg.nginx) enableACME forceSSL;
        locations."/" = {
          proxyPass = "http://127.0.0.1:${toString cfg.port}";
          proxyWebsockets = true;
        };
      };
    };
  };
}
