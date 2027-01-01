// Native account management. Only the server's approval URL opens in a browser.
pub(super) struct Login {
    base: Url,
    poll: String,
    token: String,
    pub(super) approval: String,
}
impl Login {
    pub(super) fn start(base: Url) -> Result<Self> {
        let spec = require_json(remote(
            "POST",
            base.join("index.php/login/v2")?.as_str(),
            &[("Accept", "application/json")],
            &[],
        )?)?;
        Self::parse(base, spec)
    }
    fn parse(base: Url, spec: V) -> Result<Self> {
        let poll = Url::parse(field(&spec["poll"], "endpoint")?)?;
        let login = Url::parse(field(&spec, "login")?)?;
        ensure!(
            [&poll, &login].iter().all(|u| u.origin() == base.origin()
                && u.username().is_empty()
                && u.password().is_none())
                && poll.path().starts_with(base.path()),
            "Nextcloud returned a different server. Check the public HTTPS address."
        );
        Ok(Self {
            base,
            poll: poll.into(),
            approval: login.into(),
            token: field(&spec["poll"], "token")?.to_owned(),
        })
    }
    pub(super) fn poll(&self) -> Result<Option<Approved>> {
        self.poll_with(remote)
    }
    fn poll_with(
        &self,
        mut send: impl FnMut(&str, &str, &[(&str, &str)], &[u8]) -> Result<Reply>,
    ) -> Result<Option<Approved>> {
        let form = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("token", &self.token)
            .finish();
        let response = send(
            "POST",
            &self.poll,
            &[("Content-Type", "application/x-www-form-urlencoded")],
            form.as_bytes(),
        )?;
        if response.0 == 404 {
            return Ok(None);
        }
        let v = require_json(response)?;
        ensure!(
            crate::nextcloud::server(field(&v, "server")?).as_ref() == Some(&self.base),
            "The approved server differs from the Nextcloud address."
        );
        let auth = format!(
            "Basic {}",
            STANDARD.encode(format!(
                "{}:{}",
                field(&v, "loginName")?,
                field(&v, "appPassword")?
            ))
        );
        let profile = require_json(send(
            "GET",
            self.base
                .join("ocs/v2.php/cloud/user?format=json")?
                .as_str(),
            &[
                ("Authorization", &auth),
                ("OCS-APIRequest", "true"),
                ("Accept", "application/json"),
            ],
            &[],
        )?)?;
        let uid = field(&profile["ocs"]["data"], "id")?.to_owned();
        ensure!(!uid.is_empty(), "Nextcloud did not return a user ID.");
        Ok(Some(Approved {
            base: self.base.to_string(),
            auth,
            uid,
        }))
    }
}
pub(super) struct Approved {
    base: String,
    auth: String,
    uid: String,
}
impl Approved {
    pub(super) fn save(self, space: String, name: String) -> Result<()> {
        let id = format!("c10d{}", mail::new_account_id()?);
        let profile = Profile {
            name: account_name(&name),
            id: id.clone(),
            space,
            uid: self.uid,
            base: self.base,
        };
        let value = json!({"uid":profile.uid,"base":profile.base,"auth":self.auth}).to_string();
        crate::servers::store_password(&id, &value)
            .context("Unable to save the Nextcloud login. Check the system credential store.")?;
        if let Err(e) = change(|d| d.add_cloud(profile)) {
            crate::servers::forget_password(&id);
            return Err(e);
        }
        Ok(())
    }
}
impl Registry {
    fn add_cloud(&mut self, p: Profile) -> Result<()> {
        ensure!(
            !self
                .profiles
                .iter()
                .any(|a| a.uid == p.uid && a.base == p.base),
            "This Nextcloud account is already listed. Select its Space below."
        );
        self.profiles.push(p);
        Ok(())
    }
}
pub(super) fn profiles_for_settings() -> Result<Vec<Profile>> {
    data(|d| d.profiles.clone())
}
fn account_name(name: &str) -> String {
    name.trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(100)
        .collect()
}
pub(super) fn rename_profile(id: &str, name: &str) -> Result<()> {
    change(|d| {
        d.profiles
            .iter_mut()
            .find(|p| p.id == id)
            .context("Account removed")?
            .name = account_name(name);
        Ok(())
    })
}
pub(super) fn assign_profile(id: &str, space: &str) -> Result<()> {
    change(|d| {
        d.profiles
            .iter_mut()
            .find(|p| p.id == id)
            .context("Account removed")?
            .space = space.to_owned();
        Ok(())
    })?;
    *CONTACTS.write().unwrap() = None;
    Ok(())
}
pub(super) fn disconnect(id: &str) -> Result<bool> {
    ensure!(
        id.starts_with("c10d") && id.len() == 16 && mail::is_account_id(id),
        "Invalid profile"
    );
    let p =
        data(|d| d.profiles.iter().find(|p| p.id == id).cloned())?.context("Account removed")?;
    let secret = crate::servers::stored_password(id)
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str::<V>(&s).ok());
    change(|d| {
        d.profiles.retain(|a| a.id != id);
        Ok(())
    })?;
    *CONTACTS.write().unwrap() = None;
    crate::servers::forget_password(id);
    let Some(v) = secret.filter(|v| v["base"] == p.base && v["uid"] == p.uid) else {
        return Ok(false);
    };
    let Some(base) = crate::nextcloud::server(&p.base) else {
        return Ok(false);
    };
    Ok(remote(
        "DELETE",
        base.join("ocs/v2.php/core/apppassword")?.as_str(),
        &[
            ("Authorization", field(&v, "auth")?),
            ("OCS-APIRequest", "true"),
        ],
        &[],
    )
    .is_ok_and(|(code, _)| (200..300).contains(&code)))
}
#[cfg(test)]
mod native_tests {
    use super::*;
    #[test]
    fn existing_profiles_load_without_an_account_name() {
        let mut p: Profile = serde_json::from_value(
            json!({"id":"old","uid":"user","base":"https://cloud.example/","space":"work"}),
        )
        .unwrap();
        assert!(p.name.is_empty());
        p.name = account_name("  Work Cloud  ");
        let saved: Profile = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        assert_eq!(saved.name, "Work Cloud");
        assert_eq!(saved.uid, "user");
        assert_eq!(saved.space, "work");
    }
    #[test]
    fn login_rejects_foreign_endpoints() {
        let base = crate::nextcloud::server("https://cloud.example/sub").unwrap();
        for (login, poll, ok) in [
            (
                "https://cloud.example/sub/login",
                "https://cloud.example/sub/poll",
                true,
            ),
            (
                "https://other.example/",
                "https://cloud.example/sub/poll",
                false,
            ),
            (
                "https://cloud.example/sub/login",
                "https://cloud.example/poll",
                false,
            ),
        ] {
            assert_eq!(
                Login::parse(
                    base.clone(),
                    json!({"login":login,"poll":{"endpoint":poll,"token":"test"}})
                )
                .is_ok(),
                ok
            )
        }
    }
    #[test]
    fn approval_waits_then_resolves_the_nextcloud_uid() {
        let login = Login::parse(
            crate::nextcloud::server("https://cloud.example/sub").unwrap(),
            json!({"login":"https://cloud.example/sub/login","poll":{"endpoint":"https://cloud.example/sub/poll","token":"a+b"}})
        ).unwrap();
        assert!(
            login
                .poll_with(|_, _, _, _| Ok((404, vec![])))
                .unwrap()
                .is_none()
        );
        let approved = login.poll_with(|method,url,headers,body| {
            if method == "POST" {
                assert_eq!(url, "https://cloud.example/sub/poll");
                assert_eq!(body,b"token=a%2Bb");
                return Ok((200,json!({"server":"https://cloud.example/sub","loginName":"name","appPassword":"sample"}).to_string().into_bytes()))
            }
            assert_eq!(method,"GET");
            assert_eq!(url,"https://cloud.example/sub/ocs/v2.php/cloud/user?format=json");
            assert!(headers.contains(&("Authorization","Basic bmFtZTpzYW1wbGU=")));
            Ok((200,json!({"ocs":{"data":{"id":"uid-1"}}}).to_string().into_bytes()))
        }).unwrap().unwrap();
        assert_eq!(approved.uid, "uid-1");
        assert!(login.poll_with(|method,_,_,_| {
            assert_eq!(method,"POST");
            Ok((200,json!({"server":"https://other.example","loginName":"name","appPassword":"sample"}).to_string().into_bytes()))
        }).is_err());
    }
    #[test]
    fn different_users_and_servers_are_separate() {
        let mut d = Registry::default();
        for (user, host, ok) in [
            ("a", "one", true),
            ("b", "one", true),
            ("a", "two", true),
            ("a", "one", false),
        ] {
            let p = Profile {
                name: String::new(),
                id: host.into(),
                space: "work".into(),
                base: host.into(),
                uid: user.into(),
            };
            assert_eq!(d.add_cloud(p).is_ok(), ok);
        }
        assert_eq!(d.profiles.len(), 3)
    }
}
