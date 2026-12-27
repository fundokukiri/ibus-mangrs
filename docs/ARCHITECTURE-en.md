# Architecture of MăngRS

[Tiếng Việt](ARCHITECTURE-vi.md) | **English**

This page describes how the engine is put together, so anyone reading or changing the code knows
which file to open and which rules the code must keep. User-visible behaviour lives in
[FEATURES-en.md](FEATURES-en.md), the trust boundary in [SECURITY-en.md](SECURITY-en.md), and how
to send a change in [CONTRIBUTING-en.md](CONTRIBUTING-en.md).

## How it works at a glance

```
+----------------------------------------------------------------------------------+
| application: editor, browser, terminal, XIM client                               |
| sends keys and FocusInId / SetSurroundingText reports; receives signals and keys |
+---------------------+----------+------------------------------------+------------+
                      |  key event                                    ^ text/keys
                      v                                               |
                 +--------------------+
                 | ibus-daemon        |
                 | private bus        |
                 +----+----------+----+
                      |          ^                                    |
      ProcessKeyEvent |          | emitted IBus signals               |
                      v          |                                    |
+---------------------+----------+------------------------------------+------------+
| ibus-engine-mangrs                                                  |            |
| +-- src/server/ --------------------------------------------------+ |            |
| | message filter: ProcessKeyEvent, FocusInId, SetSurroundingText  | |            |
| |   -> config reload gate (key / idle poll / FocusIn)             | |            |
| |   -> hotkeys, panel menu, app and emoji pickers                 | |            |
| |   -> focus and app name (Shell extension, then xprop)           | |            |
| |   -> burst machinery: echo watchdog, typed-key buffer,          | |            |
| |      replay, focus bounce, stashed rewrite, injection holder    | |            |
| |     |                                                           | |            |
| |     v                                                           | |            |
| | src/engine/ (no D-Bus): mode resolution and word lock, key      | |            |
| |   path, surrounding verify and repair, backspace, retone,       | |            |
| |   adaptive wait, scoring, macro and word-end rules              | |            |
| |     |                                                           | |            |
| |     v                                                           | |            |
| | bamboo_wrapper.rs --> bamboo-core --> Outcome (Edit/Finish/Pass)| |            |
| |     |                                                           | |            |
| |     v                                                           | |            |
| | Action -------------------------------------------------------->| |            |
| +-- emit Actions -------------------------------------------------+ |            |
+-------+-------------+---------------------+-------------------+------------------+
        |             |                     |                   |
        v             v                     v                   v
  CommitText /  Delete-            injected Backspace    ForwardKeyEvent /
  UpdatePreedit SurroundingText    (uinput, XTest,       ForwardBackspaces
  / HidePreedit                    wlr-vk, libei)        via IBus
        |             |                     v                   |
        |             |          +----------+----------+        |
        |             |          | compositor or       |        |
        |             |          | kernel device       |        |
        |             |          +----------+----------+        |
        |             |                     |                   |
        |             |                     v                   |
        |             |         Backspace/Delete keys           |
        |             |                     |                   |
        +-------------+---------------------+-------------------+
                      signals and keys reach application
```

The five display modes select what the Action stream means for a word:

| Mode | Action stream |
|---|---|
| preedit | UpdatePreeditText while typing, CommitText at word end |
| surrounding | CommitText per key, tail rewritten with DeleteSurroundingText |
| flow | keys coalesce into one commit after a short delay; a mark change rewrites the tail with injected Backspaces, or a protocol delete plus a commit when the atomic rewrite switch is on |
| forwardbackspace | CommitText per key, deletions as ForwardBackspaces through IBus |
| off | no Vietnamese processing; macros still run |

The application's surrounding-text report travels from the client through ibus-daemon to
src/server/ and into the engine's verify step. The focused app name comes from the companion Shell
extension first and xprop second, and feeds App Rules. The settings window and the engine share
only config.toml, so every GUI change lands through the hot-reload gate.

## What an IBus engine is

ibus-daemon runs ibus-engine-mangrs as a child process of the user. That process owns the bus name
org.freedesktop.IBus.mangrs and registers an engine called ibus-mangrs, which must match
data/system/mangrs.xml. If the three names disagree, the daemon never starts the engine and reports
nothing. The crate name ibus_mangrs does not appear on the bus.

The GTK4 settings window lives in the same binary: running ibus-engine-mangrs -gui opens the window
instead of running the engine. The compatibility switches and the other settings are shared through
config.toml, so the window has no private channel to the engine.

## Three layers and the path of one key

```
server/            D-Bus and the IBus protocol
  └─ engine/       the state machine, no D-Bus types, emits Action
       └─ bamboo_wrapper.rs    the only touch point for bamboo-core, returns Outcome
```

The server layer is the only one that knows IBus: it takes key events, reads and writes preedit,
sends DeleteSurroundingText, injects keys, learns the focused application's name, and reloads the
configuration when the file changes.

The engine layer decides what a key becomes. It never calls D-Bus, never opens a user file and never
injects a key, it only returns Action. That is why the whole typing logic is testable without a
daemon, and why the golden tables run through exactly that path.

bamboo_wrapper.rs is the only module that touches bamboo-core. It computes the delta itself by
diffing against its own previous output instead of trusting bamboo's delta.

```
D-Bus event
  → key filter, config-changed check
  → cycle hotkey, which stops here when it matches
  → Engine::process_char
       → key_mode(): resolve the effective mode, then lock it for the word
       → verify_surrounding(): compare the app's report with the tail we believe in
       → bamboo_wrapper, then Outcome (Edit, Finish, PassThrough)
  → Action
  → the server emits a signal: CommitText, UpdatePreeditText, HidePreedit,
    DeleteSurroundingText, InjectBackspaces, RewriteByBackspace, CommitNow, ForwardBackspaces
```

The effective mode is resolved once per word and held until the word ends, so a capability change
or focus change in the middle of a word does not change how the rest of it is handled. The rule
lookup behind the mode is cached per (app_name, client) pair and cleared on every config apply.

The engine returns Actions. The server turns them into CommitText, UpdatePreeditText, HidePreedit,
DeleteSurroundingText, the injected-Backspace actions (InjectBackspaces and RewriteByBackspace,
pressed through the held backend, with CommitNow for a parked per-key commit), ForwardBackspaces
(Backspace key events forwarded through IBus), and the property and picker signals.

## Five modes, five contracts

| Mode | Contract | Needs | Without it |
|---|---|---|---|
| Underline (preedit, default) | text shows inline with an underline, commits at word end | client preedit support | falls back to Surrounding |
| Surrounding (surrounding) | every key commits at once, the tail is rewritten with DeleteSurroundingText and verified against the app's report | a working delete transport | the engine picks one: surrounding-text report, key injection, or forwarded Backspace |
| Flow (flow) | a burst of typed keys lands as one commit after a short delay; a key that changes a mark rewrites the tail with injected Backspaces, or one protocol delete plus a commit when the atomic rewrite switch is on; word end commits | a key-injection backend | falls back to Forward Backspace |
| Forward Backspace (forwardbackspace) | every key commits at once, deletions are Backspace key events forwarded through IBus | only IBus | never falls back |
| OFF (off) | Vietnamese processing off; macros still work | nothing | none |

Removed mode values still load and migrate when the config is parsed: nonpreedit becomes
surrounding, turbo, select and smoothforward become flow, forwardselect and the old
forwardkeyevent spelling become forwardbackspace, defaulttyping becomes off, and auto becomes
preedit. Old files keep loading without being rewritten behind the user's back.

### Support matrix

