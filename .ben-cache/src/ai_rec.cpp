#include "ben_common.hpp"

ben::String ai_rec___http_post_json(const ben::String& url, const ben::String& body, const ben::String& auth_header) {
  BEN_TRACE_FN("ai_rec___http_post_json", "src/ai_rec.ben", 21);
  BEN_TRACE_LINE(22);
  ben::Array<ben::String> args = ben::make_arr_or_tup(ben::String("-sS"), ben::String("--max-time"), ben::String("12"), ben::String("-H"), ben::String("Content-Type: application/json"));
  BEN_TRACE_LINE(23);
  if ((!auth_header.empty())) {
    args.push_back(ben::String("-H"));
    args.push_back(auth_header);
  }
  BEN_TRACE_LINE(26);
  args.push_back(ben::String("-d"));
  BEN_TRACE_LINE(27);
  args.push_back(body);
  BEN_TRACE_LINE(28);
  args.push_back(url);
  BEN_TRACE_LINE(29);
  auto res = process__run_cmd(ben::String("curl"), args);
  BEN_TRACE_LINE(30);
  if (static_cast<bool>(res)) {
    return res.value_or(ben::String(""));
  }
  BEN_TRACE_LINE(32);
  return ben::String("");
}

ben::Array<ben::String> ai_rec__ai_ollama_models(const ben::String& base_url) {
  BEN_TRACE_FN("ai_rec__ai_ollama_models", "src/ai_rec.ben", 34);
  BEN_TRACE_LINE(35);
  ben::Array<ben::String> out;
  BEN_TRACE_LINE(36);
  auto root = base_url;
  BEN_TRACE_LINE(37);
  if (ben::str_ends_with(root, ben::String("/v1"))) {
    root = ben::ben_slice(root, static_cast<int64_t>(0LL), (__ben_field_or_len(root) - static_cast<int64_t>(3LL)));
  }
  BEN_TRACE_LINE(39);
  if (root.empty()) {
    root = ben::String("http://localhost:11434");
  }
  BEN_TRACE_LINE(41);
  auto res = process__run_cmd(ben::String("curl"), ben::make_arr_or_tup(ben::String("-sS"), ben::String("--max-time"), ben::String("2"), (ben::to_str(root) + ben::String("/api/tags"))));
  BEN_TRACE_LINE(42);
  if ((!static_cast<bool>(res))) {
    return out;
  }
  BEN_TRACE_LINE(44);
  auto body = res.value_or(ben::String(""));
  BEN_TRACE_LINE(45);
  { auto __ben_iter = ben::str_split(body, ben::String("\"name\":"));
  for (const auto& part : __ben_iter) {
    auto q0 = string__index_of(part, ben::String("\""));
    if ((q0 >= static_cast<int64_t>(0LL))) {
      auto rest = ben::ben_slice(part, (q0 + static_cast<int64_t>(1LL)), static_cast<int64_t>(part.size()));
      auto q1 = string__index_of(rest, ben::String("\""));
      if ((q1 > static_cast<int64_t>(0LL))) {
        out.push_back(ben::ben_slice(rest, static_cast<int64_t>(0LL), q1));
      }
    }
  } }
  BEN_TRACE_LINE(52);
  return out;
}

