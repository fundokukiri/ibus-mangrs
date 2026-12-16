# Architecture of MăngRS

[Tiếng Việt](ARCHITECTURE-vi.md) | **English**

This describes how the engine is put together, so anyone reading or changing the code knows which
file to open. User-visible behaviour lives in [FEATURES-en.md](FEATURES-en.md), the trust boundary
in [SECURITY-en.md](SECURITY-en.md), and how to send a change in
[CONTRIBUTING.md](../CONTRIBUTING.md).

## What an IBus engine is

ibus-daemon runs ibus-engine-mangrs as a child process of the user. That process owns the bus name
org.freedesktop.IBus.mangrs and registers an engine called ibus-mangrs, which must match
data/system/mangrs.xml. If the three names disagree, the daemon never starts the engine and reports
nothing.

The GTK4 settings window lives in the same binary: running ibus-engine-mangrs -gui opens the window
instead of running the engine.

## Three layers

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

## The path of one key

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

The effective mode is resolved once per word and held until the word ends, so a focus change in the
middle of a word does not change how the rest of it is handled.

## Five modes, five contracts

| Mode | Contract | Needs | Without it |
|---|---|---|---|
| Underline (preedit, default) | text shows inline with an underline, commits at word end | client preedit support | falls back to Surrounding |
| Surrounding (surrounding) | every key commits at once, the tail is rewritten with DeleteSurroundingText and verified against the app's report | a working delete transport | the engine picks one: surrounding-text report, key injection, or forwarded Backspace |
| Flow (flow) | keys that only add text are forwarded, a key that changes a mark applies immediately as a mini-burst, word end commits | a key-injection backend | falls back to Forward Backspace |
| Forward Backspace (forwardbackspace) | every key commits at once, deletions are Backspace key events forwarded through IBus | only IBus | never falls back |
| OFF (off) | Vietnamese processing off | nothing | none |

## Key injection transports

The modes that need real key presses share one trait called BackendOps, and all four backends are
limited by the same whitelist: Backspace and Delete only. Text never goes through key injection.

| Backend | Where it runs |
|---|---|
| /dev/uinput | everywhere, as the fallback when nothing else works |
| XTest | X11 (Xorg) sessions |
| zwp_virtual_keyboard_v1 | Hyprland and wlroots compositors |
| libei, through mutter or through xdg-desktop-portal RemoteDesktop | Wayland where the compositor allows it |

A backend is chosen once per session. If one is unavailable the engine tries the next one and logs why.

## Directory layout

```
src/
├── server/        D-Bus, message filter, panel menu, hotkeys, app picker, hot-reload
├── transport/     the BackendOps trait and the four injection backends
├── engine/        the state machine: mod.rs (state, mode resolution), process.rs (the key path),
│                  surrounding.rs (surrounding-text reports), retone.rs, scoring.rs, adaptive.rs
├── gui/           the GTK4 window (feature gui): 13 pages, menu editor, rule editor, picker
├── bamboo_wrapper.rs   the only touch point for bamboo-core
├── config.rs      config.toml, shared by engine and GUI, with a migration step
├── appname.rs     the name app rules match on; app_tuning.rs per-app overrides
├── macros.rs      macros.toml; emoji.rs built-in emoji and the user's emoji.toml
├── predict.rs     the mmap'd n-gram model; suggest.rs the suggestion table and its cache
├── learn.rs       personalisation from picked candidates
├── debug_log.rs   the three-tier log at ~/.cache/ibus-mangrs/debug.log
└── golden.rs      golden tables through the real engine, test only
```

## Four rules for the code

The engine does not know D-Bus. Anything protocol-shaped lives in the server layer, the engine
only emits Action. In return, tests need neither a daemon nor a graphical session.

No panics on the key path. A panic in the engine breaks typing for the whole desktop, not just
one application, so unwrap and expect are banned outside tests.

Configuration reloads live. config.toml is re-read within about a second through three paths: the key
path, an idle poll, and a focus change. All three share one gate, so one edit cannot load twice.

The log has three tiers. The default tier records decisions only, such as caret, length and
delete style, and never typed text. The other two exist for someone who deliberately turns them on
while debugging. Every line starts with a short tag (st, ins, del, buf, key, ctx, cfg, ext),
failures carry ok=0, and consecutive identical lines collapse into rep=N.

## Read next

[FEATURES-en.md](FEATURES-en.md) covers the user-visible behaviour of each feature.
[SECURITY-en.md](SECURITY-en.md) says what the engine is allowed to do and why.
[CONTRIBUTING.md](../CONTRIBUTING.md) covers building, running the gate and sending a pull request.
