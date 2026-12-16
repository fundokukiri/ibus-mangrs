// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! The suggestion strip on the IBus lookup table.

use super::*;

#[test]
fn update_candidates_renders_the_full_list() {
    strip_reset_for_test();
    let msgs = emitted(&[Action::UpdateCandidates {
        word: "th".into(),
        items: strip_items(),
    }]);
    assert_eq!(
        members(&msgs),
        vec!["UpdateLookupTable"],
        "the table is the strip's only surface"
    );
    let (table, visible) = msgs[0]
        .read2::<Variant<Box<dyn RefArg>>, bool>()
        .expect("table + visible");
    assert!(visible);
    let (page_size, cursor, cursor_visible, round, orientation, cands, labels) =
        table_parts(&table);
    assert_eq!(page_size, 5);
    assert_eq!(cursor, 0, "page 0 at open");
    assert!(cursor_visible);
    // round=false: the server clamps the pager at both ends, so the panel
    // hides the prev/next buttons there instead of wrapping.
    assert!(!round);
    assert_eq!(orientation, 0, "horizontal: one row of labeled entries");
    assert_eq!(
        cands,
        ["một", "hai", "ba", "bốn", "năm", "sáu", "bảy"],
        "the full list travels at once — the panel's page count then renders the pager buttons"
    );
    assert_eq!(labels, ["1.", "2.", "3.", "4.", "5."]);
}

#[test]
fn hide_candidates_hides_and_clears_the_strip() {
    strip_reset_for_test();
    let msgs = emitted(&[
        Action::UpdateCandidates {
            word: "th".into(),
            items: strip_items(),
        },
        Action::HideCandidates,
    ]);
    assert_eq!(
        members(&msgs),
        vec!["UpdateLookupTable", "HideAuxiliaryText", "HideLookupTable"]
    );
    // The state cleared with the hide: a second close is silent instead of
    // pushing a stray signal (the engine's close racing the server's own
    // teardown must not double).
    let msgs = emitted(&[Action::HideCandidates]);
    assert!(msgs.is_empty(), "{:?}", members(&msgs));
}

#[test]
fn the_strip_keeps_the_word_inline_only() {
    strip_reset_for_test();
    // The word's only surface is the client's inline preedit beside the
    // table — the box carries no input line. The first letter opens the
    // strip (1-char contract).
    let (_engine, mut handler) = strip_handler(true);
    let (_, out) = press(&mut handler, 0x73); // 's'
    assert_eq!(
        members(&out),
        vec!["UpdatePreeditText", "UpdateLookupTable"],
        "the first key opens the strip with the word inline"
    );
    let preedit = out[0]
        .read1::<Variant<Box<dyn RefArg>>>()
        .expect("preedit variant");
    assert_eq!(
        text_from_variant(&preedit).as_deref(),
        Some("s"),
        "the client's field shows the word-in-flight"
    );
    assert_eq!(
        members(&out)
            .iter()
            .filter(|m| *m == "UpdateAuxiliaryText")
            .count(),
        0,
        "the box carries no input line any more"
    );
    // The word and the list track every change.
    let (_, out) = press(&mut handler, 0x69); // 'i'
    assert_eq!(
        members(&out),
        vec!["UpdatePreeditText", "UpdateLookupTable"],
        "the second letter updates the word and the list"
    );
    let preedit = out[0]
        .read1::<Variant<Box<dyn RefArg>>>()
        .expect("preedit variant");
    assert_eq!(
        text_from_variant(&preedit).as_deref(),
        Some("si"),
        "the inline preedit follows the word"
    );
}

#[test]
fn backspace_tracks_the_word_and_the_list() {
    strip_reset_for_test();
    // The inline preedit is the word's display: a Backspace shrinks it and
    // the list follows the shorter word. The strip stays open at one letter
    // now, so the deletion re-serves the list.
    let (_engine, mut handler) = strip_handler(true);
    let (_, _) = press(&mut handler, 0x73); // 's'
    let (_, out) = press(&mut handler, 0x69); // 'i' — the strip is up
    assert!(
        members(&out).iter().any(|m| m == "UpdateLookupTable"),
        "the strip is up: {:?}",
        members(&out)
    );
    let (consumed, out) = press(&mut handler, keymap::BACKSPACE);
    assert!(consumed, "backspace edits the word");
    assert_eq!(
        members(&out),
        vec!["UpdatePreeditText", "UpdateLookupTable"],
        "the word and the list follow the deletion"
    );
    let preedit = out[0]
        .read1::<Variant<Box<dyn RefArg>>>()
        .expect("preedit variant");
    assert_eq!(
        text_from_variant(&preedit).as_deref(),
        Some("s"),
        "the inline preedit follows the word down"
    );
}

