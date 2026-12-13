#include "ben_common.hpp"

Color ui_views___pick_col(bool cond, const Color& a, const Color& b) {
  BEN_TRACE_FN("ui_views___pick_col", "src/ui_views.ben", 68);
  BEN_TRACE_LINE(69);
  if (cond) {
    return a;
  }
  BEN_TRACE_LINE(71);
  return b;
}

ben::String ui_views___pick_str(bool cond, const ben::String& a, const ben::String& b) {
  BEN_TRACE_FN("ui_views___pick_str", "src/ui_views.ben", 73);
  BEN_TRACE_LINE(74);
  if (cond) {
    return a;
  }
  BEN_TRACE_LINE(76);
  return b;
}

Color ui_views___c(const ThemeColor& tc) {
  BEN_TRACE_FN("ui_views___c", "src/ui_views.ben", 78);
  BEN_TRACE_LINE(79);
  return Color{tc.r, tc.g, tc.b, static_cast<int64_t>(255LL)};
}

Color ui_views___ca(const ThemeColor& tc, int64_t a) {
  BEN_TRACE_FN("ui_views___ca", "src/ui_views.ben", 81);
  BEN_TRACE_LINE(82);
  return Color{tc.r, tc.g, tc.b, a};
}

Color ui_views___mix(const Color& c1, const Color& c2, int64_t pct) {
  BEN_TRACE_FN("ui_views___mix", "src/ui_views.ben", 84);
  BEN_TRACE_LINE(85);
  auto r = (c1.r + (((c2.r - c1.r) * pct) / static_cast<int64_t>(100LL)));
  BEN_TRACE_LINE(86);
  auto g = (c1.g + (((c2.g - c1.g) * pct) / static_cast<int64_t>(100LL)));
  BEN_TRACE_LINE(87);
  auto b = (c1.b + (((c2.b - c1.b) * pct) / static_cast<int64_t>(100LL)));
  BEN_TRACE_LINE(88);
  return Color{ben::move(r), ben::move(g), ben::move(b), static_cast<int64_t>(255LL)};
}

ben::String ui_views___short_home(const ben::String& path, const ben::String& home) {
  BEN_TRACE_FN("ui_views___short_home", "src/ui_views.ben", 90);
  BEN_TRACE_LINE(91);
  if (path.empty()) {
    return ben::String("~");
  }
  BEN_TRACE_LINE(93);
  if (((!home.empty()) && (path == home))) {
    return ben::String("~");
  }
  BEN_TRACE_LINE(95);
  if (((!home.empty()) && ben::str_starts_with(path, (ben::to_str(home) + ben::String("/"))))) {
    return (ben::String("~") + ben::to_str(ben::ben_slice(path, __ben_field_or_len(home), static_cast<int64_t>(path.size()))));
  }
  BEN_TRACE_LINE(97);
  return path;
}

El ui_views__build_prompt_bar(const AppUiState& st, const TabState& tab, const ben::String& home, bool compact) {
  BEN_TRACE_FN("ui_views__build_prompt_bar", "src/ui_views.ben", 99);
  BEN_TRACE_LINE(100);
  auto th = st.active_theme;
  BEN_TRACE_LINE(101);
  auto bg_col = ui_views___c(th.bg);
  BEN_TRACE_LINE(102);
  auto fg_col = ui_views___c(th.fg);
  BEN_TRACE_LINE(103);
  auto pill_dir_bg = Color{static_cast<int64_t>(184LL), static_cast<int64_t>(164LL), static_cast<int64_t>(227LL), static_cast<int64_t>(255LL)};
  BEN_TRACE_LINE(104);
  auto pill_dir_fg = Color{static_cast<int64_t>(22LL), static_cast<int64_t>(22LL), static_cast<int64_t>(28LL), static_cast<int64_t>(255LL)};
  BEN_TRACE_LINE(105);
  auto pill_host_bg = Color{static_cast<int64_t>(37LL), static_cast<int64_t>(50LL), static_cast<int64_t>(70LL), static_cast<int64_t>(255LL)};
  BEN_TRACE_LINE(106);
  auto pill_host_fg = Color{static_cast<int64_t>(165LL), static_cast<int64_t>(196LL), static_cast<int64_t>(235LL), static_cast<int64_t>(255LL)};
  BEN_TRACE_LINE(107);
  auto pill_btn_bg = ui_views___mix(bg_col, fg_col, static_cast<int64_t>(12LL));
  BEN_TRACE_LINE(108);
  auto pill_git_bg = Color{static_cast<int64_t>(42LL), static_cast<int64_t>(72LL), static_cast<int64_t>(54LL), static_cast<int64_t>(255LL)};
  BEN_TRACE_LINE(109);
  auto pill_git_fg = ui_views___c(th.ansi2);
  BEN_TRACE_LINE(110);
  auto short_dir = ui_views___short_home(tab.cwd, home);
  BEN_TRACE_LINE(112);
  auto collapse_lbl = ben::String("▾");
  BEN_TRACE_LINE(113);
  if (st.prompt_collapsed) {
    collapse_lbl = ben::String("▸");
  }
  BEN_TRACE_LINE(115);
  auto dir_pill = ui__Row(static_cast<int64_t>(5LL), static_cast<int64_t>(4LL), static_cast<int64_t>(22LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(11LL), true, pill_dir_bg, ben::String("prompt:dir"), ben::make_arr_or_tup(ui__Icon(ben::String("folder-symbolic|folder"), static_cast<int64_t>(13LL), static_cast<int64_t>(13LL), pill_dir_fg, ben::String("prompt:dir")), ui__Label(short_dir, static_cast<int64_t>(11LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), pill_dir_fg, ben::String("prompt:dir"))));
  BEN_TRACE_LINE(119);
  ben::Array<El> left_items = ben::make_arr_or_tup(ui__Button(collapse_lbl, static_cast<int64_t>(22LL), static_cast<int64_t>(22LL), static_cast<int64_t>(0LL), static_cast<int64_t>(11LL), static_cast<int64_t>(11LL), true, false, true, true, pill_btn_bg, true, fg_col, ben::String("prompt:collapse")), ben::move(dir_pill));
  BEN_TRACE_LINE(123);
  if ((!st.prompt_collapsed)) {
    if ((!tab.git_branch.empty())) {
      left_items.push_back(ui__Row(static_cast<int64_t>(4LL), static_cast<int64_t>(4LL), static_cast<int64_t>(22LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(11LL), true, pill_git_bg, ben::String("prompt:git"), ben::make_arr_or_tup(ui__Icon(ben::String("vcs-branch-symbolic"), static_cast<int64_t>(12LL), static_cast<int64_t>(12LL), pill_git_fg, ben::String("prompt:git")), ui__Label(tab.git_branch, static_cast<int64_t>(11LL), false, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), pill_git_fg, ben::String("prompt:git")))));
    }
    if ((!compact)) {
      left_items.push_back(ui__Button(ben::String("+"), static_cast<int64_t>(22LL), static_cast<int64_t>(22LL), static_cast<int64_t>(0LL), static_cast<int64_t>(11LL), static_cast<int64_t>(12LL), true, false, true, true, pill_btn_bg, true, fg_col, ben::String("menu:prompt_add")));
    }
  }
  BEN_TRACE_LINE(132);
  left_items.push_back(ui__Spacer(static_cast<int64_t>(1LL)));
  BEN_TRACE_LINE(133);
  left_items.push_back(ui__Button((ben::String("▲ ") + ben::to_str(st.user_host)), static_cast<int64_t>(0LL), static_cast<int64_t>(22LL), static_cast<int64_t>(10LL), static_cast<int64_t>(11LL), static_cast<int64_t>(11LL), true, false, true, true, pill_host_bg, true, pill_host_fg, ben::String("prompt:host")));
  BEN_TRACE_LINE(134);
  if (compact) {
    left_items.push_back(ui__Button(ben::String("+"), static_cast<int64_t>(22LL), static_cast<int64_t>(22LL), static_cast<int64_t>(0LL), static_cast<int64_t>(11LL), static_cast<int64_t>(11LL), true, false, true, true, pill_btn_bg, true, fg_col, ben::String("menu:prompt_add")));
  }
  BEN_TRACE_LINE(137);
  return ui__Row(static_cast<int64_t>(6LL), static_cast<int64_t>(0LL), static_cast<int64_t>(26LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), left_items);
}

El ui_views__build_titlebar(const AppUiState& st, const TabState& tab, int64_t win_w) {
  BEN_TRACE_FN("ui_views__build_titlebar", "src/ui_views.ben", 139);
  BEN_TRACE_LINE(140);
  auto th = st.active_theme;
  BEN_TRACE_LINE(141);
  auto surf = ui_views___c(th.bg);
  BEN_TRACE_LINE(142);
  auto fg_col = ui_views___c(th.fg);
  BEN_TRACE_LINE(143);
  auto chrome_bg = ui_views___mix(surf, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(255LL)}, static_cast<int64_t>(20LL));
  BEN_TRACE_LINE(144);
  if ((th.bg_hex == ben::String("#000000"))) {
    chrome_bg = Color{static_cast<int64_t>(10LL), static_cast<int64_t>(11LL), static_cast<int64_t>(14LL), static_cast<int64_t>(255LL)};
  }
  BEN_TRACE_LINE(146);
  auto dim_fg = ui_views___mix(fg_col, chrome_bg, static_cast<int64_t>(45LL));
  BEN_TRACE_LINE(147);
  auto div_col = ui_views___mix(chrome_bg, fg_col, static_cast<int64_t>(14LL));
  BEN_TRACE_LINE(148);
  auto acc_col = ui_views___c(th.accent);
  BEN_TRACE_LINE(149);
  auto btn_bg = ui_views___mix(chrome_bg, fg_col, static_cast<int64_t>(10LL));
  BEN_TRACE_LINE(151);
  ben::Array<El> bar_children = [&]() { auto _v0 = ui__Row(static_cast<int64_t>(0LL), static_cast<int64_t>(4LL), static_cast<int64_t>(26LL), static_cast<int64_t>(26LL), static_cast<int64_t>(0LL), static_cast<int64_t>(6LL), true, btn_bg, ben::String("menu:app"), [&]() { auto _v0 = ui__Icon(ben::String("menu"), static_cast<int64_t>(18LL), static_cast<int64_t>(18LL), fg_col, ben::String("menu:app")); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }()); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }();
  BEN_TRACE_LINE(157);
  int64_t ti = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(158);
  while ((ti < __ben_field_or_len(st.tabs))) {
    auto tb = st.tabs[ti];
    auto is_cur = (ti == st.current_tab);
    auto tab_bg = chrome_bg;
    auto tab_fg = dim_fg;
    auto top_acc = Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)};
    if (is_cur) {
      tab_bg = surf;
      tab_fg = fg_col;
      top_acc = acc_col;
    }
    auto icon_el = ui__Label(ben::String(">_"), static_cast<int64_t>(11LL), true, true, static_cast<int64_t>(18LL), static_cast<int64_t>(18LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), ui_views___pick_col(is_cur, acc_col, dim_fg), ben::String(""));
    if ((tb.view_mode == ben::String("notebook"))) {
      icon_el = ui__Icon(ben::String("view-grid-symbolic"), static_cast<int64_t>(14LL), static_cast<int64_t>(14LL), ui_views___pick_col(is_cur, acc_col, dim_fg), ben::String(""));
    } else {
      if ((tb.page == ben::String("prefs"))) {
        icon_el = ui__Icon(ben::String("configure"), static_cast<int64_t>(14LL), static_cast<int64_t>(14LL), ui_views___pick_col(is_cur, acc_col, dim_fg), ben::String(""));
      } else {
        if ((tb.page == ben::String("guide"))) {
          icon_el = ui__Icon(ben::String("documentation-symbolic|help-about"), static_cast<int64_t>(14LL), static_cast<int64_t>(14LL), ui_views___pick_col(is_cur, acc_col, dim_fg), ben::String(""));
        }
      }
    }
    ben::Array<El> tab_row = ben::make_arr_or_tup(icon_el, ui__Label(tb.title, static_cast<int64_t>(12LL), is_cur, false, static_cast<int64_t>(104LL), static_cast<int64_t>(18LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), tab_fg, ben::String("")));
    if (((__ben_field_or_len(st.tabs) > static_cast<int64_t>(1LL)) || st.prefs.tab_close_buttons)) {
      tab_row.push_back(ui__Button(ben::String("×"), static_cast<int64_t>(18LL), static_cast<int64_t>(18LL), static_cast<int64_t>(0LL), static_cast<int64_t>(9LL), static_cast<int64_t>(12LL), true, false, true, true, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, true, dim_fg, (ben::String("tab:close:") + ben::to_str(ti))));
    }
    auto tab_col = ui__Column(static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(158LL), static_cast<int64_t>(34LL), static_cast<int64_t>(0LL), true, tab_bg, ben::make_arr_or_tup(ui__Row(static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(2LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), true, top_acc, ben::String(""), {}), ui__Row(static_cast<int64_t>(6LL), static_cast<int64_t>(8LL), static_cast<int64_t>(32LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, (ben::String("tab:select:") + ben::to_str(ti)), tab_row)));
    bar_children.push_back(tab_col);
    if (((!is_cur) && ((ti + static_cast<int64_t>(1LL)) < __ben_field_or_len(st.tabs)))) {
      bar_children.push_back(ui__Row(static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(18LL), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), true, div_col, ben::String(""), {}));
    }
    ti += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(192);
  auto split_pill = ui__Row(static_cast<int64_t>(1LL), static_cast<int64_t>(2LL), static_cast<int64_t>(24LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(6LL), true, btn_bg, ben::String(""), ben::make_arr_or_tup(ui__Button(ben::String(">_"), static_cast<int64_t>(26LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(4LL), static_cast<int64_t>(11LL), true, false, true, true, chrome_bg, true, fg_col, ben::String("tab:new:terminal")), ui__Row(static_cast<int64_t>(0LL), static_cast<int64_t>(2LL), static_cast<int64_t>(20LL), static_cast<int64_t>(24LL), static_cast<int64_t>(0LL), static_cast<int64_t>(4LL), true, chrome_bg, ben::String("tab:new:notebook"), [&]() { auto _v0 = ui__Icon(ben::String("view-grid-symbolic"), static_cast<int64_t>(13LL), static_cast<int64_t>(13LL), dim_fg, ben::String("tab:new:notebook")); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }()), ui__Button(ben::String("⌄"), static_cast<int64_t>(18LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(4LL), static_cast<int64_t>(11LL), true, false, true, true, chrome_bg, true, dim_fg, ben::String("menu:new_tab"))));
  BEN_TRACE_LINE(199);
  bar_children.push_back(ben::move(split_pill));
  BEN_TRACE_LINE(202);
  bar_children.push_back(ui__Row(static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(34LL), static_cast<int64_t>(0LL), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String("window:drag"), [&]() { auto _v0 = ui__Spacer(static_cast<int64_t>(1LL)); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }()));
  BEN_TRACE_LINE(207);
  if (tab.page.empty()) {
    auto mode_lbl = ben::String("Notebook");
    if ((tab.view_mode == ben::String("notebook"))) {
      mode_lbl = ben::String("Terminal");
    }
    bar_children.push_back(ui__Button(mode_lbl, static_cast<int64_t>(0LL), static_cast<int64_t>(24LL), static_cast<int64_t>(10LL), static_cast<int64_t>(12LL), static_cast<int64_t>(11LL), true, false, true, true, btn_bg, true, dim_fg, ben::String("pane:toggle_mode")));
    bar_children.push_back(ui__Button(ben::String("Split"), static_cast<int64_t>(0LL), static_cast<int64_t>(24LL), static_cast<int64_t>(10LL), static_cast<int64_t>(12LL), static_cast<int64_t>(11LL), true, (tab.split_mode != ben::String("single")), true, (tab.split_mode == ben::String("single")), btn_bg, true, fg_col, ben::String("pane:toggle_split")));
    if ((tab.split_mode != ben::String("single"))) {
      bar_children.push_back(ui__Button(ben::String("Max"), static_cast<int64_t>(0LL), static_cast<int64_t>(24LL), static_cast<int64_t>(10LL), static_cast<int64_t>(12LL), static_cast<int64_t>(11LL), true, tab.maximized, true, (!tab.maximized), btn_bg, true, fg_col, ben::String("pane:maximize")));
    }
    if ((st.broadcast_mode != ben::String("off"))) {
      bar_children.push_back(ui__Button(ben::String("Broadcast"), static_cast<int64_t>(0LL), static_cast<int64_t>(24LL), static_cast<int64_t>(10LL), static_cast<int64_t>(12LL), static_cast<int64_t>(11LL), true, true, true, false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, false, Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL)}, ben::String("pane:broadcast")));
    }
    bar_children.push_back(ui__Button((ben::String("Kernel: ") + ben::to_str(tab.kernel)), static_cast<int64_t>(0LL), static_cast<int64_t>(24LL), static_cast<int64_t>(10LL), static_cast<int64_t>(12LL), static_cast<int64_t>(11LL), true, false, true, true, btn_bg, true, ui_views___c(th.ansi5), ben::String("modal:kernels")));
  }
  BEN_TRACE_LINE(220);
  bar_children.push_back(ui__Row(static_cast<int64_t>(0LL), static_cast<int64_t>(4LL), static_cast<int64_t>(24LL), static_cast<int64_t>(26LL), static_cast<int64_t>(0LL), static_cast<int64_t>(6LL), true, ui_views___pick_col(st.assistant_open, acc_col, btn_bg), ben::String("assistant:toggle"), [&]() { auto _v0 = ui__Icon(ben::String("starred-symbolic|favorite"), static_cast<int64_t>(15LL), static_cast<int64_t>(15LL), ui_views___pick_col(st.assistant_open, Color{static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL)}, acc_col), ben::String("assistant:toggle")); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }()));
  BEN_TRACE_LINE(223);
  bar_children.push_back(ui__ChromeButtons());
  BEN_TRACE_LINE(225);
  return ui__Column(static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::make_arr_or_tup(ui__Row(static_cast<int64_t>(6LL), static_cast<int64_t>(4LL), static_cast<int64_t>(36LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), true, chrome_bg, ben::String(""), bar_children), ui__Row(static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), true, div_col, ben::String(""), {})));
}

