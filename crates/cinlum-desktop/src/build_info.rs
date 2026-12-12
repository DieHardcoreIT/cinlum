#[derive(serde::Serialize)]
struct BuildInfo {
    name: &'static str,
    version: &'static str,
    commit: &'static str,
    build: u32,
    channel: &'static str,
    os: &'static str,
    arch: &'static str,
}

/// Report identity without creating a GUI, profile directory, or network client.
pub fn print(json: bool) {
    let info = BuildInfo {
        name: "Cinlum",
        version: env!("CARGO_PKG_VERSION"),
        commit: option_env!("CINLUM_BUILD_COMMIT").unwrap_or("unknown"),
        build: option_env!("CINLUM_BUILD_NUMBER")
            .unwrap_or("1")
            .parse()
            .expect("build.rs validates the build number"),
        channel: option_env!("CINLUM_BUILD_CHANNEL").unwrap_or("development"),
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
    };
    if json {
        println!(
            "{}",
            serde_json::to_string(&info).expect("build identity is valid JSON")
        );
    } else {
        println!(
            "{} {} ({} build {}, {})",
            info.name, info.version, info.channel, info.build, info.commit
        );
    }
}
