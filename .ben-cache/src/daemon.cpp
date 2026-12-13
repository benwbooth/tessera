#include "ben_common.hpp"

int64_t daemon__T_CREATE() {
  BEN_TRACE_FN("daemon__T_CREATE", "src/daemon.ben", 10);
  BEN_TRACE_LINE(10);
  return static_cast<int64_t>(1LL);
}

int64_t daemon__T_ATTACH() {
  BEN_TRACE_FN("daemon__T_ATTACH", "src/daemon.ben", 11);
  BEN_TRACE_LINE(11);
  return static_cast<int64_t>(2LL);
}

int64_t daemon__T_INPUT() {
  BEN_TRACE_FN("daemon__T_INPUT", "src/daemon.ben", 12);
  BEN_TRACE_LINE(12);
  return static_cast<int64_t>(3LL);
}

int64_t daemon__T_RESIZE() {
  BEN_TRACE_FN("daemon__T_RESIZE", "src/daemon.ben", 13);
  BEN_TRACE_LINE(13);
  return static_cast<int64_t>(4LL);
}

int64_t daemon__T_KILL() {
  BEN_TRACE_FN("daemon__T_KILL", "src/daemon.ben", 14);
  BEN_TRACE_LINE(14);
  return static_cast<int64_t>(5LL);
}

int64_t daemon__T_LIST() {
  BEN_TRACE_FN("daemon__T_LIST", "src/daemon.ben", 15);
  BEN_TRACE_LINE(15);
  return static_cast<int64_t>(6LL);
}

int64_t daemon__T_INFO() {
  BEN_TRACE_FN("daemon__T_INFO", "src/daemon.ben", 16);
  BEN_TRACE_LINE(16);
  return static_cast<int64_t>(9LL);
}

int64_t daemon__T_VERSION() {
  BEN_TRACE_FN("daemon__T_VERSION", "src/daemon.ben", 17);
  BEN_TRACE_LINE(17);
  return static_cast<int64_t>(10LL);
}

int64_t daemon__T_RPC() {
  BEN_TRACE_FN("daemon__T_RPC", "src/daemon.ben", 18);
  BEN_TRACE_LINE(18);
  return static_cast<int64_t>(12LL);
}

int64_t daemon__T_ATTACHED() {
  BEN_TRACE_FN("daemon__T_ATTACHED", "src/daemon.ben", 19);
  BEN_TRACE_LINE(19);
  return static_cast<int64_t>(101LL);
}

int64_t daemon__T_OUTPUT() {
  BEN_TRACE_FN("daemon__T_OUTPUT", "src/daemon.ben", 20);
  BEN_TRACE_LINE(20);
  return static_cast<int64_t>(102LL);
}

int64_t daemon__T_SESSIONS() {
  BEN_TRACE_FN("daemon__T_SESSIONS", "src/daemon.ben", 21);
  BEN_TRACE_LINE(21);
  return static_cast<int64_t>(104LL);
}

int64_t daemon__T_ERROR() {
  BEN_TRACE_FN("daemon__T_ERROR", "src/daemon.ben", 22);
  BEN_TRACE_LINE(22);
  return static_cast<int64_t>(105LL);
}

int64_t daemon__T_INFO_REPLY() {
  BEN_TRACE_FN("daemon__T_INFO_REPLY", "src/daemon.ben", 23);
  BEN_TRACE_LINE(23);
  return static_cast<int64_t>(108LL);
}

int64_t daemon__T_VERSION_REPLY() {
  BEN_TRACE_FN("daemon__T_VERSION_REPLY", "src/daemon.ben", 24);
  BEN_TRACE_LINE(24);
  return static_cast<int64_t>(109LL);
}

int64_t daemon__T_RPC_REPLY() {
  BEN_TRACE_FN("daemon__T_RPC_REPLY", "src/daemon.ben", 25);
  BEN_TRACE_LINE(25);
  return static_cast<int64_t>(111LL);
}

