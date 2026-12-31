//! Keep the shared engine's Message-ID validation and encoding, using our own OS scheme.
pub use nimbra_core::links::Link;
const SCHEME: &str = "lookout-mail";

fn tail(link: &str) -> Option<&str> {
    let (scheme, suffix) = link.trim().split_once(':')?;
    scheme.eq_ignore_ascii_case(SCHEME).then_some(suffix)
}
pub fn is_link(link: &str) -> bool {
    tail(link).is_some()
}
pub fn parse(link: &str) -> Option<Link> {
    let suffix = tail(link)?;
    if suffix.len() > nimbra_core::links::LINK_MOST {
        return None;
    }
    nimbra_core::links::parse(&format!("nimbra:{suffix}"))
}
pub fn message_link(id: &str) -> Option<String> {
    let url = nimbra_core::links::message_link(id)?;
    Some(format!("{SCHEME}:{}", url.strip_prefix("nimbra:")?))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn own_scheme_round_trip() {
        let id = "<invoice+3@company.test>";
        let url = message_link(id).unwrap();
        assert_eq!(parse(&url), Some(Link::Message(id.into())));
        assert!(parse("nimbra://message/1@test").is_none());
        assert!(parse("lookout-mail://delete/1@test").is_none());
    }
}
