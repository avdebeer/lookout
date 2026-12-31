//! Optional local desktop sync and web handoff. No credentials or background connections.
use std::path::PathBuf;
use url::Url;

pub(crate) fn server(value: &str) -> Option<Url> {
    let mut url = Url::parse(value).ok()?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return None;
    }
    url.path_segments_mut().ok()?.pop_if_empty().push("");
    Some(url)
}
pub fn files() -> Option<Url> {
    server(&std::env::var("LOOKOUT_NEXTCLOUD_URL").ok()?)?
        .join("index.php/apps/files/")
        .ok()
}
pub fn initial_destination() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("LOOKOUT_NEXTCLOUD_FOLDER")?);
    if !dir.is_absolute() || !dir.is_dir() {
        return None;
    }
    dir.canonicalize().ok()
}
/// Build endpoints only. Future login and sharing must be initiated by the user.
#[allow(dead_code)]
pub struct Endpoints {
    pub login: Url,
    pub dav: Url,
    pub shares: Url,
}
#[allow(dead_code)]
impl Endpoints {
    pub fn new(base: &str, uid: &str) -> Option<Self> {
        if uid.trim().is_empty() || matches!(uid, "." | "..") || uid.contains(['/', '\\']) {
            return None;
        }
        let base = server(base)?;
        let mut dav = base.join("remote.php/dav/files/").ok()?;
        dav.path_segments_mut()
            .ok()?
            .pop_if_empty()
            .push(uid)
            .push("");
        Some(Self {
            login: base.join("index.php/login/v2").ok()?,
            dav,
            shares: base
                .join("ocs/v2.php/apps/files_sharing/api/v1/shares")
                .ok()?,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn subdirectory_and_encoding() {
        let e = Endpoints::new("https://host.test/cloud", "André A").unwrap();
        assert_eq!(e.dav.path(), "/cloud/remote.php/dav/files/Andr%C3%A9%20A/");
        assert_eq!(e.login.path(), "/cloud/index.php/login/v2");
        assert_eq!(
            e.shares.path(),
            "/cloud/ocs/v2.php/apps/files_sharing/api/v1/shares"
        );
    }
    #[test]
    fn rejects_insecure_or_ambiguous_values() {
        for value in [
            "http://host.test",
            "https://user@host.test",
            "https://host.test/?key=x",
            "file:///tmp",
        ] {
            assert!(server(value).is_none());
        }
        for uid in ["..", "a/b", "", "a\\b"] {
            assert!(Endpoints::new("https://host.test/", uid).is_none());
        }
    }
}
