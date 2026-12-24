// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Small widget builders shared by the pages, plus save/import feedback
//! (alert dialog, focused-app chip).

use super::*;

// --- small builders ---

/// Surface a save/import failure in the window: an `eprintln!` is invisible
/// from a GUI, and a silent failure looks exactly like a broken feature.
pub(super) fn alert(window: &impl IsA<gtk4::Widget>, text: &str) {
    adw::AlertDialog::builder()
        .heading(t("misc.save_alert_heading", "Không lưu được cấu hình"))
        .body(text)
        .build()
        .present(Some(window));
}

/// Ask the focus extension for the focused window — the same session-bus
/// call the engine makes on unnamed focus-ins (`(ss)` wm_class, title).
pub(super) fn focused_app_name() -> Result<(String, String), String> {
    let conn =
        gtk4::gio::bus_get_sync(gtk4::gio::BusType::Session, None::<&gtk4::gio::Cancellable>)
            .map_err(|e| {
                t("misc.dbus_error", "Không kết nối được tới D-Bus: {e}")
                    .replace("{e}", &e.to_string())
            })?;
    let reply = conn
        .call_sync(
            Some(crate::server::FOCUS_EXT_NAME),
            crate::server::FOCUS_EXT_PATH,
            crate::server::FOCUS_EXT_IFACE,
            "GetFocusedWindow",
            None::<&gtk4::glib::Variant>,
            None,
            gtk4::gio::DBusCallFlags::NONE,
            300,
            None::<&gtk4::gio::Cancellable>,
        )
        .map_err(|_| {
            t(
                "misc.focus_ext_error",
                "Không liên lạc được với extension MăngRS Focus",
            )
        })?;
    let (class, title) = reply
        .get::<(String, String)>()
        .ok_or("Extension trả dữ liệu không đúng dạng")?;
    if class.is_empty() {
        return Err(t("misc.focus_none", "Không có cửa sổ nào đang focus"));
    }
    Ok((class, title))
}

/// A boxed-list boolean row (title + dim subtitle). Replaces the plain
/// Switch + pref_row pair of the old pages. Every row builder switches
/// markup off: Adw rows parse Pango markup in title/subtitle by default,
/// and a bare `&` in a text (the URL rule's subtitle) blanked it.
pub(super) fn switch_row(title: &str, subtitle: &str) -> adw::SwitchRow {
    // Markup is turned off BEFORE the text: the builder applies its stored
    // properties in declaration order (text first), and a bare `&` in a
    // subtitle parsed as Pango would warn on every startup.
    let row = adw::SwitchRow::new();
    row.set_use_markup(false);
    row.set_title(title);
    row.set_subtitle(subtitle);
    row
}

/// The experimental row carries a small "[Thử nghiệm]" badge in front of its
/// title, and its switch gets a spoken name mentioning the trial status.
/// The title label is not a public child either, so the badge is spliced into
/// the row's internal title box: the label moves into a horizontal pair that
/// replaces it. Every row type renders a title box; a row without one keeps
/// the badge in its suffixes area.
pub(super) fn decorate_experimental<W>(row: &W)
where
    W: IsA<gtk4::Widget> + IsA<adw::PreferencesRow>,
{
    let badge_text = t("misc.experimental_badge", "Thử nghiệm");
    let badge = gtk4::Label::new(Some(&format!("[{badge_text}]")));
    badge.add_css_class("caption");
    badge.add_css_class("warning");
    badge.add_css_class("experimental-badge");
    badge.set_valign(gtk4::Align::Center);
    uniform_title_width(row);
    let (suffixes, switch) = find_suffixes_and_switch(row.upcast_ref());
    if !badge_beside_title(row, &badge) {
        if let Some(suffixes) = suffixes {
            suffixes.prepend(&badge);
        }
    }
    let spoken = format!("{}, {}", row.title(), badge_text);
    match switch {
        Some(sw) => sw.update_property(&[gtk4::accessible::Property::Label(&spoken)]),
        None => row
            .upcast_ref::<gtk4::Widget>()
            .update_property(&[gtk4::accessible::Property::Label(&spoken)]),
    }
}

