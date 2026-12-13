#include "ben_common.hpp"

ben::String files_csv___ext_lower(const ben::String& name) {
  BEN_TRACE_FN("files_csv___ext_lower", "src/files_csv.ben", 31);
  BEN_TRACE_LINE(32);
  auto parts = ben::str_split(name, ben::String("."));
  BEN_TRACE_LINE(33);
  if ((__ben_field_or_len(parts) < static_cast<int64_t>(2LL))) {
    return ben::String("");
  }
  BEN_TRACE_LINE(35);
  return string__to_ascii_lower(parts[(__ben_field_or_len(parts) - static_cast<int64_t>(1LL))]);
}

ben::String files_csv__detect_language(const ben::String& path, const ben::String& content) {
  BEN_TRACE_FN("files_csv__detect_language", "src/files_csv.ben", 38);
  BEN_TRACE_LINE(39);
  auto base = string__to_ascii_lower(fs__basename(path));
  BEN_TRACE_LINE(40);
  if ((base == ben::String("dockerfile"))) {
    return ben::String("dockerfile");
  }
  BEN_TRACE_LINE(42);
  if ((base == ben::String("makefile"))) {
    return ben::String("makefile");
  }
  BEN_TRACE_LINE(44);
  if ((((base == ben::String("cargo.toml")) || (base == ben::String("build.toml"))) || ben::str_ends_with(base, ben::String(".toml")))) {
    return ben::String("toml");
  }
  BEN_TRACE_LINE(46);
  auto ext = files_csv___ext_lower(base);
  BEN_TRACE_LINE(47);
  if ((((ext == ben::String("ben")) || (ext == ben::String("tsh"))) || (ext == ben::String("bensh")))) {
    return ben::String("bensh");
  }
  BEN_TRACE_LINE(49);
  if ((ext == ben::String("rs"))) {
    return ben::String("rust");
  }
  BEN_TRACE_LINE(51);
  if ((ext == ben::String("py"))) {
    return ben::String("python");
  }
  BEN_TRACE_LINE(53);
  if ((((ext == ben::String("sh")) || (ext == ben::String("bash"))) || (ext == ben::String("zsh")))) {
    return ben::String("bash");
  }
  BEN_TRACE_LINE(55);
  if (((ext == ben::String("js")) || (ext == ben::String("mjs")))) {
    return ben::String("javascript");
  }
  BEN_TRACE_LINE(57);
  if (((ext == ben::String("ts")) || (ext == ben::String("tsx")))) {
    return ben::String("typescript");
  }
  BEN_TRACE_LINE(59);
  if (((ext == ben::String("json")) || (ext == ben::String("ipynb")))) {
    return ben::String("json");
  }
  BEN_TRACE_LINE(61);
  if ((ext == ben::String("md"))) {
    return ben::String("markdown");
  }
  BEN_TRACE_LINE(63);
  if (((ext == ben::String("csv")) || (ext == ben::String("tsv")))) {
    return ben::String("csv");
  }
  BEN_TRACE_LINE(65);
  if ((ext == ben::String("sql"))) {
    return ben::String("sql");
  }
  BEN_TRACE_LINE(67);
  if (((ext == ben::String("c")) || (ext == ben::String("h")))) {
    return ben::String("c");
  }
  BEN_TRACE_LINE(69);
  if ((((ext == ben::String("cpp")) || (ext == ben::String("hpp"))) || (ext == ben::String("cc")))) {
    return ben::String("cpp");
  }
  BEN_TRACE_LINE(71);
  if (((ext == ben::String("html")) || (ext == ben::String("htm")))) {
    return ben::String("html");
  }
  BEN_TRACE_LINE(73);
  if ((ext == ben::String("qml"))) {
    return ben::String("qml");
  }
  BEN_TRACE_LINE(75);
  if ((ext == ben::String("nix"))) {
    return ben::String("nix");
  }
  BEN_TRACE_LINE(77);
  if (ben::str_starts_with(content, ben::String("#!"))) {
    if (ben::contains_any(content, ben::String("python"))) {
      return ben::String("python");
    }
    if (((ben::contains_any(content, ben::String("bash")) || ben::contains_any(content, ben::String("/sh"))) || ben::contains_any(content, ben::String("zsh")))) {
      return ben::String("bash");
    }
  }
  BEN_TRACE_LINE(82);
  if ((ben::contains_any(content, ben::String("def ")) && ben::contains_any(content, ben::String("->")))) {
    return ben::String("bensh");
  }
  BEN_TRACE_LINE(84);
  if ((ben::contains_any(content, ben::String("fn ")) && ben::contains_any(content, ben::String("let ")))) {
    return ben::String("rust");
  }
  BEN_TRACE_LINE(86);
  return ben::String("text");
}

