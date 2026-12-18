use openxterm::sessions::{AuthMethod, X11ForwardingMode};
use openxterm::ssh_config::parse_ssh_config;

#[test]
fn maps_host_block_fields_onto_a_profile() {
    let config = "\
Host web
    HostName web.example.com
    User deploy
    Port 2222
    IdentityFile ~/.ssh/id_web
    ForwardAgent yes
    Compression yes
    ForwardX11 yes
";
    let profiles = parse_ssh_config(config, "fallback");
    assert_eq!(profiles.len(), 1);
    let web = &profiles[0];
    assert_eq!(web.name, "web");
    assert_eq!(web.host, "web.example.com");
    assert_eq!(web.username, "deploy");
    assert_eq!(web.port, 2222);
    assert_eq!(web.auth_method, AuthMethod::IdentityFile);
    assert!(web.identity_file.as_deref().unwrap().ends_with("id_web"));
    assert!(web.agent_forwarding);
    assert!(web.compression);
    assert_eq!(web.x11_forwarding, Some(X11ForwardingMode::Untrusted));
    // Every imported profile must be storable.
    assert!(web.validate().is_ok());
}

#[test]
fn falls_back_to_the_default_user_and_alias_host() {
    // No HostName -> host is the alias; no User -> the default login name.
    let profiles = parse_ssh_config("Host db\n", "alice");
    assert_eq!(profiles.len(), 1);
    assert_eq!(profiles[0].host, "db");
    assert_eq!(profiles[0].username, "alice");
    assert_eq!(profiles[0].port, 22);
    assert_eq!(profiles[0].auth_method, AuthMethod::Agent);

    // With no default user available either, the entry is dropped.
    assert!(parse_ssh_config("Host db\n", "").is_empty());
}

#[test]
fn skips_wildcard_hosts_and_match_blocks() {
    let config = "\
Host *
    User global

Match host anything
    User matched

Host real
    HostName real.example.com
    User realuser
";
    let profiles = parse_ssh_config(config, "fallback");
    let names: Vec<&str> = profiles.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, vec!["real"]);
    // The Match block's `User matched` must not leak onto `real`.
    assert_eq!(profiles[0].username, "realuser");
}

#[test]
fn honors_first_value_wins_and_key_equals_value_syntax() {
    let config = "\
Host h
HostName=first.example.com
HostName second.example.com
Port = 2200
";
    let profiles = parse_ssh_config(config, "u");
    assert_eq!(profiles.len(), 1);
    assert_eq!(profiles[0].host, "first.example.com");
    assert_eq!(profiles[0].port, 2200);
}

#[test]
fn parses_proxy_jump_into_a_jump_host() {
    let config = "\
Host behind
    HostName 10.0.0.5
    User inside
    ProxyJump ops@bastion.example.com:2022
";
    let profiles = parse_ssh_config(config, "fallback");
    let jump = profiles[0].jump_host.as_ref().expect("jump host");
    assert_eq!(jump.host, "bastion.example.com");
    assert_eq!(jump.username, "ops");
    assert_eq!(jump.port, 2022);
}

#[test]
fn ignores_comments_and_blank_lines() {
    let config = "\
# a comment
Host c   # trailing note
    HostName c.example.com  # inline
    User carol
";
    let profiles = parse_ssh_config(config, "fallback");
    assert_eq!(profiles.len(), 1);
    assert_eq!(profiles[0].name, "c");
    assert_eq!(profiles[0].host, "c.example.com");
    assert_eq!(profiles[0].username, "carol");
}
