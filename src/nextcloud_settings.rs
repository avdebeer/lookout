// Included in settings_window.rs so Accounts shares the existing focus order and editor.
#[derive(Default)]
struct CloudForm {
    renaming: Option<String>,
    target: Option<String>,
    status: String,
    approval: Option<String>,
    confirm: Option<String>,
    generation: u64,
    waiting: bool,
    saving: bool,
}

impl SettingsWindow {
    fn edit_cloud_name(&mut self, id: Option<String>, name: String, cx: &mut Context<Self>) {
        self.cloud.renaming = id;
        self.cloud.confirm = None;
        self.cloud.status.clear();
        self.cloud_name.update(cx, |input, cx| {
            input.set_label("Account Name");
            input.set(name, usize::MAX, cx);
        });
        self.pending_focus = Some(self.cloud_name.read(cx).focus_handle(cx));
        cx.notify();
    }

    fn save_cloud_name(&mut self, cx: &mut Context<Self>) {
        let Some(id) = &self.cloud.renaming else {
            return;
        };
        match cloud_bridge::rename_profile(id, &self.cloud_name.read(cx).text()) {
            Ok(()) => self.cancel_cloud(cx),
            Err(e) => {
                self.cloud.status = e.to_string();
                cx.notify();
            }
        }
    }

    fn cloud_name_field(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let focus = self.cloud_name.read(cx).focus_handle(cx);
        div()
            .flex()
            .flex_col()
            .gap(dp(5.))
            .child("Account Name")
            .child(
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .h(dp(36.))
                    .px(dp(10.))
                    .rounded(dp(7.))
                    .bg(t.hover)
                    .border_1()
                    .border_color(t.border)
                    .child(div().w_full().child(self.cloud_name.clone()))
                    .child(self.stops.reveal_for(&focus, 9., t)),
            )
    }

    fn add_cloud_account(&mut self, cx: &mut Context<Self>) {
        if self.cloud.saving || self.cloud.waiting {
            return;
        }
        self.edit_cloud_name(None, String::new(), cx);
        self.cloud.target = Some(self.owner.read(cx).settings.active_space_id().to_owned());
        self.cloud.status.clear();
        self.cloud.confirm = None;
        let default = std::env::var("LOOKOUT_NEXTCLOUD_URL").unwrap_or_default();
        self.cloud_url.update(cx, |input, cx| {
            input.set_label("Nextcloud server");
            let end = default.len();
            input.set(default, end, cx);
        });
        self.pending_focus = Some(self.cloud_url.read(cx).focus_handle(cx));
        cx.notify();
    }

    fn cancel_cloud(&mut self, cx: &mut Context<Self>) {
        self.cloud = CloudForm {
            generation: self.cloud.generation + 1,
            ..Default::default()
        };
        self.pending_focus = Some(self.stops.handle("cloud-accounts", cx));
        cx.notify();
    }