Only GNOME Wayland has been exercised by the project. The other columns are the design, not a
verified result. A cell that names a backend means that backend serves the mode when the preferred
one is unavailable, and the resolution is logged.

| Mode | GNOME Wayland | Hyprland | other wlroots | X11 (XFCE and others) | XWayland client |
|---|---|---|---|---|---|
| Preedit | as designed | as designed | as designed | as designed | as designed |
| Surrounding | as designed, needs a client report | as designed | as designed | as designed | as designed |
| Flow | uinput | WlrVirtualKeyboard, uinput fallback | WlrVirtualKeyboard, uinput fallback | XTest, uinput fallback | session backend |
| Forward Backspace | as designed | as designed | as designed | as designed | as designed |
| OFF | as designed | as designed | as designed | as designed | as designed |

As designed means the mode contract runs without change. Clients that never send a
surrounding-text report still get Surrounding's contract through the injected or forwarded delete
transport. A compositor that offers only the portal reaches libei through
xdg-desktop-portal RemoteDesktop instead of mutter's service: the same EIS socket, a permission
prompt on first use, and no separate verification column.

### Mode resolution

Engine::effective_mode resolves the requested mode from the client's app rule first and the global
mode second. Off short-circuits: no Vietnamese processing and no walk. Forward Backspace is the
terminal mode and needs nothing beyond IBus. The other modes walk through capability gates and
fall back in this order:

1. Preedit needs a client preedit capability, except XIM clients when preedit_for_xim is on. The
   XIM server draws the preedit itself through XIMPreeditPosition, so the missing capability bit
   means nothing there. Without the capability the request walks on.
2. Surrounding is commit-as-you-type and needs a delete transport. The built-in delete-dropper list
   (Chrome and Electron-class clients) forces Preedit for unruled clients that can render it, so
   the word shows inline instead of being duplicated. Otherwise the walk tries the client's
   surrounding-text report, then the session's injection backend, then forwarded Backspace, which
   needs no report. The report gate keeps the semantics from the current focus session, so the
   first word after a focus change resolves the same way on each attempt.
3. Flow needs a working injection backend for its rewrite bursts. Without one, Forward Backspace
   serves the words, the fallback is logged once per session, and later Flow words re-request the
   backend at most once per cooldown.
4. Preedit is the default starting point. If its capability gate fails, the walk continues to the
   next transport that can serve the same word.

The inline-autocomplete relay rule runs before the mode gates: an unruled client whose app appends
suggestion text after the caret, where a rewrite delete would be dropped, is shown Preedit so no
rewrite delete is needed. The x11_delete_without_report and preedit_for_xim switches are behavior
overrides, not modes. The walk introduces no program-name matching; the built-in delete-dropper
list is the only name-based data and is used as carried over.

All five modes are always offered on every surface: the GUI mode row, the App Rules pickers, the
panel display radios and the cycle hotkey read ModeConfig::ALL. Config::menu_modes shapes only the
panel menu's display group, whose default contains preedit, surrounding, flow, forwardbackspace and
off. The old visible_modes key is gone; a file that still carries it loads and the key is ignored.

## Directory layout

```
src/
├── server/             D-Bus: connection, message filter, signals, PropertyActivate,
│   │                   cycle hotkey, config hot-reload (key path + idle poll + FocusIn),
│   │                   rewrite-burst machinery (echo watchdog, typed-key buffer and
│   │                   replay, focus-bounce defer and stash reconcile), key-injection
│   │                   holder, focused-app naming (Shell extension then xprop)
│   ├── hotkey.rs       hotkey parse and match, the shortcut registry, ProcessKeyEvent entry
│   ├── prop.rs         panel menu build and PropertyActivate, settings spawn through systemd-run
│   ├── picker.rs       app-rule picker: an IBus lookup table at the caret
│   ├── emoji_picker.rs emoji picker: the same menu shape, type to search
│   └── x11.rs          xprop naming and the seen-clients cache the GUI reads back
├── transport/          the BackendOps trait (whitelist: Backspace and Delete) and its
│   │                   implementations, selected once per session
│   ├── uinput.rs       kernel /dev/uinput backend, the universal fallback
│   ├── xtest.rs        X11 XTest backend
│   ├── wlr_vk.rs       zwp_virtual_keyboard_v1 backend for Hyprland and wlroots
│   ├── libei.rs        libei backend through mutter's direct API
│   ├── libei_portal.rs xdg-desktop-portal RemoteDesktop acquisition
│   ├── ei_sys.rs       runtime libei FFI surface
│   └── mod.rs          selection walk, preference order, denial caching
├── engine/             protocol-free state machine: keys → Actions
│   ├── mod.rs          state, mode resolution, client and app naming, backspace, resets
│   ├── process.rs      the key path: Off, URL and emoji bypass, Flow, word-end rewrite
│   ├── surrounding.rs  surrounding-text report ingest, verify and repair, sync from reports
│   ├── retone.rs       committed-word retone (caret walk, report-gated)
│   ├── adaptive.rs     adaptive wait when injected echoes arrive late
│   ├── scoring.rs      next-word ranking and the evaluator's stupid-backoff contract
│   ├── helpers.rs      shared helpers, including the forwarded-delete mode test
│   ├── digit_debug.rs, digit_probe2.rs, x_probe.rs,
│   │   keys_workload_probe.rs, backspace_probe.rs
│   │                   test-only probes and the tests_e2e/keys-test replay
│   └── tests/          unit tests grouped by topic
├── gui/                GTK4 settings window behind the gui feature
│   ├── mod.rs          window state, save funnel, combo index helpers
│   ├── build.rs        window and page construction
│   ├── content.rs      sidebar, page stack, search
│   ├── pages/          the 12 sidebar pages (typing, tone, tune, macros, emoji,
│   │                   rules, panel, hotkeys, experimental, other, debugging, about)
│   ├── menu_editor.rs  panel popup designer
│   ├── rules_editor.rs app-rule list editor
│   ├── hotkey.rs       shortcut capture and keycap display
│   ├── pick.rs         the shared picker widget
│   ├── text.rs         gui-content.toml and gui-content.en.toml lookup
│   ├── widgets.rs      shared row and widget helpers
│   ├── log_decode.rs   debug-log line decoding for the viewer
│   ├── log_tail.rs     byte-capped tail of the debug log
│   ├── debug_report.rs copyable install report
│   ├── engine_probe.rs what can be learned about the engine from outside it
│   ├── latency.rs      keystroke latency read back from the engine log
│   ├── machine.rs      distro, kernel, desktop and IBus version
│   ├── update_check.rs and update_install.rs  release check and package update
│   └── tests/          widget scenarios grouped by topic
├── bamboo_wrapper.rs   only module touching bamboo-core; diffs its own last_output
├── appname.rs          the name an App Rule is written with
├── app_tuning.rs       per-app overrides inside config.toml
├── macros.rs           macros.toml in ~/.config/ibus-mangrs/
├── emoji.rs            embedded table plus the user's emoji.toml
├── learn.rs            pick-driven personalization from picked candidates
├── predict.rs          mmap'd n-gram prediction model
├── suggest.rs          suggestion table and cached built-in rows
├── config.rs           config.toml, shared by engine and GUI, with legacy migration
├── golden.rs           golden tables through the real engine, test only
├── harness_test.rs     test-only stand-in application and its regression tests
├── ibus_prop.rs        IBusProperty and IBusPropList encoding for the panel menu
├── ibus_text.rs        GVariant encode and decode for IBusText and IBusAttrList
├── keymap.rs           X11 keysym to char, modifier masks
├── uinput.rs           single-key virtual keyboard for Backspace and selection keys
├── backup.rs           backup and restore of config, macros and emoji table
├── debug_log.rs        three-tier debug log at ~/.cache/ibus-mangrs/debug.log
└── user_dirs.rs        user config, cache and data directory resolution
```

