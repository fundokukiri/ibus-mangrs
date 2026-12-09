// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Page "Giới thiệu": the logo hero, the project links and a detail window.
//! Both the hero and the window draw the embedded logo (the same logo.png
//! install.sh ships into hicolor), so neither depends on an installed icon
//! name; the window is ours, not `adw::AboutDialog`, whose chrome follows the
//! system locale and would stay English inside a Vietnamese window.
//! Link rows open the URL themselves (the flat link button is gone); the
//! non-link rows carry no suffix and never look clickable.

use super::*;

/// The first icon the theme actually has, in preference order — the
/// page's prefix/suffix set must never render a missing-icon glyph.
fn themed_icon(names: &[&str]) -> String {
    match gtk4::gdk::Display::default() {
        Some(d) => {
            let theme = gtk4::IconTheme::for_display(&d);
            names
                .iter()
                .find(|n| theme.has_icon(n))
                .map(|n| n.to_string())
                .unwrap_or_else(|| names[names.len() - 1].to_string())
        }
        // No display in headless tests: the first name compiles fine and
        // is only ever asked for on a real display.
        None => names[0].to_string(),
    }
}

/// One read-only info row with a leading dim symbolic icon.
fn feature_row(icon: &str, title: &str, subtitle: &str) -> adw::ActionRow {
    let row = action_row(title, subtitle);
    let image = gtk4::Image::from_icon_name(icon);
    image.add_css_class("dim-label");
    row.add_prefix(&image);
    row
}

/// One link row: activatable, opens the URL in the default browser; the
/// suffix is a dim external-link glyph, the tooltip the URL itself, and
/// the accessible description names it an external link.
fn link_row(prefix: &str, title: &str, subtitle: &str, url: &str) -> adw::ActionRow {
    let row = action_row(title, subtitle);
    row.set_activatable(true);
    let prefix_image = gtk4::Image::from_icon_name(prefix);
    prefix_image.add_css_class("dim-label");
    row.add_prefix(&prefix_image);
    let image = gtk4::Image::from_icon_name(&themed_icon(&[
        "adw-external-link-symbolic",
        "external-link-symbolic",
        "go-next-symbolic",
    ]));
    image.add_css_class("dim-label");
    row.add_suffix(&image);
    row.set_tooltip_text(Some(url));
    row.update_property(&[gtk4::accessible::Property::Description(&format!(
        "{title}, liên kết ngoài"
    ))]);
    let url = url.to_string();
    row.connect_activated(move |row| {
        gtk4::UriLauncher::new(&url).launch(
            row.root().and_downcast::<gtk4::Window>().as_ref(),
            None::<&gtk4::gio::Cancellable>,
            |_| {},
        );
    });
    row
}

pub(crate) fn build() -> adw::PreferencesPage {
    let page = adw::PreferencesPage::new();

    let source_url = source_url();

    // The hero lives in a title-less group so the page keeps its centered
    // column; the boxed look around it matches the GNOME About layout.
    let hero_group = adw::PreferencesGroup::new();
    let hero = gtk4::Box::new(Orientation::Vertical, 6);
    hero.set_halign(gtk4::Align::Center);
    hero.set_margin_top(18);
    hero.set_margin_bottom(6);
    hero.append(&logo(176));
    // The about dialog's version pill, rebuilt here with the same rules
    // libadwaita uses for it (its own copy is scoped to that dialog): the
    // number alone, dim, on a faint rounded pill.
    load_about_css();
    let version = gtk4::Label::new(Some(&format!(
        "{} {}",
        t("about.version", "Phiên bản"),
        env!("CARGO_PKG_VERSION")
    )));
    version.add_css_class("about-version");
    version.set_halign(gtk4::Align::Center);
    version.set_tooltip_text(Some(&t("about.version", "Phiên bản")));
    hero.append(&version);
    hero_group.add(&hero);
    page.add(&hero_group);

    let project = adw::PreferencesGroup::builder()
        .title(t("about.group_title", "Thông tin dự án"))
        .build();
    project.add(&link_row(
        &themed_icon(&["utilities-terminal-symbolic", "text-x-generic-symbolic"]),
        &t("about.source_title", "Mã nguồn GitHub"),
        &source_url,
        &source_url,
    ));
    let license_url = t(
        "about.license_url",
        "https://github.com/fundokukiri/ibus-mangrs/blob/master/LICENSE",
    );
    project.add(&link_row(
        &themed_icon(&["application-certificate-symbolic"]),
        &t("about.license_title", "Giấy phép"),
        &t("about.license_value", "GPL-3.0, chi tiết trong LICENSE"),
        &license_url,
    ));

    // One row, as before, carrying the README's four credits: the list is
    // data about other people's work, not a second menu of links.
    let credits_row = feature_row(
        "emote-love-symbolic",
        &t("about.credits_title", "Ghi công"),
        &t("about.credits_lines", CREDITS),
    );
    credits_row.set_subtitle_lines(4);
    project.add(&credits_row);

    let issue = t(
        "about.issue_url",
        "https://github.com/fundokukiri/ibus-mangrs/issues/new?template=issue-report.yml",
    );
    project.add(&link_row(
        &themed_icon(&["tools-report-bug-symbolic", "dialog-warning-symbolic"]),
        &t("about.issue_title", "Báo cáo lỗi"),
        &issue,
        &issue,
    ));
    // Last, under the credits: the dialog is the page's leaf, not a link
    // between two rows.
    let detail_row = action_row(
        &t("about.detail_title", "Giới thiệu chi tiết"),
        &t(
            "about.detail_subtitle",
            "Tác giả, trang chủ, mã nguồn và ghi công",
        ),
    );
    let detail_icon = gtk4::Image::from_icon_name("dialog-information-symbolic");
    detail_icon.add_css_class("dim-label");
    detail_row.add_prefix(&detail_icon);
    let go_next = gtk4::Image::from_icon_name("go-next-symbolic");
    go_next.add_css_class("dim-label");
    detail_row.add_suffix(&go_next);
    detail_row.set_activatable(true);
    project.add(&detail_row);
    page.add(&project);

    detail_row.connect_activated(move |row| {
        let parent = row.root().and_downcast::<gtk4::Window>();
        detail_dialog().present(parent.as_ref());
    });

    page
}

