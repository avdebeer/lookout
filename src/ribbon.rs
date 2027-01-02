use super::*;
use settings_window::Tab;

#[derive(Default)]
pub(super) struct Ribbon {
    tab: usize,
    collapsed: bool,
    page: usize,
}

const CELL: f32 = 72.;
const TABS: [&str; 4] = ["Home", "File", "View", "Help"];

#[derive(Clone, Copy)]
enum Command {
    Settings(Tab),
    Shortcut(&'static str),
    Compose(ComposeKind),
    Delete,
    Archive,
    Junk,
    Move,
    Read,
    Labels,
    Star,
    Snooze,
    Print,
    Undo,
    Summary,
    Workspace,
    Sidebar,
    List,
    Reload,
}

impl Nimbra {
    fn ribbon_run(&mut self, cmd: Command, w: &mut Window, cx: &mut Context<Self>) {
        use Command::*;
        match cmd {
            Settings(tab) => self.open_settings_on(Some(tab), None, cx),
            Shortcut(id) => w.dispatch_action(
                (crate::shortcuts::find(id)
                    .expect("registered ribbon command")
                    .action)(),
                cx,
            ),
            Compose(kind) => self.open_compose(kind, cx),
            Delete => self.trash(cx),
            Archive => self.mark_done(cx),
            Junk => self.report_spam(cx),
            Move => self.open_palette(palette::PaletteMode::Move, cx),
            Read => self.toggle_unread(cx),
            Labels => self.manage_lookout("labels", cx),
            Star => self.toggle_star(cx),
            Snooze => self.open_snooze(None, w, cx),
            Print => self.print_selected(crate::print::Scope::Conversation, cx),
            Undo => self.undo(cx),
            Summary if self.work.current.is_some() => {
                if let Some(view) = self.summary_view() {
                    view.call("summarise", &[]);
                }
            }
            Summary => self.manage_lookout("global:summary", cx),
            Workspace => self.cloud_workspace(self.menu_state().open.then_some(0), vec![], cx),
            Sidebar => self.toggle_sidebar(cx),
            List => self.toggle_list(cx),
            Reload => self.reload(cx),
        }
    }

    fn select_workspace(&mut self, app: bool, key: &str, w: &mut Window, cx: &mut Context<Self>) {
        if self.window_covered() {
            return;
        }
        if app {
            self.work.current = Some(key.to_owned())
        } else {
            self.work.current = None;
            self.switch_space(key, cx);
            w.focus(&self.focus, cx);
        }
        cx.notify()
    }