The three unit-test trees under src/server/tests/, src/engine/tests/ and src/gui/tests/ group tests
by topic; mod.rs holds imports and the module list, support.rs holds shared builders and helpers.
The tests_e2e/ directory holds the black-box integration suites that drive the real release binary
over a private D-Bus session: e2e_*.rs files are separate test targets declared in Cargo.toml,
common/ holds their harness, and tests_e2e/e2e/run.sh runs them. One unit test
(engine::keys_workload_probe) reads the tests_e2e/keys-test fixture; keep that fixture in the repo.

## Configuration reload and the preedit contract

EngineHandler::maybe_reload_config stats the config mtime at most once a second and re-baselines
after the engine's own saves so it never reloads itself. Reload happens from three paths:

1. key events, where ProcessKeyEvent checks the gate first;
2. the run loop, where Server::run calls the same gate on every pass outside message dispatch, so a
   mouse-only GUI edit applies with no key event;
3. FocusIn, where every focus change re-reads the config.

The settings window has no D-Bus channel to the engine. It writes config.toml, and the run-loop
pass makes any GUI edit land within about a second. The reload applies the config and refreshes the
panel menu with per-item UpdateProperty for every item. GNOME ignores a mid-session full
RegisterProperties call, so only UpdateProperty updates the displayed state; a fresh
RegisterProperties stays on the FocusIn path where the panel rebuilds its menu.

Action::UpdatePreedit is sent as UpdatePreeditText(text, cursor, true, mode) with mode 1
(IBUS_ENGINE_PREEDIT_COMMIT; 0 is CLEAR). When a client resets its input context, GTK commits the
preedit string it is currently showing instead of clearing it. ibus's IM module does this in
ibus_im_context_clear_preedit_text, which emits the commit signal when preedit_mode is
IBUS_ENGINE_PREEDIT_COMMIT; reset, focus-out and the GTK button-press handler all call it. The
engine must honor that:

- The engine's own Reset and FocusOut handlers drop the composition without committing it
  (drop_pending_word): the client already committed the word, and committing it again would
  duplicate it. Reset still sends HidePreedit. FocusOut and FocusOutId send no signal at all
  (Engine::focus_out calls drop_pending_word(false)), because a HidePreedit would arrive before
  the client commits and wipe the word it is about to commit.
- FocusOut and FocusOutId must not touch the wrapper's enabled flag. Focus events can be coalesced,
  so a FocusOut whose FocusIn never arrives would leave every later key PassThrough. Only Disable,
  the panel toggle, sets enabled to false; FocusIn and Enable restore it from the config.
- The client commits whatever the preedit displays, so the preedit shows the macro expansion when
  the raw keys are a macro key (Engine::preedit_text). Otherwise a click would commit the raw
  shorthand instead of the expansion.
- A shorthand lands on its last key without waiting for a space, in every mode: the engine
  replaces the word as soon as the typed keys complete a macro key, unless a longer key starts
  with them (so `tks` stays typeable beside `tk`). Backspace right after that expansion erases it
  and puts the raw keys without the last one back as the live word (`tks` to `thanks`, Backspace
  to `tk`); any other key closes that door.
- For the same reason the preedit shows the auto-restore to raw keys of a non-Vietnamese word. That
  restore uses the prefix verdict, so a still-valid prefix like đuo stays composed instead of
  flashing the raw keys.
- HidePreedit keeps mode 0 (CLEAR), so hiding at a word end never commits the old word.

## Engine invariants

These rules were earned by real crashes or corrupted text. Keep them when changing the code.

### Delete transport

Protocol DeleteSurroundingText to a client whose buffer the engine never received segfaults mutter
in g_utf8_offset_to_pointer and logs the user out of GNOME. The hard rules are:

- Never protocol-delete without both the IBUS_CAP_SURROUNDING_TEXT capability and an actual
  surrounding-text report, and clamp every delete count to what the last report says exists. The
  one exception is x11_delete_without_report, on by default and still switchable, and it applies
  only to a direct, non-relayed client: that client applies the delete in its own process, where
  GTK clamps it and the mutter crash cannot happen. Relay contexts and unnamed contexts always
  need the report through Engine::protocol_delete_ok.
- Never protocol-delete or repair-delete on relay clients such as gnome-shell, mutter and fake.
- Clients without surrounding-text data, or proven to swallow the protocol delete, get real
  Backspace presses through the session's injection backend. The uinput pacing defaults are 5 ms
  between presses and 5 ms after a rewrite. An app caught swallowing one delete is remembered for
  the rest of the session, so walking back into it does not wreck another word. A click resets the
  input context and forgets what was learned.
- When injecting, defer the commit until the injected-key echoes arrive (pending_injected counts
  them) or the watchdog window expires. A synchronous commit outruns the compositor path and the
  accent flashes then reverts. RewriteByBackspace presses k plus extra keys and then re-commits the
  common suffix so the deletion lands correctly mid-word.

### Burst handling