#[test]
fn the_classic_display_keeps_the_inline_preedit() {
    strip_reset_for_test();
    // The inline-only choice: the word stays inline in the client and the
    // table rides beside it — no floating input line anywhere.
    let (engine, mut handler) = strip_handler(true);
    {
        let mut e = lock_engine(&engine);
        e.apply_config(&Config {
            suggest_words: true,
            experimental_features: true,
            ..Config::default()
        });
    }
    let (_, _) = press(&mut handler, 0x74); // 't'
    let (_, out) = press(&mut handler, 0x68); // 'h'
    assert_eq!(
        members(&out),
        vec!["UpdatePreeditText", "UpdateLookupTable"],
        "classic: the preedit stays inline, no auxiliary line"
    );
}

#[test]
fn minus_equals_end_the_word_while_the_strip_is_up() {
    strip_reset_for_test();
    // `-`/`=` are word terminators again: the strip owns no paging keys —
    // pressing one while the strip is up ends the word exactly like a
    // non-label digit (commit, box closes) and no paging signal exists
    // anywhere.
    let (_engine, mut handler) = strip_handler(true);
    let (_, _) = press(&mut handler, 0x73); // 's'
    let (_, out) = press(&mut handler, 0x69); // 'i'
    assert!(
        members(&out).iter().any(|m| m == "UpdateLookupTable"),
        "the strip is up: {:?}",
        members(&out)
    );
    let (consumed, out) = press(&mut handler, 0x2d); // '-' — a terminator again
    assert!(!consumed, "the terminator belongs to the app");
    let members_seen = members(&out);
    assert!(
        members_seen.contains(&"CommitText".to_string())
            && members_seen.contains(&"HideAuxiliaryText".to_string())
            && members_seen.contains(&"HideLookupTable".to_string())
            && !members_seen.contains(&"UpdateLookupTable".to_string()),
        "the word ends, the box closes, no paging: {:?}",
        members_seen
    );
}

#[test]
fn page_keys_end_the_word_while_the_strip_is_up() {
    strip_reset_for_test();
    // PageUp/PageDown keep their app role: while the strip is up they end
    // the word exactly like the arrows — no paging, the box closes.
    let (_engine, mut handler) = strip_handler(true);
    let (_, _) = press(&mut handler, 0x74); // 't'
    let (_, out) = press(&mut handler, 0x68); // 'h'
    assert!(
        members(&out).iter().any(|m| m == "UpdateLookupTable"),
        "the strip is up: {:?}",
        members(&out)
    );
    let (consumed, out) = press(&mut handler, keymap::PAGE_DOWN);
    assert!(!consumed, "the page key belongs to the app");
    let members_seen = members(&out);
    assert!(
        members_seen.contains(&"CommitText".to_string())
            && members_seen.contains(&"HideAuxiliaryText".to_string())
            && members_seen.contains(&"HideLookupTable".to_string())
            && !members_seen.contains(&"UpdateLookupTable".to_string()),
        "the word ends, the box closes, no paging: {:?}",
        members_seen
    );
}

