//! A Plex Home member is a source selection, not a change of the local Cinlum user.
//! Keep pending authorization in memory until the member and server list are verified.
use super::*;
use sha2::{Digest, Sha256};

#[derive(uniffi::Object)]
pub struct PlexLink {
    storage: std::sync::Weak<Storage>,
    local_profile: String,
    owner: UserProfile,
    account_token: String,
    members: Vec<UserProfile>,
}

#[uniffi::export]
impl PlexLink {
    pub fn account_name(&self) -> String {
        self.owner.name.clone()
    }
    pub fn profiles(&self) -> Vec<UserProfile> {
        self.members.clone()
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl CinlumEngine {
    pub async fn poll_plex_link(&self, pin_id: i64) -> Result<Option<Arc<PlexLink>>> {
        let local = self.storage.active_profile()?;
        let Some(token) = self.plex.poll_pin(pin_id).await? else {
            return Ok(None);
        };
        self.prepare_plex_link(local.id, token).await.map(Some)
    }

    pub fn linked_plex_accounts(&self) -> Result<Vec<LinkedPlexAccount>> {
        self.storage
            .linked_plex_accounts(&self.storage.active_profile()?.id)
    }

    pub async fn edit_plex_link(&self, owner_id: String) -> Result<Arc<PlexLink>> {
        let local = self.storage.active_profile()?;
        let token = self.storage.link_account_token(&local.id, &owner_id)?;
        let link = self.prepare_plex_link(local.id, token).await?;
        if link.owner.id != owner_id {
            return Err(CinlumError::Auth {
                message: "Plex account changed. Please sign in again.".into(),
            });
        }
        Ok(link)
    }

    pub async fn select_plex_member(
        &self,
        link: Arc<PlexLink>,
        member_id: String,
        pin: Option<String>,
    ) -> Result<()> {
        let _guard = self.profile_switch.lock().await;
        if !link.storage.ptr_eq(&Arc::downgrade(&self.storage))
            || self.storage.active_profile()?.id != link.local_profile
        {
            return Err(CinlumError::Auth {
                message: "Your session changed. Please reconnect.".into(),
            });
        }
        let member = link
            .members
            .iter()
            .find(|p| p.id == member_id)
            .ok_or_else(|| CinlumError::Auth {
                message: "Choose a profile from this Plex account.".into(),
            })?;
        let token = self
            .plex
            .switch_home_user(&link.account_token, &member.id, pin.as_deref())
            .await?;
        let identity = self.plex.account_identity(&token).await?;
        if identity.id != member.id {
            return Err(CinlumError::Auth {
                message: "Plex returned a different profile. Your libraries have not changed."
                    .into(),
            });
        }
        let mut servers = self
            .plex
            .discover_servers(&token, &link.local_profile)
            .await?;
        if servers.is_empty() {
            return Err(CinlumError::NotFound {
                message: "No servers were shared with this Plex profile. Choose another profile."
                    .into(),
            });
        }
        // Two accounts may both have access to the same machine. Scope local IDs by
        // account and member; keep the real machine identifier for Plex requests.
        let scope = Sha256::digest(format!("{}\0{}", link.owner.id, member.id));
        for server in &mut servers {
            server.id = format!(
                "plex-{}-{}",
                crate::encoding::hex_lower(&scope),
                server.machine_id
            );
            server.is_owned &= member.id == link.owner.id;
        }
        self.storage.commit_plex_link(
            &link.local_profile,
            &link.owner,
            &link.account_token,
            member,
            &token,
            &servers,
        )
    }
}

impl CinlumEngine {
    pub(super) async fn prepare_plex_link(
        &self,
        local_profile: String,
        account_token: String,
    ) -> Result<Arc<PlexLink>> {
        let owner = self.plex.account_identity(&account_token).await?;
        let members = self.plex.get_home_users(&account_token).await?;
        if members.is_empty() {
            return Err(CinlumError::Auth {
                message: "Plex returned no profiles. Please sign in again.".into(),
            });
        }
        Ok(Arc::new(PlexLink {
            storage: Arc::downgrade(&self.storage),
            local_profile,
            owner,
            account_token,
            members,
        }))
    }
}

impl CinlumEngine {
    pub(super) fn plex_session(&self, server: &ServerConnection) -> Result<Option<String>> {
        match self.storage.server_link(server)? {
            Some((_, _, token)) => Ok(Some(token)),
            None => Ok(None),
        }
    }
    pub(super) fn plex_owner(&self, server: &ServerConnection) -> Result<Option<(String, String)>> {
        match self.storage.server_link(server)? {
            Some((token, owner, _)) => Ok(Some((token, owner))),
            None => Ok(None),
        }
    }
}
