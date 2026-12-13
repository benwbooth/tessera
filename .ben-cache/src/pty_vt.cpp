#include "ben_common.hpp"

int64_t pty_vt___libc_sym(const ben::String& sym) {
  BEN_TRACE_FN("pty_vt___libc_sym", "src/pty_vt.ben", 42);
  BEN_TRACE_LINE(43);
  auto h = ben::ffi_dlopen(ben::String(""));
  return ben::ffi_dlsym(h, sym);
}

int64_t pty_vt___i32_sext(int64_t v) {
  BEN_TRACE_FN("pty_vt___i32_sext", "src/pty_vt.ben", 47);
  BEN_TRACE_LINE(48);
  auto u = (v & static_cast<int64_t>(4294967295LL));
  BEN_TRACE_LINE(49);
  if ((u >= static_cast<int64_t>(2147483648LL))) {
    return (u - static_cast<int64_t>(4294967296LL));
  }
  BEN_TRACE_LINE(51);
  return u;
}

bool pty_vt__ghostty_vt_probe() {
  BEN_TRACE_FN("pty_vt__ghostty_vt_probe", "src/pty_vt.ben", 53);
  BEN_TRACE_LINE(54);
  auto h = ben::ffi_dlopen(ben::String("libghostty-vt.so"));
  if ((h == static_cast<int64_t>(0LL))) {
    return false;
  }
  auto sym = ben::ffi_dlsym(h, ben::String("ghostty_terminal_new"));
  return (sym != static_cast<int64_t>(0LL));
}

ben::String pty_vt__shell_integration_script(const ben::String& shell_name) {
  BEN_TRACE_FN("pty_vt__shell_integration_script", "src/pty_vt.ben", 61);
  BEN_TRACE_LINE(62);
  if ((shell_name == ben::String("zsh"))) {
    return ben::String("[[ -n \"${TESSERA_SHELL_INTEGRATION-}\" || ! -o interactive ]] && return\nTESSERA_SHELL_INTEGRATION=1\nautoload -Uz add-zsh-hook\n__tessera_precmd() { printf '\\e]7;file://%s%s\\a\\e]133;A\\a' \"${HOST:-localhost}\" \"$PWD\"; }\n__tessera_preexec() { printf '\\e]133;C\\a'; }\nadd-zsh-hook precmd __tessera_precmd\nadd-zsh-hook preexec __tessera_preexec\n");
  }
  BEN_TRACE_LINE(64);
  if ((shell_name == ben::String("bash"))) {
    return ben::String("[[ -n \"${TESSERA_SHELL_INTEGRATION-}\" || $- != *i* ]] && return 0\nTESSERA_SHELL_INTEGRATION=1\n__tessera_prompt() { printf '\\e]7;file://%s%s\\a\\e]133;A\\a' \"${HOSTNAME:-localhost}\" \"$PWD\"; }\nPROMPT_COMMAND=\"__tessera_prompt${PROMPT_COMMAND:+; $PROMPT_COMMAND}\"\n");
  }
  BEN_TRACE_LINE(66);
  if ((shell_name == ben::String("fish"))) {
    return ben::String("if not status is-interactive; exit; end\nfunction __tessera_prompt --on-event fish_prompt; printf '\\e]7;file://%s%s\\a\\e]133;A\\a' (hostname) \"$PWD\"; end\n");
  }
  BEN_TRACE_LINE(68);
  if ((shell_name == ben::String("nu"))) {
    return ben::String("$env.TESSERA_SHELL_INTEGRATION = '1'\n");
  }
  BEN_TRACE_LINE(70);
  if ((shell_name == ben::String("xsh"))) {
    return ben::String("import os\nos.environ['TESSERA_SHELL_INTEGRATION'] = '1'\n");
  }
  BEN_TRACE_LINE(72);
  if ((shell_name == ben::String("pwsh"))) {
    return ben::String("$env:TESSERA_SHELL_INTEGRATION = '1'\n");
  }
  BEN_TRACE_LINE(74);
  return ben::String("");
}