    fn workspace_tabs(&self, t: &Theme, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let mut strip = div()
            .flex()
            .flex_none()
            .items_center()
            .h(dp(34.))
            .w_full()
            .px(dp(6.))
            .bg(t.sidebar)
            .border_b_1()
            .border_color(t.border);
        let apps = [
            ("calendar", "Calendar", "global:calendar"),
            ("circle-check", "Tasks and notes", "global:tasks"),
            ("users", "Contacts", "global:contacts"),
            ("send", "Chat", "global:talk"),
            ("folder", "Files", "global:files"),
            ("search", "Unified search", "global:search"),
        ];
        for (glyph, title, route) in apps {
            let on = self.work.current.as_deref() == Some(route);
            strip = strip.child(
                div()
                    .id(route)
                    .debug_selector(move || route.into())
                    .role(gpui::Role::Button)
                    .aria_label(title)
                    .labelled_tip(t.dark, title, "")
                    .flex_none()
                    .cursor_pointer()
                    .p(dp(if width < 520. { 3. } else { 6. }))
                    .rounded(dp(4.))
                    .hover(|d| d.bg(t.hover))
                    .when(on, |d| d.bg(t.surface))
                    .child(icon(glyph, 16., if on { t.accent_text } else { t.text2 }))
                    .on_click(cx.listener(move |n, _, _, cx| {
                        if !n.window_covered() {
                            n.manage_lookout(route, cx)
                        }
                    })),
            );
        }

        let mut tabs = div()
            .id("workspace-strip")
            .flex_1()
            .min_w(dp(0.))
            .flex()
            .items_center()
            .h_full()
            .overflow_x_scroll()
            .gap(dp(2.));
        let home = self
            .settings
            .spaces
            .first()
            .map(|s| s.id.clone())
            .unwrap_or_default();
        let active = self.settings.active_space_id();
        let mut items = vec![];
        for (i, space) in self.settings.spaces.iter().enumerate() {
            if i > 0 && self.work.hidden.contains(&space.id) && space.id != active {
                continue;
            }
            items.push((
                false,
                i,
                space.id.clone(),
                space.name.clone(),
                space
                    .color
                    .as_deref()
                    .and_then(crate::theme::hex_color)
                    .unwrap_or(t.accent_text),
            ));
        }
        if items.is_empty() {
            items.push((false, 0, String::new(), "Home".to_string(), t.accent_text))
        }
        for (i, tab) in self.work.tabs.iter().enumerate() {
            items.push((true, i, tab.route.clone(), tab.title.clone(), t.accent_text));
        }
        let selected = self.work.current.as_deref();
        let mut visible = items
            .iter()
            .position(|(app, _, key, _, _)| {
                if *app {
                    selected == Some(key.as_str())
                } else {
                    selected.is_none() && key == active
                }
            })
            .unwrap_or_default();
        let count = ((width - 240.) / 133.).floor().max(1.) as usize;
        let overflow = items.len() > count;
        let ids = items
            .iter()
            .map(|(app, _, key, _, _)| (*app, key.clone()))
            .collect::<Vec<_>>();
        if overflow {
            for (name, glyph, pos) in [
                (
                    "Previous tab",
                    "back",
                    (visible + items.len() - 1) % items.len(),
                ),
                ("Next tab", "next", (visible + 1) % items.len()),
            ] {
                let (app, key) = ids[pos].clone();
                strip = strip.child(
                    div()
                        .id(name)
                        .aria_label(name)
                        .cursor_pointer()
                        .p(dp(3.))
                        .hover(|d| d.bg(t.hover))
                        .child(icon(glyph, 14., t.text2))
                        .on_click(
                            cx.listener(move |n, _, w, cx| n.select_workspace(app, &key, w, cx)),
                        ),
                );
            }
        }
        visible = visible
            .saturating_sub(count / 2)
            .min(items.len().saturating_sub(count));
        for (app, i, key, title, color) in items.into_iter().skip(visible).take(count) {
            let on = if app {
                selected == Some(key.as_str())
            } else {
                selected.is_none() && key == active
            };
            let kind = if app { "app-tab" } else { "space-tab" };
            let open = key.clone();
            let mut cell = div()
                .id((kind, i))
                .debug_selector(move || format!("{kind}-{i}").into())
                .role(gpui::Role::Button)
                .aria_label(title.clone())
                .flex()
                .min_w(dp(0.))
                .items_center()
                .h_full()
                .px(dp(7.))
                .gap(dp(6.))
                .cursor_pointer()
                .hover(|d| d.bg(t.hover))
                .when(on, |d| d.bg(t.surface).border_b_2().border_color(color))
                .child(div().size(dp(7.)).flex_none().rounded_full().bg(color))
                .child(
                    div()
                        .min_w(dp(0.))
                        .max_w(dp(132.))
                        .truncate()
                        .child(title.clone()),
                )
                .on_click(cx.listener(move |n, _, w, cx| n.select_workspace(app, &open, w, cx)));
            if app || i > 0 {
                let home = home.clone();
                cell = cell.child(
                    div()
                        .id((if app { "close-app" } else { "close-space" }, i))
                        .debug_selector(move || format!("close-{kind}-{i}").into())
                        .role(gpui::Role::Button)
                        .aria_label(format!("Close {title}"))
                        .px(dp(5.))
                        .rounded(dp(4.))
                        .hover(|d| d.bg(t.hover))
                        .child("×")
                        .on_click(cx.listener(move |n, _, w, cx| {
                            cx.stop_propagation();
                            if n.window_covered() {
                                return;
                            }
                            if app {
                                n.work.tabs.retain(|tab| tab.route != key);
                                if n.work.current.as_ref() == Some(&key) {
                                    n.work.current = None;
                                    w.focus(&n.focus, cx)
                                }
                            } else {
                                n.work.hidden.insert(key.clone());
                                if n.settings.active_space_id() == key {
                                    let old = n.work.current.clone();
                                    n.switch_space(&home, cx);
                                    n.work.current = old;
                                }
                            }
                            cx.notify()
                        })),
                );
            }
            tabs = tabs.child(cell);
        }
        strip = strip.child(tabs);
        if !self.work.hidden.is_empty() {
            strip = strip.child(
                div()
                    .id("restore-spaces")
                    .debug_selector(|| "restore-spaces".into())
                    .aria_label("Reopen closed Spaces")
                    .labelled_tip(t.dark, "Reopen closed Spaces", "")
                    .cursor_pointer()
                    .p(dp(5.))
                    .child(icon("layers", 16., t.text2))
                    .on_click(cx.listener(|n, _, _, cx| {
                        n.work.hidden.clear();
                        cx.notify()
                    })),
            );
        }
        strip
            .child(
                div()
                    .id("workspace-settings")
                    .role(gpui::Role::Button)
                    .aria_label("Add or manage Spaces")
                    .cursor_pointer()
                    .p(dp(7.))
                    .rounded(dp(4.))
                    .hover(|d| d.bg(t.hover))
                    .child(icon("plus", 16., t.text2))
                    .on_click(
                        cx.listener(|n, _, _, cx| n.open_settings_on(Some(Tab::Spaces), None, cx)),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn ribbon_height(&self, size: (f32, f32)) -> f32 {
        if size.0 < 240. || size.1 < 320. {
            0.
        } else if self.ribbon.collapsed {
            66.
        } else {
            144.
        }
    }

    pub(super) fn ribbon_view(
        &self,
        t: &Theme,
        size: (f32, f32),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        use Command::*;
        let height = self.ribbon_height(size);
        if height == 0. {
            return div().into_any_element();
        }
        let mut root = div()
            .flex_none()
            .flex()
            .flex_col()
            .w_full()
            .h(dp(height))
            .bg(t.sidebar);
        let left = if cfg!(target_os = "macos") { 84. } else { 4. };
        let right = crate::csd::reserve() + 4.;
        let room = size.0 - left - right;
        let mut tabs = div()
            .flex()
            .items_center()
            .h(dp(32.))
            .pl(dp(left))
            .pr(dp(right));
        if room >= 255. {
            tabs = tabs.child(
                div()
                    .id("ribbon-sidebar")
                    .role(gpui::Role::Button)
                    .aria_label("Toggle sidebar")
                    .cursor_pointer()
                    .p(dp(6.))
                    .rounded(dp(4.))
                    .hover(|d| d.bg(t.hover))
                    .child(icon("sidebar", 16., t.text2))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_sidebar(cx))),
            );
        }
        for i in [1, 0, 2, 3] {
            let active = i == self.ribbon.tab;
            tabs = tabs.child(
                div()
                    .id(TABS[i])
                    .debug_selector(move || TABS[i].into())
                    .role(gpui::Role::Button)
                    .aria_label(TABS[i])
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .h_full()
                    .w(dp(((room - 30.) / 4.).clamp(29., 54.)))
                    .text_size(dp(if room < 205. { 10. } else { 13. }))
                    .hover(|d| d.bg(t.hover))
                    .when(active, |d| {
                        d.border_b_2()
                            .border_color(t.accent_text)
                            .text_color(t.accent_text)
                    })
                    .child(TABS[i])
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.ribbon.tab = i;
                        this.ribbon.page = 0;
                        this.ribbon.collapsed = false;
                        cx.notify();
                    })),
            );
        }
        let folded = self.ribbon.collapsed;
        root = root.child(
            tabs.child(
                div()
                    .flex_1()
                    .h_full()
                    .on_mouse_down(MouseButton::Left, drag_or_zoom),
            )
            .child(
                div()
                    .id("ribbon-fold")
                    .debug_selector(|| "ribbon-fold".into())
                    .role(gpui::Role::Button)
                    .aria_label(if folded {
                        "Expand ribbon"
                    } else {
                        "Collapse ribbon"
                    })
                    .cursor_pointer()
                    .p(dp(6.))
                    .rounded(dp(4.))
                    .hover(|d| d.bg(t.hover))
                    .child(icon(if folded { "down" } else { "up" }, 16., t.text))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.ribbon.collapsed = !this.ribbon.collapsed;
                        cx.notify();
                    })),
            ),
        );
        if folded {
            return root
                .child(self.workspace_tabs(t, size.0, cx))
                .into_any_element();
        }
        let m = self.menu_state();
        let answer = m.answer && !self.in_scheduled();
        let items = match self.ribbon.tab {
            1 => vec![
                ("Mail", "Accounts", "users", Settings(Tab::Accounts), true),
                ("Mail", "Spaces", "layers", Settings(Tab::Spaces), true),
                ("Organize", "Labels", "tag", Labels, true),
                (
                    "Organize",
                    "Filters",
                    "funnel",
                    Settings(Tab::Filters),
                    true,
                ),
                (
                    "Options",
                    "Settings",
                    "settings",
                    Settings(Tab::General),
                    true,
                ),
                ("Options", "Privacy", "lock", Settings(Tab::Privacy), true),
                ("Options", "AI setup", "sparkles", Settings(Tab::Ai), true),
            ],
            2 => vec![
                ("Layout", "Sidebar", "sidebar", Sidebar, true),
                ("Layout", "Mail list", "list", List, true),
                ("Find", "Search", "search", Shortcut("focus-search"), true),
                ("Find", "Unread", "mail-dot", Shortcut("unread-only"), true),
                (
                    "Display",
                    "Theme",
                    "sun-moon",
                    Shortcut("toggle-theme"),
                    true,
                ),
                (
                    "Display",
                    "Reading",
                    "book-open",
                    Settings(Tab::Reading),
                    true,
                ),
                (
                    "Display",
                    "Style",
                    "palette",
                    Settings(Tab::Appearance),
                    true,
                ),
                ("Sync", "Refresh", "reload", Reload, true),
            ],
            3 => vec![
                (
                    "Tools",
                    "Commands",
                    "zap",
                    Shortcut("command-palette"),
                    true,
                ),
                ("Tools", "Shortcuts", "key", Settings(Tab::Shortcuts), true),
                (
                    "Support",
                    "Diagnostics",
                    "pulse",
                    Settings(Tab::Diagnostics),
                    true,
                ),
                ("Support", "About", "book-open", Settings(Tab::About), true),
            ],
            _ => vec![
                ("Create", "New", "draft", Compose(ComposeKind::New), true),
                ("Delete", "Delete", "trash", Delete, m.targets),
                (
                    "Delete",
                    if matches!(
                        self.done_change(),
                        Some(
                            mail::Change::Unarchive | mail::Change::NotSpam | mail::Change::Untrash
                        )
                    ) {
                        "Restore"
                    } else {
                        "Archive"
                    },
                    "archive",
                    Archive,
                    m.done,
                ),
                (
                    "AI",
                    "Summarise",
                    "sparkles",
                    Summary,
                    self.summary_view().is_some() || (self.work.current.is_none() && m.targets),
                ),
                ("Report", "Junk", "ban", Junk, m.spam),
                (
                    "Respond",
                    "Reply",
                    "reply",
                    Compose(ComposeKind::Reply),
                    answer,
                ),
                (
                    "Respond",
                    "Reply all",
                    "reply-all",
                    Compose(ComposeKind::ReplyAll),
                    answer,
                ),
                (
                    "Respond",
                    "Forward",
                    "forward",
                    Compose(ComposeKind::Forward),
                    answer,
                ),
                ("Organize", "Move", "folder-input", Move, m.targets),
                (
                    "Organize",
                    if self.targets().iter().all(|i| self.mails[*i].unread) {
                        "Mark read"
                    } else {
                        "Mark unread"
                    },
                    "mail",
                    Read,
                    m.received && !self.in_scheduled(),
                ),
                ("Organize", "Labels", "tag", Labels, true),
                ("Organize", "Star", "star", Star, m.targets),
                ("Organize", "Snooze", "clock", Snooze, m.received),
                ("Print", "Print", "printer", Print, m.open),
                ("Connect", "Nextcloud", "layers", Workspace, true),
                ("Connect", "Ask AI", "sparkles", Shortcut("ai-ask"), true),
                ("History", "Undo", "undo", Undo, m.undo),
            ],
        };
        let paged = size.0 < items.len() as f32 * CELL + 16.;
        let count = ((size.0 - if paged { 80. } else { 16. }) / CELL)
            .floor()
            .max(1.) as usize;
        let last = (items.len() - 1) / count;
        let page = self.ribbon.page.min(last);
        let slice = &items[page * count..((page + 1) * count).min(items.len())];
        let mut bar = div()
            .flex()
            .items_center()
            .mx(dp(5.))
            .h(dp(74.))
            .rounded(dp(7.))
            .bg(t.surface)
            .border_1()
            .border_color(t.border);
        for group in slice.chunk_by(|a, b| a.0 == b.0) {
            let mut row = div().flex().justify_center();
            for &(_, name, glyph, cmd, enabled) in group {
                let enabled = enabled
                    && (self.work.current.is_none()
                        || matches!(cmd, Summary | Settings(_) | Compose(_) | Shortcut(_)));
                let ink = match glyph {
                    "trash" | "ban" => t.rose,
                    "archive" => t.mint,
                    "star" | "clock" => t.amber,
                    "reply" | "reply-all" | "forward" | "sparkles" => t.violet,
                    _ => t.accent_text,
                };
                row = row.child(
                    div()
                        .id(SharedString::from(format!("ribbon-{name}")))
                        .role(gpui::Role::Button)
                        .aria_label(name)
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(dp(3.))
                        .rounded(dp(5.))
                        .w(dp(CELL - 2.))
                        .h(dp(51.))
                        .text_size(dp(11.))
                        .child(icon(glyph, 21., if enabled { ink } else { t.text3 }))
                        .child(name)
                        .when(!enabled, |d| d.opacity(0.48))
                        .when(enabled, |d| {
                            d.cursor_pointer().hover(|d| d.bg(t.hover)).on_click(
                                cx.listener(move |this, _, w, cx| this.ribbon_run(cmd, w, cx)),
                            )
                        }),
                );
            }
            bar = bar.child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .items_center()
                    .w(dp(CELL * group.len() as f32))
                    .border_r_1()
                    .border_color(t.border)
                    .child(row)
                    .child(
                        div()
                            .text_size(dp(10.))
                            .line_height(dp(14.))
                            .text_color(t.text3)
                            .child(group[0].0),
                    ),
            );
        }
        if paged {
            bar = bar.child(div().flex_1());
            for (id, dir, label, to) in [
                (
                    "ribbon-prev",
                    "back",
                    "Previous commands",
                    page.saturating_sub(1),
                ),
                ("ribbon-next", "next", "More commands", (page + 1).min(last)),
            ] {
                bar = bar.child(
                    div()
                        .id(id)
                        .debug_selector(move || id.into())
                        .role(gpui::Role::Button)
                        .aria_label(label)
                        .p(dp(6.))
                        .rounded(dp(4.))
                        .child(icon(dir, 17., t.text))
                        .when(to == page, |d| d.opacity(0.4))
                        .when(to != page, |d| {
                            d.cursor_pointer()
                                .hover(|d| d.bg(t.hover))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.ribbon.page = to;
                                    cx.notify();
                                }))
                        }),
                );
            }
        }
        root.child(bar)
            .child(self.workspace_tabs(t, size.0, cx))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn workspace_tabs_close_without_deleting_spaces() {
        let mut app = gpui::TestAppContext::single();
        let (_guard, _, n, cx, _, _) = super::super::spaces_tests::launched_in_spaces(&mut app);
        cx.simulate_resize(gpui::size(px(1100.), px(750.)));
        for id in [
            "global:calendar",
            "global:calendar",
            "global:talk",
            "close-app-tab-1",
            "close-app-tab-0",
            "close-space-tab-1",
            "restore-spaces",
        ] {
            super::super::app_tests::frames(cx, 3);
            assert!(cx.debug_bounds("close-space-tab-0").is_none());
            let bounds = cx.debug_bounds(id).expect(id);
            cx.simulate_click(bounds.center(), gpui::Modifiers::none());
            n.read_with(cx, |n, _| {
                assert_eq!(n.settings.spaces.len(), 2);
                assert_eq!(
                    n.work.tabs.len(),
                    match id {
                        "global:calendar" | "close-app-tab-1" => 1,
                        "global:talk" => 2,
                        _ => 0,
                    }
                );
                assert_eq!(n.work.hidden.len(), usize::from(id == "close-space-tab-1"));
            });
        }
    }

    #[test]
    fn workspace_tab_switches_active_space() {
        let mut app = gpui::TestAppContext::single();
        let (_guard, _, n, cx, work, home) =
            super::super::spaces_tests::launched_in_spaces(&mut app);
        cx.simulate_resize(gpui::size(px(800.), px(720.)));
        for (i, expected) in [(0, home), (1, work)] {
            super::super::app_tests::frames(cx, 3);
            let tab = cx
                .debug_bounds(if i == 0 { "space-tab-0" } else { "space-tab-1" })
                .expect("workspace tab");
            cx.simulate_click(tab.center(), gpui::Modifiers::none());
            n.read_with(cx, |n, _| {
                assert_eq!(n.settings.active_space_id(), expected)
            });
        }
    }
    #[test]
    fn ribbon_navigation() {
        let mut app = gpui::TestAppContext::single();
        let (_one, _, n, cx) = super::super::app_tests::launched_with(
            &mut app,
            &[super::super::app_tests::server_with(
                "me@work.example",
                "w1",
            )],
        );
        cx.simulate_resize(gpui::size(px(640.), px(720.)));
        for (id, tab, page, folded) in [
            ("ribbon-next", 0, 1, false),
            ("File", 1, 0, false),
            ("ribbon-fold", 1, 0, true),
            ("View", 2, 0, false),
            ("Help", 3, 0, false),
            ("Home", 0, 0, false),
        ] {
            super::super::app_tests::frames(cx, 3);
            let bounds = cx.debug_bounds(id).expect(id);
            cx.simulate_click(bounds.center(), gpui::Modifiers::none());
            n.read_with(cx, |n, _| {
                assert_eq!(
                    (n.ribbon.tab, n.ribbon.page, n.ribbon.collapsed),
                    (tab, page, folded),
                    "{id}"
                )
            });
        }
        for id in [
            "focus-search",
            "unread-only",
            "toggle-theme",
            "command-palette",
            "ai-ask",
        ] {
            assert!(crate::shortcuts::find(id).is_some());
        }
    }
}