#[test]
fn ctrl_comma_and_ctrl_period_page_the_strip() {
    strip_reset_for_test();
    // Ctrl+. / Ctrl+, are the keyboard flavor of the popup's ◀▶ buttons:
    // page forward (clamped), page back — and with the strip closed the
    // combo passes through untouched.
    let (_engine, mut handler) = strip_handler(true);
    let (_, _) = press(&mut handler, 0x73); // 's'
    let (_, out) = press(&mut handler, 0x69); // 'i'
    assert!(members(&out).iter().any(|m| m == "UpdateLookupTable"));
    let (consumed, out) = press_with_state(&mut handler, keymap::PERIOD, keymap::CONTROL_MASK);
    assert!(consumed, "Ctrl+. pages while the strip is up");
    assert_eq!(members(&out), vec!["UpdateLookupTable"]);
    let (table, _) = out[0]
        .read2::<Variant<Box<dyn RefArg>>, bool>()
        .expect("table");
    let (_, cursor, ..) = table_parts(&table);
    assert_eq!(cursor, 5, "Ctrl+. turns to page 1");
    // The fixture list holds six entries (two pages): the second press
    // CLAMPS at the last page head, and two Ctrl+, walk back to page 0.
    let (consumed, out) = press_with_state(&mut handler, keymap::PERIOD, keymap::CONTROL_MASK);
    assert!(consumed);
    let (table, _) = out[0]
        .read2::<Variant<Box<dyn RefArg>>, bool>()
        .expect("table");
    let (_, cursor, ..) = table_parts(&table);
    assert_eq!(cursor, 5, "Ctrl+. clamps at the last page head");
    let (consumed, out) = press_with_state(&mut handler, keymap::COMMA, keymap::CONTROL_MASK);
    assert!(consumed);
    let (table, _) = out[0]
        .read2::<Variant<Box<dyn RefArg>>, bool>()
        .expect("table");
    let (_, cursor, ..) = table_parts(&table);
    assert_eq!(cursor, 0, "Ctrl+, walks back");
    let (consumed, out) = press_with_state(&mut handler, keymap::COMMA, keymap::CONTROL_MASK);
    assert!(consumed);
    let (table, _) = out[0]
        .read2::<Variant<Box<dyn RefArg>>, bool>()
        .expect("table");
    let (_, cursor, ..) = table_parts(&table);
    assert_eq!(cursor, 0, "Ctrl+, stays on page 0 at the clamp");
    // Without Ctrl, `.` ends the word like any terminator.
    let (consumed, out) = press(&mut handler, keymap::PERIOD);
    assert!(!consumed, "plain `.` belongs to the app");
    let members_seen = members(&out);
    assert!(
        members_seen.contains(&"CommitText".to_string())
            && !members_seen.contains(&"UpdateLookupTable".to_string()),
        "the word ends, no paging: {:?}",
        members_seen
    );
    // With the strip closed the combo passes through untouched.
    let (consumed, out) = press_with_state(&mut handler, keymap::PERIOD, keymap::CONTROL_MASK);
    assert!(!consumed, "a closed strip never sees the combo");
    assert!(members(&out).is_empty(), "{:?}", members(&out));
}

#[test]
fn arrows_fall_through_while_the_strip_is_visible() {
    strip_reset_for_test();
    // The arrows are caret navigation again — the strip never owns them: a
    // LEFT while the strip is up ends the word and moves the caret, exactly
    // the closed-strip flow (commit rides the reply, the strip closes with
    // the word's end).
    let (_engine, mut handler) = strip_handler(true);
    let (_, _) = press(&mut handler, 0x74); // 't'
    let (_, out) = press(&mut handler, 0x68); // 'h'
    assert!(
        members(&out).iter().any(|m| m == "UpdateLookupTable"),
        "the strip is up: {:?}",
        members(&out)
    );
    let (consumed, out) = press(&mut handler, keymap::LEFT);
    assert!(!consumed, "the arrow belongs to the caret");
    let members_seen = members(&out);
    assert!(
        members_seen.contains(&"CommitText".to_string()),
        "the word ends on the arrow: {:?}",
        members_seen
    );
    assert!(
        !members_seen.contains(&"UpdateLookupTable".to_string()),
        "no paging happened: {:?}",
        members_seen
    );
}