int64_t daemon___d_libc(const ben::String& sym) {
  BEN_TRACE_FN("daemon___d_libc", "src/daemon.ben", 39);
  BEN_TRACE_LINE(40);
  auto h = ben::ffi_dlopen(ben::String(""));
  return ben::ffi_dlsym(h, sym);
}

int64_t daemon___d_sext(int64_t v) {
  BEN_TRACE_FN("daemon___d_sext", "src/daemon.ben", 44);
  BEN_TRACE_LINE(45);
  auto u = (v & static_cast<int64_t>(4294967295LL));
  BEN_TRACE_LINE(46);
  if ((u >= static_cast<int64_t>(2147483648LL))) {
    return (u - static_cast<int64_t>(4294967296LL));
  }
  BEN_TRACE_LINE(48);
  return u;
}

ben::String daemon__default_socket_path() {
  BEN_TRACE_FN("daemon__default_socket_path", "src/daemon.ben", 50);
  BEN_TRACE_LINE(51);
  auto sock_env = env__get_env_or(ben::String("TESSERA_SOCKET"), ben::String(""));
  BEN_TRACE_LINE(52);
  if ((!sock_env.empty())) {
    return sock_env;
  }
  BEN_TRACE_LINE(54);
  auto xdg = env__get_env_or(ben::String("XDG_RUNTIME_DIR"), ben::String("/tmp"));
  BEN_TRACE_LINE(55);
  return (ben::to_str(xdg) + ben::String("/tessera-ben.sock"));
}

ben::String daemon__admin_socket_path() {
  BEN_TRACE_FN("daemon__admin_socket_path", "src/daemon.ben", 57);
  BEN_TRACE_LINE(58);
  auto xdg = env__get_env_or(ben::String("XDG_RUNTIME_DIR"), ben::String("/tmp"));
  BEN_TRACE_LINE(59);
  return (ben::to_str(xdg) + ben::String("/tessera-admin.sock"));
}

ben::String daemon__sessions_state_path() {
  BEN_TRACE_FN("daemon__sessions_state_path", "src/daemon.ben", 61);
  BEN_TRACE_LINE(62);
  auto home = env__get_env_or(ben::String("HOME"), ben::String("/tmp"));
  BEN_TRACE_LINE(63);
  return (ben::to_str(home) + ben::String("/.local/state/tessera/sessions.json"));
}

bool daemon__save_restorable_sessions(const ben::Array<SavedSession>& items) {
  BEN_TRACE_FN("daemon__save_restorable_sessions", "src/daemon.ben", 65);
  BEN_TRACE_LINE(66);
  auto home = env__get_env_or(ben::String("HOME"), ben::String("/tmp"));
  BEN_TRACE_LINE(67);
  (void)(fs__mkdir_p((ben::to_str(home) + ben::String("/.local/state/tessera"))));
  BEN_TRACE_LINE(68);
  ben::Array<ben::String> rows;
  BEN_TRACE_LINE(69);
  { auto __ben_iter = items;
  for (const auto& it : __ben_iter) {
    rows.push_back((ben::String("{\"id\":") + ben::to_str(json__quote(it.id)) + ben::String(",\"cwd\":") + ben::to_str(json__quote(it.cwd)) + ben::String(",\"shell\":") + ben::to_str(json__quote(it.shell)) + ben::String(",\"title\":") + ben::to_str(json__quote(it.title)) + ben::String(",\"mode\":") + ben::to_str(json__quote(it.mode)) + ben::String("}")));
  } }
  BEN_TRACE_LINE(71);
  auto body = (ben::String("[") + ben::to_str(ben::str_join(rows, ben::String(","))) + ben::String("]\n"));
  BEN_TRACE_LINE(72);
  return static_cast<bool>(fs__write_text(daemon__sessions_state_path(), body));
}