El ui_views__build_file_browser_card(const AppUiState& st, const TabState& tab, const ben::String& home) {
  BEN_TRACE_FN("ui_views__build_file_browser_card", "src/ui_views.ben", 230);
  BEN_TRACE_LINE(231);
  auto th = st.active_theme;
  BEN_TRACE_LINE(232);
  auto bg_col = ui_views___c(th.bg);
  BEN_TRACE_LINE(233);
  auto fg_col = ui_views___c(th.fg);
  BEN_TRACE_LINE(234);
  auto dim_fg = ui_views___mix(fg_col, bg_col, static_cast<int64_t>(45LL));
  BEN_TRACE_LINE(235);
  auto acc_col = ui_views___c(th.accent);
  BEN_TRACE_LINE(236);
  auto teal_bg = Color{static_cast<int64_t>(44LL), static_cast<int64_t>(82LL), static_cast<int64_t>(74LL), static_cast<int64_t>(255LL)};
  BEN_TRACE_LINE(237);
  auto teal_fg = Color{static_cast<int64_t>(162LL), static_cast<int64_t>(235LL), static_cast<int64_t>(214LL), static_cast<int64_t>(255LL)};
  BEN_TRACE_LINE(238);
  auto chip_bg = ui_views___mix(bg_col, fg_col, static_cast<int64_t>(10LL));
  BEN_TRACE_LINE(239);
  auto short_fb = ui_views___short_home(tab.fb_dir, home);
  BEN_TRACE_LINE(240);
  auto total = __ben_field_or_len(tab.fb_entries);
  BEN_TRACE_LINE(241);
  int64_t shown_max = static_cast<int64_t>(12LL);
  BEN_TRACE_LINE(242);
  if ((total < shown_max)) {
    shown_max = total;
  }
  BEN_TRACE_LINE(245);
  auto view_lbl = ben::String("Details");
  BEN_TRACE_LINE(246);
  if ((tab.fb_view == ben::String("list"))) {
    view_lbl = ben::String("List");
  }
  BEN_TRACE_LINE(249);
  auto toolbar = ui__Row(static_cast<int64_t>(6LL), static_cast<int64_t>(4LL), static_cast<int64_t>(28LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(6LL), true, ui_views___mix(bg_col, fg_col, static_cast<int64_t>(4LL)), ben::String(""), ben::make_arr_or_tup(ui__Button(ben::String("←"), static_cast<int64_t>(24LL), static_cast<int64_t>(22LL), static_cast<int64_t>(0LL), static_cast<int64_t>(6LL), static_cast<int64_t>(12LL), true, false, true, true, chip_bg, true, fg_col, ben::String("fb:up")), ui__Button(ben::String("↑"), static_cast<int64_t>(24LL), static_cast<int64_t>(22LL), static_cast<int64_t>(0LL), static_cast<int64_t>(6LL), static_cast<int64_t>(12LL), true, false, true, true, chip_bg, true, fg_col, ben::String("fb:up")), ui__Icon(ben::String("folder-symbolic|folder"), static_cast<int64_t>(14LL), static_cast<int64_t>(14LL), ui_views___c(th.ansi5), ben::String("")), ui__Label(short_fb, static_cast<int64_t>(12LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), ui_views___c(th.ansi5), ben::String("")), ui__Button(ben::String("cd here"), static_cast<int64_t>(0LL), static_cast<int64_t>(22LL), static_cast<int64_t>(8LL), static_cast<int64_t>(6LL), static_cast<int64_t>(11LL), true, false, true, true, teal_bg, true, teal_fg, ben::String("fb:cd_here")), ui__Button(view_lbl, static_cast<int64_t>(0LL), static_cast<int64_t>(22LL), static_cast<int64_t>(8LL), static_cast<int64_t>(6LL), static_cast<int64_t>(11LL), true, false, true, true, chip_bg, true, fg_col, ben::String("fb:toggle_view")), ui__Button(ui_views___pick_str(tab.fb_hidden, ben::String("Hidden ✓"), ben::String("Hidden")), static_cast<int64_t>(0LL), static_cast<int64_t>(22LL), static_cast<int64_t>(8LL), static_cast<int64_t>(6LL), static_cast<int64_t>(11LL), true, tab.fb_hidden, true, (!tab.fb_hidden), chip_bg, true, fg_col, ben::String("fb:toggle_hidden")), ui__Button(ui_views___pick_str(tab.fb_folders_first, ben::String("Folders first ✓"), ben::String("Folders first")), static_cast<int64_t>(0LL), static_cast<int64_t>(22LL), static_cast<int64_t>(8LL), static_cast<int64_t>(6LL), static_cast<int64_t>(11LL), true, false, true, true, chip_bg, true, fg_col, ben::String("fb:toggle_folders_first")), ui__Spacer(static_cast<int64_t>(1LL)), ui__Label((ben::String("1-") + ben::to_str(shown_max) + ben::String("/") + ben::to_str(total)), static_cast<int64_t>(11LL), false, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), dim_fg, ben::String(""))));
  BEN_TRACE_LINE(262);
  ben::Array<El> rows = [&]() { auto _v0 = ben::move(toolbar); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }();
  BEN_TRACE_LINE(263);
  if ((tab.fb_view == ben::String("details"))) {
    rows.push_back(ui__Row(static_cast<int64_t>(8LL), static_cast<int64_t>(4LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), ben::make_arr_or_tup(ui__Label(ben::String("Name ▲"), static_cast<int64_t>(11LL), true, true, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(3LL), static_cast<int64_t>(0LL), dim_fg, ben::String("")), ui__Label(ben::String("Size"), static_cast<int64_t>(11LL), true, true, static_cast<int64_t>(72LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), dim_fg, ben::String("")), ui__Label(ben::String("Modified"), static_cast<int64_t>(11LL), true, true, static_cast<int64_t>(140LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), dim_fg, ben::String("")), ui__Label(ben::String("Permissions"), static_cast<int64_t>(11LL), true, true, static_cast<int64_t>(96LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), dim_fg, ben::String("")), ui__Label(ben::String("Owner"), static_cast<int64_t>(11LL), true, true, static_cast<int64_t>(72LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), dim_fg, ben::String("")), ui__Label(ben::String("Group"), static_cast<int64_t>(11LL), true, true, static_cast<int64_t>(72LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), dim_fg, ben::String("")))));
  }
  BEN_TRACE_LINE(272);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(273);
  while ((i < shown_max)) {
    auto ent = tab.fb_entries[i];
    auto icon_name = ben::String("text-x-generic");
    auto name_col = fg_col;
    if (ent.is_dir) {
      icon_name = ben::String("folder-symbolic|folder");
      name_col = acc_col;
    } else {
      if (ent.is_link) {
        icon_name = ben::String("emblem-symbolic-link");
        name_col = ui_views___c(th.ansi6);
      } else {
        if ((ent.kind == ben::String("code"))) {
          name_col = ui_views___c(th.ansi2);
        }
      }
    }
    auto name_cell = ui__Row(static_cast<int64_t>(6LL), static_cast<int64_t>(0LL), static_cast<int64_t>(18LL), static_cast<int64_t>(0LL), static_cast<int64_t>(3LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, (ben::String("fb:open:") + ben::to_str(i)), ben::make_arr_or_tup(ui__Icon(icon_name, static_cast<int64_t>(14LL), static_cast<int64_t>(14LL), name_col, (ben::String("fb:open:") + ben::to_str(i))), ui__Label(ent.name, static_cast<int64_t>(12LL), false, true, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), name_col, (ben::String("fb:open:") + ben::to_str(i)))));
    if ((tab.fb_view == ben::String("details"))) {
      rows.push_back(ui__Row(static_cast<int64_t>(8LL), static_cast<int64_t>(2LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, (ben::String("fb:open:") + ben::to_str(i)), ben::make_arr_or_tup(name_cell, ui__Label(ent.size_str, static_cast<int64_t>(11LL), false, true, static_cast<int64_t>(72LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), dim_fg, ben::String("")), ui__Label(ent.modified, static_cast<int64_t>(11LL), false, true, static_cast<int64_t>(140LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), dim_fg, ben::String("")), ui__Label(ent.perms, static_cast<int64_t>(11LL), false, true, static_cast<int64_t>(96LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), dim_fg, ben::String("")), ui__Label(ent.owner, static_cast<int64_t>(11LL), false, true, static_cast<int64_t>(72LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), dim_fg, ben::String("")), ui__Label(ent.group, static_cast<int64_t>(11LL), false, true, static_cast<int64_t>(72LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), dim_fg, ben::String("")))));
    } else {
      rows.push_back(ui__Row(static_cast<int64_t>(8LL), static_cast<int64_t>(2LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, (ben::String("fb:open:") + ben::to_str(i)), ben::make_arr_or_tup(ui__Icon(icon_name, static_cast<int64_t>(14LL), static_cast<int64_t>(14LL), name_col, (ben::String("fb:open:") + ben::to_str(i))), ui__Label(ent.name, static_cast<int64_t>(12LL), false, true, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), name_col, (ben::String("fb:open:") + ben::to_str(i))))));
    }
    i += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(305);
  return ui__Column(static_cast<int64_t>(2LL), static_cast<int64_t>(6LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), true, bg_col, rows);
}

Color ui_views___line_syntax_color(const ben::String& ln, const ben::String& lang, const TesseraTheme& th) {
  BEN_TRACE_FN("ui_views___line_syntax_color", "src/ui_views.ben", 307);
  BEN_TRACE_LINE(308);
  auto t = ln.trim();
  BEN_TRACE_LINE(309);
  if (((ben::str_starts_with(t, ben::String("#")) || ben::str_starts_with(t, ben::String("//"))) || ben::str_starts_with(t, ben::String("--")))) {
    return ui_views___mix(ui_views___c(th.fg), ui_views___c(th.bg), static_cast<int64_t>(45LL));
  }
  BEN_TRACE_LINE(311);
  if ((((((ben::str_starts_with(t, ben::String("def ")) || ben::str_starts_with(t, ben::String("fn "))) || ben::str_starts_with(t, ben::String("struct "))) || ben::str_starts_with(t, ben::String("import "))) || ben::str_starts_with(t, ben::String("from "))) || ben::str_starts_with(t, ben::String("class ")))) {
    return ui_views___c(th.ansi5);
  }
  BEN_TRACE_LINE(313);
  if (((((((ben::str_starts_with(t, ben::String("if ")) || ben::str_starts_with(t, ben::String("elif "))) || ben::str_starts_with(t, ben::String("else"))) || ben::str_starts_with(t, ben::String("for "))) || ben::str_starts_with(t, ben::String("while "))) || ben::str_starts_with(t, ben::String("return "))) || ben::str_starts_with(t, ben::String("match ")))) {
    return ui_views___c(th.accent);
  }
  BEN_TRACE_LINE(315);
  if (ben::contains_any(t, ben::String("\""))) {
    return ui_views___c(th.ansi2);
  }
  BEN_TRACE_LINE(317);
  return ui_views___c(th.fg);
}

El ui_views__build_notebook_feed(const AppUiState& st, const TabState& tab, const ben::String& home) {
  BEN_TRACE_FN("ui_views__build_notebook_feed", "src/ui_views.ben", 319);
  BEN_TRACE_LINE(320);
  auto th = st.active_theme;
  BEN_TRACE_LINE(321);
  auto bg_col = ui_views___c(th.bg);
  BEN_TRACE_LINE(322);
  auto fg_col = ui_views___c(th.fg);
  BEN_TRACE_LINE(323);
  auto dim_fg = ui_views___mix(fg_col, bg_col, static_cast<int64_t>(45LL));
  BEN_TRACE_LINE(324);
  auto acc_col = ui_views___c(th.accent);
  BEN_TRACE_LINE(325);
  auto card_bg = ui_views___mix(bg_col, fg_col, static_cast<int64_t>(5LL));
  BEN_TRACE_LINE(326);
  auto card_bd = ui_views___mix(bg_col, fg_col, static_cast<int64_t>(14LL));
  BEN_TRACE_LINE(327);
  auto green_col = ui_views___c(th.ansi2);
  BEN_TRACE_LINE(328);
  auto purp_col = ui_views___c(th.ansi5);
  BEN_TRACE_LINE(329);
  auto chip_bg = ui_views___mix(bg_col, fg_col, static_cast<int64_t>(10LL));
  BEN_TRACE_LINE(331);
  ben::Array<El> feed_items;
  BEN_TRACE_LINE(332);
  feed_items.push_back(ui_views__build_prompt_bar(st, tab, home, false));
  BEN_TRACE_LINE(334);
  if ((tab.view_mode == ben::String("notebook"))) {
    feed_items.push_back(ui__Row(static_cast<int64_t>(6LL), static_cast<int64_t>(4LL), static_cast<int64_t>(30LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(8LL), true, card_bg, ben::String(""), ben::make_arr_or_tup(ui__Button(ben::String("+ Code"), static_cast<int64_t>(0LL), static_cast<int64_t>(22LL), static_cast<int64_t>(10LL), static_cast<int64_t>(11LL), static_cast<int64_t>(11LL), true, true, true, false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, false, Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL)}, ben::String("nb:add_code")), ui__Button(ben::String("+ Markdown"), static_cast<int64_t>(0LL), static_cast<int64_t>(22LL), static_cast<int64_t>(10LL), static_cast<int64_t>(11LL), static_cast<int64_t>(11LL), true, false, true, true, chip_bg, true, fg_col, ben::String("nb:add_md")), ui__Button(ben::String("▶ Run All"), static_cast<int64_t>(0LL), static_cast<int64_t>(22LL), static_cast<int64_t>(10LL), static_cast<int64_t>(11LL), static_cast<int64_t>(11LL), true, false, true, true, chip_bg, true, green_col, ben::String("nb:run_all")), ui__Button(ben::String("Save .ipynb"), static_cast<int64_t>(0LL), static_cast<int64_t>(22LL), static_cast<int64_t>(10LL), static_cast<int64_t>(11LL), static_cast<int64_t>(11LL), true, false, true, true, chip_bg, true, fg_col, ben::String("nb:save_ipynb")), ui__Spacer(static_cast<int64_t>(1LL)), ui__Button((ben::String("Kernel: ") + ben::to_str(tab.kernel)), static_cast<int64_t>(0LL), static_cast<int64_t>(22LL), static_cast<int64_t>(10LL), static_cast<int64_t>(11LL), static_cast<int64_t>(11LL), true, false, true, true, chip_bg, true, purp_col, ben::String("modal:kernels")))));
  }
  BEN_TRACE_LINE(344);
  int64_t ci = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(345);
  while ((ci < __ben_field_or_len(tab.cells))) {
    auto cell = tab.cells[ci];
    auto is_sel = (st.block_select_idx == ci);
    auto bd_col = card_bd;
    if (is_sel) {
      bd_col = acc_col;
    }
    ben::Array<El> cell_children;
    if ((cell.kind == ben::String("markdown"))) {
      cell_children.push_back(ui__Row(static_cast<int64_t>(8LL), static_cast<int64_t>(0LL), static_cast<int64_t>(22LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), ben::make_arr_or_tup(ui__Label((ben::String("RichViewer · Markdown [") + ben::to_str(cell.id) + ben::String("]")), static_cast<int64_t>(11LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), acc_col, ben::String("")), ui__Spacer(static_cast<int64_t>(1LL)), ui__Button(ben::String("Select"), static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(8LL), static_cast<int64_t>(10LL), static_cast<int64_t>(10LL), true, false, true, true, chip_bg, true, fg_col, (ben::String("cell:select:") + ben::to_str(ci))))));
      { auto __ben_iter = ben::RsValue::field_or_lines(cell.source);
      for (const auto& mln : __ben_iter) {
        if (ben::str_starts_with(mln, ben::String("## "))) {
          cell_children.push_back(ui__Label(ben::ben_slice(mln, static_cast<int64_t>(3LL), static_cast<int64_t>(mln.size())), static_cast<int64_t>(15LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), acc_col, ben::String("")));
        } else {
          if (ben::str_starts_with(mln, ben::String("# "))) {
            cell_children.push_back(ui__Label(ben::ben_slice(mln, static_cast<int64_t>(2LL), static_cast<int64_t>(mln.size())), static_cast<int64_t>(17LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), fg_col, ben::String("")));
          } else {
            cell_children.push_back(ui__WrapLabel(mln, static_cast<int64_t>(13LL), false, fg_col));
          }
        }
      } }
    } else {
      auto cmd_hdr = ui__Row(static_cast<int64_t>(8LL), static_cast<int64_t>(0LL), static_cast<int64_t>(24LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), ben::make_arr_or_tup(ui__Label(ben::String(">"), static_cast<int64_t>(13LL), true, true, static_cast<int64_t>(14LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), green_col, ben::String("")), ui__Label(cell.source, static_cast<int64_t>(13LL), true, true, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), fg_col, (ben::String("cell:select:") + ben::to_str(ci))), ui__Button(cell.kernel, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(8LL), static_cast<int64_t>(10LL), static_cast<int64_t>(10LL), true, false, true, true, chip_bg, true, purp_col, ben::String("modal:kernels")), ui__Button(ben::String("▶ Run"), static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(8LL), static_cast<int64_t>(10LL), static_cast<int64_t>(10LL), true, false, true, true, ui_views___mix(bg_col, fg_col, static_cast<int64_t>(12LL)), true, fg_col, (ben::String("cell:run:") + ben::to_str(ci)))));
      cell_children.push_back(cmd_hdr);
      if ((!cell.collapsed)) {
        if ((cell.output_kind == ben::String("filebrowser"))) {
          cell_children.push_back(ui_views__build_file_browser_card(st, tab, home));
        } else {
          if ((!cell.output.empty())) {
            int64_t line_cnt = static_cast<int64_t>(0LL);
            { auto __ben_iter = ben::RsValue::field_or_lines(cell.output);
            for (const auto& out_ln : __ben_iter) {
              if ((line_cnt < static_cast<int64_t>(18LL))) {
                cell_children.push_back(ui__Label(out_ln, static_cast<int64_t>(12LL), false, true, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), fg_col, ben::String("")));
              }
              line_cnt += static_cast<int64_t>(1LL);
            } }
          }
        }
      }
    }
    if ((cell.output_kind == ben::String("filebrowser"))) {
      feed_items.push_back(ui__Column(static_cast<int64_t>(4LL), static_cast<int64_t>(2LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, cell_children));
    } else {
      feed_items.push_back(ui__Card(static_cast<int64_t>(10LL), static_cast<int64_t>(6LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(10LL), card_bg, bd_col, (ben::String("cell:select:") + ben::to_str(ci)), cell_children));
    }
    ci += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(393);
  if ((!tab.open_file_path.empty())) {
    ben::Array<El> fv_rows = ben::make_arr_or_tup(ui__Row(static_cast<int64_t>(8LL), static_cast<int64_t>(4LL), static_cast<int64_t>(26LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), ben::make_arr_or_tup(ui__Icon(ben::String("text-x-generic"), static_cast<int64_t>(15LL), static_cast<int64_t>(15LL), acc_col, ben::String("")), ui__Label(tab.open_file_path, static_cast<int64_t>(12LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), acc_col, ben::String("")), ui__Label((ben::String("[") + ben::to_str(tab.open_file_lang) + ben::String("]")), static_cast<int64_t>(11LL), false, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), purp_col, ben::String("")), ui__Button(ben::String("Close"), static_cast<int64_t>(0LL), static_cast<int64_t>(22LL), static_cast<int64_t>(10LL), static_cast<int64_t>(11LL), static_cast<int64_t>(11LL), true, false, true, true, ui_views___mix(bg_col, fg_col, static_cast<int64_t>(12LL)), true, fg_col, ben::String("fileview:close")))), ui__Divider());
    int64_t li = static_cast<int64_t>(0LL);
    while (((li < __ben_field_or_len(tab.open_file_lines)) && (li < static_cast<int64_t>(24LL)))) {
      auto lnum = (li + static_cast<int64_t>(1LL));
      auto line_txt = tab.open_file_lines[li];
      auto lcol = ui_views___line_syntax_color(line_txt, tab.open_file_lang, th);
      fv_rows.push_back(ui__Row(static_cast<int64_t>(8LL), static_cast<int64_t>(1LL), static_cast<int64_t>(18LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), ben::make_arr_or_tup(ui__Label(ben::to_str(lnum), static_cast<int64_t>(11LL), false, true, static_cast<int64_t>(32LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(2LL), dim_fg, ben::String("")), ui__Label(line_txt, static_cast<int64_t>(12LL), false, true, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), lcol, ben::String("")))));
      li += static_cast<int64_t>(1LL);
    }
    feed_items.push_back(ui__Card(static_cast<int64_t>(10LL), static_cast<int64_t>(4LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(10LL), card_bg, acc_col, ben::String(""), fv_rows));
  }
  BEN_TRACE_LINE(416);
  if ((!tab.csv_data.path.empty())) {
    ben::Array<El> csv_rows = [&]() { auto _v0 = ui__Row(static_cast<int64_t>(8LL), static_cast<int64_t>(4LL), static_cast<int64_t>(26LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), ben::make_arr_or_tup(ui__Label((ben::String("CsvTable: ") + ben::to_str(tab.csv_data.path) + ben::String(" (") + ben::to_str(tab.csv_data.total_rows) + ben::String(" rows)")), static_cast<int64_t>(12LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), ui_views___c(th.ansi3), ben::String("")), ui__Button(ben::String("Close"), static_cast<int64_t>(0LL), static_cast<int64_t>(22LL), static_cast<int64_t>(10LL), static_cast<int64_t>(11LL), static_cast<int64_t>(11LL), true, false, true, true, ui_views___mix(bg_col, fg_col, static_cast<int64_t>(12LL)), true, fg_col, ben::String("csv:close")))); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }();
    if ((__ben_field_or_len(tab.csv_data.columns) > static_cast<int64_t>(0LL))) {
      ben::Array<El> hdr_cells;
      { auto __ben_iter = tab.csv_data.columns;
      for (const auto& col : __ben_iter) {
        hdr_cells.push_back(ui__Label(col, static_cast<int64_t>(11LL), true, true, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), acc_col, ben::String("")));
      } }
      csv_rows.push_back(ui__Row(static_cast<int64_t>(6LL), static_cast<int64_t>(2LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), hdr_cells));
    }
    int64_t ridx = static_cast<int64_t>(0LL);
    while (((ridx < __ben_field_or_len(tab.csv_data.rows)) && (ridx < static_cast<int64_t>(12LL)))) {
      ben::Array<El> r_cells;
      { auto __ben_iter = tab.csv_data.rows[ridx];
      for (const auto& val : __ben_iter) {
        r_cells.push_back(ui__Label(val, static_cast<int64_t>(11LL), false, true, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), fg_col, ben::String("")));
      } }
      csv_rows.push_back(ui__Row(static_cast<int64_t>(6LL), static_cast<int64_t>(2LL), static_cast<int64_t>(18LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), r_cells));
      ridx += static_cast<int64_t>(1LL);
    }
    feed_items.push_back(ui__Card(static_cast<int64_t>(10LL), static_cast<int64_t>(4LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(10LL), card_bg, card_bd, ben::String(""), csv_rows));
  }
  BEN_TRACE_LINE(438);
  if (((tab.view_mode == ben::String("terminal")) && (__ben_field_or_len(tab.vt_lines) > static_cast<int64_t>(0LL)))) {
    ben::Array<El> vt_rows;
    int64_t vi = static_cast<int64_t>(0LL);
    int64_t start_v = static_cast<int64_t>(0LL);
    if ((__ben_field_or_len(tab.vt_lines) > static_cast<int64_t>(24LL))) {
      start_v = (__ben_field_or_len(tab.vt_lines) - static_cast<int64_t>(24LL));
    }
    vi = start_v;
    while ((vi < __ben_field_or_len(tab.vt_lines))) {
      auto vl = tab.vt_lines[vi];
      auto lc = fg_col;
      if ((vl.fg_ansi == static_cast<int64_t>(1LL))) {
        lc = ui_views___c(th.ansi1);
      } else {
        if ((vl.fg_ansi == static_cast<int64_t>(2LL))) {
          lc = ui_views___c(th.ansi2);
        } else {
          if ((vl.fg_ansi == static_cast<int64_t>(3LL))) {
            lc = ui_views___c(th.ansi3);
          } else {
            if ((vl.fg_ansi == static_cast<int64_t>(4LL))) {
              lc = ui_views___c(th.ansi4);
            } else {
              if ((vl.fg_ansi == static_cast<int64_t>(5LL))) {
                lc = ui_views___c(th.ansi5);
              } else {
                if ((vl.fg_ansi == static_cast<int64_t>(6LL))) {
                  lc = ui_views___c(th.ansi6);
                }
              }
            }
          }
        }
      }
      vt_rows.push_back(ui__Label(vl.text, static_cast<int64_t>(12LL), false, true, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), lc, ben::String("")));
      vi += static_cast<int64_t>(1LL);
    }
    feed_items.push_back(ui__Column(static_cast<int64_t>(2LL), static_cast<int64_t>(4LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, vt_rows));
  }
  BEN_TRACE_LINE(464);
  return ui__Scroll(st.scroll_y, static_cast<int64_t>(10LL), static_cast<int64_t>(8LL), static_cast<int64_t>(1LL), feed_items);
}

El ui_views__build_compose_bar(const AppUiState& st, const TabState& tab, const ben::String& home, int64_t win_w) {
  BEN_TRACE_FN("ui_views__build_compose_bar", "src/ui_views.ben", 466);
  BEN_TRACE_LINE(467);
  auto th = st.active_theme;
  BEN_TRACE_LINE(468);
  auto bg_col = ui_views___c(th.bg);
  BEN_TRACE_LINE(469);
  auto fg_col = ui_views___c(th.fg);
  BEN_TRACE_LINE(470);
  auto dim_fg = ui_views___mix(fg_col, bg_col, static_cast<int64_t>(45LL));
  BEN_TRACE_LINE(471);
  auto green_col = ui_views___c(th.ansi2);
  BEN_TRACE_LINE(472);
  auto purp_col = ui_views___c(th.ansi5);
  BEN_TRACE_LINE(473);
  auto chip_bg = ui_views___mix(bg_col, fg_col, static_cast<int64_t>(10LL));
  BEN_TRACE_LINE(474);
  auto div_col = ui_views___mix(bg_col, fg_col, static_cast<int64_t>(14LL));
  BEN_TRACE_LINE(476);
  auto field_w = (win_w - static_cast<int64_t>(250LL));
  BEN_TRACE_LINE(477);
  if ((field_w < static_cast<int64_t>(240LL))) {
    field_w = static_cast<int64_t>(240LL);
  }
  BEN_TRACE_LINE(479);
  if (st.assistant_open) {
    field_w = (field_w - static_cast<int64_t>(340LL));
    if ((field_w < static_cast<int64_t>(180LL))) {
      field_w = static_cast<int64_t>(180LL);
    }
  }
  BEN_TRACE_LINE(484);
  ben::Array<El> rows;
  BEN_TRACE_LINE(486);
  if (((__ben_field_or_len(st.compose_completions) > static_cast<int64_t>(0LL)) && (!st.compose_text.empty()))) {
    ben::Array<El> comp_btns;
    int64_t ci = static_cast<int64_t>(0LL);
    while (((ci < __ben_field_or_len(st.compose_completions)) && (ci < static_cast<int64_t>(5LL)))) {
      auto cand = st.compose_completions[ci];
      comp_btns.push_back(ui__Button(cand, static_cast<int64_t>(0LL), static_cast<int64_t>(22LL), static_cast<int64_t>(8LL), static_cast<int64_t>(11LL), static_cast<int64_t>(11LL), true, false, true, true, chip_bg, true, fg_col, (ben::String("compose:complete:") + ben::to_str(ci))));
      ci += static_cast<int64_t>(1LL);
    }
    rows.push_back(ui__Row(static_cast<int64_t>(6LL), static_cast<int64_t>(4LL), static_cast<int64_t>(26LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), comp_btns));
  }
  BEN_TRACE_LINE(495);
  if (st.prefs.editor_prompt) {
    rows.push_back(ui_views__build_prompt_bar(st, tab, home, true));
  }
  BEN_TRACE_LINE(498);
  auto syn_chip = ui__Label(ben::String(""), static_cast<int64_t>(13LL), false, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL)}, ben::String(""));
  BEN_TRACE_LINE(499);
  if ((!st.compose_text.empty())) {
    auto syn_err = jupyter_bensh__bensh_check_syntax(st.compose_text);
    if (syn_err.empty()) {
      syn_chip = ui__Button(ben::String("✓ ok"), static_cast<int64_t>(0LL), static_cast<int64_t>(22LL), static_cast<int64_t>(8LL), static_cast<int64_t>(11LL), static_cast<int64_t>(10LL), true, false, true, true, Color{static_cast<int64_t>(34LL), static_cast<int64_t>(64LL), static_cast<int64_t>(44LL), static_cast<int64_t>(255LL)}, true, green_col, ben::String("compose:focus"));
    } else {
      syn_chip = ui__Button(ben::String("! syntax"), static_cast<int64_t>(0LL), static_cast<int64_t>(22LL), static_cast<int64_t>(8LL), static_cast<int64_t>(11LL), static_cast<int64_t>(10LL), true, false, true, true, Color{static_cast<int64_t>(78LL), static_cast<int64_t>(34LL), static_cast<int64_t>(38LL), static_cast<int64_t>(255LL)}, true, ui_views___c(th.ansi1), ben::String("compose:focus"));
    }
  }
  BEN_TRACE_LINE(506);
  rows.push_back(ui__Row(static_cast<int64_t>(8LL), static_cast<int64_t>(4LL), static_cast<int64_t>(36LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), ben::make_arr_or_tup(ui__Label(ben::String(">"), static_cast<int64_t>(14LL), true, true, static_cast<int64_t>(14LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), green_col, ben::String("")), ui__Row(static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String("compose:focus"), [&]() { auto _v0 = ui__TextField(st.compose_text, ben::String("Type a command, or # and a request for the AI"), st.compose_focus, field_w, ben::String("compose:focus"), ben::String(""), static_cast<int64_t>(0LL)); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }()), ben::move(syn_chip), ui__Button(ben::to_str(tab.kernel), static_cast<int64_t>(0LL), static_cast<int64_t>(24LL), static_cast<int64_t>(10LL), static_cast<int64_t>(12LL), static_cast<int64_t>(11LL), true, false, true, true, chip_bg, true, purp_col, ben::String("modal:kernels")), ui__Button(ben::String("Run"), static_cast<int64_t>(0LL), static_cast<int64_t>(24LL), static_cast<int64_t>(12LL), static_cast<int64_t>(12LL), static_cast<int64_t>(11LL), true, true, true, false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, false, Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL)}, ben::String("compose:submit")))));
  BEN_TRACE_LINE(516);
  return ui__Column(static_cast<int64_t>(2LL), static_cast<int64_t>(6LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), true, bg_col, ben::make_arr_or_tup(ui__Row(static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), true, div_col, ben::String(""), {}), ui__Column(static_cast<int64_t>(4LL), static_cast<int64_t>(4LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, rows)));
}

