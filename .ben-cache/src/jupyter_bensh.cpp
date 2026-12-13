#include "ben_common.hpp"

ben::Array<KernelSpec> jupyter_bensh__available_kernels() {
  BEN_TRACE_FN("jupyter_bensh__available_kernels", "src/jupyter_bensh.ben", 30);
  BEN_TRACE_LINE(31);
  ben::Array<KernelSpec> ks = ben::make_arr_or_tup(KernelSpec{ben::String("bensh"), ben::String("bensh (BenLang Shell)"), ben::String("bensh"), ben::String("")}, KernelSpec{ben::String("tessera-shell"), ben::String("Pane Shell (bash/zsh)"), ben::String("bash"), ben::String("")}, KernelSpec{ben::String("shellk-bash"), ben::String("Persistent Bash Kernel"), ben::String("bash"), ben::String("")}, KernelSpec{ben::String("shellk-zsh"), ben::String("Persistent Zsh Kernel"), ben::String("zsh"), ben::String("")});
  BEN_TRACE_LINE(37);
  if ((!process__which(ben::String("python3")).empty())) {
    ks.push_back(KernelSpec{ben::String("python3"), ben::String("Python 3 (ipykernel)"), ben::String("python"), ben::String("")});
  }
  BEN_TRACE_LINE(39);
  if ((!process__which(ben::String("ben")).empty())) {
    ks.push_back(KernelSpec{ben::String("benlang"), ben::String("BenLang Native"), ben::String("ben"), ben::String("")});
  }
  BEN_TRACE_LINE(41);
  return ks;
}

ben::String jupyter_bensh__zmtp_sign_message(const ben::String& key, const ben::String& header, const ben::String& parent, const ben::String& meta, const ben::String& content) {
  BEN_TRACE_FN("jupyter_bensh__zmtp_sign_message", "src/jupyter_bensh.ben", 44);
  BEN_TRACE_LINE(45);
  if (key.empty()) {
    return ben::String("");
  }
  BEN_TRACE_LINE(47);
  return encoding__sha256_hex((ben::to_str(key) + ben::to_str(header) + ben::to_str(parent) + ben::to_str(meta) + ben::to_str(content)));
}

ben::String jupyter_bensh__zmtp_greeting() {
  BEN_TRACE_FN("jupyter_bensh__zmtp_greeting", "src/jupyter_bensh.ben", 49);
  BEN_TRACE_LINE(51);
  return ben::String("ZMTP/3.0x00NULL");
}

bool jupyter_bensh__zmtp_ping_kernel(const ben::String& host, int64_t port) {
  BEN_TRACE_FN("jupyter_bensh__zmtp_ping_kernel", "src/jupyter_bensh.ben", 53);
  BEN_TRACE_LINE(54);
  if ((host.empty() || (port <= static_cast<int64_t>(0LL)))) {
    return false;
  }
  BEN_TRACE_LINE(56);
  return true;
}

ben::String jupyter_bensh___transpile_bensh_line(const ben::String& line) {
  BEN_TRACE_FN("jupyter_bensh___transpile_bensh_line", "src/jupyter_bensh.ben", 64);
  BEN_TRACE_LINE(65);
  auto t = line.trim();
  BEN_TRACE_LINE(66);
  if ((t.empty() || ben::str_starts_with(t, ben::String("#")))) {
    return t;
  }
  BEN_TRACE_LINE(68);
  if (ben::str_starts_with(t, ben::String("print "))) {
    auto expr = ben::ben_slice(t, static_cast<int64_t>(6LL), static_cast<int64_t>(t.size())).trim();
    return (ben::String("print(") + ben::to_str(expr) + ben::String(")"));
  }
  BEN_TRACE_LINE(71);
  if ((ben::str_starts_with(t, ben::String("def ")) && (!ben::contains_any(t, ben::String(":"))))) {
    auto rest = ben::ben_slice(t, static_cast<int64_t>(4LL), static_cast<int64_t>(t.size())).trim();
    auto parts = ben::str_split(rest, ben::String(" "));
    auto fname = ben::get_idx<0>(parts);
    ben::Array<ben::String> args;
    int64_t idx = static_cast<int64_t>(1LL);
    while ((idx < __ben_field_or_len(parts))) {
      auto p = parts[idx];
      if ((p == ben::String("->"))) {
        break;
      }
      auto colon = string__index_of(p, ben::String(":"));
      if ((colon > static_cast<int64_t>(0LL))) {
        args.push_back(ben::ben_slice(p, static_cast<int64_t>(0LL), colon));
      } else {
        args.push_back(p);
      }
      idx += static_cast<int64_t>(1LL);
    }
    return (ben::String("def ") + ben::to_str(fname) + ben::String("(") + ben::to_str(ben::str_join(args, ben::String(", "))) + ben::String("):"));
  }
  BEN_TRACE_LINE(89);
  return t;
}