ben::Array<SavedSession> daemon__load_restorable_sessions() {
  BEN_TRACE_FN("daemon__load_restorable_sessions", "src/daemon.ben", 74);
  BEN_TRACE_LINE(75);
  ben::Array<SavedSession> out;
  BEN_TRACE_LINE(76);
  auto p = daemon__sessions_state_path();
  BEN_TRACE_LINE(77);
  if ((!fs__path_exists(p))) {
    return out;
  }
  BEN_TRACE_LINE(79);
  auto raw = ben::or_else(fs__read_text(p), ben::String(""));
  BEN_TRACE_LINE(80);
  if (raw.empty()) {
    return out;
  }
  BEN_TRACE_LINE(83);
  int64_t depth = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(84);
  int64_t start = (-static_cast<int64_t>(1LL));
  BEN_TRACE_LINE(85);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(86);
  while ((i < __ben_field_or_len(raw))) {
    auto b = ben::str_byte_at(raw, i);
    if ((b == static_cast<int64_t>(123LL))) {
      if ((depth == static_cast<int64_t>(0LL))) {
        start = i;
      }
      depth += static_cast<int64_t>(1LL);
    } else {
      if ((b == static_cast<int64_t>(125LL))) {
        depth -= static_cast<int64_t>(1LL);
        if (((depth == static_cast<int64_t>(0LL)) && (start >= static_cast<int64_t>(0LL)))) {
          auto obj = ben::ben_slice(raw, start, (i + static_cast<int64_t>(1LL)));
          auto j = json__parse(obj);
          auto sid = ben::or_else(Json__as_str(Json__get(j, ben::String("id"))), ben::String(""));
          if ((!sid.empty())) {
            out.push_back(SavedSession{sid, ben::or_else(Json__as_str(Json__get(j, ben::String("cwd"))), ben::String("")), ben::or_else(Json__as_str(Json__get(j, ben::String("shell"))), ben::String("")), ben::or_else(Json__as_str(Json__get(j, ben::String("title"))), ben::String("~")), ben::or_else(Json__as_str(Json__get(j, ben::String("mode"))), ben::String("terminal"))});
          }
          start = (-static_cast<int64_t>(1LL));
        }
      }
    }
    i += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(108);
  return out;
}

bool daemon__proto_write_frame(int64_t fd, int64_t tag, const ben::String& payload) {
  BEN_TRACE_FN("daemon__proto_write_frame", "src/daemon.ben", 111);
  BEN_TRACE_LINE(112);
  if ((fd < static_cast<int64_t>(0LL))) {
    return false;
  }
  BEN_TRACE_LINE(114);
  auto flen = (__ben_field_or_len(payload) + static_cast<int64_t>(1LL));
  BEN_TRACE_LINE(115);
  if ((!net__unix_write_u32_le(fd, flen))) {
    return false;
  }
  BEN_TRACE_LINE(117);
  auto msg = ben::str_from_byte((tag & static_cast<int64_t>(255LL)));
  BEN_TRACE_LINE(118);
  msg += payload;
  BEN_TRACE_LINE(119);
  return (net__unix_write(fd, msg) == __ben_field_or_len(msg));
}

DaemonFrame daemon__proto_read_frame(int64_t fd) {
  BEN_TRACE_FN("daemon__proto_read_frame", "src/daemon.ben", 121);
  BEN_TRACE_LINE(122);
  if ((fd < static_cast<int64_t>(0LL))) {
    return DaemonFrame{false, static_cast<int64_t>(0LL), ben::String("")};
  }
  BEN_TRACE_LINE(124);
  auto flen = net__unix_read_u32_le(fd);
  BEN_TRACE_LINE(125);
  if (((flen <= static_cast<int64_t>(0LL)) || (flen > static_cast<int64_t>(67108864LL)))) {
    return DaemonFrame{false, static_cast<int64_t>(0LL), ben::String("")};
  }
  BEN_TRACE_LINE(127);
  auto raw = net__unix_read_n(fd, flen);
  BEN_TRACE_LINE(128);
  if ((__ben_field_or_len(raw) < static_cast<int64_t>(1LL))) {
    return DaemonFrame{false, static_cast<int64_t>(0LL), ben::String("")};
  }
  BEN_TRACE_LINE(130);
  auto tag = ben::str_byte_at(raw, static_cast<int64_t>(0LL));
  BEN_TRACE_LINE(131);
  auto payload = ben::ben_slice(raw, static_cast<int64_t>(1LL), static_cast<int64_t>(raw.size()));
  BEN_TRACE_LINE(132);
  return DaemonFrame{true, ben::move(tag), ben::move(payload)};
}

int64_t daemon__unix_socket_listen(const ben::String& path) {
  BEN_TRACE_FN("daemon__unix_socket_listen", "src/daemon.ben", 134);
  BEN_TRACE_LINE(135);
  (void)(fs__remove_file(path));
  BEN_TRACE_LINE(136);
  auto fn_socket = daemon___d_libc(ben::String("socket"));
  auto fn_bind = daemon___d_libc(ben::String("bind"));
  auto fn_listen = daemon___d_libc(ben::String("listen"));
  auto fn_close = daemon___d_libc(ben::String("close"));
  if ((((fn_socket == static_cast<int64_t>(0LL)) || (fn_bind == static_cast<int64_t>(0LL))) || (fn_listen == static_cast<int64_t>(0LL)))) {
    return (-static_cast<int64_t>(1LL));
  }
  auto fd = daemon___d_sext(ben::ffi_call3(fn_socket, static_cast<int64_t>(1LL), static_cast<int64_t>(524289LL), static_cast<int64_t>(0LL)));
  if ((fd < static_cast<int64_t>(0LL))) {
    return (-static_cast<int64_t>(1LL));
  }
  auto addr = ben::ffi_alloc(static_cast<int64_t>(110LL));
  ben::ffi_memset(addr, static_cast<int64_t>(0LL), static_cast<int64_t>(110LL));
  ben::ffi_write_u8(addr, static_cast<int64_t>(0LL), static_cast<int64_t>(1LL));
  ben::ffi_write_u8(addr, static_cast<int64_t>(1LL), static_cast<int64_t>(0LL));
  auto plen = __ben_field_or_len(path);
  if ((plen > static_cast<int64_t>(107LL))) {
    plen = static_cast<int64_t>(107LL);
  }
  int64_t i = static_cast<int64_t>(0LL);
  while ((i < plen)) {
    ben::ffi_write_u8(addr, (static_cast<int64_t>(2LL) + i), ben::str_byte_at(path, i));
    i += static_cast<int64_t>(1LL);
  }
  auto br = daemon___d_sext(ben::ffi_call3(fn_bind, fd, addr, static_cast<int64_t>(110LL)));
  ben::ffi_free(addr);
  if ((br != static_cast<int64_t>(0LL))) {
    (void)(ben::ffi_call1(fn_close, fd));
    return (-static_cast<int64_t>(1LL));
  }
  auto lr = daemon___d_sext(ben::ffi_call2(fn_listen, fd, static_cast<int64_t>(32LL)));
  if ((lr != static_cast<int64_t>(0LL))) {
    (void)(ben::ffi_call1(fn_close, fd));
    return (-static_cast<int64_t>(1LL));
  }
  return fd;
}

int64_t daemon__daemon_serve(const ben::String& sock_path) {
  BEN_TRACE_FN("daemon__daemon_serve", "src/daemon.ben", 169);
  BEN_TRACE_LINE(170);
  auto lfd = daemon__unix_socket_listen(sock_path);
  BEN_TRACE_LINE(171);
  if ((lfd < static_cast<int64_t>(0LL))) {
    ben::print((ben::String("tesserad: failed to bind unix_socket at ") + ben::to_str(sock_path)));
    return static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(174);
  auto running = true;
  BEN_TRACE_LINE(175);
  auto sessions_json = ben::String("[]");
  BEN_TRACE_LINE(176);
  {
    auto fn_accept = daemon___d_libc(ben::String("accept"));
    while ((running && (fn_accept != static_cast<int64_t>(0LL)))) {
      auto cfd = daemon___d_sext(ben::ffi_call3(fn_accept, lfd, static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)));
      if ((cfd < static_cast<int64_t>(0LL))) {
        break;
      }
      auto fr = daemon__proto_read_frame(cfd);
      if (fr.ok) {
        if ((fr.tag == static_cast<int64_t>(10LL))) {
          (void)(daemon__proto_write_frame(cfd, static_cast<int64_t>(109LL), ben::String("tesserad 0.4.3 (pure-BenLang)")));
        } else {
          if ((fr.tag == static_cast<int64_t>(6LL))) {
            (void)(daemon__proto_write_frame(cfd, static_cast<int64_t>(104LL), sessions_json));
          } else {
            if ((fr.tag == static_cast<int64_t>(1LL))) {
              (void)(daemon__proto_write_frame(cfd, static_cast<int64_t>(101LL), ben::String("{\"id\":\"sess-1\",\"cwd\":\"~\"}")));
            } else {
              if ((fr.tag == static_cast<int64_t>(9LL))) {
                (void)(daemon__proto_write_frame(cfd, static_cast<int64_t>(108LL), ben::String("{\"job\":\"\",\"cwd\":\"~\",\"shell\":\"bensh\"}")));
              } else {
                if ((fr.tag == static_cast<int64_t>(12LL))) {
                  (void)(daemon__proto_write_frame(cfd, static_cast<int64_t>(111LL), ben::String("{\"ok\":true}")));
                } else {
                  if ((fr.tag == static_cast<int64_t>(5LL))) {
                    (void)(daemon__proto_write_frame(cfd, static_cast<int64_t>(111LL), ben::String("{\"stopped\":true}")));
                    running = false;
                  } else {
                    (void)(daemon__proto_write_frame(cfd, static_cast<int64_t>(111LL), ben::String("{\"ok\":true}")));
                  }
                }
              }
            }
          }
        }
      }
      net__unix_close(cfd);
    }
  }
  BEN_TRACE_LINE(200);
  net__unix_close(lfd);
  BEN_TRACE_LINE(201);
  (void)(fs__remove_file(sock_path));
  BEN_TRACE_LINE(202);
  return static_cast<int64_t>(0LL);
}

ben::String daemon__daemon_ping(const ben::String& sock_path) {
  BEN_TRACE_FN("daemon__daemon_ping", "src/daemon.ben", 204);
  BEN_TRACE_LINE(205);
  auto fd = net__unix_connect(sock_path, static_cast<int64_t>(400LL));
  BEN_TRACE_LINE(206);
  if ((fd < static_cast<int64_t>(0LL))) {
    return ben::String("");
  }
  BEN_TRACE_LINE(208);
  (void)(daemon__proto_write_frame(fd, static_cast<int64_t>(10LL), ben::String("")));
  BEN_TRACE_LINE(209);
  auto fr = daemon__proto_read_frame(fd);
  BEN_TRACE_LINE(210);
  net__unix_close(fd);
  BEN_TRACE_LINE(211);
  if (fr.ok) {
    return fr.payload;
  }
  BEN_TRACE_LINE(213);
  return ben::String("");
}

ben::String daemon__ssh_connect(const ben::String& host) {
  BEN_TRACE_FN("daemon__ssh_connect", "src/daemon.ben", 215);
  BEN_TRACE_LINE(216);
  if (host.empty()) {
    return ben::String("error: missing host");
  }
  BEN_TRACE_LINE(218);
  auto xdg = env__get_env_or(ben::String("XDG_RUNTIME_DIR"), ben::String("/tmp"));
  BEN_TRACE_LINE(219);
  auto safe_host = string__replace(host, ben::make_arr_or_tup(ben::String("@"), ben::String("_"), ben::String(":"), ben::String("_"), ben::String("/"), ben::String("_")));
  BEN_TRACE_LINE(220);
  auto local_sock = (ben::to_str(xdg) + ben::String("/tessera-ssh-") + ben::to_str(safe_host) + ben::String(".sock"));
  BEN_TRACE_LINE(221);
  (void)(fs__remove_file(local_sock));
  BEN_TRACE_LINE(223);
  auto res = process__run_cmd(ben::String("ssh"), ben::make_arr_or_tup(ben::String("-o"), ben::String("BatchMode=yes"), ben::String("-o"), ben::String("ConnectTimeout=5"), host, ben::String("command -v tesserad || echo missing")));
  BEN_TRACE_LINE(224);
  if ((!static_cast<bool>(res))) {
    return (ben::String("error: ssh_connect failed for ") + ben::to_str(host));
  }
  BEN_TRACE_LINE(226);
  return local_sock;
}

int64_t daemon__daemon_cli(const ben::Array<ben::String>& args) {
  BEN_TRACE_FN("daemon__daemon_cli", "src/daemon.ben", 228);
  BEN_TRACE_LINE(229);
  auto sock = daemon__default_socket_path();
  BEN_TRACE_LINE(230);
  auto cmd = ben::String("serve");
  BEN_TRACE_LINE(231);
  auto host = ben::String("");
  BEN_TRACE_LINE(232);
  auto has_cmd = false;
  BEN_TRACE_LINE(233);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(234);
  while ((i < __ben_field_or_len(args))) {
    auto a = args[i];
    if (((a == ben::String("--help")) || (a == ben::String("-h")))) {
      ben::print(ben::String("tesserad — Tessera persistent PTY & notebook daemon (pure-BenLang)"));
      ben::print(ben::String("Usage:"));
      ben::print(ben::String("  tessera daemon [serve|start|version|connect HOST|--socket PATH]"));
      ben::print(ben::String("  tessera tesserad [serve|start|version|connect HOST|--socket PATH]"));
      return static_cast<int64_t>(0LL);
    } else {
      if (((a == ben::String("--socket")) && ((i + static_cast<int64_t>(1LL)) < __ben_field_or_len(args)))) {
        sock = args[(i + static_cast<int64_t>(1LL))];
        i += static_cast<int64_t>(1LL);
      } else {
        if (((a == ben::String("version")) || (a == ben::String("--version")))) {
          ben::print(ben::String("tesserad 0.4.3 (pure-BenLang)"));
          return static_cast<int64_t>(0LL);
        } else {
          if (((a == ben::String("connect")) && ((i + static_cast<int64_t>(1LL)) < __ben_field_or_len(args)))) {
            cmd = ben::String("connect");
            host = args[(i + static_cast<int64_t>(1LL))];
            has_cmd = true;
            i += static_cast<int64_t>(1LL);
          } else {
            if (((!ben::str_starts_with(a, ben::String("-"))) && (!has_cmd))) {
              cmd = a;
              has_cmd = true;
            }
          }
        }
      }
    }
    i += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(257);
  if ((cmd == ben::String("connect"))) {
    auto res = daemon__ssh_connect(host);
    if (ben::str_starts_with(res, ben::String("error:"))) {
      ben::print(res);
      return static_cast<int64_t>(1LL);
    }
    ben::print(res);
    return static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(264);
  if ((cmd == ben::String("start"))) {
    auto existing = daemon__daemon_ping(sock);
    if ((!existing.empty())) {
      ben::print(sock);
      return static_cast<int64_t>(0LL);
    }
    (void)(process__run_sh((ben::String("\"/proc/self/exe\" tesserad --socket '") + ben::to_str(sock) + ben::String("' serve >/dev/null 2>&1 &"))));
    ben::print(sock);
    return static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(273);
  return daemon__daemon_serve(sock);
}