El ui_views__build_find_bar(const AppUiState& st) {
  BEN_TRACE_FN("ui_views__build_find_bar", "src/ui_views.ben", 521);
  BEN_TRACE_LINE(522);
  auto th = st.active_theme;
  BEN_TRACE_LINE(523);
  auto bg_col = ui_views___c(th.bg);
  BEN_TRACE_LINE(524);
  auto fg_col = ui_views___c(th.fg);
  BEN_TRACE_LINE(525);
  auto panel_bg = ui_views___mix(bg_col, fg_col, static_cast<int64_t>(8LL));
  BEN_TRACE_LINE(526);
  auto bd_col = ui_views___mix(bg_col, fg_col, static_cast<int64_t>(18LL));
  BEN_TRACE_LINE(527);
  return ui__Row(static_cast<int64_t>(8LL), static_cast<int64_t>(6LL), static_cast<int64_t>(40LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), true, panel_bg, ben::String(""), ben::make_arr_or_tup(ui__Label(ben::String("Find:"), static_cast<int64_t>(12LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), fg_col, ben::String("")), ui__TextField(st.find_query, ben::String("Search scrollback..."), st.find_focus, static_cast<int64_t>(260LL), ben::String("find:focus"), ben::String(""), static_cast<int64_t>(0LL)), ui__Button(ben::String(".*"), static_cast<int64_t>(32LL), static_cast<int64_t>(26LL), static_cast<int64_t>(0LL), static_cast<int64_t>(6LL), static_cast<int64_t>(12LL), true, st.find_regex, true, (!st.find_regex), bd_col, true, fg_col, ben::String("find:regex")), ui__Label((ben::to_str(__ben_field_or_len(st.find_hits)) + ben::String(" matches")), static_cast<int64_t>(11LL), false, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), ui_views___mix(fg_col, bg_col, static_cast<int64_t>(40LL)), ben::String("")), ui__Spacer(static_cast<int64_t>(1LL)), ui__Button(ben::String("✕"), static_cast<int64_t>(26LL), static_cast<int64_t>(26LL), static_cast<int64_t>(0LL), static_cast<int64_t>(13LL), static_cast<int64_t>(12LL), true, false, true, true, bd_col, true, fg_col, ben::String("find:close"))));
}

