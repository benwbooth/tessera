#include "ben_common.hpp"

int64_t settings___hex_digit(int64_t b) {
  BEN_TRACE_FN("settings___hex_digit", "src/settings.ben", 115);
  BEN_TRACE_LINE(116);
  if (((b >= static_cast<int64_t>(48LL)) && (b <= static_cast<int64_t>(57LL)))) {
    return (b - static_cast<int64_t>(48LL));
  }
  BEN_TRACE_LINE(118);
  if (((b >= static_cast<int64_t>(65LL)) && (b <= static_cast<int64_t>(70LL)))) {
    return (static_cast<int64_t>(10LL) + (b - static_cast<int64_t>(65LL)));
  }
  BEN_TRACE_LINE(120);
  if (((b >= static_cast<int64_t>(97LL)) && (b <= static_cast<int64_t>(102LL)))) {
    return (static_cast<int64_t>(10LL) + (b - static_cast<int64_t>(97LL)));
  }
  BEN_TRACE_LINE(122);
  return static_cast<int64_t>(0LL);
}

ThemeColor settings__parse_hex_rgb(const ben::String& hex) {
  BEN_TRACE_FN("settings__parse_hex_rgb", "src/settings.ben", 124);
  BEN_TRACE_LINE(125);
  auto s = hex.trim();
  BEN_TRACE_LINE(126);
  if (ben::str_starts_with(s, ben::String("#"))) {
    s = ben::ben_slice(s, static_cast<int64_t>(1LL), static_cast<int64_t>(s.size()));
  }
  BEN_TRACE_LINE(128);
  if ((__ben_field_or_len(s) < static_cast<int64_t>(6LL))) {
    return ThemeColor{static_cast<int64_t>(215LL), static_cast<int64_t>(218LL), static_cast<int64_t>(222LL)};
  }
  BEN_TRACE_LINE(130);
  auto r = ((settings___hex_digit(ben::str_byte_at(s, static_cast<int64_t>(0LL))) * static_cast<int64_t>(16LL)) + settings___hex_digit(ben::str_byte_at(s, static_cast<int64_t>(1LL))));
  BEN_TRACE_LINE(131);
  auto g = ((settings___hex_digit(ben::str_byte_at(s, static_cast<int64_t>(2LL))) * static_cast<int64_t>(16LL)) + settings___hex_digit(ben::str_byte_at(s, static_cast<int64_t>(3LL))));
  BEN_TRACE_LINE(132);
  auto b = ((settings___hex_digit(ben::str_byte_at(s, static_cast<int64_t>(4LL))) * static_cast<int64_t>(16LL)) + settings___hex_digit(ben::str_byte_at(s, static_cast<int64_t>(5LL))));
  BEN_TRACE_LINE(133);
  return ThemeColor{ben::move(r), ben::move(g), ben::move(b)};
}

Color settings__theme_color_to_ui(const ThemeColor& c) {
  BEN_TRACE_FN("settings__theme_color_to_ui", "src/settings.ben", 135);
  BEN_TRACE_LINE(136);
  return Color{c.r, c.g, c.b, static_cast<int64_t>(255LL)};
}

int64_t settings__color_luma_255(const ThemeColor& c) {
  BEN_TRACE_FN("settings__color_luma_255", "src/settings.ben", 138);
  BEN_TRACE_LINE(139);
  return ((((c.r * static_cast<int64_t>(299LL)) + (c.g * static_cast<int64_t>(587LL))) + (c.b * static_cast<int64_t>(114LL))) / static_cast<int64_t>(1000LL));
}

ThemeColor settings__mix_rgb(const ThemeColor& a, const ThemeColor& b, int64_t pct) {
  BEN_TRACE_FN("settings__mix_rgb", "src/settings.ben", 141);
  BEN_TRACE_LINE(142);
  auto r = (a.r + (((b.r - a.r) * pct) / static_cast<int64_t>(100LL)));
  BEN_TRACE_LINE(143);
  auto g = (a.g + (((b.g - a.g) * pct) / static_cast<int64_t>(100LL)));
  BEN_TRACE_LINE(144);
  auto bl = (a.b + (((b.b - a.b) * pct) / static_cast<int64_t>(100LL)));
  BEN_TRACE_LINE(145);
  return ThemeColor{ben::move(r), ben::move(g), ben::move(bl)};
}

ThemeColor settings__ensure_contrast(const ThemeColor& fg, const ThemeColor& bg, int64_t min_pct) {
  BEN_TRACE_FN("settings__ensure_contrast", "src/settings.ben", 148);
  BEN_TRACE_LINE(149);
  if ((min_pct <= static_cast<int64_t>(0LL))) {
    return fg;
  }
  BEN_TRACE_LINE(151);
  auto lf = settings__color_luma_255(fg);
  BEN_TRACE_LINE(152);
  auto lb = settings__color_luma_255(bg);
  BEN_TRACE_LINE(153);
  auto diff = (lf - lb);
  BEN_TRACE_LINE(154);
  if ((diff < static_cast<int64_t>(0LL))) {
    diff = (static_cast<int64_t>(0LL) - diff);
  }
  BEN_TRACE_LINE(156);
  auto req = ((min_pct * static_cast<int64_t>(255LL)) / static_cast<int64_t>(100LL));
  BEN_TRACE_LINE(157);
  if ((diff >= req)) {
    return fg;
  }
  BEN_TRACE_LINE(159);
  if ((lb < static_cast<int64_t>(128LL))) {
    return settings__mix_rgb(fg, ThemeColor{static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL)}, static_cast<int64_t>(55LL));
  }
  BEN_TRACE_LINE(161);
  return settings__mix_rgb(fg, ThemeColor{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, static_cast<int64_t>(55LL));
}

ben::String settings__config_dir() {
  BEN_TRACE_FN("settings__config_dir", "src/settings.ben", 163);
  BEN_TRACE_LINE(164);
  auto xdg = env__get_env_or(ben::String("XDG_CONFIG_HOME"), ben::String(""));
  BEN_TRACE_LINE(165);
  if ((!xdg.empty())) {
    return (ben::to_str(xdg) + ben::String("/tessera"));
  }
  BEN_TRACE_LINE(167);
  auto home = env__get_env_or(ben::String("HOME"), ben::String("/tmp"));
  BEN_TRACE_LINE(168);
  return (ben::to_str(home) + ben::String("/.config/tessera"));
}

