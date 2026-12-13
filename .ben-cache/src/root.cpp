#include "ben_common.hpp"

ben::String _init_user_host() {
  BEN_TRACE_FN("_init_user_host", "src/main.ben", 17);
  BEN_TRACE_LINE(18);
  auto u = env__get_env_or(ben::String("USER"), ben::String("ben"));
  BEN_TRACE_LINE(19);
  auto h_res = process__run_cmd(ben::String("hostname"), {});
  BEN_TRACE_LINE(20);
  auto h = ben::String("localhost");
  BEN_TRACE_LINE(21);
  if (static_cast<bool>(h_res)) {
    auto ht = h_res.value_or(ben::String("")).trim();
    if ((!ht.empty())) {
      h = ben::move(ht);
    }
  }
  BEN_TRACE_LINE(25);
  return (ben::to_str(u) + ben::String("(") + ben::to_str(h) + ben::String(")"));
}

ben::Array<NotebookCell> _starter_notebook_cells(const ben::String& dir) {
  BEN_TRACE_FN("_starter_notebook_cells", "src/main.ben", 27);
  BEN_TRACE_LINE(28);
  return ben::make_arr_or_tup(NotebookCell{static_cast<int64_t>(1LL), ben::String("code"), ben::String("ls"), ben::String(""), ben::String("filebrowser"), ben::String("tessera-shell"), static_cast<int64_t>(1LL), false, dir}, NotebookCell{static_cast<int64_t>(2LL), ben::String("code"), ben::String("a = 1; print (a + 41)"), ben::String("42"), ben::String("text"), ben::String("bensh"), static_cast<int64_t>(2LL), false, dir});
}

TabState _make_default_tab(int64_t id, const ben::String& title, const ben::String& mode, const ben::String& cwd, const ben::String& kernel, bool show_hidden, bool folders_first) {
  BEN_TRACE_FN("_make_default_tab", "src/main.ben", 53);
  BEN_TRACE_LINE(54);
  auto dir = cwd;
  BEN_TRACE_LINE(55);
  if (dir.empty()) {
    dir = env__get_env_or(ben::String("HOME"), ben::String("/tmp"));
  }
  BEN_TRACE_LINE(57);
  auto entries = files_csv__list_directory_entries(dir, show_hidden, folders_first);
  BEN_TRACE_LINE(58);
  auto gb = pty_vt__git_branch_in(dir);
  BEN_TRACE_LINE(59);
  ben::Array<NotebookCell> cells;
  BEN_TRACE_LINE(60);
  if ((mode == ben::String("notebook"))) {
    cells = _starter_notebook_cells(dir);
  }
  BEN_TRACE_LINE(62);
  return TabState{id, title, mode, ben::String(""), dir, ben::move(gb), ben::String("single"), false, kernel, ben::move(cells), {}, dir, ben::String("details"), show_hidden, folders_first, ben::move(entries), ben::String(""), ben::String(""), {}, CsvTableData{ben::String(""), {}, {}, static_cast<int64_t>(0LL), ben::String(""), ben::String(""), ben::String("")}};
}

void _run_command_in_tab(AppUiState& st, const ben::String& cmd) {
  BEN_TRACE_FN("_run_command_in_tab", "src/main.ben", 85);
  BEN_TRACE_LINE(86);
  auto trimmed = cmd.trim();
  BEN_TRACE_LINE(87);
  if (trimmed.empty()) {
    return;
  }
  BEN_TRACE_LINE(89);
  auto tab = st.tabs[st.current_tab];
  BEN_TRACE_LINE(90);
  auto next_id = (__ben_field_or_len(tab.cells) + static_cast<int64_t>(1LL));
  BEN_TRACE_LINE(91);
  if (((trimmed == ben::String("ls")) || ben::str_starts_with(trimmed, ben::String("ls ")))) {
    auto target = tab.cwd;
    if (ben::str_starts_with(trimmed, ben::String("ls "))) {
      auto arg = ben::ben_slice(trimmed, static_cast<int64_t>(3LL), static_cast<int64_t>(trimmed.size())).trim();
      if (((!arg.empty()) && (!ben::str_starts_with(arg, ben::String("-"))))) {
        if (ben::str_starts_with(arg, ben::String("/"))) {
          target = ben::move(arg);
        } else {
          target = (ben::to_str(tab.cwd) + ben::String("/") + ben::to_str(arg));
        }
      }
    }
    tab.fb_dir = target;
    tab.fb_entries = files_csv__list_directory_entries(target, tab.fb_hidden, tab.fb_folders_first);
    tab.cells.push_back(NotebookCell{next_id, ben::String("code"), ben::move(trimmed), ben::String(""), ben::String("filebrowser"), ben::String("tessera-shell"), next_id, false, ben::move(target)});
  } else {
    if (ben::str_starts_with(trimmed, ben::String("cd "))) {
      auto arg = ben::ben_slice(trimmed, static_cast<int64_t>(3LL), static_cast<int64_t>(trimmed.size())).trim();
      auto ndir = tab.cwd;
      if (((arg == ben::String("~")) || arg.empty())) {
        ndir = env__get_env_or(ben::String("HOME"), ben::String("/tmp"));
      } else {
        if (ben::str_starts_with(arg, ben::String("/"))) {
          ndir = ben::move(arg);
        } else {
          ndir = (ben::to_str(tab.cwd) + ben::String("/") + ben::to_str(arg));
        }
      }
      if (fs__path_exists(ndir)) {
        tab.cwd = ndir;
        tab.fb_dir = ndir;
        tab.fb_entries = files_csv__list_directory_entries(ndir, tab.fb_hidden, tab.fb_folders_first);
        tab.git_branch = pty_vt__git_branch_in(ndir);
        tab.title = fs__basename(ndir);
        if (tab.title.empty()) {
          tab.title = ben::String("~");
        }
        tab.vt_lines.push_back(VtLine{(ben::String("> ") + ben::to_str(trimmed)), static_cast<int64_t>(2LL), false, true, ben::String("C")});
      } else {
        tab.vt_lines.push_back(VtLine{(ben::String("cd: no such directory: ") + ben::to_str(ndir)), static_cast<int64_t>(1LL), false, false, ben::String("")});
      }
    } else {
      auto res = jupyter_bensh__shellk_exec(tab.kernel, trimmed, tab.cwd);
      if (((res.new_cwd != tab.cwd) && (!res.new_cwd.empty()))) {
        tab.cwd = res.new_cwd;
        tab.git_branch = pty_vt__git_branch_in(tab.cwd);
      }
      tab.cells.push_back(NotebookCell{next_id, ben::String("code"), trimmed, res.output, ben::String("text"), tab.kernel, next_id, false, tab.cwd});
      tab.vt_lines.push_back(VtLine{(ben::String("> ") + ben::to_str(trimmed)), static_cast<int64_t>(2LL), false, true, ben::String("C")});
      { auto __ben_iter = ben::RsValue::field_or_lines(res.output);
      for (const auto& ln : __ben_iter) {
        tab.vt_lines.push_back(VtLine{ln, static_cast<int64_t>(7LL), false, false, ben::String("")});
      } }
    }
  }
  BEN_TRACE_LINE(152);
  st.tabs.set(st.current_tab, tab);
}