#[test]
fn panel_pager_methods_page_the_strip() {
    strip_reset_for_test();
    // The candidate popup's ◀▶ buttons forward PageUp/PageDown engine
    // methods; they page the strip the same way the keys do (ibus
    // intelligent pinyin's popup paging). A wordless engine has no strip:
    // the method is a silent no-op.
    let (_engine, mut handler) = strip_handler(false);
    let (_, _) = press(&mut handler, 0x74); // 't'
    let mut out = Vec::new();
    handler.engine_call(None, &engine_msg("PageDown"), "PageDown", &mut out);
    assert!(
        !members(&out).contains(&"UpdateLookupTable".to_string()),
        "no strip, no table: {:?}",
        members(&out)
    );
    // Seed the strip through the funnel the engine's actions ride, then
    // page it through the panel's methods.
    let (engine, mut handler) = strip_handler(false);
    let mut out = Vec::new();
    {
        let mut e = lock_engine(&engine);
        emit(
            &mut e,
            &Injection::new(),
            &[Action::UpdateCandidates {
                word: "th".into(),
                items: strip_items(),
            }],
            &mut out,
        );
    }
    assert_eq!(members(&out), vec!["UpdateLookupTable"]);
    let mut out = Vec::new();
    handler.engine_call(None, &engine_msg("PageDown"), "PageDown", &mut out);
    assert_eq!(members(&out), vec!["UpdateLookupTable"]);
    let (table, _) = out[0]
        .read2::<Variant<Box<dyn RefArg>>, bool>()
        .expect("table");
    let (_, cursor, ..) = table_parts(&table);
    assert_eq!(cursor, 5, "the panel's next button turns to page 1");
    // The seeded list has seven items: the second PageDown clamps on the
    // partial last page instead of walking past it.
    let mut out = Vec::new();
    handler.engine_call(None, &engine_msg("PageDown"), "PageDown", &mut out);
    assert_eq!(members(&out), vec!["UpdateLookupTable"]);
    let (table, _) = out[0]
        .read2::<Variant<Box<dyn RefArg>>, bool>()
        .expect("table");
    let (_, cursor, ..) = table_parts(&table);
    assert_eq!(cursor, 5, "the last page clamps");
    let mut out = Vec::new();
    handler.engine_call(None, &engine_msg("PageUp"), "PageUp", &mut out);
    assert_eq!(members(&out), vec!["UpdateLookupTable"]);
    let (table, _) = out[0]
        .read2::<Variant<Box<dyn RefArg>>, bool>()
        .expect("table");
    let (_, cursor, ..) = table_parts(&table);
    assert_eq!(cursor, 0, "the panel's prev button walks back");
}

#[test]
fn candidate_clicked_picks_through_the_strip() {
    strip_reset_for_test();
    // A click on a candidate row forwards CandidateClicked(index): the
    // global index commits, same as pressing the entry's digit. The picked
    // text is read back off the rendered table, never a literal.
    let (_engine, mut handler) = strip_handler(true);
    let (_, _) = press(&mut handler, 0x74); // 't'
    let (_, out) = press(&mut handler, 0x68); // 'h'
    assert!(members(&out).iter().any(|m| m == "UpdateLookupTable"));
    let table_msg = out
        .iter()
        .find(|m| m.member() == Some("UpdateLookupTable".into()))
        .expect("the strip's table");
    let (table, _) = table_msg
        .read2::<Variant<Box<dyn RefArg>>, bool>()
        .expect("table");
    let (.., cands, _) = table_parts(&table);
    assert!(!cands.is_empty(), "candidates on screen: {cands:?}");
    let mut out = Vec::new();
    let msg = engine_msg("CandidateClicked").append3(0u32, 1u32, 0u32);
    handler.engine_call(None, &msg, "CandidateClicked", &mut out);
    let members_seen = members(&out);
    assert!(
        members_seen.contains(&"HideLookupTable".to_string())
            && members_seen.contains(&"CommitText".to_string()),
        "the click picks: {:?}",
        members_seen
    );
    let committed = out
        .iter()
        .find(|m| m.member() == Some("CommitText".into()))
        .and_then(|m| m.read1::<Variant<Box<dyn RefArg>>>().ok())
        .map(|v| text_from_variant(&v))
        .unwrap_or_else(|| panic!("the clicked entry commits: {:?}", members_seen));
    assert_eq!(
        committed.as_deref(),
        Some(format!("{} ", cands[0]).as_str()),
        "the clicked row commits (plus the pick's space), not the raw keys"
    );
}

#[test]
fn a_pick_that_erases_waits_for_alt_to_go_up() {
    strip_reset_for_test();
    // The deletes a pick injects reach the application while Alt is still
    // down, and it drops them as Alt+Backspace: nothing is erased and the
    // candidate lands on top of the word ("xin chaochào"). The pick waits
    // for Alt's release, where its keys carry no modifier.
    let (engine, mut handler) = strip_handler(true);
    {
        let mut e = lock_engine(&engine);
        e.set_mode(Mode::Flow);
        e.set_uinput_available(true);
    }
    let (_, out) = press(&mut handler, 0x74); // 't'
    assert!(
        members(&out).iter().any(|m| m == "UpdateLookupTable"),
        "the strip opens: {:?}",
        members(&out)
    );
    let (consumed, out) = press_with_state(&mut handler, 0x31, keymap::MOD1_MASK);
    assert!(consumed, "the combo is the strip's");
    assert!(
        !members(&out).contains(&"HideLookupTable".to_string()),
        "the strip is still up while Alt is held: {:?}",
        members(&out)
    );
    assert!(
        !members(&out).contains(&"CommitText".to_string()),
        "nothing commits while Alt is held: {:?}",
        members(&out)
    );
    let (_, out) = press_with_state(
        &mut handler,
        0xffe9, // Alt_L
        keymap::RELEASE_MASK | keymap::MOD1_MASK,
    );
    assert!(
        members(&out).contains(&"HideLookupTable".to_string()),
        "Alt's release runs the pick: {:?}",
        members(&out)
    );
}

