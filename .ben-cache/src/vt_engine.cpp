#include "ben_common.hpp"

VtColor vt_engine__vt_color_default() {
  BEN_TRACE_FN("vt_engine__vt_color_default", "src/vt_engine.ben", 132);
  BEN_TRACE_LINE(133);
  return VtColor{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)};
}

VtColor vt_engine__vt_color_idx(int64_t idx) {
  BEN_TRACE_FN("vt_engine__vt_color_idx", "src/vt_engine.ben", 135);
  BEN_TRACE_LINE(136);
  return VtColor{static_cast<int64_t>(1LL), idx, static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)};
}

VtColor vt_engine__vt_color_rgb(int64_t r, int64_t g, int64_t b) {
  BEN_TRACE_FN("vt_engine__vt_color_rgb", "src/vt_engine.ben", 138);
  BEN_TRACE_LINE(139);
  return VtColor{static_cast<int64_t>(2LL), r, g, b};
}

VtStyle vt_engine__vt_style_default() {
  BEN_TRACE_FN("vt_engine__vt_style_default", "src/vt_engine.ben", 141);
  BEN_TRACE_LINE(142);
  return VtStyle{vt_engine__vt_color_default(), vt_engine__vt_color_default(), vt_engine__vt_color_default(), false, false, false, static_cast<int64_t>(0LL), false, false, false, false, false, static_cast<int64_t>(0LL)};
}

VtGridCell vt_engine__vt_blank_cell(const VtStyle& st) {
  BEN_TRACE_FN("vt_engine__vt_blank_cell", "src/vt_engine.ben", 158);
  BEN_TRACE_LINE(159);
  return VtGridCell{ben::String(" "), static_cast<int64_t>(1LL), st.fg, st.bg, st.ul, false, false, false, static_cast<int64_t>(0LL), false, false, static_cast<int64_t>(0LL)};
}