El ui_views__build_preferences_view(const AppUiState& st) {
  BEN_TRACE_FN("ui_views__build_preferences_view", "src/ui_views.ben", 536);
  BEN_TRACE_LINE(537);
  auto th = st.active_theme;
  BEN_TRACE_LINE(538);
  auto bg_col = ui_views___c(th.bg);
  BEN_TRACE_LINE(539);
  auto fg_col = ui_views___c(th.fg);
  BEN_TRACE_LINE(540);
  auto panel_bg = ui_views___mix(bg_col, fg_col, static_cast<int64_t>(5LL));
  BEN_TRACE_LINE(541);
  auto card_bg = ui_views___mix(bg_col, fg_col, static_cast<int64_t>(8LL));
  BEN_TRACE_LINE(542);
  auto bd_col = ui_views___mix(bg_col, fg_col, static_cast<int64_t>(16LL));
  BEN_TRACE_LINE(543);
  auto acc_col = ui_views___c(th.accent);
  BEN_TRACE_LINE(544);
  auto dim_fg = ui_views___mix(fg_col, bg_col, static_cast<int64_t>(45LL));
  BEN_TRACE_LINE(545);
  auto p = st.prefs;
  BEN_TRACE_LINE(546);
  auto prof = ben::get_idx<0>(p.profiles);
  BEN_TRACE_LINE(548);
  auto nav_pages = ben::make_arr_or_tup(ben::make_arr_or_tup(ben::String("general"), ben::String("General")), ben::make_arr_or_tup(ben::String("appearance"), ben::String("Appearance")), ben::make_arr_or_tup(ben::String("themes"), (ben::String("Themes (") + ben::to_str(__ben_field_or_len(st.themes)) + ben::String(")"))), ben::make_arr_or_tup(ben::String("profiles"), ben::String("Profiles")), ben::make_arr_or_tup(ben::String("prompt"), ben::String("Prompt")), ben::make_arr_or_tup(ben::String("ai"), ben::String("AI")), ben::make_arr_or_tup(ben::String("keys"), ben::String("Keys & Triggers")));
  BEN_TRACE_LINE(557);
  ben::Array<El> nav_items = ben::make_arr_or_tup(ui__Label(ben::String("Preferences"), static_cast<int64_t>(15LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), fg_col, ben::String("")), ui__Divider());
  BEN_TRACE_LINE(561);
  { auto __ben_iter = nav_pages;
  for (const auto& np : __ben_iter) {
    auto is_act = (st.prefs_page == ben::get_idx<0>(np));
    nav_items.push_back(ui__Button(ben::get_idx<1>(np), static_cast<int64_t>(170LL), static_cast<int64_t>(30LL), static_cast<int64_t>(10LL), static_cast<int64_t>(8LL), static_cast<int64_t>(12LL), true, is_act, true, (!is_act), Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, true, ui_views___pick_col(is_act, Color{static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL)}, fg_col), (ben::String("prefs:page:") + ben::to_str(ben::get_idx<0>(np)))));
  } }
  BEN_TRACE_LINE(564);
  nav_items.push_back(ui__Spacer(static_cast<int64_t>(1LL)));
  BEN_TRACE_LINE(565);
  nav_items.push_back(ui__Button(ben::String("← Back to Terminal"), static_cast<int64_t>(170LL), static_cast<int64_t>(30LL), static_cast<int64_t>(10LL), static_cast<int64_t>(8LL), static_cast<int64_t>(12LL), true, false, true, true, card_bg, true, fg_col, ben::String("prefs:close")));
  BEN_TRACE_LINE(567);
  auto sidebar = ui__Column(static_cast<int64_t>(6LL), static_cast<int64_t>(14LL), static_cast<int64_t>(200LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), true, panel_bg, nav_items);
  BEN_TRACE_LINE(569);
  ben::Array<El> body_items;
  BEN_TRACE_LINE(570);
  if ((st.prefs_page == ben::String("general"))) {
    body_items.push_back(ui__Label(ben::String("General"), static_cast<int64_t>(18LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), fg_col, ben::String("")));
    body_items.push_back(ui__Group(static_cast<int64_t>(12LL), static_cast<int64_t>(10LL), static_cast<int64_t>(12LL), card_bg, bd_col, ben::make_arr_or_tup(ui__Switch(ben::String("Restore previous sessions at startup"), p.restore_sessions, static_cast<int64_t>(340LL), ben::String("prefs:toggle:restore_sessions")), ui__Switch(ben::String("Local mode (no tesserad daemon)"), p.local_mode, static_cast<int64_t>(340LL), ben::String("prefs:toggle:local_mode")), ui__Switch(ben::String("Copy to clipboard on selection"), p.copy_on_select, static_cast<int64_t>(340LL), ben::String("prefs:toggle:copy_on_select")), ui__Switch(ben::String("Enable ComposeBox input editor"), p.input_editor, static_cast<int64_t>(340LL), ben::String("prefs:toggle:input_editor")), ui__Switch(ben::String("Show PromptBar / StarshipLine above editor"), p.editor_prompt, static_cast<int64_t>(340LL), ben::String("prefs:toggle:editor_prompt")))));
  } else {
    if ((st.prefs_page == ben::String("appearance"))) {
      body_items.push_back(ui__Label(ben::String("Appearance"), static_cast<int64_t>(18LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), fg_col, ben::String("")));
      body_items.push_back(ui__Group(static_cast<int64_t>(12LL), static_cast<int64_t>(10LL), static_cast<int64_t>(12LL), card_bg, bd_col, ben::make_arr_or_tup(ui__Switch(ben::String("Always show tab bar"), p.always_show_tabs, static_cast<int64_t>(340LL), ben::String("prefs:toggle:always_show_tabs")), ui__Switch(ben::String("Show close button on tabs"), p.tab_close_buttons, static_cast<int64_t>(340LL), ben::String("prefs:toggle:tab_close_buttons")), ui__Switch(ben::String("Show activity indicator on background tabs"), p.show_activity, static_cast<int64_t>(340LL), ben::String("prefs:toggle:show_activity")), ui__Switch(ben::String("Dim inactive split panes"), p.dim_inactive, static_cast<int64_t>(340LL), ben::String("prefs:toggle:dim_inactive")))));
    } else {
      if ((st.prefs_page == ben::String("themes"))) {
        body_items.push_back(ui__Row(static_cast<int64_t>(8LL), static_cast<int64_t>(0LL), static_cast<int64_t>(30LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), ben::make_arr_or_tup(ui__Label((ben::String("Color Themes (") + ben::to_str(__ben_field_or_len(st.themes)) + ben::String(" loaded)")), static_cast<int64_t>(18LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), fg_col, ben::String("")), ui__Button(ben::String("All"), static_cast<int64_t>(0LL), static_cast<int64_t>(26LL), static_cast<int64_t>(10LL), static_cast<int64_t>(13LL), static_cast<int64_t>(11LL), true, (st.theme_filter == ben::String("all")), true, false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, false, Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL)}, ben::String("prefs:tfilter:all")), ui__Button(ben::String("Dark"), static_cast<int64_t>(0LL), static_cast<int64_t>(26LL), static_cast<int64_t>(10LL), static_cast<int64_t>(13LL), static_cast<int64_t>(11LL), true, (st.theme_filter == ben::String("dark")), true, false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, false, Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL)}, ben::String("prefs:tfilter:dark")), ui__Button(ben::String("Light"), static_cast<int64_t>(0LL), static_cast<int64_t>(26LL), static_cast<int64_t>(10LL), static_cast<int64_t>(13LL), static_cast<int64_t>(11LL), true, (st.theme_filter == ben::String("light")), true, false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, false, Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL)}, ben::String("prefs:tfilter:light")))));
        ben::Array<TesseraTheme> filtered;
        { auto __ben_iter = st.themes;
        for (const auto& t : __ben_iter) {
          if (((st.theme_filter == ben::String("dark")) && (!t.dark))) {
            continue;
          }
          if (((st.theme_filter == ben::String("light")) && t.dark)) {
            continue;
          }
          filtered.push_back(t);
        } }
        auto start_idx = (st.theme_page * static_cast<int64_t>(14LL));
        if ((start_idx >= __ben_field_or_len(filtered))) {
          start_idx = static_cast<int64_t>(0LL);
        }
        int64_t ti = start_idx;
        while (((ti < __ben_field_or_len(filtered)) && (ti < (start_idx + static_cast<int64_t>(14LL))))) {
          auto t = filtered[ti];
          auto is_cur = (t.name == prof.theme);
          body_items.push_back(ui__Row(static_cast<int64_t>(10LL), static_cast<int64_t>(8LL), static_cast<int64_t>(36LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(8LL), true, card_bg, (ben::String("prefs:set_theme:") + ben::to_str(t.name)), ben::make_arr_or_tup(ui__Row(static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(10LL), true, ui_views___c(t.bg), ben::String(""), {}), ui__Row(static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(14LL), static_cast<int64_t>(14LL), static_cast<int64_t>(0LL), static_cast<int64_t>(7LL), true, ui_views___c(t.accent), ben::String(""), {}), ui__Label(t.name, static_cast<int64_t>(13LL), is_cur, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), fg_col, ben::String("")), ui__Label(t.source, static_cast<int64_t>(11LL), false, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), dim_fg, ben::String("")), ui__Button(ui_views___pick_str(is_cur, ben::String("Active"), ben::String("Apply")), static_cast<int64_t>(0LL), static_cast<int64_t>(24LL), static_cast<int64_t>(10LL), static_cast<int64_t>(12LL), static_cast<int64_t>(11LL), true, is_cur, true, (!is_cur), bd_col, true, fg_col, (ben::String("prefs:set_theme:") + ben::to_str(t.name))))));
          ti += static_cast<int64_t>(1LL);
        }
        body_items.push_back(ui__Row(static_cast<int64_t>(8LL), static_cast<int64_t>(4LL), static_cast<int64_t>(32LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), ben::make_arr_or_tup(ui__Button(ben::String("Prev Page"), static_cast<int64_t>(0LL), static_cast<int64_t>(26LL), static_cast<int64_t>(12LL), static_cast<int64_t>(13LL), static_cast<int64_t>(11LL), true, false, true, true, card_bg, true, fg_col, ben::String("prefs:tpage:prev")), ui__Label((ben::String("Showing ") + ben::to_str((start_idx + static_cast<int64_t>(1LL))) + ben::String("..") + ben::to_str(ti) + ben::String(" of ") + ben::to_str(__ben_field_or_len(filtered))), static_cast<int64_t>(12LL), false, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), dim_fg, ben::String("")), ui__Button(ben::String("Next Page"), static_cast<int64_t>(0LL), static_cast<int64_t>(26LL), static_cast<int64_t>(12LL), static_cast<int64_t>(13LL), static_cast<int64_t>(11LL), true, false, true, true, card_bg, true, fg_col, ben::String("prefs:tpage:next")))));
      } else {
        if ((st.prefs_page == ben::String("profiles"))) {
          body_items.push_back(ui__Label((ben::String("Profile: ") + ben::to_str(prof.name)), static_cast<int64_t>(18LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), fg_col, ben::String("")));
          body_items.push_back(ui__Group(static_cast<int64_t>(12LL), static_cast<int64_t>(10LL), static_cast<int64_t>(12LL), card_bg, bd_col, ben::make_arr_or_tup(ui__Label((ben::String("Theme: ") + ben::to_str(prof.theme) + ben::String("  |  Font: ") + ben::to_str(prof.font_family) + ben::String(" (") + ben::to_str(prof.font_size) + ben::String(" pt)")), static_cast<int64_t>(13LL), false, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), fg_col, ben::String("")), ui__Label((ben::String("Cursor: ") + ben::to_str(prof.cursor_style) + ben::String("  |  Scrollback: ") + ben::to_str(prof.scrollback) + ben::String(" lines  |  Min contrast: ") + ben::to_str(prof.minimum_contrast) + ben::String("%")), static_cast<int64_t>(13LL), false, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), fg_col, ben::String("")), ui__Switch(ben::String("Blink cursor"), prof.cursor_blink, static_cast<int64_t>(340LL), ben::String("prefs:toggle_cursor_blink")), ui__Switch(ben::String("Show OSC 133 shell prompt marks"), prof.show_marks, static_cast<int64_t>(340LL), ben::String("prefs:toggle_show_marks")))));
        } else {
          if ((st.prefs_page == ben::String("prompt"))) {
            body_items.push_back(ui__Label(ben::String("Prompt & StarshipLine"), static_cast<int64_t>(18LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), fg_col, ben::String("")));
            body_items.push_back(ui__Group(static_cast<int64_t>(12LL), static_cast<int64_t>(10LL), static_cast<int64_t>(12LL), card_bg, bd_col, ben::make_arr_or_tup(ui__Row(static_cast<int64_t>(8LL), static_cast<int64_t>(0LL), static_cast<int64_t>(28LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), ben::make_arr_or_tup(ui__Label((ben::String("Prompt Engine: ") + ben::to_str(p.prompt_engine)), static_cast<int64_t>(13LL), false, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), fg_col, ben::String("")), ui__Button(ben::String("Cycle (auto / starship / builtin)"), static_cast<int64_t>(0LL), static_cast<int64_t>(26LL), static_cast<int64_t>(12LL), static_cast<int64_t>(13LL), static_cast<int64_t>(11LL), true, true, true, false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, false, Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL)}, ben::String("prefs:cycle_prompt_engine")))), ui__Label(ben::String("Left segments: dir, git, venv, nix, status, duration"), static_cast<int64_t>(12LL), false, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), dim_fg, ben::String("")), ui__Label(ben::String("Right segments: kube, aws, gcloud, host, time"), static_cast<int64_t>(12LL), false, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), dim_fg, ben::String("")))));
          } else {
            if ((st.prefs_page == ben::String("ai"))) {
              body_items.push_back(ui__Label(ben::String("AI Providers & Models"), static_cast<int64_t>(18LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), fg_col, ben::String("")));
              body_items.push_back(ui__Group(static_cast<int64_t>(12LL), static_cast<int64_t>(10LL), static_cast<int64_t>(12LL), card_bg, bd_col, ben::make_arr_or_tup(ui__Label((ben::String("Inline: ") + ben::to_str(p.ai.inline_model) + ben::String("  |  Assistant: ") + ben::to_str(p.ai.assistant_model)), static_cast<int64_t>(13LL), false, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), fg_col, ben::String("")), ui__Label(ben::String("Ollama endpoint: http://localhost:11434/v1"), static_cast<int64_t>(12LL), false, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), dim_fg, ben::String("")), ui__Switch(ben::String("Enable inline AI suggestions"), p.ai.inline_enabled, static_cast<int64_t>(340LL), ben::String("prefs:toggle_ai_inline")), ui__Switch(ben::String("Enable live syntax check chip"), p.ai.check_enabled, static_cast<int64_t>(340LL), ben::String("prefs:toggle_ai_check")))));
            } else {
              body_items.push_back(ui__Label(ben::String("Keymaps & Triggers"), static_cast<int64_t>(18LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), fg_col, ben::String("")));
              { auto __ben_iter = prof.key_mappings;
              for (const auto& km : __ben_iter) {
                body_items.push_back(ui__Row(static_cast<int64_t>(8LL), static_cast<int64_t>(6LL), static_cast<int64_t>(28LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(6LL), true, card_bg, ben::String(""), ben::make_arr_or_tup(ui__Label(km.key, static_cast<int64_t>(12LL), true, true, static_cast<int64_t>(140LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), acc_col, ben::String("")), ui__Label((ben::to_str(km.action) + ben::String(" ") + ben::to_str(km.arg)), static_cast<int64_t>(12LL), false, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), fg_col, ben::String("")))));
              } }
            }
          }
        }
      }
    }
  }
  BEN_TRACE_LINE(655);
  auto content = ui__Scroll(static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(12LL), static_cast<int64_t>(1LL), body_items);
  BEN_TRACE_LINE(656);
  return ui__Row(static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), true, bg_col, ben::String(""), ben::make_arr_or_tup(ben::move(sidebar), ui__Divider(), ben::move(content)));
}