Every injected batch arms the per-burst echo watchdog. Each expected echo re-arms a deadline
(pacing plus grace, where the grace defaults to the engine's 5 ms echo-stale window), and an
expired deadline treats the burst as lost, flushes what is safe, and logs once. Keys typed while a
burst is in flight are buffered and replayed in order once it completes, inside the focus-freeze
gate, so a settling burst never replays to the wrong window.

A focus-out mid-burst or with a live word defers the reset for FOCUS_BOUNCE_MS (100 ms). A
same-client FocusIn inside the window resumes the composition untouched. A real switch aborts it and stashes the in-flight rewrite
(StashedRewrite) for reconciliation against the next focus's surrounding-text report within 2 s:
a match repairs, a mismatch drops, and both are logged.

| Client type | Transport |
|---|---|
| GTK3 and GTK4 Wayland relayed clients that report surrounding text | Protocol delete |
| Chrome and Electron clients that report text and drop deletes | Protocol first, injected Backspaces after a drop is detected |
| X11 and XIM apps with no surrounding text and no caps | Injected Backspaces by default; forwarded Backspace avoids the device |
| gnome-shell, mutter and fake relay contexts that do not accept typing | Forwarded Backspace through IBus, or no deletion when the mode does not rewrite |
| Any client with Forward Backspace selected | Backspace key events forwarded through IBus, which works on a Wayland relay where injection is banned |

### Flow on a GNOME relay

Injected keys, echoes, deletes and commits all reach the relayed app, but the commit channel and
the key events can arrive out of order. Two rules make the order safe by construction. First, the
rewrite commit is parked for ECHO_APPLY_GRACE_MS (20 ms) after the last echo of its batch was
forwarded, and the main-loop tick emits it; a forced flush on focus change ignores the deadline.
Second, the word-end terminator travels inside that parked commit. A forwarded terminator raced
ahead of the Backspaces and the erase ate it; an injected terminator's echo press never returned
through the relay's ibus path and left phantom navigation echoes that deferred later commits until
the next space.

Flow's per-key display uses the same park. Each key's diff (injected deletes plus one parked commit
per in-flight batch) is emitted flow_per_key_delay_ms (default 5) after the last key, so marks
appear per keystroke instead of at word end. Backspace lands that batch first. The experimental
atomic route (flow_atomic_rewrite, on by default) rewrites with one protocol delete plus one
commit in the same dispatch, so it must not share a frame with any commit of ours. A flushed batch
and the delete reach a client on separate channels, the commit can lose that race, and the deletes
are then counted from text nobody shows. flush_shares_frame blocks the atomic route for the key
whose frame follows a tick flush; that key takes the ordered per-key route. Enter still ends a Flow
word through the editing-key reset path.

### Stale surrounding reports

Fast typing can make a surrounding-text report predate a commit. Reports are classified by content:

1. actual ends with tail: healthy, no repair;
2. extra characters right before the common suffix: repair with a delete or injection;
3. actual contains tail as a substring because the app inserted around the word, such as Chrome
   suggestions: rebuild the composition from the real text with rebuild_from_text, safe because
   the wrapper diffs its own last_output;
4. tail not in actual: ignore silently, because the report is stale or the user deleted text.
   Treating this as an app edit used to tear down the composition and eat characters. Reports
   where the word is not adjacent to the caret (more than 2 characters away, such as Chrome's
   search bar) fall here too.

### Screen state after a forwarded Backspace

note_backspace_forwarded updates the screen model. last_char and the capitalize window describe
the application's buffer, not the engine's belief. Every Backspace the engine forwards, whether no
composition is active, a uinput mode is active, or no delete transport exists, updates them:
last_char follows the shrunk tail, the URL-bypass and emoji-shortcode forwarders mirror the screen
exactly, and it stays empty when the context is unknown. The pair features keyed on last_char
(-- to em dash, double space to period, the : emoji arm) must never fire on a deleted character,
because the rewrite would pair against text that is no longer on screen and its paired delete eats
a real character in front of it. The emoji arm pushes the opening : into tail only when it is
really on screen; re-arming from a stale last_char gave the rewrite a phantom : in its delete
count. Backspace also clears the pending word capitalization, so a restored earlier word does not
inherit the capital of the word just erased (`a.b`, two Backspaces, space stayed `a `). Flow's pair
rewrite also requires the last key to match when the only base is the landed
region: deleting the word between a space and the next space keeps two spaces, like the inline
modes, instead of making a period.

### Committed-word retone

The retone_committed feature (RetoneMode, off by default on the Tones & spelling page) repairs a
committed word's mark instead of starting a new word when a tone key is typed with the caret
inside or right behind it. Every rule below protects text already on screen:

- The key goes to the application as plain text (Action::Forward plus a PendingRetone). The rewrite
  happens only when the report that follows the key holds that key as the character right before
  the caret; the word and the delete count are read from that same report. Deleting on the engine's
  belief ate wrong characters when a stale report described another word, and a word carrying a
  multibyte character lost too many characters in GNOME Text Editor.
- Nothing before the key may be compared. A click's report can carry the caret from before the
  click, and an application's report window can change between reports, so full-text diffing
  refuses valid clicks and the caret index in a pre-key report means nothing.
- An arm from a click (Reset) skips the word-at-caret check. An arrow key's report is truthful,
  so it requires a word at the caret; the caret may stand still at the word's end (`chao` + Right
  + `s` -> `cháo`) and still counts as putting it there. A caret before the word's first letter
  (`|chao`) is the word's start, not inside or after it, and never repairs it.
- Any editing key, Reset, focus change or another character drops the arm and the pending key; an
  arm that outlived Enter would let the first letter of the next word through as plain text.
- Inside a word the letters after the caret belong to it, so the delete starts before the caret
  (DeleteSurrounding with a negative offset). Key transports press Backspace at the caret and
  cannot reach those letters, so a client proven to drop the protocol delete is skipped with
  buf retone skipped why=no_reaching_delete.
- A relayed client (gnome-shell/mutter, Chrome on Wayland) puts the caret one character early after
  that negative-offset delete, so the commit landed before the space (`xin cha|fo` + `f` became
  `xinchào  các bạn`). On a relay context with a working protocol delete the retone walks the
  caret to the word end first (ForwardRight(after), log line buf retone caret=end n=…) and deletes
  the whole word as a plain before-caret delete; the chosen caret option then moves it from there.
  The delete and commit wait for the report that shows the moved caret: the relay forwards keys
  on another channel than the protocol delete, and deleting in the same batch could arrive while
  the caret sat inside the word and be dropped (`xisnxín chào các cậu`). Direct clients keep the
  negative-offset form.
- Terminals are out of reach: an arrow key moves readline's cursor, but the emulator never sends
  SetSurroundingText and its capability word omits the bit, so there is no report to hold the key.
  A click there selects text instead of moving the cursor, so no Reset arms either. Log line: buf
  retone skipped why=no_report ok=0.
- Qt apps reach it: Kate over Wayland reports per keystroke and honors the protocol delete,
  offset form included (del mode=surrounding offset=-2 n=4 for a caret inside the word), so the
  feature is not GTK-only.
- Announcing the bit is not the same as reporting. ONLYOFFICE's focused client declares the
  surrounding-text bit and sends no st line at all, like Chrome in Docs. The log's honest evidence
  is a missing st line in the client's whole segment, not the capability word.
- Canvas editors are out of reach and not a bug. Google Docs in Chrome reports either its whole
  document as a selection, which the rule above drops, or a lone underscore from the hidden
  textarea, never a caret-aligned window around the caret, so there is no word to repair. Log
  line: buf retone skipped why=no_key_at_caret ok=0 key=…
- The row has four choices (RetoneMode): Off, Mark, MarkLineEnd, and KeepPosition. Every active
  choice repairs a caret inside or at the end of the word, never at its start, and the old
  retone_scope key is gone. A file from the on/off era holds true or false and still loads through
  retone_mode_from_toml, because a type mismatch would send the whole config back to its defaults.
- Mark leaves the caret at the end of the repaired word. MarkLineEnd walks the caret to the end of
  the line with forwarded Right presses (Action::ForwardRight, evdev keycode 106). KeepPosition
  walks it back over the word's letters after the caret with forwarded Left presses
  (Action::ForwardLeft, evdev keycode 105), returning to the place the user typed. Nothing in the
  protocol moves a caret, and the arrow presses stop at the line ends by themselves. The line-end
  count is the report's characters from the rewritten run's end to the next newline, so a truncated
  report window or a soft wrap can only under-count. The commit lands before the keys on the same
  connection, which keeps the order.
- The mark is recomputed on the word's untoned base through a scratch BambooWrapper
  (retrack_from_screen). Rebuilt from the toned screen, the re-encoder spells the old mark into the
  raw keys and the key appends a letter. Only the mark may change, and the MsLayout and VNI-French
  presets keep plain typing. Log lines: buf retone mode=… click=… pending=1 and buf retone len=…
  mode=confirmed.

### bamboo-core and charsets

bamboo-core has several quirks the wrapper must handle.

- Its EditDelta is relative to internal prev_preedit, which remove_last_output_char does not
  refresh, so the key after Backspace deletes an already-gone character. The wrapper diffs
  last_output instead.
- After a tone mark is undone, the internal state stays poisoned and the next key resurfaces a
  hidden character. The wrapper uses the displayed output_override and falls back to raw keys for
  that word.
- A digit under Telex or VIQR clears the entire composition. Digits and underscore are word
  terminators intercepted in bamboo_wrapper before the engine sees them, and bracket keys stop
  being terminators while bracket mode is on. bamboo's own handling would delete the
  already-committed word.
- Telex w transforms the adjacent vowel (u to ư, o to ơ, a to ă); aa, ee and oo give â, ê and ô;
  aw gives ă; there is no automatic uo to ươ. VNI digits go right after the vowel they transform
  (6 gives â, ê or ô; 7 gives ơ or ư; 8 gives ă; 9 gives đ; tones are 1 to 5). Microsoft layout is
  append-style (ti3ng8 gives tiếng) and cannot type đ from d.