ben::String pty_vt__ensure_shell_integration() {
  BEN_TRACE_FN("pty_vt__ensure_shell_integration", "src/pty_vt.ben", 76);
  BEN_TRACE_LINE(77);
  auto base = (ben::to_str(env__get_env_or(ben::String("HOME"), ben::String("/tmp"))) + ben::String("/.local/share/tessera/shell"));
  BEN_TRACE_LINE(78);
  (void)(fs__mkdir_p(base));
  BEN_TRACE_LINE(79);
  auto shells = ben::make_arr_or_tup(ben::make_arr_or_tup(ben::String("zsh"), ben::String("tessera.zsh")), ben::make_arr_or_tup(ben::String("bash"), ben::String("tessera.bash")), ben::make_arr_or_tup(ben::String("fish"), ben::String("tessera.fish")), ben::make_arr_or_tup(ben::String("nu"), ben::String("tessera.nu")), ben::make_arr_or_tup(ben::String("xsh"), ben::String("tessera.xsh")), ben::make_arr_or_tup(ben::String("pwsh"), ben::String("tessera.ps1")));
  BEN_TRACE_LINE(87);
  { auto __ben_iter = shells;
  for (const auto& pair : __ben_iter) {
    auto dst = (ben::to_str(base) + ben::String("/") + ben::to_str(ben::get_idx<1>(pair)));
    if ((!fs__path_exists(dst))) {
      (void)(fs__write_text(dst, pty_vt__shell_integration_script(ben::get_idx<0>(pair))));
    }
  } }
  BEN_TRACE_LINE(91);
  return base;
}