El ui_views__build_guide_view(const AppUiState& st) {
  BEN_TRACE_FN("ui_views__build_guide_view", "src/ui_views.ben", 658);
  BEN_TRACE_LINE(659);
  auto th = st.active_theme;
  BEN_TRACE_LINE(660);
  auto bg_col = ui_views___c(th.bg);
  BEN_TRACE_LINE(661);
  auto fg_col = ui_views___c(th.fg);
  BEN_TRACE_LINE(662);
  auto card_bg = ui_views___mix(bg_col, fg_col, static_cast<int64_t>(6LL));
  BEN_TRACE_LINE(663);
  auto bd_col = ui_views___mix(bg_col, fg_col, static_cast<int64_t>(15LL));
  BEN_TRACE_LINE(664);
  auto acc_col = ui_views___c(th.accent);
  BEN_TRACE_LINE(665);
  auto green_col = ui_views___c(th.ansi2);
  BEN_TRACE_LINE(666);
  auto chaps = ai_rec__bensh_guide_chapters();
  BEN_TRACE_LINE(667);
  ben::Array<El> items = [&]() { auto _v0 = ui__Row(static_cast<int64_t>(8LL), static_cast<int64_t>(0LL), static_cast<int64_t>(30LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), ben::make_arr_or_tup(ui__Label(ben::String("bensh Language Guide"), static_cast<int64_t>(18LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), fg_col, ben::String("")), ui__Button(ben::String("Export HTML"), static_cast<int64_t>(0LL), static_cast<int64_t>(26LL), static_cast<int64_t>(12LL), static_cast<int64_t>(13LL), static_cast<int64_t>(11LL), true, true, true, false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, false, Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL)}, ben::String("guide:export_html")), ui__Button(ben::String("Close"), static_cast<int64_t>(0LL), static_cast<int64_t>(26LL), static_cast<int64_t>(10LL), static_cast<int64_t>(13LL), static_cast<int64_t>(11LL), true, false, true, true, card_bg, true, fg_col, ben::String("guide:close")))); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }();
  BEN_TRACE_LINE(674);
  { auto __ben_iter = chaps;
  for (const auto& ch : __ben_iter) {
    items.push_back(ui__Card(static_cast<int64_t>(14LL), static_cast<int64_t>(6LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(10LL), card_bg, bd_col, ben::String(""), ben::make_arr_or_tup(ui__Label(ch.title, static_cast<int64_t>(14LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), acc_col, ben::String("")), ui__WrapLabel(ch.summary, static_cast<int64_t>(12LL), false, fg_col), ui__Label(ch.code, static_cast<int64_t>(12LL), false, true, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), ui_views___c(th.ansi5), ben::String("")), ui__Label((ben::String("=> ") + ben::to_str(ch.output)), static_cast<int64_t>(12LL), false, true, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), green_col, ben::String("")))));
  } }
  BEN_TRACE_LINE(681);
  return ui__Scroll(static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(12LL), static_cast<int64_t>(1LL), items);
}