ben::String settings__state_dir() {
  BEN_TRACE_FN("settings__state_dir", "src/settings.ben", 170);
  BEN_TRACE_LINE(171);
  auto xdg = env__get_env_or(ben::String("XDG_STATE_HOME"), ben::String(""));
  BEN_TRACE_LINE(172);
  if ((!xdg.empty())) {
    return (ben::to_str(xdg) + ben::String("/tessera"));
  }
  BEN_TRACE_LINE(174);
  auto home = env__get_env_or(ben::String("HOME"), ben::String("/tmp"));
  BEN_TRACE_LINE(175);
  return (ben::to_str(home) + ben::String("/.local/state/tessera"));
}

ben::String settings__cache_dir() {
  BEN_TRACE_FN("settings__cache_dir", "src/settings.ben", 177);
  BEN_TRACE_LINE(178);
  auto xdg = env__get_env_or(ben::String("XDG_CACHE_HOME"), ben::String(""));
  BEN_TRACE_LINE(179);
  if ((!xdg.empty())) {
    return (ben::to_str(xdg) + ben::String("/tessera"));
  }
  BEN_TRACE_LINE(181);
  auto home = env__get_env_or(ben::String("HOME"), ben::String("/tmp"));
  BEN_TRACE_LINE(182);
  return (ben::to_str(home) + ben::String("/.cache/tessera"));
}

ben::String settings__settings_path() {
  BEN_TRACE_FN("settings__settings_path", "src/settings.ben", 184);
  BEN_TRACE_LINE(185);
  return (ben::to_str(settings__config_dir()) + ben::String("/settings.json"));
}

ben::String settings__themes_dir() {
  BEN_TRACE_FN("settings__themes_dir", "src/settings.ben", 187);
  BEN_TRACE_LINE(188);
  return (ben::to_str(settings__config_dir()) + ben::String("/themes"));
}

TesseraTheme settings__make_theme(const ben::String& name, const ben::String& bg_hex, const ben::String& fg_hex, const ben::String& cur_hex, const ben::String& sel_hex, const ben::String& a0, const ben::String& a1, const ben::String& a2, const ben::String& a3, const ben::String& a4, const ben::String& a5, const ben::String& a6, const ben::String& a7, const ben::String& src) {
  BEN_TRACE_FN("settings__make_theme", "src/settings.ben", 190);
  BEN_TRACE_LINE(191);
  auto bg = settings__parse_hex_rgb(bg_hex);
  BEN_TRACE_LINE(192);
  auto fg = settings__parse_hex_rgb(fg_hex);
  BEN_TRACE_LINE(193);
  auto ac = settings__parse_hex_rgb(a4);
  BEN_TRACE_LINE(194);
  auto is_dk = (settings__color_luma_255(bg) < static_cast<int64_t>(128LL));
  BEN_TRACE_LINE(195);
  return TesseraTheme{name, bg_hex, fg_hex, cur_hex, sel_hex, ben::move(bg), ben::move(fg), ac, settings__parse_hex_rgb(a0), settings__parse_hex_rgb(a1), settings__parse_hex_rgb(a2), settings__parse_hex_rgb(a3), ac, settings__parse_hex_rgb(a5), settings__parse_hex_rgb(a6), settings__parse_hex_rgb(a7), ben::move(is_dk), src};
}