void _open_fb_entry(AppUiState& st, int64_t idx) {
  BEN_TRACE_FN("_open_fb_entry", "src/main.ben", 154);
  BEN_TRACE_LINE(155);
  auto tab = st.tabs[st.current_tab];
  BEN_TRACE_LINE(156);
  if (((idx < static_cast<int64_t>(0LL)) || (idx >= __ben_field_or_len(tab.fb_entries)))) {
    return;
  }
  BEN_TRACE_LINE(158);
  auto ent = tab.fb_entries[idx];
  BEN_TRACE_LINE(159);
  if (ent.is_dir) {
    tab.fb_dir = ent.path;
    tab.fb_entries = files_csv__list_directory_entries(ent.path, tab.fb_hidden, tab.fb_folders_first);
    st.tabs.set(st.current_tab, tab);
    return;
  }
  BEN_TRACE_LINE(164);
  auto low = string__to_ascii_lower(ent.name);
  BEN_TRACE_LINE(165);
  if ((ben::str_ends_with(low, ben::String(".csv")) || ben::str_ends_with(low, ben::String(".tsv")))) {
    tab.csv_data = files_csv__csv_table_load(ent.path, ben::String(""), ben::String(""));
    st.tabs.set(st.current_tab, tab);
    return;
  }
  BEN_TRACE_LINE(169);
  if (ben::str_ends_with(low, ben::String(".ipynb"))) {
    auto loaded = jupyter_bensh__ipynb_load(ent.path);
    if ((__ben_field_or_len(loaded) > static_cast<int64_t>(0LL))) {
      tab.cells = ben::move(loaded);
      tab.view_mode = ben::String("notebook");
    }
    st.tabs.set(st.current_tab, tab);
    return;
  }
  BEN_TRACE_LINE(176);
  auto body = ben::or_else(fs__read_text(ent.path), ben::String(""));
  BEN_TRACE_LINE(177);
  auto lang = files_csv__detect_language(ent.path, body);
  BEN_TRACE_LINE(178);
  tab.open_file_path = ent.path;
  BEN_TRACE_LINE(179);
  tab.open_file_lang = ben::move(lang);
  BEN_TRACE_LINE(180);
  tab.open_file_lines = ben::RsValue::field_or_lines(body);
  BEN_TRACE_LINE(181);
  st.tabs.set(st.current_tab, tab);
}

void _toggle_pref_bool(AppUiState& st, const ben::String& key) {
  BEN_TRACE_FN("_toggle_pref_bool", "src/main.ben", 183);
  BEN_TRACE_LINE(184);
  if ((key == ben::String("restore_sessions"))) {
    st.prefs.restore_sessions = (!st.prefs.restore_sessions);
  } else {
    if ((key == ben::String("local_mode"))) {
      st.prefs.local_mode = (!st.prefs.local_mode);
    } else {
      if ((key == ben::String("copy_on_select"))) {
        st.prefs.copy_on_select = (!st.prefs.copy_on_select);
      } else {
        if ((key == ben::String("input_editor"))) {
          st.prefs.input_editor = (!st.prefs.input_editor);
        } else {
          if ((key == ben::String("editor_prompt"))) {
            st.prefs.editor_prompt = (!st.prefs.editor_prompt);
          } else {
            if ((key == ben::String("always_show_tabs"))) {
              st.prefs.always_show_tabs = (!st.prefs.always_show_tabs);
            } else {
              if ((key == ben::String("tab_close_buttons"))) {
                st.prefs.tab_close_buttons = (!st.prefs.tab_close_buttons);
              } else {
                if ((key == ben::String("show_activity"))) {
                  st.prefs.show_activity = (!st.prefs.show_activity);
                } else {
                  if ((key == ben::String("dim_inactive"))) {
                    st.prefs.dim_inactive = (!st.prefs.dim_inactive);
                  }
                }
              }
            }
          }
        }
      }
    }
  }
  BEN_TRACE_LINE(202);
  (void)(settings__save_settings(st.prefs));
}