/// Move the row's title into a horizontal pair led by `badge`, so the tag
/// rides the title's own line instead of a second one.
fn badge_beside_title<W>(row: &W, badge: &gtk4::Label) -> bool
where
    W: IsA<gtk4::Widget> + IsA<adw::PreferencesRow>,
{
    let (Some(title), Some(title_box)) = (
        row_title(row),
        row_title(row).and_then(|l| l.parent().and_downcast::<gtk4::Box>()),
    ) else {
        return false;
    };
    let line = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    title.unparent();
    line.append(badge);
    line.append(&title);
    title_box.prepend(&line);
    true
}

/// A flat popover-list button whose label starts at the left edge. The stock
/// button centers its label, which makes a list of app names or menu items
/// read as a column of pills instead of a list.
pub(super) fn list_button(label: &str) -> gtk4::Button {
    let text = gtk4::Label::new(Some(label));
    text.set_xalign(0.0);
    text.set_halign(gtk4::Align::Start);
    text.set_margin_start(6);
    let btn = gtk4::Button::new();
    btn.add_css_class("flat");
    btn.set_child(Some(&text));
    btn
}

/// A boxed-list choice row; `selected` indexes into `items`. Every combo in
/// the app goes through here so the popup interaction stays uniform: click
/// picks, hover only highlights (see `combo_popup_factory`).
/// Give a plain DropDown the same shrink rule as the inline pickers: the
/// selected label ellipsizes at 20 characters, so a long choice never forces
/// the row wider than the window. The popup rows carry a checkmark for the
/// selected entry and a minimum width so the menu never collapses to its text.
fn load_dropdown_css() {
    use std::sync::Once;
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let Some(display) = gtk4::gdk::Display::default() else {
            return;
        };
        let provider = gtk4::CssProvider::new();
        provider.load_from_data(
            ".fixed-dropdown > button { min-width: 130px; }\nswitch { border-radius: 6px; }\n.compact-action { padding-left: 8px; padding-right: 8px; }\nswitch > slider { border-radius: 4px; }\n.boxed-list { background-color: transparent; box-shadow: none; }\n.boxed-list > row { background-color: @card_bg_color; color: @window_fg_color; border: 1px solid alpha(@window_fg_color, 0.15); border-radius: 10px; margin: 2px 0; padding: 4px 2px; }",
        );
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    });
}