PtySession pty_vt__portable_pty_spawn(const ben::String& shell_cmd, const ben::String& cwd, int64_t cols, int64_t rows) {
  BEN_TRACE_FN("pty_vt__portable_pty_spawn", "src/pty_vt.ben", 94);
  BEN_TRACE_LINE(95);
  auto sid = (ben::String("pty-") + ben::to_str(ben::os_monotonic_ms(ben::Unit{})));
  BEN_TRACE_LINE(96);
  auto resolved_cwd = cwd;
  BEN_TRACE_LINE(97);
  if (resolved_cwd.empty()) {
    resolved_cwd = env__get_env_or(ben::String("HOME"), ben::String("/tmp"));
  }
  BEN_TRACE_LINE(99);
  auto sh = shell_cmd;
  BEN_TRACE_LINE(100);
  if (sh.empty()) {
    sh = env__get_env_or(ben::String("SHELL"), ben::String("/bin/sh"));
  }
  BEN_TRACE_LINE(102);
  auto ghostty_ok = pty_vt__ghostty_vt_probe();
  BEN_TRACE_LINE(103);
  (void)(pty_vt__ensure_shell_integration());
  BEN_TRACE_LINE(105);
  int64_t master_fd = (-static_cast<int64_t>(1LL));
  BEN_TRACE_LINE(106);
  int64_t child_pid = (-static_cast<int64_t>(1LL));
  BEN_TRACE_LINE(107);
  {
    auto fn_openpt = pty_vt___libc_sym(ben::String("posix_openpt"));
    auto fn_grantpt = pty_vt___libc_sym(ben::String("grantpt"));
    auto fn_unlockpt = pty_vt___libc_sym(ben::String("unlockpt"));
    auto fn_ptsname = pty_vt___libc_sym(ben::String("ptsname"));
    auto fn_open = pty_vt___libc_sym(ben::String("open"));
    auto fn_close = pty_vt___libc_sym(ben::String("close"));
    auto fn_fcntl = pty_vt___libc_sym(ben::String("fcntl"));
    auto fn_fork = pty_vt___libc_sym(ben::String("fork"));
    auto fn_setsid = pty_vt___libc_sym(ben::String("setsid"));
    auto fn_dup2 = pty_vt___libc_sym(ben::String("dup2"));
    auto fn_ioctl = pty_vt___libc_sym(ben::String("ioctl"));
    auto fn_chdir = pty_vt___libc_sym(ben::String("chdir"));
    auto fn_execvp = pty_vt___libc_sym(ben::String("execvp"));
    auto fn_exit = pty_vt___libc_sym(ben::String("_exit"));
    if ((((((fn_openpt != static_cast<int64_t>(0LL)) && (fn_grantpt != static_cast<int64_t>(0LL))) && (fn_unlockpt != static_cast<int64_t>(0LL))) && (fn_ptsname != static_cast<int64_t>(0LL))) && (fn_fork != static_cast<int64_t>(0LL)))) {
      auto mfd = pty_vt___i32_sext(ben::ffi_call1(fn_openpt, static_cast<int64_t>(258LL)));
      if ((mfd >= static_cast<int64_t>(0LL))) {
        auto gr = pty_vt___i32_sext(ben::ffi_call1(fn_grantpt, mfd));
        auto ur = pty_vt___i32_sext(ben::ffi_call1(fn_unlockpt, mfd));
        auto sname_ptr = ben::ffi_call1(fn_ptsname, mfd);
        if ((((gr == static_cast<int64_t>(0LL)) && (ur == static_cast<int64_t>(0LL))) && (sname_ptr != static_cast<int64_t>(0LL)))) {
          if ((fn_ioctl != static_cast<int64_t>(0LL))) {
            auto ws = ben::ffi_alloc(static_cast<int64_t>(8LL));
            ben::ffi_write_u8(ws, static_cast<int64_t>(0LL), (rows & static_cast<int64_t>(255LL)));
            ben::ffi_write_u8(ws, static_cast<int64_t>(1LL), ((rows >> static_cast<int64_t>(8LL)) & static_cast<int64_t>(255LL)));
            ben::ffi_write_u8(ws, static_cast<int64_t>(2LL), (cols & static_cast<int64_t>(255LL)));
            ben::ffi_write_u8(ws, static_cast<int64_t>(3LL), ((cols >> static_cast<int64_t>(8LL)) & static_cast<int64_t>(255LL)));
            ben::ffi_write_u8(ws, static_cast<int64_t>(4LL), static_cast<int64_t>(0LL));
            ben::ffi_write_u8(ws, static_cast<int64_t>(5LL), static_cast<int64_t>(0LL));
            ben::ffi_write_u8(ws, static_cast<int64_t>(6LL), static_cast<int64_t>(0LL));
            ben::ffi_write_u8(ws, static_cast<int64_t>(7LL), static_cast<int64_t>(0LL));
            (void)(ben::ffi_call3(fn_ioctl, mfd, static_cast<int64_t>(21524LL), ws));
            ben::ffi_free(ws);
          }
          auto pid = pty_vt___i32_sext(ben::ffi_call0(fn_fork));
          if ((pid == static_cast<int64_t>(0LL))) {
            (void)(ben::ffi_call0(fn_setsid));
            auto sfd = pty_vt___i32_sext(ben::ffi_call2(fn_open, sname_ptr, static_cast<int64_t>(2LL)));
            if ((sfd >= static_cast<int64_t>(0LL))) {
              if ((fn_ioctl != static_cast<int64_t>(0LL))) {
                (void)(ben::ffi_call3(fn_ioctl, sfd, static_cast<int64_t>(21518LL), static_cast<int64_t>(0LL)));
              }
              (void)(ben::ffi_call2(fn_dup2, sfd, static_cast<int64_t>(0LL)));
              (void)(ben::ffi_call2(fn_dup2, sfd, static_cast<int64_t>(1LL)));
              (void)(ben::ffi_call2(fn_dup2, sfd, static_cast<int64_t>(2LL)));
              if ((sfd > static_cast<int64_t>(2LL))) {
                (void)(ben::ffi_call1(fn_close, sfd));
              }
            }
            if ((mfd > static_cast<int64_t>(2LL))) {
              (void)(ben::ffi_call1(fn_close, mfd));
            }
            (void)(ben::ffi_call1(fn_chdir, ben::ffi_cstr(resolved_cwd)));
            auto argv = ben::ffi_alloc(static_cast<int64_t>(24LL));
            ben::ffi_write_i64(argv, static_cast<int64_t>(0LL), ben::ffi_cstr(sh));
            ben::ffi_write_i64(argv, static_cast<int64_t>(8LL), ben::ffi_cstr(ben::String("-i")));
            ben::ffi_write_i64(argv, static_cast<int64_t>(16LL), static_cast<int64_t>(0LL));
            (void)(ben::ffi_call2(fn_execvp, ben::ffi_cstr(sh), argv));
            (void)(ben::ffi_call1(fn_exit, static_cast<int64_t>(127LL)));
          } else {
            if ((pid > static_cast<int64_t>(0LL))) {
              master_fd = mfd;
              child_pid = pid;
              if ((fn_fcntl != static_cast<int64_t>(0LL))) {
                (void)(ben::ffi_call3(fn_fcntl, master_fd, static_cast<int64_t>(4LL), static_cast<int64_t>(2048LL)));
              }
            } else {
              (void)(ben::ffi_call1(fn_close, mfd));
            }
          }
        } else {
          (void)(ben::ffi_call1(fn_close, mfd));
        }
      }
    }
  }
  BEN_TRACE_LINE(178);
  return PtySession{ben::move(sid), child_pid, master_fd, cols, rows, ben::move(resolved_cwd), ben::move(sh), (child_pid > static_cast<int64_t>(0LL)), static_cast<int64_t>(0LL), ben::move(ghostty_ok), {}, ben::String(""), static_cast<int64_t>(7LL), ben::String(""), vt_engine__vt_new(cols, rows)};
}

