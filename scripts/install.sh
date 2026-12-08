#!/bin/sh
# Install MăngRS into IBus. Needs root: `sudo ./scripts/install.sh`.
# Idempotent: re-run after a rebuild to upgrade.
set -eu

PREFIX=${PREFIX:-/usr}
LIBDIR="$PREFIX/lib/ibus-mangrs"
COMPONENT_DIR="$PREFIX/share/ibus/component"

here=$(cd "$(dirname "$0")/.." && pwd)
bin="$here/target/release/ibus-engine-mangrs"

[ -x "$bin" ] || {
    echo "missing $bin" >&2
    echo "build it first: cargo build --release --features gui" >&2
    exit 1
}

# Package data is replaced only when its bytes changed: a re-run of the
# installer should not rewrite mtimes, rebuild the icon cache or reload udev for
# a tree that is already in place. Returns 1 when the destination was left
# alone, so a caller can skip the work that hangs off a change.
install_if_changed() {
    mode=$1 src=$2 dst=$3
    if [ -f "$dst" ] && cmp -s "$src" "$dst"; then
        echo "already up to date: $dst"
        return 1
    fi
    install -Dm"$mode" "$src" "$dst"
    return 0
}

# Prediction model: per user, in the config dir the engine reads, so nothing
# search-wide is installed and no account shares another's copy. Under sudo the
# model belongs to the user who ran sudo, not to root.
model_dir="$here/data/model/model"
model_name=mangrs-ngram-v1.1.bin
model_url=https://github.com/fundokukiri/ibus-mangrs-model
model_user=${SUDO_USER:-$(id -un)}
model_home=$(getent passwd "$model_user" 2>/dev/null | cut -d: -f6)
model_dst="${model_home:-$HOME}/.config/ibus-mangrs/model/$model_name"
model_src="$model_dir/$model_name"
model_parts=
cleanup=
trap 'rm -rf $cleanup' EXIT INT TERM
if [ ! -f "$model_src" ]; then
    model_src=
    model_parts=$(ls "$model_dir/$model_name".part* 2>/dev/null || true)
fi