pub(super) fn ellipsize_dropdown(drop: &gtk4::DropDown) {
    load_dropdown_css();
    drop.add_css_class("fixed-dropdown");
    drop.set_size_request(130, -1);
    fn constrain_button(widget: &gtk4::Widget) {
        if let Some(button) = widget.downcast_ref::<gtk4::Button>() {
            button.set_size_request(130, -1);
            button.set_hexpand(false);
            return;
        }
        let mut child = widget.first_child();
        while let Some(c) = child {
            constrain_button(&c);
            child = c.next_sibling();
        }
    }
    constrain_button(drop.upcast_ref());
    let factory = gtk4::SignalListItemFactory::new();
    factory.connect_setup(|_, obj| {
        let Some(item) = obj.downcast_ref::<gtk4::ListItem>() else {
            return;
        };
        let label = gtk4::Label::builder()
            .xalign(0.5)
            .hexpand(true)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .max_width_chars(8)
            .width_chars(8)
            .valign(gtk4::Align::Center)
            .build();
        item.set_child(Some(&label));
    });
    factory.connect_bind(|_, obj| {
        let Some(item) = obj.downcast_ref::<gtk4::ListItem>() else {
            return;
        };
        let Some(label) = item.child().and_downcast::<gtk4::Label>() else {
            return;
        };
        let text = item
            .item()
            .and_downcast::<gtk4::StringObject>()
            .map(|s| s.string().to_string())
            .unwrap_or_default();
        label.set_text(&text);
    });
    let list_factory = gtk4::SignalListItemFactory::new();
    list_factory.connect_setup(|_, obj| {
        let Some(item) = obj.downcast_ref::<gtk4::ListItem>() else {
            return;
        };
        let label = gtk4::Label::builder()
            .xalign(0.0)
            .hexpand(true)
            .valign(gtk4::Align::Center)
            .build();
        let icon = gtk4::Image::builder()
            .accessible_role(gtk4::AccessibleRole::Presentation)
            .icon_name("object-select-symbolic")
            .build();
        let row = gtk4::Box::new(Orientation::Horizontal, 8);
        row.append(&label);
        row.append(&icon);
        item.set_child(Some(&row));
        item.bind_property("selected", &icon, "opacity")
            .sync_create()
            .transform_to(|_, selected: bool| {
                Some(gtk4::glib::Value::from(if selected { 1.0f64 } else { 0.0 }))
            })
            .build();
    });
    list_factory.connect_bind(|_, obj| {
        let Some(item) = obj.downcast_ref::<gtk4::ListItem>() else {
            return;
        };
        let Some(label) = item
            .child()
            .and_downcast::<gtk4::Box>()
            .and_then(|row| row.first_child())
            .and_downcast::<gtk4::Label>()
        else {
            return;
        };
        let text = item
            .item()
            .and_downcast::<gtk4::StringObject>()
            .map(|s| s.string().to_string())
            .unwrap_or_default();
        label.set_text(&text);
    });
    drop.set_factory(Some(&factory));
    drop.set_list_factory(Some(&list_factory));
    unset_hover_select(drop.upcast_ref());
    wire_dropdown_click(drop);
}

#[derive(Clone)]
pub(crate) struct Combo {
    pub row: adw::ActionRow,
    pub pick: gtk4::DropDown,
}

#[allow(dead_code)]
impl Combo {
    pub fn set_selected(&self, index: u32) {
        self.pick.set_selected(index);
    }
    pub fn selected(&self) -> u32 {
        self.pick.selected()
    }
    pub fn model(&self) -> Option<StringList> {
        self.pick.model().and_downcast::<StringList>()
    }
    pub fn set_model(&self, model: Option<&StringList>) {
        self.pick.set_model(model);
    }
    pub fn connect_selected_notify<F: Fn(&gtk4::DropDown) + 'static>(&self, f: F) {
        self.pick.connect_selected_notify(f);
    }
    pub fn set_title_lines(&self, lines: i32) {
        self.row.set_title_lines(lines);
    }
    pub fn set_subtitle_lines(&self, lines: i32) {
        self.row.set_subtitle_lines(lines);
    }
    pub fn set_subtitle(&self, text: &str) {
        self.row.set_subtitle(text);
    }
    pub fn set_tooltip_text(&self, text: Option<&str>) {
        self.row.set_tooltip_text(text);
    }
    pub fn is_sensitive(&self) -> bool {
        self.row.is_sensitive()
    }
    pub fn is_visible(&self) -> bool {
        self.row.is_visible()
    }
    pub fn add_css_class(&self, class: &str) {
        self.row.add_css_class(class);
    }
    pub fn set_sensitive(&self, on: bool) {
        self.row.set_sensitive(on);
    }
    pub fn widen(&self) {
        self.pick.set_hexpand(true);
    }
    pub fn subtitle(&self) -> Option<gtk4::glib::GString> {
        self.row.subtitle()
    }
    pub fn title(&self) -> gtk4::glib::GString {
        self.row.title()
    }
    pub fn uses_markup(&self) -> bool {
        self.row.uses_markup()
    }
    pub fn measure(&self, orientation: gtk4::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
        self.row.measure(orientation, for_size)
    }
    pub fn upcast_ref(&self) -> &gtk4::Widget {
        self.row.upcast_ref()
    }
}