El ui_views__build_assistant_panel(const AppUiState& st) {
  BEN_TRACE_FN("ui_views__build_assistant_panel", "src/ui_views.ben", 683);
  BEN_TRACE_LINE(684);
  auto th = st.active_theme;
  BEN_TRACE_LINE(685);
  auto bg_col = ui_views___mix(ui_views___c(th.bg), ui_views___c(th.fg), static_cast<int64_t>(4LL));
  BEN_TRACE_LINE(686);
  auto fg_col = ui_views___c(th.fg);
  BEN_TRACE_LINE(687);
  auto dim_fg = ui_views___mix(fg_col, bg_col, static_cast<int64_t>(45LL));
  BEN_TRACE_LINE(688);
  auto card_bg = ui_views___mix(bg_col, fg_col, static_cast<int64_t>(8LL));
  BEN_TRACE_LINE(689);
  auto bd_col = ui_views___mix(bg_col, fg_col, static_cast<int64_t>(16LL));
  BEN_TRACE_LINE(690);
  auto acc_col = ui_views___c(th.accent);
  BEN_TRACE_LINE(692);
  ben::Array<El> msg_els;
  BEN_TRACE_LINE(693);
  { auto __ben_iter = st.assistant_msgs;
  for (const auto& m : __ben_iter) {
    auto role_fg = acc_col;
    auto role_lbl = ben::String("You");
    if ((m.role == ben::String("assistant"))) {
      role_fg = ui_views___c(th.ansi2);
      role_lbl = ben::String("Assistant");
    }
    msg_els.push_back(ui__Card(static_cast<int64_t>(10LL), static_cast<int64_t>(4LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(10LL), card_bg, bd_col, ben::String(""), ben::make_arr_or_tup(ui__Label(role_lbl, static_cast<int64_t>(11LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), role_fg, ben::String("")), ui__WrapLabel(m.content, static_cast<int64_t>(12LL), false, fg_col))));
  } }
  BEN_TRACE_LINE(704);
  return ui__Column(static_cast<int64_t>(8LL), static_cast<int64_t>(12LL), static_cast<int64_t>(340LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), true, bg_col, ben::make_arr_or_tup(ui__Row(static_cast<int64_t>(8LL), static_cast<int64_t>(0LL), static_cast<int64_t>(28LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), ben::make_arr_or_tup(ui__Icon(ben::String("starred-symbolic|favorite"), static_cast<int64_t>(16LL), static_cast<int64_t>(16LL), acc_col, ben::String("")), ui__Label(ben::String("AI Assistant"), static_cast<int64_t>(14LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), fg_col, ben::String("")), ui__Label(st.prefs.ai.assistant_model, static_cast<int64_t>(11LL), false, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), dim_fg, ben::String("")), ui__Button(ben::String("✕"), static_cast<int64_t>(24LL), static_cast<int64_t>(24LL), static_cast<int64_t>(0LL), static_cast<int64_t>(12LL), static_cast<int64_t>(11LL), true, false, true, true, card_bg, true, fg_col, ben::String("assistant:toggle")))), ui__Divider(), ui__Scroll(static_cast<int64_t>(0LL), static_cast<int64_t>(4LL), static_cast<int64_t>(8LL), static_cast<int64_t>(1LL), msg_els), ui__Row(static_cast<int64_t>(6LL), static_cast<int64_t>(0LL), static_cast<int64_t>(36LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), ben::make_arr_or_tup(ui__Row(static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String("assistant:focus"), [&]() { auto _v0 = ui__TextField(st.assistant_input, ben::String("Ask about terminal or code..."), st.assistant_focus, static_cast<int64_t>(220LL), ben::String("assistant:focus"), ben::String(""), static_cast<int64_t>(0LL)); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }()), ui__Button(ben::String("Ask"), static_cast<int64_t>(0LL), static_cast<int64_t>(30LL), static_cast<int64_t>(12LL), static_cast<int64_t>(15LL), static_cast<int64_t>(12LL), true, true, true, false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, false, Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL)}, ben::String("assistant:send"))))));
}

