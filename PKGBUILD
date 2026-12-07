# PKGBUILD for MăngRS (Arch Linux)
# Build: makepkg -si

pkgname=ibus-mangrs
pkgver=1.3.4
pkgrel=1
pkgdesc="Vietnamese input engine for IBus, built on bamboo-core (Rust)"
arch=("x86_64")
url="https://github.com/fundokukiri/ibus-mangrs"
license=("GPL3")
depends=("ibus" "gtk4" "libadwaita" "adwaita-icon-theme")
makedepends=("rust")
source=("$pkgname-$pkgver.tar.gz"
        "ibus-mangrs-model::git+https://github.com/fundokukiri/ibus-mangrs-model")
sha256sums=("SKIP" "SKIP")

build() {
    cd "$srcdir"
    cargo build --release --features gui
}

package() {
    cd "$srcdir"
    install -Dm755 target/release/ibus-engine-mangrs \
        "$pkgdir/usr/lib/ibus-mangrs/ibus-engine-mangrs"
    install -Dm644 data/system/mangrs.xml \
        "$pkgdir/usr/share/ibus/component/mangrs.xml"
    install -Dm644 data/rules/70-uinput.rules \
        "$pkgdir/usr/lib/udev/rules.d/70-uinput.rules"
    install -Dm644 data/icons/logo.png \
        "$pkgdir/usr/share/icons/hicolor/512x512/apps/mangrs.png"
    install -Dm644 data/system/org.freedesktop.IBus.mangrs.desktop \
        "$pkgdir/usr/share/applications/org.freedesktop.IBus.mangrs.desktop"
    install -Dm644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
    # Prediction model: package data, so an uninstall takes it with the package.
    # It lives in its own repository as 7 MB parts; the join script is beside them.
    model_src="$srcdir/ibus-mangrs-model"
    if ls "$model_src"/mangrs-predict-v1.bin.part* >/dev/null 2>&1; then
        model_tmp=$(mktemp -d)
        cp "$model_src"/mangrs-predict-v1.bin.part* "$model_tmp"/
        bash "$model_src/merge_chunks.sh" "$model_tmp" >/dev/null
        install -Dm644 "$model_tmp/mangrs-predict-v1.bin" \
            "$pkgdir/usr/share/ibus-mangrs/model/mangrs-predict-v1.bin"
        rm -rf "$model_tmp"
    fi
}
