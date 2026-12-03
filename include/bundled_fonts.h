#pragma once
// Fonts (and icons, below) shipped inside the app (macOS and Windows builds), so Tessera looks
// the same there as on the Linux desktop it's made on: there, fontconfig
// gives SauceCodePro Nerd Font Mono for "monospace", Symbols Nerd Font Mono
// for the icons (file lists, the prompt), and Inter for the menus. A Mac has
// none of them, so the icons came out as boxes, "monospace" as Helvetica and
// the menus in whatever the matcher picked.
//
// Looked for in (the first that exists):
//   $TESSERA_FONTS_DIR
//   <app>/Contents/Resources/fonts       (macOS bundle)
//   <exe dir>/fonts                      (Windows, portable)
//   <exe dir>/../share/tessera/fonts     (an installed prefix)
// packaging/macos/fetch-fonts.sh fills the folder with the same releases
// nixpkgs packages for Linux.

#include <QtCore/QCoreApplication>
#include <QtCore/QDir>
#include <QtCore/QFileInfo>
#include <QtCore/QResource>
#include <QtCore/QStringList>
#include <QtGui/QFont>
#include <QtGui/QFontDatabase>
#include <QtGui/QIcon>

namespace tessera_fonts {

inline const QString& symbolsFamily()
{
    static const QString f = QStringLiteral("Symbols Nerd Font Mono");
    return f;
}

inline bool& loaded()
{
    static bool v = false;
    return v;
}

// <what> = "fonts" or "icons"; $TESSERA_FONTS_DIR / $TESSERA_ICONS_DIR first.
inline QString bundledDir(const char* what = "fonts")
{
    const QString name = QLatin1String(what);
    const QString env = qEnvironmentVariable(("TESSERA_" + name.toUpper() + QStringLiteral("_DIR")).toLatin1().constData());
    const QString app = QCoreApplication::applicationDirPath();
    const QStringList dirs = {
        env,
        app + QStringLiteral("/../Resources/") + name,
        app + QLatin1Char('/') + name,
        app + QStringLiteral("/../share/tessera/") + name,
    };
    for (const QString& d : dirs)
        if (!d.isEmpty() && QFileInfo(d).isDir()) return QDir(d).canonicalPath();
    return QString();
}

} // namespace tessera_fonts

// The Breeze icon themes the app brings (macOS, Windows: no desktop theme
// there, so every menu icon came out blank), searched before the system's.
// packaging/icons/breeze-icons.tar.xz, unpacked into <Resources>/icons.
inline void tessera_load_bundled_icons()
{
    // (Windows: one Qt resource file, breeze-icons.rcc, beside tessera.exe,
    // where the themes' hundred thousand files and links would be.)
    QString root = tessera_fonts::bundledDir("icons");
    if (root.isEmpty()) {
        const QString app = QCoreApplication::applicationDirPath();
        for (const QString& f : {app + QStringLiteral("/breeze-icons.rcc"), app + QStringLiteral("/../Resources/breeze-icons.rcc")}) {
            if (QFileInfo::exists(f) && QResource::registerResource(f, QStringLiteral("/tessera-icons"))) {
                root = QStringLiteral(":/tessera-icons");
                break;
            }
        }
    }
    if (root.isEmpty()) return;
    QStringList paths = QIcon::themeSearchPaths();
    paths.removeAll(root);
    paths.prepend(root);
    QIcon::setThemeSearchPaths(paths);
}

// Registers the bundled fonts (after QApplication exists, before any QML).
inline void tessera_load_bundled_fonts()
{
    const QString dir = tessera_fonts::bundledDir();
    if (dir.isEmpty()) return;
    const QStringList files = QDir(dir).entryList({QStringLiteral("*.ttf"), QStringLiteral("*.otf"), QStringLiteral("*.ttc")}, QDir::Files, QDir::Name);
    for (const QString& f : files)
        if (QFontDatabase::addApplicationFont(dir + QLatin1Char('/') + f) >= 0) tessera_fonts::loaded() = true;
#if !defined(Q_OS_LINUX)
    if (!tessera_fonts::loaded()) return;
    // The generic names QML asks for, as fontconfig answers them on Linux.
    // (Without it "monospace" isn't a family CoreText knows: Helvetica.)
    if (QFontDatabase::hasFamily(QStringLiteral("SauceCodePro Nerd Font Mono")))
        QFont::insertSubstitutions(QStringLiteral("monospace"), {QStringLiteral("SauceCodePro Nerd Font Mono"), tessera_fonts::symbolsFamily()});
#endif
}

// The terminal's font when the profile names none: the system's monospace,
// except where Tessera brought its own (SauceCodePro Nerd Font Mono, Linux's
// "monospace" here).
inline QString tessera_default_monospace()
{
#if !defined(Q_OS_LINUX)
    if (tessera_fonts::loaded() && QFontDatabase::hasFamily(QStringLiteral("SauceCodePro Nerd Font Mono")))
        return QStringLiteral("SauceCodePro Nerd Font Mono");
#endif
    return QFontDatabase::systemFont(QFontDatabase::FixedFont).family();
}

// A terminal font is about to be used: Nerd Font icons it lacks come from
// the bundled symbols font (a font substitution, so the QML views that name
// the same family get them too). On Linux fontconfig already finds them.
inline void tessera_note_font_family(const QString& family)
{
#if !defined(Q_OS_LINUX)
    if (!tessera_fonts::loaded() || family.isEmpty() || family == tessera_fonts::symbolsFamily()) return;
    if (QFont::substitutes(family).contains(tessera_fonts::symbolsFamily())) return;
    if (QFontDatabase::hasFamily(tessera_fonts::symbolsFamily()))
        QFont::insertSubstitution(family, tessera_fonts::symbolsFamily());
#else
    Q_UNUSED(family);
#endif
}
