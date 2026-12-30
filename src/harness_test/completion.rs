//! Browser completion selection evidence is spent once per word.

use super::*;

mod completion_selection_once {
    use super::*;
    use crate::config::{AutocompleteFix, Config};

    /// The marker style pays the completion selection once; the next rewrite
    /// in the same word has no completion left to delete and must not spend a
    /// Backspace on it again.
    #[test]
    fn marker_style_spends_the_completion_selection_once() {
        let mut app = new_app_method(
            Method::Telex,
            Mode::Flow,
            Client::Relay,
            BackspaceToneConfig::WholeChar,
            false,
        );
        app.e.apply_config(&Config {
            method: method_config(Method::Telex),
            mode: Mode::Flow.into(),
            dodge_inline_autocomplete: true,
            autocomplete_fix: AutocompleteFix::Marker,
            ..Config::default()
        });
        app.key(script_key('o'));
        after_key(&mut app, Pace::Slow, 'o');
        app.e.set_surrounding("o".into(), 1);
        app.e
            .set_surrounding_with_anchor("opencode.ai".into(), 11, 1);
        assert!(
            app.e.completion_selection_stands(),
            "the completion selection is armed"
        );
        let actions = app.e.process_char('r');
        assert!(
            actions
                .iter()
                .any(|a| matches!(a, Action::InjectMarkerBackspaces(2))),
            "the first rewrite pays for the selection: {actions:?}"
        );
        assert!(
            !app.e.completion_selection_stands(),
            "the marker style spends the selection once"
        );
    }
}
