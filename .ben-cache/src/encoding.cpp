#include "ben_common.hpp"

ben::String encoding___hex_char(int64_t n) {
  BEN_TRACE_FN("encoding___hex_char", "/home/ben/src/benos/benlang/stdlib/encoding.ben", 5);
  BEN_TRACE_LINE(6);
  auto digits = ben::String("0123456789abcdef");
  BEN_TRACE_LINE(7);
  return ben::str_from_byte(ben::str_byte_at(digits, (n & static_cast<int64_t>(15LL))));
}

ben::String encoding__hex_encode(const ben::String& s) {
  BEN_TRACE_FN("encoding__hex_encode", "/home/ben/src/benos/benlang/stdlib/encoding.ben", 9);
  BEN_TRACE_LINE(10);
  auto n = __ben_field_or_len(s);
  BEN_TRACE_LINE(11);
  auto out = ben::String("");
  BEN_TRACE_LINE(12);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(13);
  while ((i < n)) {
    auto b = ben::str_byte_at(s, i);
    out += encoding___hex_char(((b >> static_cast<int64_t>(4LL)) & static_cast<int64_t>(15LL)));
    out += encoding___hex_char((b & static_cast<int64_t>(15LL)));
    i += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(18);
  return out;
}

ben::String encoding___b64_char(int64_t idx) {
  BEN_TRACE_FN("encoding___b64_char", "/home/ben/src/benos/benlang/stdlib/encoding.ben", 20);
  BEN_TRACE_LINE(21);
  auto tbl = ben::String("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/");
  BEN_TRACE_LINE(22);
  return ben::str_from_byte(ben::str_byte_at(tbl, (idx & static_cast<int64_t>(63LL))));
}

ben::String encoding__base64_encode(const ben::String& s) {
  BEN_TRACE_FN("encoding__base64_encode", "/home/ben/src/benos/benlang/stdlib/encoding.ben", 24);
  BEN_TRACE_LINE(25);
  auto n = __ben_field_or_len(s);
  BEN_TRACE_LINE(26);
  auto out = ben::String("");
  BEN_TRACE_LINE(27);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(28);
  while ((i < n)) {
    auto a = ben::str_byte_at(s, i);
    int64_t b = static_cast<int64_t>(0LL);
    if (((i + static_cast<int64_t>(1LL)) < n)) {
      b = ben::str_byte_at(s, (i + static_cast<int64_t>(1LL)));
    }
    int64_t c = static_cast<int64_t>(0LL);
    if (((i + static_cast<int64_t>(2LL)) < n)) {
      c = ben::str_byte_at(s, (i + static_cast<int64_t>(2LL)));
    }
    auto triple = (((a << static_cast<int64_t>(16LL)) | (b << static_cast<int64_t>(8LL))) | c);
    out += encoding___b64_char(((triple >> static_cast<int64_t>(18LL)) & static_cast<int64_t>(63LL)));
    out += encoding___b64_char(((triple >> static_cast<int64_t>(12LL)) & static_cast<int64_t>(63LL)));
    if (((i + static_cast<int64_t>(1LL)) < n)) {
      out += encoding___b64_char(((triple >> static_cast<int64_t>(6LL)) & static_cast<int64_t>(63LL)));
    } else {
      out += ben::String("=");
    }
    if (((i + static_cast<int64_t>(2LL)) < n)) {
      out += encoding___b64_char((triple & static_cast<int64_t>(63LL)));
    } else {
      out += ben::String("=");
    }
    i += static_cast<int64_t>(3LL);
  }
  BEN_TRACE_LINE(48);
  return out;
}

int64_t encoding___b64_val(int64_t c) {
  BEN_TRACE_FN("encoding___b64_val", "/home/ben/src/benos/benlang/stdlib/encoding.ben", 50);
  BEN_TRACE_LINE(51);
  if (((c >= static_cast<int64_t>(65LL)) && (c <= static_cast<int64_t>(90LL)))) {
    return (c - static_cast<int64_t>(65LL));
  }
  BEN_TRACE_LINE(53);
  if (((c >= static_cast<int64_t>(97LL)) && (c <= static_cast<int64_t>(122LL)))) {
    return ((c - static_cast<int64_t>(97LL)) + static_cast<int64_t>(26LL));
  }
  BEN_TRACE_LINE(55);
  if (((c >= static_cast<int64_t>(48LL)) && (c <= static_cast<int64_t>(57LL)))) {
    return ((c - static_cast<int64_t>(48LL)) + static_cast<int64_t>(52LL));
  }
  BEN_TRACE_LINE(57);
  if ((c == static_cast<int64_t>(43LL))) {
    return static_cast<int64_t>(62LL);
  }
  BEN_TRACE_LINE(59);
  return ([&]() { if ((c == static_cast<int64_t>(47LL))) { return static_cast<int64_t>(63LL);
} }() - static_cast<int64_t>(1LL));
}

ben::Result<ben::String, ParseError> encoding__base64_decode(const ben::String& s) {
  BEN_TRACE_FN("encoding__base64_decode", "/home/ben/src/benos/benlang/stdlib/encoding.ben", 63);
  BEN_TRACE_LINE(64);
  auto n = __ben_field_or_len(s);
  BEN_TRACE_LINE(65);
  auto out = ben::String("");
  BEN_TRACE_LINE(66);
  int64_t acc = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(67);
  int64_t bits = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(68);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(69);
  while ((i < n)) {
    auto c = ben::str_byte_at(s, i);
    if (((((c == static_cast<int64_t>(61LL)) || (c == static_cast<int64_t>(10LL))) || (c == static_cast<int64_t>(13LL))) || (c == static_cast<int64_t>(32LL)))) {
      i += static_cast<int64_t>(1LL);
      continue;
    }
    auto v = encoding___b64_val(c);
    if ((v < static_cast<int64_t>(0LL))) {
      return __ben_try_err(ben::String("invalid base64"));
    }
    acc = ((acc << static_cast<int64_t>(6LL)) | v);
    bits += static_cast<int64_t>(6LL);
    if ((bits >= static_cast<int64_t>(8LL))) {
      bits -= static_cast<int64_t>(8LL);
      out += ben::str_from_byte(((acc >> bits) & static_cast<int64_t>(255LL)));
    }
    i += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(83);
  return out;
}

int64_t encoding___ror32(int64_t x, int64_t n) {
  BEN_TRACE_FN("encoding___ror32", "/home/ben/src/benos/benlang/stdlib/encoding.ben", 85);
  BEN_TRACE_LINE(86);
  auto u = (x & static_cast<int64_t>(4294967295LL));
  BEN_TRACE_LINE(87);
  return (((u >> n) | ((u << (static_cast<int64_t>(32LL) - n)) & static_cast<int64_t>(4294967295LL))) & static_cast<int64_t>(4294967295LL));
}

ben::Array<int64_t> encoding___sha256_k() {
  BEN_TRACE_FN("encoding___sha256_k", "/home/ben/src/benos/benlang/stdlib/encoding.ben", 89);
  BEN_TRACE_LINE(90);
  return ben::make_arr_or_tup(static_cast<int64_t>(0x428a2f98LL), static_cast<int64_t>(0x71374491LL), static_cast<int64_t>(0xb5c0fbcfLL), static_cast<int64_t>(0xe9b5dba5LL), static_cast<int64_t>(0x3956c25bLL), static_cast<int64_t>(0x59f111f1LL), static_cast<int64_t>(0x923f82a4LL), static_cast<int64_t>(0xab1c5ed5LL), static_cast<int64_t>(0xd807aa98LL), static_cast<int64_t>(0x12835b01LL), static_cast<int64_t>(0x243185beLL), static_cast<int64_t>(0x550c7dc3LL), static_cast<int64_t>(0x72be5d74LL), static_cast<int64_t>(0x80deb1feLL), static_cast<int64_t>(0x9bdc06a7LL), static_cast<int64_t>(0xc19bf174LL), static_cast<int64_t>(0xe49b69c1LL), static_cast<int64_t>(0xefbe4786LL), static_cast<int64_t>(0x0fc19dc6LL), static_cast<int64_t>(0x240ca1ccLL), static_cast<int64_t>(0x2de92c6fLL), static_cast<int64_t>(0x4a7484aaLL), static_cast<int64_t>(0x5cb0a9dcLL), static_cast<int64_t>(0x76f988daLL), static_cast<int64_t>(0x983e5152LL), static_cast<int64_t>(0xa831c66dLL), static_cast<int64_t>(0xb00327c8LL), static_cast<int64_t>(0xbf597fc7LL), static_cast<int64_t>(0xc6e00bf3LL), static_cast<int64_t>(0xd5a79147LL), static_cast<int64_t>(0x06ca6351LL), static_cast<int64_t>(0x14292967LL), static_cast<int64_t>(0x27b70a85LL), static_cast<int64_t>(0x2e1b2138LL), static_cast<int64_t>(0x4d2c6dfcLL), static_cast<int64_t>(0x53380d13LL), static_cast<int64_t>(0x650a7354LL), static_cast<int64_t>(0x766a0abbLL), static_cast<int64_t>(0x81c2c92eLL), static_cast<int64_t>(0x92722c85LL), static_cast<int64_t>(0xa2bfe8a1LL), static_cast<int64_t>(0xa81a664bLL), static_cast<int64_t>(0xc24b8b70LL), static_cast<int64_t>(0xc76c51a3LL), static_cast<int64_t>(0xd192e819LL), static_cast<int64_t>(0xd6990624LL), static_cast<int64_t>(0xf40e3585LL), static_cast<int64_t>(0x106aa070LL), static_cast<int64_t>(0x19a4c116LL), static_cast<int64_t>(0x1e376c08LL), static_cast<int64_t>(0x2748774cLL), static_cast<int64_t>(0x34b0bcb5LL), static_cast<int64_t>(0x391c0cb3LL), static_cast<int64_t>(0x4ed8aa4aLL), static_cast<int64_t>(0x5b9cca4fLL), static_cast<int64_t>(0x682e6ff3LL), static_cast<int64_t>(0x748f82eeLL), static_cast<int64_t>(0x78a5636fLL), static_cast<int64_t>(0x84c87814LL), static_cast<int64_t>(0x8cc70208LL), static_cast<int64_t>(0x90befffaLL), static_cast<int64_t>(0xa4506cebLL), static_cast<int64_t>(0xbef9a3f7LL), static_cast<int64_t>(0xc67178f2LL));
}

ben::String encoding__sha256_hex(const ben::String& s) {
  BEN_TRACE_FN("encoding__sha256_hex", "/home/ben/src/benos/benlang/stdlib/encoding.ben", 102);
  BEN_TRACE_LINE(103);
  auto k_tbl = encoding___sha256_k();
  BEN_TRACE_LINE(104);
  int64_t m32 = static_cast<int64_t>(4294967295LL);
  BEN_TRACE_LINE(105);
  auto h = ben::make_arr_or_tup(static_cast<int64_t>(0x6a09e667LL), static_cast<int64_t>(0xbb67ae85LL), static_cast<int64_t>(0x3c6ef372LL), static_cast<int64_t>(0xa54ff53aLL), static_cast<int64_t>(0x510e527fLL), static_cast<int64_t>(0x9b05688cLL), static_cast<int64_t>(0x1f83d9abLL), static_cast<int64_t>(0x5be0cd19LL));
  BEN_TRACE_LINE(106);
  auto n = __ben_field_or_len(s);
  BEN_TRACE_LINE(107);
  auto padded = ((((n + static_cast<int64_t>(9LL)) + static_cast<int64_t>(63LL)) / static_cast<int64_t>(64LL)) * static_cast<int64_t>(64LL));
  BEN_TRACE_LINE(108);
  ben::Array<int64_t> msg;
  BEN_TRACE_LINE(109);
  int64_t idx = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(110);
  while ((idx < padded)) {
    if ((idx < n)) {
      msg.push_back(ben::str_byte_at(s, idx));
    } else {
      if ((idx == n)) {
        msg.push_back(static_cast<int64_t>(128LL));
      } else {
        msg.push_back(static_cast<int64_t>(0LL));
      }
    }
    idx += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(118);
  auto bitlen = (n * static_cast<int64_t>(8LL));
  BEN_TRACE_LINE(119);
  int64_t bi = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(120);
  while ((bi < static_cast<int64_t>(8LL))) {
    msg.set(((padded - static_cast<int64_t>(1LL)) - bi), ((bitlen >> (bi * static_cast<int64_t>(8LL))) & static_cast<int64_t>(255LL)));
    bi += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(123);
  int64_t off = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(124);
  while ((off < padded)) {
    ben::Array<int64_t> w;
    int64_t wi = static_cast<int64_t>(0LL);
    while ((wi < static_cast<int64_t>(16LL))) {
      auto word = (((((msg[(off + (wi * static_cast<int64_t>(4LL)))] << static_cast<int64_t>(24LL)) | (msg[((off + (wi * static_cast<int64_t>(4LL))) + static_cast<int64_t>(1LL))] << static_cast<int64_t>(16LL))) | (msg[((off + (wi * static_cast<int64_t>(4LL))) + static_cast<int64_t>(2LL))] << static_cast<int64_t>(8LL))) | msg[((off + (wi * static_cast<int64_t>(4LL))) + static_cast<int64_t>(3LL))]) & m32);
      w.push_back(word);
      wi += static_cast<int64_t>(1LL);
    }
    while ((wi < static_cast<int64_t>(64LL))) {
      auto w15 = w[(wi - static_cast<int64_t>(15LL))];
      auto w2 = w[(wi - static_cast<int64_t>(2LL))];
      auto s0 = ((encoding___ror32(w15, static_cast<int64_t>(7LL)) ^ encoding___ror32(w15, static_cast<int64_t>(18LL))) ^ (w15 >> static_cast<int64_t>(3LL)));
      auto s1 = ((encoding___ror32(w2, static_cast<int64_t>(17LL)) ^ encoding___ror32(w2, static_cast<int64_t>(19LL))) ^ (w2 >> static_cast<int64_t>(10LL)));
      w.push_back(((((w[(wi - static_cast<int64_t>(16LL))] + s0) + w[(wi - static_cast<int64_t>(7LL))]) + s1) & m32));
      wi += static_cast<int64_t>(1LL);
    }
    auto a = ben::get_idx<0>(h);
    auto b = ben::get_idx<1>(h);
    auto c = ben::get_idx<2>(h);
    auto d = ben::get_idx<3>(h);
    auto e = ben::get_idx<4>(h);
    auto f = ben::get_idx<5>(h);
    auto g = h[static_cast<int64_t>(6LL)];
    auto hh = h[static_cast<int64_t>(7LL)];
    int64_t r = static_cast<int64_t>(0LL);
    while ((r < static_cast<int64_t>(64LL))) {
      auto big_s1 = ((encoding___ror32(e, static_cast<int64_t>(6LL)) ^ encoding___ror32(e, static_cast<int64_t>(11LL))) ^ encoding___ror32(e, static_cast<int64_t>(25LL)));
      auto ch = ((e & f) ^ ((e ^ m32) & g));
      auto t1 = (((((hh + big_s1) + ch) + k_tbl[r]) + w[r]) & m32);
      auto big_s0 = ((encoding___ror32(a, static_cast<int64_t>(2LL)) ^ encoding___ror32(a, static_cast<int64_t>(13LL))) ^ encoding___ror32(a, static_cast<int64_t>(22LL)));
      auto maj = (((a & b) ^ (a & c)) ^ (b & c));
      auto t2 = ((big_s0 + maj) & m32);
      hh = g;
      g = f;
      f = e;
      e = ((d + t1) & m32);
      d = c;
      c = b;
      b = a;
      a = ((t1 + t2) & m32);
      r += static_cast<int64_t>(1LL);
    }
    h.set(static_cast<int64_t>(0LL), ((ben::get_idx<0>(h) + a) & m32));
    h.set(static_cast<int64_t>(1LL), ((ben::get_idx<1>(h) + b) & m32));
    h.set(static_cast<int64_t>(2LL), ((ben::get_idx<2>(h) + c) & m32));
    h.set(static_cast<int64_t>(3LL), ((ben::get_idx<3>(h) + d) & m32));
    h.set(static_cast<int64_t>(4LL), ((ben::get_idx<4>(h) + e) & m32));
    h.set(static_cast<int64_t>(5LL), ((ben::get_idx<5>(h) + f) & m32));
    h.set(static_cast<int64_t>(6LL), ((h[static_cast<int64_t>(6LL)] + g) & m32));
    h.set(static_cast<int64_t>(7LL), ((h[static_cast<int64_t>(7LL)] + hh) & m32));
    off += static_cast<int64_t>(64LL);
  }
  BEN_TRACE_LINE(172);
  auto out = ben::String("");
  BEN_TRACE_LINE(173);
  int64_t hi = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(174);
  while ((hi < static_cast<int64_t>(8LL))) {
    auto hv = h[hi];
    int64_t hj = static_cast<int64_t>(0LL);
    while ((hj < static_cast<int64_t>(8LL))) {
      out += encoding___hex_char(((hv >> ((static_cast<int64_t>(7LL) - hj) * static_cast<int64_t>(4LL))) & static_cast<int64_t>(15LL)));
      hj += static_cast<int64_t>(1LL);
    }
    hi += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(181);
  return out;
}

ben::String encoding__b64_enc(const ben::String& s) {
  BEN_TRACE_FN("encoding__b64_enc", "/home/ben/src/benos/benlang/stdlib/encoding.ben", 183);
  BEN_TRACE_LINE(183);
  return encoding__base64_encode(s);
}

ben::Result<ben::String, ParseError> encoding__b64_dec(const ben::String& s) {
  BEN_TRACE_FN("encoding__b64_dec", "/home/ben/src/benos/benlang/stdlib/encoding.ben", 184);
  BEN_TRACE_LINE(184);
  return encoding__base64_decode(s);
}

ben::String encoding__to_hex(const ben::String& s) {
  BEN_TRACE_FN("encoding__to_hex", "/home/ben/src/benos/benlang/stdlib/encoding.ben", 185);
  BEN_TRACE_LINE(185);
  return encoding__hex_encode(s);
}

ben::String encoding__sha256(const ben::String& s) {
  BEN_TRACE_FN("encoding__sha256", "/home/ben/src/benos/benlang/stdlib/encoding.ben", 186);
  BEN_TRACE_LINE(186);
  return encoding__sha256_hex(s);
}