ben::String ai_rec__ai_chat_ask(const ben::String& provider, const ben::String& model, const ben::String& prompt) {
  BEN_TRACE_FN("ai_rec__ai_chat_ask", "src/ai_rec.ben", 55);
  BEN_TRACE_LINE(56);
  if (prompt.trim().empty()) {
    return ben::String("");
  }
  BEN_TRACE_LINE(58);
  if (((provider == ben::String("ollama")) || ben::str_starts_with(model, ben::String("ollama/")))) {
    auto mname = model;
    if (ben::str_starts_with(mname, ben::String("ollama/"))) {
      mname = ben::ben_slice(mname, static_cast<int64_t>(7LL), static_cast<int64_t>(mname.size()));
    }
    if (mname.empty()) {
      mname = ben::String("qwen3.5:4b");
    }
    auto payload = (ben::String("{\"model\":") + ben::to_str(json__quote(mname)) + ben::String(",\"messages\":[{\"role\":\"user\",\"content\":") + ben::to_str(json__quote(prompt)) + ben::String("}],\"stream\":false}"));
    auto resp = ai_rec___http_post_json(ben::String("http://localhost:11434/v1/chat/completions"), payload, ben::String(""));
    if ((!resp.empty())) {
      auto j = json__parse(resp);
      auto c = ben::or_else(Json__as_str(Json__get(j, ben::String("content"))), ben::String(""));
      if ((!c.empty())) {
        return c;
      }
    }
  }
  BEN_TRACE_LINE(71);
  if ((provider == ben::String("anthropic"))) {
    auto key = env__get_env_or(ben::String("ANTHROPIC_API_KEY"), ben::String(""));
    if (key.empty()) {
      return ben::String("Configure ANTHROPIC_API_KEY in Preferences > AI to query Anthropic.");
    }
    auto payload = (ben::String("{\"model\":\"claude-sonnet-4-20250514\",\"max_tokens\":512,\"messages\":[{\"role\":\"user\",\"content\":") + ben::to_str(json__quote(prompt)) + ben::String("}]}"));
    auto resp = ai_rec___http_post_json(ben::String("https://api.anthropic.com/v1/messages"), payload, (ben::String("x-api-key: ") + ben::to_str(key)));
    if ((!resp.empty())) {
      return resp;
    }
  }
  BEN_TRACE_LINE(79);
  if ((provider == ben::String("openai"))) {
    auto key = env__get_env_or(ben::String("OPENAI_API_KEY"), ben::String(""));
    if (key.empty()) {
      return ben::String("Configure OPENAI_API_KEY in Preferences > AI to query OpenAI.");
    }
    auto payload = (ben::String("{\"model\":\"gpt-4o-mini\",\"messages\":[{\"role\":\"user\",\"content\":") + ben::to_str(json__quote(prompt)) + ben::String("}]}"));
    auto resp = ai_rec___http_post_json(ben::String("https://api.openai.com/v1/chat/completions"), payload, (ben::String("Authorization: Bearer ") + ben::to_str(key)));
    if ((!resp.empty())) {
      return resp;
    }
  }
  BEN_TRACE_LINE(88);
  auto low = string__to_ascii_lower(prompt);
  BEN_TRACE_LINE(89);
  if ((ben::contains_any(low, ben::String("disk")) || ben::contains_any(low, ben::String("space")))) {
    return ben::String("Check disk usage with:\n```bash\ndf -h\ndu -sh * | sort -h\n```");
  }
  BEN_TRACE_LINE(91);
  if (ben::contains_any(low, ben::String("git"))) {
    return ben::String("Inspect repository status and recent commits:\n```bash\ngit status -sb && git log -n 5 --oneline\n```");
  }
  BEN_TRACE_LINE(93);
  if ((ben::contains_any(low, ben::String("port")) || ben::contains_any(low, ben::String("listen")))) {
    return ben::String("Show listening sockets:\n```bash\nss -tulpn\n```");
  }
  BEN_TRACE_LINE(95);
  return ben::String("Try running in your shell or configure Ollama (`http://localhost:11434`) in Preferences > AI.\n```bash\nls -la\n```");
}

bool ai_rec__asciicast_write(const ben::String& path, int64_t cols, int64_t rows, const ben::Array<ben::String>& lines) {
  BEN_TRACE_FN("ai_rec__asciicast_write", "src/ai_rec.ben", 98);
  BEN_TRACE_LINE(99);
  auto hdr = (ben::String("{\"version\":2,\"width\":") + ben::to_str(cols) + ben::String(",\"height\":") + ben::to_str(rows) + ben::String(",\"title\":\"Tessera Recording\"}"));
  BEN_TRACE_LINE(100);
  ben::Array<ben::String> recs = [&]() { auto _v0 = ben::move(hdr); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }();
  BEN_TRACE_LINE(101);
  int64_t t_ms = static_cast<int64_t>(100LL);
  BEN_TRACE_LINE(102);
  { auto __ben_iter = lines;
  for (const auto& ln : __ben_iter) {
    auto sec = (t_ms / static_cast<int64_t>(1000LL));
    auto ms = (t_ms % static_cast<int64_t>(1000LL));
    recs.push_back((ben::String("[") + ben::to_str(sec) + ben::String(".") + ben::to_str(ms) + ben::String(",\"o\",") + ben::to_str(json__quote((ben::to_str(ln) + ben::String("\r\n")))) + ben::String("]")));
    t_ms += static_cast<int64_t>(150LL);
  } }
  BEN_TRACE_LINE(107);
  return static_cast<bool>(fs__write_text(path, (ben::to_str(ben::str_join(recs, ben::String("\n"))) + ben::String("\n"))));
}

bool ai_rec__snapshot_canvas(int64_t canvas, const ben::String& path) {
  BEN_TRACE_FN("ai_rec__snapshot_canvas", "src/ai_rec.ben", 110);
  BEN_TRACE_LINE(111);
  if (ben::str_ends_with(path, ben::String(".png"))) {
    auto tmp_ppm = ben::String("/tmp/tessera_snap_tmp.ppm");
    if ((!ui__save_ppm(canvas, tmp_ppm))) {
      return false;
    }
    auto conv = process__which(ben::String("convert"));
    if ((!conv.empty())) {
      auto r = process__run_cmd(conv, ben::make_arr_or_tup(tmp_ppm, path));
      (void)(fs__remove_file(tmp_ppm));
      return static_cast<bool>(r);
    }
    auto ff = process__which(ben::String("ffmpeg"));
    if ((!ff.empty())) {
      auto r = process__run_cmd(ff, ben::make_arr_or_tup(ben::String("-y"), ben::String("-i"), tmp_ppm, path));
      (void)(fs__remove_file(tmp_ppm));
      return static_cast<bool>(r);
    }
    return false;
  }
  BEN_TRACE_LINE(126);
  return ui__save_ppm(canvas, path);
}