pub(super) fn combo_row(title: &str, subtitle: &str, items: &[&str]) -> Combo {
    let row = action_row(title, subtitle);
    let pick = gtk4::DropDown::new(Some(StringList::new(items)), gtk4::Expression::NONE);
    pick.set_valign(gtk4::Align::Center);
    ellipsize_dropdown(&pick);
    row.add_suffix(&pick);
    Combo { row, pick }
}

fn wire_dropdown_click(drop: &gtk4::DropDown) {
    fn collect(w: &gtk4::Widget, out: &mut Vec<gtk4::ListView>) {
        if let Some(view) = w.downcast_ref::<gtk4::ListView>() {
            out.push(view.clone());
        }
        let mut child = w.first_child();
        while let Some(c) = child {
            collect(&c, out);
            child = c.next_sibling();
        }
    }
    let mut views = Vec::new();
    collect(drop.upcast_ref(), &mut views);
    for view in views {
        let Some(model) = view.model().and_downcast::<gtk4::SingleSelection>() else {
            continue;
        };
        let weak_drop = gtk4::glib::WeakRef::new();
        weak_drop.set(Some(drop));
        let weak_view = gtk4::glib::WeakRef::new();
        weak_view.set(Some(&view));
        model.connect_selected_notify(move |sel| {
            let position = sel.selected();
            if position == gtk4::INVALID_LIST_POSITION {
                return;
            }
            if let Some(drop) = weak_drop.upgrade() {
                drop.set_selected(position);
            }
            if let Some(view) = weak_view.upgrade() {
                if let Some(popover) = view
                    .ancestor(gtk4::Popover::static_type())
                    .and_downcast::<gtk4::Popover>()
                {
                    popover.popdown();
                }
            }
        });
    }
}

/// The popup ListView must not select whatever row the pointer crosses:
/// libadwaita's combo template ships it with single-click-activate on, and
/// GTK reads that flag as "activate on click AND select on hover" — the
/// selected look (accent row, checkmark) swept along with the mouse instead
/// of waiting for a press. Off, a press alone picks again: the factory's
/// click gesture selects the clicked item before firing the activate action
/// upstream commits from. The inline value view is walked too; its flag was
/// already off, so this is a no-op there.
#[allow(dead_code)]
pub(super) fn unset_hover_select(w: &gtk4::Widget) {
    if let Some(view) = w.downcast_ref::<gtk4::ListView>() {
        view.set_single_click_activate(false);
    }
    let mut child = w.first_child();
    while let Some(c) = child {
        unset_hover_select(&c);
        child = c.next_sibling();
    }
}