bool files_csv__tree_sitter_available() {
  BEN_TRACE_FN("files_csv__tree_sitter_available", "src/files_csv.ben", 88);
  BEN_TRACE_LINE(89);
  auto h = ben::ffi_dlopen(ben::String("libtree-sitter.so"));
  if ((h == static_cast<int64_t>(0LL))) {
    return false;
  }
  auto s = ben::ffi_dlsym(h, ben::String("ts_parser_new"));
  return (s != static_cast<int64_t>(0LL));
}

ben::String files_csv___format_size(int64_t sz, bool is_dir) {
  BEN_TRACE_FN("files_csv___format_size", "src/files_csv.ben", 96);
  BEN_TRACE_LINE(97);
  if (is_dir) {
    return ben::String("-");
  }
  BEN_TRACE_LINE(99);
  if ((sz < static_cast<int64_t>(1024LL))) {
    return (ben::to_str(sz) + ben::String(" B"));
  }
  BEN_TRACE_LINE(101);
  if ((sz < static_cast<int64_t>(1048576LL))) {
    return (ben::to_str((sz / static_cast<int64_t>(1024LL))) + ben::String(" K"));
  }
  BEN_TRACE_LINE(103);
  return (ben::to_str((sz / static_cast<int64_t>(1048576LL))) + ben::String(" M"));
}

ben::String files_csv___file_kind(const ben::String& name, bool is_dir) {
  BEN_TRACE_FN("files_csv___file_kind", "src/files_csv.ben", 105);
  BEN_TRACE_LINE(106);
  if (is_dir) {
    return ben::String("folder");
  }
  BEN_TRACE_LINE(108);
  auto ext = files_csv___ext_lower(name);
  BEN_TRACE_LINE(109);
  if ((((((ext == ben::String("png")) || (ext == ben::String("jpg"))) || (ext == ben::String("jpeg"))) || (ext == ben::String("svg"))) || (ext == ben::String("webp")))) {
    return ben::String("image");
  }
  BEN_TRACE_LINE(111);
  if (((ext == ben::String("csv")) || (ext == ben::String("tsv")))) {
    return ben::String("table");
  }
  BEN_TRACE_LINE(113);
  if ((((ext == ben::String("md")) || (ext == ben::String("txt"))) || (ext == ben::String("rst")))) {
    return ben::String("text");
  }
  BEN_TRACE_LINE(115);
  if ((((((ext == ben::String("json")) || (ext == ben::String("toml"))) || (ext == ben::String("yaml"))) || (ext == ben::String("yml"))) || (ext == ben::String("nix")))) {
    return ben::String("config");
  }
  BEN_TRACE_LINE(117);
  if (((((((((ext == ben::String("ben")) || (ext == ben::String("rs"))) || (ext == ben::String("py"))) || (ext == ben::String("sh"))) || (ext == ben::String("cpp"))) || (ext == ben::String("js"))) || (ext == ben::String("ts"))) || (ext == ben::String("qml")))) {
    return ben::String("code");
  }
  BEN_TRACE_LINE(119);
  return ben::String("file");
}

