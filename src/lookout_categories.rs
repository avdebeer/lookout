// Rules are local inbox views. They never change the server's labels or move mail.
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
struct InboxRule {
    name: String,
    kind: RuleKind,
    value: String,
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
enum RuleKind {
    Team,
    Calendar,
    Newsletters,
    Other,
    Sender,
    Domain,
    Subject,
    Preview,
    Attachment,
}

fn default_rules() -> Vec<InboxRule> {
    use RuleKind::*;
    [
        ("Team", Team),
        ("Calendar", Calendar),
        ("Newsletters", Newsletters),
        ("Other", Other),
    ]
    .map(|(name, kind)| InboxRule {
        name: name.into(),
        kind,
        value: String::new(),
    })
    .to_vec()
}

struct InboxFields<'a> {
    sender: &'a str,
    subject: &'a str,
    preview: &'a str,
    attachment: bool,
    original: &'a str,
}

impl InboxRule {
    fn matches(&self, m: &InboxFields<'_>) -> bool {
        use RuleKind::*;
        let contains = |s: &str| {
            !self.value.is_empty() && s.to_lowercase().contains(&self.value.to_lowercase())
        };
        match self.kind {
            Team => m.original == "Team",
            Calendar => m.original == "Calendar",
            Newsletters => m.original == "Newsletters",
            Other => m.original == "Other",
            Sender => contains(m.sender),
            Subject => contains(m.subject),
            Preview => contains(m.preview),
            Domain => m
                .sender
                .rsplit_once('@')
                .is_some_and(|(_, d)| !d.is_empty() && d.eq_ignore_ascii_case(&self.value)),
            Attachment => m.attachment,
        }
    }
}

fn edit_rules(rules: &mut Vec<InboxRule>, v: &V) -> Result<()> {
    let action = field(v, "action")?;
    let index = match action {
        "add" => {
            ensure!(rules.len() < 100, "Limit of 100 categories reached");
            None
        }
        "delete" | "edit" => {
            let old: InboxRule = serde_json::from_value(v["old"].clone())?;
            let i = rules
                .iter()
                .position(|r| r == &old)
                .context("Category changed. Reopen the manager.")?;
            if action == "delete" {
                rules.remove(i);
                return Ok(());
            }
            Some(i)
        }
        _ => anyhow::bail!("Unknown category action"),
    };
    let mut rule: InboxRule = serde_json::from_value(v["rule"].clone())?;
    rule.name = rule.name.trim().to_owned();
    ensure!(
        (1..=48).contains(&rule.name.chars().count()) && !rule.name.chars().any(char::is_control),
        "Choose a category name of 1–48 characters"
    );
    ensure!(
        !rules
            .iter()
            .enumerate()
            .any(|(i, r)| Some(i) != index && r.name.to_lowercase() == rule.name.to_lowercase()),
        "Category already exists"
    );
    use RuleKind::*;
    match rule.kind {
        Subject | Sender | Domain | Preview => {
            rule.value = rule.value.trim().to_owned();
            ensure!(
                (1..=160).contains(&rule.value.chars().count())
                    && !rule.value.chars().any(char::is_control),
                "Enter 1–160 characters to match"
            );
            if rule.kind == Domain {
                ensure!(
                    !rule.value.contains(['@', '/']) && !rule.value.contains(char::is_whitespace),
                    "Enter a domain such as example.org"
                );
            }
        }
        _ => rule.value.clear(),
    }
    if let Some(i) = index {
        rules[i] = rule
    } else {
        rules.push(rule)
    }
    Ok(())
}

#[cfg(test)]
mod category_tests {
    use super::*;
    #[test]
    fn changes_are_checked_and_persisted() {
        let mut d: Registry =
            serde_json::from_value(json!({"profiles":[],"labels":[],"assignments":{}})).unwrap();
        let rules = &mut d.categories;
        assert_eq!(rules.len(), 4);
        let add =
            json!({"action":"add","rule":{"name":"Invoices","kind":"subject","value":" Invoice "}});
        edit_rules(rules, &add).unwrap();
        assert!(edit_rules(rules, &add).is_err());
        let edit = json!({"action":"edit","old":rules[4],"rule":{"name":"Client","kind":"domain","value":"example.org"}});
        edit_rules(rules, &edit).unwrap();
        assert!(edit_rules(rules, &edit).is_err());
        assert!(
            edit_rules(
                rules,
                &json!({"action":"add","rule":{"name":"test","kind":"sender","value":" "}})
            )
            .is_err()
        );
        let del = json!({"action":"delete","old":rules[4]});
        edit_rules(rules, &del).unwrap();
        rules.clear();
        assert!(
            serde_json::from_value::<Registry>(json!(d))
                .unwrap()
                .categories
                .is_empty()
        );
    }
    #[test]
    fn matches_fields_and_preserves_original_groups() {
        let m = InboxFields {
            sender: "Ada@Example.org",
            subject: "INVOICE 5",
            preview: "Due today",
            attachment: true,
            original: "Calendar",
        };
        assert_eq!(default_rules().iter().filter(|r| r.matches(&m)).count(), 1);
        use RuleKind::*;
        for (kind, value, want) in [
            (Domain, "example.org", true),
            (Domain, "ample.org", false),
            (Sender, "ada", true),
            (Preview, "today", true),
            (Subject, "invoice", true),
            (Subject, "due", false),
            (Attachment, "", true),
            (Other, "", false),
        ] {
            assert_eq!(
                InboxRule {
                    name: "Test".into(),
                    kind,
                    value: value.into()
                }
                .matches(&m),
                want
            );
        }
    }
}
