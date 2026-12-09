# PKGBUILD for MăngRS (Arch Linux)
# Build: makepkg -si

pkgname=ibus-mangrs
pkgver=1.3.6
pkgrel=1
pkgdesc="Vietnamese input engine for IBus, built on bamboo-core (Rust)"
arch=("x86_64")
url="https://github.com/fundokukiri/ibus-mangrs"
license=("GPL3")
depends=("ibus" "gtk4" "libadwaita" "adwaita-icon-theme")
makedepends=("rust")
source=("$pkgname-$pkgver.tar.gz")
sha256sums=("SKIP")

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
    # The prediction model is not packaged: it lives per user in
    # ~/.config/ibus-mangrs/model and the settings window downloads it.
}
