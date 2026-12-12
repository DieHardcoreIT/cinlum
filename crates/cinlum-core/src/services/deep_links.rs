use crate::error::{CinlumError, Result};
use crate::models::{DeepLinkAction, MediaType};
use url::Url;

pub fn parse_deep_link(raw: &str) -> Result<DeepLinkAction> {
    let url = Url::parse(raw).map_err(|e| CinlumError::InvalidInput {
        message: format!("Invalid cinlum:// URL: {}", e),
    })?;
    if url.scheme() != "cinlum" {
        return Err(CinlumError::InvalidInput {
            message: format!("Unsupported scheme: {}", url.scheme()),
        });
    }

    let host = url.host_str().unwrap_or("");
    let params: std::collections::HashMap<String, String> = url
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    let profile = params.get("profile").cloned();

    match host {
        "open" | "" => Ok(DeepLinkAction::Open { profile }),
        "play" => {
            if let (Some(server_id), Some(item_id)) = (params.get("server"), params.get("id")) {
                Ok(DeepLinkAction::PlayItem {
                    server_id: server_id.clone(),
                    item_id: item_id.clone(),
                    profile,
                })
            } else {
                let media_type = match params.get("type").map(|s| s.as_str()) {
                    Some("show") => MediaType::Show,
                    _ => MediaType::Movie,
                };
                let mode = params
                    .get("mode")
                    .cloned()
                    .unwrap_or_else(|| "next".to_string());
                Ok(DeepLinkAction::PlayByExternalId {
                    media_type,
                    tmdb: params.get("tmdb").cloned(),
                    tvdb: params.get("tvdb").cloned(),
                    imdb: params.get("imdb").cloned(),
                    plex: params.get("plex").cloned(),
                    mode,
                    profile,
                })
            }
        }
        "live" => {
            let channel =
                params
                    .get("channel")
                    .cloned()
                    .ok_or_else(|| CinlumError::InvalidInput {
                        message: "Missing channel parameter".into(),
                    })?;
            let start = params
                .get("start")
                .cloned()
                .unwrap_or_else(|| "live".to_string());
            Ok(DeepLinkAction::TuneLiveChannel {
                channel,
                server_id: params.get("server").cloned(),
                start,
                profile,
            })
        }
        other => Err(CinlumError::InvalidInput {
            message: format!("Unknown cinlum:// host '{}'", other),
        }),
    }
}

pub fn build_item_link(server_id: &str, item_id: &str, profile: Option<&str>) -> String {
    let mut url = format!("cinlum://play?server={}&id={}", server_id, item_id);
    if let Some(p) = profile {
        url.push_str(&format!(
            "&profile={}",
            crate::clients::plex::urlencoding(p)
        ));
    }
    url
}

pub fn build_profile_link(profile_name: &str) -> String {
    format!(
        "cinlum://open?profile={}",
        crate::clients::plex::urlencoding(profile_name)
    )
}