/// The popup list factory every combo row ships with: a rebuild of the
/// upstream default factory's rows — label plus the selected-item checkmark.
/// The checkmark's opacity follows `item.selected`: the popup model is a
/// single selection mirroring the row's selection, so it marks exactly the
/// item the popup will commit. The click gesture is the pick path now that
/// `unset_hover_select` turned hover-select off: select first (upstream's
/// row_activated_cb reads the popup selection, not the signal position),
/// then fire `list.activate-item` — the same action GTK's Enter uses — so
/// upstream commits and pops the popover down. The item rides a weak ref:
/// a strong one would cycle (item → controller → closure → item) and leak
/// every pooled popup item.
#[allow(dead_code)]
fn combo_popup_factory() -> gtk4::SignalListItemFactory {
    let factory = gtk4::SignalListItemFactory::new();
    let wired: Rc<std::cell::RefCell<std::collections::HashSet<usize>>> =
        Rc::new(std::cell::RefCell::new(std::collections::HashSet::new()));
    let wired_bind = Rc::clone(&wired);
    factory.connect_setup(|_, obj| {
        let Some(item) = obj.downcast_ref::<gtk4::ListItem>() else {
            return;
        };
        let label = gtk4::Label::builder()
            .xalign(0.0)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .max_width_chars(20)
            .width_chars(1)
            .valign(gtk4::Align::Center)
            .build();
        let icon = gtk4::Image::builder()
            .accessible_role(gtk4::AccessibleRole::Presentation)
            .icon_name("object-select-symbolic")
            .build();
        let item_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        item_box.append(&label);
        item_box.append(&icon);
        item.set_child(Some(&item_box));
        // Setup runs once per item widget: one binding per item, no
        // unbind bookkeeping. The transform captures nothing — the icon
        // comes off the binding — because notify handlers must be
        // Send + Sync and widgets are not.
        item.bind_property("selected", &icon, "opacity")
            .sync_create()
            .transform_to(|_, selected: bool| {
                Some(gtk4::glib::Value::from(if selected { 1.0f64 } else { 0.0 }))
            })
            .build();
    });
    factory.connect_bind(move |_, obj| {
        let wired = Rc::clone(&wired_bind);
        let Some(item) = obj.downcast_ref::<gtk4::ListItem>() else {
            return;
        };
        let Some(label) = item
            .child()
            .and_downcast::<gtk4::Box>()
            .and_then(|item_box| item_box.first_child())
            .and_downcast::<gtk4::Label>()
        else {
            return;
        };
        let text = item
            .item()
            .and_downcast::<gtk4::StringObject>()
            .map(|s| s.string().to_string())
            .unwrap_or_default();
        label.set_text(&text);
        // The pick gesture belongs on the row widget, not on the item's
        // content: the content box is shorter than the row, so a click near a
        // row edge moved the popup selection (GTK's own press handler works on
        // the whole row) and never reached the gesture — the checkmark moved,
        // the value stayed. One gesture per row: the rows are pooled.
        let Some(row) = item.child().and_then(|c| c.parent()) else {
            return;
        };
        let key = row.as_ptr() as usize;
        if !wired.borrow_mut().insert(key) {
            return;
        }
        // The rows are pooled and destroyed with the popup: a stale entry
        // would leave a future row at the same address without its gesture.
        let wired_destroy = Rc::clone(&wired);
        row.connect_destroy(move |_| {
            wired_destroy.borrow_mut().remove(&key);
        });
        add_pick_gesture(&row, item);
    });
    factory
}

/// The one path that commits a pick: select the pressed row in the popup model,
/// then fire the action upstream's handler commits from. Attached to the row
/// widget, so it cannot miss a click the popup accepted.
#[allow(dead_code)]
fn add_pick_gesture(row: &gtk4::Widget, item: &gtk4::ListItem) {
    let weak_item = gtk4::glib::WeakRef::new();
    weak_item.set(Some(item));
    let click = gtk4::GestureClick::new();
    click.set_button(gtk4::gdk::BUTTON_PRIMARY);
    click.connect_released(move |_, n_press, _, _| {
        if n_press != 1 {
            return;
        }
        let Some(item) = weak_item.upgrade() else {
            return;
        };
        let Some(row) = item.child().and_then(|c| c.parent()) else {
            return;
        };
        let Some(view) = row
            .ancestor(gtk4::ListView::static_type())
            .and_downcast::<gtk4::ListView>()
        else {
            return;
        };
        let Some(model) = view.model().and_downcast::<gtk4::SingleSelection>() else {
            return;
        };
        let position = item.position();
        if position == gtk4::INVALID_LIST_POSITION {
            return;
        }
        model.select_item(position, false);
        // The action lives on the ListView's widget class (gtklistview.c
        // installs "list.activate-item") and the row is its descendant, so the
        // Err is unreachable by construction and there is nothing to fall back
        // to on an input path.
        let _ = row.activate_action("list.activate-item", Some(&position.to_variant()));
    });
    row.add_controller(click);
}