#[test]
fn an_echo_keeps_the_modifiers_of_the_key_it_serves() {
    strip_reset_for_test();
    // The deletes an Alt+1 pick injects come back as echoes while the Alt it
    // was pressed with is still down, so the echo carries MOD1. Taken for an
    // application shortcut it reset the engine mid-rewrite and was never
    // counted, and the pick's parked commit went out ahead of its own
    // deletes ("xin chao" + Alt+1 left "xin chaoc").
    let (engine, mut handler) = strip_handler(false);
    {
        let mut e = lock_engine(&engine);
        e.set_uinput_available(true);
        e.add_injected(1);
        e.defer_commit(1, "chào ".into());
    }
    let (_consumed, out) = press_with_state(&mut handler, keymap::BACKSPACE, keymap::MOD1_MASK);
    assert!(
        !lock_engine(&engine).pending_echoes(),
        "the echo is counted, not taken for an Alt shortcut"
    );
    assert!(
        lock_engine(&engine).has_deferred(),
        "the parked commit stays parked behind the deletes"
    );
    assert!(
        !members(&out).contains(&"CommitText".to_string()),
        "the commit never rides the echo's reply: {:?}",
        members(&out)
    );
}

#[test]
fn alt_digits_pick_while_the_strip_is_visible() {
    strip_reset_for_test();
    // The real flow: a suggest-enabled engine opens the strip on the FIRST
    // letter, and Alt+1 picks its first candidate (the bare digits stay
    // content — see `a_plain_digit_types_while_the_strip_is_visible`). The committed text is
    // read back off the rendered table, never a literal — the model builds
    // the list, the label-to-entry mapping is the contract.
    let (_engine, mut handler) = strip_handler(true);
    let (_, out) = press(&mut handler, 0x73); // 's'
    assert_eq!(
        members(&out),
        vec!["UpdatePreeditText", "UpdateLookupTable"],
        "the first key opens the strip with the word inline"
    );
    let (table, _) = out[1]
        .read2::<Variant<Box<dyn RefArg>>, bool>()
        .expect("table");
    let (_, _, _, _, _, cands, _) = table_parts(&table);
    assert!(
        !cands.is_empty(),
        "the first page offered candidates: {cands:?}"
    );
    // Alt+1 picks: the candidate commits off the emitted list, the box
    // closes, the composition resets.
    let (consumed, out) = press_with_state(&mut handler, 0x31, keymap::MOD1_MASK); // Alt+1
    assert!(consumed, "a pick consumes the combo");
    assert_eq!(
        members(&out),
        vec![
            "UpdatePreeditText",
            "HideAuxiliaryText",
            "HideLookupTable",
            "CommitText"
        ]
    );
    let committed = out[3]
        .read1::<Variant<Box<dyn RefArg>>>()
        .expect("CommitText variant");
    assert_eq!(
        text_from_variant(&committed).as_deref(),
        Some(format!("{} ", cands[0]).as_str()),
        "the labeled first candidate commits (plus the pick's space), not the raw keys"
    );
    // The strip is closed: the next word types fresh — `z` matches no model
    // row and no emoji keyword, so the strip stays closed.
    let (_, out) = press(&mut handler, 0x7a); // 'z'
    assert!(
        !members(&out).iter().any(|m| m == "UpdateLookupTable"),
        "{:?}",
        members(&out)
    );
}

#[test]
fn grave_picks_the_first_slot_while_the_strip_is_visible() {
    strip_reset_for_test();
    // ` takes the head of the visible page — one key, no modifier. The
    // committed text is read back off the rendered table like the digit
    // picks.
    let (_engine, mut handler) = strip_handler(true);
    let (_, out) = press(&mut handler, 0x73); // 's'
    let (table, _) = out[1]
        .read2::<Variant<Box<dyn RefArg>>, bool>()
        .expect("table");
    let (_, _, _, _, _, cands, _) = table_parts(&table);
    let (consumed, out) = press(&mut handler, keymap::GRAVE);
    assert!(consumed, "a pick consumes the `");
    assert_eq!(
        members(&out),
        vec![
            "UpdatePreeditText",
            "HideAuxiliaryText",
            "HideLookupTable",
            "CommitText"
        ]
    );
    let committed = out[3]
        .read1::<Variant<Box<dyn RefArg>>>()
        .expect("CommitText variant");
    assert_eq!(
        text_from_variant(&committed).as_deref(),
        Some(format!("{} ", cands[0]).as_str()),
        "` commits the page's first candidate plus the pick's space"
    );
}