- auto_correct, on by default, reverts invalid intermediate syllables. When a VNI-family digit
  cannot extend a complete syllable, the revert resurrects digits consumed as marks unless the
  kept-composition guard handles it. The wrapper's kept_composition guard covers the older
  raw-revert shape and the current shape, sets the flag for the digit-mark presets (VNI, Telex +
  VNI, Telex + VNI + VIQR), and applies on all three raw-replay paths (process_char, the Backspace
  recomposition, replay_raw).
- Extended finals allow g, k, h and nk to stand in for ng, c and nh, so a tone lands the same
  before or after the final. Extended onsets add rare loanword onsets: off keeps z and p words out
  and f, j and w unable to start a syllable; zp lets z and p compose; fjw adds f, j and w through
  bamboo-core's extended onsets; all combines the four. Because a word starting with f, j or w can
  then compose, should_auto_restore refuses those English prefixes and puts the raw keys back.
- Two verdicts drive the wrapper. is_valid_word gates macro expansion, and is_valid_prefix, which
  also accepts a still-extendable state like đuo, drives auto-restore of non-Vietnamese words.
  Both live verdicts (BambooWrapper::is_valid and is_valid_prefix) also count abbrev_fixed, the
  same verdict Outcome::Finish carries, so an abbreviation such as ddc to đc shows and commits as
  đc on every word end, including a caret move or a click.
- The suggestion table and the auto-restore rules keep English words raw at word end. The wrapper
  reads letters lowercased for shape checks, so an uppercase English word gets the same verdict as
  a lowercase one.

There are 11 charsets from bamboo-core::encode_charset: Unicode (default), NFD, TCVN3, VNI, VIQR,
VISCII, VPS, CP1258, BKHCM, and two Vietware variants. Encoding applies to text sent to the
application through Action::Commit and to the preedit display built by preedit_display; the
internal composition stays Unicode. Legacy encodings change the character count (for example VNI â
becomes aâ), so the whole current word is rewritten with a correct delete count instead of
replaying the Unicode delta. Unicode keeps the delta path.

## IBus protocol facts

These facts were verified on the wire. Do not re-derive them.

| Fact | Detail |
|---|---|
| Bus | Private bus of ibus-daemon, not the session bus. Connection::open_private(addr) then conn.register(); open_private skips Hello, and every call fails AccessDenied without register. Address comes from IBUS_ADDRESS, else the newest ~/.config/ibus/bus registry file |
| Minimal bus | The bus is served by ibus-daemon itself, not a full dbus-daemon: bus-management methods such as GetConnectionUnixProcessID do not exist, and generic method calls from an arbitrary peer to the engine name may go unanswered |
| Method replies | Answer from the message filter with replace_message_callback and return true to claim. A later MsgHandler reply is too late because libdbus already answered UnknownMethod; registering an object path is worse because its vtable swallows the message |
| CreateEngine | Returns an object path. Sending a string makes the daemon fail to build its proxy with only a GLib critical, and the engine never starts |
| FocusId and ActiveSurroundingText | Booleans on the wire (g_variant_get_boolean in engineproxy.c). Another type makes the daemon warn and fall back. FocusId true makes the daemon send FocusInId(s path, s client), the only way to learn which app is typing |
| Client ids | gtk4-im:<prgname>, gtk3-im:<prgname>, and fake for the daemon's hotkey context. Every XIM client uses the hard-coded xim id because ibus-x11 creates all input contexts with that name, so it names no app; the extension or xprop names those for App Rules (Engine::client_name_is_opaque). fake may interleave between real apps; Engine::set_client ignores it and resets only on a real client change. Clients that send neither FocusInId nor a name stay unnamed |
| DeleteSurroundingText | Signature (iu), signed offset and count, with no variant wrapping; other signals wrap arguments in v |
| IBusText | `('IBusText', @a{sv} {}, 'str', ('IBusAttrList', @a{sv} {}, [attrs]))`; the incoming string is tuple field 2 in ibus_text::text_from_variant |
| SetSurroundingText | Signature (v text, u cursor, u anchor) on the engine object; the only data source for Surrounding mode. The engine must emit RequireSurroundingText on Enable and FocusIn or GTK IM modules never send it |

### Property menu

- RegisterProperties(v) and UpdateProperty(v) are signals the engine emits on its own object path;
  the daemon relays them to the panel. The click comes back as the method PropertyActivate(s
  name, u state).
- RegisterProperties is re-emitted on Enable and FocusIn only. Every other change reaches the panel
  as per-item UpdateProperty: clicks, hotkeys and config reload. GNOME ignores a mid-session full
  re-register, so the menu kept stale check marks until re-focus when the reload used
  RegisterProperties. The reload fix is the per-item update.
- GNOME Shell sends one call per item of a clicked radio group: the picked item is CHECKED and
  every sibling is UNCHECKED. Ignore UNCHECKED; honoring them made the last sibling always win.
  After a click, re-emit UpdateProperty for every child of the group or the previous check mark
  persists.
- Clicking any item closes the whole popup because popupMenu.js calls itemActivated. An engine
  cannot open the panel popup itself, so there is no mode menu hotkey.
- The popup is user-designed: config.menu is a tree of config::MenuNode entries (toggle, radios,
  action, separator, folder), edited in the settings window. Folders nest one level; a deeper
  folder is skipped at build time, so a hand edit cannot render an unusable popup. The three radio
  groups (charset, method, display) are editable folder menus whose children list the entry keys
  they show, in order. A design saved without children shows what the group showed before the
  tree (every entry, or the menu_modes selection for display), and an empty display fallback skips
  the group rather than rendering an empty submenu. An absent, empty or unparseable design falls
  back to Config::default_menu(), the shipped shape: About, separator, the Vietnamese on/off
  toggle, the three full radio groups, the quick settings folder built from quick_menu, and
  Settings. Unknown toggle keys, radio groups, actions and entry keys are skipped. The toggle
  registry ibus_prop::QUICK_TOGGLES is the single source for toggle building and PropertyActivate
  handling; position and folder are irrelevant to click routing.
- The editor lives collapsed on the Panel menu page. It refuses to remove the last top-level entry
  because the popup must never end up empty, and it removes an emptied group or folder with its
  last child.
- IBusProperty is a 12-field tuple: `('IBusProperty', a{sv} {}, key, type, label:v, icon:s,
  tooltip:v, sensitive:b, visible:b, state:u, sub_props:v, symbol:v)`. Types are NORMAL 0, TOGGLE 1,
  RADIO 2, MENU 3 and SEPARATOR 4; states are UNCHECKED 0 and CHECKED 1. IBusPropList is
  `('IBusPropList', a{sv} {}, av [props])`.

## Configuration

The config file is ~/.config/ibus-mangrs/config.toml, a TOML file shared by the engine and the GUI
and hot-reloaded without an IBus restart. It migrates legacy unikey and r-unikey config
directories. Old mode values and old switch shapes migrate at parse time, and unknown keys are
ignored.

Core keys cover enabled, method (telex, vni, viqr, microsoft, telex2, telexvni, telexvniviqr,
vnifrench, telexw), mode (preedit, surrounding, flow, forwardbackspace, off), charset, tone style,
free tone marking, auto-correction, extended finals, extended onsets, backspace behavior,
abbreviations, URL bypass, w to ư and bracket transforms, em dash, auto-capitalize, double space to
period, macros, emoji, language, hotkeys, hidden underline, reopening words from saved state,
per-app rules and per-app tuning.