/// One regular (bordered) action button; `icon_name: None` renders label
/// only. A page's SizeGroup gives them all the widest button's width and
/// their shared label rows keep the heights equal.
pub(super) fn action_button(icon_name: Option<&str>, label: &str) -> gtk4::Button {
    let btn = gtk4::Button::with_label(label);
    btn.set_valign(gtk4::Align::Center);
    if let Some(icon_name) = icon_name {
        let icon = gtk4::Image::from_icon_name(icon_name);
        let text = btn
            .child()
            .and_downcast::<gtk4::Label>()
            .expect("with_label");
        // Detach the label before re-parenting it into the content box.
        btn.set_child(None::<&gtk4::Widget>);
        let content = gtk4::Box::new(Orientation::Horizontal, 6);
        // Centred: a box fills its button, so its two children would otherwise
        // sit at the left edge of a widened button.
        content.set_halign(gtk4::Align::Center);
        content.append(&icon);
        content.append(&text);
        btn.set_child(Some(&content));
    }
    btn
}

/// An info row for a boxed list (title + dim subtitle, no control). Not
/// activatable — the hover highlight on an activation-shaped row that does
/// nothing reads as a broken button.
pub(super) fn action_row(title: &str, subtitle: &str) -> adw::ActionRow {
    let row = adw::ActionRow::new();
    row.set_use_markup(false);
    row.set_title(title);
    row.set_subtitle(subtitle);
    row.set_activatable(false);
    row
}

/// One width for every merged-row value control: the rows must read as a
/// balanced column, not some boxes short and some long. In pixels, not
/// width_chars — the spin's built-in arrow stack makes a 12-char spin
/// wider than a 12-char entry, which would skew the divider column.
const VALUE_WIDTH_PX: i32 = 120;

/// The widest the shared title column gets: the switch/divider/value controls
/// start at the same x across the tab without the rows asking for more width
/// than a small screen can give.
const TITLE_WIDTH_PX: i32 = 260;

/// The narrowest it may shrink to before alignment gives way to fitting.
const TITLE_MIN_PX: i32 = 150;