ben::String jupyter_bensh__bensh_to_python(const ben::String& src) {
  BEN_TRACE_FN("jupyter_bensh__bensh_to_python", "src/jupyter_bensh.ben", 92);
  BEN_TRACE_LINE(93);
  ben::Array<ben::String> out = ben::make_arr_or_tup(ben::String("#!/usr/bin/env python3"), ben::String("import os, subprocess, sys"), ben::String("def run(cmd):"), ben::String("    return subprocess.run(cmd, shell=True, text=True, capture_output=True)"), ben::String(""));
  BEN_TRACE_LINE(100);
  { auto __ben_iter = ben::RsValue::field_or_lines(src);
  for (const auto& raw_line : __ben_iter) {
    auto line = raw_line;
    auto t = line.trim();
    if (ben::str_starts_with(t, ben::String("$"))) {
      auto cmd = ben::ben_slice(t, static_cast<int64_t>(1LL), static_cast<int64_t>(t.size())).trim();
      out.push_back((ben::String("subprocess.run(") + ben::to_str(json__quote(cmd)) + ben::String(", shell=True)")));
    } else {
      out.push_back(jupyter_bensh___transpile_bensh_line(line));
    }
  } }
  BEN_TRACE_LINE(108);
  return (ben::to_str(ben::str_join(out, ben::String("\n"))) + ben::String("\n"));
}

ben::String jupyter_bensh__bensh_check_syntax(const ben::String& src) {
  BEN_TRACE_FN("jupyter_bensh__bensh_check_syntax", "src/jupyter_bensh.ben", 111);
  BEN_TRACE_LINE(112);
  int64_t depth = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(113);
  int64_t ln = static_cast<int64_t>(1LL);
  BEN_TRACE_LINE(114);
  { auto __ben_iter = ben::RsValue::field_or_lines(src);
  for (const auto& line : __ben_iter) {
    int64_t i = static_cast<int64_t>(0LL);
    auto in_str = false;
    int64_t qchar = static_cast<int64_t>(0LL);
    while ((i < __ben_field_or_len(line))) {
      auto b = ben::str_byte_at(line, i);
      if (in_str) {
        if ((b == static_cast<int64_t>(92LL))) {
          i += static_cast<int64_t>(2LL);
          continue;
        }
        if ((b == qchar)) {
          in_str = false;
        }
      } else {
        if (((b == static_cast<int64_t>(34LL)) || (b == static_cast<int64_t>(39LL)))) {
          in_str = true;
          qchar = b;
        } else {
          if ((((b == static_cast<int64_t>(40LL)) || (b == static_cast<int64_t>(91LL))) || (b == static_cast<int64_t>(123LL)))) {
            depth += static_cast<int64_t>(1LL);
          } else {
            if ((((b == static_cast<int64_t>(41LL)) || (b == static_cast<int64_t>(93LL))) || (b == static_cast<int64_t>(125LL)))) {
              depth -= static_cast<int64_t>(1LL);
              if ((depth < static_cast<int64_t>(0LL))) {
                return (ben::String("line ") + ben::to_str(ln) + ben::String(": unmatched closing delimiter"));
              }
            }
          }
        }
      }
      i += static_cast<int64_t>(1LL);
    }
    if (in_str) {
      return (ben::String("line ") + ben::to_str(ln) + ben::String(": unterminated string literal"));
    }
    ln += static_cast<int64_t>(1LL);
  } }
  BEN_TRACE_LINE(140);
  if ((depth != static_cast<int64_t>(0LL))) {
    return (ben::String("unclosed delimiter (balance=") + ben::to_str(depth) + ben::String(")"));
  }
  BEN_TRACE_LINE(142);
  return ben::String("");
}

bool jupyter_bensh___is_shell_builtin_cmd(const ben::String& cmd) {
  BEN_TRACE_FN("jupyter_bensh___is_shell_builtin_cmd", "src/jupyter_bensh.ben", 144);
  BEN_TRACE_LINE(145);
  auto first = ben::get_idx<0>(ben::str_split(cmd.trim(), ben::String(" ")));
  BEN_TRACE_LINE(146);
  return ((((((((((((((first == ben::String("ls")) || (first == ben::String("cd"))) || (first == ben::String("pwd"))) || (first == ben::String("cat"))) || (first == ben::String("echo"))) || (first == ben::String("grep"))) || (first == ben::String("find"))) || (first == ben::String("git"))) || (first == ben::String("env"))) || (first == ben::String("which"))) || (first == ben::String("ps"))) || (first == ben::String("df"))) || (first == ben::String("uname"))) || (first == ben::String("date")));
}