int64_t pty_vt__pty_write(const PtySession& sess, const ben::String& data) {
  BEN_TRACE_FN("pty_vt__pty_write", "src/pty_vt.ben", 196);
  BEN_TRACE_LINE(197);
  if (((sess.master_fd < static_cast<int64_t>(0LL)) || data.empty())) {
    return (-static_cast<int64_t>(1LL));
  }
  BEN_TRACE_LINE(199);
  auto fn_write = pty_vt___libc_sym(ben::String("write"));
  if ((fn_write == static_cast<int64_t>(0LL))) {
    return (-static_cast<int64_t>(1LL));
  }
  auto n = __ben_field_or_len(data);
  auto buf = ben::ffi_alloc(n);
  int64_t i = static_cast<int64_t>(0LL);
  while ((i < n)) {
    ben::ffi_write_u8(buf, i, ben::str_byte_at(data, i));
    i += static_cast<int64_t>(1LL);
  }
  auto w = ben::ffi_call3(fn_write, sess.master_fd, buf, n);
  ben::ffi_free(buf);
  return w;
}

void pty_vt__pty_resize(PtySession& sess, int64_t cols, int64_t rows) {
  BEN_TRACE_FN("pty_vt__pty_resize", "src/pty_vt.ben", 213);
  BEN_TRACE_LINE(214);
  sess.cols = cols;
  BEN_TRACE_LINE(215);
  sess.rows = rows;
  BEN_TRACE_LINE(216);
  vt_engine__vt_resize(sess.vt, cols, rows);
  BEN_TRACE_LINE(217);
  if ((sess.master_fd < static_cast<int64_t>(0LL))) {
    return;
  }
  BEN_TRACE_LINE(219);
  {
    auto fn_ioctl = pty_vt___libc_sym(ben::String("ioctl"));
    if ((fn_ioctl != static_cast<int64_t>(0LL))) {
      auto ws = ben::ffi_alloc(static_cast<int64_t>(8LL));
      ben::ffi_write_u8(ws, static_cast<int64_t>(0LL), (rows & static_cast<int64_t>(255LL)));
      ben::ffi_write_u8(ws, static_cast<int64_t>(1LL), ((rows >> static_cast<int64_t>(8LL)) & static_cast<int64_t>(255LL)));
      ben::ffi_write_u8(ws, static_cast<int64_t>(2LL), (cols & static_cast<int64_t>(255LL)));
      ben::ffi_write_u8(ws, static_cast<int64_t>(3LL), ((cols >> static_cast<int64_t>(8LL)) & static_cast<int64_t>(255LL)));
      ben::ffi_write_u8(ws, static_cast<int64_t>(4LL), static_cast<int64_t>(0LL));
      ben::ffi_write_u8(ws, static_cast<int64_t>(5LL), static_cast<int64_t>(0LL));
      ben::ffi_write_u8(ws, static_cast<int64_t>(6LL), static_cast<int64_t>(0LL));
      ben::ffi_write_u8(ws, static_cast<int64_t>(7LL), static_cast<int64_t>(0LL));
      (void)(ben::ffi_call3(fn_ioctl, sess.master_fd, static_cast<int64_t>(21524LL), ws));
      ben::ffi_free(ws);
    }
  }
}