#[test]
fn a_pick_after_a_landed_word_leaves_the_strip_closed() {
    strip_reset_for_test();
    // Picking the word the strip offered for a landed word used to chain
    // straight into that word's own next-word list; the pick now ends the
    // strip and only the next typed letter asks for a new list.
    let (_engine, mut handler) = strip_handler(true);
    let (_, _) = press(&mut handler, 0x73); // 's'
    let (_, _) = press(&mut handler, 0x69); // 'i'
    let (_, _) = press(&mut handler, 0x6e); // 'n'
    let (_, _) = press(&mut handler, 0x68); // 'h'
    let (_, out) = press(&mut handler, 0x20); // space: 'sinh' lands, next-word list
    assert!(
        members(&out).iter().any(|m| m == "UpdateLookupTable"),
        "the landed word opens the next-word list: {:?}",
        members(&out)
    );
    let (consumed, out) = press_with_state(&mut handler, 0x31, keymap::MOD1_MASK); // Alt+1
    assert!(consumed, "a pick consumes the combo");
    assert!(
        !members(&out).iter().any(|m| m == "UpdateLookupTable"),
        "no next-word list under the picked word: {:?}",
        members(&out)
    );
}

#[test]
fn grave_types_normally_once_the_strip_is_closed() {
    strip_reset_for_test();
    // The pick key is only a pick while the strip is up: pressed again (or
    // with no list at all) it is an ordinary character, which is how a
    // literal ` reaches the app — two presses, the first one picking.
    let (_engine, mut handler) = strip_handler(true);
    let (consumed, _) = press(&mut handler, keymap::GRAVE);
    assert!(!consumed, "` falls through when no list is up");
    let (_, _out) = press(&mut handler, 0x73); // 's'
    let (consumed, _) = press(&mut handler, keymap::GRAVE);
    assert!(consumed, "the pick consumes the first `");
    let (consumed, _) = press(&mut handler, keymap::GRAVE);
    assert!(!consumed, "the second ` types");
}

#[test]
fn alt_digits_pick_while_the_strip_is_paged() {
    strip_reset_for_test();
    // Page 1 through the popup's ◀▶ button (its PageDown method): Alt+1
    // picks that page's first slot — the global index 5 the page mapping
    // promises. The committed text is read back off the rendered table,
    // never a literal (see the visible pick above): paging shifts the
    // mapping, the label-to-entry contract does not move.
    let (_engine, mut handler) = strip_handler(true);
    let (_, out) = press(&mut handler, 0x73); // 's'
    assert_eq!(
        members(&out),
        vec!["UpdatePreeditText", "UpdateLookupTable"],
        "the strip opens with the word inline"
    );
    let (_, out) = press(&mut handler, 0x69); // 'i'
    assert_eq!(
        members(&out),
        vec!["UpdatePreeditText", "UpdateLookupTable"],
        "the second letter updates the word and the list"
    );
    let mut out = Vec::new();
    handler.engine_call(None, &engine_msg("PageDown"), "PageDown", &mut out);
    assert_eq!(members(&out), vec!["UpdateLookupTable"]);
    let (table, _) = out[0]
        .read2::<Variant<Box<dyn RefArg>>, bool>()
        .expect("table");
    let (_, cursor, .., cands, _) = table_parts(&table);
    assert_eq!(cursor, 5, "the cursor marks the page head");
    assert!(
        cands.len() > 5,
        "page 1 holds entries past the first five: {cands:?}"
    );
    let (consumed, out) = press_with_state(&mut handler, 0x31, keymap::MOD1_MASK); // Alt+1
    assert!(consumed, "a pick on page 1 consumes the combo");
    assert_eq!(
        members(&out),
        vec![
            "UpdatePreeditText",
            "HideAuxiliaryText",
            "HideLookupTable",
            "CommitText"
        ]
    );
    let committed = out[3]
        .read1::<Variant<Box<dyn RefArg>>>()
        .expect("CommitText variant");
    assert_eq!(
        text_from_variant(&committed).as_deref(),
        Some(format!("{} ", cands[5]).as_str()),
        "label 1 on page 1 commits the list's sixth entry (global index 5), plus the pick's space"
    );
}