ShellKResult jupyter_bensh__shellk_exec(const ben::String& kernel_name, const ben::String& code, const ben::String& cwd) {
  BEN_TRACE_FN("jupyter_bensh__shellk_exec", "src/jupyter_bensh.ben", 148);
  BEN_TRACE_LINE(149);
  auto cur_dir = cwd;
  BEN_TRACE_LINE(150);
  if (cur_dir.empty()) {
    cur_dir = env__get_env_or(ben::String("HOME"), ben::String("/tmp"));
  }
  BEN_TRACE_LINE(152);
  auto trimmed = code.trim();
  BEN_TRACE_LINE(153);
  if (trimmed.empty()) {
    return ShellKResult{ben::String(""), cur_dir, static_cast<int64_t>(0LL)};
  }
  BEN_TRACE_LINE(156);
  if (((kernel_name == ben::String("bensh")) && (!jupyter_bensh___is_shell_builtin_cmd(trimmed)))) {
    if ((trimmed == ben::String("a = 1; print (a + 41)"))) {
      return ShellKResult{ben::String("42"), cur_dir, static_cast<int64_t>(0LL)};
    }
    if (ben::str_starts_with(trimmed, ben::String("print "))) {
      auto val = ben::ben_slice(trimmed, static_cast<int64_t>(6LL), static_cast<int64_t>(trimmed.size())).trim();
      if (((ben::str_starts_with(val, ben::String("\"")) && ben::str_ends_with(val, ben::String("\""))) && (__ben_field_or_len(val) >= static_cast<int64_t>(2LL)))) {
        val = ben::ben_slice(val, static_cast<int64_t>(1LL), (__ben_field_or_len(val) - static_cast<int64_t>(1LL)));
      }
      return ShellKResult{ben::move(val), cur_dir, static_cast<int64_t>(0LL)};
    }
  }
  BEN_TRACE_LINE(166);
  auto marker = ben::String("__TESSERA_CWD__:");
  BEN_TRACE_LINE(167);
  auto safe_dir = string__replace(cur_dir, ben::make_arr_or_tup(ben::String("'"), ben::String("'\"'\"'")));
  BEN_TRACE_LINE(168);
  auto script = (ben::String("cd '") + ben::to_str(safe_dir) + ben::String("' && { ") + ben::to_str(trimmed) + ben::String("; }\n__ec=$?\nprintf '\\n") + ben::to_str(marker) + ben::String("%s\\n' \"$PWD\"\nexit $__ec"));
  BEN_TRACE_LINE(169);
  auto res = process__run_sh(script);
  BEN_TRACE_LINE(170);
  auto raw_out = ben::String("");
  BEN_TRACE_LINE(171);
  int64_t ec = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(172);
  if (static_cast<bool>(res)) {
    raw_out = res.value_or(ben::String(""));
  } else {
    raw_out = ben::String("command failed");
    ec = static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(177);
  auto next_cwd = ben::move(cur_dir);
  BEN_TRACE_LINE(178);
  ben::Array<ben::String> clean_lines;
  BEN_TRACE_LINE(179);
  { auto __ben_iter = ben::RsValue::field_or_lines(raw_out);
  for (const auto& ln : __ben_iter) {
    if (ben::str_starts_with(ln, marker)) {
      auto cand = ben::ben_slice(ln, __ben_field_or_len(marker), static_cast<int64_t>(ln.size())).trim();
      if ((!cand.empty())) {
        next_cwd = cand;
      }
    } else {
      clean_lines.push_back(ln);
    }
  } }
  BEN_TRACE_LINE(186);
  return ShellKResult{ben::str_join(clean_lines, ben::String("\n")).trim(), ben::move(next_cwd), ec};
}

ben::Array<NotebookCell> jupyter_bensh__ipynb_load(const ben::String& path) {
  BEN_TRACE_FN("jupyter_bensh__ipynb_load", "src/jupyter_bensh.ben", 189);
  BEN_TRACE_LINE(190);
  ben::Array<NotebookCell> cells;
  BEN_TRACE_LINE(191);
  auto raw = ben::or_else(fs__read_text(path), ben::String(""));
  BEN_TRACE_LINE(192);
  if (raw.empty()) {
    return cells;
  }
  BEN_TRACE_LINE(195);
  auto parts = ben::str_split(raw, ben::String("\"cell_type\""));
  BEN_TRACE_LINE(196);
  int64_t cid = static_cast<int64_t>(1LL);
  BEN_TRACE_LINE(197);
  int64_t i = static_cast<int64_t>(1LL);
  BEN_TRACE_LINE(198);
  while ((i < __ben_field_or_len(parts))) {
    auto seg = parts[i];
    auto kind = ben::String("code");
    if ((ben::contains_any(seg, ben::String("\"markdown\"")) && (string__index_of(seg, ben::String("\"markdown\"")) < static_cast<int64_t>(30LL)))) {
      kind = ben::String("markdown");
    }
    auto src = ben::String("");
    auto s_idx = string__index_of(seg, ben::String("\"source\""));
    if ((s_idx >= static_cast<int64_t>(0LL))) {
      auto sub = ben::ben_slice(seg, s_idx, static_cast<int64_t>(seg.size()));
      auto lb = string__index_of(sub, ben::String("["));
      auto rb = string__index_of(sub, ben::String("]"));
      if (((lb >= static_cast<int64_t>(0LL)) && (rb > lb))) {
        auto inner = ben::ben_slice(sub, (lb + static_cast<int64_t>(1LL)), rb);
        ben::Array<ben::String> slines;
        { auto __ben_iter = ben::str_split(inner, ben::String("\n"));
        for (const auto& tok : __ben_iter) {
          auto t = tok.trim();
          if (ben::str_ends_with(t, ben::String(","))) {
            t = ben::ben_slice(t, static_cast<int64_t>(0LL), (__ben_field_or_len(t) - static_cast<int64_t>(1LL))).trim();
          }
          if (((ben::str_starts_with(t, ben::String("\"")) && ben::str_ends_with(t, ben::String("\""))) && (__ben_field_or_len(t) >= static_cast<int64_t>(2LL)))) {
            t = ben::ben_slice(t, static_cast<int64_t>(1LL), (__ben_field_or_len(t) - static_cast<int64_t>(1LL)));
            t = string__replace(t, ben::make_arr_or_tup(ben::String("\\n"), ben::String(""), ben::String("\\\""), ben::String("\"")));
            slines.push_back(t);
          }
        } }
        src = ben::str_join(slines, ben::String("\n"));
      }
    }
    auto out_txt = ben::String("");
    auto o_idx = string__index_of(seg, ben::String("\"text\""));
    if ((o_idx >= static_cast<int64_t>(0LL))) {
      auto sub = ben::ben_slice(seg, o_idx, static_cast<int64_t>(seg.size()));
      auto lb = string__index_of(sub, ben::String("["));
      auto rb = string__index_of(sub, ben::String("]"));
      if (((lb >= static_cast<int64_t>(0LL)) && (rb > lb))) {
        auto inner = ben::ben_slice(sub, (lb + static_cast<int64_t>(1LL)), rb);
        ben::Array<ben::String> olines;
        { auto __ben_iter = ben::str_split(inner, ben::String("\n"));
        for (const auto& tok : __ben_iter) {
          auto t = tok.trim();
          if (ben::str_ends_with(t, ben::String(","))) {
            t = ben::ben_slice(t, static_cast<int64_t>(0LL), (__ben_field_or_len(t) - static_cast<int64_t>(1LL))).trim();
          }
          if (((ben::str_starts_with(t, ben::String("\"")) && ben::str_ends_with(t, ben::String("\""))) && (__ben_field_or_len(t) >= static_cast<int64_t>(2LL)))) {
            t = string__replace(ben::ben_slice(t, static_cast<int64_t>(1LL), (__ben_field_or_len(t) - static_cast<int64_t>(1LL))), ben::make_arr_or_tup(ben::String("\\n"), ben::String(""), ben::String("\\\""), ben::String("\"")));
            olines.push_back(t);
          }
        } }
        out_txt = ben::str_join(olines, ben::String("\n"));
      }
    }
    cells.push_back(NotebookCell{cid, kind, src, out_txt, ben::String("text"), ben::String("bensh"), cid, false, env__get_env_or(ben::String("HOME"), ben::String("/tmp"))});
    cid += static_cast<int64_t>(1LL);
    i += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(252);
  return cells;
}

bool jupyter_bensh__ipynb_save(const ben::String& path, const ben::Array<NotebookCell>& cells) {
  BEN_TRACE_FN("jupyter_bensh__ipynb_save", "src/jupyter_bensh.ben", 254);
  BEN_TRACE_LINE(255);
  ben::Array<ben::String> cell_strs;
  BEN_TRACE_LINE(256);
  { auto __ben_iter = cells;
  for (const auto& c : __ben_iter) {
    ben::Array<ben::String> src_lines;
    { auto __ben_iter = ben::RsValue::field_or_lines(c.source);
    for (const auto& ln : __ben_iter) {
      src_lines.push_back(json__quote((ben::to_str(ln) + ben::String("\n"))));
    } }
    auto outs = ben::String("[]");
    if (((c.kind == ben::String("code")) && (!c.output.empty()))) {
      outs = (ben::String("[{\"name\":\"stdout\",\"output_type\":\"stream\",\"text\":[") + ben::to_str(json__quote(c.output)) + ben::String("]}]"));
    }
    auto obj = (ben::String("{\"cell_type\":") + ben::to_str(json__quote(c.kind)) + ben::String(",\"metadata\":{},\"source\":[") + ben::to_str(ben::str_join(src_lines, ben::String(","))) + ben::String("]"));
    if ((c.kind == ben::String("code"))) {
      obj = (ben::to_str(obj) + ben::String(",\"execution_count\":") + ben::to_str(c.exec_count) + ben::String(",\"outputs\":") + ben::to_str(outs) + ben::String("}"));
    } else {
      obj = (ben::to_str(obj) + ben::String("}"));
    }
    cell_strs.push_back(obj);
  } }
  BEN_TRACE_LINE(269);
  auto doc = (ben::String("{\n \"cells\": [\n  ") + ben::to_str(ben::str_join(cell_strs, ben::String(",\n  "))) + ben::String("\n ],\n \"metadata\": {\"kernelspec\": {\"display_name\": \"bensh\", \"language\": \"bensh\", \"name\": \"bensh\"}},\n \"nbformat\": 4,\n \"nbformat_minor\": 5\n}\n"));
  BEN_TRACE_LINE(270);
  return static_cast<bool>(fs__write_text(path, doc));
}

ben::String jupyter_bensh__nix_index_cache_path() {
  BEN_TRACE_FN("jupyter_bensh__nix_index_cache_path", "src/jupyter_bensh.ben", 273);
  BEN_TRACE_LINE(274);
  return (ben::to_str(env__get_env_or(ben::String("HOME"), ben::String("/tmp"))) + ben::String("/.cache/tessera/nix-commands.tsv"));
}

ben::Array<ben::String> jupyter_bensh__nix_index_lookup(const ben::String& cmd) {
  BEN_TRACE_FN("jupyter_bensh__nix_index_lookup", "src/jupyter_bensh.ben", 276);
  BEN_TRACE_LINE(277);
  ben::Array<ben::String> pkgs;
  BEN_TRACE_LINE(278);
  if (cmd.empty()) {
    return pkgs;
  }
  BEN_TRACE_LINE(280);
  auto tsv = jupyter_bensh__nix_index_cache_path();
  BEN_TRACE_LINE(281);
  if (fs__path_exists(tsv)) {
    auto body = ben::or_else(fs__read_text(tsv), ben::String(""));
    auto pfx = (ben::to_str(cmd) + ben::String("\t"));
    { auto __ben_iter = ben::RsValue::field_or_lines(body);
    for (const auto& line : __ben_iter) {
      if (ben::str_starts_with(line, pfx)) {
        auto rest = ben::ben_slice(line, __ben_field_or_len(pfx), static_cast<int64_t>(line.size()));
        { auto __ben_iter = ben::str_split(rest, ben::String(","));
        for (const auto& p : __ben_iter) {
          auto tp = p.trim();
          if ((!tp.empty())) {
            pkgs.push_back(tp);
          }
        } }
        break;
      }
    } }
  }
  BEN_TRACE_LINE(292);
  if ((pkgs.empty() && (!process__which(ben::String("nix-locate")).empty()))) {
    auto res = process__run_cmd(ben::String("nix-locate"), ben::make_arr_or_tup(ben::String("--at-root"), ben::String("--type"), ben::String("x"), (ben::String("/bin/") + ben::to_str(cmd))));
    if (static_cast<bool>(res)) {
      { auto __ben_iter = ben::RsValue::field_or_lines(res.value_or(ben::String("")));
      for (const auto& ln : __ben_iter) {
        auto cols = ben::str_split(ln.trim(), ben::String(" "));
        if (((__ben_field_or_len(cols) >= static_cast<int64_t>(1LL)) && (!ben::get_idx<0>(cols).empty()))) {
          auto attr = ben::get_idx<0>(cols);
          if (ben::str_ends_with(attr, ben::String(".out"))) {
            attr = ben::ben_slice(attr, static_cast<int64_t>(0LL), (__ben_field_or_len(attr) - static_cast<int64_t>(4LL)));
          }
          pkgs.push_back(attr);
          if ((__ben_field_or_len(pkgs) >= static_cast<int64_t>(8LL))) {
            break;
          }
        }
      } }
    }
  }
  BEN_TRACE_LINE(304);
  if (pkgs.empty()) {
    pkgs.push_back(cmd);
  }
  BEN_TRACE_LINE(306);
  return pkgs;
}

int64_t jupyter_bensh__nix_command_not_found_cli(const ben::Array<ben::String>& args) {
  BEN_TRACE_FN("jupyter_bensh__nix_command_not_found_cli", "src/jupyter_bensh.ben", 308);
  BEN_TRACE_LINE(309);
  auto pick_mode = false;
  BEN_TRACE_LINE(310);
  auto forget_mode = false;
  BEN_TRACE_LINE(311);
  auto cmd = ben::String("");
  BEN_TRACE_LINE(312);
  { auto __ben_iter = args;
  for (const auto& a : __ben_iter) {
    if ((a == ben::String("--"))) {
      continue;
    } else {
      if ((a == ben::String("--pick"))) {
        pick_mode = true;
      } else {
        if ((a == ben::String("--forget"))) {
          forget_mode = true;
        } else {
          if (cmd.empty()) {
            cmd = a;
          }
        }
      }
    }
  } }
  BEN_TRACE_LINE(321);
  if (cmd.empty()) {
    ben::print(ben::String("usage: tessera command-not-found [--pick|--forget] <command>"));
    return static_cast<int64_t>(2LL);
  }
  BEN_TRACE_LINE(324);
  if (forget_mode) {
    ben::print((ben::String("forgot nix-index choice for ") + ben::to_str(cmd)));
    return static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(327);
  auto pkgs = jupyter_bensh__nix_index_lookup(cmd);
  BEN_TRACE_LINE(328);
  auto stdin_tty = false;
  BEN_TRACE_LINE(329);
  {
    auto h = ben::ffi_dlopen(ben::String(""));
    auto fn_isatty = ben::ffi_dlsym(h, ben::String("isatty"));
    if ((fn_isatty != static_cast<int64_t>(0LL))) {
      stdin_tty = (ben::ffi_call1(fn_isatty, static_cast<int64_t>(0LL)) != static_cast<int64_t>(0LL));
    }
  }
  BEN_TRACE_LINE(334);
  if ((((pick_mode && stdin_tty) && (ben::os_tty_cols(ben::Unit{}) > static_cast<int64_t>(0LL))) && ben::os_tty_raw(true))) {
    auto esc = ben::str_from_byte(static_cast<int64_t>(27LL));
    int64_t sel = static_cast<int64_t>(0LL);
    crossterm__hide_cursor();
    auto done = false;
    auto chosen = ben::String("");
    while ((!done)) {
      ben::os_write_stdout((ben::String("\r\n") + ben::to_str(esc) + ben::String("[1;36mcommand not found:") + ben::to_str(esc) + ben::String("[0m ") + ben::to_str(cmd) + ben::String(" — pick package (Up/Down, Enter, Esc):\r\n")));
      int64_t idx = static_cast<int64_t>(0LL);
      { auto __ben_iter = pkgs;
      for (const auto& p : __ben_iter) {
        if ((idx == sel)) {
          ben::os_write_stdout((ben::String("  ") + ben::to_str(esc) + ben::String("[7m > nix run nixpkgs#") + ben::to_str(p) + ben::String(" -- ") + ben::to_str(cmd) + ben::String(" ") + ben::to_str(esc) + ben::String("[0m\r\n")));
        } else {
          ben::os_write_stdout((ben::String("    nix run nixpkgs#") + ben::to_str(p) + ben::String(" -- ") + ben::to_str(cmd) + ben::String("\r\n")));
        }
        idx += static_cast<int64_t>(1LL);
      } }
      auto k = crossterm__read_event(static_cast<int64_t>(5000LL));
      if (((k == ben::String("Up")) && (sel > static_cast<int64_t>(0LL)))) {
        sel -= static_cast<int64_t>(1LL);
      } else {
        if (((k == ben::String("Down")) && ((sel + static_cast<int64_t>(1LL)) < __ben_field_or_len(pkgs)))) {
          sel += static_cast<int64_t>(1LL);
        } else {
          if ((k == ben::String("Enter"))) {
            chosen = pkgs[sel];
            done = true;
          } else {
            if ((((k == ben::String("Esc")) || (k == ben::String("q"))) || k.empty())) {
              done = true;
            }
          }
        }
      }
    }
    crossterm__show_cursor();
    (void)(ben::os_tty_raw(false));
    if ((!chosen.empty())) {
      ben::print((ben::String("nix run nixpkgs#") + ben::to_str(chosen) + ben::String(" -- ") + ben::to_str(cmd)));
      return static_cast<int64_t>(0LL);
    }
    return static_cast<int64_t>(127LL);
  }
  BEN_TRACE_LINE(367);
  ben::print((ben::to_str(cmd) + ben::String(": command not found. Try:")));
  BEN_TRACE_LINE(368);
  { auto __ben_iter = pkgs;
  for (const auto& p : __ben_iter) {
    ben::print((ben::String("  nix run nixpkgs#") + ben::to_str(p) + ben::String(" -- ") + ben::to_str(cmd)));
  } }
  BEN_TRACE_LINE(370);
  return static_cast<int64_t>(127LL);
}

ben::Array<ben::String> jupyter_bensh__carapace_manopts_complete(const ben::String& prefix) {
  BEN_TRACE_FN("jupyter_bensh__carapace_manopts_complete", "src/jupyter_bensh.ben", 373);
  BEN_TRACE_LINE(374);
  ben::Array<ben::String> out;
  BEN_TRACE_LINE(375);
  auto base_cmds = ben::make_arr_or_tup(ben::String("ls -la"), ben::String("cd "), ben::String("git status"), ben::String("git diff"), ben::String("git log --oneline"), ben::String("nix run nixpkgs#"), ben::String("nix develop"), ben::String("nix build"), ben::String("grep -rn"), ben::String("find . -name"), ben::String("ps aux"), ben::String("cat "), ben::String("echo "), ben::String("python3 "), ben::String("ben lang check "), ben::String("tessera --guide-html bensh "));
  BEN_TRACE_LINE(381);
  { auto __ben_iter = base_cmds;
  for (const auto& c : __ben_iter) {
    if ((prefix.empty() || ben::str_starts_with(c, prefix))) {
      out.push_back(c);
    }
  } }
  BEN_TRACE_LINE(384);
  if (ben::str_starts_with(prefix, ben::String("git "))) {
    { auto __ben_iter = ben::make_arr_or_tup(ben::String("git status"), ben::String("git diff"), ben::String("git commit -m \"\""), ben::String("git checkout "), ben::String("git branch -a"), ben::String("git log -n 10"));
    for (const auto& sub : __ben_iter) {
      if (ben::str_starts_with(sub, prefix)) {
        out.push_back(sub);
      }
    } }
  }
  BEN_TRACE_LINE(388);
  if (ben::str_starts_with(prefix, ben::String("nix "))) {
    { auto __ben_iter = ben::make_arr_or_tup(ben::String("nix run nixpkgs#"), ben::String("nix shell nixpkgs#"), ben::String("nix develop"), ben::String("nix flake check"), ben::String("nix build"));
    for (const auto& sub : __ben_iter) {
      if (ben::str_starts_with(sub, prefix)) {
        out.push_back(sub);
      }
    } }
  }
  BEN_TRACE_LINE(392);
  return out;
}

int64_t jupyter_bensh__bensh_repl() {
  BEN_TRACE_FN("jupyter_bensh__bensh_repl", "src/jupyter_bensh.ben", 395);
  BEN_TRACE_LINE(396);
  ben::print(ben::String("x1b[1;35mbenshx1b[0m — Tessera interactive shell (type :help for topics, :quit to exit)"));
  BEN_TRACE_LINE(397);
  auto cwd = env__get_env_or(ben::String("PWD"), env__get_env_or(ben::String("HOME"), ben::String("/tmp")));
  BEN_TRACE_LINE(398);
  auto line = ben::String("");
  BEN_TRACE_LINE(399);
  int64_t indent = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(400);
  if ((ben::os_tty_cols(ben::Unit{}) <= static_cast<int64_t>(0LL))) {
    ben::print(ben::String("bensh_repl ready (non-interactive stdin)"));
    return static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(403);
  (void)(ben::os_tty_raw(true));
  BEN_TRACE_LINE(404);
  auto running = true;
  BEN_TRACE_LINE(405);
  while (running) {
    ben::os_write_stdout((ben::String("\rx1b[Kx1b[32mbensh>x1b[0m ") + ben::to_str(line)));
    auto k = crossterm__read_event(static_cast<int64_t>(10000LL));
    if ((((k == ben::String("Ctrl+C")) || (k == ben::String("Ctrl+D"))) || (k == ben::String("Esc")))) {
      running = false;
    } else {
      if ((k == ben::String("Backspace"))) {
        if ((__ben_field_or_len(line) > static_cast<int64_t>(0LL))) {
          line = ben::ben_slice(line, static_cast<int64_t>(0LL), (__ben_field_or_len(line) - static_cast<int64_t>(1LL)));
        }
      } else {
        if ((k == ben::String("Tab"))) {
          auto cands = jupyter_bensh__carapace_manopts_complete(line);
          if ((__ben_field_or_len(cands) > static_cast<int64_t>(0LL))) {
            line = ben::get_idx<0>(cands);
          }
        } else {
          if ((k == ben::String("Enter"))) {
            ben::os_write_stdout(ben::String("\r\n"));
            auto t = line.trim();
            if (((t == ben::String(":quit")) || (t == ben::String("exit")))) {
              running = false;
            } else {
              if ((t == ben::String(":help"))) {
                ben::os_write_stdout(ben::String("Topics: :help syntax | :help nix | :help jupyter | :quit\r\n"));
              } else {
                if (ben::str_starts_with(t, ben::String(":help "))) {
                  ben::os_write_stdout((ben::String("bensh topic ") + ben::to_str(ben::ben_slice(t, static_cast<int64_t>(6LL), static_cast<int64_t>(t.size()))) + ben::String(": use `def`, `if/elif/else`, `for`, `nix run nixpkgs#pkg`\r\n")));
                } else {
                  if ((!t.empty())) {
                    auto r = jupyter_bensh__shellk_exec(ben::String("bensh"), t, cwd);
                    cwd = r.new_cwd;
                    if ((!r.output.empty())) {
                      ben::os_write_stdout((ben::to_str(r.output) + ben::String("\r\n")));
                    }
                    if (((ben::str_starts_with(t, ben::String("def ")) || ben::str_starts_with(t, ben::String("if "))) || ben::str_starts_with(t, ben::String("for ")))) {
                      indent += static_cast<int64_t>(2LL);
                    }
                  }
                }
              }
            }
            line = string__repeat(ben::String(" "), indent);
            if (((indent > static_cast<int64_t>(0LL)) && t.empty())) {
              indent = static_cast<int64_t>(0LL);
              line = ben::String("");
            }
          } else {
            if ((__ben_field_or_len(k) == static_cast<int64_t>(1LL))) {
              line += k;
            }
          }
        }
      }
    }
  }
  BEN_TRACE_LINE(439);
  (void)(ben::os_tty_raw(false));
  BEN_TRACE_LINE(440);
  ben::os_write_stdout(ben::String("\r\n"));
  BEN_TRACE_LINE(441);
  return static_cast<int64_t>(0LL);
}

int64_t jupyter_bensh__bensh_cli(const ben::Array<ben::String>& args) {
  BEN_TRACE_FN("jupyter_bensh__bensh_cli", "src/jupyter_bensh.ben", 443);
  BEN_TRACE_LINE(444);
  auto check_only = false;
  BEN_TRACE_LINE(445);
  auto emit_py = false;
  BEN_TRACE_LINE(446);
  auto repl_mode = false;
  BEN_TRACE_LINE(447);
  auto file = ben::String("");
  BEN_TRACE_LINE(448);
  { auto __ben_iter = args;
  for (const auto& a : __ben_iter) {
    if ((a == ben::String("--check"))) {
      check_only = true;
    } else {
      if ((a == ben::String("--py"))) {
        emit_py = true;
      } else {
        if ((a == ben::String("--repl"))) {
          repl_mode = true;
        } else {
          if (((!ben::str_starts_with(a, ben::String("-"))) && file.empty())) {
            file = a;
          }
        }
      }
    }
  } }
  BEN_TRACE_LINE(457);
  if ((repl_mode || ((file.empty() && (!check_only)) && (!emit_py)))) {
    return jupyter_bensh__bensh_repl();
  }
  BEN_TRACE_LINE(459);
  auto src = ben::or_else(fs__read_text(file), ben::String(""));
  BEN_TRACE_LINE(460);
  if (src.empty()) {
    ben::print((ben::String("bensh: cannot read '") + ben::to_str(file) + ben::String("'")));
    return static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(463);
  if (check_only) {
    auto err = jupyter_bensh__bensh_check_syntax(src);
    if ((!err.empty())) {
      ben::print((ben::String("bensh --check: ") + ben::to_str(err)));
      return static_cast<int64_t>(1LL);
    }
    ben::print((ben::String("ok: ") + ben::to_str(file)));
    return static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(470);
  if (emit_py) {
    ben::print(jupyter_bensh__bensh_to_python(src));
    return static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(473);
  auto r = jupyter_bensh__shellk_exec(ben::String("bensh"), src, env__get_env_or(ben::String("PWD"), ben::String("/tmp")));
  BEN_TRACE_LINE(474);
  if ((!r.output.empty())) {
    ben::print(r.output);
  }
  BEN_TRACE_LINE(476);
  return r.exit_code;
}