The text and macro keys are bypass_url, w2u, bracket, em_dash, auto_capitalize, double_space_period,
macro_enabled, macro_timing, capitalize_macro, macro_in_off_mode, macro_expand_valid_words,
time_format, date_format, language and emoji_enabled. macro_timing selects how a shorthand appears:
preview (default), instant, word_end or preview_after_backspace. bypass_url keeps raw typing inside
a real URL (a :// scheme or www., through the sentence boundary) with no marks and no macros; prose
punctuation never starts a bypass. time_format and date_format use chrono strftime syntax. language
selects the settings window language; the engine ignores it.

The input-method family includes macro preferences and typography switches from the method table;
the engine applies the selected method and charset through bamboo_wrapper, and commits only encoded
text.

Hotkeys and menu keys are cycle_mode_hotkey, enabled_hotkey, app_rule_hotkey, emoji_hotkey,
custom_hotkeys, quick_menu, menu_modes and menu. custom_hotkeys hold a key spec and an action from
the fixed list of 18 functions plus the experimental switches that are on. quick_menu and
menu_modes are the defaults used when the popup has no children for those groups. menu is
Option<Vec<MenuNode>>; the panel menu behavior is described under Property menu.

Per-app rules use [[app_rules]] entries with pattern and mode. Per-app timings use
[app_tuning."<pattern>"] blocks; an unset key falls back to the global value, so an untuned app has
no block and clearing the last key removes it. The engine resolves the app rule and its tuning at
focus, inside the cached rule lookup, and every timing getter reads the per-app value or the global
fallback. Nothing is parsed on the key path. The two parked timings (echo_stale_ms and
idle_commit_ms) take per-app numbers too, with no separate on/off switch.

The timing and pacing keys are backspace_interval_ms, post_delay_ms, unicode_channel,
echo_stale_ms, adaptive_wait_enabled,
idle_commit_ms, flow_per_key_delay_ms, flow_backspace_restore_delay_ms, echo_apply_grace_ms,
key_delete_grace_ms, focus_bounce_ms, marker_wait_ms and forward_repeat_delete. unicode_channel
accepts only the commit channel; the removed clipboard value parses as commit. echo_stale_ms sets
the lost-echo window used by the injection modes, defaults to 5 ms and widens itself to the
measured echo round trip plus 5 ms; too small risks lost characters, too large delays words.
idle_commit commits a paused preedit word after idle_commit_ms of no keys; 0 turns it off and is
the default. The old echo_stale_enabled and idle_commit_enabled keys are still parsed but do
nothing.
flow_per_key_delay_ms paces Flow's per-key display only, while the server-side rewrite parks stay
on the built-in constants. flow_backspace_restore_delay_ms waits out the user's Backspace before
the deferred Flow screen correction. echo_apply_grace_ms parks a rewrite commit after the last
echo of its batch; key_delete_grace_ms is the same park for a client whose reports never described
our word. focus_bounce_ms waits for a context to come back after FocusOut. marker_wait_ms pauses
between the trial dot marker and the Backspaces behind it. forward_repeat_delete sends a held
Backspace's repeats as the engine's own key event behind a compositor relay.

The interface keys are dodge_inline_autocomplete with autocomplete_fix, nav_key_while_preedit,
x11_delete_without_report, preedit_for_xim, reopen_last_committed, hide_underline,
keep_repeats_raw and show_toasts. dodge_inline_autocomplete is on by
default: keys go straight to the app while a browser's inline completion is visible, so a rewrite
delete cannot land on it. autocomplete_fix selects the address-bar fix used while that switch is
on. nav_key_while_preedit chooses forward, swallow or replay for the first navigation key while a
preedit commit is pending on a relayed context; unknown values behave as forward.
x11_delete_without_report and preedit_for_xim are compatibility switches; both default to on so a
fresh install aims to serve X11 and XIM clients. With x11_delete_without_report on, a client that
swallows the protocol delete pays a one-time echoed character on the first word instead of a
mangled word.

The debug keys are debug_log (decision tier), debug_log_text (typed-text tier, effective only while
debug_log is on), debug_log_keys (key-event tier, only while debug_log is on), debug_log_paused
(writer stops, file stays as it is) and debug_hide_text (GUI-only copy switch, remembered so the
window opens as it was left). show_toasts is GUI-only; the engine never reads it. The exact
meaning of each log tier is in the Debug log section.

### Adaptive wait

adaptive_wait_enabled (default true, its own row on the Typing tuning page) lets engine::adaptive::AdaptiveWait
add up to 30 ms to the parked graces (echo_apply_grace_ms, key_delete_grace_ms and post_delay_ms)
and up to 3 ms to backspace_interval_ms when an injected Backspace's echo comes back late. The
rules are:

- The round trip is counted from the first key of a burst, not the last, because the last key is
  always fresh and hid the lag that matters.
- Only a burst of two or more injected keys teaches anything. A single key is jitter and merely
  marks the rewrite as not calm so it cannot decay the wait either.
- One learner exists per rule pattern, keyed like rule_tuning; apps no rule covers share the empty
  key, so a slow app cannot slow every other one down.
- A round trip of at least 15 ms is lag: extra becomes the larger of extra plus 5 and the round trip
  rounded up to 5 ms, capped at 30 ms, giving six levels. A step is given back per five
  calm rewrites.
- The user's value, per-app included, is the floor. No wait passes ADAPTIVE_TOTAL_MAX_MS (200 ms);
  a value that large is the user's choice, not a machine lag.
- A lost echo teaches nothing; echo_stale_ms answers that case. The extra lives in RAM only:
  switching off or restarting the engine resets it.
- Every move writes one adapt line (extra, round trip, why=roundtrip or calm, burst size)
  when debug logging is on. The Debug page's slow-machine row reads the newest one because the
  window cannot read the engine's memory.

### Per-app overrides

app_tuning::Tuning holds the timings and the typing switches and choices an app may differ in.
Tuning::apply_to lays them over a clone of the global Config. The engine keeps the global config
in base_config and, when the focused rule changes in client_rule_mode, calls apply_rule_overrides,
which sets the wrapper (bamboo_config and method), the flags it reads per key, and set_charset.
That runs once per focus change, never in the key path, and only when a rule actually overrides
something. Engine::new alone leaves the wrapper as the caller set it (base_ready). Anything the
engine does not read per key is not offered in the window, so a row that changes nothing cannot
exist.

### App menu tune row

The app-rule picker opens from Shift+~ (app_rule_hotkey) as an IBus lookup table. The table travels
with per-row labels (picker_labels): one digit per row, the tune row included. Digits 1 to 9 pick
their entry, the tune row's own digit opens the timing window, and 0 picks the last mode. Its last
row, Tùy chỉnh (PickerKey::Tune, the s shortcut, or Enter on the row), opens the focused app's
per-app timing window instead of picking a mode. The engine cannot pass arguments to a
single-instance settings window, so it writes a one-shot
~/.config/ibus-mangrs/tuning-request (epoch and pattern, TTL 10 s, removed when taken) and spawns
-gui --tuning-window. That flag builds the widgets read() needs but presents only the dialog, and
the process quits when the dialog closes unless the settings window is open, so the dialog
flushes the save itself on close (spin update(), then save_all()). A normal second launch leaves
main-window-request; the popup process consumes it and builds the settings window, and closing
the popup keeps the process alive while that window remains open. With the settings window
already open, its 500 ms poller takes the request and opens the dialog over it. When there is no app to name (no extension), the row opens
the window on --page=tune instead, since the whole table is the only global editor.

The two parked timings (echo_stale and idle_commit) and the adaptive wait sit outside the
experimental gate: their rows are on Tuning and the engine reads them as plain settings; idle
commit turns off at 0.

### Experimental gate

experimental_features (default false) is the master gate for flow_report_wait,
forward_report_delete and preferred_backend only. With the gate off the engine forces those three
to their shipped defaults (both waits and report-delete off, backend auto); saved values stay in
the file and reapply when the gate opens, and the GUI locks the three rows and shows the defaults.
A per-app override applies even with the gate shut. The other former trial switches graduated and
read their config values directly: flow_per_key_delay_ms, flow_backspace_restore_delay_ms,
nav_key_while_preedit, macro_expand_valid_words, keep_repeats_raw, suggest_words, suggest_language,
flow_atomic_rewrite, retone_committed and wholechar_restore.

preferred_backend selects auto or a named injection backend. auto keeps the session matrix; a named
backend leads the selection walk and the matrix falls back when it cannot build. The wholechar_restore
value deletes like wholechar, except one Backspace right after a key that took a mark off
(chào + f gives chaof, cậu + j gives câuj, ấm + a gives áma) pops that key so the mark returns
first. The wrapper flags it in the same place the tone-only undo is detected, and the flag is one
shot. The digit-mark and English-word rules described under bamboo-core apply here as well.

### Reopening a landed word

reopen_last_committed (default true, on the Typing tuning page) is global only and sits outside
the experimental gate. At a clean word end the wrapper commits through bamboo-core and stores the
raw user keys; it also turns bamboo-core's full-text tracking off because MăngRS never reads
retained full text. reopen_screen tries Engine::reopen_from_stash (wrapper.reopen_last_committed)
first, which rebuilds the composition from bamboo-core's saved transformations when the output
still matches the screen, and falls back to retrack_from_screen otherwise. The stash is skipped
when the word holds an output override, undo, literal tail, abbreviation fix, kept composition,
reverted live state, screen raw state or deferred repeat state.

### Flow Backspace handling

A Backspace on a committed word first tries the saved last-committed state when reopen_last_committed
is on (see above), then falls back to re-tracking the shortened screen (retrack_from_screen), so the
next mark key keeps editing the word. A key that undid a mark (chào + f gives chaof) is handled by the
wrapper with the user's Backspace setting exactly like the inline modes: ToneFirst, UnikeyWalk and
WholeCharRestore pop the key and the mark returns; WholeChar deletes a visible character. The
screen correction is deferred by flow_backspace_restore_delay_ms (default 1 ms; 0 means the first
main-loop wake): the user's own Backspace deletes, and the engine rewrites the region from the main
loop. The correction cannot be emitted with the key because injected presses during key handling
never reach the app; the server reports the Backspace key-up (note_backspace_released) and the tick
fires only when the key is up, with a fallback if the release is missed. If another key arrives
before the delay ends, the pending correction folds into that key's normal compose delta with no
extra injection. When the Backspace model takes a trailing tone key back ("Khôi phục phím"), a legacy-encoded marked letter counts as one screen character rather than its encoded width,
so `boy1` Backspace gives `boy`; erasing the whole encoded letter ("Khôi phục dấu")
keeps the width and holds the extra injected Backspace until the key release, because a relay
drops an injected press sent while Backspace is down (`ins ok=0 why=echo_stale`, leaving `boy` for
`bo`). When the client accepts the protocol delete and its report holds at least the erased width,
the pressed key is consumed and one DeleteBefore removes the whole encoded letter in the same
dispatch, with no wait for key release. ToneFirst and UnikeyWalk measure the shortened screen by
popping the trailing raw key instead of a fixed width, so a lone Telex 2 `]` or `w` drops both
characters of its VIQR letter (`u+`) while `os` drops only the tone mark. When that pop rearranges
a raw-restored word at the same length (`]d` to ư, VIQR `u+`), the press forwards one Backspace and
queues the correction for the key-release tick, matching the other modes. The same tone-walk branch
also serves an unfinished emoji shortcode candidate after `:`, so Backspace pops one raw key there
too instead of erasing the whole encoded letter.

Erasing into a finished word is a plain delete, one character per Backspace. When the tail is
empty, a Backspace strips one terminator off the landed region without injected presses. When only
a bare word remains behind the caret, it is reopened from the saved state when reopen_last_committed
is on or re-tracked onto the screen (retrack_from_screen) otherwise, and comes back for editing
unchanged, tone included; erasing a terminator is a delete, not a tone edit. A failed rebuild resets the wrapper instead of letting it believe text the screen does not
hold, and a region that composed a real word is never restored over, so deleting text never
resurrects what came before it. Deletes stay inside the word; raw-forwarder spans for URL and emoji
bypass are excluded. The tone edit fires only on the key that undid the mark: undo_in_word stays
set for the whole word, so the engine records the raw-key count at the undo (undo_key_at) and
requires it unchanged; otherwise a plain Backspace in that word re-marked the word instead of
deleting. The same deferred rewrite carries the remove-tone-before choice: a Backspace drops the
word's tone (tùng to tung) instead of losing a screen character (tùn to tùn), and the correction
waits for the key release. It runs only while the wrapper still matches the screen being deleted
from; a cancelled correction leaves the wrapper ahead and the next key's plain path handles it.

### App Rules

An App Rule is a case-insensitive substring match on the focused app's name. The target is
app_name when set (wayland:<wm_class> or x11:<wm_class>, named by the companion Shell extension
first and the X active window through xprop second), and the prgname of FocusInId only when neither
names the app. Only rule matching reads app_name; transport decisions keep using the client string,
so a mutter-relayed client keeps its crash-safe delete handling after being named. Relayed clients
and XIM clients (the fixed xim id) are both named from the extension or xprop; the rest already
carry their prgname in the client id. Config::default ships no rules.

The engine's built-in FALLBACK_NO_DELETE_SURROUNDING list (chrome, chromium, electron, code, brave,
msedge, vivaldi, slack, discord) forces Preedit there because those clients drop the protocol
delete; it is a safety net, not a user rule. The server records seen clients (newest 50) in
~/.cache/ibus-mangrs/clients for the settings window's quick-add dropdown.