VtRow vt_engine__vt_make_row(int64_t cols, const VtStyle& st) {
  BEN_TRACE_FN("vt_engine__vt_make_row", "src/vt_engine.ben", 174);
  BEN_TRACE_LINE(175);
  ben::Array<VtGridCell> cells;
  BEN_TRACE_LINE(176);
  int64_t c = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(177);
  while ((c < cols)) {
    cells.push_back(vt_engine__vt_blank_cell(st));
    c += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(180);
  return VtRow{ben::move(cells), false, ben::String(""), static_cast<int64_t>(0LL)};
}

ben::Array<VtRow> vt_engine__vt_make_grid(int64_t cols, int64_t rows, const VtStyle& st) {
  BEN_TRACE_FN("vt_engine__vt_make_grid", "src/vt_engine.ben", 182);
  BEN_TRACE_LINE(183);
  ben::Array<VtRow> g;
  BEN_TRACE_LINE(184);
  int64_t r = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(185);
  while ((r < rows)) {
    g.push_back(vt_engine__vt_make_row(cols, st));
    r += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(188);
  return g;
}

VtTerminal vt_engine__vt_new(int64_t cols, int64_t rows) {
  BEN_TRACE_FN("vt_engine__vt_new", "src/vt_engine.ben", 190);
  BEN_TRACE_LINE(191);
  auto c = ((cols < static_cast<int64_t>(1LL)) ? (static_cast<int64_t>(80LL)) : (cols));
  BEN_TRACE_LINE(192);
  auto r = ((rows < static_cast<int64_t>(1LL)) ? (static_cast<int64_t>(24LL)) : (rows));
  BEN_TRACE_LINE(193);
  auto st = vt_engine__vt_style_default();
  BEN_TRACE_LINE(194);
  return VtTerminal{c, r, vt_engine__vt_make_grid(c, r, st), vt_engine__vt_make_grid(c, r, st), {}, static_cast<int64_t>(10000LL), false, static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, static_cast<int64_t>(0LL), (r - static_cast<int64_t>(1LL)), true, static_cast<int64_t>(1LL), st, true, false, false, false, false, static_cast<int64_t>(0LL), false, {}, ben::String(""), ben::String(""), [&]() { auto _v0 = ben::String(""); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }(), ben::String(""), {}, {}, {}, static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), ben::String(""), ben::String(""), ben::String(""), static_cast<int64_t>(0LL)};
}

ben::String vt_engine___esc() {
  BEN_TRACE_FN("vt_engine___esc", "src/vt_engine.ben", 237);
  BEN_TRACE_LINE(237);
  return ben::str_from_byte(static_cast<int64_t>(27LL));
}

int64_t vt_engine___clamp(int64_t v, int64_t lo, int64_t hi) {
  BEN_TRACE_FN("vt_engine___clamp", "src/vt_engine.ben", 239);
  BEN_TRACE_LINE(240);
  if ((v < lo)) {
    return lo;
  }
  BEN_TRACE_LINE(242);
  if ((v > hi)) {
    return hi;
  }
  BEN_TRACE_LINE(244);
  return v;
}

int64_t vt_engine___parse_i64_or(const ben::String& s, int64_t defv) {
  BEN_TRACE_FN("vt_engine___parse_i64_or", "src/vt_engine.ben", 246);
  BEN_TRACE_LINE(247);
  auto t = s.trim();
  BEN_TRACE_LINE(248);
  if (t.empty()) {
    return defv;
  }
  BEN_TRACE_LINE(250);
  int64_t val = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(251);
  auto neg = false;
  BEN_TRACE_LINE(252);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(253);
  if ((ben::str_byte_at(t, static_cast<int64_t>(0LL)) == static_cast<int64_t>(45LL))) {
    neg = true;
    i = static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(256);
  auto any = false;
  BEN_TRACE_LINE(257);
  while ((i < __ben_field_or_len(t))) {
    auto b = ben::str_byte_at(t, i);
    if (((b >= static_cast<int64_t>(48LL)) && (b <= static_cast<int64_t>(57LL)))) {
      val = ((val * static_cast<int64_t>(10LL)) + (b - static_cast<int64_t>(48LL)));
      any = true;
    } else {
      break;
    }
    i += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(265);
  if ((!any)) {
    return defv;
  }
  BEN_TRACE_LINE(267);
  if (neg) {
    return (static_cast<int64_t>(0LL) - val);
  }
  BEN_TRACE_LINE(269);
  return val;
}

ben::Array<ben::String> vt_engine___split_params(const ben::String& s, const ben::String& sep) {
  BEN_TRACE_FN("vt_engine___split_params", "src/vt_engine.ben", 271);
  BEN_TRACE_LINE(272);
  if (s.empty()) {
    return {};
  }
  BEN_TRACE_LINE(274);
  return string__split(s, sep);
}

int64_t vt_engine___utf8_codepoint(const ben::String& ch) {
  BEN_TRACE_FN("vt_engine___utf8_codepoint", "src/vt_engine.ben", 277);
  BEN_TRACE_LINE(278);
  auto n = __ben_field_or_len(ch);
  BEN_TRACE_LINE(279);
  if ((n == static_cast<int64_t>(0LL))) {
    return static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(281);
  auto b0 = ben::str_byte_at(ch, static_cast<int64_t>(0LL));
  BEN_TRACE_LINE(282);
  if ((b0 < static_cast<int64_t>(128LL))) {
    return b0;
  }
  BEN_TRACE_LINE(284);
  if (((n >= static_cast<int64_t>(2LL)) && ((b0 & static_cast<int64_t>(224LL)) == static_cast<int64_t>(192LL)))) {
    auto b1 = ben::str_byte_at(ch, static_cast<int64_t>(1LL));
    return (((b0 & static_cast<int64_t>(31LL)) << static_cast<int64_t>(6LL)) | (b1 & static_cast<int64_t>(63LL)));
  }
  BEN_TRACE_LINE(287);
  if (((n >= static_cast<int64_t>(3LL)) && ((b0 & static_cast<int64_t>(240LL)) == static_cast<int64_t>(224LL)))) {
    auto b1 = ben::str_byte_at(ch, static_cast<int64_t>(1LL));
    auto b2 = ben::str_byte_at(ch, static_cast<int64_t>(2LL));
    return ((((b0 & static_cast<int64_t>(15LL)) << static_cast<int64_t>(12LL)) | ((b1 & static_cast<int64_t>(63LL)) << static_cast<int64_t>(6LL))) | (b2 & static_cast<int64_t>(63LL)));
  }
  BEN_TRACE_LINE(291);
  if (((n >= static_cast<int64_t>(4LL)) && ((b0 & static_cast<int64_t>(248LL)) == static_cast<int64_t>(240LL)))) {
    auto b1 = ben::str_byte_at(ch, static_cast<int64_t>(1LL));
    auto b2 = ben::str_byte_at(ch, static_cast<int64_t>(2LL));
    auto b3 = ben::str_byte_at(ch, static_cast<int64_t>(3LL));
    return (((((b0 & static_cast<int64_t>(7LL)) << static_cast<int64_t>(18LL)) | ((b1 & static_cast<int64_t>(63LL)) << static_cast<int64_t>(12LL))) | ((b2 & static_cast<int64_t>(63LL)) << static_cast<int64_t>(6LL))) | (b3 & static_cast<int64_t>(63LL)));
  }
  BEN_TRACE_LINE(296);
  return b0;
}

int64_t vt_engine__vt_wcwidth(int64_t cp) {
  BEN_TRACE_FN("vt_engine__vt_wcwidth", "src/vt_engine.ben", 299);
  BEN_TRACE_LINE(300);
  if (((((cp == static_cast<int64_t>(0LL)) || ((cp >= static_cast<int64_t>(768LL)) && (cp <= static_cast<int64_t>(879LL)))) || ((cp >= static_cast<int64_t>(65024LL)) && (cp <= static_cast<int64_t>(65039LL)))) || (cp == static_cast<int64_t>(8205LL)))) {
    return static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(302);
  if (((((((((cp >= static_cast<int64_t>(4352LL)) && (cp <= static_cast<int64_t>(4447LL))) || ((cp >= static_cast<int64_t>(11904LL)) && (cp <= static_cast<int64_t>(42191LL)))) || ((cp >= static_cast<int64_t>(44032LL)) && (cp <= static_cast<int64_t>(55203LL)))) || ((cp >= static_cast<int64_t>(63744LL)) && (cp <= static_cast<int64_t>(64255LL)))) || ((cp >= static_cast<int64_t>(65280LL)) && (cp <= static_cast<int64_t>(65376LL)))) || ((cp >= static_cast<int64_t>(127744LL)) && (cp <= static_cast<int64_t>(129791LL)))) || ((cp >= static_cast<int64_t>(131072LL)) && (cp <= static_cast<int64_t>(196605LL))))) {
    return static_cast<int64_t>(2LL);
  }
  BEN_TRACE_LINE(304);
  return static_cast<int64_t>(1LL);
}

void vt_engine___scroll_up_region(VtTerminal& vt, int64_t top, int64_t bot, int64_t n) {
  BEN_TRACE_FN("vt_engine___scroll_up_region", "src/vt_engine.ben", 306);
  BEN_TRACE_LINE(307);
  auto count = n;
  BEN_TRACE_LINE(308);
  if ((count < static_cast<int64_t>(1LL))) {
    count = static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(310);
  if ((((top < static_cast<int64_t>(0LL)) || (bot >= vt.rows)) || (top > bot))) {
    return;
  }
  BEN_TRACE_LINE(312);
  int64_t step = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(313);
  while ((step < count)) {
    if ((((!vt.in_alt_screen) && (top == static_cast<int64_t>(0LL))) && (bot == (vt.rows - static_cast<int64_t>(1LL))))) {
      vt.scrollback.push_back(ben::get_idx<0>(vt.grid));
      if ((__ben_field_or_len(vt.scrollback) > vt.max_scrollback)) {
        vt.scrollback = ben::ben_slice(vt.scrollback, (__ben_field_or_len(vt.scrollback) - vt.max_scrollback), static_cast<int64_t>(vt.scrollback.size()));
      }
    }
    auto r = top;
    while ((r < bot)) {
      vt.grid.set(r, vt.grid[(r + static_cast<int64_t>(1LL))]);
      r += static_cast<int64_t>(1LL);
    }
    vt.grid.set(bot, vt_engine__vt_make_row(vt.cols, vt.style));
    step += static_cast<int64_t>(1LL);
  }
}

void vt_engine___scroll_down_region(VtTerminal& vt, int64_t top, int64_t bot, int64_t n) {
  BEN_TRACE_FN("vt_engine___scroll_down_region", "src/vt_engine.ben", 325);
  BEN_TRACE_LINE(326);
  auto count = n;
  BEN_TRACE_LINE(327);
  if ((count < static_cast<int64_t>(1LL))) {
    count = static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(329);
  if ((((top < static_cast<int64_t>(0LL)) || (bot >= vt.rows)) || (top > bot))) {
    return;
  }
  BEN_TRACE_LINE(331);
  int64_t step = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(332);
  while ((step < count)) {
    auto r = bot;
    while ((r > top)) {
      vt.grid.set(r, vt.grid[(r - static_cast<int64_t>(1LL))]);
      r -= static_cast<int64_t>(1LL);
    }
    vt.grid.set(top, vt_engine__vt_make_row(vt.cols, vt.style));
    step += static_cast<int64_t>(1LL);
  }
}

void vt_engine___linefeed(VtTerminal& vt) {
  BEN_TRACE_FN("vt_engine___linefeed", "src/vt_engine.ben", 340);
  BEN_TRACE_LINE(341);
  vt.pending_wrap = false;
  BEN_TRACE_LINE(342);
  if ((vt.cy == vt.scroll_bottom)) {
    vt_engine___scroll_up_region(vt, vt.scroll_top, vt.scroll_bottom, static_cast<int64_t>(1LL));
  } else {
    if (((vt.cy + static_cast<int64_t>(1LL)) < vt.rows)) {
      vt.cy += static_cast<int64_t>(1LL);
    }
  }
}

void vt_engine___reverse_index(VtTerminal& vt) {
  BEN_TRACE_FN("vt_engine___reverse_index", "src/vt_engine.ben", 347);
  BEN_TRACE_LINE(348);
  vt.pending_wrap = false;
  BEN_TRACE_LINE(349);
  if ((vt.cy == vt.scroll_top)) {
    vt_engine___scroll_down_region(vt, vt.scroll_top, vt.scroll_bottom, static_cast<int64_t>(1LL));
  } else {
    if ((vt.cy > static_cast<int64_t>(0LL))) {
      vt.cy -= static_cast<int64_t>(1LL);
    }
  }
}

void vt_engine___put_glyph(VtTerminal& vt, const ben::String& ch) {
  BEN_TRACE_FN("vt_engine___put_glyph", "src/vt_engine.ben", 354);
  BEN_TRACE_LINE(355);
  auto cp = vt_engine___utf8_codepoint(ch);
  BEN_TRACE_LINE(357);
  if ((((cp >= static_cast<int64_t>(57344LL)) && (cp <= static_cast<int64_t>(63743LL))) || ((cp >= static_cast<int64_t>(983040LL)) && (cp <= static_cast<int64_t>(1048573LL))))) {
    return;
  }
  BEN_TRACE_LINE(359);
  auto w = vt_engine__vt_wcwidth(cp);
  BEN_TRACE_LINE(360);
  if ((w == static_cast<int64_t>(0LL))) {
    auto px = ((vt.cx > static_cast<int64_t>(0LL)) ? ((vt.cx - static_cast<int64_t>(1LL))) : (static_cast<int64_t>(0LL)));
    if ((((vt.cy >= static_cast<int64_t>(0LL)) && (vt.cy < vt.rows)) && (px < vt.cols))) {
      vt.grid[vt.cy].cells[px].ch += ch;
    }
    return;
  }
  BEN_TRACE_LINE(366);
  if ((vt.pending_wrap && vt.autowrap)) {
    vt.grid[vt.cy].wrapped = true;
    vt.cx = static_cast<int64_t>(0LL);
    vt_engine___linefeed(vt);
  }
  BEN_TRACE_LINE(370);
  if ((((w == static_cast<int64_t>(2LL)) && (vt.cx == (vt.cols - static_cast<int64_t>(1LL)))) && vt.autowrap)) {
    vt.grid[vt.cy].wrapped = true;
    vt.cx = static_cast<int64_t>(0LL);
    vt_engine___linefeed(vt);
  }
  BEN_TRACE_LINE(374);
  if (((((vt.cy >= static_cast<int64_t>(0LL)) && (vt.cy < vt.rows)) && (vt.cx >= static_cast<int64_t>(0LL))) && (vt.cx < vt.cols))) {
    vt.grid[vt.cy].cells.set(vt.cx, VtGridCell{ch, w, vt.style.fg, vt.style.bg, vt.style.ul, vt.style.bold, vt.style.dim, vt.style.italic, vt.style.underline, vt.style.inverse, vt.style.strikethrough, vt.style.hyperlink_id});
    if (((w == static_cast<int64_t>(2LL)) && ((vt.cx + static_cast<int64_t>(1LL)) < vt.cols))) {
      vt.grid[vt.cy].cells.set((vt.cx + static_cast<int64_t>(1LL)), VtGridCell{ben::String(""), static_cast<int64_t>(0LL), vt.style.fg, vt.style.bg, vt.style.ul, vt.style.bold, vt.style.dim, vt.style.italic, vt.style.underline, vt.style.inverse, vt.style.strikethrough, vt.style.hyperlink_id});
    }
  }
  BEN_TRACE_LINE(404);
  if (((vt.cx + w) >= vt.cols)) {
    if (vt.autowrap) {
      vt.cx = (vt.cols - static_cast<int64_t>(1LL));
      vt.pending_wrap = true;
    } else {
      vt.cx = (vt.cols - static_cast<int64_t>(1LL));
    }
  } else {
    vt.cx += ben::move(w);
  }
}

void vt_engine___apply_sgr(VtTerminal& vt, const ben::String& raw) {
  BEN_TRACE_FN("vt_engine___apply_sgr", "src/vt_engine.ben", 413);
  BEN_TRACE_LINE(414);
  if (raw.empty()) {
    vt.style = vt_engine__vt_style_default();
    return;
  }
  BEN_TRACE_LINE(417);
  auto parts = vt_engine___split_params(raw, ben::String(";"));
  BEN_TRACE_LINE(418);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(419);
  while ((i < __ben_field_or_len(parts))) {
    auto tok = parts[i];
    if (ben::contains_any(tok, ben::String(":"))) {
      auto subs = vt_engine___split_params(tok, ben::String(":"));
      auto code = vt_engine___parse_i64_or(ben::get_idx<0>(subs), static_cast<int64_t>(0LL));
      if ((code == static_cast<int64_t>(4LL))) {
        vt.style.underline = ((__ben_field_or_len(subs) >= static_cast<int64_t>(2LL)) ? (vt_engine___parse_i64_or(ben::get_idx<1>(subs), static_cast<int64_t>(1LL))) : (static_cast<int64_t>(1LL)));
      } else {
        if ((((code == static_cast<int64_t>(38LL)) || (code == static_cast<int64_t>(48LL))) || (code == static_cast<int64_t>(58LL)))) {
          if (((__ben_field_or_len(subs) >= static_cast<int64_t>(3LL)) && (vt_engine___parse_i64_or(ben::get_idx<1>(subs), static_cast<int64_t>(0LL)) == static_cast<int64_t>(5LL)))) {
            auto c = vt_engine__vt_color_idx(vt_engine___parse_i64_or(ben::get_idx<2>(subs), static_cast<int64_t>(0LL)));
            if ((code == static_cast<int64_t>(38LL))) {
              vt.style.fg = c;
            } else {
              if ((code == static_cast<int64_t>(48LL))) {
                vt.style.bg = c;
              } else {
                vt.style.ul = c;
              }
            }
          } else {
            if (((__ben_field_or_len(subs) >= static_cast<int64_t>(5LL)) && (vt_engine___parse_i64_or(ben::get_idx<1>(subs), static_cast<int64_t>(0LL)) == static_cast<int64_t>(2LL)))) {
              auto off = ((__ben_field_or_len(subs) >= static_cast<int64_t>(6LL)) ? (static_cast<int64_t>(3LL)) : (static_cast<int64_t>(2LL)));
              auto c = vt_engine__vt_color_rgb(vt_engine___parse_i64_or(subs[off], static_cast<int64_t>(0LL)), vt_engine___parse_i64_or(subs[(off + static_cast<int64_t>(1LL))], static_cast<int64_t>(0LL)), vt_engine___parse_i64_or(subs[(off + static_cast<int64_t>(2LL))], static_cast<int64_t>(0LL)));
              if ((code == static_cast<int64_t>(38LL))) {
                vt.style.fg = c;
              } else {
                if ((code == static_cast<int64_t>(48LL))) {
                  vt.style.bg = c;
                } else {
                  vt.style.ul = c;
                }
              }
            }
          }
        }
      }
      i += static_cast<int64_t>(1LL);
      continue;
    }
    auto code = vt_engine___parse_i64_or(tok, static_cast<int64_t>(0LL));
    if ((code == static_cast<int64_t>(0LL))) {
      auto hl = vt.style.hyperlink_id;
      vt.style = vt_engine__vt_style_default();
      vt.style.hyperlink_id = hl;
    } else {
      if ((code == static_cast<int64_t>(1LL))) {
        vt.style.bold = true;
      } else {
        if ((code == static_cast<int64_t>(2LL))) {
          vt.style.dim = true;
        } else {
          if ((code == static_cast<int64_t>(3LL))) {
            vt.style.italic = true;
          } else {
            if ((code == static_cast<int64_t>(4LL))) {
              vt.style.underline = static_cast<int64_t>(1LL);
            } else {
              if (((code == static_cast<int64_t>(5LL)) || (code == static_cast<int64_t>(6LL)))) {
                vt.style.blink = true;
              } else {
                if ((code == static_cast<int64_t>(7LL))) {
                  vt.style.inverse = true;
                } else {
                  if ((code == static_cast<int64_t>(8LL))) {
                    vt.style.hidden = true;
                  } else {
                    if ((code == static_cast<int64_t>(9LL))) {
                      vt.style.strikethrough = true;
                    } else {
                      if ((code == static_cast<int64_t>(21LL))) {
                        vt.style.underline = static_cast<int64_t>(2LL);
                      } else {
                        if ((code == static_cast<int64_t>(22LL))) {
                          vt.style.bold = false;
                          vt.style.dim = false;
                        } else {
                          if ((code == static_cast<int64_t>(23LL))) {
                            vt.style.italic = false;
                          } else {
                            if ((code == static_cast<int64_t>(24LL))) {
                              vt.style.underline = static_cast<int64_t>(0LL);
                            } else {
                              if ((code == static_cast<int64_t>(25LL))) {
                                vt.style.blink = false;
                              } else {
                                if ((code == static_cast<int64_t>(27LL))) {
                                  vt.style.inverse = false;
                                } else {
                                  if ((code == static_cast<int64_t>(28LL))) {
                                    vt.style.hidden = false;
                                  } else {
                                    if ((code == static_cast<int64_t>(29LL))) {
                                      vt.style.strikethrough = false;
                                    } else {
                                      if (((code >= static_cast<int64_t>(30LL)) && (code <= static_cast<int64_t>(37LL)))) {
                                        vt.style.fg = vt_engine__vt_color_idx((code - static_cast<int64_t>(30LL)));
                                      } else {
                                        if ((code == static_cast<int64_t>(39LL))) {
                                          vt.style.fg = vt_engine__vt_color_default();
                                        } else {
                                          if (((code >= static_cast<int64_t>(40LL)) && (code <= static_cast<int64_t>(47LL)))) {
                                            vt.style.bg = vt_engine__vt_color_idx((code - static_cast<int64_t>(40LL)));
                                          } else {
                                            if ((code == static_cast<int64_t>(49LL))) {
                                              vt.style.bg = vt_engine__vt_color_default();
                                            } else {
                                              if ((code == static_cast<int64_t>(53LL))) {
                                                vt.style.overline = true;
                                              } else {
                                                if ((code == static_cast<int64_t>(55LL))) {
                                                  vt.style.overline = false;
                                                } else {
                                                  if ((code == static_cast<int64_t>(59LL))) {
                                                    vt.style.ul = vt_engine__vt_color_default();
                                                  } else {
                                                    if (((code >= static_cast<int64_t>(90LL)) && (code <= static_cast<int64_t>(97LL)))) {
                                                      vt.style.fg = vt_engine__vt_color_idx(((code - static_cast<int64_t>(90LL)) + static_cast<int64_t>(8LL)));
                                                    } else {
                                                      if (((code >= static_cast<int64_t>(100LL)) && (code <= static_cast<int64_t>(107LL)))) {
                                                        vt.style.bg = vt_engine__vt_color_idx(((code - static_cast<int64_t>(100LL)) + static_cast<int64_t>(8LL)));
                                                      } else {
                                                        if ((((code == static_cast<int64_t>(38LL)) || (code == static_cast<int64_t>(48LL))) || (code == static_cast<int64_t>(58LL)))) {
                                                          if ((((i + static_cast<int64_t>(2LL)) < __ben_field_or_len(parts)) && (vt_engine___parse_i64_or(parts[(i + static_cast<int64_t>(1LL))], static_cast<int64_t>(0LL)) == static_cast<int64_t>(5LL)))) {
                                                            auto c = vt_engine__vt_color_idx(vt_engine___parse_i64_or(parts[(i + static_cast<int64_t>(2LL))], static_cast<int64_t>(0LL)));
                                                            if ((code == static_cast<int64_t>(38LL))) {
                                                              vt.style.fg = c;
                                                            } else {
                                                              if ((code == static_cast<int64_t>(48LL))) {
                                                                vt.style.bg = c;
                                                              } else {
                                                                vt.style.ul = c;
                                                              }
                                                            }
                                                            i += static_cast<int64_t>(2LL);
                                                          } else {
                                                            if ((((i + static_cast<int64_t>(4LL)) < __ben_field_or_len(parts)) && (vt_engine___parse_i64_or(parts[(i + static_cast<int64_t>(1LL))], static_cast<int64_t>(0LL)) == static_cast<int64_t>(2LL)))) {
                                                              auto c = vt_engine__vt_color_rgb(vt_engine___parse_i64_or(parts[(i + static_cast<int64_t>(2LL))], static_cast<int64_t>(0LL)), vt_engine___parse_i64_or(parts[(i + static_cast<int64_t>(3LL))], static_cast<int64_t>(0LL)), vt_engine___parse_i64_or(parts[(i + static_cast<int64_t>(4LL))], static_cast<int64_t>(0LL)));
                                                              if ((code == static_cast<int64_t>(38LL))) {
                                                                vt.style.fg = c;
                                                              } else {
                                                                if ((code == static_cast<int64_t>(48LL))) {
                                                                  vt.style.bg = c;
                                                                } else {
                                                                  vt.style.ul = c;
                                                                }
                                                              }
                                                              i += static_cast<int64_t>(4LL);
                                                            }
                                                          }
                                                        }
                                                      }
                                                    }
                                                  }
                                                }
                                              }
                                            }
                                          }
                                        }
                                      }
                                    }
                                  }
                                }
                              }
                            }
                          }
                        }
                      }
                    }
                  }
                }
              }
            }
          }
        }
      }
    }
    i += static_cast<int64_t>(1LL);
  }
}

void vt_engine___set_dec_private_mode(VtTerminal& vt, int64_t mode, bool enable) {
  BEN_TRACE_FN("vt_engine___set_dec_private_mode", "src/vt_engine.ben", 525);
  BEN_TRACE_LINE(526);
  if ((mode == static_cast<int64_t>(1LL))) {
    vt.app_cursor_keys = enable;
  } else {
    if ((mode == static_cast<int64_t>(7LL))) {
      vt.autowrap = enable;
    } else {
      if ((mode == static_cast<int64_t>(25LL))) {
        vt.cursor_visible = enable;
      } else {
        if ((((mode == static_cast<int64_t>(47LL)) || (mode == static_cast<int64_t>(1047LL))) || (mode == static_cast<int64_t>(1049LL)))) {
          if ((enable && (!vt.in_alt_screen))) {
            if ((mode == static_cast<int64_t>(1049LL))) {
              vt.alt_saved_cx = vt.cx;
              vt.alt_saved_cy = vt.cy;
            }
            auto tmp = vt.grid;
            vt.grid = vt_engine__vt_make_grid(vt.cols, vt.rows, vt.style);
            vt.alt_grid = ben::move(tmp);
            vt.in_alt_screen = true;
            vt.cx = static_cast<int64_t>(0LL);
            vt.cy = static_cast<int64_t>(0LL);
            vt.pending_wrap = false;
            vt.scroll_top = static_cast<int64_t>(0LL);
            vt.scroll_bottom = (vt.rows - static_cast<int64_t>(1LL));
          } else {
            if (((!enable) && vt.in_alt_screen)) {
              vt.grid = vt.alt_grid;
              vt.alt_grid = vt_engine__vt_make_grid(vt.cols, vt.rows, vt.style);
              vt.in_alt_screen = false;
              if ((mode == static_cast<int64_t>(1049LL))) {
                vt.cx = vt.alt_saved_cx;
                vt.cy = vt.alt_saved_cy;
              }
              vt.pending_wrap = false;
              vt.scroll_top = static_cast<int64_t>(0LL);
              vt.scroll_bottom = (vt.rows - static_cast<int64_t>(1LL));
            }
          }
        } else {
          if ((((mode == static_cast<int64_t>(1000LL)) || (mode == static_cast<int64_t>(1002LL))) || (mode == static_cast<int64_t>(1003LL)))) {
            if (enable) {
              vt.mouse_mode = mode;
            } else {
              vt.mouse_mode = static_cast<int64_t>(0LL);
            }
          } else {
            if ((mode == static_cast<int64_t>(1004LL))) {
              vt.focus_reporting = enable;
            } else {
              if ((mode == static_cast<int64_t>(1006LL))) {
                vt.mouse_sgr = enable;
              } else {
                if ((mode == static_cast<int64_t>(2004LL))) {
                  vt.bracketed_paste = enable;
                } else {
                  if ((mode == static_cast<int64_t>(2026LL))) {
                    vt.sync_output = enable;
                  }
                }
              }
            }
          }
        }
      }
    }
  }
}

void vt_engine___dispatch_csi(VtTerminal& vt, const ben::String& raw, int64_t final_b) {
  BEN_TRACE_FN("vt_engine___dispatch_csi", "src/vt_engine.ben", 570);
  BEN_TRACE_LINE(571);
  auto is_priv = false;
  BEN_TRACE_LINE(572);
  auto is_gt = false;
  BEN_TRACE_LINE(573);
  auto is_lt = false;
  BEN_TRACE_LINE(574);
  auto body = raw;
  BEN_TRACE_LINE(575);
  if ((!body.empty())) {
    auto fb = ben::str_byte_at(body, static_cast<int64_t>(0LL));
    if ((fb == static_cast<int64_t>(63LL))) {
      is_priv = true;
      body = ben::ben_slice(body, static_cast<int64_t>(1LL), static_cast<int64_t>(body.size()));
    } else {
      if ((fb == static_cast<int64_t>(62LL))) {
        is_gt = true;
        body = ben::ben_slice(body, static_cast<int64_t>(1LL), static_cast<int64_t>(body.size()));
      } else {
        if ((fb == static_cast<int64_t>(60LL))) {
          is_lt = true;
          body = ben::ben_slice(body, static_cast<int64_t>(1LL), static_cast<int64_t>(body.size()));
        }
      }
    }
  }
  BEN_TRACE_LINE(587);
  auto parts = vt_engine___split_params(body, ben::String(";"));
  BEN_TRACE_LINE(588);
  auto p0 = ((__ben_field_or_len(parts) >= static_cast<int64_t>(1LL)) ? (vt_engine___parse_i64_or(ben::get_idx<0>(parts), static_cast<int64_t>(0LL))) : (static_cast<int64_t>(0LL)));
  BEN_TRACE_LINE(589);
  auto p1 = ((__ben_field_or_len(parts) >= static_cast<int64_t>(2LL)) ? (vt_engine___parse_i64_or(ben::get_idx<1>(parts), static_cast<int64_t>(0LL))) : (static_cast<int64_t>(0LL)));
  BEN_TRACE_LINE(590);
  auto n0 = ((p0 <= static_cast<int64_t>(0LL)) ? (static_cast<int64_t>(1LL)) : (p0));
  BEN_TRACE_LINE(593);
  if ((final_b == static_cast<int64_t>(117LL))) {
    if (is_gt) {
      vt.kitty_kbd_stack.push_back(ben::move(p0));
      return;
    }
    if (is_lt) {
      auto pop_n = ben::move(n0);
      while (((pop_n > static_cast<int64_t>(0LL)) && (__ben_field_or_len(vt.kitty_kbd_stack) > static_cast<int64_t>(0LL)))) {
        vt.kitty_kbd_stack = ben::ben_slice(vt.kitty_kbd_stack, static_cast<int64_t>(0LL), (__ben_field_or_len(vt.kitty_kbd_stack) - static_cast<int64_t>(1LL)));
        pop_n -= static_cast<int64_t>(1LL);
      }
      return;
    }
    if (is_priv) {
      auto cur_flags = ((__ben_field_or_len(vt.kitty_kbd_stack) > static_cast<int64_t>(0LL)) ? (vt.kitty_kbd_stack[(__ben_field_or_len(vt.kitty_kbd_stack) - static_cast<int64_t>(1LL))]) : (static_cast<int64_t>(0LL)));
      vt.replies.push_back((ben::to_str(vt_engine___esc()) + ben::String("[?") + ben::to_str(cur_flags) + ben::String("u")));
      return;
    }
    vt.cx = vt.saved_cx;
    vt.cy = vt.saved_cy;
    vt.pending_wrap = false;
    return;
  }
  BEN_TRACE_LINE(613);
  if ((final_b == static_cast<int64_t>(109LL))) {
    vt_engine___apply_sgr(vt, body);
  } else {
    if (((final_b == static_cast<int64_t>(104LL)) || (final_b == static_cast<int64_t>(108LL)))) {
      auto enable = (final_b == static_cast<int64_t>(104LL));
      if (is_priv) {
        { auto __ben_iter = parts;
        for (const auto& p : __ben_iter) {
          vt_engine___set_dec_private_mode(vt, vt_engine___parse_i64_or(p, static_cast<int64_t>(0LL)), enable);
        } }
      }
    } else {
      if ((final_b == static_cast<int64_t>(65LL))) {
        vt.pending_wrap = false;
        vt.cy = vt_engine___clamp((vt.cy - n0), vt.scroll_top, vt.scroll_bottom);
      } else {
        if ((final_b == static_cast<int64_t>(66LL))) {
          vt.pending_wrap = false;
          vt.cy = vt_engine___clamp((vt.cy + n0), vt.scroll_top, vt.scroll_bottom);
        } else {
          if ((final_b == static_cast<int64_t>(67LL))) {
            vt.pending_wrap = false;
            vt.cx = vt_engine___clamp((vt.cx + n0), static_cast<int64_t>(0LL), (vt.cols - static_cast<int64_t>(1LL)));
          } else {
            if ((final_b == static_cast<int64_t>(68LL))) {
              vt.pending_wrap = false;
              vt.cx = vt_engine___clamp((vt.cx - n0), static_cast<int64_t>(0LL), (vt.cols - static_cast<int64_t>(1LL)));
            } else {
              if ((final_b == static_cast<int64_t>(69LL))) {
                vt.pending_wrap = false;
                vt.cx = static_cast<int64_t>(0LL);
                vt.cy = vt_engine___clamp((vt.cy + n0), static_cast<int64_t>(0LL), (vt.rows - static_cast<int64_t>(1LL)));
              } else {
                if ((final_b == static_cast<int64_t>(70LL))) {
                  vt.pending_wrap = false;
                  vt.cx = static_cast<int64_t>(0LL);
                  vt.cy = vt_engine___clamp((vt.cy - n0), static_cast<int64_t>(0LL), (vt.rows - static_cast<int64_t>(1LL)));
                } else {
                  if ((final_b == static_cast<int64_t>(71LL))) {
                    vt.pending_wrap = false;
                    vt.cx = vt_engine___clamp((n0 - static_cast<int64_t>(1LL)), static_cast<int64_t>(0LL), (vt.cols - static_cast<int64_t>(1LL)));
                  } else {
                    if (((final_b == static_cast<int64_t>(72LL)) || (final_b == static_cast<int64_t>(102LL)))) {
                      vt.pending_wrap = false;
                      auto row = (((p0 <= static_cast<int64_t>(0LL)) ? (static_cast<int64_t>(1LL)) : (p0)) - static_cast<int64_t>(1LL));
                      auto col = (((p1 <= static_cast<int64_t>(0LL)) ? (static_cast<int64_t>(1LL)) : (p1)) - static_cast<int64_t>(1LL));
                      vt.cy = vt_engine___clamp(row, static_cast<int64_t>(0LL), (vt.rows - static_cast<int64_t>(1LL)));
                      vt.cx = vt_engine___clamp(col, static_cast<int64_t>(0LL), (vt.cols - static_cast<int64_t>(1LL)));
                    } else {
                      if ((final_b == static_cast<int64_t>(100LL))) {
                        vt.pending_wrap = false;
                        vt.cy = vt_engine___clamp((n0 - static_cast<int64_t>(1LL)), static_cast<int64_t>(0LL), (vt.rows - static_cast<int64_t>(1LL)));
                      } else {
                        if ((final_b == static_cast<int64_t>(74LL))) {
                          if ((p0 == static_cast<int64_t>(0LL))) {
                            auto c = vt.cx;
                            while ((c < vt.cols)) {
                              vt.grid[vt.cy].cells.set(c, vt_engine__vt_blank_cell(vt.style));
                              c += static_cast<int64_t>(1LL);
                            }
                            auto r = (vt.cy + static_cast<int64_t>(1LL));
                            while ((r < vt.rows)) {
                              vt.grid.set(r, vt_engine__vt_make_row(vt.cols, vt.style));
                              r += static_cast<int64_t>(1LL);
                            }
                          } else {
                            if ((p0 == static_cast<int64_t>(1LL))) {
                              int64_t r = static_cast<int64_t>(0LL);
                              while ((r < vt.cy)) {
                                vt.grid.set(r, vt_engine__vt_make_row(vt.cols, vt.style));
                                r += static_cast<int64_t>(1LL);
                              }
                              int64_t c = static_cast<int64_t>(0LL);
                              while (((c <= vt.cx) && (c < vt.cols))) {
                                vt.grid[vt.cy].cells.set(c, vt_engine__vt_blank_cell(vt.style));
                                c += static_cast<int64_t>(1LL);
                              }
                            } else {
                              if ((p0 == static_cast<int64_t>(2LL))) {
                                vt.grid = vt_engine__vt_make_grid(vt.cols, vt.rows, vt.style);
                              } else {
                                if ((p0 == static_cast<int64_t>(3LL))) {
                                  vt.scrollback = {};
                                }
                              }
                            }
                          }
                        } else {
                          if ((final_b == static_cast<int64_t>(75LL))) {
                            if ((p0 == static_cast<int64_t>(0LL))) {
                              auto c = vt.cx;
                              while ((c < vt.cols)) {
                                vt.grid[vt.cy].cells.set(c, vt_engine__vt_blank_cell(vt.style));
                                c += static_cast<int64_t>(1LL);
                              }
                            } else {
                              if ((p0 == static_cast<int64_t>(1LL))) {
                                int64_t c = static_cast<int64_t>(0LL);
                                while (((c <= vt.cx) && (c < vt.cols))) {
                                  vt.grid[vt.cy].cells.set(c, vt_engine__vt_blank_cell(vt.style));
                                  c += static_cast<int64_t>(1LL);
                                }
                              } else {
                                if ((p0 == static_cast<int64_t>(2LL))) {
                                  vt.grid.set(vt.cy, vt_engine__vt_make_row(vt.cols, vt.style));
                                }
                              }
                            }
                          } else {
                            if ((final_b == static_cast<int64_t>(76LL))) {
                              if (((vt.cy >= vt.scroll_top) && (vt.cy <= vt.scroll_bottom))) {
                                vt_engine___scroll_down_region(vt, vt.cy, vt.scroll_bottom, n0);
                              }
                            } else {
                              if ((final_b == static_cast<int64_t>(77LL))) {
                                if (((vt.cy >= vt.scroll_top) && (vt.cy <= vt.scroll_bottom))) {
                                  vt_engine___scroll_up_region(vt, vt.cy, vt.scroll_bottom, n0);
                                }
                              } else {
                                if ((final_b == static_cast<int64_t>(64LL))) {
                                  auto c = (vt.cols - static_cast<int64_t>(1LL));
                                  while ((c >= (vt.cx + n0))) {
                                    vt.grid[vt.cy].cells.set(c, vt.grid[vt.cy].cells[(c - n0)]);
                                    c -= static_cast<int64_t>(1LL);
                                  }
                                  auto k = vt.cx;
                                  while (((k < (vt.cx + n0)) && (k < vt.cols))) {
                                    vt.grid[vt.cy].cells.set(k, vt_engine__vt_blank_cell(vt.style));
                                    k += static_cast<int64_t>(1LL);
                                  }
                                } else {
                                  if ((final_b == static_cast<int64_t>(80LL))) {
                                    auto c = vt.cx;
                                    while (((c + n0) < vt.cols)) {
                                      vt.grid[vt.cy].cells.set(c, vt.grid[vt.cy].cells[(c + n0)]);
                                      c += static_cast<int64_t>(1LL);
                                    }
                                    while ((c < vt.cols)) {
                                      vt.grid[vt.cy].cells.set(c, vt_engine__vt_blank_cell(vt.style));
                                      c += static_cast<int64_t>(1LL);
                                    }
                                  } else {
                                    if ((final_b == static_cast<int64_t>(88LL))) {
                                      auto k = vt.cx;
                                      while (((k < (vt.cx + n0)) && (k < vt.cols))) {
                                        vt.grid[vt.cy].cells.set(k, vt_engine__vt_blank_cell(vt.style));
                                        k += static_cast<int64_t>(1LL);
                                      }
                                    } else {
                                      if ((final_b == static_cast<int64_t>(83LL))) {
                                        vt_engine___scroll_up_region(vt, vt.scroll_top, vt.scroll_bottom, n0);
                                      } else {
                                        if ((final_b == static_cast<int64_t>(84LL))) {
                                          vt_engine___scroll_down_region(vt, vt.scroll_top, vt.scroll_bottom, n0);
                                        } else {
                                          if ((final_b == static_cast<int64_t>(114LL))) {
                                            auto top = (((p0 <= static_cast<int64_t>(0LL)) ? (static_cast<int64_t>(1LL)) : (p0)) - static_cast<int64_t>(1LL));
                                            auto bot = (((p1 <= static_cast<int64_t>(0LL)) ? (vt.rows) : (p1)) - static_cast<int64_t>(1LL));
                                            if ((((top >= static_cast<int64_t>(0LL)) && (bot < vt.rows)) && (top < bot))) {
                                              vt.scroll_top = ben::move(top);
                                              vt.scroll_bottom = ben::move(bot);
                                              vt.cx = static_cast<int64_t>(0LL);
                                              vt.cy = static_cast<int64_t>(0LL);
                                              vt.pending_wrap = false;
                                            }
                                          } else {
                                            if ((final_b == static_cast<int64_t>(115LL))) {
                                              vt.saved_cx = vt.cx;
                                              vt.saved_cy = vt.cy;
                                            } else {
                                              if ((final_b == static_cast<int64_t>(113LL))) {
                                                if ((vt.p_inter == ben::String(" "))) {
                                                  vt.cursor_style = ben::move(p0);
                                                }
                                              } else {
                                                if ((final_b == static_cast<int64_t>(110LL))) {
                                                  if ((p0 == static_cast<int64_t>(6LL))) {
                                                    vt.replies.push_back((ben::to_str(vt_engine___esc()) + ben::String("[") + ben::to_str((vt.cy + static_cast<int64_t>(1LL))) + ben::String(";") + ben::to_str((vt.cx + static_cast<int64_t>(1LL))) + ben::String("R")));
                                                  } else {
                                                    if ((p0 == static_cast<int64_t>(5LL))) {
                                                      vt.replies.push_back((ben::to_str(vt_engine___esc()) + ben::String("[0n")));
                                                    }
                                                  }
                                                } else {
                                                  if ((final_b == static_cast<int64_t>(99LL))) {
                                                    if (is_gt) {
                                                      vt.replies.push_back((ben::to_str(vt_engine___esc()) + ben::String("[>1;10;0c")));
                                                    } else {
                                                      vt.replies.push_back((ben::to_str(vt_engine___esc()) + ben::String("[?62;22c")));
                                                    }
                                                  }
                                                }
                                              }
                                            }
                                          }
                                        }
                                      }
                                    }
                                  }
                                }
                              }
                            }
                          }
                        }
                      }
                    }
                  }
                }
              }
            }
          }
        }
      }
    }
  }
}

void vt_engine___dispatch_osc(VtTerminal& vt, const ben::String& payload) {
  BEN_TRACE_FN("vt_engine___dispatch_osc", "src/vt_engine.ben", 771);
  BEN_TRACE_LINE(772);
  auto semi = string__index_of(payload, ben::String(";"));
  BEN_TRACE_LINE(773);
  if ((semi < static_cast<int64_t>(0LL))) {
    return;
  }
  BEN_TRACE_LINE(775);
  auto cmd = ben::ben_slice(payload, static_cast<int64_t>(0LL), semi);
  BEN_TRACE_LINE(776);
  auto rest = ben::ben_slice(payload, (semi + static_cast<int64_t>(1LL)), static_cast<int64_t>(payload.size()));
  BEN_TRACE_LINE(777);
  if (((cmd == ben::String("0")) || (cmd == ben::String("2")))) {
    vt.title = ben::move(rest);
  } else {
    if ((cmd == ben::String("7"))) {
      if (ben::str_starts_with(rest, ben::String("file://"))) {
        auto after = ben::ben_slice(rest, static_cast<int64_t>(7LL), static_cast<int64_t>(rest.size()));
        auto sl = string__index_of(after, ben::String("/"));
        if ((sl >= static_cast<int64_t>(0LL))) {
          vt.cwd = ben::ben_slice(after, sl, static_cast<int64_t>(after.size()));
        }
      }
    } else {
      if ((cmd == ben::String("8"))) {
        auto s2 = string__index_of(rest, ben::String(";"));
        if ((s2 >= static_cast<int64_t>(0LL))) {
          auto uri = ben::ben_slice(rest, (s2 + static_cast<int64_t>(1LL)), static_cast<int64_t>(rest.size()));
          if (uri.empty()) {
            vt.style.hyperlink_id = static_cast<int64_t>(0LL);
          } else {
            vt.hyperlinks.push_back(ben::move(uri));
            vt.style.hyperlink_id = (__ben_field_or_len(vt.hyperlinks) - static_cast<int64_t>(1LL));
          }
        }
      } else {
        if ((cmd == ben::String("52"))) {
          auto s2 = string__index_of(rest, ben::String(";"));
          if ((s2 >= static_cast<int64_t>(0LL))) {
            vt.clipboard_b64 = ben::ben_slice(rest, (s2 + static_cast<int64_t>(1LL)), static_cast<int64_t>(rest.size()));
          }
        } else {
          if ((cmd == ben::String("133"))) {
            auto abs_row = (__ben_field_or_len(vt.scrollback) + vt.cy);
            if (ben::str_starts_with(rest, ben::String("A"))) {
              vt.grid[vt.cy].mark_kind = ben::String("A");
              vt.blocks.push_back(VtSemanticBlock{abs_row, abs_row, abs_row, abs_row, static_cast<int64_t>(0LL), true});
            } else {
              if (ben::str_starts_with(rest, ben::String("B"))) {
                vt.grid[vt.cy].mark_kind = ben::String("B");
                if ((__ben_field_or_len(vt.blocks) > static_cast<int64_t>(0LL))) {
                  vt.blocks[(__ben_field_or_len(vt.blocks) - static_cast<int64_t>(1LL))].cmd_row = ben::move(abs_row);
                }
              } else {
                if (ben::str_starts_with(rest, ben::String("C"))) {
                  vt.grid[vt.cy].mark_kind = ben::String("C");
                  if ((__ben_field_or_len(vt.blocks) > static_cast<int64_t>(0LL))) {
                    vt.blocks[(__ben_field_or_len(vt.blocks) - static_cast<int64_t>(1LL))].output_row = ben::move(abs_row);
                  }
                } else {
                  if (ben::str_starts_with(rest, ben::String("D"))) {
                    int64_t code = static_cast<int64_t>(0LL);
                    if ((__ben_field_or_len(rest) > static_cast<int64_t>(2LL))) {
                      code = vt_engine___parse_i64_or(ben::ben_slice(rest, static_cast<int64_t>(2LL), static_cast<int64_t>(rest.size())), static_cast<int64_t>(0LL));
                    }
                    vt.grid[vt.cy].mark_kind = ben::String("D");
                    vt.grid[vt.cy].exit_code = code;
                    if ((__ben_field_or_len(vt.blocks) > static_cast<int64_t>(0LL))) {
                      vt.blocks[(__ben_field_or_len(vt.blocks) - static_cast<int64_t>(1LL))].end_row = ben::move(abs_row);
                      vt.blocks[(__ben_field_or_len(vt.blocks) - static_cast<int64_t>(1LL))].exit_code = code;
                      vt.blocks[(__ben_field_or_len(vt.blocks) - static_cast<int64_t>(1LL))].active = false;
                    }
                  }
                }
              }
            }
          }
        }
      }
    }
  }
}

void vt_engine___dispatch_apc(VtTerminal& vt, const ben::String& payload) {
  BEN_TRACE_FN("vt_engine___dispatch_apc", "src/vt_engine.ben", 825);
  BEN_TRACE_LINE(827);
  if ((!ben::str_starts_with(payload, ben::String("G")))) {
    return;
  }
  BEN_TRACE_LINE(829);
  auto body = ben::ben_slice(payload, static_cast<int64_t>(1LL), static_cast<int64_t>(payload.size()));
  BEN_TRACE_LINE(830);
  auto semi = string__index_of(body, ben::String(";"));
  BEN_TRACE_LINE(831);
  auto hdr = ((semi >= static_cast<int64_t>(0LL)) ? (ben::ben_slice(body, static_cast<int64_t>(0LL), semi)) : (body));
  BEN_TRACE_LINE(832);
  int64_t img_id = (__ben_field_or_len(vt.images) + static_cast<int64_t>(1LL));
  BEN_TRACE_LINE(833);
  int64_t px_w = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(834);
  int64_t px_h = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(835);
  int64_t fmt = static_cast<int64_t>(32LL);
  BEN_TRACE_LINE(836);
  auto action = ben::String("t");
  BEN_TRACE_LINE(837);
  { auto __ben_iter = vt_engine___split_params(hdr, ben::String(","));
  for (const auto& kv : __ben_iter) {
    auto eq = string__index_of(kv, ben::String("="));
    if ((eq > static_cast<int64_t>(0LL))) {
      auto k = ben::ben_slice(kv, static_cast<int64_t>(0LL), eq);
      auto v = ben::ben_slice(kv, (eq + static_cast<int64_t>(1LL)), static_cast<int64_t>(kv.size()));
      if ((k == ben::String("i"))) {
        img_id = vt_engine___parse_i64_or(v, img_id);
      } else {
        if ((k == ben::String("s"))) {
          px_w = vt_engine___parse_i64_or(v, static_cast<int64_t>(0LL));
        } else {
          if ((k == ben::String("v"))) {
            px_h = vt_engine___parse_i64_or(v, static_cast<int64_t>(0LL));
          } else {
            if ((k == ben::String("f"))) {
              fmt = vt_engine___parse_i64_or(v, static_cast<int64_t>(32LL));
            } else {
              if ((k == ben::String("a"))) {
                action = v;
              }
            }
          }
        }
      }
    }
  } }
  BEN_TRACE_LINE(852);
  if ((action == ben::String("d"))) {
    vt.images = {};
  } else {
    vt.images.push_back(VtImagePlacement{img_id, vt.cy, vt.cx, px_w, px_h, fmt, ben::String("kitty")});
    vt.replies.push_back((ben::to_str(vt_engine___esc()) + ben::String("_Gi=") + ben::to_str(img_id) + ben::String(";OK") + ben::to_str(vt_engine___esc()) + ben::String("\\")));
  }
}

void vt_engine___dispatch_dcs(VtTerminal& vt, const ben::String& payload) {
  BEN_TRACE_FN("vt_engine___dispatch_dcs", "src/vt_engine.ben", 858);
  BEN_TRACE_LINE(860);
  auto qidx = string__index_of(payload, ben::String("q"));
  BEN_TRACE_LINE(861);
  if ((qidx >= static_cast<int64_t>(0LL))) {
    vt.images.push_back(VtImagePlacement{(__ben_field_or_len(vt.images) + static_cast<int64_t>(1LL)), vt.cy, vt.cx, static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(6LL), ben::String("sixel")});
  }
}

void vt_engine__vt_feed(VtTerminal& vt, const ben::String& raw) {
  BEN_TRACE_FN("vt_engine__vt_feed", "src/vt_engine.ben", 865);
  BEN_TRACE_LINE(866);
  auto n = __ben_field_or_len(raw);
  BEN_TRACE_LINE(867);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(868);
  while ((i < n)) {
    auto b = ben::str_byte_at(raw, i);
    if ((vt.p_state == static_cast<int64_t>(0LL))) {
      if ((vt.utf8_need > static_cast<int64_t>(0LL))) {
        if (((b & static_cast<int64_t>(192LL)) == static_cast<int64_t>(128LL))) {
          vt.utf8_buf += ben::str_from_byte(b);
          vt.utf8_need -= static_cast<int64_t>(1LL);
          if ((vt.utf8_need == static_cast<int64_t>(0LL))) {
            vt_engine___put_glyph(vt, vt.utf8_buf);
            vt.utf8_buf = ben::String("");
          }
          i += static_cast<int64_t>(1LL);
          continue;
        } else {
          vt.utf8_buf = ben::String("");
          vt.utf8_need = static_cast<int64_t>(0LL);
        }
      }
      if ((b == static_cast<int64_t>(27LL))) {
        vt.p_state = static_cast<int64_t>(1LL);
        vt.p_buf = ben::String("");
        vt.p_inter = ben::String("");
      } else {
        if ((((b == static_cast<int64_t>(10LL)) || (b == static_cast<int64_t>(11LL))) || (b == static_cast<int64_t>(12LL)))) {
          vt_engine___linefeed(vt);
        } else {
          if ((b == static_cast<int64_t>(13LL))) {
            vt.cx = static_cast<int64_t>(0LL);
            vt.pending_wrap = false;
          } else {
            if ((b == static_cast<int64_t>(8LL))) {
              vt.pending_wrap = false;
              if ((vt.cx > static_cast<int64_t>(0LL))) {
                vt.cx -= static_cast<int64_t>(1LL);
              }
            } else {
              if ((b == static_cast<int64_t>(9LL))) {
                vt.pending_wrap = false;
                auto nxt = (((vt.cx / static_cast<int64_t>(8LL)) + static_cast<int64_t>(1LL)) * static_cast<int64_t>(8LL));
                vt.cx = vt_engine___clamp(nxt, static_cast<int64_t>(0LL), (vt.cols - static_cast<int64_t>(1LL)));
              } else {
                if (((b >= static_cast<int64_t>(32LL)) && (b < static_cast<int64_t>(127LL)))) {
                  vt_engine___put_glyph(vt, ben::str_from_byte(b));
                } else {
                  if ((b >= static_cast<int64_t>(192LL))) {
                    vt.utf8_buf = ben::str_from_byte(b);
                    if (((b & static_cast<int64_t>(224LL)) == static_cast<int64_t>(192LL))) {
                      vt.utf8_need = static_cast<int64_t>(1LL);
                    } else {
                      if (((b & static_cast<int64_t>(240LL)) == static_cast<int64_t>(224LL))) {
                        vt.utf8_need = static_cast<int64_t>(2LL);
                      } else {
                        if (((b & static_cast<int64_t>(248LL)) == static_cast<int64_t>(240LL))) {
                          vt.utf8_need = static_cast<int64_t>(3LL);
                        } else {
                          vt.utf8_buf = ben::String("");
                          vt.utf8_need = static_cast<int64_t>(0LL);
                        }
                      }
                    }
                  }
                }
              }
            }
          }
        }
      }
    } else {
      if ((vt.p_state == static_cast<int64_t>(1LL))) {
        if ((b == static_cast<int64_t>(91LL))) {
          vt.p_state = static_cast<int64_t>(3LL);
          vt.p_buf = ben::String("");
          vt.p_inter = ben::String("");
        } else {
          if ((b == static_cast<int64_t>(93LL))) {
            vt.p_state = static_cast<int64_t>(4LL);
            vt.p_buf = ben::String("");
          } else {
            if ((b == static_cast<int64_t>(80LL))) {
              vt.p_state = static_cast<int64_t>(5LL);
              vt.p_buf = ben::String("");
            } else {
              if ((b == static_cast<int64_t>(95LL))) {
                vt.p_state = static_cast<int64_t>(6LL);
                vt.p_buf = ben::String("");
              } else {
                if ((b == static_cast<int64_t>(55LL))) {
                  vt.saved_cx = vt.cx;
                  vt.saved_cy = vt.cy;
                  vt.p_state = static_cast<int64_t>(0LL);
                } else {
                  if ((b == static_cast<int64_t>(56LL))) {
                    vt.cx = vt.saved_cx;
                    vt.cy = vt.saved_cy;
                    vt.pending_wrap = false;
                    vt.p_state = static_cast<int64_t>(0LL);
                  } else {
                    if ((b == static_cast<int64_t>(68LL))) {
                      vt_engine___linefeed(vt);
                      vt.p_state = static_cast<int64_t>(0LL);
                    } else {
                      if ((b == static_cast<int64_t>(69LL))) {
                        vt.cx = static_cast<int64_t>(0LL);
                        vt_engine___linefeed(vt);
                        vt.p_state = static_cast<int64_t>(0LL);
                      } else {
                        if ((b == static_cast<int64_t>(77LL))) {
                          vt_engine___reverse_index(vt);
                          vt.p_state = static_cast<int64_t>(0LL);
                        } else {
                          if ((b == static_cast<int64_t>(99LL))) {
                            vt.grid = vt_engine__vt_make_grid(vt.cols, vt.rows, vt_engine__vt_style_default());
                            vt.style = vt_engine__vt_style_default();
                            vt.cx = static_cast<int64_t>(0LL);
                            vt.cy = static_cast<int64_t>(0LL);
                            vt.scroll_top = static_cast<int64_t>(0LL);
                            vt.scroll_bottom = (vt.rows - static_cast<int64_t>(1LL));
                            vt.in_alt_screen = false;
                            vt.p_state = static_cast<int64_t>(0LL);
                          } else {
                            if (((b >= static_cast<int64_t>(32LL)) && (b <= static_cast<int64_t>(47LL)))) {
                              vt.p_inter += ben::str_from_byte(b);
                              vt.p_state = static_cast<int64_t>(2LL);
                            } else {
                              vt.p_state = static_cast<int64_t>(0LL);
                            }
                          }
                        }
                      }
                    }
                  }
                }
              }
            }
          }
        }
      } else {
        if ((vt.p_state == static_cast<int64_t>(2LL))) {
          if (((b >= static_cast<int64_t>(48LL)) && (b <= static_cast<int64_t>(126LL)))) {
            vt.p_state = static_cast<int64_t>(0LL);
          } else {
            if ((b == static_cast<int64_t>(27LL))) {
              vt.p_state = static_cast<int64_t>(1LL);
            }
          }
        } else {
          if ((vt.p_state == static_cast<int64_t>(3LL))) {
            if (((b >= static_cast<int64_t>(64LL)) && (b <= static_cast<int64_t>(126LL)))) {
              vt_engine___dispatch_csi(vt, vt.p_buf, b);
              vt.p_state = static_cast<int64_t>(0LL);
              vt.p_buf = ben::String("");
              vt.p_inter = ben::String("");
            } else {
              if (((b >= static_cast<int64_t>(32LL)) && (b <= static_cast<int64_t>(47LL)))) {
                vt.p_inter += ben::str_from_byte(b);
              } else {
                if ((b == static_cast<int64_t>(27LL))) {
                  vt.p_state = static_cast<int64_t>(1LL);
                  vt.p_buf = ben::String("");
                } else {
                  vt.p_buf += ben::str_from_byte(b);
                }
              }
            }
          } else {
            if ((((vt.p_state == static_cast<int64_t>(4LL)) || (vt.p_state == static_cast<int64_t>(5LL))) || (vt.p_state == static_cast<int64_t>(6LL)))) {
              if (((b == static_cast<int64_t>(7LL)) && (vt.p_state == static_cast<int64_t>(4LL)))) {
                vt_engine___dispatch_osc(vt, vt.p_buf);
                vt.p_state = static_cast<int64_t>(0LL);
                vt.p_buf = ben::String("");
              } else {
                if ((b == static_cast<int64_t>(27LL))) {
                  vt.p_prev_str_state = vt.p_state;
                  vt.p_state = static_cast<int64_t>(7LL);
                } else {
                  if ((__ben_field_or_len(vt.p_buf) < static_cast<int64_t>(16384LL))) {
                    vt.p_buf += ben::str_from_byte(b);
                  }
                }
              }
            } else {
              if ((vt.p_state == static_cast<int64_t>(7LL))) {
                if ((b == static_cast<int64_t>(92LL))) {
                  if ((vt.p_prev_str_state == static_cast<int64_t>(4LL))) {
                    vt_engine___dispatch_osc(vt, vt.p_buf);
                  } else {
                    if ((vt.p_prev_str_state == static_cast<int64_t>(5LL))) {
                      vt_engine___dispatch_dcs(vt, vt.p_buf);
                    } else {
                      if ((vt.p_prev_str_state == static_cast<int64_t>(6LL))) {
                        vt_engine___dispatch_apc(vt, vt.p_buf);
                      }
                    }
                  }
                  vt.p_state = static_cast<int64_t>(0LL);
                  vt.p_buf = ben::String("");
                } else {
                  vt.p_state = static_cast<int64_t>(0LL);
                  vt.p_buf = ben::String("");
                }
              }
            }
          }
        }
      }
    }
    i += static_cast<int64_t>(1LL);
  }
}

ben::String vt_engine___row_trimmed_text(const VtRow& row) {
  BEN_TRACE_FN("vt_engine___row_trimmed_text", "src/vt_engine.ben", 1016);
  BEN_TRACE_LINE(1017);
  int64_t last_non_space = (-static_cast<int64_t>(1LL));
  BEN_TRACE_LINE(1018);
  int64_t c = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(1019);
  while ((c < __ben_field_or_len(row.cells))) {
    auto ch = row.cells[c].ch;
    if (((ch != ben::String(" ")) && (!ch.empty()))) {
      last_non_space = c;
    }
    c += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(1024);
  if ((last_non_space < static_cast<int64_t>(0LL))) {
    return ben::String("");
  }
  BEN_TRACE_LINE(1026);
  auto out = ben::String("");
  BEN_TRACE_LINE(1027);
  int64_t k = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(1028);
  while ((k <= last_non_space)) {
    out += row.cells[k].ch;
    k += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(1031);
  return out;
}

ben::String vt_engine__vt_row_text(const VtTerminal& vt, int64_t row_idx) {
  BEN_TRACE_FN("vt_engine__vt_row_text", "src/vt_engine.ben", 1034);
  BEN_TRACE_LINE(1035);
  if (((row_idx < static_cast<int64_t>(0LL)) || (row_idx >= __ben_field_or_len(vt.grid)))) {
    return ben::String("");
  }
  BEN_TRACE_LINE(1037);
  return vt_engine___row_trimmed_text(vt.grid[row_idx]);
}

void vt_engine__vt_resize(VtTerminal& vt, int64_t new_cols, int64_t new_rows) {
  BEN_TRACE_FN("vt_engine__vt_resize", "src/vt_engine.ben", 1040);
  BEN_TRACE_LINE(1041);
  auto nc = ((new_cols < static_cast<int64_t>(2LL)) ? (static_cast<int64_t>(2LL)) : (new_cols));
  BEN_TRACE_LINE(1042);
  auto nr = ((new_rows < static_cast<int64_t>(1LL)) ? (static_cast<int64_t>(1LL)) : (new_rows));
  BEN_TRACE_LINE(1043);
  if (((nc == vt.cols) && (nr == vt.rows))) {
    return;
  }
  BEN_TRACE_LINE(1046);
  ben::Array<ben::Array<VtGridCell>> logical;
  BEN_TRACE_LINE(1047);
  ben::Array<VtGridCell> cur_line;
  BEN_TRACE_LINE(1048);
  { auto __ben_iter = vt.grid;
  for (const auto& row : __ben_iter) {
    auto end_c = (__ben_field_or_len(row.cells) - static_cast<int64_t>(1LL));
    if ((!row.wrapped)) {
      while (((end_c >= static_cast<int64_t>(0LL)) && (row.cells[end_c].ch == ben::String(" ")))) {
        end_c -= static_cast<int64_t>(1LL);
      }
    }
    int64_t c = static_cast<int64_t>(0LL);
    while ((c <= end_c)) {
      cur_line.push_back(row.cells[c]);
      c += static_cast<int64_t>(1LL);
    }
    if ((!row.wrapped)) {
      logical.push_back(cur_line);
      cur_line = {};
    }
  } }
  BEN_TRACE_LINE(1061);
  if ((__ben_field_or_len(cur_line) > static_cast<int64_t>(0LL))) {
    logical.push_back(ben::move(cur_line));
  }
  BEN_TRACE_LINE(1064);
  ben::Array<VtRow> new_grid;
  BEN_TRACE_LINE(1065);
  { auto __ben_iter = logical;
  for (const auto& lline : __ben_iter) {
    if (lline.empty()) {
      new_grid.push_back(vt_engine__vt_make_row(nc, vt.style));
    } else {
      int64_t pos = static_cast<int64_t>(0LL);
      while ((pos < __ben_field_or_len(lline))) {
        auto r = vt_engine__vt_make_row(nc, vt.style);
        int64_t col = static_cast<int64_t>(0LL);
        while (((col < nc) && (pos < __ben_field_or_len(lline)))) {
          r.cells.set(col, lline[pos]);
          col += static_cast<int64_t>(1LL);
          pos += static_cast<int64_t>(1LL);
        }
        if ((pos < __ben_field_or_len(lline))) {
          r.wrapped = true;
        }
        new_grid.push_back(r);
      }
    }
  } }
  BEN_TRACE_LINE(1081);
  while ((__ben_field_or_len(new_grid) > nr)) {
    if ((!vt.in_alt_screen)) {
      vt.scrollback.push_back(ben::get_idx<0>(new_grid));
    }
    new_grid = ben::ben_slice(new_grid, static_cast<int64_t>(1LL), static_cast<int64_t>(new_grid.size()));
  }
  BEN_TRACE_LINE(1085);
  while ((__ben_field_or_len(new_grid) < nr)) {
    new_grid.push_back(vt_engine__vt_make_row(nc, vt.style));
  }
  BEN_TRACE_LINE(1088);
  vt.cols = nc;
  BEN_TRACE_LINE(1089);
  vt.rows = nr;
  BEN_TRACE_LINE(1090);
  vt.grid = ben::move(new_grid);
  BEN_TRACE_LINE(1091);
  vt.alt_grid = vt_engine__vt_make_grid(nc, nr, vt.style);
  BEN_TRACE_LINE(1092);
  vt.scroll_top = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(1093);
  vt.scroll_bottom = (nr - static_cast<int64_t>(1LL));
  BEN_TRACE_LINE(1094);
  if ((vt.cx >= nc)) {
    vt.cx = (nc - static_cast<int64_t>(1LL));
  }
  BEN_TRACE_LINE(1096);
  if ((vt.cy >= nr)) {
    vt.cy = (nr - static_cast<int64_t>(1LL));
  }
  BEN_TRACE_LINE(1098);
  vt.pending_wrap = false;
}

ben::String vt_engine__vt_encode_key(const VtTerminal& vt, const ben::String& key, int64_t mods) {
  BEN_TRACE_FN("vt_engine__vt_encode_key", "src/vt_engine.ben", 1101);
  BEN_TRACE_LINE(1102);
  auto kflags = ((__ben_field_or_len(vt.kitty_kbd_stack) > static_cast<int64_t>(0LL)) ? (vt.kitty_kbd_stack[(__ben_field_or_len(vt.kitty_kbd_stack) - static_cast<int64_t>(1LL))]) : (static_cast<int64_t>(0LL)));
  BEN_TRACE_LINE(1103);
  if ((((kflags & static_cast<int64_t>(1LL)) != static_cast<int64_t>(0LL)) && (mods > static_cast<int64_t>(0LL)))) {
    if ((key == ben::String("Escape"))) {
      return (ben::to_str(vt_engine___esc()) + ben::String("[27;") + ben::to_str((mods + static_cast<int64_t>(1LL))) + ben::String("u"));
    }
    if ((key == ben::String("Enter"))) {
      return (ben::to_str(vt_engine___esc()) + ben::String("[13;") + ben::to_str((mods + static_cast<int64_t>(1LL))) + ben::String("u"));
    }
    if ((key == ben::String("Tab"))) {
      return (ben::to_str(vt_engine___esc()) + ben::String("[9;") + ben::to_str((mods + static_cast<int64_t>(1LL))) + ben::String("u"));
    }
    if ((__ben_field_or_len(key) == static_cast<int64_t>(1LL))) {
      auto cp = ben::str_byte_at(key, static_cast<int64_t>(0LL));
      return (ben::to_str(vt_engine___esc()) + ben::String("[") + ben::to_str(cp) + ben::String(";") + ben::to_str((mods + static_cast<int64_t>(1LL))) + ben::String("u"));
    }
  }
  BEN_TRACE_LINE(1114);
  if ((key == ben::String("Up"))) {
    if (vt.app_cursor_keys) {
      return (ben::to_str(vt_engine___esc()) + ben::String("OA"));
    }
    return (ben::to_str(vt_engine___esc()) + ben::String("[A"));
  }
  BEN_TRACE_LINE(1118);
  if ((key == ben::String("Down"))) {
    if (vt.app_cursor_keys) {
      return (ben::to_str(vt_engine___esc()) + ben::String("OB"));
    }
    return (ben::to_str(vt_engine___esc()) + ben::String("[B"));
  }
  BEN_TRACE_LINE(1122);
  if ((key == ben::String("Right"))) {
    if (vt.app_cursor_keys) {
      return (ben::to_str(vt_engine___esc()) + ben::String("OC"));
    }
    return (ben::to_str(vt_engine___esc()) + ben::String("[C"));
  }
  BEN_TRACE_LINE(1126);
  if ((key == ben::String("Left"))) {
    if (vt.app_cursor_keys) {
      return (ben::to_str(vt_engine___esc()) + ben::String("OD"));
    }
    return (ben::to_str(vt_engine___esc()) + ben::String("[D"));
  }
  BEN_TRACE_LINE(1130);
  if ((key == ben::String("Enter"))) {
    return ben::String("\r");
  }
  BEN_TRACE_LINE(1132);
  if ((key == ben::String("Backspace"))) {
    return ben::str_from_byte(static_cast<int64_t>(127LL));
  }
  BEN_TRACE_LINE(1134);
  if ((key == ben::String("Tab"))) {
    return ben::String("\t");
  }
  BEN_TRACE_LINE(1136);
  if ((key == ben::String("Escape"))) {
    return vt_engine___esc();
  }
  BEN_TRACE_LINE(1138);
  return key;
}

ben::String vt_engine__vt_encode_paste(const VtTerminal& vt, const ben::String& text) {
  BEN_TRACE_FN("vt_engine__vt_encode_paste", "src/vt_engine.ben", 1141);
  BEN_TRACE_LINE(1142);
  if (vt.bracketed_paste) {
    return (ben::to_str(vt_engine___esc()) + ben::String("[200~") + ben::to_str(text) + ben::to_str(vt_engine___esc()) + ben::String("[201~"));
  }
  BEN_TRACE_LINE(1144);
  return text;
}

ben::String vt_engine__vt_encode_mouse(const VtTerminal& vt, int64_t button, int64_t col, int64_t row, bool pressed) {
  BEN_TRACE_FN("vt_engine__vt_encode_mouse", "src/vt_engine.ben", 1147);
  BEN_TRACE_LINE(1148);
  if ((vt.mouse_mode == static_cast<int64_t>(0LL))) {
    return ben::String("");
  }
  BEN_TRACE_LINE(1150);
  if (vt.mouse_sgr) {
    auto suf = ben::String("m");
    if (pressed) {
      suf = ben::String("M");
    }
    return (ben::to_str(vt_engine___esc()) + ben::String("[<") + ben::to_str(button) + ben::String(";") + ben::to_str((col + static_cast<int64_t>(1LL))) + ben::String(";") + ben::to_str((row + static_cast<int64_t>(1LL))) + ben::to_str(suf));
  }
  BEN_TRACE_LINE(1155);
  return ben::String("");
}