// The title boxes of every merged row, kept weak: the pages own them.
thread_local! {
    static TITLE_BOXES: std::cell::RefCell<Vec<gtk4::glib::WeakRef<gtk4::Box>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// The width the title column takes at this window width: a share of the
/// window, capped at the column width it was designed for.
pub(crate) fn title_width_for(window_width: i32) -> i32 {
    (window_width * 2 / 5).clamp(TITLE_MIN_PX, TITLE_WIDTH_PX)
}

static WINDOW_WIDTH: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(1180);

/// Re-fit every merged row's title column to the window: a fixed request kept
/// the pages wider than a narrowed window, so their right-hand controls were
/// cut in half instead of moving left.
pub(crate) fn sync_row_title_widths(window_width: i32) {
    if window_width <= 0 {
        return;
    }
    WINDOW_WIDTH.store(window_width, std::sync::atomic::Ordering::Relaxed);
    let width = title_width_for(window_width);
    TITLE_BOXES.with(|boxes| {
        boxes.borrow_mut().retain(|weak| {
            let Some(box_) = weak.upgrade() else {
                return false;
            };
            box_.set_size_request(width, -1);
            true
        });
    });
}

/// Pin the row's internal title box (subtitle's parent) to the shared text
/// width — the divider column lines up across all rows of the tab.
pub(crate) fn uniform_title_width<W>(row: &W)
where
    W: IsA<gtk4::Widget> + IsA<adw::PreferencesRow>,
{
    if let Some(box_) = row_subtitle(row).and_then(|l| l.parent().and_downcast::<gtk4::Box>()) {
        let width = title_width_for(WINDOW_WIDTH.load(std::sync::atomic::Ordering::Relaxed));
        box_.set_size_request(width, -1);
        TITLE_BOXES.with(|boxes| boxes.borrow_mut().push(box_.downgrade()));
    }
}

/// The internal suffixes box and switch of an Adw row, through the same
/// private-child walk the badge used to take.
fn find_suffixes_and_switch(w: &gtk4::Widget) -> (Option<gtk4::Box>, Option<gtk4::Switch>) {
    fn walk(w: &gtk4::Widget, box_out: &mut Option<gtk4::Box>, sw: &mut Option<gtk4::Switch>) {
        if box_out.is_none() {
            if let Some(b) = w.downcast_ref::<gtk4::Box>() {
                if b.css_classes().iter().any(|c| c.as_str() == "suffixes") {
                    *box_out = Some(b.clone());
                }
            }
        }
        if sw.is_none() {
            if let Some(s) = w.downcast_ref::<gtk4::Switch>() {
                *sw = Some(s.clone());
            }
        }
        let mut child = w.first_child();
        while let Some(c) = child {
            walk(&c, box_out, sw);
            child = c.next_sibling();
        }
    }
    let mut box_out = None;
    let mut switch_out = None;
    walk(w, &mut box_out, &mut switch_out);
    (box_out, switch_out)
}

/// The value half of a merged row: a bare SpinButton without SpinRow's
/// title — the merged row's title carries the meaning. Same adjustment
/// shape as `spin_row`.
pub(super) fn spin_button(min: f64, max: f64, step: f64) -> gtk4::SpinButton {
    let adjustment = gtk4::Adjustment::new(min, min, max, step, step * 10.0, 0.0);
    let spin = gtk4::SpinButton::new(Some(&adjustment), step, 0);
    spin.set_size_request(VALUE_WIDTH_PX, -1);
    // A wheel over a spin button steps its value, and a page that scrolls
    // under the pointer makes that an edit nobody asked for. Captured and
    // stopped, so neither the value nor the page moves: the table is a
    // settings page, not a slider.
    let scroll = gtk4::EventControllerScroll::new(gtk4::EventControllerScrollFlags::VERTICAL);
    scroll.set_propagation_phase(gtk4::PropagationPhase::Capture);
    scroll.connect_scroll(|_, _, _| gtk4::glib::Propagation::Stop);
    spin.add_controller(scroll);
    spin
}

/// The text half of a merged row: a plain entry sized to the shared value
/// width (a short character list, `: " ').
pub(super) fn text_view(content: &str) -> TextView {
    let view = TextView::builder()
        .hexpand(true)
        .monospace(true)
        .left_margin(12)
        .right_margin(12)
        .top_margin(12)
        .bottom_margin(12)
        .build();
    view.buffer().set_text(content);
    view
}

/// The internal subtitle label of an Adw row: it is not a public child, so
/// a caption/monospace look for file paths reaches it through the tree.
/// Falls back to the second label (title, then subtitle order) when the
/// theme class is absent.
pub(super) fn row_subtitle<W: IsA<gtk4::Widget>>(row: &W) -> Option<gtk4::Label> {
    row_labels(row).1
}

/// The internal title label of an Adw row, for the same reason — e.g. an
/// app id that must ellipsize at its middle instead of its end.
pub(super) fn row_title<W: IsA<gtk4::Widget>>(row: &W) -> Option<gtk4::Label> {
    row_labels(row).0
}

/// The first GtkLabel below `w` in reading order. GtkDropDown hides its
/// selected-item label behind a button and a list-item wrapper with no
/// public accessor — this reaches it to ellipsize long mode names.
pub(super) fn first_label<W: IsA<gtk4::Widget>>(w: &W) -> Option<gtk4::Label> {
    fn walk(w: &gtk4::Widget) -> Option<gtk4::Label> {
        if let Some(l) = w.downcast_ref::<gtk4::Label>() {
            return Some(l.clone());
        }
        let mut child = w.first_child();
        while let Some(c) = child {
            if let Some(l) = walk(&c) {
                return Some(l);
            }
            child = c.next_sibling();
        }
        None
    }
    walk(w.upcast_ref())
}

/// The inline value view of an AdwComboRow: a ListView showing the
/// selected item, hidden behind internals with no public accessor — this
/// reaches it so the value label can be aligned inside it.
#[allow(dead_code)]
pub(super) fn combo_value_view<W: IsA<gtk4::Widget>>(row: &W) -> Option<gtk4::ListView> {
    fn walk(w: &gtk4::Widget) -> Option<gtk4::ListView> {
        if let Some(view) = w.downcast_ref::<gtk4::ListView>() {
            return Some(view.clone());
        }
        let mut child = w.first_child();
        while let Some(c) = child {
            if let Some(view) = walk(&c) {
                return Some(view);
            }
            child = c.next_sibling();
        }
        None
    }
    walk(row.upcast_ref())
}

/// All labels inside an Adw row: (title, subtitle) by their theme classes,
/// with positional fallback (first label = title, second = subtitle).
fn row_labels<W: IsA<gtk4::Widget>>(row: &W) -> (Option<gtk4::Label>, Option<gtk4::Label>) {
    fn walk(w: &gtk4::Widget, labels: &mut Vec<gtk4::Label>) {
        if let Some(l) = w.downcast_ref::<gtk4::Label>() {
            labels.push(l.clone());
        }
        let mut child = w.first_child();
        while let Some(c) = child {
            walk(&c, labels);
            child = c.next_sibling();
        }
    }
    let mut labels = Vec::new();
    walk(row.upcast_ref(), &mut labels);
    let has = |l: &gtk4::Label, class: &str| l.css_classes().iter().any(|c| c.as_str() == class);
    let title = labels
        .iter()
        .find(|l| has(l, "title"))
        .cloned()
        .or_else(|| labels.first().cloned());
    let subtitle = labels
        .iter()
        .find(|l| has(l, "subtitle"))
        .cloned()
        .or_else(|| labels.get(1).cloned());
    (title, subtitle)
}

fn load_editor_css() {
    static LOADED: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    if LOADED.get().is_some() {
        return;
    }
    let _ = LOADED.set(());
    const EDITOR_CSS: &str = "
/* insensitive editor content dims; the theme skips TextViews */
.raw-editor textview:disabled {
  opacity: 0.45;
}
";
    if let Some(display) = gtk4::gdk::Display::default() {
        let provider = gtk4::CssProvider::new();
        provider.load_from_data(EDITOR_CSS);
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

pub(super) fn bounded_card_editor(
    view: &TextView,
    hint_text: &str,
    a11y_label: &str,
) -> gtk4::ScrolledWindow {
    load_editor_css();
    view.remove_css_class("view");
    view.set_left_margin(16);
    view.set_right_margin(16);
    view.set_top_margin(12);
    view.set_bottom_margin(12);
    view.update_property(&[gtk4::accessible::Property::Label(a11y_label)]);
    let hint = gtk4::Label::new(Some(hint_text));
    hint.add_css_class("dim-label");
    hint.add_css_class("monospace");
    hint.set_xalign(0.0);
    hint.set_valign(gtk4::Align::Start);
    hint.set_halign(gtk4::Align::Start);
    hint.set_margin_start(16);
    hint.set_margin_top(12);
    hint.set_can_target(false);
    hint.set_focusable(false);
    let overlay = gtk4::Overlay::new();
    overlay.set_child(Some(view));
    overlay.add_overlay(&hint);
    {
        let hint_into = hint.clone();
        view.buffer().connect_changed(move |buf| {
            hint_into.set_visible(buf.char_count() == 0);
        });
        hint.set_visible(view.buffer().char_count() == 0);
    }
    let scroll = gtk4::ScrolledWindow::new();
    scroll.add_css_class("card");
    // The dim-on-disabled rule above is scoped to this class.
    scroll.add_css_class("raw-editor");
    scroll.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
    scroll.set_min_content_height(240);
    scroll.set_max_content_height(420);
    scroll.set_propagate_natural_height(true);
    scroll.set_child(Some(&overlay));
    scroll
}