ben::Array<FileEntry> files_csv__list_directory_entries(const ben::String& dir, bool show_hidden, bool folders_first) {
  BEN_TRACE_FN("files_csv__list_directory_entries", "src/files_csv.ben", 122);
  BEN_TRACE_LINE(123);
  ben::Array<FileEntry> entries;
  BEN_TRACE_LINE(124);
  auto target = dir;
  BEN_TRACE_LINE(125);
  if (target.empty()) {
    target = env__get_env_or(ben::String("HOME"), ben::String("/tmp"));
  }
  BEN_TRACE_LINE(127);
  auto res = process__run_cmd(ben::String("ls"), ben::make_arr_or_tup(ben::String("-lA"), ben::String("--time-style=long-iso"), target));
  BEN_TRACE_LINE(128);
  if (static_cast<bool>(res)) {
    { auto __ben_iter = ben::RsValue::field_or_lines(res.value_or(ben::String("")));
    for (const auto& raw_ln : __ben_iter) {
      auto ln = raw_ln.trim();
      if ((ln.empty() || ben::str_starts_with(ln, ben::String("total ")))) {
        continue;
      }
      ben::Array<ben::String> cols;
      { auto __ben_iter = ben::str_split(ln, ben::String(" "));
      for (const auto& tok : __ben_iter) {
        if ((!tok.empty())) {
          cols.push_back(tok);
        }
      } }
      if ((__ben_field_or_len(cols) >= static_cast<int64_t>(8LL))) {
        auto perms = ben::get_idx<0>(cols);
        auto owner = ben::get_idx<2>(cols);
        auto group = ben::get_idx<3>(cols);
        auto sz = string__parse_i64(ben::get_idx<4>(cols), static_cast<int64_t>(0LL));
        auto mod_dt = (ben::to_str(ben::get_idx<5>(cols)) + ben::String(" ") + ben::to_str(cols[static_cast<int64_t>(6LL)]));
        auto name = cols[static_cast<int64_t>(7LL)];
        int64_t ci = static_cast<int64_t>(8LL);
        while ((ci < __ben_field_or_len(cols))) {
          if ((cols[ci] == ben::String("->"))) {
            break;
          }
          name = (ben::to_str(name) + ben::String(" ") + ben::to_str(cols[ci]));
          ci += static_cast<int64_t>(1LL);
        }
        if (((!show_hidden) && ben::str_starts_with(name, ben::String(".")))) {
          continue;
        }
        auto is_dir = ben::str_starts_with(perms, ben::String("d"));
        auto is_link = ben::str_starts_with(perms, ben::String("l"));
        auto full_p = (ben::to_str(target) + ben::String("/") + ben::to_str(name));
        if ((target == ben::String("/"))) {
          full_p = (ben::String("/") + ben::to_str(name));
        }
        auto disp_name = name;
        if ((is_dir && (!ben::str_ends_with(disp_name, ben::String("/"))))) {
          disp_name = (ben::to_str(disp_name) + ben::String("/"));
        }
        entries.push_back(FileEntry{disp_name, full_p, is_dir, is_link, sz, files_csv___format_size(sz, is_dir), mod_dt, perms, owner, group, files_csv___file_kind(name, is_dir)});
      }
    } }
  } else {
    { auto __ben_iter = fs__list_dir(target);
    for (const auto& name : __ben_iter) {
      if (((!show_hidden) && ben::str_starts_with(name, ben::String(".")))) {
        continue;
      }
      entries.push_back(FileEntry{name, (ben::to_str(target) + ben::String("/") + ben::to_str(name)), false, false, static_cast<int64_t>(0LL), ben::String("-"), ben::String(""), ben::String("-rw-r--r--"), env__get_env_or(ben::String("USER"), ben::String("ben")), ben::String("users"), files_csv___file_kind(name, false)});
    } }
  }
  BEN_TRACE_LINE(191);
  if (folders_first) {
    ben::Array<FileEntry> dirs;
    ben::Array<FileEntry> files;
    { auto __ben_iter = entries;
    for (const auto& e : __ben_iter) {
      if ((e.is_dir || e.is_link)) {
        dirs.push_back(e);
      } else {
        files.push_back(e);
      }
    } }
    { auto __ben_iter = files;
    for (const auto& f : __ben_iter) {
      dirs.push_back(f);
    } }
    return dirs;
  }
  BEN_TRACE_LINE(202);
  return entries;
}