ben::Array<GuideChapter> ai_rec__bensh_guide_chapters() {
  BEN_TRACE_FN("ai_rec__bensh_guide_chapters", "src/ai_rec.ben", 128);
  BEN_TRACE_LINE(129);
  return ben::make_arr_or_tup(GuideChapter{ben::String("basics"), ben::String("1. Variables, Expressions & Printing"), ben::String("bensh uses clean indentation-based BenLang syntax with integrated shell pipelines and zero boilerplate."), ben::String("name = \"Tessera\"\ncount = 42\nprint \"$name v0.4.3 — answer is $count\""), ben::String("Tessera v0.4.3 — answer is 42")}, GuideChapter{ben::String("functions"), ben::String("2. Functions, Loops & Control Flow"), ben::String("Define typed functions with `def`, iterate arrays with `for`, and match patterns cleanly."), ben::String("def greet who:String -> String\n  \"Hello, $who!\"\n\nfor item in [\"zsh\", \"bash\", \"bensh\"]\n  print (greet item)"), ben::String("Hello, zsh!\nHello, bash!\nHello, bensh!")}, GuideChapter{ben::String("shell"), ben::String("3. Running Shell Commands & Nix Packages"), ben::String("Run commands directly or query nixpkgs via nix-index when a tool is not installed yet."), ben::String("$ git status -sb\n$ nix run nixpkgs#cowsay -- \"Pure BenLang!\""), ben::String("## main\n< Pure BenLang! >")}, GuideChapter{ben::String("notebooks"), ben::String("4. Notebooks, Cells & SQLite CSV Tables"), ben::String("Execute code cells, browse `ls` directories interactively, and inspect CSV/TSV files with SQL."), ben::String("SELECT name, size FROM t WHERE size > 1024 ORDER BY size DESC;"), ben::String("Loaded 133 rows into SQLite table `t`")});
}

ben::String ai_rec___html_escape(const ben::String& s) {
  BEN_TRACE_FN("ai_rec___html_escape", "src/ai_rec.ben", 160);
  BEN_TRACE_LINE(161);
  return string__replace(s, ben::make_arr_or_tup(ben::String("&"), ben::String("&amp;"), ben::String("<"), ben::String("&lt;"), ben::String(">"), ben::String("&gt;")));
}

ben::String ai_rec__guides_page_html(const ben::String& lang) {
  BEN_TRACE_FN("ai_rec__guides_page_html", "src/ai_rec.ben", 163);
  BEN_TRACE_LINE(164);
  auto title = ben::String("bensh Guide");
  BEN_TRACE_LINE(165);
  if ((lang == ben::String("bensh-advanced"))) {
    title = ben::String("Advanced bensh Scripting Guide");
  } else {
    if (((lang != ben::String("bensh")) && (lang != ben::String("tessh")))) {
      title = (ben::to_str(lang) + ben::String(" Guide"));
    }
  }
  BEN_TRACE_LINE(169);
  auto chaps = ai_rec__bensh_guide_chapters();
  BEN_TRACE_LINE(170);
  ben::Array<ben::String> nav_items;
  BEN_TRACE_LINE(171);
  ben::Array<ben::String> sections;
  BEN_TRACE_LINE(172);
  { auto __ben_iter = chaps;
  for (const auto& ch : __ben_iter) {
    nav_items.push_back((ben::String("<a href=\"#") + ben::to_str(ch.id) + ben::String("\">") + ben::to_str(ai_rec___html_escape(ch.title)) + ben::String("</a>")));
    sections.push_back((ben::String("<section id=\"") + ben::to_str(ch.id) + ben::String("\"><h2>") + ben::to_str(ai_rec___html_escape(ch.title)) + ben::String("</h2><p>") + ben::to_str(ai_rec___html_escape(ch.summary)) + ben::String("</p><pre class=\"bensh\">") + ben::to_str(ai_rec___html_escape(ch.code)) + ben::String("</pre><pre class=\"output\">") + ben::to_str(ai_rec___html_escape(ch.output)) + ben::String("</pre></section>")));
  } }
  BEN_TRACE_LINE(175);
  return (ben::String("<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<title>") + ben::to_str(ai_rec___html_escape(title)) + ben::String("</title>\n<style>body{margin:0;display:flex;background:#121418;color:#e4e7ec;font-family:system-ui,sans-serif}nav{width:240px;padding:20px;border-right:1px solid #262932;background:#0b0c0f}nav a{display:block;color:#9eb3d6;text-decoration:none;padding:6px 0}main{flex:1;max-width:860px;padding:32px}pre{background:#181b21;padding:14px;border-radius:8px;overflow:auto;border:1px solid #2a2e38}pre.output{background:#0d0f13;color:#8fcf7a}</style>\n</head>\n<body>\n<nav><h3>") + ben::to_str(ai_rec___html_escape(title)) + ben::String("</h3>\n") + ben::to_str(ben::str_join(nav_items, ben::String("\n"))) + ben::String("\n</nav>\n<main><h1>") + ben::to_str(ai_rec___html_escape(title)) + ben::String("</h1>\n") + ben::to_str(ben::str_join(sections, ben::String("\n"))) + ben::String("\n</main>\n</body>\n</html>\n"));
}