bool _handle_action(AppUiState& st, PtySession& pty, int64_t canvas, const ben::String& act) {
  BEN_TRACE_FN("_handle_action", "src/main.ben", 204);
  BEN_TRACE_LINE(205);
  if (act.empty()) {
    return false;
  }
  BEN_TRACE_LINE(207);
  if ((act == ben::String("window:close"))) {
    return true;
  }
  BEN_TRACE_LINE(209);
  if ((act == ben::String("window:minimize"))) {
    ui__window_minimize();
    return false;
  }
  BEN_TRACE_LINE(212);
  if ((act == ben::String("window:maximize"))) {
    ui__window_toggle_maximize();
    return false;
  }
  BEN_TRACE_LINE(215);
  if ((act == ben::String("window:drag"))) {
    ui__window_start_move();
    return false;
  }
  BEN_TRACE_LINE(218);
  if (((act == ben::String("menu:close")) || (act == ben::String("popup:close")))) {
    st.active_menu = ben::String("");
    return false;
  }
  BEN_TRACE_LINE(221);
  if ((act == ben::String("menu:app"))) {
    if ((st.active_menu == ben::String("app"))) {
      st.active_menu = ben::String("");
    } else {
      st.active_menu = ben::String("app");
    }
    return false;
  }
  BEN_TRACE_LINE(227);
  if ((act == ben::String("menu:new_tab"))) {
    if ((st.active_menu == ben::String("new_tab"))) {
      st.active_menu = ben::String("");
    } else {
      st.active_menu = ben::String("new_tab");
    }
    return false;
  }
  BEN_TRACE_LINE(233);
  if ((act == ben::String("menu:prompt_add"))) {
    if ((st.active_menu == ben::String("prompt_add"))) {
      st.active_menu = ben::String("");
    } else {
      st.active_menu = ben::String("prompt_add");
    }
    return false;
  }
  BEN_TRACE_LINE(240);
  st.active_menu = ben::String("");
  BEN_TRACE_LINE(242);
  if (ben::str_starts_with(act, ben::String("tab:select:"))) {
    auto idx = string__parse_i64(ben::ben_slice(act, static_cast<int64_t>(11LL), static_cast<int64_t>(act.size())), static_cast<int64_t>(0LL));
    if (((idx >= static_cast<int64_t>(0LL)) && (idx < __ben_field_or_len(st.tabs)))) {
      st.current_tab = ben::move(idx);
      st.scroll_y = static_cast<int64_t>(0LL);
    }
  } else {
    if (ben::str_starts_with(act, ben::String("tab:close:"))) {
      auto idx = string__parse_i64(ben::ben_slice(act, static_cast<int64_t>(10LL), static_cast<int64_t>(act.size())), static_cast<int64_t>(0LL));
      if ((((__ben_field_or_len(st.tabs) > static_cast<int64_t>(1LL)) && (idx >= static_cast<int64_t>(0LL))) && (idx < __ben_field_or_len(st.tabs)))) {
        ben::Array<TabState> next_tabs;
        int64_t ti = static_cast<int64_t>(0LL);
        while ((ti < __ben_field_or_len(st.tabs))) {
          if ((ti != idx)) {
            next_tabs.push_back(st.tabs[ti]);
          }
          ti += static_cast<int64_t>(1LL);
        }
        st.tabs = ben::move(next_tabs);
        if ((st.current_tab >= __ben_field_or_len(st.tabs))) {
          st.current_tab = (__ben_field_or_len(st.tabs) - static_cast<int64_t>(1LL));
        }
      }
    } else {
      if (((act == ben::String("tab:new:terminal")) || (act == ben::String("tab:new:notebook")))) {
        auto mode = ben::String("terminal");
        auto tname = ben::String("~");
        if ((act == ben::String("tab:new:notebook"))) {
          mode = ben::String("notebook");
          tname = ben::String("Notebook");
        }
        auto cur_cwd = st.tabs[st.current_tab].cwd;
        auto nid = (__ben_field_or_len(st.tabs) + static_cast<int64_t>(1LL));
        st.tabs.push_back(_make_default_tab(nid, tname, mode, cur_cwd, st.prefs.notebook_kernel, false, true));
        st.current_tab = (__ben_field_or_len(st.tabs) - static_cast<int64_t>(1LL));
      } else {
        if ((act == ben::String("pane:toggle_mode"))) {
          auto tab = st.tabs[st.current_tab];
          if ((tab.view_mode == ben::String("notebook"))) {
            tab.view_mode = ben::String("terminal");
          } else {
            tab.view_mode = ben::String("notebook");
            if (tab.cells.empty()) {
              tab.cells = _starter_notebook_cells(tab.cwd);
            }
          }
          st.tabs.set(st.current_tab, tab);
        } else {
          if ((act == ben::String("pane:toggle_split"))) {
            auto tab = st.tabs[st.current_tab];
            if ((tab.split_mode == ben::String("single"))) {
              tab.split_mode = ben::String("horizontal");
            } else {
              tab.split_mode = ben::String("single");
              tab.maximized = false;
            }
            st.tabs.set(st.current_tab, tab);
          } else {
            if ((act == ben::String("pane:maximize"))) {
              auto tab = st.tabs[st.current_tab];
              tab.maximized = (!tab.maximized);
              st.tabs.set(st.current_tab, tab);
            } else {
              if ((act == ben::String("pane:broadcast"))) {
                if ((st.broadcast_mode == ben::String("off"))) {
                  st.broadcast_mode = ben::String("all");
                } else {
                  st.broadcast_mode = ben::String("off");
                }
              } else {
                if ((act == ben::String("fb:up"))) {
                  auto tab = st.tabs[st.current_tab];
                  auto par = fs__parent_dir(tab.fb_dir);
                  if ((!par.empty())) {
                    tab.fb_dir = par;
                    tab.fb_entries = files_csv__list_directory_entries(par, tab.fb_hidden, tab.fb_folders_first);
                    st.tabs.set(st.current_tab, tab);
                  }
                } else {
                  if ((act == ben::String("fb:cd_here"))) {
                    auto tab = st.tabs[st.current_tab];
                    tab.cwd = tab.fb_dir;
                    tab.git_branch = pty_vt__git_branch_in(tab.cwd);
                    st.tabs.set(st.current_tab, tab);
                  } else {
                    if ((act == ben::String("fb:toggle_view"))) {
                      auto tab = st.tabs[st.current_tab];
                      if ((tab.fb_view == ben::String("details"))) {
                        tab.fb_view = ben::String("list");
                      } else {
                        tab.fb_view = ben::String("details");
                      }
                      st.tabs.set(st.current_tab, tab);
                    } else {
                      if ((act == ben::String("fb:toggle_hidden"))) {
                        auto tab = st.tabs[st.current_tab];
                        tab.fb_hidden = (!tab.fb_hidden);
                        tab.fb_entries = files_csv__list_directory_entries(tab.fb_dir, tab.fb_hidden, tab.fb_folders_first);
                        st.tabs.set(st.current_tab, tab);
                      } else {
                        if ((act == ben::String("fb:toggle_folders_first"))) {
                          auto tab = st.tabs[st.current_tab];
                          tab.fb_folders_first = (!tab.fb_folders_first);
                          tab.fb_entries = files_csv__list_directory_entries(tab.fb_dir, tab.fb_hidden, tab.fb_folders_first);
                          st.tabs.set(st.current_tab, tab);
                        } else {
                          if (ben::str_starts_with(act, ben::String("fb:open:"))) {
                            auto idx = string__parse_i64(ben::ben_slice(act, static_cast<int64_t>(8LL), static_cast<int64_t>(act.size())), (-static_cast<int64_t>(1LL)));
                            _open_fb_entry(st, idx);
                          } else {
                            if ((act == ben::String("fileview:close"))) {
                              auto tab = st.tabs[st.current_tab];
                              tab.open_file_path = ben::String("");
                              tab.open_file_lines = {};
                              st.tabs.set(st.current_tab, tab);
                            } else {
                              if ((act == ben::String("csv:close"))) {
                                auto tab = st.tabs[st.current_tab];
                                tab.csv_data = CsvTableData{ben::String(""), {}, {}, static_cast<int64_t>(0LL), ben::String(""), ben::String(""), ben::String("")};
                                st.tabs.set(st.current_tab, tab);
                              } else {
                                if (ben::str_starts_with(act, ben::String("cell:select:"))) {
                                  st.block_select_idx = string__parse_i64(ben::ben_slice(act, static_cast<int64_t>(12LL), static_cast<int64_t>(act.size())), (-static_cast<int64_t>(1LL)));
                                } else {
                                  if (ben::str_starts_with(act, ben::String("cell:run:"))) {
                                    auto cidx = string__parse_i64(ben::ben_slice(act, static_cast<int64_t>(9LL), static_cast<int64_t>(act.size())), (-static_cast<int64_t>(1LL)));
                                    auto tab = st.tabs[st.current_tab];
                                    if (((cidx >= static_cast<int64_t>(0LL)) && (cidx < __ben_field_or_len(tab.cells)))) {
                                      auto cell = tab.cells[cidx];
                                      auto r = jupyter_bensh__shellk_exec(cell.kernel, cell.source, tab.cwd);
                                      cell.output = r.output;
                                      cell.exec_count += static_cast<int64_t>(1LL);
                                      tab.cells.set(cidx, cell);
                                      st.tabs.set(st.current_tab, tab);
                                    }
                                  } else {
                                    if ((act == ben::String("compose:focus"))) {
                                      st.compose_focus = true;
                                      st.assistant_focus = false;
                                      st.find_focus = false;
                                    } else {
                                      if ((act == ben::String("find:focus"))) {
                                        st.find_focus = true;
                                        st.compose_focus = false;
                                        st.assistant_focus = false;
                                      } else {
                                        if ((act == ben::String("compose:submit"))) {
                                          auto txt = st.compose_text;
                                          st.compose_text = ben::String("");
                                          st.compose_completions = {};
                                          _run_command_in_tab(st, txt);
                                        } else {
                                          if (ben::str_starts_with(act, ben::String("compose:complete:"))) {
                                            auto cidx = string__parse_i64(ben::ben_slice(act, static_cast<int64_t>(17LL), static_cast<int64_t>(act.size())), (-static_cast<int64_t>(1LL)));
                                            if (((cidx >= static_cast<int64_t>(0LL)) && (cidx < __ben_field_or_len(st.compose_completions)))) {
                                              st.compose_text = st.compose_completions[cidx];
                                              st.compose_focus = true;
                                            }
                                          } else {
                                            if (((act == ben::String("find:toggle")) || (act == ben::String("find:close")))) {
                                              st.find_open = (!st.find_open);
                                              st.find_focus = st.find_open;
                                              st.compose_focus = (!st.find_open);
                                              if (st.find_open) {
                                                st.find_hits = pty_vt__vt_find_lines(st.tabs[st.current_tab].vt_lines, st.find_query, st.find_regex);
                                              }
                                            } else {
                                              if ((act == ben::String("find:regex"))) {
                                                st.find_regex = (!st.find_regex);
                                                st.find_hits = pty_vt__vt_find_lines(st.tabs[st.current_tab].vt_lines, st.find_query, st.find_regex);
                                              } else {
                                                if ((act == ben::String("modal:kernels"))) {
                                                  st.kernels_open = true;
                                                } else {
                                                  if ((act == ben::String("modal:close"))) {
                                                    st.kernels_open = false;
                                                  } else {
                                                    if (ben::str_starts_with(act, ben::String("kernel:pick:"))) {
                                                      auto kname = ben::ben_slice(act, static_cast<int64_t>(12LL), static_cast<int64_t>(act.size()));
                                                      auto tab = st.tabs[st.current_tab];
                                                      tab.kernel = ben::move(kname);
                                                      st.tabs.set(st.current_tab, tab);
                                                      st.kernels_open = false;
                                                    } else {
                                                      if ((act == ben::String("nb:save_ipynb"))) {
                                                        auto tab = st.tabs[st.current_tab];
                                                        (void)(jupyter_bensh__ipynb_save((ben::to_str(tab.cwd) + ben::String("/tessera_notebook.ipynb")), tab.cells));
                                                        st.kernels_open = false;
                                                      } else {
                                                        if ((act == ben::String("nb:add_code"))) {
                                                          auto tab = st.tabs[st.current_tab];
                                                          auto nid = (__ben_field_or_len(tab.cells) + static_cast<int64_t>(1LL));
                                                          tab.cells.push_back(NotebookCell{nid, ben::String("code"), (ben::String("print \"cell ") + ben::to_str(nid) + ben::String("\"")), (ben::String("cell ") + ben::to_str(nid)), ben::String("text"), tab.kernel, nid, false, tab.cwd});
                                                          st.tabs.set(st.current_tab, tab);
                                                        } else {
                                                          if ((act == ben::String("nb:add_md"))) {
                                                            auto tab = st.tabs[st.current_tab];
                                                            auto nid = (__ben_field_or_len(tab.cells) + static_cast<int64_t>(1LL));
                                                            tab.cells.push_back(NotebookCell{ben::move(nid), ben::String("markdown"), ben::String("## Notes\nInteractive **Tessera** markdown & RichViewer cell."), ben::String(""), ben::String("markdown"), ben::String("markdown"), static_cast<int64_t>(0LL), false, tab.cwd});
                                                            st.tabs.set(st.current_tab, tab);
                                                          } else {
                                                            if ((act == ben::String("nb:run_all"))) {
                                                              auto tab = st.tabs[st.current_tab];
                                                              int64_t ci = static_cast<int64_t>(0LL);
                                                              while ((ci < __ben_field_or_len(tab.cells))) {
                                                                auto c = tab.cells[ci];
                                                                if (((c.kind == ben::String("code")) && (c.output_kind != ben::String("filebrowser")))) {
                                                                  auto r = jupyter_bensh__shellk_exec(c.kernel, c.source, tab.cwd);
                                                                  c.output = r.output;
                                                                  c.exec_count += static_cast<int64_t>(1LL);
                                                                  tab.cells.set(ci, c);
                                                                }
                                                                ci += static_cast<int64_t>(1LL);
                                                              }
                                                              st.tabs.set(st.current_tab, tab);
                                                            } else {
                                                              if ((act == ben::String("prompt:dir"))) {
                                                                _run_command_in_tab(st, ben::String("ls"));
                                                              } else {
                                                                if ((act == ben::String("prompt:git"))) {
                                                                  _run_command_in_tab(st, ben::String("git status -sb"));
                                                                } else {
                                                                  if ((act == ben::String("prompt:host"))) {
                                                                    _run_command_in_tab(st, ben::String("uname -a"));
                                                                  } else {
                                                                    if ((act == ben::String("prompt:collapse"))) {
                                                                      st.prompt_collapsed = (!st.prompt_collapsed);
                                                                    } else {
                                                                      if ((act == ben::String("assistant:toggle"))) {
                                                                        st.assistant_open = (!st.assistant_open);
                                                                        if (st.assistant_open) {
                                                                          st.assistant_focus = true;
                                                                          st.compose_focus = false;
                                                                          st.find_focus = false;
                                                                        }
                                                                      } else {
                                                                        if ((act == ben::String("assistant:focus"))) {
                                                                          st.assistant_focus = true;
                                                                          st.compose_focus = false;
                                                                          st.find_focus = false;
                                                                        } else {
                                                                          if ((act == ben::String("assistant:send"))) {
                                                                            auto q = st.assistant_input.trim();
                                                                            if ((!q.empty())) {
                                                                              st.assistant_msgs.push_back(ChatMsg{ben::String("user"), q});
                                                                              auto ans = ai_rec__ai_chat_ask(ben::String("ollama"), st.prefs.ai.assistant_model, q);
                                                                              st.assistant_msgs.push_back(ChatMsg{ben::String("assistant"), ben::move(ans)});
                                                                              st.assistant_input = ben::String("");
                                                                            }
                                                                          } else {
                                                                            if ((act == ben::String("prefs:open"))) {
                                                                              auto tab = st.tabs[st.current_tab];
                                                                              tab.page = ben::String("prefs");
                                                                              tab.title = ben::String("Preferences");
                                                                              st.tabs.set(st.current_tab, tab);
                                                                            } else {
                                                                              if ((act == ben::String("prefs:open_prompt"))) {
                                                                                auto tab = st.tabs[st.current_tab];
                                                                                tab.page = ben::String("prefs");
                                                                                tab.title = ben::String("Preferences");
                                                                                st.prefs_page = ben::String("prompt");
                                                                                st.tabs.set(st.current_tab, tab);
                                                                              } else {
                                                                                if (((act == ben::String("prefs:close")) || (act == ben::String("guide:close")))) {
                                                                                  auto tab = st.tabs[st.current_tab];
                                                                                  tab.page = ben::String("");
                                                                                  tab.title = fs__basename(tab.cwd);
                                                                                  if (tab.title.empty()) {
                                                                                    tab.title = ben::String("~");
                                                                                  }
                                                                                  st.tabs.set(st.current_tab, tab);
                                                                                } else {
                                                                                  if ((act == ben::String("guide:open"))) {
                                                                                    auto tab = st.tabs[st.current_tab];
                                                                                    tab.page = ben::String("guide");
                                                                                    tab.title = ben::String("Guide");
                                                                                    st.tabs.set(st.current_tab, tab);
                                                                                  } else {
                                                                                    if ((act == ben::String("guide:export_html"))) {
                                                                                      (void)(fs__write_text(ben::String("/tmp/tessera_bensh_guide.html"), ai_rec__guides_page_html(ben::String("bensh"))));
                                                                                    } else {
                                                                                      if (ben::str_starts_with(act, ben::String("prefs:page:"))) {
                                                                                        st.prefs_page = ben::ben_slice(act, static_cast<int64_t>(11LL), static_cast<int64_t>(act.size()));
                                                                                      } else {
                                                                                        if (ben::str_starts_with(act, ben::String("prefs:toggle:"))) {
                                                                                          _toggle_pref_bool(st, ben::ben_slice(act, static_cast<int64_t>(13LL), static_cast<int64_t>(act.size())));
                                                                                        } else {
                                                                                          if (ben::str_starts_with(act, ben::String("prefs:tfilter:"))) {
                                                                                            st.theme_filter = ben::ben_slice(act, static_cast<int64_t>(14LL), static_cast<int64_t>(act.size()));
                                                                                            st.theme_page = static_cast<int64_t>(0LL);
                                                                                          } else {
                                                                                            if ((act == ben::String("prefs:tpage:prev"))) {
                                                                                              if ((st.theme_page > static_cast<int64_t>(0LL))) {
                                                                                                st.theme_page -= static_cast<int64_t>(1LL);
                                                                                              }
                                                                                            } else {
                                                                                              if ((act == ben::String("prefs:tpage:next"))) {
                                                                                                st.theme_page += static_cast<int64_t>(1LL);
                                                                                              } else {
                                                                                                if (ben::str_starts_with(act, ben::String("prefs:set_theme:"))) {
                                                                                                  auto tname = ben::ben_slice(act, static_cast<int64_t>(16LL), static_cast<int64_t>(act.size()));
                                                                                                  st.active_theme = settings__find_theme(st.themes, tname);
                                                                                                  auto prof = ben::get_idx<0>(st.prefs.profiles);
                                                                                                  prof.theme = st.active_theme.name;
                                                                                                  st.prefs.profiles.set(static_cast<int64_t>(0LL), prof);
                                                                                                  (void)(settings__save_settings(st.prefs));
                                                                                                } else {
                                                                                                  if ((act == ben::String("prefs:toggle_cursor_blink"))) {
                                                                                                    auto prof = ben::get_idx<0>(st.prefs.profiles);
                                                                                                    prof.cursor_blink = (!prof.cursor_blink);
                                                                                                    st.prefs.profiles.set(static_cast<int64_t>(0LL), prof);
                                                                                                    (void)(settings__save_settings(st.prefs));
                                                                                                  } else {
                                                                                                    if ((act == ben::String("prefs:toggle_show_marks"))) {
                                                                                                      auto prof = ben::get_idx<0>(st.prefs.profiles);
                                                                                                      prof.show_marks = (!prof.show_marks);
                                                                                                      st.prefs.profiles.set(static_cast<int64_t>(0LL), prof);
                                                                                                      (void)(settings__save_settings(st.prefs));
                                                                                                    } else {
                                                                                                      if ((act == ben::String("prefs:cycle_prompt_engine"))) {
                                                                                                        if ((st.prefs.prompt_engine == ben::String("auto"))) {
                                                                                                          st.prefs.prompt_engine = ben::String("starship");
                                                                                                        } else {
                                                                                                          if ((st.prefs.prompt_engine == ben::String("starship"))) {
                                                                                                            st.prefs.prompt_engine = ben::String("builtin");
                                                                                                          } else {
                                                                                                            st.prefs.prompt_engine = ben::String("auto");
                                                                                                          }
                                                                                                        }
                                                                                                        (void)(settings__save_settings(st.prefs));
                                                                                                      } else {
                                                                                                        if ((act == ben::String("prefs:toggle_ai_inline"))) {
                                                                                                          st.prefs.ai.inline_enabled = (!st.prefs.ai.inline_enabled);
                                                                                                          (void)(settings__save_settings(st.prefs));
                                                                                                        } else {
                                                                                                          if ((act == ben::String("prefs:toggle_ai_check"))) {
                                                                                                            st.prefs.ai.check_enabled = (!st.prefs.ai.check_enabled);
                                                                                                            (void)(settings__save_settings(st.prefs));
                                                                                                          } else {
                                                                                                            if ((act == ben::String("rec:asciicast"))) {
                                                                                                              ben::Array<ben::String> lines;
                                                                                                              { auto __ben_iter = st.tabs[st.current_tab].vt_lines;
                                                                                                              for (const auto& vl : __ben_iter) {
                                                                                                                lines.push_back(vl.text);
                                                                                                              } }
                                                                                                              (void)(ai_rec__asciicast_write((ben::to_str(st.tabs[st.current_tab].cwd) + ben::String("/tessera_session.cast")), static_cast<int64_t>(100LL), static_cast<int64_t>(30LL), lines));
                                                                                                            } else {
                                                                                                              if ((act == ben::String("rec:snapshot"))) {
                                                                                                                (void)(ai_rec__snapshot_canvas(canvas, ben::String("/tmp/tessera_snapshot.ppm")));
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
  BEN_TRACE_LINE(511);
  return false;
}

ben::Array<ben::String> _surface_registry_check() {
  BEN_TRACE_FN("_surface_registry_check", "src/main.ben", 521);
  BEN_TRACE_LINE(522);
  return ben::make_arr_or_tup(ben::String("PaneSplit"), ben::String("TabButtonX"), ben::String("broadcastMode"), ben::String("maximize"), ben::String("TerminalPane"), ben::String("FindBar"), ben::String("BlockSelect"), ben::String("scrollback"), ben::String("ComposeBox"), ben::String("PromptBar"), ben::String("StarshipLine"), ben::String("NotebookView"), ben::String("RichViewer"), ben::String("kernels"), ben::String("FileBrowser"), ben::String("FileView"), ben::String("CsvTable"), ben::String("Preferences"), ben::String("AppMenu"), ben::String("AssistantPanel"), ben::String("GuidePage"), ben::String("ghostty"), ben::String("portable_pty"), ben::String("shell_integration"), ben::String("tesserad"), ben::String("unix_socket"), ben::String("ssh_connect"), ben::String("zmtp"), ben::String("ipynb"), ben::String("shellk"), ben::String("bensh"), ben::String("nix_index"), ben::String("carapace"), ben::String("settings.json"), ben::String("itermcolors"), ben::String("keymap"), ben::String("tree_sitter"), ben::String("detect"), ben::String("sqlite"), ben::String("ollama"), ben::String("asciicast"), ben::String("snapshot"));
}

int64_t _vt_self_test() {
  BEN_TRACE_FN("_vt_self_test", "src/main.ben", 538);
  BEN_TRACE_LINE(539);
  auto esc = ben::str_from_byte(static_cast<int64_t>(27LL));
  BEN_TRACE_LINE(540);
  auto bel = ben::str_from_byte(static_cast<int64_t>(7LL));
  BEN_TRACE_LINE(541);
  auto st = (ben::to_str(esc) + ben::String("\\"));
  BEN_TRACE_LINE(542);
  auto vt = vt_engine__vt_new(static_cast<int64_t>(20LL), static_cast<int64_t>(6LL));
  BEN_TRACE_LINE(544);
  vt_engine__vt_feed(vt, (ben::to_str(esc) + ben::String("[1;3;4:3;38;2;255;128;64;48;2;10;20;30;58;2;255;0;0mHi") + ben::to_str(esc) + ben::String("[0m")));
  BEN_TRACE_LINE(545);
  auto c0 = ben::get_idx<0>(ben::get_idx<0>(vt.grid).cells);
  BEN_TRACE_LINE(546);
  if ((((((((((c0.ch != ben::String("H")) || (!c0.bold)) || (!c0.italic)) || (c0.underline != static_cast<int64_t>(3LL))) || (c0.fg.kind != static_cast<int64_t>(2LL))) || (c0.fg.r != static_cast<int64_t>(255LL))) || (c0.fg.g != static_cast<int64_t>(128LL))) || (c0.bg.b != static_cast<int64_t>(30LL))) || (c0.ul.r != static_cast<int64_t>(255LL)))) {
    ben::print(ben::String("FAIL: sgr truecolor/undercurl"));
    return static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(550);
  vt_engine__vt_feed(vt, (ben::to_str(esc) + ben::String("]0;Tessera VT") + ben::to_str(bel) + ben::to_str(esc) + ben::String("]7;file://host/home/ben/src") + ben::to_str(bel) + ben::to_str(esc) + ben::String("]8;;https://ghostty.org") + ben::to_str(bel) + ben::String("Link") + ben::to_str(esc) + ben::String("]8;;") + ben::to_str(bel) + ben::to_str(esc) + ben::String("]52;c;aGVsbG8=") + ben::to_str(bel) + ben::to_str(esc) + ben::String("]133;A") + ben::to_str(bel) + ben::to_str(esc) + ben::String("]133;B") + ben::to_str(bel) + ben::to_str(esc) + ben::String("]133;C") + ben::to_str(bel) + ben::to_str(esc) + ben::String("]133;D;0") + ben::to_str(bel)));
  BEN_TRACE_LINE(551);
  if (((((((vt.title != ben::String("Tessera VT")) || (vt.cwd != ben::String("/home/ben/src"))) || (vt.clipboard_b64 != ben::String("aGVsbG8="))) || (__ben_field_or_len(vt.hyperlinks) < static_cast<int64_t>(2LL))) || (ben::get_idx<1>(vt.hyperlinks) != ben::String("https://ghostty.org"))) || (__ben_field_or_len(vt.blocks) != static_cast<int64_t>(1LL)))) {
    ben::print(ben::String("FAIL: osc 0/7/8/52/133"));
    return static_cast<int64_t>(2LL);
  }
  BEN_TRACE_LINE(555);
  vt_engine__vt_feed(vt, (ben::to_str(esc) + ben::String("[?1049hALT") + ben::to_str(esc) + ben::String("[?1049l")));
  BEN_TRACE_LINE(556);
  if ((vt.in_alt_screen || (vt_engine__vt_row_text(vt, static_cast<int64_t>(0LL)) != ben::String("HiLink")))) {
    ben::print(ben::String("FAIL: alt screen"));
    return static_cast<int64_t>(3LL);
  }
  BEN_TRACE_LINE(560);
  vt_engine__vt_feed(vt, (ben::to_str(esc) + ben::String("[?2026h") + ben::to_str(esc) + ben::String("[?2004h") + ben::to_str(esc) + ben::String("[?1000;1006h")));
  BEN_TRACE_LINE(561);
  if (((((!vt.sync_output) || (!vt.bracketed_paste)) || (vt.mouse_mode != static_cast<int64_t>(1000LL))) || (!vt.mouse_sgr))) {
    ben::print(ben::String("FAIL: dec modes 2026/2004/1000/1006"));
    return static_cast<int64_t>(4LL);
  }
  BEN_TRACE_LINE(564);
  if (((vt_engine__vt_encode_paste(vt, ben::String("abc")) != (ben::to_str(esc) + ben::String("[200~abc") + ben::to_str(esc) + ben::String("[201~"))) || (vt_engine__vt_encode_mouse(vt, static_cast<int64_t>(0LL), static_cast<int64_t>(4LL), static_cast<int64_t>(2LL), true) != (ben::to_str(esc) + ben::String("[<0;5;3M"))))) {
    ben::print(ben::String("FAIL: paste/mouse encode"));
    return static_cast<int64_t>(5LL);
  }
  BEN_TRACE_LINE(568);
  vt_engine__vt_feed(vt, (ben::to_str(esc) + ben::String("[>1u") + ben::to_str(esc) + ben::String("[?u")));
  BEN_TRACE_LINE(569);
  if (((vt_engine__vt_encode_key(vt, ben::String("Enter"), static_cast<int64_t>(2LL)) != (ben::to_str(esc) + ben::String("[13;3u"))) || (__ben_field_or_len(vt.replies) == static_cast<int64_t>(0LL)))) {
    ben::print(ben::String("FAIL: kitty keyboard"));
    return static_cast<int64_t>(6LL);
  }
  BEN_TRACE_LINE(572);
  vt_engine__vt_feed(vt, (ben::to_str(esc) + ben::String("[<1u")));
  BEN_TRACE_LINE(574);
  vt_engine__vt_feed(vt, (ben::to_str(esc) + ben::String("_Ga=T,i=42,s=100,v=50;AAAA") + ben::to_str(st) + ben::to_str(esc) + ben::String("Pq#0;2;0;0;0") + ben::to_str(st)));
  BEN_TRACE_LINE(575);
  if ((((__ben_field_or_len(vt.images) != static_cast<int64_t>(2LL)) || (ben::get_idx<0>(vt.images).protocol != ben::String("kitty"))) || (ben::get_idx<1>(vt.images).protocol != ben::String("sixel")))) {
    ben::print(ben::String("FAIL: kitty gfx / sixel"));
    return static_cast<int64_t>(7LL);
  }
  BEN_TRACE_LINE(579);
  auto vt2 = vt_engine__vt_new(static_cast<int64_t>(6LL), static_cast<int64_t>(4LL));
  BEN_TRACE_LINE(580);
  vt_engine__vt_feed(vt2, ben::String("abcdefghij"));
  BEN_TRACE_LINE(581);
  vt_engine__vt_resize(vt2, static_cast<int64_t>(12LL), static_cast<int64_t>(4LL));
  BEN_TRACE_LINE(582);
  if ((vt_engine__vt_row_text(vt2, static_cast<int64_t>(0LL)) != ben::String("abcdefghij"))) {
    ben::print((ben::String("FAIL: reflow got '") + ben::to_str(vt_engine__vt_row_text(vt2, static_cast<int64_t>(0LL))) + ben::String("'")));
    return static_cast<int64_t>(8LL);
  }
  BEN_TRACE_LINE(585);
  ben::print(ben::String("PASS: Ghostty-parity VT engine (SGR truecolor/undercurl, OSC 0/7/8/52/133, alt-screen, mode 2026/2004/1006, Kitty kbd+gfx, Sixel, reflow)"));
  BEN_TRACE_LINE(586);
  return static_cast<int64_t>(0LL);
}

void _print_cli_help() {
  BEN_TRACE_FN("_print_cli_help", "src/main.ben", 588);
  BEN_TRACE_LINE(589);
  ben::print(ben::String("Tessera — Pure-BenLang Terminal & Notebook (tessera-ben 0.4.3)"));
  BEN_TRACE_LINE(590);
  ben::print(ben::String("Usage:"));
  BEN_TRACE_LINE(591);
  ben::print(ben::String("  tessera [OPTIONS] [FILE.ipynb]"));
  BEN_TRACE_LINE(592);
  ben::print(ben::String("  tessera daemon [serve|start|version|connect HOST|--socket PATH]"));
  BEN_TRACE_LINE(593);
  ben::print(ben::String("  tessera tesserad [serve|start|version|connect HOST|--socket PATH]"));
  BEN_TRACE_LINE(594);
  ben::print(ben::String("  tessera command-not-found [--pick|--forget] <command>"));
  BEN_TRACE_LINE(595);
  ben::print(ben::String("  tessera bensh [--check|--py|--repl] [SCRIPT.tsh]"));
  BEN_TRACE_LINE(596);
  ben::print(ben::String("  tessera --guide-html bensh|bensh-advanced OUT.html"));
  BEN_TRACE_LINE(597);
  ben::print(ben::String("  tessera version"));
  BEN_TRACE_LINE(598);
  ben::print(ben::String("Options:"));
  BEN_TRACE_LINE(599);
  ben::print(ben::String("  --new-window              Do not restore previous session"));
  BEN_TRACE_LINE(600);
  ben::print(ben::String("  --local                   Run without daemon"));
  BEN_TRACE_LINE(601);
  ben::print(ben::String("  --admin                   Use admin daemon socket"));
  BEN_TRACE_LINE(602);
  ben::print(ben::String("  --working-directory DIR   Start in directory DIR"));
  BEN_TRACE_LINE(603);
  ben::print(ben::String("  --prefs PAGE              Open Preferences on PAGE"));
  BEN_TRACE_LINE(604);
  ben::print(ben::String("  --find QUERY              Open FindBar with QUERY"));
  BEN_TRACE_LINE(605);
  ben::print(ben::String("  --screenshot PATH         Save offscreen PNG/PPM screenshot"));
  BEN_TRACE_LINE(606);
  ben::print(ben::String("  --hold                    Keep tab open after -e exits"));
  BEN_TRACE_LINE(607);
  ben::print(ben::String("  -e CMD                    Execute command CMD"));
}

int64_t run_app() {
  BEN_TRACE_FN("run_app", "src/main.ben", 609);
  BEN_TRACE_LINE(610);
  auto raw_args = ben::cli_args();
  BEN_TRACE_LINE(611);
  ben::Array<ben::String> args;
  BEN_TRACE_LINE(612);
  if ((__ben_field_or_len(raw_args) > static_cast<int64_t>(1LL))) {
    args = ben::ben_slice(raw_args, static_cast<int64_t>(1LL), static_cast<int64_t>(raw_args.size()));
  }
  BEN_TRACE_LINE(614);
  if ((__ben_field_or_len(args) >= static_cast<int64_t>(1LL))) {
    auto cmd0 = ben::get_idx<0>(args);
    if ((((cmd0 == ben::String("--help")) || (cmd0 == ben::String("-h"))) || (cmd0 == ben::String("help")))) {
      _print_cli_help();
      return static_cast<int64_t>(0LL);
    }
    if ((((cmd0 == ben::String("version")) || (cmd0 == ben::String("--version"))) || (cmd0 == ben::String("-V")))) {
      ben::print(ben::String("tessera-ben 0.4.3 (pure-BenLang)"));
      return static_cast<int64_t>(0LL);
    }
    if ((cmd0 == ben::String("vt-self-test"))) {
      return _vt_self_test();
    }
    if (((cmd0 == ben::String("daemon")) || (cmd0 == ben::String("tesserad")))) {
      return daemon__daemon_cli(ben::ben_slice(args, static_cast<int64_t>(1LL), static_cast<int64_t>(args.size())));
    }
    if ((cmd0 == ben::String("command-not-found"))) {
      return jupyter_bensh__nix_command_not_found_cli(ben::ben_slice(args, static_cast<int64_t>(1LL), static_cast<int64_t>(args.size())));
    }
    if ((cmd0 == ben::String("bensh"))) {
      auto bargs = ben::ben_slice(args, static_cast<int64_t>(1LL), static_cast<int64_t>(args.size()));
      { auto __ben_iter = bargs;
      for (const auto& ba : __ben_iter) {
        if ((ba == ben::String("--repl"))) {
          return jupyter_bensh__bensh_repl();
        }
      } }
      return jupyter_bensh__bensh_cli(bargs);
    }
    if ((cmd0 == ben::String("--guide-html"))) {
      if ((__ben_field_or_len(args) < static_cast<int64_t>(3LL))) {
        ben::print(ben::String("usage: tessera --guide-html bensh|bensh-advanced OUT.html"));
        return static_cast<int64_t>(2LL);
      }
      auto html = ai_rec__guides_page_html(ben::get_idx<1>(args));
      auto wr = fs__write_text(ben::get_idx<2>(args), html);
      if ((!static_cast<bool>(wr))) {
        ben::print(ben::String("tessera --guide-html: write failed"));
        return static_cast<int64_t>(1LL);
      }
      return static_cast<int64_t>(0LL);
    }
  }
  BEN_TRACE_LINE(648);
  auto exec_cmd = ben::String("");
  BEN_TRACE_LINE(649);
  auto work_dir = env__get_env_or(ben::String("PWD"), env__get_env_or(ben::String("HOME"), ben::String("/tmp")));
  BEN_TRACE_LINE(650);
  auto hold_tab = false;
  BEN_TRACE_LINE(651);
  auto open_prefs = ben::String("");
  BEN_TRACE_LINE(652);
  auto open_find = ben::String("");
  BEN_TRACE_LINE(653);
  auto open_ipynb = ben::String("");
  BEN_TRACE_LINE(654);
  auto shot_flag = ben::String("");
  BEN_TRACE_LINE(655);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(656);
  while ((i < __ben_field_or_len(args))) {
    auto a = args[i];
    if ((a == ben::String("--new-window"))) {
      env__set_env(ben::String("TESSERA_NO_RESTORE"), ben::String("1"));
    } else {
      if ((a == ben::String("--local"))) {
        env__set_env(ben::String("TESSERA_LOCAL"), ben::String("1"));
      } else {
        if ((a == ben::String("--admin"))) {
          env__set_env(ben::String("TESSERA_ADMIN"), ben::String("1"));
        } else {
          if (((a == ben::String("--hold")) || (a == ben::String("-H")))) {
            hold_tab = true;
          } else {
            if (((a == ben::String("--screenshot")) && ((i + static_cast<int64_t>(1LL)) < __ben_field_or_len(args)))) {
              shot_flag = args[(i + static_cast<int64_t>(1LL))];
              env__set_env(ben::String("BENUI_SCREENSHOT"), shot_flag);
              i += static_cast<int64_t>(1LL);
            } else {
              if (((a == ben::String("--prefs")) && ((i + static_cast<int64_t>(1LL)) < __ben_field_or_len(args)))) {
                open_prefs = args[(i + static_cast<int64_t>(1LL))];
                i += static_cast<int64_t>(1LL);
              } else {
                if (((a == ben::String("--find")) && ((i + static_cast<int64_t>(1LL)) < __ben_field_or_len(args)))) {
                  open_find = args[(i + static_cast<int64_t>(1LL))];
                  i += static_cast<int64_t>(1LL);
                } else {
                  if (((a == ben::String("--tab")) && ((i + static_cast<int64_t>(1LL)) < __ben_field_or_len(args)))) {
                    env__set_env(ben::String("TESSERA_TAB_FILE"), args[(i + static_cast<int64_t>(1LL))]);
                    i += static_cast<int64_t>(1LL);
                  } else {
                    if (((((a == ben::String("--working-directory")) || (a == ben::String("--workdir"))) || (a == ben::String("-d"))) && ((i + static_cast<int64_t>(1LL)) < __ben_field_or_len(args)))) {
                      work_dir = args[(i + static_cast<int64_t>(1LL))];
                      i += static_cast<int64_t>(1LL);
                    } else {
                      if (ben::str_starts_with(a, ben::String("--working-directory="))) {
                        work_dir = ben::ben_slice(a, static_cast<int64_t>(20LL), static_cast<int64_t>(a.size()));
                      } else {
                        if (((((a == ben::String("-e")) || (a == ben::String("--"))) || (a == ben::String("-x"))) || (a == ben::String("--execute")))) {
                          if (((i + static_cast<int64_t>(1LL)) < __ben_field_or_len(args))) {
                            exec_cmd = ben::str_join(ben::ben_slice(args, (i + static_cast<int64_t>(1LL)), static_cast<int64_t>(args.size())), ben::String(" "));
                          }
                          break;
                        } else {
                          if (ben::str_ends_with(string__to_ascii_lower(a), ben::String(".ipynb"))) {
                            open_ipynb = a;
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
  BEN_TRACE_LINE(692);
  (void)(_surface_registry_check());
  BEN_TRACE_LINE(694);
  auto prefs = settings__load_settings();
  BEN_TRACE_LINE(695);
  auto themes = settings__load_all_themes();
  BEN_TRACE_LINE(696);
  auto active_theme = settings__find_theme(themes, ben::get_idx<0>(prefs.profiles).theme);
  BEN_TRACE_LINE(698);
  auto tab_title = fs__basename(work_dir);
  BEN_TRACE_LINE(699);
  if ((tab_title.empty() || (work_dir == env__get_env_or(ben::String("HOME"), ben::String(""))))) {
    tab_title = ben::String("~");
  }
  BEN_TRACE_LINE(701);
  auto tab0 = _make_default_tab(static_cast<int64_t>(1LL), tab_title, ben::String("terminal"), work_dir, prefs.notebook_kernel, false, true);
  BEN_TRACE_LINE(702);
  if ((!open_ipynb.empty())) {
    auto nb_cells = jupyter_bensh__ipynb_load(open_ipynb);
    if ((__ben_field_or_len(nb_cells) > static_cast<int64_t>(0LL))) {
      tab0.cells = ben::move(nb_cells);
      tab0.view_mode = ben::String("notebook");
      tab0.title = fs__basename(open_ipynb);
    }
  }
  BEN_TRACE_LINE(708);
  if ((!open_prefs.empty())) {
    tab0.page = ben::String("prefs");
    tab0.title = ben::String("Preferences");
  }
  BEN_TRACE_LINE(712);
  auto pref_page = ben::String("general");
  BEN_TRACE_LINE(713);
  if ((!open_prefs.empty())) {
    pref_page = ben::move(open_prefs);
  }
  BEN_TRACE_LINE(716);
  auto st = AppUiState{[&]() { auto _v0 = ben::move(tab0); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }(), static_cast<int64_t>(0LL), prefs, ben::move(themes), ben::move(active_theme), ben::String("all"), ben::String(""), static_cast<int64_t>(0LL), ben::move(pref_page), ben::String(""), false, ben::String(""), false, [&]() { auto _v0 = ChatMsg{ben::String("assistant"), ben::String("Ask me about commands, shell errors, or bensh scripts.")}; ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }(), (!open_find.empty()), (!open_find.empty()), open_find, false, {}, false, false, ben::String(""), open_find.empty(), {}, ben::String("off"), (-static_cast<int64_t>(1LL)), static_cast<int64_t>(0LL), ben::String(""), ben::String(""), _init_user_host()};
  BEN_TRACE_LINE(751);
  if ((!exec_cmd.empty())) {
    _run_command_in_tab(st, exec_cmd);
    if ((ui__ui_shot_path().empty() && env__get_env_or(ben::String("WAYLAND_DISPLAY"), ben::String("")).empty())) {
      { auto __ben_iter = ben::get_idx<0>(st.tabs).cells;
      for (const auto& c : __ben_iter) {
        if ((!c.output.empty())) {
          ben::print(c.output);
        }
      } }
      return static_cast<int64_t>(0LL);
    }
  }
  BEN_TRACE_LINE(759);
  if ((!ui__window_open_app(ben::String("Tessera"), ben::String("tessera"), true))) {
    ben::print(ben::String("tessera-ben: ready"));
    return static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(763);
  int64_t win_w = static_cast<int64_t>(1100LL);
  BEN_TRACE_LINE(764);
  int64_t win_h = static_cast<int64_t>(720LL);
  BEN_TRACE_LINE(765);
  auto init_w = ui__window_width();
  BEN_TRACE_LINE(766);
  auto init_h = ui__window_height();
  BEN_TRACE_LINE(767);
  if (((init_w >= static_cast<int64_t>(480LL)) && (init_h >= static_cast<int64_t>(360LL)))) {
    win_w = ben::move(init_w);
    win_h = ben::move(init_h);
  }
  BEN_TRACE_LINE(772);
  auto pty = PtySession{ben::String("headless"), (-static_cast<int64_t>(1LL)), (-static_cast<int64_t>(1LL)), static_cast<int64_t>(100LL), static_cast<int64_t>(30LL), work_dir, ben::get_idx<0>(prefs.profiles).command, false, static_cast<int64_t>(0LL), pty_vt__ghostty_vt_probe(), {}, ben::String(""), static_cast<int64_t>(7LL), ben::String(""), {}};
  BEN_TRACE_LINE(777);
  if (ui__ui_shot_path().empty()) {
    pty = pty_vt__portable_pty_spawn(ben::get_idx<0>(prefs.profiles).command, work_dir, static_cast<int64_t>(100LL), static_cast<int64_t>(30LL));
  }
  BEN_TRACE_LINE(780);
  auto canvas = ui__canvas_new(win_w, win_h);
  BEN_TRACE_LINE(781);
  auto quit = false;
  BEN_TRACE_LINE(782);
  while ((!quit)) {
    if ((pty.master_fd >= static_cast<int64_t>(0LL))) {
      if (pty_vt__pty_poll_read(pty)) {
        auto t0 = st.tabs[st.current_tab];
        t0.vt_lines = pty.scrollback;
        st.tabs.set(st.current_tab, t0);
      }
    }
    auto tree = ui_views__build_app_tree(st, win_w, win_h);
    st.scroll_y = ui__ui_scroll_value(tree);
    ui__render_tree_hovered(canvas, tree, st.hovered_action);
    (void)(ui__window_present(canvas));
    auto ev = ui__window_wait_event_timeout(static_cast<int64_t>(120LL));
    if ((ev < static_cast<int64_t>(0LL))) {
      quit = true;
    } else {
      if ((ev == static_cast<int64_t>(1LL))) {
        auto act = ui__hit_test(tree, ui__mouse_x(), ui__mouse_y());
        if (_handle_action(st, pty, canvas, act)) {
          quit = true;
        }
      } else {
        if ((ev == static_cast<int64_t>(2LL))) {
          auto nw = ui__window_width();
          auto nh = ui__window_height();
          if (((nw >= static_cast<int64_t>(480LL)) && (nh >= static_cast<int64_t>(360LL)))) {
            win_w = nw;
            win_h = nh;
            ui__canvas_resize(canvas, win_w, win_h);
          }
        } else {
          if ((ev == static_cast<int64_t>(3LL))) {
            st.scroll_y = (st.scroll_y + ui__ui_scroll_dy());
            if ((st.scroll_y < static_cast<int64_t>(0LL))) {
              st.scroll_y = static_cast<int64_t>(0LL);
            }
          } else {
            if ((ev == static_cast<int64_t>(4LL))) {
              auto kc = ui__key_code();
              auto ch = ui__key_char();
              if ((kc == static_cast<int64_t>(1LL))) {
                st.active_menu = ben::String("");
                st.kernels_open = false;
                st.find_open = false;
              } else {
                if ((kc == static_cast<int64_t>(15LL))) {
                  if (st.compose_focus) {
                    auto cands = jupyter_bensh__carapace_manopts_complete(st.compose_text);
                    st.compose_completions = cands;
                    if ((__ben_field_or_len(cands) > static_cast<int64_t>(0LL))) {
                      st.compose_text = ben::get_idx<0>(cands);
                    }
                  }
                } else {
                  if ((kc == static_cast<int64_t>(28LL))) {
                    if ((st.assistant_focus && (!st.assistant_input.empty()))) {
                      (void)(_handle_action(st, pty, canvas, ben::String("assistant:send")));
                    } else {
                      if (st.compose_focus) {
                        (void)(_handle_action(st, pty, canvas, ben::String("compose:submit")));
                      }
                    }
                  } else {
                    if (st.assistant_focus) {
                      st.assistant_input = ui__key_edit(st.assistant_input, kc, ch);
                    } else {
                      if ((st.find_open && st.find_focus)) {
                        st.find_query = ui__key_edit(st.find_query, kc, ch);
                        st.find_hits = pty_vt__vt_find_lines(st.tabs[st.current_tab].vt_lines, st.find_query, st.find_regex);
                      } else {
                        if (st.compose_focus) {
                          st.compose_text = ui__key_edit(st.compose_text, kc, ch);
                          st.compose_completions = jupyter_bensh__carapace_manopts_complete(st.compose_text);
                        } else {
                          if (st.find_open) {
                            st.find_query = ui__key_edit(st.find_query, kc, ch);
                            st.find_hits = pty_vt__vt_find_lines(st.tabs[st.current_tab].vt_lines, st.find_query, st.find_regex);
                          }
                        }
                      }
                    }
                  }
                }
              }
            } else {
              if ((ev == static_cast<int64_t>(5LL))) {
                st.hovered_action = ui__hit_test(tree, ui__mouse_x(), ui__mouse_y());
              } else {
                if ((ev == static_cast<int64_t>(6LL))) {
                  if (st.active_menu.empty()) {
                    st.active_menu = ben::String("app");
                  } else {
                    st.active_menu = ben::String("");
                  }
                }
              }
            }
          }
        }
      }
    }
  }
  BEN_TRACE_LINE(851);
  pty_vt__pty_close(pty);
  BEN_TRACE_LINE(852);
  return static_cast<int64_t>(0LL);
}

