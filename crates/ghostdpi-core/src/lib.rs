pub mod config;
pub mod diagnostics;
pub mod dns_catalog;
pub mod i18n;
pub mod presets;
pub mod probe;
pub mod service;
pub mod speedtest;
pub mod updater;

pub const APP_NAME: &str = "GhostDPI";
pub const APP_VERSION: &str = "2.1.0";
pub const OWNER: &str = "Artapa";
pub const SERVICE_NAME: &str = "GhostDPI";
pub const ENGINE_EXE: &str = "ghostdpi-engine.exe";
pub const UPDATE_REPO: &str = "artapa-labs/GhostDPI";
pub const CDN_BENCH_HOST: &str = "www.akamai.com";

/// Commonly blocked hosts measured silently during auto-tuning; never printed by name in public UI.
pub const DEFAULT_PROBE_HOSTS: &[&str] = &[
    "discord.com",
    "gateway.discord.gg",
    "cdn.discordapp.com",
    "www.roblox.com",
    "tr.rbxcdn.com",
];

/// Neutral reference hosts separating "no internet" from "ISP block".
pub const CONTROL_HOSTS: &[&str] = &["www.cloudflare.com", "www.google.com"];