/// The page's one CSS block: libadwaita's pill rule, which its about dialog
/// applies to the version and which we cannot borrow outside it.
fn load_about_css() {
    static LOADED: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    if LOADED.get().is_some() {
        return;
    }
    let _ = LOADED.set(());
    const ABOUT_CSS: &str = "
.about-version {
  padding: 3px 18px;
  color: var(--accent-color);
  background: alpha(#2ec7d4, 0.18);
  border-radius: 999px;
  margin-top: 3px;
  font-size: 1.1em;
  font-weight: 700;
}
";
    if let Some(display) = gtk4::gdk::Display::default() {
        let provider = gtk4::CssProvider::new();
        provider.load_from_data(ABOUT_CSS);
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn source_url() -> String {
    t(
        "about.source_url",
        "https://github.com/fundokukiri/ibus-mangrs",
    )
}

fn homepage_url() -> String {
    t("about.homepage_url", "https://mangrs.fundoku.io.vn")
}

/// The embedded logo as a picture, at `size` pixels: the detail window and
/// the hero draw the same file install.sh ships, so neither depends on an
/// installed icon name (the rename to `mangrs` left the old one missing).
fn logo(size: i32) -> gtk4::Image {
    const LOGO: &[u8] = include_bytes!("../../../data/icons/logo.png");
    if let Ok(texture) = gtk4::gdk::Texture::from_bytes(&gtk4::glib::Bytes::from_static(LOGO)) {
        let image = gtk4::Image::from_paintable(Some(&texture));
        image.set_pixel_size(size);
        return image;
    }
    gtk4::Image::from_icon_name("mangrs")
}

/// The detail dialog: the standard GNOME about box, so it reads like every
/// other app's. It carries what the page does not — the author, the homepage,
/// the issue tracker and the credit list. The icon name is `mangrs`: the old
/// `ibus-mangrs` spelling no longer exists, which left the logo slot empty.
pub(crate) fn detail_dialog() -> adw::AboutDialog {
    let dialog = adw::AboutDialog::builder()
        .application_name(t("about.name", "MăngRS IBus"))
        .application_icon("mangrs")
        .developer_name(t("about.author_value", "Phùng Đức Tùng (Fundoku)"))
        // One entry, name and link on the same line: two entries put the same
        // credit on two lines of "Written by".
        .developers([format!(
            "{} {}",
            t("about.author_value", "Phùng Đức Tùng (Fundoku)"),
            t("about.author_url", "https://fundoku.io.vn")
        )])
        .website(homepage_url())
        .license_type(gtk4::License::Gpl30)
        .build();
    dialog
}

/// The shipped credit text, one line per project, matching the README.
const CREDITS: &str = "ibus-bamboo — Luong Thanh Lam, GPL-3.0\n\
bamboo-core (Rust) — Dao Trong Nguyen, MIT\n\
bamboo-core (Go) — Luong Thanh Lam, MIT\n\
fcitx5-lotus — Vo Ngo Hoang Thanh, Nguyen Hoang Ky, GPL-3.0";