### uinput device

/dev/uinput needs udev rule 70-uinput.rules, installed to /etc/udev/rules.d/ by scripts/install.sh
and to /usr/lib/udev/rules.d/ by the PKGBUILD. The installer deletes a leftover 80-uinput.rules.
The session-scoped uaccess access the rule grants is the subject of SECURITY.md. The engine retries
a failed open every 2 s (Uinput::device, RETRY) because the ACL can arrive after the engine starts,
and a cached no-device result would disable injection for the whole session; the server re-checks
the flag on the key path. The device registers only the Backspace and Delete keycodes. This kernel
rejects UI_DEV_SETUP with EINVAL, so Uinput::open uses the legacy path: write a struct
uinput_user_dev straight to the file descriptor, then UI_DEV_CREATE. Forward Backspace needs none
of this because its deletes ride key events forwarded through IBus.

## Injection transports

Modes that rewrite text outside the IM channel (Flow's rewrite, the Backspace fallback for
delete-swallowing clients, the no-report inline rewrites) press real keys through one of four
backends behind the BackendOps trait in src/transport/. The trait's method set is the whitelist:
Backspace and Delete. Committed text always rides the IM channel, so no backend can type text.

| Backend | Reaches | Selected when |
|---|---|---|
| libei | GNOME/mutter 51+ through the direct EI receiver API, and any compositor that offers only the portal through org.freedesktop.portal.RemoteDesktop and ConnectToEIS | last rung of the non-mutter Wayland list, after the prompt-free transports; never auto-selected on GNOME because the held session shows the screen-sharing indicator and mutter 51 can crash when an EI client vanishes |
| wlr-virtual-keyboard | Hyprland and wlroots compositors through zwp_virtual_keyboard_v1 | Wayland, non-mutter |
| uinput | every Linux session through kernel /dev/uinput | preferred on GNOME Wayland; fallback elsewhere, needs membership of the input group |
| xtest | X11 sessions with real Xorg | X11 first choice, needs no device node, so a stock account can type without the input group |