El ui_views__build_kernels_sheet(const AppUiState& st, const TabState& tab) {
  BEN_TRACE_FN("ui_views__build_kernels_sheet", "src/ui_views.ben", 721);
  BEN_TRACE_LINE(722);
  auto th = st.active_theme;
  BEN_TRACE_LINE(723);
  auto fg_col = ui_views___c(th.fg);
  BEN_TRACE_LINE(724);
  auto card_bg = Color{static_cast<int64_t>(28LL), static_cast<int64_t>(30LL), static_cast<int64_t>(36LL), static_cast<int64_t>(245LL)};
  BEN_TRACE_LINE(725);
  auto bd_col = Color{static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(42LL)};
  BEN_TRACE_LINE(726);
  auto ks = jupyter_bensh__available_kernels();
  BEN_TRACE_LINE(727);
  ben::Array<El> k_rows = ben::make_arr_or_tup(ui__Row(static_cast<int64_t>(8LL), static_cast<int64_t>(0LL), static_cast<int64_t>(28LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), ben::make_arr_or_tup(ui__Label(ben::String("Notebook Kernels & .ipynb"), static_cast<int64_t>(15LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), fg_col, ben::String("")), ui__Button(ben::String("✕"), static_cast<int64_t>(24LL), static_cast<int64_t>(24LL), static_cast<int64_t>(0LL), static_cast<int64_t>(12LL), static_cast<int64_t>(12LL), true, false, true, true, Color{static_cast<int64_t>(52LL), static_cast<int64_t>(56LL), static_cast<int64_t>(64LL), static_cast<int64_t>(255LL)}, true, fg_col, ben::String("modal:close")))), ui__Divider());
  BEN_TRACE_LINE(734);
  { auto __ben_iter = ks;
  for (const auto& k : __ben_iter) {
    auto is_cur = (tab.kernel == k.name);
    k_rows.push_back(ui__Row(static_cast<int64_t>(8LL), static_cast<int64_t>(6LL), static_cast<int64_t>(34LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(8LL), true, Color{static_cast<int64_t>(38LL), static_cast<int64_t>(41LL), static_cast<int64_t>(48LL), static_cast<int64_t>(255LL)}, (ben::String("kernel:pick:") + ben::to_str(k.name)), ben::make_arr_or_tup(ui__Label(k.label, static_cast<int64_t>(13LL), is_cur, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), fg_col, ben::String("")), ui__Label(k.language, static_cast<int64_t>(11LL), false, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), ui_views___c(th.ansi5), ben::String("")), ui__Button(ui_views___pick_str(is_cur, ben::String("Active"), ben::String("Use")), static_cast<int64_t>(0LL), static_cast<int64_t>(24LL), static_cast<int64_t>(10LL), static_cast<int64_t>(12LL), static_cast<int64_t>(11LL), true, is_cur, true, false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, false, Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL)}, (ben::String("kernel:pick:") + ben::to_str(k.name))))));
  } }
  BEN_TRACE_LINE(741);
  k_rows.push_back(ui__Row(static_cast<int64_t>(8LL), static_cast<int64_t>(4LL), static_cast<int64_t>(32LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), ben::make_arr_or_tup(ui__Button(ben::String("Save .ipynb"), static_cast<int64_t>(0LL), static_cast<int64_t>(28LL), static_cast<int64_t>(12LL), static_cast<int64_t>(14LL), static_cast<int64_t>(12LL), true, false, true, true, Color{static_cast<int64_t>(50LL), static_cast<int64_t>(54LL), static_cast<int64_t>(62LL), static_cast<int64_t>(255LL)}, true, fg_col, ben::String("nb:save_ipynb")), ui__Spacer(static_cast<int64_t>(1LL)), ui__Button(ben::String("Done"), static_cast<int64_t>(0LL), static_cast<int64_t>(28LL), static_cast<int64_t>(14LL), static_cast<int64_t>(14LL), static_cast<int64_t>(12LL), true, true, true, false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, false, Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL)}, ben::String("modal:close")))));
  BEN_TRACE_LINE(746);
  return ui__Sheet([&]() { auto _v0 = ui__Card(static_cast<int64_t>(16LL), static_cast<int64_t>(8LL), static_cast<int64_t>(440LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(14LL), card_bg, bd_col, ben::String(""), k_rows); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }());
}