#[test]
fn a_plain_digit_types_while_the_strip_is_visible() {
    strip_reset_for_test();
    // The bare digits are content again, label range included: a digit falls
    // through unconsumed and ends the word exactly as with the strip closed
    // — the digit enters the composition and the word's end closes the strip
    // server-side (`si` is no model token, so the landing has no next-word
    // list to chain into).
    let (_engine, mut handler) = strip_handler(true);
    let (_, _) = press(&mut handler, 0x73); // 's'
    let (_, out) = press(&mut handler, 0x69); // 'i'
    assert!(
        members(&out).iter().any(|m| m == "UpdateLookupTable"),
        "the strip is up: {:?}",
        members(&out)
    );
    let (consumed, out) = press(&mut handler, 0x31); // '1'
    assert!(!consumed, "a label digit reaches the composition");
    assert!(
        members(&out).iter().any(|m| m == "HideLookupTable"),
        "the digit entered the word, the strip hides: {:?}",
        members(&out)
    );
    let committed = out
        .iter()
        .find(|m| m.member() == Some("CommitText".into()))
        .and_then(|m| m.read1::<Variant<Box<dyn RefArg>>>().ok())
        .map(|v| text_from_variant(&v))
        .unwrap_or_else(|| panic!("the word ends on the digit: {:?}", members(&out)));
    // The raw keys commit and the digit itself follows as the forwarded key
    // (the digit terminator never commits a candidate — no pick happened).
    assert_eq!(
        committed,
        Some("si".into()),
        "the in-flight word commits as typed, the digit follows"
    );
    // 0 rides the same path: the strip reopens with the next word and the
    // non-label digit falls through again.
    let (_, _) = press(&mut handler, 0x73); // 's'
    let (_, out) = press(&mut handler, 0x69); // 'i'
    assert!(
        members(&out).iter().any(|m| m == "UpdateLookupTable"),
        "the strip reopens: {:?}",
        members(&out)
    );
    let (consumed, out) = press(&mut handler, 0x30); // '0'
    assert!(!consumed, "0 types as well");
    assert!(
        members(&out).iter().any(|m| m == "HideLookupTable"),
        "the digit entered the word, the strip hides: {:?}",
        members(&out)
    );
}

#[test]
fn a_digit_beyond_the_list_falls_through_to_the_engine() {
    strip_reset_for_test();
    // The wordless-engine race: the funnel still shows page 1 of a seeded
    // list while the engine has nothing in flight, so every accept is
    // refused — label 5's global index (9) is past any real list.
    let (engine, mut handler) = strip_handler(false);
    let mut out = Vec::new();
    {
        let mut e = lock_engine(&engine);
        emit(
            &mut e,
            &Injection::new(),
            &[Action::UpdateCandidates {
                word: "th".into(),
                items: strip_items(),
            }],
            &mut out,
        );
    }
    let mut page = Vec::new();
    handler.engine_call(None, &engine_msg("PageDown"), "PageDown", &mut page);
    assert_eq!(
        members(&page),
        vec!["UpdateLookupTable"],
        "paging still works for the seeded strip"
    );
    // Label 5 on page 1 → global index 9 → the engine refuses → the combo
    // falls through to the shortcut path and nothing commits.
    let (consumed, out) = press_with_state(&mut handler, 0x35, keymap::MOD1_MASK); // Alt+5
    assert!(!consumed, "the refused pick falls through");
    assert!(
        members(&out).is_empty(),
        "no pick, no commit, no hide: {:?}",
        members(&out)
    );
}