    fn start_cloud_login(&mut self, cx: &mut Context<Self>) {
        let Some(space) = self.cloud.target.clone() else {
            return;
        };
        if self.cloud.waiting || self.cloud.saving {
            return;
        }
        let Some(base) = crate::nextcloud::server(self.cloud_url.read(cx).text().trim()) else {
            self.cloud.status =
                "Enter the HTTPS server address, for example https://cloud.example.com".into();
            cx.notify();
            return;
        };
        let name = self.cloud_name.read(cx).text().to_string();
        self.cloud.generation += 1;
        let generation = self.cloud.generation;
        self.cloud.waiting = true;
        self.cloud.status = "Contacting Nextcloud…".into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result: anyhow::Result<()> = async {
                let login = cx
                    .background_spawn(async move { cloud_bridge::Login::start(base) })
                    .await?;
                let active = this.update(cx, |this, cx| {
                    if this.cloud.generation != generation {
                        return false;
                    }
                    this.cloud.status =
                        "Approve access in your browser, then return to Lookout Mail.".into();
                    this.cloud.approval = Some(login.approval.clone());
                    cx.open_url(&login.approval);
                    cx.notify();
                    true
                })?;
                if !active {
                    return Ok(());
                }
                let login = std::sync::Arc::new(login);
                let start = Instant::now();
                while start.elapsed() < Duration::from_secs(300) {
                    cx.background_executor().timer(Duration::from_secs(2)).await;
                    if !this.update(cx, |this, _| this.cloud.generation == generation)? {
                        return Ok(());
                    }
                    let attempt = login.clone();
                    let Some(approved) = cx.background_spawn(async move { attempt.poll() }).await?
                    else {
                        continue;
                    };
                    let active = this.update(cx, |this, cx| {
                        if this.cloud.generation != generation {
                            return false;
                        }
                        let settings = &this.owner.read(cx).settings;
                        if !(space.is_empty() && settings.spaces.is_empty()
                            || settings.spaces.iter().any(|s| s.id == space))
                        {
                            this.cloud.waiting = false;
                            this.cloud.approval = None;
                            this.cloud.target = Some(settings.active_space_id().to_owned());
                            this.cloud.status =
                                "The Space changed. Choose a Space and sign in again.".into();
                            cx.notify();
                            return false;
                        }
                        this.cloud.waiting = false;
                        this.cloud.saving = true;
                        this.cloud.approval = None;
                        this.cloud.status = "Saving account…".into();
                        cx.notify();
                        true
                    })?;
                    if !active {
                        return Ok(());
                    }
                    return cx
                        .background_spawn(async move { approved.save(space, name) })
                        .await;
                }
                anyhow::bail!("Sign-in expired. Select Sign in to try again.")
            }
            .await;
            this.update(cx, |this, cx| {
                if this.cloud.generation != generation {
                    return;
                }
                this.cloud.waiting = false;
                this.cloud.saving = false;
                this.cloud.approval = None;
                this.cloud.status = match result {
                    Ok(()) => {
                        this.cloud.target = None;
                        "Nextcloud account added.".into()
                    }
                    Err(e) => e.to_string(),
                };
                cx.notify()
            })
            .ok();
        })
        .detach();
    }

    fn remove_cloud(&mut self, id: String, cx: &mut Context<Self>) {
        if self.cloud.saving || self.cloud.waiting {
            return;
        }
        if self.cloud.confirm.as_ref() != Some(&id) {
            self.cloud.confirm = Some(id);
            self.cloud.status =
                "Disconnect this account from Lookout Mail? Files on the server will be kept."
                    .into();
            cx.notify();
            return;
        }
        self.cloud.confirm = None;
        self.cloud.saving = true;
        self.cloud.status = "Disconnecting…".into();
        cx.notify();
        cx.spawn(async move |this,cx|{
            let result=cx.background_spawn(async move{cloud_bridge::disconnect(&id)}).await;
            this.update(cx,|this,cx|{
                this.cloud.saving=false;
                this.cloud.status=match result {
                    Ok(true)=>"Account disconnected.".into(),
                    Ok(false)=>"Removed locally. Revoke the app password under Nextcloud personal security settings.".into(),
                    Err(e)=>e.to_string()
                };
                cx.notify();
            }).ok();
        }).detach();
    }

    fn cloud_spaces(
        &self,
        t: &Theme,
        profile: Option<&str>,
        current: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let spaces = self.owner.read(cx).settings.spaces.clone();
        if spaces.is_empty() && current.is_empty() {
            return div()
                .text_color(t.text2)
                .child("Default · Create workspaces under Settings → Spaces.")
                .into_any_element();
        }
        let mut choices = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(dp(5.))
            .child("Space");
        if !spaces.iter().any(|s| s.id == current) {
            choices = choices.child(div().text_color(t.rose).child("Unassigned"));
        }
        let options = if spaces.is_empty() {
            vec![(String::new(), String::from("Default"))]
        } else {
            spaces.into_iter().map(|s| (s.id, s.name)).collect()
        };
        for (id, name) in options {
            let account = profile.map(str::to_owned);
            let key = SharedString::from(format!("cloud-space-{}-{id}", profile.unwrap_or("new")));
            let active = current == id;
            let label = if active { format!("✓ {name}") } else { name };
            choices = choices.child(
                div()
                    .id(key.clone())
                    .a11y_button(label.clone())
                    .stop(self.stops.get(key, cx), t)
                    .cursor_pointer()
                    .rounded(dp(6.))
                    .px(dp(9.))
                    .py(dp(5.))
                    .max_w(dp(self.room.max(120.)))
                    .when(active, |d| d.bg(t.selected).text_color(t.accent_text))
                    .hover(|d| d.bg(t.hover))
                    .child(div().truncate().child(label))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if active || this.cloud.saving || this.cloud.waiting {
                            return;
                        }
                        this.cloud.confirm = None;
                        if let Some(account) = &account {
                            this.cloud.status = match cloud_bridge::assign_profile(account, &id) {
                                Ok(()) => {
                                    "Space updated. Reopen any active Nextcloud workspace.".into()
                                }
                                Err(e) => e.to_string(),
                            }
                        } else {
                            this.cloud.target = Some(id.clone());
                        }
                        cx.notify();
                    })),
            );
        }
        choices.into_any_element()
    }

    fn cloud_accounts(&mut self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let mut rows = Vec::new();
        let busy = self.cloud.waiting || self.cloud.saving;
        let mut top = div().flex().flex_col().gap(dp(9.)).p(dp(14.)).w_full();
        if let Some(target) = self.cloud.target.clone() {
            top = top.child("Nextcloud server");
            if !busy {
                let focus = self.cloud_url.read(cx).focus_handle(cx);
                top = top
                    .child(
                        div()
                            .relative()
                            .flex()
                            .items_center()
                            .h(dp(36.))
                            .px(dp(10.))
                            .rounded(dp(7.))
                            .bg(t.hover)
                            .border_1()
                            .border_color(t.border)
                            .child(div().w_full().child(self.cloud_url.clone()))
                            .child(self.stops.reveal_for(&focus, 9., t)),
                    )
                    .child(self.cloud_name_field(t, cx))
                    .child(self.cloud_spaces(t, None, &target, cx));
            } else {
                top = top.child(self.cloud_url.read(cx).text())
            }
            let mut actions = div().flex().flex_wrap().gap(dp(8.));
            if !busy {
                actions = actions.child(
                    button(t, ButtonKind::Primary, "Sign in", None)
                        .id("cloud-signin")
                        .a11y_button("Sign in")
                        .stop(self.stops.get("cloud-signin", cx), t)
                        .press_soft()
                        .on_click(cx.listener(|this, _, _, cx| this.start_cloud_login(cx))),
                );
            }
            if let Some(url) = self.cloud.approval.clone() {
                actions = actions.child(
                    button(t, ButtonKind::Secondary, "Open browser", None)
                        .id("cloud-browser")
                        .a11y_button("Open browser")
                        .stop(self.stops.get("cloud-browser", cx), t)
                        .on_click(move |_, _, cx| cx.open_url(&url)),
                );
            }
            if !self.cloud.saving {
                actions = actions.child(
                    button(t, ButtonKind::Secondary, "Cancel", None)
                        .id("cloud-cancel")
                        .a11y_button("Cancel")
                        .stop(self.stops.get("cloud-cancel", cx), t)
                        .press_soft()
                        .on_click(cx.listener(|this, _, _, cx| this.cancel_cloud(cx))),
                );
            }
            top = top.child(actions);
        } else if !busy {
            top = top.child(
                div().flex().child(
                    button(t, ButtonKind::Secondary, "Nextcloud Account", None)
                        .id("cloud-accounts")
                        .a11y_button("Nextcloud Account")
                        .stop(self.stops.get("cloud-accounts", cx), t)
                        .press_soft()
                        .child(icon("plus", 15., t.text2))
                        .on_click(cx.listener(|this, _, _, cx| this.add_cloud_account(cx))),
                ),
            );
        }
        if !self.cloud.status.is_empty() {
            top = top.child(div().text_color(t.text2).child(self.cloud.status.clone()))
        }
        if self.cloud.renaming.is_none() {
            rows.push(top.into_any_element());
        }
        match cloud_bridge::profiles_for_settings() {
            Ok(profiles) => {
                for (i, p) in profiles.into_iter().enumerate() {
                    let confirm = self.cloud.confirm.as_deref() == Some(&p.id);
                    let name = if confirm {
                        "Confirm disconnect"
                    } else {
                        "Disconnect"
                    };
                    let mut row = div()
                        .flex()
                        .flex_col()
                        .gap(dp(6.))
                        .p(dp(14.))
                        .when(!p.name.is_empty(), |d| {
                            d.child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(p.name.clone()),
                            )
                        })
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .truncate()
                                .child(p.uid),
                        )
                        .child(div().text_color(t.text2).truncate().child(p.base))
                        .child(self.cloud_spaces(t, Some(&p.id), &p.space, cx));
                    let mut controls = div().flex().flex_wrap().gap(dp(6.));
                    if self.cloud.renaming.as_ref() == Some(&p.id) {
                        row = row
                            .child(self.cloud_name_field(t, cx))
                            .child(self.cloud.status.clone());
                        controls = controls
                            .child(
                                button(t, ButtonKind::Primary, "Save", None)
                                    .id("cloud-save-name")
                                    .a11y_button("Save Account Name")
                                    .stop(self.stops.get("cloud-save-name", cx), t)
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.save_cloud_name(cx)),
                                    ),
                            )
                            .child(
                                button(t, ButtonKind::Secondary, "Cancel", None)
                                    .id("cloud-cancel-name")
                                    .a11y_button("Cancel")
                                    .stop(self.stops.get("cloud-cancel-name", cx), t)
                                    .on_click(cx.listener(|this, _, _, cx| this.cancel_cloud(cx))),
                            );
                    } else if !busy && self.cloud.target.is_none() && self.cloud.renaming.is_none()
                    {
                        if !confirm {
                            let account = p.id.clone();
                            let old = p.name.clone();
                            controls = controls.child(
                                button(t, ButtonKind::Secondary, "Edit Account Name", None)
                                    .id(("cloud-edit-name", i))
                                    .a11y_button("Edit Account Name")
                                    .stop(self.stops.get(("cloud-edit-name", i), cx), t)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.edit_cloud_name(Some(account.clone()), old.clone(), cx)
                                    })),
                            );
                        }
                        let id = p.id;
                        controls = controls.child(
                            button(t, ButtonKind::Secondary, name, None)
                                .id(("cloud-remove", i))
                                .a11y_button(name)
                                .stop(self.stops.get(("cloud-remove", i), cx), t)
                                .press_soft()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.remove_cloud(id.clone(), cx)
                                })),
                        );
                        if confirm {
                            controls = controls.child(
                                button(t, ButtonKind::Secondary, "Cancel", None)
                                    .id("cloud-keep")
                                    .a11y_button("Cancel")
                                    .stop(self.stops.get("cloud-keep", cx), t)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.cloud.confirm = None;
                                        this.cloud.status.clear();
                                        cx.notify()
                                    })),
                            );
                        }
                        row = row.child(controls);
                    }
                    rows.push(row.into_any_element());
                }
            }
            Err(e) => rows.push(note_row(t, "Nextcloud", &e.to_string())),
        }
        group(t, Some("Nextcloud"), rows)
    }
}