UiTree ui_views__build_app_tree(const AppUiState& st, int64_t win_w, int64_t win_h) {
  BEN_TRACE_FN("ui_views__build_app_tree", "src/ui_views.ben", 750);
  BEN_TRACE_LINE(751);
  auto th = st.active_theme;
  BEN_TRACE_LINE(752);
  auto tab = st.tabs[st.current_tab];
  BEN_TRACE_LINE(753);
  auto home = env__get_env_or(ben::String("HOME"), ben::String("/tmp"));
  BEN_TRACE_LINE(755);
  ben::Array<El> main_body_children;
  BEN_TRACE_LINE(756);
  if ((tab.page == ben::String("prefs"))) {
    main_body_children.push_back(ui_views__build_preferences_view(st));
  } else {
    if ((tab.page == ben::String("guide"))) {
      main_body_children.push_back(ui_views__build_guide_view(st));
    } else {
      ben::Array<El> pane_els;
      ben::Array<El> main_pane_rows;
      if (st.find_open) {
        main_pane_rows.push_back(ui_views__build_find_bar(st));
      }
      main_pane_rows.push_back(ui_views__build_notebook_feed(st, tab, home));
      main_pane_rows.push_back(ui_views__build_compose_bar(st, tab, home, win_w));
      pane_els.push_back(ui__Column(static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(1LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, main_pane_rows));
      if (((tab.split_mode != ben::String("single")) && (!tab.maximized))) {
        pane_els.push_back(ui__Divider());
        pane_els.push_back(ui__Column(static_cast<int64_t>(6LL), static_cast<int64_t>(10LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(1LL), true, ui_views___mix(ui_views___c(th.bg), ui_views___c(th.fg), static_cast<int64_t>(2LL)), ben::make_arr_or_tup(ui_views__build_prompt_bar(st, tab, home, true), ui__Label((ben::String("PaneSplit — Secondary Shell (") + ben::to_str(tab.kernel) + ben::String(")")), static_cast<int64_t>(12LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), ui_views___c(th.accent), ben::String("")), ui__Label((ben::String("> Ready in ") + ben::to_str(tab.cwd)), static_cast<int64_t>(12LL), false, true, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), ui_views___c(th.fg), ben::String("")), ui__Spacer(static_cast<int64_t>(1LL)), ui__Row(static_cast<int64_t>(8LL), static_cast<int64_t>(4LL), static_cast<int64_t>(28LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), ben::make_arr_or_tup(ui__Button(ben::String("Close Split"), static_cast<int64_t>(0LL), static_cast<int64_t>(24LL), static_cast<int64_t>(10LL), static_cast<int64_t>(12LL), static_cast<int64_t>(11LL), true, false, true, true, ui_views___mix(ui_views___c(th.bg), ui_views___c(th.fg), static_cast<int64_t>(10LL)), true, ui_views___c(th.fg), ben::String("pane:toggle_split")), ui__Button(ben::String("Maximize"), static_cast<int64_t>(0LL), static_cast<int64_t>(24LL), static_cast<int64_t>(10LL), static_cast<int64_t>(12LL), static_cast<int64_t>(11LL), true, false, true, true, ui_views___mix(ui_views___c(th.bg), ui_views___c(th.fg), static_cast<int64_t>(10LL)), true, ui_views___c(th.fg), ben::String("pane:maximize")))))));
      }
      main_body_children.push_back(ui__Row(static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), pane_els));
    }
  }
  BEN_TRACE_LINE(785);
  if (st.assistant_open) {
    main_body_children.push_back(ui__Divider());
    main_body_children.push_back(ui_views__build_assistant_panel(st));
  }
  BEN_TRACE_LINE(789);
  ben::Array<El> root_children = ben::make_arr_or_tup(ui_views__build_titlebar(st, tab, win_w), ui__Row(static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), main_body_children));
  BEN_TRACE_LINE(795);
  if ((st.active_menu == ben::String("app"))) {
    root_children.push_back(ui__Menu(static_cast<int64_t>(8LL), static_cast<int64_t>(38LL), static_cast<int64_t>(240LL), ben::String("menu:close"), ben::make_arr_or_tup(ui__MenuItem(ben::String("New Terminal Tab"), ben::String("tab:new:terminal"), false), ui__MenuItem(ben::String("New Notebook Tab"), ben::String("tab:new:notebook"), false), ui__MenuItem(ben::String("Split Horizontally"), ben::String("pane:toggle_split"), false), ui__MenuSeparator(), ui__MenuItem(ben::String("Find in Scrollback..."), ben::String("find:toggle"), false), ui__MenuItem(ben::String("Select Kernel / .ipynb..."), ben::String("modal:kernels"), false), ui__MenuItem(ben::String("Save Asciicast (.cast)"), ben::String("rec:asciicast"), false), ui__MenuItem(ben::String("Export Snapshot"), ben::String("rec:snapshot"), false), ui__MenuSeparator(), ui__MenuItem(ben::String("Broadcast Input"), ben::String("pane:broadcast"), (st.broadcast_mode != ben::String("off"))), ui__MenuItem(ben::String("AI Assistant"), ben::String("assistant:toggle"), st.assistant_open), ui__MenuSeparator(), ui__MenuItem(ben::String("bensh Guide"), ben::String("guide:open"), false), ui__MenuItem(ben::String("Preferences..."), ben::String("prefs:open"), false), ui__MenuSeparator(), ui__MenuItem(ben::String("Quit Tessera"), ben::String("window:close"), false))));
  } else {
    if ((st.active_menu == ben::String("new_tab"))) {
      root_children.push_back(ui__Menu(static_cast<int64_t>(220LL), static_cast<int64_t>(38LL), static_cast<int64_t>(220LL), ben::String("menu:close"), ben::make_arr_or_tup(ui__MenuItem((ben::String("Default Profile (") + ben::to_str(st.prefs.default_profile) + ben::String(")")), ben::String("tab:new:terminal"), false), ui__MenuItem(ben::String("bensh Notebook"), ben::String("tab:new:notebook"), false), ui__MenuItem(ben::String("Python 3 Kernel"), ben::String("kernel:pick:python3"), false), ui__MenuSeparator(), ui__MenuItem(ben::String("Preferences > Profiles..."), ben::String("prefs:open"), false))));
    } else {
      if ((st.active_menu == ben::String("prompt_add"))) {
        root_children.push_back(ui__Menu(static_cast<int64_t>(140LL), static_cast<int64_t>(68LL), static_cast<int64_t>(200LL), ben::String("menu:close"), ben::make_arr_or_tup(ui__MenuItem(ben::String("dir (Folder)"), ben::String("prompt:dir"), true), ui__MenuItem(ben::String("git (Branch)"), ben::String("prompt:git"), (!tab.git_branch.empty())), ui__MenuItem(ben::String("host (User@Host)"), ben::String("prompt:host"), true), ui__MenuItem(ben::String("Customize Prompt..."), ben::String("prefs:open_prompt"), false))));
      }
    }
  }
  BEN_TRACE_LINE(830);
  if (st.kernels_open) {
    root_children.push_back(ui_views__build_kernels_sheet(st, tab));
  }
  BEN_TRACE_LINE(833);
  auto root = ui__Column(static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), true, ui_views___c(th.bg), root_children);
  BEN_TRACE_LINE(834);
  return ui__build_themed(root, ui__hearth_dark(), win_w, win_h);
}