Selection: preference_order() reads the session at startup and walks the list through constructors;
a failing kind is denied. FocusIn is the only config-apply path that re-selects, with denials
cleared; the mtime hot-reload and the panel-property arms apply config without touching the
holder. A healthy held backend is kept wherever the walk reaches its kind, so focus changes and
config saves cannot churn the acquisition behind the caller's back. A dead backend still walks,
and a higher-preference kind still displaces the held one when its constructor builds. The uinput
denial is retried per keystroke because logind's ACL grant can land after spawn, while the other
denials stay sticky until the next FocusIn re-select because their constructors are expensive or
environment-fixed. The mutter-relay injection ban (injection_forbidden) applies at the engine
layer to every backend whose keys the engine injects; the compositor-routed backends (libei and
wlr-virtual-keyboard) are exempt through injection_relay_safe, because the compositor routes
their events, so the relay race the ban guards against cannot arise. libei.so.1 is a runtime-only
dependency loaded with dlopen: the engine builds and runs without it, and the libei backend simply
never activates.

### Autorepeat interaction

Every injected press and release resets the compositor's keyboard-repeat state machine. mutter
tracks the last key event it saw for repeat, so the injected Backspace press steals the repeat
slot and its instant release cancels the timer of the physically held key. A held vowel in a
per-key rewriting mode (Flow, Forward Backspace) reaches the engine as press plus one repeat,
which triggers the mark rewrite, and then silence until release; the engine receives no further
repeats. Held Backspace in an injection-free context keeps repeating, and the same client switched
to Surrounding repeats normally because protocol delete does not inject keys. The engine probe
confirms nothing engine-side stops the repeats: the preedit keeps growing when repeats are
delivered.

Consequence: held vowels freeze at the composed pair (o to ô) in injection-based modes. It is not
fixable engine-side: IBus carries no repeat flag, the first autorepeat is indistinguishable from a
deliberate second press, and dodging the injection would change Flow's delete contract. Do not
synthesize keystrokes to fix it. The workaround is per-app mode selection: clients that honor the
protocol delete repeat normally in Surrounding. The keep_repeats_raw guard (off by default) is the
opt-in workaround: a detected autorepeat (same char, gap of at least 400 ms, then the cadence while
latched) bypasses composition and streams raw letters, so no rewrite and no injection fires during
a hold. In Flow it also holds a same-letter press after a release raw until the key goes up, so a
tap composes on release and a hold streams from its first press. Revisit only if upstream mutter or
IBus changes the rule that IME-synthesized key events must not reset the repeat timer of the
physically held key.

## Security posture

SECURITY.md is the statement of the trust boundary, capabilities and residual risks. This section
lists only what a code change must preserve. The BackendOps method set (Backspace and Delete) is
the security whitelist: adding an operation is a security-relevant change that must come with its
call site and a test update, and the uinput device registers only those keycodes, so the kernel
enforces the same limit on the injection path. Never acquire a privilege larger than what a plain
process of the user account already has, whether that is an IBus engine registration, XTEST or
XRecord, or the hot-reloaded config; the setuid helper design was evaluated and rejected on those
grounds. The debug log's three tiers are described below.

## Debug log

The log lives at ~/.cache/ibus-mangrs/debug.log. It has three tiers. The decision tier (debug_log)
records engine decisions only: cursors, sizes, delete counts and similar values, never typed text,
so it can be attached to a bug report as-is. The typed-text tier (debug_log_text, effective only
while the decision tier is on) adds surrounding-text content and verify diffs for lost or wrong
character reports, and must not be attached to an issue. The key-event tier (debug_log_keys, also
only while the decision tier is on) adds one line per key event (keyval and state) for debugging
the input path itself. Deferred-commit lines record lengths only.

Every line has the form <epoch_ms> <tag> <key>=<value> …, tags are the closed set in
debug_log::TAGS, and ok=0 marks a failure. A unit test walks src/ and fails when a log call's
literal does not open with a tag, so a new line cannot invent a spelling. Identical lines are
collapsed by the writer: the run is written once, and the line that ends it is followed by a
summary carrying rep=<n>. A flip between two states is two lines because the state really
changed. The file is strictly append-only: a reader such as the Debug tab follows it by offset,
so nothing may be rewritten behind it. The file is cleared and restarted past 25 MB, with no older
copy kept. debug_log_paused stops the writer and keeps the file as it is while the tier switches
stay in config.toml. debug_hide_text masks copied report text by default; the eye beside the copy
button exposes it.

Typical questions are answered by one grep:

| Question | Grep |
|---|---|
| What did the delete path do? | grep ' del ' |
| Which transport was chosen, and why? | grep 'ctx backend=' |
| Did a report arrive with the wrong state? | grep ' st ' |
| Why was a commit deferred or parked? | grep ' buf commit=' |
| Which hotkey action fired? | grep 'ctx hotkey=' |
| Every failure, whatever its family | grep ' ok=0' |
| What did the client claim about surrounding text? | grep 'ctx caps=' |
| Does this client drop rewrite deletes? | grep 'mode=swallowed' |
| Did the adaptive wait move, and why? | grep ' adapt ' |

SIGTERM and SIGINT exit cleanly. The process name truncates at 15 characters, so pkill -x
ibus-engine-man matches the engine without matching the shell.

## Testing

The unit suites live in src/engine/tests/, src/gui/tests/ and src/server/tests/, with the golden
tables in src/golden.rs running through the real engine into a simulated application buffer.
src/harness_test.rs and src/harness_test/ hold the test-only stand-in application (buffer, caret,
preedit) and its regression tests. The tests_e2e/ suites are ignored by default and drive the
release binary over a private D-Bus session with a temporary config, never the user's session bus
and never anything outside temporary directories. scripts/gui-test.sh sends GTK scenarios to a
throwaway broadway display; the suite fails when GTK cannot start and when the display is a real
desktop, so a green run means the widgets were built, presented and exercised. Broadway proves the
widgets, not the layout or Wayland appearance. The gate commands and contribution rules are in
[CONTRIBUTING-en.md](CONTRIBUTING-en.md).

## Known quirks

- Defunct systemd-run children can appear in ps. open_settings starts the GUI through systemd-run
  --user so the window survives an ibus restart when the daemon's cgroup is torn down. The engine
  never waits on that helper, so it can linger as a defunct process after it exits; the GUI itself
  is not a child. The plain-spawn fallback without a systemd user manager leaves a direct child the
  same way. This is cosmetic and does not mean the engine crashed.
- NoReply from non-daemon peers is unresolved. A dbus-send from a fresh connection to the engine
  name on the live bus got no reply at all, not even an automatic UnknownMethod, for a private
  method and for Introspect, while the engine polled normally and key events flowed. This was
  observed against a stale engine process; retest after a clean engine restart before relying on
  or ruling out third-party calls to the engine.
- Stale registry files accumulate in ~/.config/ibus/bus/ from past daemons. The one matching the
  running daemon (IBUS_DAEMON_PID inside) is used as the bus address.

## Read next

[FEATURES-en.md](FEATURES-en.md) covers the user-visible behaviour of each feature.
[SECURITY-en.md](SECURITY-en.md) says what the engine is allowed to do and why.
[CONTRIBUTING-en.md](CONTRIBUTING-en.md) covers building, running the gate and sending a pull
request.