# The model lives in its own repository, so a source zip (no .git) or a clone
# without --recurse-submodules arrives without it. Everything is fetched into a
# temp dir: under sudo, writing into the checkout would leave root-owned files
# that break the owner's next build.
if [ -z "$model_src" ] && [ -z "$model_parts" ]; then
    fetch=$(mktemp -d)
    cleanup="$cleanup $fetch"
    if [ -d "$here/.git" ]; then
        git -C "$here" submodule update --init --depth 1 data/model >/dev/null 2>&1 || true
        model_parts=$(ls "$model_dir/$model_name".part* 2>/dev/null || true)
    fi
    if [ -z "$model_parts" ] && command -v curl >/dev/null 2>&1; then
        echo "fetching the prediction model"
        if curl -fsSL -o "$fetch/m.tar.gz" "$model_url/archive/refs/heads/main.tar.gz" 2>/dev/null &&
            tar -xzf "$fetch/m.tar.gz" -C "$fetch" 2>/dev/null; then
            cp "$fetch"/ibus-mangrs-model-main/model/*.part* "$fetch"/ 2>/dev/null || true
        fi
        model_parts=$(ls "$fetch/$model_name".part* 2>/dev/null || true)
        [ -n "$model_parts" ] && model_dir="$fetch"
    fi
fi

# The component XML and the icon were named ibus-mangrs before round 19/20; a
# leftover under the old name registers the engine twice, and it has to go
# before the cache is rebuilt or the stale entry survives.
rm -f "$COMPONENT_DIR/ibus-mangrs.xml" \
      "$PREFIX/share/icons/hicolor/512x512/apps/ibus-mangrs.png"

# IBus runs engines as the logged-in user, not as root, so the binary must be
# world-readable and executable.
install_if_changed 755 "$bin" "$LIBDIR/ibus-engine-mangrs" || true
install_if_changed 644 "$here/data/system/mangrs.xml" "$COMPONENT_DIR/mangrs.xml" || true

# Rebuild the registry cache; without -t refresh the daemon serves the old list.
ibus write-cache --system 2>/dev/null || true

# App icon + desktop entry for the settings window (the Wayland window icon
# comes from the desktop file matching the app id, not from the binary).
icon_changed=0
if install_if_changed 644 "$here/data/icons/logo.png" \
    "$PREFIX/share/icons/hicolor/512x512/apps/mangrs.png"; then
    icon_changed=1
fi
desktop_changed=0
if install_if_changed 644 "$here/data/system/org.freedesktop.IBus.mangrs.desktop" \
    "$PREFIX/share/applications/org.freedesktop.IBus.mangrs.desktop"; then
    desktop_changed=1
fi
# GTK4 ships the tool as gtk4-update-icon-cache; the GTK3 name only exists
# where GTK3 is installed, so try both instead of silently skipping the cache.
if [ "$icon_changed" = 1 ]; then
    if command -v gtk4-update-icon-cache >/dev/null; then
        gtk4-update-icon-cache -f -t "$PREFIX/share/icons/hicolor" 2>/dev/null || true
    elif command -v gtk-update-icon-cache >/dev/null; then
        gtk-update-icon-cache -f -t "$PREFIX/share/icons/hicolor" 2>/dev/null || true
    fi
fi
if [ "$desktop_changed" = 1 ]; then
    update-desktop-database "$PREFIX/share/applications" 2>/dev/null || true
fi

# The model ships as 1 MiB parts and is joined here: the parts sort correctly by
# name, and a temp copy keeps the checkout free of root-owned files.
if [ -z "$model_src" ] && [ -z "$model_parts" ]; then
    echo "no prediction model in data/model/; the strip will offer emoji only"
else
    model_bytes=0
    for part in $model_parts "$model_src"; do
        [ -n "$part" ] && model_bytes=$((model_bytes + $(stat -c%s "$part")))
    done
    if [ "$(stat -c%s "$model_dst" 2>/dev/null || echo -1)" = "$model_bytes" ]; then
        echo "prediction model already installed: $model_dst"
    else
        model_file="$model_src"
        if [ -z "$model_file" ]; then
            model_tmp=$(mktemp -d)
            cleanup="$cleanup $model_tmp"
            # Zero-padded part names sort numerically, so the glob is the order.
            cat "$model_dir/$model_name".part* > "$model_tmp/$model_name"
            model_file="$model_tmp/$model_name"
        fi
        model_home_dir=$(dirname "$model_dst")
        install -d -m755 "$model_home_dir"
        install -m644 "$model_file" "$model_dst"
        # Under sudo the whole folder belongs to the account that types: a
        # root-owned model/ in a user's config shows a padlock and stops the
        # settings window from ever replacing the file.
        if [ "$(id -u)" = 0 ]; then
            chown -R "$model_user" "$model_home_dir"
        fi
        echo "prediction model installed: $model_dst"
    fi
fi

# /dev/uinput access for the real-key injector. The active session's user gets
# the device through logind's uaccess ACL (data/rules/70-uinput.rules), which ends
# with the session. Older installers added the user to the `input` group
# instead; that group can read every keyboard of the machine, so it is removed.
rule_src="$here/data/rules/70-uinput.rules"
rule_dst=/etc/udev/rules.d/70-uinput.rules

# The rule used to be 80-uinput.rules. udev reads every file in the directory,
# so a differently named old copy still applies its `GROUP="input"` line and
# must be removed — only when it is ours (marker, old comment, or that line).
for legacy in /etc/udev/rules.d/80-uinput.rules "$PREFIX/lib/udev/rules.d/80-uinput.rules"; do
    [ -f "$legacy" ] || continue
    if grep -q 'ibus-mangrs' "$legacy" 2>/dev/null ||
        grep -q 'Backspace keys through /dev/uinput' "$legacy" 2>/dev/null ||
        grep -q 'GROUP="input"' "$legacy" 2>/dev/null; then
        rm -f "$legacy"
        echo "removed the old uinput rule: $legacy"
    else
        echo "warning: $legacy was not written by MăngRS; leaving it." >&2
        echo "         It may keep granting /dev/uinput to the input group." >&2
    fi
done

if [ -f "$rule_src" ]; then
    rule_changed=0
    if install_if_changed 644 "$rule_src" "$rule_dst"; then
        rule_changed=1
    fi
    if [ "$rule_changed" = 0 ]; then
        echo "uinput rule already in place: $rule_dst"
    elif ! udevadm control --reload-rules; then
        echo "warning: udevadm control --reload-rules failed" >&2
    fi
    # Distros like Arch never autoload uinput: without the module /dev/uinput
    # cannot be opened and the trigger below matches nothing.
    modprobe uinput 2>/dev/null ||
        echo "warning: could not load the uinput module" >&2
    mkdir -p /etc/modules-load.d
    grep -qx uinput /etc/modules-load.d/uinput.conf 2>/dev/null ||
        echo uinput > /etc/modules-load.d/uinput.conf
    udevadm trigger --name-match=/dev/uinput ||
        echo "warning: udevadm trigger /dev/uinput failed" >&2
    if [ -n "${SUDO_USER:-}" ]; then
        if id -nG "$SUDO_USER" 2>/dev/null | tr ' ' '\n' | grep -qx input; then
            if gpasswd -d "$SUDO_USER" input >/dev/null 2>&1; then
                echo "removed $SUDO_USER from the input group (effective at next login)"
            else
                echo "warning: could not remove $SUDO_USER from the input group" >&2
            fi
            echo "  The input group can read every keystroke of the machine; MăngRS does not"
            echo "  need it. Add it back only if another tool needs raw input access:"
            echo "    sudo usermod -aG input $SUDO_USER"
        fi
        if command -v getfacl >/dev/null 2>&1; then
            if getfacl -p /dev/uinput 2>/dev/null | grep -q "^user:$SUDO_USER:"; then
                echo "uinput: session ACL present for $SUDO_USER"
            else
                echo "uinput: no ACL for $SUDO_USER yet; logind grants it once the session"
                echo "        is active, so log out and back in if injection stays off."
            fi
        fi
    fi
fi

echo "installed:"
echo "  $LIBDIR/ibus-engine-mangrs"
echo "  $COMPONENT_DIR/mangrs.xml"
[ -f "$model_dst" ] && echo "  $model_dst"
echo "  $PREFIX/share/icons/hicolor/512x512/apps/mangrs.png"
echo "  $PREFIX/share/applications/org.freedesktop.IBus.mangrs.desktop"
echo
echo "next:"
echo "  1. ibus restart"
echo "  2. Settings -> Keyboard -> Input Sources -> + -> Vietnamese -> MăngRS"
echo "     (or: gsettings set org.gnome.desktop.input-sources sources \"[...]\")"
echo "  3. Super+Space to switch; the gear next to the engine opens the GUI"