#[test]
fn strip_keys_type_normally_when_the_strip_is_closed() {
    strip_reset_for_test();
    // Byte-identical to today's engine, captured from the pre-strip
    // behavior: a wordless engine forwards arrows and digits with no
    // signals; a word in flight commits on the arrow and ends on the digit.
    let (_engine, mut handler) = strip_handler(false);
    let (consumed, out) = press(&mut handler, keymap::RIGHT);
    assert!(!consumed);
    assert!(members(&out).is_empty(), "{:?}", members(&out));
    let (consumed, out) = press(&mut handler, 0x31); // '1'
    assert!(!consumed);
    assert!(members(&out).is_empty(), "{:?}", members(&out));
    let (consumed, out) = press(&mut handler, 0x74); // 't'
    assert!(consumed);
    assert_eq!(members(&out), vec!["UpdatePreeditText"]);
    let (_, out) = press(&mut handler, 0x68); // 'h'
    assert_eq!(members(&out), vec!["UpdatePreeditText"]);
    // The arrow ends the word and passes through: commit rides the reply.
    let (consumed, out) = press(&mut handler, keymap::RIGHT);
    assert!(!consumed);
    assert_eq!(members(&out), vec!["UpdatePreeditText", "CommitText"]);
    let (consumed, out) = press(&mut handler, 0x31); // '1'
    assert!(!consumed);
    assert!(members(&out).is_empty(), "{:?}", members(&out));
}

#[test]
fn word_end_chains_or_hides_server_side() {
    strip_reset_for_test();
    let (_engine, mut handler) = strip_handler(true);
    // A model-token landing CHAINS: `sinh ` keeps the strip up with the
    // follower list — the space batch carries a fresh table, no hide.
    let (_, _) = press(&mut handler, 0x73); // 's'
    let (_, _) = press(&mut handler, 0x69); // 'i'
    let (_, _) = press(&mut handler, 0x6e); // 'n'
    let (_, out) = press(&mut handler, 0x68); // 'h'
    assert!(
        members(&out).iter().any(|m| m == "UpdateLookupTable"),
        "strip open: {:?}",
        members(&out)
    );
    let (_, out) = press(&mut handler, 0x20); // space
    assert!(
        members(&out).iter().any(|m| m == "UpdateLookupTable")
            && !members(&out).iter().any(|m| m == "HideLookupTable"),
        "the landing chains into the next-word list: {:?}",
        members(&out)
    );
    // A non-model landing HIDES: `si ` carries no follower list, so the
    // engine's HideCandidates closes the strip server-side with the commit.
    let (_, _) = press(&mut handler, 0x73); // 's'
    let (_, _) = press(&mut handler, 0x69); // 'i'
    let (_, out) = press(&mut handler, 0x20); // space
    assert!(
        members(&out).iter().any(|m| m == "HideLookupTable"),
        "the word end hides the strip: {:?}",
        members(&out)
    );
    // Closed again: the arrow flows as today (forwarded, no table).
    let (consumed, out) = press(&mut handler, keymap::RIGHT);
    assert!(!consumed);
    assert!(!members(&out).iter().any(|m| m == "UpdateLookupTable"));
}

#[test]
fn focus_out_and_reset_teardown_the_strip() {
    strip_reset_for_test();
    let (_engine, mut handler) = strip_handler(true);
    let (_, _) = press(&mut handler, 0x74); // 't'
    let (_, out) = press(&mut handler, 0x68); // 'h'
    assert!(members(&out).iter().any(|m| m == "UpdateLookupTable"));
    // FocusOut: the strip rides the picker's teardown — exactly one hide,
    // and the engine's own HideCandidates stays silent behind the taken
    // state instead of doubling it.
    let mut out = Vec::new();
    handler.engine_call(None, &engine_msg("FocusOut"), "FocusOut", &mut out);
    assert_eq!(
        members(&out)
            .iter()
            .filter(|m| *m == "HideLookupTable")
            .count(),
        1,
        "{:?}",
        members(&out)
    );
    let (consumed, out) = press(&mut handler, keymap::RIGHT);
    assert!(!consumed, "the strip is closed: today's arrow flow");
    assert!(!members(&out).iter().any(|m| m == "UpdateLookupTable"));

    // Same teardown on a client Reset (a click elsewhere dismisses it).
    let (_, out) = press(&mut handler, 0x74); // 't'
    let _ = out;
    let (_, out) = press(&mut handler, 0x68); // 'h'
    assert!(members(&out).iter().any(|m| m == "UpdateLookupTable"));
    let mut out = Vec::new();
    handler.engine_call(None, &engine_msg("Reset"), "Reset", &mut out);
    assert_eq!(
        members(&out)
            .iter()
            .filter(|m| *m == "HideLookupTable")
            .count(),
        1,
        "{:?}",
        members(&out)
    );
    let (consumed, out) = press(&mut handler, keymap::LEFT);
    assert!(!consumed);
    assert!(!members(&out).iter().any(|m| m == "UpdateLookupTable"));
}