void pty_vt__pty_close(PtySession& sess) {
  BEN_TRACE_FN("pty_vt__pty_close", "src/pty_vt.ben", 234);
  BEN_TRACE_LINE(235);
  if ((sess.master_fd >= static_cast<int64_t>(0LL))) {
    {
      auto fn_close = pty_vt___libc_sym(ben::String("close"));
      if ((fn_close != static_cast<int64_t>(0LL))) {
        (void)(ben::ffi_call1(fn_close, sess.master_fd));
      }
    }
    sess.master_fd = (-static_cast<int64_t>(1LL));
  }
  BEN_TRACE_LINE(241);
  if (((sess.pid > static_cast<int64_t>(0LL)) && sess.alive)) {
    {
      auto fn_kill = pty_vt___libc_sym(ben::String("kill"));
      if ((fn_kill != static_cast<int64_t>(0LL))) {
        (void)(ben::ffi_call2(fn_kill, sess.pid, static_cast<int64_t>(15LL)));
      }
    }
    sess.alive = false;
  }
}

void pty_vt__vt_feed_bytes(PtySession& sess, const ben::String& raw) {
  BEN_TRACE_FN("pty_vt__vt_feed_bytes", "src/pty_vt.ben", 250);
  BEN_TRACE_LINE(251);
  vt_engine__vt_feed(sess.vt, raw);
  BEN_TRACE_LINE(252);
  if ((!sess.vt.cwd.empty())) {
    sess.cwd = sess.vt.cwd;
  }
  BEN_TRACE_LINE(254);
  if ((__ben_field_or_len(sess.vt.replies) > static_cast<int64_t>(0LL))) {
    { auto __ben_iter = sess.vt.replies;
    for (const auto& rep : __ben_iter) {
      (void)(pty_vt__pty_write(sess, rep));
    } }
    sess.vt.replies = {};
  }
  BEN_TRACE_LINE(259);
  ben::Array<VtLine> synced;
  BEN_TRACE_LINE(260);
  { auto __ben_iter = sess.vt.scrollback;
  for (const auto& srow : __ben_iter) {
    auto txt = vt_engine___row_trimmed_text(srow);
    if ((!txt.empty())) {
      synced.push_back(VtLine{txt, static_cast<int64_t>(7LL), (srow.mark_kind == ben::String("A")), (srow.mark_kind == ben::String("B")), srow.mark_kind});
    }
  } }
  BEN_TRACE_LINE(264);
  int64_t r = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(265);
  while ((r < sess.vt.rows)) {
    auto row = sess.vt.grid[r];
    auto txt = vt_engine___row_trimmed_text(row);
    if ((!txt.empty())) {
      int64_t fg = static_cast<int64_t>(7LL);
      if (((__ben_field_or_len(row.cells) > static_cast<int64_t>(0LL)) && (ben::get_idx<0>(row.cells).fg.kind == static_cast<int64_t>(1LL)))) {
        fg = ben::get_idx<0>(row.cells).fg.r;
      }
      synced.push_back(VtLine{txt, fg, (row.mark_kind == ben::String("A")), (row.mark_kind == ben::String("B")), row.mark_kind});
    }
    r += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(274);
  if ((__ben_field_or_len(synced) > static_cast<int64_t>(0LL))) {
    sess.scrollback = ben::move(synced);
  }
  BEN_TRACE_LINE(276);
  sess.live_line = vt_engine__vt_row_text(sess.vt, sess.vt.cy);
  BEN_TRACE_LINE(277);
  return;
  BEN_TRACE_LINE(278);
  auto n = __ben_field_or_len(raw);
  BEN_TRACE_LINE(279);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(280);
  while ((i < n)) {
    auto b = ben::str_byte_at(raw, i);
    if ((b == static_cast<int64_t>(27LL))) {
      if (((i + static_cast<int64_t>(1LL)) < n)) {
        auto nxt = ben::str_byte_at(raw, (i + static_cast<int64_t>(1LL)));
        if ((nxt == static_cast<int64_t>(91LL))) {
          auto j = (i + static_cast<int64_t>(2LL));
          while ((j < n)) {
            auto fb = ben::str_byte_at(raw, j);
            if (((fb >= static_cast<int64_t>(64LL)) && (fb <= static_cast<int64_t>(126LL)))) {
              if ((fb == static_cast<int64_t>(109LL))) {
                auto params = ben::ben_slice(raw, (i + static_cast<int64_t>(2LL)), j);
                if (((params == ben::String("0")) || params.empty())) {
                  sess.cur_fg = static_cast<int64_t>(7LL);
                } else {
                  if (((params == ben::String("31")) || (params == ben::String("91")))) {
                    sess.cur_fg = static_cast<int64_t>(1LL);
                  } else {
                    if (((params == ben::String("32")) || (params == ben::String("92")))) {
                      sess.cur_fg = static_cast<int64_t>(2LL);
                    } else {
                      if (((params == ben::String("33")) || (params == ben::String("93")))) {
                        sess.cur_fg = static_cast<int64_t>(3LL);
                      } else {
                        if (((params == ben::String("34")) || (params == ben::String("94")))) {
                          sess.cur_fg = static_cast<int64_t>(4LL);
                        } else {
                          if (((params == ben::String("35")) || (params == ben::String("95")))) {
                            sess.cur_fg = static_cast<int64_t>(5LL);
                          } else {
                            if (((params == ben::String("36")) || (params == ben::String("96")))) {
                              sess.cur_fg = static_cast<int64_t>(6LL);
                            }
                          }
                        }
                      }
                    }
                  }
                }
              } else {
                if ((fb == static_cast<int64_t>(75LL))) {
                  if ((j == (i + static_cast<int64_t>(2LL)))) {
                    sess.live_line = ben::String("");
                  }
                }
              }
              j += static_cast<int64_t>(1LL);
              break;
            }
            j += static_cast<int64_t>(1LL);
          }
          i = j;
          continue;
        } else {
          if ((nxt == static_cast<int64_t>(93LL))) {
            auto j = (i + static_cast<int64_t>(2LL));
            while ((j < n)) {
              auto ob = ben::str_byte_at(raw, j);
              if ((ob == static_cast<int64_t>(7LL))) {
                auto osc = ben::ben_slice(raw, (i + static_cast<int64_t>(2LL)), j);
                if (ben::str_starts_with(osc, ben::String("7;file://"))) {
                  auto rest = ben::ben_slice(osc, static_cast<int64_t>(9LL), static_cast<int64_t>(osc.size()));
                  auto sl = string__index_of(rest, ben::String("/"));
                  if ((sl >= static_cast<int64_t>(0LL))) {
                    sess.cwd = ben::ben_slice(rest, sl, static_cast<int64_t>(rest.size()));
                  }
                } else {
                  if (ben::str_starts_with(osc, ben::String("133;A"))) {
                    if ((!sess.live_line.trim().empty())) {
                      sess.scrollback.push_back(VtLine{sess.live_line, sess.cur_fg, true, false, ben::String("A")});
                    }
                    sess.live_line = ben::String("");
                  }
                }
                j += static_cast<int64_t>(1LL);
                break;
              } else {
                if ((((ob == static_cast<int64_t>(27LL)) && ((j + static_cast<int64_t>(1LL)) < n)) && (ben::str_byte_at(raw, (j + static_cast<int64_t>(1LL))) == static_cast<int64_t>(92LL)))) {
                  j += static_cast<int64_t>(2LL);
                  break;
                }
              }
              j += static_cast<int64_t>(1LL);
            }
            i = j;
            continue;
          } else {
            if (((((nxt == static_cast<int64_t>(40LL)) || (nxt == static_cast<int64_t>(41LL))) || (nxt == static_cast<int64_t>(42LL))) || (nxt == static_cast<int64_t>(43LL)))) {
              i += static_cast<int64_t>(3LL);
              continue;
            } else {
              i += static_cast<int64_t>(2LL);
              continue;
            }
          }
        }
      }
      i += static_cast<int64_t>(1LL);
    } else {
      if ((b == static_cast<int64_t>(10LL))) {
        if ((!sess.live_line.trim().empty())) {
          sess.scrollback.push_back(VtLine{sess.live_line, sess.cur_fg, false, false, ben::String("")});
        }
        sess.live_line = ben::String("");
        if ((__ben_field_or_len(sess.scrollback) > static_cast<int64_t>(2000LL))) {
          sess.scrollback = ben::ben_slice(sess.scrollback, static_cast<int64_t>(500LL), static_cast<int64_t>(sess.scrollback.size()));
        }
        i += static_cast<int64_t>(1LL);
      } else {
        if ((b == static_cast<int64_t>(13LL))) {
          if ((((i + static_cast<int64_t>(1LL)) < n) && (ben::str_byte_at(raw, (i + static_cast<int64_t>(1LL))) != static_cast<int64_t>(10LL)))) {
            sess.live_line = ben::String("");
          }
          i += static_cast<int64_t>(1LL);
        } else {
          if ((b == static_cast<int64_t>(8LL))) {
            if ((__ben_field_or_len(sess.live_line) > static_cast<int64_t>(0LL))) {
              sess.live_line = ben::ben_slice(sess.live_line, static_cast<int64_t>(0LL), (__ben_field_or_len(sess.live_line) - static_cast<int64_t>(1LL)));
            }
            i += static_cast<int64_t>(1LL);
          } else {
            if (((b == static_cast<int64_t>(238LL)) || (b == static_cast<int64_t>(239LL)))) {
              if (((i + static_cast<int64_t>(2LL)) < n)) {
                auto b1 = ben::str_byte_at(raw, (i + static_cast<int64_t>(1LL)));
                if (((b == static_cast<int64_t>(238LL)) || ((b == static_cast<int64_t>(239LL)) && (b1 <= static_cast<int64_t>(163LL))))) {
                  i += static_cast<int64_t>(3LL);
                  continue;
                }
              }
              sess.live_line += ben::str_from_byte(b);
              i += static_cast<int64_t>(1LL);
            } else {
              if (((b >= static_cast<int64_t>(243LL)) && ((i + static_cast<int64_t>(3LL)) < n))) {
                i += static_cast<int64_t>(4LL);
              } else {
                if ((b >= static_cast<int64_t>(32LL))) {
                  sess.live_line += ben::str_from_byte(b);
                  i += static_cast<int64_t>(1LL);
                } else {
                  i += static_cast<int64_t>(1LL);
                }
              }
            }
          }
        }
      }
    }
  }
}

bool pty_vt__pty_poll_read(PtySession& sess) {
  BEN_TRACE_FN("pty_vt__pty_poll_read", "src/pty_vt.ben", 385);
  BEN_TRACE_LINE(386);
  if ((sess.master_fd < static_cast<int64_t>(0LL))) {
    return false;
  }
  BEN_TRACE_LINE(388);
  auto got_any = false;
  BEN_TRACE_LINE(389);
  auto buf_str = ben::String("");
  BEN_TRACE_LINE(390);
  {
    auto fn_read = pty_vt___libc_sym(ben::String("read"));
    if ((fn_read != static_cast<int64_t>(0LL))) {
      auto buf = ben::ffi_alloc(static_cast<int64_t>(4096LL));
      auto n = ben::ffi_call3(fn_read, sess.master_fd, buf, static_cast<int64_t>(4096LL));
      if ((n > static_cast<int64_t>(0LL))) {
        int64_t k = static_cast<int64_t>(0LL);
        while ((k < n)) {
          buf_str += ben::str_from_byte(ben::ffi_read_u8(buf, k));
          k += static_cast<int64_t>(1LL);
        }
        got_any = true;
      }
      ben::ffi_free(buf);
    }
  }
  BEN_TRACE_LINE(402);
  if (got_any) {
    pty_vt__vt_feed_bytes(sess, buf_str);
  }
  BEN_TRACE_LINE(404);
  return got_any;
}

ben::Array<int64_t> pty_vt__vt_find_lines(const ben::Array<VtLine>& lines, const ben::String& query, bool use_regex) {
  BEN_TRACE_FN("pty_vt__vt_find_lines", "src/pty_vt.ben", 407);
  BEN_TRACE_LINE(408);
  ben::Array<int64_t> hits;
  BEN_TRACE_LINE(409);
  if (query.empty()) {
    return hits;
  }
  BEN_TRACE_LINE(411);
  auto has_upper = false;
  BEN_TRACE_LINE(412);
  int64_t qi = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(413);
  while ((qi < __ben_field_or_len(query))) {
    auto qb = ben::str_byte_at(query, qi);
    if (((qb >= static_cast<int64_t>(65LL)) && (qb <= static_cast<int64_t>(90LL)))) {
      has_upper = true;
      break;
    }
    qi += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(419);
  auto q_low = string__to_ascii_lower(query);
  BEN_TRACE_LINE(420);
  int64_t idx = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(421);
  while ((idx < __ben_field_or_len(lines))) {
    auto ln = lines[idx].text;
    if (has_upper) {
      if (ben::contains_any(ln, query)) {
        hits.push_back(idx);
      }
    } else {
      if (ben::contains_any(string__to_ascii_lower(ln), q_low)) {
        hits.push_back(idx);
      }
    }
    idx += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(430);
  return hits;
}

ben::String pty_vt__git_branch_in(const ben::String& dir) {
  BEN_TRACE_FN("pty_vt__git_branch_in", "src/pty_vt.ben", 432);
  BEN_TRACE_LINE(433);
  if (dir.empty()) {
    return ben::String("");
  }
  BEN_TRACE_LINE(435);
  auto safe = string__replace(dir, ben::make_arr_or_tup(ben::String("'"), ben::String("'\"'\"'")));
  BEN_TRACE_LINE(436);
  auto res = process__run_sh((ben::String("git -C '") + ben::to_str(safe) + ben::String("' rev-parse --abbrev-ref HEAD 2>/dev/null")));
  BEN_TRACE_LINE(437);
  if (static_cast<bool>(res)) {
    return res.value_or(ben::String("")).trim();
  }
  BEN_TRACE_LINE(439);
  return ben::String("");
}