ben::Array<TesseraTheme> settings__builtin_themes() {
  BEN_TRACE_FN("settings__builtin_themes", "src/settings.ben", 210);
  BEN_TRACE_LINE(211);
  return ben::make_arr_or_tup(settings__make_theme(ben::String("Tessera OLED"), ben::String("#000000"), ben::String("#d3d6db"), ben::String("#eef0f3"), ben::String("#253248"), ben::String("#000000"), ben::String("#ff5f6d"), ben::String("#7ee081"), ben::String("#ffd166"), ben::String("#5eb0ff"), ben::String("#d38cff"), ben::String("#4fd6d6"), ben::String("#c9ccd1"), ben::String("builtin")), settings__make_theme(ben::String("Tessera Dark"), ben::String("#1b1d20"), ben::String("#d7dade"), ben::String("#e8eaed"), ben::String("#36404d"), ben::String("#2a2d32"), ben::String("#ef6b73"), ben::String("#8fcf7a"), ben::String("#e8c46b"), ben::String("#62a8f0"), ben::String("#c792ea"), ben::String("#5cc8c8"), ben::String("#c9ccd1"), ben::String("builtin")), settings__make_theme(ben::String("Tessera Light"), ben::String("#fbfbfa"), ben::String("#2b2f36"), ben::String("#2b2f36"), ben::String("#cfe0f7"), ben::String("#2b2f36"), ben::String("#c8323c"), ben::String("#3d8a2c"), ben::String("#a67c00"), ben::String("#2862c9"), ben::String("#9a3fb5"), ben::String("#1e8a8f"), ben::String("#c4c7cc"), ben::String("builtin")), settings__make_theme(ben::String("Catppuccin Mocha"), ben::String("#1e1e2e"), ben::String("#cdd6f4"), ben::String("#f5e0dc"), ben::String("#45475a"), ben::String("#45475a"), ben::String("#f38ba8"), ben::String("#a6e3a1"), ben::String("#f9e2af"), ben::String("#89b4fa"), ben::String("#f5c2e7"), ben::String("#94e2d5"), ben::String("#bac2de"), ben::String("builtin")), settings__make_theme(ben::String("Catppuccin Latte"), ben::String("#eff1f5"), ben::String("#4c4f69"), ben::String("#dc8a78"), ben::String("#ccd0da"), ben::String("#5c5f77"), ben::String("#d20f39"), ben::String("#40a02b"), ben::String("#df8e1d"), ben::String("#1e66f5"), ben::String("#ea76cb"), ben::String("#179299"), ben::String("#acb0be"), ben::String("builtin")), settings__make_theme(ben::String("Dracula"), ben::String("#282a36"), ben::String("#f8f8f2"), ben::String("#f8f8f2"), ben::String("#44475a"), ben::String("#21222c"), ben::String("#ff5555"), ben::String("#50fa7b"), ben::String("#f1fa8c"), ben::String("#bd93f9"), ben::String("#ff79c6"), ben::String("#8be9fd"), ben::String("#f8f8f2"), ben::String("builtin")), settings__make_theme(ben::String("Nord"), ben::String("#2e3440"), ben::String("#d8dee9"), ben::String("#d8dee9"), ben::String("#434c5e"), ben::String("#3b4252"), ben::String("#bf616a"), ben::String("#a3be8c"), ben::String("#ebcb8b"), ben::String("#81a1c1"), ben::String("#b48ead"), ben::String("#88c0d0"), ben::String("#e5e9f0"), ben::String("builtin")), settings__make_theme(ben::String("Gruvbox Dark"), ben::String("#282828"), ben::String("#ebdbb2"), ben::String("#ebdbb2"), ben::String("#504945"), ben::String("#282828"), ben::String("#cc241d"), ben::String("#98971a"), ben::String("#d79921"), ben::String("#458588"), ben::String("#b16286"), ben::String("#689d6a"), ben::String("#a89984"), ben::String("builtin")), settings__make_theme(ben::String("Tokyo Night"), ben::String("#1a1b26"), ben::String("#c0caf5"), ben::String("#c0caf5"), ben::String("#33467c"), ben::String("#15161e"), ben::String("#f7768e"), ben::String("#9ece6a"), ben::String("#e0af68"), ben::String("#7aa2f7"), ben::String("#bb9af7"), ben::String("#7dcfff"), ben::String("#a9b1d6"), ben::String("builtin")), settings__make_theme(ben::String("Solarized Dark"), ben::String("#002b36"), ben::String("#839496"), ben::String("#93a1a1"), ben::String("#073642"), ben::String("#073642"), ben::String("#dc322f"), ben::String("#859900"), ben::String("#b58900"), ben::String("#268bd2"), ben::String("#d33682"), ben::String("#2aa198"), ben::String("#eee8d5"), ben::String("builtin")), settings__make_theme(ben::String("Solarized Light"), ben::String("#fdf6e3"), ben::String("#657b83"), ben::String("#586e75"), ben::String("#eee8d5"), ben::String("#073642"), ben::String("#dc322f"), ben::String("#859900"), ben::String("#b58900"), ben::String("#268bd2"), ben::String("#d33682"), ben::String("#2aa198"), ben::String("#eee8d5"), ben::String("builtin")), settings__make_theme(ben::String("One Dark"), ben::String("#282c34"), ben::String("#abb2bf"), ben::String("#528bff"), ben::String("#3e4451"), ben::String("#282c34"), ben::String("#e06c75"), ben::String("#98c379"), ben::String("#e5c07b"), ben::String("#61afef"), ben::String("#c678dd"), ben::String("#56b6c2"), ben::String("#abb2bf"), ben::String("builtin")), settings__make_theme(ben::String("Tango Light"), ben::String("#ffffff"), ben::String("#2e3436"), ben::String("#2e3436"), ben::String("#c6dcf5"), ben::String("#2e3436"), ben::String("#cc0000"), ben::String("#4e9a06"), ben::String("#c4a000"), ben::String("#3465a4"), ben::String("#75507b"), ben::String("#06989a"), ben::String("#d3d7cf"), ben::String("builtin")));
}