ben::Array<ben::String> files_csv___csv_split_line(const ben::String& line, const ben::String& delim) {
  BEN_TRACE_FN("files_csv___csv_split_line", "src/files_csv.ben", 204);
  BEN_TRACE_LINE(205);
  ben::Array<ben::String> fields;
  BEN_TRACE_LINE(206);
  auto cur = ben::String("");
  BEN_TRACE_LINE(207);
  auto in_q = false;
  BEN_TRACE_LINE(208);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(209);
  auto db = ben::str_byte_at(delim, static_cast<int64_t>(0LL));
  BEN_TRACE_LINE(210);
  while ((i < __ben_field_or_len(line))) {
    auto b = ben::str_byte_at(line, i);
    if (in_q) {
      if ((b == static_cast<int64_t>(34LL))) {
        if ((((i + static_cast<int64_t>(1LL)) < __ben_field_or_len(line)) && (ben::str_byte_at(line, (i + static_cast<int64_t>(1LL))) == static_cast<int64_t>(34LL)))) {
          cur += ben::String("\"");
          i += static_cast<int64_t>(2LL);
          continue;
        }
        in_q = false;
      } else {
        cur += ben::str_from_byte(b);
      }
    } else {
      if ((b == static_cast<int64_t>(34LL))) {
        in_q = true;
      } else {
        if ((b == db)) {
          fields.push_back(cur);
          cur = ben::String("");
        } else {
          cur += ben::str_from_byte(b);
        }
      }
    }
    i += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(230);
  fields.push_back(ben::move(cur));
  BEN_TRACE_LINE(231);
  return fields;
}

ben::String files_csv___csv_ident(const ben::String& s) {
  BEN_TRACE_FN("files_csv___csv_ident", "src/files_csv.ben", 233);
  BEN_TRACE_LINE(234);
  auto r = string__replace(s, ben::make_arr_or_tup(ben::String("\""), ben::String("\"\"")));
  BEN_TRACE_LINE(235);
  return (ben::String("\"") + ben::to_str(r) + ben::String("\""));
}

CsvTableData files_csv__csv_table_load(const ben::String& path, const ben::String& filter_q, const ben::String& custom_sql) {
  BEN_TRACE_FN("files_csv__csv_table_load", "src/files_csv.ben", 238);
  BEN_TRACE_LINE(239);
  auto raw = ben::or_else(fs__read_text(path), ben::String(""));
  BEN_TRACE_LINE(240);
  if (raw.empty()) {
    return CsvTableData{path, {}, {}, static_cast<int64_t>(0LL), custom_sql, filter_q, (ben::String("Cannot read ") + ben::to_str(path))};
  }
  BEN_TRACE_LINE(242);
  auto delim = ben::String(",");
  BEN_TRACE_LINE(243);
  if (ben::str_ends_with(string__to_ascii_lower(path), ben::String(".tsv"))) {
    delim = ben::String("\t");
  }
  BEN_TRACE_LINE(245);
  auto lines = ben::RsValue::field_or_lines(raw);
  BEN_TRACE_LINE(246);
  if ((__ben_field_or_len(lines) == static_cast<int64_t>(0LL))) {
    return CsvTableData{path, {}, {}, static_cast<int64_t>(0LL), custom_sql, filter_q, ben::String("Empty file")};
  }
  BEN_TRACE_LINE(248);
  auto cols = files_csv___csv_split_line(ben::get_idx<0>(lines), delim);
  BEN_TRACE_LINE(249);
  if ((__ben_field_or_len(cols) == static_cast<int64_t>(0LL))) {
    return CsvTableData{path, {}, {}, static_cast<int64_t>(0LL), custom_sql, filter_q, ben::String("No columns")};
  }
  BEN_TRACE_LINE(252);
  auto db_path = (ben::String("/tmp/tessera_csv_") + ben::to_str(ben::os_monotonic_ms(ben::Unit{})) + ben::String(".db"));
  BEN_TRACE_LINE(253);
  auto db = sqlite__open(db_path);
  BEN_TRACE_LINE(254);
  if ((!sqlite__is_open(db))) {
    return CsvTableData{path, cols, {}, static_cast<int64_t>(0LL), custom_sql, filter_q, ben::String("sqlite_open failed")};
  }
  BEN_TRACE_LINE(257);
  ben::Array<ben::String> col_defs = [&]() { auto _v0 = ben::String("_row INTEGER"); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }();
  BEN_TRACE_LINE(258);
  { auto __ben_iter = cols;
  for (const auto& c : __ben_iter) {
    col_defs.push_back((ben::to_str(files_csv___csv_ident(c)) + ben::String(" TEXT")));
  } }
  BEN_TRACE_LINE(260);
  (void)(sqlite__exec(db, (ben::String("CREATE TABLE t (") + ben::to_str(ben::str_join(col_defs, ben::String(", "))) + ben::String(");"))));
  BEN_TRACE_LINE(261);
  (void)(sqlite__exec(db, ben::String("BEGIN;")));
  BEN_TRACE_LINE(262);
  int64_t ri = static_cast<int64_t>(1LL);
  BEN_TRACE_LINE(263);
  while (((ri < __ben_field_or_len(lines)) && (ri < static_cast<int64_t>(2000LL)))) {
    auto ln = lines[ri].trim();
    if ((!ln.empty())) {
      auto vals = files_csv___csv_split_line(lines[ri], delim);
      ben::Array<ben::String> qvals = [&]() { auto _v0 = ben::to_str(ri); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }();
      int64_t ci = static_cast<int64_t>(0LL);
      while ((ci < __ben_field_or_len(cols))) {
        auto v = ben::String("");
        if ((ci < __ben_field_or_len(vals))) {
          v = vals[ci];
        }
        qvals.push_back(sqlite__sql_quote(v));
        ci += static_cast<int64_t>(1LL);
      }
      (void)(sqlite__exec(db, (ben::String("INSERT INTO t VALUES (") + ben::to_str(ben::str_join(qvals, ben::String(", "))) + ben::String(");"))));
    }
    ri += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(277);
  (void)(sqlite__exec(db, ben::String("COMMIT;")));
  BEN_TRACE_LINE(279);
  auto sql = custom_sql.trim();
  BEN_TRACE_LINE(280);
  if (sql.empty()) {
    auto where_clause = ben::String("");
    if ((!filter_q.trim().empty())) {
      ben::Array<ben::String> likes;
      auto fq = sqlite__sql_quote((ben::String("%") + ben::to_str(filter_q.trim()) + ben::String("%")));
      { auto __ben_iter = cols;
      for (const auto& c : __ben_iter) {
        likes.push_back((ben::to_str(files_csv___csv_ident(c)) + ben::String(" LIKE ") + ben::to_str(fq)));
      } }
      where_clause = (ben::String(" WHERE ") + ben::to_str(ben::str_join(likes, ben::String(" OR "))));
    }
    ben::Array<ben::String> sel_cols;
    { auto __ben_iter = cols;
    for (const auto& c : __ben_iter) {
      sel_cols.push_back(files_csv___csv_ident(c));
    } }
    sql = (ben::String("SELECT ") + ben::to_str(ben::str_join(sel_cols, ben::String(", "))) + ben::String(" FROM t") + ben::to_str(where_clause) + ben::String(" LIMIT 200;"));
  }
  BEN_TRACE_LINE(293);
  auto rows = sqlite__query(db, sql);
  BEN_TRACE_LINE(294);
  sqlite__close(db);
  BEN_TRACE_LINE(295);
  (void)(fs__remove_file(db_path));
  BEN_TRACE_LINE(296);
  return CsvTableData{path, ben::move(cols), ben::move(rows), (ri - static_cast<int64_t>(1LL)), ben::move(sql), filter_q, ben::String("")};
}