ben::Array<ben::String> settings___extract_json_array_items(const ben::String& raw) {
  BEN_TRACE_FN("settings___extract_json_array_items", "src/settings.ben", 227);
  BEN_TRACE_LINE(228);
  ben::Array<ben::String> items;
  BEN_TRACE_LINE(229);
  auto n = __ben_field_or_len(raw);
  BEN_TRACE_LINE(230);
  int64_t depth = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(231);
  auto in_str = false;
  BEN_TRACE_LINE(232);
  auto esc = false;
  BEN_TRACE_LINE(233);
  int64_t start = (-static_cast<int64_t>(1LL));
  BEN_TRACE_LINE(234);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(235);
  while ((i < n)) {
    auto b = ben::str_byte_at(raw, i);
    if (in_str) {
      if (esc) {
        esc = false;
      } else {
        if ((b == static_cast<int64_t>(92LL))) {
          esc = true;
        } else {
          if ((b == static_cast<int64_t>(34LL))) {
            in_str = false;
          }
        }
      }
    } else {
      if ((b == static_cast<int64_t>(34LL))) {
        in_str = true;
      } else {
        if ((b == static_cast<int64_t>(123LL))) {
          if ((depth == static_cast<int64_t>(0LL))) {
            start = i;
          }
          depth += static_cast<int64_t>(1LL);
        } else {
          if ((b == static_cast<int64_t>(125LL))) {
            depth -= static_cast<int64_t>(1LL);
            if (((depth == static_cast<int64_t>(0LL)) && (start >= static_cast<int64_t>(0LL)))) {
              items.push_back(ben::ben_slice(raw, start, (i + static_cast<int64_t>(1LL))));
              start = (-static_cast<int64_t>(1LL));
            }
          }
        }
      }
    }
    i += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(257);
  return items;
}

ben::Array<ben::String> settings___extract_ansi_array(const ben::String& obj) {
  BEN_TRACE_FN("settings___extract_ansi_array", "src/settings.ben", 259);
  BEN_TRACE_LINE(260);
  ben::Array<ben::String> out;
  BEN_TRACE_LINE(261);
  auto idx = string__index_of(obj, ben::String("\"ansi\""));
  BEN_TRACE_LINE(262);
  if ((idx < static_cast<int64_t>(0LL))) {
    return out;
  }
  BEN_TRACE_LINE(264);
  auto sub = ben::ben_slice(obj, idx, static_cast<int64_t>(obj.size()));
  BEN_TRACE_LINE(265);
  auto lb = string__index_of(sub, ben::String("["));
  BEN_TRACE_LINE(266);
  auto rb = string__index_of(sub, ben::String("]"));
  BEN_TRACE_LINE(267);
  if (((lb < static_cast<int64_t>(0LL)) || (rb <= lb))) {
    return out;
  }
  BEN_TRACE_LINE(269);
  auto inner = ben::ben_slice(sub, (lb + static_cast<int64_t>(1LL)), rb);
  BEN_TRACE_LINE(270);
  { auto __ben_iter = ben::str_split(inner, ben::String(","));
  for (const auto& part : __ben_iter) {
    auto t = part.trim();
    if (((ben::str_starts_with(t, ben::String("\"")) && ben::str_ends_with(t, ben::String("\""))) && (__ben_field_or_len(t) >= static_cast<int64_t>(2LL)))) {
      t = ben::ben_slice(t, static_cast<int64_t>(1LL), (__ben_field_or_len(t) - static_cast<int64_t>(1LL)));
    }
    out.push_back(t);
  } }
  BEN_TRACE_LINE(275);
  return out;
}

ben::Array<TesseraTheme> settings__load_all_themes() {
  BEN_TRACE_FN("settings__load_all_themes", "src/settings.ben", 278);
  BEN_TRACE_LINE(279);
  auto all = settings__builtin_themes();
  BEN_TRACE_LINE(280);
  auto pack_path = ben::String("/home/ben/src/tessera-ben/themes/iterm2-color-schemes.json");
  BEN_TRACE_LINE(281);
  if ((!fs__path_exists(pack_path))) {
    pack_path = ben::String("/home/ben/src/tessera/themes/iterm2-color-schemes.json");
  }
  BEN_TRACE_LINE(283);
  if (fs__path_exists(pack_path)) {
    auto raw = ben::or_else(fs__read_text(pack_path), ben::String(""));
    if ((!raw.empty())) {
      auto objs = settings___extract_json_array_items(raw);
      { auto __ben_iter = objs;
      for (const auto& obj : __ben_iter) {
        auto j = json__parse(obj);
        auto name = ben::or_else(Json__as_str(Json__get(j, ben::String("name"))), ben::String(""));
        auto bgh = ben::or_else(Json__as_str(Json__get(j, ben::String("background"))), ben::String(""));
        auto fgh = ben::or_else(Json__as_str(Json__get(j, ben::String("foreground"))), ben::String(""));
        if ((((!name.empty()) && (!bgh.empty())) && (!fgh.empty()))) {
          auto curh = ben::or_else(Json__as_str(Json__get(j, ben::String("cursor"))), fgh);
          auto selh = ben::or_else(Json__as_str(Json__get(j, ben::String("selection_background"))), ben::String("#36404d"));
          auto ans = settings___extract_ansi_array(obj);
          auto a0 = ben::String("#2a2d32");
          auto a1 = ben::String("#ef6b73");
          auto a2 = ben::String("#8fcf7a");
          auto a3 = ben::String("#e8c46b");
          auto a4 = ben::String("#62a8f0");
          auto a5 = ben::String("#c792ea");
          auto a6 = ben::String("#5cc8c8");
          auto a7 = ben::String("#c9ccd1");
          if ((__ben_field_or_len(ans) >= static_cast<int64_t>(8LL))) {
            a0 = ben::get_idx<0>(ans);
            a1 = ben::get_idx<1>(ans);
            a2 = ben::get_idx<2>(ans);
            a3 = ben::get_idx<3>(ans);
            a4 = ben::get_idx<4>(ans);
            a5 = ben::get_idx<5>(ans);
            a6 = ans[static_cast<int64_t>(6LL)];
            a7 = ans[static_cast<int64_t>(7LL)];
          }
          all.push_back(settings__make_theme(name, bgh, fgh, curh, selh, a0, a1, a2, a3, a4, a5, a6, a7, ben::String("iTerm2-Color-Schemes")));
        }
      } }
    }
  }
  BEN_TRACE_LINE(314);
  auto tdir = settings__themes_dir();
  BEN_TRACE_LINE(315);
  if (fs__path_exists(tdir)) {
    { auto __ben_iter = fs__list_dir(tdir);
    for (const auto& fname : __ben_iter) {
      if (ben::str_ends_with(fname, ben::String(".json"))) {
        auto raw = ben::or_else(fs__read_text((ben::to_str(tdir) + ben::String("/") + ben::to_str(fname))), ben::String(""));
        if ((!raw.empty())) {
          auto j = json__parse(raw);
          auto name = ben::or_else(Json__as_str(Json__get(j, ben::String("name"))), ben::String(""));
          auto bgh = ben::or_else(Json__as_str(Json__get(j, ben::String("background"))), ben::String(""));
          auto fgh = ben::or_else(Json__as_str(Json__get(j, ben::String("foreground"))), ben::String(""));
          if ((((!name.empty()) && (!bgh.empty())) && (!fgh.empty()))) {
            all.push_back(settings__make_theme(name, bgh, fgh, fgh, ben::String("#36404d"), bgh, ben::String("#ef6b73"), ben::String("#8fcf7a"), ben::String("#e8c46b"), ben::String("#62a8f0"), ben::String("#c792ea"), ben::String("#5cc8c8"), fgh, ben::String("user")));
          }
        }
      }
    } }
  }
  BEN_TRACE_LINE(326);
  return all;
}

TesseraTheme settings__find_theme(const ben::Array<TesseraTheme>& themes, const ben::String& name) {
  BEN_TRACE_FN("settings__find_theme", "src/settings.ben", 328);
  BEN_TRACE_LINE(329);
  { auto __ben_iter = themes;
  for (const auto& t : __ben_iter) {
    if ((t.name == name)) {
      return t;
    }
  } }
  BEN_TRACE_LINE(332);
  { auto __ben_iter = themes;
  for (const auto& t : __ben_iter) {
    if ((t.name == ben::String("Tessera OLED"))) {
      return t;
    }
  } }
  BEN_TRACE_LINE(335);
  return ben::get_idx<0>(themes);
}

int64_t settings___plist_real_after(const ben::String& body, const ben::String& tag) {
  BEN_TRACE_FN("settings___plist_real_after", "src/settings.ben", 337);
  BEN_TRACE_LINE(338);
  auto p = string__index_of(body, tag);
  BEN_TRACE_LINE(339);
  if ((p < static_cast<int64_t>(0LL))) {
    return static_cast<int64_t>(128LL);
  }
  BEN_TRACE_LINE(341);
  auto sub = ben::ben_slice(body, p, static_cast<int64_t>(body.size()));
  BEN_TRACE_LINE(342);
  auto r0 = string__index_of(sub, ben::String("<real>"));
  BEN_TRACE_LINE(343);
  auto r1 = string__index_of(sub, ben::String("</real>"));
  BEN_TRACE_LINE(344);
  if (((r0 < static_cast<int64_t>(0LL)) || (r1 <= (r0 + static_cast<int64_t>(6LL))))) {
    return static_cast<int64_t>(128LL);
  }
  BEN_TRACE_LINE(346);
  auto num_s = ben::ben_slice(sub, (r0 + static_cast<int64_t>(6LL)), r1).trim();
  BEN_TRACE_LINE(348);
  if (ben::str_starts_with(num_s, ben::String("1"))) {
    return static_cast<int64_t>(255LL);
  }
  BEN_TRACE_LINE(350);
  auto dot = string__index_of(num_s, ben::String("."));
  BEN_TRACE_LINE(351);
  if ((dot < static_cast<int64_t>(0LL))) {
    return static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(353);
  auto frac_s = ben::ben_slice(num_s, (dot + static_cast<int64_t>(1LL)), static_cast<int64_t>(num_s.size()));
  BEN_TRACE_LINE(354);
  if ((__ben_field_or_len(frac_s) > static_cast<int64_t>(4LL))) {
    frac_s = ben::ben_slice(frac_s, static_cast<int64_t>(0LL), static_cast<int64_t>(4LL));
  }
  BEN_TRACE_LINE(356);
  while ((__ben_field_or_len(frac_s) < static_cast<int64_t>(4LL))) {
    frac_s = (ben::to_str(frac_s) + ben::String("0"));
  }
  BEN_TRACE_LINE(358);
  auto v = string__parse_i64(frac_s, static_cast<int64_t>(0LL));
  BEN_TRACE_LINE(359);
  auto px = (((v * static_cast<int64_t>(255LL)) + static_cast<int64_t>(5000LL)) / static_cast<int64_t>(10000LL));
  BEN_TRACE_LINE(360);
  if ((px < static_cast<int64_t>(0LL))) {
    px = static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(362);
  if ((px > static_cast<int64_t>(255LL))) {
    px = static_cast<int64_t>(255LL);
  }
  BEN_TRACE_LINE(364);
  return px;
}

ben::String settings___to_hex2(int64_t v) {
  BEN_TRACE_FN("settings___to_hex2", "src/settings.ben", 366);
  BEN_TRACE_LINE(367);
  auto hex = ben::String("0123456789abcdef");
  BEN_TRACE_LINE(368);
  auto hi = ((v / static_cast<int64_t>(16LL)) % static_cast<int64_t>(16LL));
  BEN_TRACE_LINE(369);
  auto lo = (v % static_cast<int64_t>(16LL));
  BEN_TRACE_LINE(370);
  return (ben::to_str(ben::ben_slice(hex, hi, (hi + static_cast<int64_t>(1LL)))) + ben::to_str(ben::ben_slice(hex, lo, (lo + static_cast<int64_t>(1LL)))));
}

ben::String settings___plist_color_hex(const ben::String& xml, const ben::String& key_name, const ben::String& fallback) {
  BEN_TRACE_FN("settings___plist_color_hex", "src/settings.ben", 372);
  BEN_TRACE_LINE(373);
  auto k = (ben::String("<key>") + ben::to_str(key_name) + ben::String("</key>"));
  BEN_TRACE_LINE(374);
  auto pos = string__index_of(xml, k);
  BEN_TRACE_LINE(375);
  if ((pos < static_cast<int64_t>(0LL))) {
    return fallback;
  }
  BEN_TRACE_LINE(377);
  auto sub = ben::ben_slice(xml, pos, static_cast<int64_t>(xml.size()));
  BEN_TRACE_LINE(378);
  auto d1 = string__index_of(sub, ben::String("</dict>"));
  BEN_TRACE_LINE(379);
  auto block = sub;
  BEN_TRACE_LINE(380);
  if ((d1 > static_cast<int64_t>(0LL))) {
    block = ben::ben_slice(sub, static_cast<int64_t>(0LL), d1);
  }
  BEN_TRACE_LINE(382);
  auto r = settings___plist_real_after(block, ben::String("Red Component"));
  BEN_TRACE_LINE(383);
  auto g = settings___plist_real_after(block, ben::String("Green Component"));
  BEN_TRACE_LINE(384);
  auto b = settings___plist_real_after(block, ben::String("Blue Component"));
  BEN_TRACE_LINE(385);
  return (ben::String("#") + ben::to_str(settings___to_hex2(r)) + ben::to_str(settings___to_hex2(g)) + ben::to_str(settings___to_hex2(b)));
}

ben::Option<TesseraTheme> settings__import_itermcolors(const ben::String& path) {
  BEN_TRACE_FN("settings__import_itermcolors", "src/settings.ben", 388);
  BEN_TRACE_LINE(389);
  auto xml = ben::or_else(fs__read_text(path), ben::String(""));
  BEN_TRACE_LINE(390);
  if ((xml.empty() || (!ben::contains_any(xml, ben::String("Background Color"))))) {
    return ben::None;
  }
  BEN_TRACE_LINE(392);
  auto name = fs__basename(path);
  BEN_TRACE_LINE(393);
  if (ben::str_ends_with(name, ben::String(".itermcolors"))) {
    name = ben::ben_slice(name, static_cast<int64_t>(0LL), (__ben_field_or_len(name) - static_cast<int64_t>(12LL)));
  }
  BEN_TRACE_LINE(395);
  auto bg = settings___plist_color_hex(xml, ben::String("Background Color"), ben::String("#1b1d20"));
  BEN_TRACE_LINE(396);
  auto fg = settings___plist_color_hex(xml, ben::String("Foreground Color"), ben::String("#d7dade"));
  BEN_TRACE_LINE(397);
  auto cur = settings___plist_color_hex(xml, ben::String("Cursor Color"), fg);
  BEN_TRACE_LINE(398);
  auto sel = settings___plist_color_hex(xml, ben::String("Selection Color"), ben::String("#36404d"));
  BEN_TRACE_LINE(399);
  auto a0 = settings___plist_color_hex(xml, ben::String("Ansi 0 Color"), ben::String("#2a2d32"));
  BEN_TRACE_LINE(400);
  auto a1 = settings___plist_color_hex(xml, ben::String("Ansi 1 Color"), ben::String("#ef6b73"));
  BEN_TRACE_LINE(401);
  auto a2 = settings___plist_color_hex(xml, ben::String("Ansi 2 Color"), ben::String("#8fcf7a"));
  BEN_TRACE_LINE(402);
  auto a3 = settings___plist_color_hex(xml, ben::String("Ansi 3 Color"), ben::String("#e8c46b"));
  BEN_TRACE_LINE(403);
  auto a4 = settings___plist_color_hex(xml, ben::String("Ansi 4 Color"), ben::String("#62a8f0"));
  BEN_TRACE_LINE(404);
  auto a5 = settings___plist_color_hex(xml, ben::String("Ansi 5 Color"), ben::String("#c792ea"));
  BEN_TRACE_LINE(405);
  auto a6 = settings___plist_color_hex(xml, ben::String("Ansi 6 Color"), ben::String("#5cc8c8"));
  BEN_TRACE_LINE(406);
  auto a7 = settings___plist_color_hex(xml, ben::String("Ansi 7 Color"), ben::String("#c9ccd1"));
  BEN_TRACE_LINE(407);
  return ben::some(settings__make_theme(name, bg, fg, cur, sel, a0, a1, a2, a3, a4, a5, a6, a7, ben::String("itermcolors")));
}

ProfileConfig settings__default_profile() {
  BEN_TRACE_FN("settings__default_profile", "src/settings.ben", 409);
  BEN_TRACE_LINE(410);
  return ProfileConfig{ben::String("Default"), ben::String("login"), ben::String(""), ben::String("recycle"), ben::String(""), ben::String("fixed"), ben::String("Tessera OLED"), ben::String("Catppuccin Mocha"), ben::String("Tango Light"), ben::String("UbuntuMono Nerd Font"), static_cast<int64_t>(11LL), static_cast<int64_t>(10000LL), false, static_cast<int64_t>(10LL), ben::String("block"), false, true, static_cast<int64_t>(0LL), ben::make_arr_or_tup(KeyMapping{ben::String("Ctrl+Shift+T"), ben::String("new_tab"), ben::String("terminal")}, KeyMapping{ben::String("Ctrl+Shift+J"), ben::String("new_tab"), ben::String("notebook")}, KeyMapping{ben::String("Ctrl+Shift+D"), ben::String("split_v"), ben::String("")}, KeyMapping{ben::String("Ctrl+Shift+E"), ben::String("split_h"), ben::String("")}, KeyMapping{ben::String("Ctrl+F"), ben::String("find"), ben::String("")}, KeyMapping{ben::String("Ctrl+,"), ben::String("prefs"), ben::String("general")}), ben::make_arr_or_tup(TriggerRule{ben::String("error:|FATAL:"), ben::String("highlight"), ben::String("red"), true}, TriggerRule{ben::String("warning:"), ben::String("highlight"), ben::String("yellow"), true})};
}

TesseraSettings settings__default_settings() {
  BEN_TRACE_FN("settings__default_settings", "src/settings.ben", 443);
  BEN_TRACE_LINE(444);
  return TesseraSettings{static_cast<int64_t>(2LL), true, false, true, true, false, true, true, ben::String("top"), false, false, true, false, false, true, static_cast<int64_t>(22LL), true, ben::String("menu"), false, true, ben::String("emacs"), true, ben::String("auto"), ben::String("rich"), ben::String("bensh"), ben::String("terminal"), ben::String("emacs -nw"), ben::String("Default"), [&]() { auto _v0 = settings__default_profile(); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }(), AiSettings{[&]() { auto _v0 = AiProvider{ben::String("ollama"), ben::String("Ollama"), ben::String("openai"), ben::String("http://localhost:11434/v1"), ben::String(""), true}; ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }(), ben::String("ollama/qwen3.5:4b"), ben::String("hearth/default"), ben::String("hearth/default"), true, true, true}};
}

TesseraSettings settings__load_settings() {
  BEN_TRACE_FN("settings__load_settings", "src/settings.ben", 487);
  BEN_TRACE_LINE(488);
  auto s = settings__default_settings();
  BEN_TRACE_LINE(489);
  auto p = settings__settings_path();
  BEN_TRACE_LINE(490);
  if ((!fs__path_exists(p))) {
    return s;
  }
  BEN_TRACE_LINE(492);
  auto raw = ben::or_else(fs__read_text(p), ben::String(""));
  BEN_TRACE_LINE(493);
  if (raw.empty()) {
    return s;
  }
  BEN_TRACE_LINE(495);
  auto j = json__parse(raw);
  BEN_TRACE_LINE(496);
  s.restore_sessions = ben::or_else(Json__as_bool(Json__get(j, ben::String("restore_sessions"))), s.restore_sessions);
  BEN_TRACE_LINE(497);
  s.local_mode = ben::or_else(Json__as_bool(Json__get(j, ben::String("local_mode"))), s.local_mode);
  BEN_TRACE_LINE(498);
  s.confirm_close_multiple = ben::or_else(Json__as_bool(Json__get(j, ben::String("confirm_close_multiple"))), s.confirm_close_multiple);
  BEN_TRACE_LINE(499);
  s.copy_on_select = ben::or_else(Json__as_bool(Json__get(j, ben::String("copy_on_select"))), s.copy_on_select);
  BEN_TRACE_LINE(500);
  s.copy_trailing_newline = ben::or_else(Json__as_bool(Json__get(j, ben::String("copy_trailing_newline"))), s.copy_trailing_newline);
  BEN_TRACE_LINE(501);
  s.clipboard_access = ben::or_else(Json__as_bool(Json__get(j, ben::String("clipboard_access"))), s.clipboard_access);
  BEN_TRACE_LINE(502);
  s.always_show_tabs = ben::or_else(Json__as_bool(Json__get(j, ben::String("always_show_tabs"))), s.always_show_tabs);
  BEN_TRACE_LINE(503);
  s.tab_position = ben::or_else(Json__as_str(Json__get(j, ben::String("tab_position"))), s.tab_position);
  BEN_TRACE_LINE(504);
  s.show_tab_numbers = ben::or_else(Json__as_bool(Json__get(j, ben::String("show_tab_numbers"))), s.show_tab_numbers);
  BEN_TRACE_LINE(505);
  s.tab_close_buttons = ben::or_else(Json__as_bool(Json__get(j, ben::String("tab_close_buttons"))), s.tab_close_buttons);
  BEN_TRACE_LINE(506);
  s.show_activity = ben::or_else(Json__as_bool(Json__get(j, ben::String("show_activity"))), s.show_activity);
  BEN_TRACE_LINE(507);
  s.stretch_tabs = ben::or_else(Json__as_bool(Json__get(j, ben::String("stretch_tabs"))), s.stretch_tabs);
  BEN_TRACE_LINE(508);
  s.pane_titles = ben::or_else(Json__as_bool(Json__get(j, ben::String("pane_titles"))), s.pane_titles);
  BEN_TRACE_LINE(509);
  s.dim_inactive = ben::or_else(Json__as_bool(Json__get(j, ben::String("dim_inactive"))), s.dim_inactive);
  BEN_TRACE_LINE(510);
  s.middle_click_pastes = ben::or_else(Json__as_bool(Json__get(j, ben::String("middle_click_pastes"))), s.middle_click_pastes);
  BEN_TRACE_LINE(511);
  s.right_click = ben::or_else(Json__as_str(Json__get(j, ben::String("right_click"))), s.right_click);
  BEN_TRACE_LINE(512);
  s.focus_follows_mouse = ben::or_else(Json__as_bool(Json__get(j, ben::String("focus_follows_mouse"))), s.focus_follows_mouse);
  BEN_TRACE_LINE(513);
  s.input_editor = ben::or_else(Json__as_bool(Json__get(j, ben::String("input_editor"))), s.input_editor);
  BEN_TRACE_LINE(514);
  s.editor_keys = ben::or_else(Json__as_str(Json__get(j, ben::String("editor_keys"))), s.editor_keys);
  BEN_TRACE_LINE(515);
  s.editor_prompt = ben::or_else(Json__as_bool(Json__get(j, ben::String("editor_prompt"))), s.editor_prompt);
  BEN_TRACE_LINE(516);
  s.prompt_engine = ben::or_else(Json__as_str(Json__get(j, ben::String("prompt_engine"))), s.prompt_engine);
  BEN_TRACE_LINE(517);
  s.markdown_style = ben::or_else(Json__as_str(Json__get(j, ben::String("markdown_style"))), s.markdown_style);
  BEN_TRACE_LINE(518);
  s.notebook_kernel = ben::or_else(Json__as_str(Json__get(j, ben::String("notebook_kernel"))), s.notebook_kernel);
  BEN_TRACE_LINE(519);
  s.new_tab_view = ben::or_else(Json__as_str(Json__get(j, ben::String("new_tab_view"))), s.new_tab_view);
  BEN_TRACE_LINE(520);
  s.terminal_editor = ben::or_else(Json__as_str(Json__get(j, ben::String("terminal_editor"))), s.terminal_editor);
  BEN_TRACE_LINE(521);
  s.default_profile = ben::or_else(Json__as_str(Json__get(j, ben::String("default_profile"))), s.default_profile);
  BEN_TRACE_LINE(523);
  auto pidx = string__index_of(raw, ben::String("\"profiles\""));
  BEN_TRACE_LINE(524);
  if ((pidx >= static_cast<int64_t>(0LL))) {
    auto psub = ben::ben_slice(raw, pidx, static_cast<int64_t>(raw.size()));
    auto objs = settings___extract_json_array_items(psub);
    if ((__ben_field_or_len(objs) > static_cast<int64_t>(0LL))) {
      auto pj = json__parse(ben::get_idx<0>(objs));
      auto prof = ben::get_idx<0>(s.profiles);
      prof.name = ben::or_else(Json__as_str(Json__get(pj, ben::String("name"))), prof.name);
      prof.command_mode = ben::or_else(Json__as_str(Json__get(pj, ben::String("command_mode"))), prof.command_mode);
      prof.command = ben::or_else(Json__as_str(Json__get(pj, ben::String("command"))), prof.command);
      prof.theme_mode = ben::or_else(Json__as_str(Json__get(pj, ben::String("theme_mode"))), prof.theme_mode);
      prof.theme = ben::or_else(Json__as_str(Json__get(pj, ben::String("theme"))), prof.theme);
      prof.theme_dark = ben::or_else(Json__as_str(Json__get(pj, ben::String("theme_dark"))), prof.theme_dark);
      prof.theme_light = ben::or_else(Json__as_str(Json__get(pj, ben::String("theme_light"))), prof.theme_light);
      prof.font_family = ben::or_else(Json__as_str(Json__get(pj, ben::String("font_family"))), prof.font_family);
      prof.cursor_style = ben::or_else(Json__as_str(Json__get(pj, ben::String("cursor_style"))), prof.cursor_style);
      prof.cursor_blink = ben::or_else(Json__as_bool(Json__get(pj, ben::String("cursor_blink"))), prof.cursor_blink);
      prof.show_marks = ben::or_else(Json__as_bool(Json__get(pj, ben::String("show_marks"))), prof.show_marks);
      prof.scrollback = ben::or_else(Json__as_i64(Json__get(pj, ben::String("scrollback"))), prof.scrollback);
      prof.unlimited_scrollback = ben::or_else(Json__as_bool(Json__get(pj, ben::String("unlimited_scrollback"))), prof.unlimited_scrollback);
      s.profiles.set(static_cast<int64_t>(0LL), prof);
    }
  }
  BEN_TRACE_LINE(544);
  return s;
}

ben::String settings___bstr(bool b) {
  BEN_TRACE_FN("settings___bstr", "src/settings.ben", 546);
  BEN_TRACE_LINE(547);
  if (b) {
    return ben::String("true");
  }
  BEN_TRACE_LINE(549);
  return ben::String("false");
}

bool settings__save_settings(const TesseraSettings& s) {
  BEN_TRACE_FN("settings__save_settings", "src/settings.ben", 551);
  BEN_TRACE_LINE(552);
  auto dir = settings__config_dir();
  BEN_TRACE_LINE(553);
  (void)(fs__mkdir_p(dir));
  BEN_TRACE_LINE(554);
  auto prof = ben::get_idx<0>(s.profiles);
  BEN_TRACE_LINE(555);
  ben::Array<ben::String> lines = ben::make_arr_or_tup(ben::String("{"), (ben::String("  \"version\": ") + ben::to_str(s.version) + ben::String(",")), (ben::String("  \"restore_sessions\": ") + ben::to_str(settings___bstr(s.restore_sessions)) + ben::String(",")), (ben::String("  \"local_mode\": ") + ben::to_str(settings___bstr(s.local_mode)) + ben::String(",")), (ben::String("  \"confirm_close_multiple\": ") + ben::to_str(settings___bstr(s.confirm_close_multiple)) + ben::String(",")), (ben::String("  \"copy_on_select\": ") + ben::to_str(settings___bstr(s.copy_on_select)) + ben::String(",")), (ben::String("  \"copy_trailing_newline\": ") + ben::to_str(settings___bstr(s.copy_trailing_newline)) + ben::String(",")), (ben::String("  \"clipboard_access\": ") + ben::to_str(settings___bstr(s.clipboard_access)) + ben::String(",")), (ben::String("  \"always_show_tabs\": ") + ben::to_str(settings___bstr(s.always_show_tabs)) + ben::String(",")), (ben::String("  \"tab_position\": ") + ben::to_str(json__quote(s.tab_position)) + ben::String(",")), (ben::String("  \"show_tab_numbers\": ") + ben::to_str(settings___bstr(s.show_tab_numbers)) + ben::String(",")), (ben::String("  \"tab_close_buttons\": ") + ben::to_str(settings___bstr(s.tab_close_buttons)) + ben::String(",")), (ben::String("  \"show_activity\": ") + ben::to_str(settings___bstr(s.show_activity)) + ben::String(",")), (ben::String("  \"stretch_tabs\": ") + ben::to_str(settings___bstr(s.stretch_tabs)) + ben::String(",")), (ben::String("  \"pane_titles\": ") + ben::to_str(settings___bstr(s.pane_titles)) + ben::String(",")), (ben::String("  \"dim_inactive\": ") + ben::to_str(settings___bstr(s.dim_inactive)) + ben::String(",")), (ben::String("  \"middle_click_pastes\": ") + ben::to_str(settings___bstr(s.middle_click_pastes)) + ben::String(",")), (ben::String("  \"right_click\": ") + ben::to_str(json__quote(s.right_click)) + ben::String(",")), (ben::String("  \"focus_follows_mouse\": ") + ben::to_str(settings___bstr(s.focus_follows_mouse)) + ben::String(",")), (ben::String("  \"input_editor\": ") + ben::to_str(settings___bstr(s.input_editor)) + ben::String(",")), (ben::String("  \"editor_keys\": ") + ben::to_str(json__quote(s.editor_keys)) + ben::String(",")), (ben::String("  \"editor_prompt\": ") + ben::to_str(settings___bstr(s.editor_prompt)) + ben::String(",")), (ben::String("  \"prompt_engine\": ") + ben::to_str(json__quote(s.prompt_engine)) + ben::String(",")), (ben::String("  \"markdown_style\": ") + ben::to_str(json__quote(s.markdown_style)) + ben::String(",")), (ben::String("  \"notebook_kernel\": ") + ben::to_str(json__quote(s.notebook_kernel)) + ben::String(",")), (ben::String("  \"new_tab_view\": ") + ben::to_str(json__quote(s.new_tab_view)) + ben::String(",")), (ben::String("  \"terminal_editor\": ") + ben::to_str(json__quote(s.terminal_editor)) + ben::String(",")), (ben::String("  \"default_profile\": ") + ben::to_str(json__quote(s.default_profile)) + ben::String(",")), ben::String("  \"profiles\": ["), ben::String("    {"), (ben::String("      \"name\": ") + ben::to_str(json__quote(prof.name)) + ben::String(",")), (ben::String("      \"command_mode\": ") + ben::to_str(json__quote(prof.command_mode)) + ben::String(",")), (ben::String("      \"command\": ") + ben::to_str(json__quote(prof.command)) + ben::String(",")), (ben::String("      \"theme_mode\": ") + ben::to_str(json__quote(prof.theme_mode)) + ben::String(",")), (ben::String("      \"theme\": ") + ben::to_str(json__quote(prof.theme)) + ben::String(",")), (ben::String("      \"theme_dark\": ") + ben::to_str(json__quote(prof.theme_dark)) + ben::String(",")), (ben::String("      \"theme_light\": ") + ben::to_str(json__quote(prof.theme_light)) + ben::String(",")), (ben::String("      \"font_family\": ") + ben::to_str(json__quote(prof.font_family)) + ben::String(",")), (ben::String("      \"font_size\": ") + ben::to_str(prof.font_size) + ben::String(",")), (ben::String("      \"cursor_style\": ") + ben::to_str(json__quote(prof.cursor_style)) + ben::String(",")), (ben::String("      \"cursor_blink\": ") + ben::to_str(settings___bstr(prof.cursor_blink)) + ben::String(",")), (ben::String("      \"show_marks\": ") + ben::to_str(settings___bstr(prof.show_marks)) + ben::String(",")), (ben::String("      \"scrollback\": ") + ben::to_str(prof.scrollback) + ben::String(",")), (ben::String("      \"unlimited_scrollback\": ") + ben::to_str(settings___bstr(prof.unlimited_scrollback))), ben::String("    }"), ben::String("  ]"), ben::String("}"));
  BEN_TRACE_LINE(604);
  auto body = (ben::to_str(ben::str_join(lines, ben::String("\n"))) + ben::String("\n"));
  BEN_TRACE_LINE(605);
  auto res = fs__write_text(settings__settings_path(), body);
  BEN_TRACE_LINE(606);
  return static_cast<bool>(res);
}

