//! Compile-and-run tests, and macro hygiene.
use pyo3::prelude::*;

use crate::runner::tests::{check_one, get, repr, run};

#[test]
fn barewords_and_variables() {
    let (ns, out) = run("name = world\nprint hello $name");
    assert_eq!(out, "hello world\n");
    assert_eq!(get::<String>(&ns, "name"), "world");
}

#[test]
fn application_binds_tighter() {
    let (_, out) = run("def fib [n]\n  if $n < 2\n    $n\n  else\n    fib ($n - 1) + fib ($n - 2)\nprint (fib 15)");
    assert_eq!(out, "610\n");
}

#[test]
fn implicit_return_and_if_value() {
    let (ns, _) = run("def sign [n]\n  if $n < 0\n    'neg'\n  elif $n == 0\n    'zero'\n  else\n    'pos'\nr = [(sign -1) (sign 0) (sign 3)]");
    assert_eq!(repr(&ns, "r"), "['neg', 'zero', 'pos']");
}

/// Sets as Nix's: lazy values, rec, inherit, a.b paths, {…} parameters,
/// fix and overlays, call_package.
#[test]
fn lazy_sets() {
    let (ns, _) = run(concat!(
        "s =\n  bad = (1 / 0)\n  ok = 1\n",
        "a = $s.ok\n",
        "r = rec\n  x = 1\n  y = $x + 1\n  z = [$x $y]\n",
        "b = $r.z\n",
        "version = 7\n",
        "t =\n  version = $version\n  meta.description = hi\n  meta.license = mit\n",
        "c = [$t.version $t.meta.description $t.meta.license]\n",
        "u = {p=1 q=(2 + 3)}\n",
        "d = [$u.p $u.q]\n",
        "v = rec {p=4 q=($p * 2)}\n",
        "e = $v.q\n",
        "w =\n  inherit version\n  inherit $r x y\n",
        "f = [$w.version $w.x $w.y]\n",
        "m = $w | {version=8}\n",
        "g = [$m.version $w.version $m.x]\n",
        "def name_of [args] = $args.name\n",
        "h = name_of\n  name = hello\n  junk = (1 / 0)\n",
        "def add [{x y=2 ...}] = $x + $y\n",
        "i = (add x=1 other=9)\n",
        "def base [self] =\n  a = 1\n  b = $self.a + 1\n",
        "j = (fix $base).b\n",
        "def over [final] [prev] =\n  a = 10\n",
        "k = (lib.apply_overlays $base $over).b\n",
        "pkgs = {x=3 y=4}\n",
        "l = (call_package $pkgs $add)\n",
        "loop_ = rec\n  a = $a\n",
        "n = bool ($loop_.a)?\n",
        "def mk [n] =\n  double = $n * 2\n  inherit n\n",
        "o = (mk 21).double\n",
        "q = (lib.attr_names $t)\n",
        "x2 = fn [n] =\n  sum = $n + 1\n",
        "y2 = ($x2 2).sum\n",
    ));
    assert_eq!(get::<i64>(&ns, "a"), 1);
    assert_eq!(repr(&ns, "b"), "[1, 2]");
    assert_eq!(repr(&ns, "c"), "[7, 'hi', 'mit']");
    assert_eq!(repr(&ns, "d"), "[1, 5]");
    assert_eq!(get::<i64>(&ns, "e"), 8);
    assert_eq!(repr(&ns, "f"), "[7, 1, 2]");
    assert_eq!(repr(&ns, "g"), "[8, 7, 1]");
    assert_eq!(get::<String>(&ns, "h"), "hello");
    assert_eq!(get::<i64>(&ns, "i"), 3);
    assert_eq!(get::<i64>(&ns, "j"), 2);
    assert_eq!(get::<i64>(&ns, "k"), 11);
    assert_eq!(get::<i64>(&ns, "l"), 7);
    assert!(!get::<bool>(&ns, "n"));
    assert_eq!(get::<i64>(&ns, "o"), 42);
    assert_eq!(repr(&ns, "q"), "['meta', 'version']");
    assert_eq!(get::<i64>(&ns, "y2"), 3);
    for (src, why) in [("s =\n  a = 1\n  a = 2", "set twice"), ("s =\n  inherit", "inherit a b")] {
        let e = check_one(src);
        assert!(e.iter().any(|x| x.3.contains(why)), "{src}: {e:?}");
    }
}

/// --check --types: a checker's problem comes back on the tessh line and
/// column it came from. (Skipped where neither ty nor pyright is installed.)
#[test]
fn type_check_maps_back() {
    let Some(which) = ["ty", "pyright"].into_iter().find(|c| crate::runtime::which(c).is_some()) else { return };
    let _g = crate::runner::tests::LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = "def area [w:int h:int] -> int\n  $w * $h\nx: int = (area 2 3)\ny: str = (area 2 3)\nfiles = (ls)\nprint (len $files) (first [1 2])\n";
    let d = Python::attach(|py| crate::types::type_check(py, src, "t.tsh", Some(which))).unwrap();
    assert_eq!(d.len(), 1, "{d:?}");
    assert_eq!((d[0].line, d[0].col), (4, 10), "{d:?}");
    // (Top-level await, tessh's: checked as an async body, no complaint.)
    let d = Python::attach(|py| crate::types::type_check(py, "import asyncio\nawait (asyncio.sleep 0)\nn: int = 1\n", "t.tsh", Some(which))).unwrap();
    assert!(d.is_empty(), "{d:?}");
}

/// {…} parameters take a set and read its names lazily; with $set opens one.
#[test]
fn lazy_args_and_with() {
    let (ns, _) = run(concat!(
        "def pkg [{lib cc unused ...}] = \"$lib-$cc\"\n",
        "ps = {lib=L cc=C unused=(1 / 0)}\n",
        "a = (call_package $ps $pkg)\n",
        "def g [{a b=($a * 2)}] = $b\n",
        "b = (g a=5)\n",
        "c = (g {a=1 b=3})\n",
        "def h [{a **all}] = (len $all)\n",
        "d = (h a=1)\n",
        "e = bool (g)?\n",
        "f = bool (g a=1 z=2)?\n",
        "k = fn [{n}] ($n + 1)\n",
        "m = ($k n=1)\n",
        "def module [{config ...}] =\n  enable = True\n  port = if $config.enable then 80 else 0\n",
        "conf = (fix (fn [self] (module config=$self)))\n",
        "o = $conf.port\n",
        "lib2 = {licenses={mit=MIT}}\n",
        "meta = with $lib2\n  license = $licenses.mit\n",
        "q = $meta.license\n",
        "x = 1\n",
        "s2 = {x=2 y=3}\n",
        "with $s2\n  r = [$x $y]\n",
        "import threading\n",
        "lk = (threading.Lock)\n",
        "with $lk\n  t = ($lk.locked)\n",
        "args = (lib.function_args $g)\n",
        "u = [$args.a $args.b]\n",
        "def rcp [{fetch}] =\n  src = (fetch \"x\")\n",
        "v = (rcp fetch=(fn [u] \"got $u\")).src\n",
        "def rcp2 {fetch} =\n  src = fetch \"y\"\n",
        "v2 = (rcp2 fetch=(fn [u] \"got $u\")).src\n",
        "f2 = fn {a b=2} ($a + $b)\n",
        "v3 = $f2 a=10\n",
        "def bare_add a:int b=5 -> int\n  return ($a + $b)\n",
        "def zero -> int\n  return 42\n",
        "v4 = (bare_add 3) + (zero)\n",
    ));
    assert_eq!(get::<String>(&ns, "a"), "L-C");
    assert_eq!(get::<i64>(&ns, "b"), 10);
    assert_eq!(get::<i64>(&ns, "c"), 3);
    assert_eq!(get::<i64>(&ns, "d"), 1);
    assert!(!get::<bool>(&ns, "e"));
    assert!(!get::<bool>(&ns, "f"));
    assert_eq!(get::<i64>(&ns, "m"), 2);
    assert_eq!(get::<i64>(&ns, "o"), 80);
    assert_eq!(get::<String>(&ns, "q"), "MIT");
    assert_eq!(repr(&ns, "r"), "[1, 3]");
    assert!(get::<bool>(&ns, "t"));
    assert_eq!(repr(&ns, "u"), "[False, True]");
    assert_eq!(get::<String>(&ns, "v"), "got x");
    assert_eq!(get::<String>(&ns, "v2"), "got y");
    assert_eq!(get::<i64>(&ns, "v3"), 12);
    assert_eq!(get::<i64>(&ns, "v4"), 50);
}

#[test]
fn triple_quote_dedent() {
    let (ns, _) = run(concat!(
        "who = \"benix\"\n",
        "a = \"\"\"\n    hello $who\n      indented\n  \"\"\"\n",
        "b = '''\n      line1\n        line2\n    '''\n",
        "c = \"\"\"inline $who\"\"\"\n",
    ));
    assert_eq!(get::<String>(&ns, "a"), "hello benix\n  indented\n");
    assert_eq!(get::<String>(&ns, "b"), "line1\n  line2\n");
    assert_eq!(get::<String>(&ns, "c"), "inline benix");
}

/// def f [a] [b], fn [a] [b]: a group at a time, more applied to the value.
#[test]
fn currying() {
    let (ns, _) = run(concat!(
        "def add [a] [b] = $a + $b\n",
        "inc = (add 1)\n",
        "a = ($inc 41)\n",
        "b = (add 2 3)\n",
        "def vol [x y] [z]\n  $x * $y * $z\n",
        "c = ((vol 2 3) 4)\n",
        "d = (vol 2 3 4)\n",
        "e = (list (map (add 10) [1 2]))\n",
        "mul = fn [a] [b] ($a * $b)\n",
        "f = (($mul 6) 7)\n",
        "def twice [f] [x] = $f ($f $x)\n",
        "g = (twice (add 3) 1)\n",
        "h = ((curry $max 2) 4 9)\n",
        "i = ((curry $pow) 2 10)\n",
    ));
    assert_eq!(get::<i64>(&ns, "a"), 42);
    assert_eq!(get::<i64>(&ns, "b"), 5);
    assert_eq!(get::<i64>(&ns, "c"), 24);
    assert_eq!(get::<i64>(&ns, "d"), 24);
    assert_eq!(repr(&ns, "e"), "[11, 12]");
    assert_eq!(get::<i64>(&ns, "f"), 42);
    assert_eq!(get::<i64>(&ns, "g"), 7);
    assert_eq!(get::<i64>(&ns, "h"), 9);
    assert_eq!(get::<i64>(&ns, "i"), 1024);
    for (src, why) in [
        ("def f [a=1] [b] = 1", "plain names"),
        ("def f [*a] [b] = 1", "plain names"),
        ("def f [] [b] = 1", "a parameter or more"),
        ("async def f [a] [b] = 1", "isn't curried"),
    ] {
        let e = check_one(src);
        assert!(e.iter().any(|x| x.3.contains(why)), "{src}: {e:?}");
    }
}

/// A def calling itself last is a loop: no stack to run out of.
#[test]
fn tail_calls_loop() {
    let (ns, _) = run(concat!(
        "def count [n acc]\n  if $n == 0\n    $acc\n  else\n    count ($n - 1) ($acc + 1)\n",
        "a = (count 100000 0)\n",
        "def count2 [n acc]\n  if $n == 0\n    return $acc\n  return count2 ($n - 1) acc=($acc + 2)\n",
        "b = (count2 100000 0)\n",
        "def fact [n acc]\n  if $n <= 1\n    $acc\n  else\n    recur ($n - 1) ($acc * $n)\n",
        "c = (fact 5 1)\n",
        "d = loop [i=0 s=0]\n  if $i == 100000\n    $s\n  else\n    recur ($i + 1) ($s + $i)\n",
        "def ev [n]\n  if $n == 0\n    True\n  else\n    fn [] (od ($n - 1))\n",
        "def od [n]\n  if $n == 0\n    False\n  else\n    fn [] (ev ($n - 1))\n",
        "e = (trampoline $ev 100001)\n",
        "def swap [a b n]\n  if $n == 0\n    [$a $b]\n  else\n    swap $b $a ($n - 1)\n",
        "f = (swap 1 2 3)\n",
    ));
    assert_eq!(get::<i64>(&ns, "a"), 100000);
    assert_eq!(get::<i64>(&ns, "b"), 200000);
    assert_eq!(get::<i64>(&ns, "c"), 120);
    assert_eq!(get::<i64>(&ns, "d"), 4999950000);
    assert!(!get::<bool>(&ns, "e"));
    assert_eq!(repr(&ns, "f"), "[2, 1]");
    // (Not tail calls: they stay calls.)
    let (ns, _) = run("def fib [n]\n  if $n < 2\n    $n\n  else\n    fib ($n - 1) + fib ($n - 2)\ng = (fib 10)\ndef w [n]\n  try\n    if $n == 0\n      0\n    else\n      w ($n - 1)\n  finally\n    pass\nh = (w 3)");
    assert_eq!(get::<i64>(&ns, "g"), 55);
    assert_eq!(get::<i64>(&ns, "h"), 0);
    for (src, why) in [
        ("def f [x]\n  recur $x\n  print 1", "goes last"),
        ("def f [x]\n  for i in [1]\n    return recur $x", "not in a loop"),
        ("def f [*xs]\n  recur 1", "plain parameters"),
        ("recur 1", "goes last"),
        ("def f [x y]\n  recur 1", "every parameter"),
    ] {
        let e = check_one(src);
        assert!(e.iter().any(|x| x.3.contains(why)), "{src}: {e:?}");
    }
}

#[test]
fn inline_if_and_one_line_def() {
    let (ns, _) = run("def sq [x] = $x * $x\ny = if (sq 3) > 5 then big else small");
    assert_eq!(get::<String>(&ns, "y"), "big");
}

#[test]
fn precedence() {
    let (ns, _) = run("a = 1 + 2 * 3 ** 2\nb = not 1 == 2\nc = 1 < 2 < 3\nd = (- 5 3)\ne = (+ 1 2 3)");
    assert_eq!(get::<i64>(&ns, "a"), 19);
    assert!(get::<bool>(&ns, "b"));
    assert!(get::<bool>(&ns, "c"));
    assert_eq!(get::<i64>(&ns, "d"), 2);
    assert_eq!(get::<i64>(&ns, "e"), 6);
}

#[test]
/// and, or, not, in, is: keywords everywhere, never words; quoted they are.
fn word_ops_are_always_keywords() {
    let (_, out) = run("x = 3\nprint it 'is' $x\nprint ($x in [1 2 3]) ($x or default) (0 or default)\necho 'salt and pepper'");
    assert_eq!(out, "it is 3\nTrue 3 default\nsalt and pepper\n");
    for (src, w) in [("echo salt and pepper", "'and'"), ("echo in here", "'in'"), ("echo not here", "'not'"), ("echo a or", "'or'")] {
        let e = check_one(src);
        assert!(e.iter().any(|e| e.3.contains(&format!("{w} is a keyword here"))), "{src}: {e:?}");
    }
    // (After a call's bareword argument, too: not (print salt) and pepper.)
    for (src, w) in [("print salt and pepper", "'and' after `print salt`"), ("print it is ready", "'is' after `print it`"), ("print a not in b", "'not in' after `print a`")] {
        let e = check_one(src);
        assert!(e.iter().any(|e| e.3.contains(w) && e.3.contains("quote it")), "{src}: {e:?}");
    }
    for ok in ["x = 2\nprint $x and 3", "x = salt and pepper", "(print a) and b", "if (len [1]) and True\n  pass"] {
        assert!(check_one(ok).is_empty(), "{ok}: {:?}", check_one(ok));
    }
}

#[test]
fn literals() {
    let (ns, _) = run("l = [1 2 3]\nm = [1 + 1, 3]\nd = {a: 1 b: (len $l)}\ns = {1 2}\nt = (1, 2)\ne = {}");
    assert_eq!(repr(&ns, "l"), "[1, 2, 3]");
    assert_eq!(repr(&ns, "m"), "[2, 3]");
    assert_eq!(repr(&ns, "d"), "{'a': 1, 'b': 3}");
    assert_eq!(repr(&ns, "s"), "{1, 2}");
    assert_eq!(repr(&ns, "t"), "(1, 2)");
    assert_eq!(repr(&ns, "e"), "{}");
}

#[test]
fn comprehensions() {
    let (ns, _) = run("xs = [$i * 2 for i in (range 5) if $i > 1]\nd = {$k: $v for [k v] in ([[a 1] [b 2]])}\ns = (sum ($x for x in $xs))");
    assert_eq!(repr(&ns, "xs"), "[4, 6, 8]");
    assert_eq!(repr(&ns, "d"), "{'a': 1, 'b': 2}");
    assert_eq!(get::<i64>(&ns, "s"), 18);
}

#[test]
fn bare_loop_variables() {
    // (Python habit: a bare word is text, so these said nothing and gave
    // ['xx', 'xx']; now each is an error with its fix.)
    let e = check_one("xs = [1 2]\nprint [x * 2 for x in $xs]");
    assert!(e[0].3.contains("write $x"), "{:?}", e);
    let e = check_one("xs = [1 2]\nprint [$x for x in xs]");
    assert!(e[0].3.contains("write $xs"), "{:?}", e);
    let e = check_one("xs = [1 2]\nprint [$x for x in $xs if x > 1]");
    assert!(e[0].3.contains("write $x"), "{:?}", e);
    let e = check_one("for x in [1 2]\n  print x");
    assert!(e[0].3.contains("write $x"), "{:?}", e);
    // (Its own names elsewhere, a dict key, a nested for's: fine.)
    assert!(check_one("for x in [1 2]\n  def g [x]\n    $x\n  print {x: $x} ([$y for y in [$x]])").is_empty());
    assert!(check_one("print [[$i $j] for i in [1 2] for j in [a b]]").is_empty());
}

#[test]
fn indexing_and_slices() {
    let (ns, _) = run("xs = [1 2 3 4 5]\na = $xs[1:3]\nb = $xs[-1]\nn = 2\nc = $xs[:$n]\nd = {k: 1}\ne = $d[k]");
    assert_eq!(repr(&ns, "a"), "[2, 3]");
    assert_eq!(get::<i64>(&ns, "b"), 5);
    assert_eq!(repr(&ns, "c"), "[1, 2]");
    assert_eq!(get::<i64>(&ns, "e"), 1);
}

#[test]
fn strings_interpolate() {
    let (ns, _) = run("n = 3.14159\nx = \"pi ${n:.2f} $(len [1 2])\"\ny = 'raw $n'");
    assert_eq!(get::<String>(&ns, "x"), "pi 3.14 2");
    assert_eq!(get::<String>(&ns, "y"), "raw $n");
}

#[test]
fn destructuring_and_augmented() {
    let (ns, _) = run("[a b] = [1 2]\nc, d = 3, 4\na += 10\n[h *rest] = [1 2 3]");
    assert_eq!(get::<i64>(&ns, "a"), 11);
    assert_eq!(get::<i64>(&ns, "d"), 4);
    assert_eq!(repr(&ns, "rest"), "[2, 3]");
}

#[test]
fn classes_and_methods() {
    let (_, out) = run("class P\n  def __init__ [self x]\n    $self.x = $x\n  def double [self] = $self.x * 2\nprint ((P 21).double)");
    assert_eq!(out, "42\n");
}

#[test]
fn try_except_value() {
    let (ns, _) = run("r = try\n  int abc\nexcept ValueError as e\n  'bad'\nfinally\n  pass");
    assert_eq!(get::<String>(&ns, "r"), "bad");
}

#[test]
fn match_patterns() {
    let (ns, _) = run("def m [x]\n  match $x\n    case [go $dir]\n      $dir\n    case {k: $v}\n      $v\n    case (int)\n      'int'\n    case _\n      'other'\nr = [(m [go north]) (m {k: 5}) (m 3) (m 'z')]");
    assert_eq!(repr(&ns, "r"), "['north', 5, 'int', 'other']");
}

#[test]
fn lambda_and_custom_operators() {
    let (ns, _) = run("f = fn [x y] ($x + $y)\na = $f 1 2\ndef cat [a b] = $a + $b\nb = [1] `cat` [2]\ndefop <> 6 left cat\nc = [1] <> [2] <> [3]");
    assert_eq!(get::<i64>(&ns, "a"), 3);
    assert_eq!(repr(&ns, "b"), "[1, 2]");
    assert_eq!(repr(&ns, "c"), "[1, 2, 3]");
}

#[test]
fn imports() {
    let (ns, _) = run("import os.path json\nfrom collections import OrderedDict as OD\nj = json.dumps {a: 1}");
    assert_eq!(get::<String>(&ns, "j"), "{\"a\": 1}");
}

#[test]
fn decorators_and_generators() {
    let (ns, _) = run("import functools\n@functools.cache\ndef sq [x] = $x * $x\ndef gen [n]\n  for i in (range $n)\n    yield $i\nr = (list (gen 3))\ns = sq 4");
    assert_eq!(repr(&ns, "r"), "[0, 1, 2]");
    assert_eq!(get::<i64>(&ns, "s"), 16);
}

#[test]
fn commands_capture_and_status() {
    let (ns, out) = run("x = echo hi there\nok = (bool (true))\nbad = (bool (false))\necho attached");
    assert_eq!(get::<String>(&ns, "x"), "hi there");
    assert!(!get::<bool>(&ns, "bad"));
    assert!(get::<bool>(&ns, "ok"));
    assert_eq!(out, "attached\n");
}

/// Builtins that did their work are a success, so `cd dir || exit 1` goes
/// on; `:` is bash's null command (`: >file`, `while :`).
#[test]
fn builtins_succeed_and_null_command() {
    let (ns, out) = run("cd . || echo failed\ncd . && echo went\nok = (bool (export TESSH_T_X=1))\n: && echo null\nn = 0\nwhile :\n  n += 1\n  if $n > 2\n    break\ne = (:)");
    assert_eq!(out, "went\nnull\n");
    assert!(get::<bool>(&ns, "ok"));
    assert_eq!(get::<i64>(&ns, "n"), 3);
    assert_eq!(get::<String>(&ns, "e"), "");
}

/// $PWD names the folder tessh is in, even when whoever started it left
/// another (bash sets it at start too).
#[test]
fn pwd_is_where_tessh_is() {
    let _g = crate::runner::tests::LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let here = std::env::current_dir().unwrap().to_string_lossy().to_string();
    Python::attach(|py| {
        crate::runner::init(py).unwrap();
        crate::runtime::setenv(py, "PWD", Some("/nonexistent-place")).unwrap();
        crate::runtime::sync_pwd(py).unwrap();
    });
    assert_eq!(std::env::var("PWD").unwrap(), here);
}

/// `$name1`: a name with digits in it is the whole name (and `.attr2`).
#[test]
fn names_with_digits() {
    let (ns, out) = run("a1 = 5\nx2y = 7\nprint $a1 \"[$a1]\" $x2y\ns = \"$a1$x2y\"");
    assert_eq!(out, "5 [5] 7\n");
    assert_eq!(get::<String>(&ns, "s"), "57");
}

/// A heredoc's word is bash's: up to a space, so `End-Of-Session` too.
#[test]
fn heredoc_word_with_dashes() {
    let (_, out) = run("cat <<End-Of-Session\nhi\nEnd-Of-Session\necho after");
    assert_eq!(out, "hi\nafter\n");
}

/// A redirection on a Python call reaches the programs it runs, as a bash
/// function's does: output, input and errors.
#[test]
fn function_redirections_reach_programs() {
    let d = std::env::temp_dir().join(format!("tessh-fr-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let f = d.join("out.txt").to_string_lossy().to_string();
    let (_, out) = run(&format!("def blk []\n  echo from-echo\n  print from-print\nblk >{f}\ncat {f}\ndef g []\n  cat\ng <<<four\ndef e []\n  sh -c 'echo oops >&2'\ne 2>{f}\ncat {f}"));
    let _ = std::fs::remove_dir_all(&d);
    assert_eq!(out, "from-echo\nfrom-print\nfour\noops\n");
}

/// `if false` and `while true`: a lone word as a condition is the command.
#[test]
fn lone_word_conditions_run() {
    let (ns, out) = run("if false\n  echo bad\nif true\n  echo good\nn = 0\nwhile true\n  n += 1\n  break\nif True\n  echo const");
    assert_eq!(out, "good\nconst\n");
    assert_eq!(get::<i64>(&ns, "n"), 1);
}

/// `$cmd args`: text or a path at the head runs that program; a function is
/// called as before.
#[test]
fn value_head_runs_program() {
    let (ns, out) = run("exe = echo\n$exe hi there\nx = $exe captured\ndef f [a] = $a * 2\ng = $f\ny = $g 21");
    assert_eq!(out, "hi there\n");
    assert_eq!(get::<String>(&ns, "x"), "captured");
    assert_eq!(get::<i64>(&ns, "y"), 42);
}

/// Globs that start with a set: `[ab]*`, `[!ab]*` and bash's `[^ab]*`.
#[test]
fn globs_starting_with_a_set() {
    let d = std::env::temp_dir().join(format!("tessh-gs-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    for n in ["a.1", "b.1", "c.1", ".bashrc"] {
        std::fs::write(d.join(n), "").unwrap();
    }
    let d = d.to_string_lossy().to_string();
    let (_, out) = run(&format!("cd {d}\necho [ab]*\necho [!ab]*\necho [^ab]*\nprint (\"c.1\" =~ [!ab]*) (\"a.1\" =~ [^ab]*)\necho .ba?hrc .b* ./.b*\necho .*\ncd -"));
    let _ = std::fs::remove_dir_all(&d);
    assert_eq!(out.lines().filter(|l| !l.starts_with('/')).collect::<Vec<_>>(), ["a.1 b.1", "c.1", "c.1", "True False", ".bashrc .bashrc .bashrc", ".bashrc"]);
}

/// `0123` is a word (Python has no such number), `007j` and `0` numbers.
#[test]
fn leading_zero_is_a_word() {
    let (ns, out) = run("x = 0123456789\necho 0042\ny = 0");
    assert_eq!(get::<String>(&ns, "x"), "0123456789");
    assert_eq!(get::<i64>(&ns, "y"), 0);
    assert_eq!(out, "0042\n");
}

/// `$x[:(expr)]` is a slice, not a `:(…)` template.
#[test]
fn slice_to_a_calculation() {
    let (ns, _) = run("x = abcdef\nn = 2\ny = $x[:($n + 1)]\nz = $x[1:($n * 2)]");
    assert_eq!(get::<String>(&ns, "y"), "abc");
    assert_eq!(get::<String>(&ns, "z"), "bcd");
}

/// `*$r` in a command splats any iterable; `*_` in a pattern is the rest;
/// a method not called, given to a program, is an error, not its repr.
#[test]
fn splats_and_uncalled_methods() {
    let (ns, out) = run("r = range 3\necho *$r\nm = match [1 2 3]\n  case [1 *_]\n    'rest'\ns = Hi\nbad = try\n  echo $s.lower\nexcept TypeError\n  'error'");
    assert_eq!(out, "0 1 2\n");
    assert_eq!(get::<String>(&ns, "m"), "rest");
    assert_eq!(get::<String>(&ns, "bad"), "error");
}

/// "command not found" goes where the command's errors go; a Glob in a list
/// given to a program is its names; a line ending in | goes on.
#[test]
fn not_found_redirect_and_list_globs() {
    let d = std::env::temp_dir().join(format!("tessh-nf-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("a.1"), "").unwrap();
    std::fs::write(d.join("b.1"), "").unwrap();
    let d = d.to_string_lossy().to_string();
    let (ns, out) = run(&format!("cd {d}\nno-such-program-x 2>err.txt\ne = cat err.txt\ndef ll [*w]\n  echo *$w\nll *.1\nprintf 'b\\na\\n' |  # sorted\n  sort\ncd -"));
    let _ = std::fs::remove_dir_all(&d);
    assert!(get::<String>(&ns, "e").contains("command not found: no-such-program-x"));
    assert_eq!(out.lines().filter(|l| !l.starts_with('/')).collect::<Vec<_>>(), ["a.1 b.1", "a", "b"]);
}

/// `if ! cmd`, `! cmd` setting $? as bash's, and `=~ [0-9]` a glob.
#[test]
fn negation_and_set_matches() {
    let (ns, out) = run("if ! false\n  echo negated\n! true\na = $?\n! false\nb = $?\nc = (\"5\" =~ [0-9])\nd = (\"x\" =~ [0-9])");
    assert_eq!(out, "negated\n");
    assert_eq!(get::<i64>(&ns, "a"), 1);
    assert_eq!(get::<i64>(&ns, "b"), 0);
    assert!(get::<bool>(&ns, "c"));
    assert!(!get::<bool>(&ns, "d"));
}

#[test]
fn pipes() {
    let (ns, out) = run("n = echo a b c | wc -w\necho x y | tr a-z A-Z\nu = echo hi | str.upper\nv = 'one\ntwo' | wc -l");
    assert_eq!(get::<String>(&ns, "n").trim(), "3");
    assert_eq!(out, "X Y\n");
    assert_eq!(get::<String>(&ns, "u"), "HI");
    assert_eq!(get::<String>(&ns, "v").trim(), "1");
}

#[test]
fn bitwise_or_with_value_on_right() {
    let (ns, _) = run("a = {1}\nb = {2}\nc = $a | $b");
    assert_eq!(repr(&ns, "c"), "{1, 2}");
}

#[test]
fn and_or_status() {
    let (_, out) = run("false || echo 'or'\ntrue && echo 'and'\nfalse && echo never");
    assert_eq!(out, "or\nand\n");
}

#[test]
fn backslash_forces_the_program() {
    let (_, out) = run("def echo [*a] = print python\n\\echo program\necho x");
    assert_eq!(out, "program\npython\n");
}

#[test]
fn redirections() {
    let d = std::env::temp_dir().join(format!("tessh-test-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let f = d.join("o.txt");
    let f = f.to_string_lossy();
    run(&format!("echo hi >{f}\necho more >>{f}\nprint py >>{f}"));
    assert_eq!(std::fs::read_to_string(&*f).unwrap(), "hi\nmore\npy\n");
}

#[test]
fn globs_cd_and_env() {
    let d = std::env::temp_dir().join(format!("tessh-glob-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("a.py"), "").unwrap();
    std::fs::write(d.join("b.py"), "").unwrap();
    std::fs::create_dir_all(d.join("sub")).unwrap();
    let ds = d.to_string_lossy();
    let (ns, out) = run(&format!("cd {ds}\nfiles = glob *.py\ndirs = [$p.name for p in (glob '*') if ($p.is_dir)]\nls *.py\nhere = (pwd)\nexport TESSH_T=1\nv = $TESSH_T\nw = $env.TESSH_T\ncd -"));
    assert_eq!(repr(&ns, "files"), "[Path('a.py'), Path('b.py')]");
    assert_eq!(repr(&ns, "dirs"), "['sub']", "glob gives Paths, so .is_dir works, and matches a quoted pattern");
    assert!(out.starts_with("a.py\nb.py\n"), "{out}");
    assert_eq!(get::<String>(&ns, "here"), ds);
    assert_eq!(get::<String>(&ns, "v"), "1");
    assert_eq!(get::<String>(&ns, "w"), "1");
}

#[test]
fn lists_splat_into_commands() {
    let (_, out) = run("args = [a b]\necho $args c");
    assert_eq!(out, "a b c\n");
}

#[test]
fn command_function_decorator() {
    let (_, out) = run("@command\ndef greet [*names]\n  print hi (' '.join $names)\ngreet *.nothing x");
    assert_eq!(out, "hi *.nothing x\n");
}

#[test]
fn tracebacks_point_at_tessh_lines() {
    let _g = crate::runner::tests::LOCK.lock().unwrap_or_else(|e| e.into_inner());
    pyo3::Python::attach(|py| {
        let ns = crate::runner::new_namespace(py, "__main__", vec![]).unwrap();
        let r = crate::runner::run_source(py, "x = 1\n\ndef f []\n  1 / 0\nf", &ns, "<tb>", false);
        let Err(crate::runner::TesshError::Py(e)) = r else { panic!("no error") };
        let tb = py.import("traceback").unwrap().getattr("extract_tb").unwrap().call1((e.traceback(py).unwrap(),)).unwrap();
        let last = tb.get_item(-1).unwrap();
        assert_eq!(last.getattr("lineno").unwrap().extract::<u32>().unwrap(), 4);
        assert_eq!(last.getattr("line").unwrap().extract::<String>().unwrap(), "1 / 0");
    });
}

#[test]
fn check_finds_errors() {
    assert!(check_one("x = 1\nprint $x").is_empty());
    let e = check_one("x = (1\n");
    assert_eq!(e[0].0, 1);
    assert!(e[0].3.contains("missing"), "{:?}", e);
    let e = check_one("return 5");
    assert!(e[0].3.contains("outside function"), "{:?}", e);
    let e = check_one("else\n  x");
    assert_eq!(e[0].0, 1);
    let e = check_one("x = 1\nprint (é ) a\n  y = )");
    assert_eq!(e[0].0, 3, "{:?}", e);
}

#[test]
fn to_python() {
    let s = pyo3::Python::attach(|py| crate::runner::to_python(py, "x = 1\nprint a $x").ok().unwrap());
    assert!(s.contains("print('a', x)"), "{s}");
}

// ---- hygiene ----------------------------------------------------------------------

#[test]
fn swap_does_not_capture() {
    let (_, out) = run("defmacro swap [a b]\n  quasi\n    tmp = $~a\n    ~a = $~b\n    ~b = $tmp\ntmp = 1\nother = 2\nswap tmp other\nprint $tmp $other");
    assert_eq!(out, "2 1\n");
}

#[test]
fn macro_binding_does_not_clobber_user_variable() {
    let (ns, _) = run("defmacro my_or [a b]\n  quasi\n    t = ~a\n    if $t then $t else ~b\nt = 5\nr = my_or 0 $t");
    assert_eq!(get::<i64>(&ns, "r"), 5);
    assert_eq!(get::<i64>(&ns, "t"), 5);
}

#[test]
fn free_names_mean_the_definition_site() {
    let (ns, _) = run("defmacro mklist [x]\n  :(list ~x)\ndef f []\n  list = 7\n  mklist \"ab\"\nr = (f)");
    assert_eq!(repr(&ns, "r"), "['a', 'b']");
}

#[test]
fn capture_is_unhygienic_on_purpose() {
    let (_, out) = run("defmacro aif [cond:expr *body]\n  it = capture \"it\"\n  quasi\n    ~it = ~cond\n    if $~it\n      ~@body\naif (len [1 2 3])\n  print got $it");
    assert_eq!(out, "got 3\n");
}

#[test]
fn expr_parameter_and_splice() {
    let (_, out) = run("defmacro unless [cond:expr *body]\n  quasi\n    if (not ~cond)\n      ~@body\nx = 2\nunless $x > 3\n  print a\n  print b");
    assert_eq!(out, "a\nb\n");
}

#[test]
fn nested_macros_keep_hygiene() {
    let (_, out) = run("defmacro inc [v]\n  quasi\n    tmp = $~v + 1\n    ~v = $tmp\ndefmacro inc2 [v]\n  quasi\n    inc ~v\n    inc ~v\ntmp = 10\nn = 0\ninc2 n\nprint $n $tmp");
    assert_eq!(out, "2 10\n");
}

#[test]
fn unquote_expression() {
    let (ns, _) = run("defmacro const3 []\n  quasi\n    ~(1 + 2)\nr = const3");
    assert_eq!(get::<i64>(&ns, "r"), 3);
}

/// `command prog args` runs the program, past a function of its name;
/// `@command` still makes a command function.
#[test]
fn command_runs_a_program() {
    let (ns, out) = run("def echo [*w]\n  print python\ncommand echo hi\nstep = [echo there]\nr = command *$step\nok = $r.ok");
    assert_eq!(out, "hi\nthere\n");
    assert!(get::<bool>(&ns, "ok"));
}

/// Octal escapes, as Python's: "\033" is ESC, "\0" NUL, "\101" A.
#[test]
fn octal_escapes() {
    let (ns, _) = run("a = \"\\033[1m\"\nb = \"\\101\\0x\"");
    assert_eq!(get::<String>(&ns, "a"), "\x1b[1m");
    assert_eq!(get::<String>(&ns, "b"), "A\0x");
}

/// `if [ -n "" ]` (bash's test) is a list, always true: an error that says so.
#[test]
fn bracket_test_condition_is_an_error() {
    let e = check_one("if [ -n \"\" ]\n  print x\n");
    assert!(e.iter().any(|x| x.3.contains("always true")), "{e:?}");
    assert!(check_one("xs = [1]\nif $xs\n  print x\n").is_empty());
}

/// A for/while/if with nothing under it (bash's missing done) is an error,
/// not quietly nothing; bash's set options are the shell's set.
#[test]
fn empty_blocks_and_set_options_are_errors() {
    for src in ["for a in [1 2]\nprint $a\n", "while False\nprint 1\n", "if True\nprint 1\n"] {
        assert!(!check_one(src).is_empty(), "{src}");
    }
    assert!(check_one("set -euo pipefail\n").is_empty());
    assert!(check_one("x = set [1]\nif True then 1\n").is_empty());
}

#[test]
fn macro_errors_have_positions() {
    let e = check_one("defmacro m [a]\n  quasi\n    ~a\nm\n");
    assert_eq!(e[0].0, 4, "{:?}", e);
    assert!(e[0].3.contains("needs a"), "{:?}", e);
}

/// Every example in the guide (doc/guide.md) runs, and prints what the
/// `output` block under it shows. (`tessh no-run`: checked, not run;
/// `tessh no-check`: run, not checked first.)
#[test]
fn guide_examples() {
    use crate::runner::{check, new_namespace, run_source, tests::capture_fd1, tests::LOCK, TesshError};
    let mut blocks: Vec<(usize, String, bool, bool, Option<String>)> = Vec::new();
    let lines: Vec<&str> = crate::help::GUIDE.lines().collect();
    let mut i = 0;
    let fence = |i: &mut usize| {
        let mut s = String::new();
        *i += 1;
        while *i < lines.len() && !lines[*i].starts_with("```") {
            s.push_str(lines[*i]);
            s.push('\n');
            *i += 1;
        }
        *i += 1;
        s
    };
    while i < lines.len() {
        if let Some(info) = lines[i].strip_prefix("```tessh") {
            let line = i + 1;
            let run = !info.contains("no-run");
            let checked = !info.contains("no-check");
            let code = fence(&mut i);
            let mut j = i;
            while j < lines.len() && lines[j].trim().is_empty() {
                j += 1;
            }
            let out = if j < lines.len() && lines[j] == "```output" {
                i = j;
                Some(fence(&mut i))
            } else {
                None
            };
            blocks.push((line, code, run, checked, out));
        } else {
            i += 1;
        }
    }
    assert!(blocks.len() > 50, "{} examples", blocks.len());
    let addr = |s: &str| {
        let mut o = String::new();
        let mut rest = s;
        while let Some(k) = rest.find("at 0x") {
            o.push_str(&rest[..k + 3]);
            o.push_str("ADDR");
            rest = rest[k + 3..].trim_start_matches(|c: char| c == 'x' || c.is_ascii_hexdigit());
        }
        o + rest
    };
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut failed = Vec::new();
    let mut blessed: Vec<(usize, String)> = Vec::new();
    Python::attach(|py| {
        let home = std::env::current_dir().unwrap();
        for (line, code, run, checked, want) in &blocks {
            // (no-check: it runs, but checking alone can't, as a require of a
            // module it writes first.)
            let errs = if *checked { check(py, code, "<guide>") } else { vec![] };
            if !errs.is_empty() {
                failed.push(format!("guide.md:{line}: check: {errs:?}\n{code}"));
                continue;
            }
            if !run {
                continue;
            }
            let dir = std::env::temp_dir().join(format!("tessh-guide-{}-{line}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            std::env::set_current_dir(&dir).unwrap();
            let ns = new_namespace(py, "__main__", vec![]).unwrap();
            let mut err = None;
            let out = capture_fd1(py, || {
                if let Err(e) = run_source(py, code, &ns, "<guide>", false) {
                    err = Some(match e {
                        TesshError::Py(e) => format!("{}", e.value(py)),
                        e => format!("{:?}", e.position()),
                    });
                }
            });
            std::env::set_current_dir(&home).unwrap();
            let _ = std::fs::remove_dir_all(&dir);
            if let Some(e) = err {
                failed.push(format!("guide.md:{line}: error: {e}\n{code}--- printed:\n{out}"));
            } else if let Some(w) = want {
                if addr(&out) != *w {
                    failed.push(format!("guide.md:{line}: printed\n{out}--- not\n{w}"));
                    blessed.push((*line, addr(&out)));
                }
            }
        }
    });
    // (TESSH_BLESS_GUIDE=1: what they print becomes their output blocks.)
    if std::env::var_os("TESSH_BLESS_GUIDE").is_some() && !blessed.is_empty() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/doc/guide.md");
        let text = std::fs::read_to_string(path).unwrap();
        let mut ls: Vec<String> = text.lines().map(String::from).collect();
        for (line, out) in blessed.iter().rev() {
            // (The output fence after the example that starts at line.)
            let mut k = *line;
            while !ls[k].starts_with("```") {
                k += 1;
            }
            k += 1;
            while ls[k].trim().is_empty() {
                k += 1;
            }
            assert_eq!(ls[k], "```output");
            let mut e = k + 1;
            while !ls[e].starts_with("```") {
                e += 1;
            }
            ls.splice(k + 1..e, out.lines().map(String::from));
        }
        std::fs::write(path, ls.join("\n") + "\n").unwrap();
        return;
    }
    assert!(failed.is_empty(), "{} of {} examples:\n\n{}", failed.len(), blocks.len(), failed.join("\n\n"));
}

/// Every tessh example in the Advanced guide (doc/advanced/*.md, the ABS
/// Guide ported) runs and prints its `output` block. Each runs as the
/// script `ex.tsh` (its own file, as `$argv[0]`) in a fresh folder, in a
/// child process of its own, so what one changes (sys.stdin, signals, the
/// descriptors) can't reach the next; an `exit` ends it. (`tessh no-run`:
/// checked only; `tessh script`: it runs tessh itself, /proc/self/exe, so
/// only the porting notes' check-examples.py, with the built tessh, runs it.)
#[test]
fn advanced_guide_examples() {
    use crate::runner::{check, new_namespace, run_source, tests::LOCK, TesshError};
    use std::io::{Read, Write};
    use std::os::fd::AsRawFd;
    // (The list names every chapter file.)
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/doc/advanced");
    let mut on_disk: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".md")).collect();
    on_disk.sort();
    let listed: Vec<String> = crate::help::ADVANCED.iter().map(|(n, _)| n.to_string()).collect();
    assert_eq!(listed, on_disk, "doc/advanced.rs lists doc/advanced/*.md in order");
    let addr = |s: &str| {
        let mut o = String::new();
        let mut rest = s;
        while let Some(k) = rest.find("at 0x") {
            o.push_str(&rest[..k + 3]);
            o.push_str("ADDR");
            rest = rest[k + 3..].trim_start_matches(|c: char| c == 'x' || c.is_ascii_hexdigit());
        }
        o + rest
    };
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut failed = Vec::new();
    let mut count = 0;
    Python::attach(|py| {
        let tmp = std::env::temp_dir();
        for (file, text) in crate::help::ADVANCED {
            let lines: Vec<&str> = text.lines().collect();
            let mut i = 0;
            while i < lines.len() {
                let Some(info) = lines[i].strip_prefix("```tessh") else {
                    i += 1;
                    continue;
                };
                let line = i + 1;
                let mut code = String::new();
                i += 1;
                while i < lines.len() && !lines[i].starts_with("```") {
                    code.push_str(lines[i]);
                    code.push('\n');
                    i += 1;
                }
                i += 1;
                let mut j = i;
                while j < lines.len() && lines[j].trim().is_empty() {
                    j += 1;
                }
                let want = if j < lines.len() && lines[j] == "```output" {
                    let mut w = String::new();
                    j += 1;
                    while j < lines.len() && !lines[j].starts_with("```") {
                        w.push_str(lines[j]);
                        w.push('\n');
                        j += 1;
                    }
                    Some(w)
                } else {
                    None
                };
                count += 1;
                if !info.contains("no-check") {
                    let errs = check(py, &code, "<advanced>");
                    if !errs.is_empty() {
                        failed.push(format!("{file}:{line}: check: {errs:?}\n{code}"));
                        continue;
                    }
                }
                if info.contains("no-run") || info.contains("script") {
                    continue;
                }
                // (The script in a folder of its own, run in another: a glob
                // there doesn't see it.)
                let src = tmp.join(format!("tessh-advanced-src-{}-{count}", std::process::id()));
                let work = tmp.join(format!("tessh-advanced-{}-{count}", std::process::id()));
                for d in [&src, &work] {
                    let _ = std::fs::remove_dir_all(d);
                    std::fs::create_dir_all(d).unwrap();
                }
                let script = src.join("ex.tsh");
                std::fs::write(&script, &code).unwrap();
                let script = script.to_string_lossy().to_string();
                let (mut out_r, out_w) = std::io::pipe().unwrap();
                let (mut err_r, err_w) = std::io::pipe().unwrap();
                let _ = py.import("sys").and_then(|s| s.getattr("stdout")).and_then(|o| o.call_method0("flush"));
                let pid: i32 = py.import("os").unwrap().call_method0("fork").unwrap().extract().unwrap();
                if pid == 0 {
                    // (The child: the example, then out, whatever it did.)
                    // (Only 0, 1 and 2 low: the error pipe up high, so the
                    // example's own files and pipes get the numbers a real
                    // run would, /dev/fd/3 first.)
                    let err_w = unsafe {
                        libc::alarm(120);
                        libc::dup2(out_w.as_raw_fd(), 1);
                        let null = libc::open(c"/dev/null".as_ptr(), libc::O_RDONLY);
                        libc::dup2(null, 0);
                        libc::close(null);
                        let high = libc::fcntl(err_w.as_raw_fd(), libc::F_DUPFD_CLOEXEC, 200);
                        drop(err_w);
                        <std::fs::File as std::os::fd::FromRawFd>::from_raw_fd(high)
                    };
                    drop(out_w);
                    drop(out_r);
                    drop(err_r);
                    let _ = std::env::set_current_dir(&work);
                    // (With __file__, as running the file sets it.)
                    let msg = match new_namespace(py, "__main__", vec![script.clone()]).and_then(|ns| ns.set_item("__file__", &script).map(|_| ns)) {
                        Ok(ns) => match run_source(py, &code, &ns, &script, false) {
                            Ok(_) => None,
                            Err(TesshError::Py(e)) if e.is_instance_of::<pyo3::exceptions::PySystemExit>(py) => None,
                            Err(TesshError::Py(e)) => Some(format!("{}", e.value(py))),
                            Err(e) => Some(format!("{:?}", e.position())),
                        },
                        Err(e) => Some(format!("{}", e.value(py))),
                    };
                    // (What runs at exit, as it would: atexit's functions.)
                    let _ = py.import("atexit").and_then(|a| a.call_method0("_run_exitfuncs"));
                    let _ = py.import("sys").and_then(|s| s.getattr("stdout")).and_then(|o| o.call_method0("flush"));
                    let mut err_w = err_w;
                    if let Some(m) = &msg {
                        let _ = err_w.write_all(m.as_bytes());
                    }
                    drop(err_w);
                    unsafe { libc::_exit(if msg.is_some() { 1 } else { 0 }) };
                }
                drop(out_w);
                drop(err_w);
                let mut out = String::new();
                let _ = out_r.read_to_string(&mut out);
                let mut err = String::new();
                let _ = err_r.read_to_string(&mut err);
                let mut st = 0;
                unsafe { libc::waitpid(pid, &mut st, 0) };
                for d in [&src, &work] {
                    let _ = std::fs::remove_dir_all(d);
                }
                // (A script may end itself by a signal, as bash's `kill $$`.)
                let ended = libc::WIFEXITED(st) || (libc::WIFSIGNALED(st) && [libc::SIGTERM, libc::SIGINT, libc::SIGHUP, libc::SIGKILL].contains(&libc::WTERMSIG(st)));
                if !err.is_empty() || !ended {
                    failed.push(format!("{file}:{line}: error: {err} (status {st})\n{code}--- printed:\n{out}"));
                } else if let Some(w) = want {
                    if addr(&out) != w {
                        failed.push(format!("{file}:{line}: printed\n{out}--- not\n{w}"));
                    }
                }
            }
        }
    });
    assert!(count > 300, "{count} examples");
    assert!(failed.is_empty(), "{} of {} examples:\n\n{}", failed.len(), count, failed.join("\n\n"));
}

/// The full-screen guide's tabs: an example's bash and tessh versions are
/// one tab bar and the version picked, prose before.
#[test]
fn guide_example_tabs() {
    let md = "### Example\n\n```bash\necho hi\n```\n\nIn tessh:\n\n```tessh\nprint hi\n```\n\n```output\nhi\n```\n\n```bash\nalone\n```\n";
    let (t, n) = crate::help::tab_examples(md, &|_| false);
    assert_eq!(n, 1);
    assert!(t.contains("In tessh:") && t.contains(crate::help::TAB_MARK) && t.contains("print hi") && !t.contains("echo hi") && t.contains("alone"), "{t}");
    let (b, _) = crate::help::tab_examples(md, &|_| true);
    assert!(b.contains("echo hi") && !b.contains("print hi"), "{b}");
    let (_, all) = crate::help::tab_examples(&crate::help::advanced_guide(), &|_| false);
    assert!(all > 300, "{all} examples");
}

#[test]
fn help_topics() {
    let ts = crate::help::topics();
    assert!(ts.len() > 25);
    assert!(crate::help::lookup("pipes").unwrap().starts_with("## Pipes"));
    assert!(crate::help::lookup("|").unwrap().contains("Pipes"));
    assert!(crate::help::lookup("").unwrap().contains("`help macros`"));
    assert!(crate::help::lookup("zzqx").is_none());
    // (The Advanced guide: its contents, a chapter, and words only it has.)
    assert!(crate::help::lookup("advanced").unwrap().contains("`help abs-sha-bang`"));
    assert!(crate::help::lookup("abs-sha-bang").unwrap().starts_with("# 2. Starting Off With a Sha-Bang"));
    assert!(crate::help::advanced_topics().len() > 3);
}

#[test]
fn cd_takes_bash_options() {
    let here = std::env::current_dir().unwrap();
    let d = std::env::temp_dir().join(format!("tessh-cd-{}", std::process::id()));
    std::fs::create_dir_all(d.join("real/sub")).unwrap();
    std::fs::create_dir_all(d.join("cp/proj")).unwrap();
    let _ = std::os::unix::fs::symlink(d.join("real"), d.join("link"));
    let d = d.to_string_lossy().to_string();
    let (ns, out) = run(&format!(
        "cd -P {d}/link\na = $env.PWD\ncd -- {d}/link/sub\nb = $env.PWD\ncd ..\nc = $env.PWD\ncd -\n$env.CDPATH = '{d}/cp'\ncd proj\npushd /\npushd +1\npopd +1\ndirs -l -p"
    ));
    std::env::set_current_dir(&here).unwrap();
    std::env::remove_var("CDPATH");
    let _ = std::fs::remove_dir_all(&d);
    assert_eq!(get::<String>(&ns, "a"), format!("{d}/real"), "-P resolves the symlink");
    assert_eq!(get::<String>(&ns, "b"), format!("{d}/link/sub"), "-L keeps it");
    assert_eq!(get::<String>(&ns, "c"), format!("{d}/link"), ".. goes back by name");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], format!("{d}/link/sub"), "cd - says where it went");
    assert_eq!(lines[1], format!("{d}/cp/proj"), "a $CDPATH folder is said");
    assert_eq!(lines[2], format!("/ {d}/cp/proj"));
    assert_eq!(lines[3], format!("{d}/cp/proj /"), "+1 turns the stack");
    assert_eq!(lines[4], format!("{d}/cp/proj"), "popd +1 drops one");
    assert_eq!(&lines[5..], [format!("{d}/cp/proj").as_str()], "dirs -l -p");
}

#[test]
fn print_lays_out_values() {
    let (_, out) = run("print small [1 2] {a: 1} (1,)\nxs = [1 2]\n$xs.append $xs\nprint $xs\nprint (pretty {k: [(str $i) for i in (range 30)]} width=40 color=False)");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], "small [1 2] {a: 1} (1,)", "short values stay on one line, text as text");
    assert_eq!(lines[1], "[1 2 [...]]");
    assert_eq!(lines[2..5], ["{", "  k: [", "    '0' '1' '2' '3' '4' '5' '6' '7' '8'"], "long ones break, indented, plain values packed");
    assert_eq!(lines[lines.len() - 2..], ["  ]", "}"]);
    Python::attach(|py| {
        let v = pyo3::types::PyDict::new(py);
        v.set_item("a", vec![1, 2]).unwrap();
        let c = crate::runtime::pretty_text(py, v.as_any(), Some(true)).unwrap();
        assert!(c.contains("\x1b[36ma\x1b[0m") && c.contains("\x1b[33m1\x1b[0m"), "{c:?}");
    });
}

#[test]
fn env_prints_its_variables() {
    let (ns, out) = run("print $env\ne = (dict (sorted ($env.items)))");
    Python::attach(|py| {
        let e = ns.bind(py).get_item("e").unwrap().unwrap();
        let want = crate::runtime::pretty_text(py, &e, Some(false)).unwrap();
        assert!(out.starts_with('{') && !out.contains("variables>"), "{out}");
        assert_eq!(out.trim_end(), want.trim_end(), "$env prints as the dict of its variables (sorted)");
    });
}

/// What print shows is tessh that reads back as an equal value.
#[test]
fn printed_values_read_back() {
    let defs = "from dataclasses import dataclass\nfrom collections import namedtuple Counter OrderedDict defaultdict deque\nfrom pathlib import Path\n@dataclass\nclass Pt\n  x: int\n  y: object\nNT = (namedtuple 'NT' 'a b')\n";
    let vals = r#"vals = [
  [1 -2 3.5 1e300 None True False (float 'inf') (float '-inf') (complex 1 -2)]
  ['a b' "x\ny" "\$z" "it's" "q\"q" "tab\t" "\x01" '' "é ☃" 'True' '1']
  {a: 1 'b c': 2 1: 3 (True): 4 (None): 5 'True': 6 (1, 2): 7 -1.5: 8 b"k": 9 '': 10}
  (1, 2)
  (1,)
  ()
  {1 2}
  (set)
  (frozenset {3 4})
  (frozenset)
  b"\x00ab\"$\n"
  (Pt x=1 y=([1 2]))
  (Pt 1 {a: [1 {2 3}]})
  (Pt 1 (Pt 2 {1 2}))
  (NT 1 [2 3])
  [[$i (str $i) {k: $i}] for i in (range 40)]
  (Counter 'aab')
  (OrderedDict {b: 1 a: 2})
  (defaultdict $list {a: [1]})
  (deque [1 2] 5)
  (range 3)
  (range 0 9 3)
  (Path '/tmp/x y')
  (dict ($env.items))
]
"#;
    let (ns, _) = run(&format!("{defs}{vals}"));
    let mut checked = 0;
    Python::attach(|py| {
        let vs = ns.bind(py).get_item("vals").unwrap().unwrap();
        for v in vs.try_iter().unwrap() {
            let v = v.unwrap();
            let want = v.repr().unwrap().to_string();
            for w in [200, 30, 8] {
                let kw = pyo3::types::PyDict::new(py);
                kw.set_item("width", w).unwrap();
                kw.set_item("color", false).unwrap();
                let pretty = py.import("__tessh__").unwrap().getattr("pretty").unwrap();
                let t: String = pretty.call((&v,), Some(&kw)).unwrap().extract().unwrap();
                let (ns2, _) = run(&format!("{defs}back = {t}\n"));
                let back = ns2.bind(py).get_item("back").unwrap().unwrap().repr().unwrap().to_string();
                assert_eq!(back, want, "printed at width {w} as\n{t}");
                checked += 1;
            }
        }
    });
    assert!(checked >= 72);
}

#[test]
fn path_words_are_paths() {
    let (ns, out) = run("p = /tmp/x/y.txt\nr = ./run.sh\nh = ~/n\nd = /tmp/$r\nl = [/tmp ./a]\nprint (pretty $l color=False) $r\necho $r ~");
    Python::attach(|py| {
        let ns = ns.bind(py);
        let g = |k: &str| ns.get_item(k).unwrap().unwrap();
        assert_eq!(g("p").get_type().name().unwrap().to_string(), "Path");
        assert_eq!(g("p").getattr("name").unwrap().to_string(), "y.txt");
        assert_eq!(g("r").str().unwrap().to_string(), "./run.sh", "keeps its spelling");
        assert!(g("h").str().unwrap().to_string().ends_with("/n") && !g("h").str().unwrap().to_string().starts_with('~'));
        assert_eq!(g("d").str().unwrap().to_string(), "/tmp/./run.sh");
    });
    let home = std::env::var("HOME").unwrap();
    assert_eq!(out, format!("[/tmp ./a] ./run.sh\n./run.sh {home}\n"), "printed as written; commands get text");
}

#[test]
fn a_lone_folder_goes_there() {
    let here = std::env::current_dir().unwrap();
    let (_, out) = run("import os\n/tmp\nprint (os.getcwd)\n..\nprint (os.getcwd)");
    std::env::set_current_dir(&here).unwrap();
    let tmp = std::fs::canonicalize("/tmp").unwrap();
    let lines: Vec<&str> = out.lines().collect();
    assert!(lines[0] == "/tmp" || std::path::Path::new(lines[0]) == tmp, "{out}");
    assert_eq!(lines[1], "/", "{out}");
}

#[test]
fn globs_are_glob_objects() {
    let here = std::env::current_dir().unwrap();
    let d = std::env::temp_dir().join(format!("tessh-globobj-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    for f in ["a.txt", "b.txt", "c.py"] {
        std::fs::write(d.join(f), "").unwrap();
    }
    std::env::set_current_dir(&d).unwrap();
    let (ns, out) = run("g = *.txt\nprint *.txt\nprint (len $g) *.none (3 * 4)\nf = ./a.txt\nprint ($f in $g)\necho *.py");
    std::env::set_current_dir(&here).unwrap();
    let _ = std::fs::remove_dir_all(&d);
    Python::attach(|py| assert_eq!(ns.bind(py).get_item("g").unwrap().unwrap().get_type().name().unwrap().to_string(), "Glob"));
    assert_eq!(out, "a.txt b.txt\n2 *.none 12\nTrue\nc.py\n");
}

#[test]
fn braced_name_indexed_is_the_variable() {
    let (_, out) = run("dirs = [a b c d e f]\nd = {k: [1 2]}\nprint \"${dirs[:2]} ${dirs[-1]!r} ${d['k'][0]} ${len $dirs[1:]}\"");
    assert_eq!(out, "['a', 'b'] 'f' 1 5\n");
}

#[test]
fn backslash_escapes_in_words() {
    let (ns, out) = run("x = 7th\\ Heaven/\nprint $x a\\(b \\$HOME \\*\necho one \\\n  two");
    Python::attach(|py| assert_eq!(ns.bind(py).get_item("x").unwrap().unwrap().str().unwrap().to_string(), "7th Heaven/"));
    assert_eq!(out, "7th Heaven/ a(b $HOME *\none two\n");
}

#[test]
fn redirections_all_of_bash() {
    let d = std::env::temp_dir().join(format!("tessh-redir-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let f = |n: &str| d.join(n).to_string_lossy().to_string();
    let code = format!(
        "sh -c 'echo o; echo e >&2' >{a} 2>&1\ncat {a}\nsh -c 'echo o; echo e >&2' 2>&1 >{b} | tr a-z A-Z\ncat {b}\necho c >|{c}\ncat <>{c}\nsh -c 'echo three >&3' 3>&1\nsh -c 'echo gone >&2; true' 2>&-\ntr a-z A-Z <<<here\nname = world\ncat <<END\nhi $name\nEND\ncat <<'END'\n$name\nEND\ndiff <(echo x) <(echo y) | head -1\necho up > >(tr a-z A-Z)",
        a = f("a"), b = f("b"), c = f("c")
    );
    let (_, out) = run(&code);
    let _ = std::fs::remove_dir_all(&d);
    assert_eq!(out, "o\ne\nE\no\nc\nthree\nHERE\nhi world\n$name\n1c1\nUP\n");
}

#[test]
fn bare_assignment_and_env_prefix() {
    let (_, out) = run("a=1\nb=x c=$a\nprint $a $b $c (dict k=2)\nTESSH_T1=v sh -c 'echo $TESSH_T1'\nprint (\"TESSH_T1\" in $env)\ne=\nprint [$e]");
    assert_eq!(out, "1 x 1 {k: 2}\nv\nFalse\n['']\n");
}

#[test]
fn regexes_and_matching() {
    let (_, out) = run("s = \"Build 42\"\nm = $s =~ re'(\\d+)'\nprint ($m.group 1) (($s =~ re'^build'i) != None) ($s =~ re'^build') ($s !~ re'x')\nf = ./a.py\nprint ($f =~ *.py) ($f =~ *.rs) ($s =~ '42') ($s =~ '42$')\nprint re'a\\d'ms (\"a\\nb\" =~ re'^b'm != None)");
    assert_eq!(out, "42 True None True\nTrue False True False\nre'a\\d'ms True\n");
}

#[test]
fn builtins_give_a_status_when_checked() {
    let (ns, out) = run("cd /no/such/folder 2>/dev/null || print fallback\nbad = (cd /no/such/folder 2>/dev/null)\ncode = $bad.code\nok = if (cd /no/such/folder 2>/dev/null)\n  'yes'\nelse\n  'no'");
    assert_eq!(out, "fallback\n");
    assert_eq!(get::<i64>(&ns, "code"), 1);
    assert_eq!(get::<String>(&ns, "ok"), "no");
}

#[test]
fn unchecked_builtin_failure_stops_the_script() {
    let _g = crate::runner::tests::LOCK.lock().unwrap_or_else(|e| e.into_inner());
    Python::attach(|py| {
        let ns = crate::runner::new_namespace(py, "__main__", vec![]).unwrap();
        let r = crate::runner::run_source(py, "cd /no/such/folder\nafter = 1", &ns, "<test>", false);
        assert!(r.is_err());
        assert!(ns.get_item("after").unwrap().is_none());
    });
}

#[test]
fn question_mark_turns_an_exception_into_a_value() {
    let (ns, _) = run("n = (int '42')? || 0\nm = (int 'x')? || 7\nr = (int 'x')?\nkind = (type $r.error).__name__\nfalse_ = not $r");
    assert_eq!(get::<i64>(&ns, "n"), 42);
    assert_eq!(get::<i64>(&ns, "m"), 7);
    assert_eq!(get::<String>(&ns, "kind"), "ValueError");
    assert!(get::<bool>(&ns, "false_"));
    let _g = crate::runner::tests::LOCK.lock().unwrap_or_else(|e| e.into_inner());
    Python::attach(|py| {
        let ns = crate::runner::new_namespace(py, "__main__", vec![]).unwrap();
        assert!(crate::runner::run_source(py, "r = (int $nosuchname)?", &ns, "<test>", false).is_err(), "a NameError still raises");
    });
}

#[test]
fn catching_or_and() {
    let (ns, out) = run("n = int abc ||? 5\nm = int '3' ||? 5\nint abc &&? print never\nint '1' &&? print yes\nk = int abc ||? int def ||? 9");
    assert_eq!(get::<i64>(&ns, "n"), 5);
    assert_eq!(get::<i64>(&ns, "m"), 3);
    assert_eq!(get::<i64>(&ns, "k"), 9);
    assert_eq!(out, "yes\n");
}

#[test]
fn bang_turns_a_failure_into_an_exception() {
    let (ns, out) = run(concat!(
        "a = (echo hi)!\n",
        "d = $(echo yo)!\n",
        "e = (1 + 2)!\n",
        "z = (0)!\n",
        "try\n  (false)!\n  print never\nexcept CommandFailed as x\n  print caught $x.status $x.command\n",
        "err = try\n  (cd /no/such/folder 2>/dev/null)!\nexcept CommandFailed as x\n  $x.stderr\n",
        "try\n  ((int 'x')?)!\nexcept ValueError\n  print value\n",
        "try\n  (true && false)!\nexcept CommandFailed\n  print chain\n",
        "true && (true)! && print both\n",
        "ne = 1 != 2\nprint wow!\n! false && print negated\n",
    ));
    assert_eq!(get::<String>(&ns, "a"), "hi");
    assert_eq!(get::<String>(&ns, "d"), "yo");
    assert_eq!(get::<i64>(&ns, "e"), 3);
    assert_eq!(get::<i64>(&ns, "z"), 0, "false but not a failure");
    assert!(get::<String>(&ns, "err").contains("no/such/folder"));
    assert!(get::<bool>(&ns, "ne"));
    assert_eq!(out, "caught 1 false\nvalue\nchain\nboth\nwow!\nnegated\n");
}

#[test]
fn dollar_bang_in_a_programs_words_is_text() {
    let (_, out) = run(concat!(
        "echo hi $(echo you)!\n",
        "echo hi (echo you)!\n",
        "print hi $(echo you)!\n",
        "try\n  echo (false)!\nexcept CommandFailed\n  print args\n",
        "try\n  x = $(false)!\nexcept CommandFailed\n  print value\n",
        "try\n  $(false)!\nexcept CommandFailed\n  print line\n",
    ));
    assert_eq!(out, "hi you!\nhi you\nhi you\nargs\nvalue\nline\n");
}

#[test]
fn uncaught_bang_reports_unhandled_error() {
    let _g = crate::runner::tests::LOCK.lock().unwrap_or_else(|e| e.into_inner());
    Python::attach(|py| {
        let ns = crate::runner::new_namespace(py, "__main__", vec![]).unwrap();
        let r = crate::runner::run_source(py, "x = 1\n(sh -c 'exit 3')!\nafter = 1", &ns, "<test>", false);
        let Err(crate::runner::TesshError::Py(e)) = r else { panic!("should raise") };
        let (line, msg) = crate::runner::unhandled_command(py, &e).expect("a CommandFailed");
        assert_eq!(line, Some(2));
        assert!(msg.contains("status 3"), "{msg}");
        assert!(ns.get_item("after").unwrap().is_none());
    });
}

#[test]
fn strict_mode_stops_on_a_failing_program() {
    use std::sync::atomic::Ordering;
    let _g = crate::runner::tests::LOCK.lock().unwrap_or_else(|e| e.into_inner());
    struct Off;
    impl Drop for Off {
        fn drop(&mut self) {
            crate::runtime::STRICT.store(false, Ordering::SeqCst);
        }
    }
    let _off = Off;
    Python::attach(|py| {
        let fails = |src: &str| {
            let ns = crate::runner::new_namespace(py, "__main__", vec![]).unwrap();
            let r = crate::runner::run_source(py, src, &ns, "<test>", false);
            crate::runtime::STRICT.store(false, Ordering::SeqCst);
            let failed = match &r {
                Err(crate::runner::TesshError::Py(e)) => crate::runner::unhandled_command(py, e).is_some(),
                _ => false,
            };
            (failed, ns.get_item("after").unwrap().is_some())
        };
        assert_eq!(fails("strict\ntrue\nfalse\nafter = 1"), (true, false));
        assert_eq!(fails("set -e\nfalse\nafter = 1"), (true, false));
        assert_eq!(fails("set -o errexit\ntrue | false\nafter = 1"), (true, false));
        // (What something checks doesn't raise, nor does anything after strict off.)
        assert_eq!(fails("strict\nfalse || true\nif false\n  1\nr = (false)\n! true\nstrict off\nfalse\nafter = 1"), (false, true));
        assert_eq!(fails("set -e\nset +e\nfalse\nafter = 1"), (false, true));
        assert_eq!(fails("strict\ntry\n  false\nexcept CommandFailed as e\n  after = $e.status"), (false, true));
    });
}

#[test]
fn top_level_await() {
    let (ns, out) = run(concat!(
        "import asyncio\n",
        "async def twice [x]\n  await (asyncio.sleep 0)\n  $x * 2\n",
        "r = await (twice 21)\n",
        "async def gen []\n  for i in (range 3)\n    yield $i\n",
        "got = [$i async for i in (gen)]\n",
        "async for i in (gen)\n  print $i\n",
        "t = asyncio.ensure_future (twice 5)\n",
    ));
    assert_eq!(get::<i64>(&ns, "r"), 42);
    assert_eq!(repr(&ns, "got"), "[0, 1, 2]");
    assert_eq!(out, "0\n1\n2\n");
    // (The loop lasts: a task made in one run is awaited in the next.)
    let _g = crate::runner::tests::LOCK.lock().unwrap_or_else(|e| e.into_inner());
    Python::attach(|py| {
        let ns = ns.bind(py);
        assert!(crate::runner::run_source(py, "five = await $t", ns, "<test>", false).is_ok());
        assert_eq!(ns.get_item("five").unwrap().unwrap().extract::<i64>().unwrap(), 10);
        assert!(crate::runner::check(py, "import asyncio\nawait (asyncio.sleep 0)", "<test>").is_empty(), "--check takes a top-level await");
    });
}

// ---- the login shell's builtins (jobs.rs, shell.rs) ------------------------------------

/// Run tessh text in a child process, as `tessh -c` does (its exit status,
/// atexit's functions, a reported error): what it printed to stdout and
/// stderr, and its status.
fn run_forked(src: &str) -> (String, String, i32) {
    run_forked_as(src, false)
}

/// The same, at the prompt's terms (interactive: jobs say so, get SIGHUP).
fn run_forked_as(src: &str, interactive: bool) -> (String, String, i32) {
    use std::io::{Read, Write};
    use std::os::fd::AsRawFd;
    let _g = crate::runner::tests::LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (mut out_r, out_w) = std::io::pipe().unwrap();
    let (mut err_r, err_w) = std::io::pipe().unwrap();
    Python::attach(|py| {
        let _ = py.import("sys").and_then(|s| s.getattr("stdout")).and_then(|o| o.call_method0("flush"));
        // (Python's fork: the child's Python is set up again, this thread its main one.)
        let pid: i32 = py.import("os").unwrap().call_method0("fork").unwrap().extract().unwrap();
        if pid == 0 {
            unsafe {
                libc::dup2(out_w.as_raw_fd(), 1);
                libc::dup2(err_w.as_raw_fd(), 2);
            }
            crate::runtime::INTERACTIVE.store(interactive, std::sync::atomic::Ordering::SeqCst);
            let ns = crate::runner::new_namespace(py, "__main__", vec!["-c".into()]).unwrap();
            let r = crate::runner::run_source(py, src, &ns, "<string>", false);
            let code = crate::finish(py, r, "<string>");
            let _ = py.import("atexit").and_then(|a| a.call_method0("_run_exitfuncs"));
            for s in ["stdout", "stderr"] {
                let _ = py.import("sys").and_then(|m| m.getattr(s)).and_then(|o| o.call_method0("flush"));
            }
            let _ = std::io::stderr().flush();
            unsafe { libc::_exit(code) };
        }
        drop(out_w);
        drop(err_w);
        let (mut out, mut err) = (String::new(), String::new());
        py.detach(|| {
            let _ = out_r.read_to_string(&mut out);
            let _ = err_r.read_to_string(&mut err);
        });
        let mut st = 0;
        unsafe { libc::waitpid(pid, &mut st, 0) };
        (out, err, if libc::WIFEXITED(st) { libc::WEXITSTATUS(st) } else { 128 + libc::WTERMSIG(st) })
    })
}

/// wait (all, a job spec, a Job value, a pid), its status, and $job.wait
/// alone on a line or in parentheses.
#[test]
fn wait_for_jobs() {
    let (ns, out) = run(concat!(
        "a = sh -c 'sleep 0.1; echo one' &\n",
        "wait\n",
        "b = sh -c 'exit 3' &\n",
        "rb = (wait $b)\n",
        "c = sh -c 'exit 4' &\n",
        "rc = (wait %sh)\n",
        "d = sh -c 'exit 5' &\n",
        "rd = (wait $d.pid)\n",
        "e = sh -c 'sleep 0.1; echo two' &\n",
        "$e.wait\n",
        "f = sh -c 'exit 6' &\n",
        "rf = ($f.wait)\n",
        "g = sh -c 'exit 7' &\n",
        "rg = wait -n\n",
        "ok = (wait)\n",
        "missing = (wait 1)\n",
        "def six []\n  6\n",
        "py_job = six &\n",
        "rp = (wait $py_job)\n",
    ));
    assert_eq!(out, "one\ntwo\n");
    Python::attach(|py| {
        let code = |k: &str| ns.bind(py).get_item(k).unwrap().unwrap().getattr("code").unwrap().extract::<i32>().unwrap();
        assert_eq!([code("rb"), code("rc"), code("rd"), code("rf"), code("rg"), code("ok"), code("missing")], [3, 4, 5, 6, 7, 0, 127]);
    });
    assert_eq!(get::<i64>(&ns, "rp"), 6, "a Python job's result");
}

/// Job specs: %n, %%, %+, %-, %name, %?text; kill to a job and to a pid;
/// kill -l; jobs with its marks; disown.
#[test]
fn job_specs_kill_and_disown() {
    let (ns, out) = run(concat!(
        "a = sleep 5 &\n",
        "b = sh -c 'sleep 5; : marker' &\n",
        "jobs\n",
        "kill %-\n",
        "ra = (wait $a)\n",
        "kill %?marker\n",
        "rb = (wait $b)\n",
        "c = sleep 5 &\n",
        "kill -s KILL $c\n",
        "rc = (wait $c)\n",
        "d = sleep 5 &\n",
        "kill -INT $d.pid\n",
        "rd = (wait $d)\n",
        "kill -l 143\n",
        "kill -l TERM\n",
        "bad = (kill %nosuchjob 2>/dev/null)\n",
        "e = sleep 5 &\n",
        "pid = $e.pid\n",
        "disown $e\n",
        "gone = (wait $pid 2>/dev/null)\n",
        "kill $pid\n",
    ));
    let jobs: Vec<&str> = out.lines().take(2).collect();
    assert!(jobs[0].starts_with('[') && jobs[0].contains("]- running sleep 5"), "{out}");
    assert!(jobs[1].contains("]+ running sh -c"), "{out}");
    assert_eq!(out.lines().skip(2).collect::<Vec<_>>(), ["TERM", "15"]);
    Python::attach(|py| {
        let code = |k: &str| ns.bind(py).get_item(k).unwrap().unwrap().getattr("code").unwrap().extract::<i32>().unwrap();
        assert_eq!([code("ra"), code("rb"), code("rc"), code("rd"), code("bad"), code("gone")], [143, 143, 137, 130, 1, 127]);
    });
}

/// fg and bg take job specs too; a job value reads as %n in a command.
#[test]
fn fg_bg_take_specs() {
    let (ns, _) = run("j = sh -c 'exit 9' &\ns = (str $j)\nr = fg %sh\nk = sleep 0.05 &\nfg $k\nn = (fg %nosuch 2>/dev/null)");
    assert!(get::<String>(&ns, "s").starts_with('%'));
    Python::attach(|py| {
        let code = |k: &str| ns.bind(py).get_item(k).unwrap().unwrap().getattr("code").unwrap().extract::<i32>().unwrap();
        assert_eq!([code("r"), code("n")], [9, 1]);
    });
}

/// An interactive tessh's jobs get SIGHUP when it ends (disown -h spares one).
#[test]
fn jobs_get_hup_at_the_end() {
    use std::sync::atomic::Ordering;
    crate::runtime::INTERACTIVE.store(true, Ordering::SeqCst);
    let (ns, _) = run("a = sleep 30 &\nb = sleep 0.3 &\ndisown -h $b\n__tessh__.hup_jobs\nra = ($a.wait)\nrb = ($b.wait)");
    crate::runtime::INTERACTIVE.store(false, Ordering::SeqCst);
    Python::attach(|py| {
        let code = |k: &str| ns.bind(py).get_item(k).unwrap().unwrap().getattr("code").unwrap().extract::<i32>().unwrap();
        assert_eq!([code("ra"), code("rb")], [129, 0]);
    });
}

/// exit: without a status, the last command's; with jobs left at the
/// prompt, a word first (twice ends them).
#[test]
fn exit_status_and_jobs_left() {
    assert_eq!(run_forked("false\nexit").2, 1);
    assert_eq!(run_forked("exit 3").2, 3);
    let (out, err, code) = run_forked_as("j = sleep 30 &\nr = (exit 4)\nprint $r.code\nexit 5", true);
    assert!(err.contains("you have 1 running job"), "{err}");
    assert_eq!((out.as_str(), code), ("1\n", 5));
}

/// A builtin's error on a line of its own: one line, no traceback.
#[test]
fn builtin_errors_are_one_line() {
    let (_, err, code) = run_forked("print before\npopd");
    assert_eq!(err, "tessh: <string>:2: popd: directory stack empty\n");
    assert_eq!(code, 1);
    let (_, err, _) = run_forked("cd /no/such/folder");
    assert!(err.starts_with("tessh: <string>:1: cd: /no/such/folder") && !err.contains("Traceback"), "{err}");
}

/// trap: EXIT when tessh ends, a signal's text run in the shell, - and ''.
#[test]
fn traps() {
    let (out, _, code) = run_forked("trap 'print bye $n' EXIT\nn = 2\nexit 7");
    assert_eq!((out.as_str(), code), ("bye 2\n", 7));
    let (out, _, _) = run_forked("def done []\n  print cleaned\ntrap done EXIT\nprint working");
    assert_eq!(out, "working\ncleaned\n");
    let (out, _, _) = run_forked(concat!(
        "import os time\n",
        "got = 0\n",
        "trap 'got += 1' USR1\n",
        "trap -p USR1\n",
        "kill -USR1 (os.getpid)\n",
        "time.sleep 0.05\n",
        "trap '' USR1\n",
        "kill -USR1 (os.getpid)\n",
        "time.sleep 0.05\n",
        "trap - USR1\n",
        "bad = (trap 'x' NOSUCH 2>/dev/null)\n",
        "err = (trap 'x' KILL 2>/dev/null)\n",
        "print $got $bad.code ('caught' in $err.err)\n",
    ));
    assert_eq!(out, "trap -- 'got += 1' SIGUSR1\n1 1 True\n");
}

/// ulimit, umask and times.
#[test]
fn ulimit_umask_times() {
    let (_, out) = run(concat!(
        "import os\n",
        "old = (os.umask 0o022)\n",
        "umask\n",
        "umask 077\n",
        "umask\n",
        "umask -S\n",
        "umask u=rwx,g=rx,o=\n",
        "umask\n",
        "umask g-x\n",
        "umask -p\n",
        "os.umask $old\n",
        "ulimit -S -c 0\n",
        "ulimit -c\n",
        "ulimit -a | grep -c 'open files'\n",
        "times | wc -l\n",
    ));
    assert_eq!(out, "0022\n0077\nu=rwx,g=,o=\n0027\numask 0037\n0\n1\n2\n");
}

/// read: words into names (the last gets the rest), $REPLY, -a, -r, -d,
/// -n, the status at the end of the input.
#[test]
fn read_builtin() {
    let (ns, _) = run(concat!(
        "read a b <<< 'one two  three '\n",
        "read <<< '  whole line  '\n",
        "read one <<< '  all of  it  '\n",
        "read -a parts <<< '1 2 3'\n",
        "read -r raw <<< 'back\\slash'\n",
        "read cooked <<< 'back\\slash'\n",
        "read -d , first <<< 'x,y'\n",
        "read -n 2 two <<< 'abcdef'\n",
        "echo 'piped in' | read p q\n",
        "IFS = ':'\n",
        "read u rest <<< 'root:x:0'\n",
        "end = (read nothing </dev/null)\n",
    ));
    assert_eq!((get::<String>(&ns, "p"), get::<String>(&ns, "q")), ("piped".into(), "in".into()));
    assert_eq!(get::<String>(&ns, "a"), "one");
    assert_eq!(get::<String>(&ns, "b"), "two  three");
    assert_eq!(get::<String>(&ns, "REPLY"), "  whole line  ");
    assert_eq!(get::<String>(&ns, "one"), "all of  it", "one name: the whole line");
    assert_eq!(repr(&ns, "parts"), "['1', '2', '3']");
    assert_eq!(get::<String>(&ns, "raw"), "back\\slash");
    assert_eq!(get::<String>(&ns, "cooked"), "backslash");
    assert_eq!(get::<String>(&ns, "first"), "x");
    assert_eq!(get::<String>(&ns, "two"), "ab");
    assert_eq!((get::<String>(&ns, "u"), get::<String>(&ns, "rest")), ("root".into(), "x:0".into()));
    Python::attach(|py| assert_eq!(ns.bind(py).get_item("end").unwrap().unwrap().getattr("code").unwrap().extract::<i32>().unwrap(), 1));
}

/// getopts and shift, over $argv.
#[test]
fn getopts_and_shift() {
    let (ns, out) = run(concat!(
        "argv = [prog -a -bval -c sep -- rest more]\n",
        "seen = []\n",
        "while getopts 'ab:c:' opt\n",
        "  seen.append [$opt $OPTARG]\n",
        "shift ($OPTIND - 1)\n",
        "argv2 = [x -z]\n",
        "OPTIND = 1\n",
        "getopts ':a' bad -z\n",
        "print $bad $OPTARG\n",
        "too_far = (shift 9)\n",
    ));
    assert_eq!(repr(&ns, "seen"), "[['a', None], ['b', 'val'], ['c', 'sep']]");
    assert_eq!(repr(&ns, "argv"), "['prog', 'rest', 'more']");
    assert_eq!(out, "? z\n");
    Python::attach(|py| assert_eq!(ns.bind(py).get_item("too_far").unwrap().unwrap().getattr("code").unwrap().extract::<i32>().unwrap(), 1));
}

/// type, command -v and hash as bash's, with words; Python's with values.
#[test]
fn type_command_v_hash() {
    let (ns, out) = run(concat!(
        "def f [x] = $x\n",
        "x = 1\n",
        "type cd\n",
        "type -t if f cd sh\n",
        "type f\n",
        "command -v cd\n",
        "missing = (command -v no-such-program-here)\n",
        "nf = (type no-such-program-here 2>/dev/null)\n",
        "py_type = type $x\n",
        "hash -r\n",
        "h = (hash no-such-program-here 2>/dev/null)\n",
        "py_hash = hash 'abc'\n",
    ));
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], "cd is a tessh builtin");
    assert_eq!(&lines[1..5], ["keyword", "function", "builtin", "file"]);
    assert!(lines[5].starts_with("f is a function"), "{out}");
    assert_eq!(lines[6], "cd");
    assert_eq!(repr(&ns, "py_type"), "<class 'int'>");
    Python::attach(|py| {
        let ns = ns.bind(py);
        for k in ["missing", "nf", "h"] {
            assert_eq!(ns.get_item(k).unwrap().unwrap().getattr("code").unwrap().extract::<i32>().unwrap(), 1, "{k}");
        }
        assert!(ns.get_item("py_hash").unwrap().unwrap().extract::<i64>().is_ok());
    });
}

/// eval runs tessh text here (its value, the last form's); given a value,
/// Python's.
#[test]
fn eval_tessh_text() {
    let (ns, out) = run("eval \"echo ev\"\nx = (eval \"1 + 2\")\neval 'y = 5'\ncode = '2 * 3'\nz = eval $code\nw = eval \"print hi; 4\"\nline = 'echo held'\neval \"$line\"");
    assert_eq!(out, "ev\nhi\nheld\n");
    assert_eq!(get::<i64>(&ns, "x"), 3);
    assert_eq!(get::<i64>(&ns, "y"), 5);
    assert_eq!(get::<i64>(&ns, "z"), 6);
    assert_eq!(get::<i64>(&ns, "w"), 4);
}

/// exec replaces tessh with a program; given code, it's Python's exec.
#[test]
fn exec_replaces_tessh() {
    let (out, _, code) = run_forked("print before\nexec sh -c 'echo replaced; exit 3'\nprint not reached");
    assert_eq!((out.as_str(), code), ("before\nreplaced\n", 3));
    let (out, _, _) = run_forked("cmd = 'echo $0'\nexec -a myname sh -c $cmd");
    assert_eq!(out, "myname\n");
    let (_, err, code) = run_forked("exec no-such-program-here");
    assert!(err.contains("exec: no-such-program-here: not found"), "{err}");
    assert_eq!(code, 1);
    let (ns, _) = run("exec \"q = 1\"");
    assert_eq!(get::<i64>(&ns, "q"), 1);
}

/// builtin runs a builtin past a function of its name; history lists the
/// prompt's; logout outside a login shell says so.
#[test]
fn builtin_history_logout() {
    let dir = std::env::temp_dir().join(format!("tessh-hist-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("tessh")).unwrap();
    std::fs::write(dir.join("tessh/history"), "ls\necho a<\\n>echo b\npwd\n").unwrap();
    let (ns, out) = run(&format!(concat!(
        "old = $env.get 'XDG_DATA_HOME'\n",
        "$env.XDG_DATA_HOME = '{}'\n",
        "def cd [*a]\n  builtin cd *$a\n  print moved\n",
        "cd .\n",
        "history\n",
        "history 1\n",
        "lo = (logout 2>/dev/null)\n",
        "del cd\n",
        "if $old\n  $env.XDG_DATA_HOME = $old\nelse\n  del $env.XDG_DATA_HOME\n",
    ), dir.display()));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(out, "moved\n    1  ls\n    2  echo a\n       echo b\n    3  pwd\n    3  pwd\n");
    Python::attach(|py| assert_eq!(ns.bind(py).get_item("lo").unwrap().unwrap().getattr("code").unwrap().extract::<i32>().unwrap(), 1));
}

/// bash's builtins tessh does its own way say what that way is, rather than
/// "command not found".
#[test]
fn idioms_say_what_to_do() {
    for (line, says) in [
        ("declare -i n=1", "Python's"),
        ("local x=1", "def's own"),
        ("shopt -s nullglob", "shell options"),
        ("bind -x foo", "help keys"),
        ("caller", "traceback"),
        ("enable -n cd", "can't be turned off"),
    ] {
        let (ns, _) = run(&format!("r = ({line} 2>&1)"));
        Python::attach(|py| {
            let r = ns.bind(py).get_item("r").unwrap().unwrap();
            assert_eq!(r.getattr("code").unwrap().extract::<i32>().unwrap(), 1, "{line}");
            let err = r.getattr("err").unwrap().to_string();
            assert!(err.contains(says), "{line}: {err}");
        });
    }
}

/// exec with only redirections keeps them; source passes arguments; a
/// script ending in a Python line exits 0; SHLVL is one deeper.
#[test]
fn exec_redirections_source_args_status() {
    let dir = std::env::temp_dir().join(format!("tessh-execredir-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let log = dir.join("log");
    let (out, _, code) = run_forked(&format!("exec >{} 2>&1\necho to-log\nsh -c 'echo err >&2'\nprint python too", log.display()));
    assert_eq!((out.as_str(), code), ("", 0));
    assert_eq!(std::fs::read_to_string(&log).unwrap(), "to-log\nerr\npython too\n");
    let lib = dir.join("lib.tsh");
    std::fs::write(&lib, "got = $argv[1:]\n").unwrap();
    let (out, _, _) = run_forked(&format!("source {} a b\nprint $got $argv", lib.display()));
    assert_eq!(out, "['a' 'b'] ['-c']\n");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(run_forked("false\nprint done").2, 0);
    assert_eq!(run_forked("print first\nfalse").2, 1);
    let (out, _, _) = run_forked("print ((int $env.SHLVL) > 0)");
    assert_eq!(out, "True\n");
}

/// Forcing one meaning: builtin NAME is the shell's, builtins.NAME Python's.
#[test]
fn force_shell_or_python() {
    let (ns, out) = run("builtin type cd\nt = builtins.type ls\nh = builtins.hash cd");
    assert_eq!(out, "cd is a tessh builtin\n");
    assert_eq!(repr(&ns, "t"), "<class 'str'>");
    Python::attach(|py| assert!(ns.bind(py).get_item("h").unwrap().unwrap().extract::<i64>().is_ok()));
}

/// select, readonly, $LINENO, trap ERR, complete and compgen.
#[test]
fn select_readonly_lineno_err_complete() {
    let (ns, out) = run(concat!(
        "picked = []\n",
        "for c in (select red green blue <<< \"2\\nx\\n3\\n\")\n",
        "  picked.append $c\n",
        "readonly LIMIT=10\n",
        "r = (eval 'LIMIT = 11' 2>/dev/null)\n",
        "line = $LINENO\n",
        "def check [w words] = [one two]\n",
        "complete -F check mycmd\n",
        "complete -W 'start stop' svc\n",
        "complete -p svc\n",
        "compgen -W 'alpha beta alto' al\n",
    ));
    assert_eq!(repr(&ns, "picked"), "['green', None, 'blue']");
    assert_eq!(get::<String>(&ns, "LIMIT"), "10");
    assert_eq!(get::<i64>(&ns, "line"), 6);
    assert_eq!(out, "complete -W 'start stop' svc\nalpha\nalto\n");
    Python::attach(|py| {
        let ns = ns.bind(py);
        assert_eq!(ns.get_item("r").unwrap().unwrap().getattr("code").unwrap().extract::<i32>().unwrap(), 1);
        let f = py.import("__tessh_shell__").unwrap().getattr("complete_for").unwrap();
        let got: Vec<String> = f.call1(("svc ", "st", ns)).unwrap().extract::<(Vec<String>, Vec<String>)>().unwrap().0;
        assert_eq!(got, ["start", "stop"]);
        let got: Vec<String> = f.call1(("ls | mycmd x ", "", ns)).unwrap().extract::<(Vec<String>, Vec<String>)>().unwrap().0;
        assert_eq!(got, ["one", "two"]);
        assert!(f.call1(("other ", "", ns)).unwrap().is_none());
    });
    let (out, _, code) = run_forked("trap 'print failed $?' ERR\nfalse\nfalse || true\nsh -c 'exit 3'\nprint end");
    assert_eq!((out.as_str(), code), ("failed 1\nfailed 3\nend\n", 0));
}

/// History expansion at the prompt: !!, !$, !^, !*, !n, !-n, !prefix; not
/// in '…', nor tessh's own ! and !=.
#[test]
fn history_expansion() {
    let f = std::env::temp_dir().join(format!("tessh-hexp-{}", std::process::id()));
    std::fs::write(&f, "ls -l /tmp\ncp src/main.rs /tmp/backup.tar.gz\necho one two three\ngit status\n").unwrap();
    let x = |t: &str| crate::shell::expand_history(t, &f).map(|o| o.map(|(s, p)| if p { format!("{s} [p]") } else { s }));
    let ok = |t: &str| x(t).unwrap().unwrap_or_else(|| panic!("{t}: nothing"));
    assert_eq!(ok("sudo !!"), "sudo git status");
    assert_eq!(ok("cat !$"), "cat status");
    assert_eq!(ok("echo !^ !*"), "echo status status");
    assert_eq!(ok("!3"), "echo one two three");
    assert_eq!(ok("!-4"), "ls -l /tmp");
    assert_eq!(ok("!ec | wc"), "echo one two three | wc");
    assert_eq!(ok("!?backup?"), "cp src/main.rs /tmp/backup.tar.gz");
    assert_eq!(ok("ls !?backup?%"), "ls /tmp/backup.tar.gz");
    assert_eq!(ok("echo !3:2"), "echo two");
    assert_eq!(ok("echo !3:1-2"), "echo one two");
    assert_eq!(ok("echo !3:2-"), "echo two");
    assert_eq!(ok("echo !cp:$:h"), "echo /tmp");
    assert_eq!(ok("echo !cp:$:t"), "echo backup.tar.gz");
    assert_eq!(ok("echo !cp:$:r"), "echo /tmp/backup.tar");
    assert_eq!(ok("echo !cp:$:e"), "echo gz");
    assert_eq!(ok("echo !cp:1:t:r"), "echo main");
    assert_eq!(ok("!3:s/one/1/"), "echo 1 two three");
    assert_eq!(ok("!3:gs/o/0/"), "ech0 0ne tw0 three");
    assert_eq!(ok("!3:p"), "echo one two three [p]");
    assert_eq!(ok("echo !3:2:q"), "echo 'two'");
    assert_eq!(ok("^status^log"), "git log");
    assert_eq!(ok("echo a !#"), "echo a echo a ");
    assert_eq!(x("echo '!!' ok").unwrap(), None);
    assert_eq!(x("! true").unwrap(), None);
    assert_eq!(x("$a != $b").unwrap(), None);
    assert!(x("!nosuch").is_err());
    assert!(x("!3:s/zzz/y/").is_err());
    let _ = std::fs::remove_file(&f);
}

/// trap DEBUG ($BASH_COMMAND) and RETURN; set -x, -v, -o pipefail, --;
/// $PIPESTATUS.
#[test]
fn debug_return_traps_and_set_options() {
    let (out, _, _) = run_forked("trap 'print dbg $BASH_COMMAND' DEBUG\necho hi\ntrap - DEBUG\necho after");
    // (As bash's: it runs before `trap - DEBUG` too.)
    assert_eq!(out, "dbg echo hi\nhi\ndbg trap - DEBUG\nafter\n");
    let (out, _, _) = run_forked("def f []\n  print 'in f'\ntrap 'print returned' RETURN\nf\nprint (len [1 2])\ntrap - RETURN\nf");
    assert_eq!(out, "in f\nreturned\n2\nin f\n");
    let (out, err, _) = run_forked("set -x\necho hi | tr a-z A-Z\nset +x\necho no");
    assert_eq!(out, "HI\nno\n");
    assert!(err.contains("+ echo hi | tr a-z A-Z\n") && !err.contains("echo no"), "{err}");
    let (_, err, _) = run_forked("set -v\nx = 1\nset +v\ny = 2");
    assert!(err.contains("x = 1\n") && !err.contains("y = 2"), "{err}");
    let (ns, _) = run(concat!(
        "false | true\n",
        "ps = $PIPESTATUS\n",
        "set -o pipefail\n",
        "r = (false | true)\n",
        "set +o pipefail\n",
        "r2 = (false | true)\n",
        "set -- a b\n",
    ));
    assert_eq!(repr(&ns, "ps"), "[1, 0]");
    assert_eq!(repr(&ns, "argv"), "['tessh', 'a', 'b']");
    Python::attach(|py| {
        let code = |k: &str| ns.bind(py).get_item(k).unwrap().unwrap().getattr("code").unwrap().extract::<i32>().unwrap();
        assert_eq!([code("r"), code("r2")], [1, 0]);
    });
}

/// mapfile/readarray, and `while read line <file` reading the file once.
#[test]
fn mapfile_and_read_loop() {
    let f = std::env::temp_dir().join(format!("tessh-rl-{}.txt", std::process::id()));
    std::fs::write(&f, "x\ny\nz\n").unwrap();
    let (ns, _) = run(&format!(
        concat!(
            "printf 'a\\nb\\nc\\n' | mapfile -t lines\n",
            "mapfile -t -s 1 -n 1 mid <<< \"a\\nb\\nc\"\n",
            "readarray <<< \"p\\nq\"\n",
            "keep = [k1 k2 k3]\n",
            "mapfile -t -O 1 keep <<< \"new\"\n",
            "seen = []\n",
            "def cb [i line]\n  seen.append [$i $line]\n",
            "mapfile -t -C cb -c 2 cbl <<< \"1\\n2\\n3\\n4\"\n",
            "got = []\n",
            "while read line <{f}\n  got.append $line\n",
            "again = []\n",
            "while read line <{f}\n  again.append $line\n",
        ),
        f = f.display()
    ));
    let _ = std::fs::remove_file(&f);
    assert_eq!(repr(&ns, "lines"), "['a', 'b', 'c']");
    assert_eq!(repr(&ns, "mid"), "['b']");
    assert_eq!(repr(&ns, "MAPFILE"), "['p\\n', 'q\\n']");
    assert_eq!(repr(&ns, "keep"), "['k1', 'new']");
    assert_eq!(repr(&ns, "seen"), "[[1, '2'], [3, '4']]");
    assert_eq!(repr(&ns, "got"), "['x', 'y', 'z']");
    assert_eq!(repr(&ns, "again"), "['x', 'y', 'z']");
}

/// coproc (named too), and time.
#[test]
fn coproc_and_time() {
    let (out, _, _) = run_forked(concat!(
        "import os\n",
        "coproc tr a-z A-Z\n",
        "os.write $COPROC[1] b\"hello\\n\"\n",
        "os.close $COPROC[1]\n",
        "read -u $COPROC[0] up\n",
        "print $up ((int $COPROC_PID) > 0)\n",
        "wait $COPROC_PID\n",
        "j = coproc REV -- rev\n",
        "os.write $REV[1] b\"abc\\n\"\n",
        "os.close $REV[1]\n",
        "read -u $REV[0] back\n",
        "print $back\n",
        "$j.wait\n",
    ));
    assert_eq!(out, "HELLO True\ncba\n");
    let (out, err, _) = run_forked("time sh -c 'echo timed'\ntime -p true");
    assert_eq!(out, "timed\n");
    assert!(err.contains("\nreal\t0m") && err.contains("\nuser\t") && err.contains("real 0."), "{err}");
}

/// complete -F as bash's (COMPREPLY from COMP_WORDS, COMP_CWORD, COMP_LINE,
/// COMP_POINT), and -o, -X, -P, -S, -G, -C.
#[test]
fn bash_style_completion() {
    let (ns, _) = run(concat!(
        "def _svc [cmd cur prev]\n",
        "  global COMPREPLY\n",
        "  COMPREPLY = [$w for w in [start stop status] if ($w.startswith $cur)]\n",
        "  if $COMP_CWORD > 1\n    COMPREPLY = [$prev]\n",
        "complete -F _svc svc\n",
        "complete -W 'alpha beta' -P pre- -S /x -X '*ta' ab\n",
        "complete -o default -W 'zz' dflt\n",
        "complete -C 'sh -c \"echo one; echo two\"' cc\n",
    ));
    Python::attach(|py| {
        let ns = ns.bind(py);
        let f = py.import("__tessh_shell__").unwrap().getattr("complete_for").unwrap();
        let got = |before: &str, word: &str| -> Option<Vec<String>> { f.call1((before, word, ns)).unwrap().extract::<(Vec<String>, Vec<String>)>().ok().map(|x| x.0) };
        assert_eq!(got("svc ", "st").unwrap(), ["start", "stop", "status"]);
        assert_eq!(ns.get_item("COMP_LINE").unwrap().unwrap().extract::<String>().unwrap(), "svc st");
        assert_eq!(ns.get_item("COMP_POINT").unwrap().unwrap().extract::<i64>().unwrap(), 6);
        assert_eq!(got("svc start ", "x").unwrap(), ["start"]);
        assert_eq!(got("ab ", "").unwrap(), ["pre-alpha/x"]);
        assert!(got("dflt ", "q").is_none(), "-o default: tessh's own");
        assert_eq!(got("cc ", "").unwrap(), ["one", "two"]);
    });
}

/// set -C (noclobber): > won't overwrite a file, >| and >> still write.
#[test]
fn noclobber() {
    let f = std::env::temp_dir().join(format!("tessh-noclobber-{}", std::process::id()));
    let _ = std::fs::remove_file(&f);
    let (out, _, _) = run_forked(&format!(
        "set -C\necho a >{f}\nr = (echo b >{f} 2>/dev/null)\nr2 = (print c >{f})?\necho d >>{f}\necho e >|{f}\nset +C\necho f >>{f}\nprint $r.code (bool $r2)",
        f = f.display()
    ));
    assert_eq!(out, "1 False\n");
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "e\nf\n");
    let _ = std::fs::remove_file(&f);
}

/// time and coproc with an indented block.
#[test]
fn time_and_coproc_blocks() {
    let (out, err, _) = run_forked(concat!(
        "time\n",
        "  echo 'in block'\n",
        "  x = 2\n",
        "print $x\n",
        "greeting = hello\n",
        "coproc UP\n",
        "  read line\n",
        "  print $greeting (.upper $line)\n",
        "import os\n",
        "os.write $UP[1] b\"there\\n\"\n",
        "os.close $UP[1]\n",
        "read -u $UP[0] back\n",
        "print $back\n",
        "wait $UP_PID\n",
    ));
    assert_eq!(out, "in block\n2\nhello THERE\n", "{err}");
    assert!(err.contains("\nreal\t"), "{err}");
}

/// set -f (noglob), set -n (noexec), set -o ignoreeof, $IGNOREEOF.
#[test]
fn noglob_noexec_ignoreeof() {
    let dir = std::env::temp_dir().join(format!("tessh-noglob-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.txt"), "").unwrap();
    let (out, _, _) = run_forked(&format!("cd {}\necho *.txt\nset -f\necho *.txt\nset +f\nset -n\necho not run", dir.display()));
    assert_eq!(out, "a.txt\n*.txt\n");
    let _ = std::fs::remove_dir_all(&dir);
    let (ns, _) = run("IGNOREEOF = 2");
    Python::attach(|py| {
        let ns = ns.bind(py);
        crate::shell::eof_reset();
        assert!(crate::shell::ignore_eof(py, ns));
        assert!(crate::shell::ignore_eof(py, ns));
        assert!(!crate::shell::ignore_eof(py, ns));
        crate::shell::eof_reset();
        ns.del_item("IGNOREEOF").unwrap();
        assert!(!crate::shell::ignore_eof(py, ns));
    });
}

/// set -o explicit: a name that isn't a function is an error, not a program;
/// \name and paths still run programs, functions and builtins still work.
#[test]
fn explicit_option() {
    let (out, err, _) = run_forked(concat!(
        "set -o explicit\n",
        "def hi []\n  print hi\n",
        "hi\n",
        "\\echo program\n",
        "/usr/bin/env echo path\n",
        "cd /\n",
        "set +o explicit\n",
        "echo back\n",
        "set -o explicit\n",
        "r = (ehco typo)\n",
        "print not reached\n",
    ));
    assert_eq!(out, "hi\nprogram\npath\nback\n", "{err}");
    assert!(err.contains("NameError") && err.contains("\\ehco runs the program"), "{err}");
}

/// $HISTCONTROL, $HISTIGNORE, $HISTSIZE and $HISTFILESIZE.
#[test]
fn history_variables() {
    let f = std::env::temp_dir().join(format!("tessh-histvars-{}", std::process::id()));
    std::fs::write(&f, "ls\npwd\nls\n").unwrap();
    let (ns, _) = run("HISTCONTROL = 'ignoreboth:erasedups'\nHISTIGNORE = 'cd *:&'\nHISTFILESIZE = 3\nHISTSIZE = 5");
    Python::attach(|py| {
        let ns = ns.bind(py);
        let p = |t: &str| crate::shell::history_policy(py, ns, t, &f);
        assert!(!p("ls").keep, "a dup of the last");
        assert!(!p(" secret").keep, "a leading space");
        assert!(!p("cd /tmp").keep, "HISTIGNORE");
        let keep = p("pwd");
        assert!(keep.keep && keep.erase);
        assert_eq!(keep.size, Some(5));
        std::fs::write(&f, "ls\npwd\nls\npwd\n").unwrap();
        crate::shell::history_trim(&f, &keep);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "ls\nls\npwd\n");
        std::fs::write(&f, "a\nb\nc\nd\ne\n").unwrap();
        crate::shell::history_trim(&f, &p("e"));
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "c\nd\ne\n");
    });
    let _ = std::fs::remove_file(&f);
}

/// fc -s and fc -e (an editor run on the commands), read -i (no terminal:
/// plain read), compopt.
#[test]
fn fc_and_compopt() {
    let dir = std::env::temp_dir().join(format!("tessh-fc-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("tessh")).unwrap();
    std::fs::write(dir.join("tessh/history"), "echo one\necho two\nfc -s two=three\n").unwrap();
    let ed = dir.join("ed.sh");
    std::fs::write(&ed, "#!/bin/sh\nsed -i 's/one/edited/' \"$1\"\n").unwrap();
    std::fs::set_permissions(&ed, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let (out, _, _) = run_forked(&format!(
        "$env.XDG_DATA_HOME = '{d}'\nfc -s two=three\nfc -e {ed} 1\n",
        d = dir.display(),
        ed = ed.display()
    ));
    assert_eq!(out, "echo three\nthree\necho edited\nedited\n");
    let hist = std::fs::read_to_string(dir.join("tessh/history")).unwrap();
    assert!(hist.ends_with("echo three\necho edited\n"), "{hist}");
    let _ = std::fs::remove_dir_all(&dir);
    let (ns, out) = run("complete -W 'a b' x\ncompopt -o nosort -o default x\ncompopt x\nread -e -i pre v <<< typed");
    assert!(out.contains("-o default") && out.contains("-o nosort") && out.contains("+o dirnames"), "{out}");
    assert_eq!(get::<String>(&ns, "v"), "typed");
}

/// At the prompt, time and coproc NAME alone open a block; coproc cat doesn't.
#[test]
fn time_and_coproc_open_blocks() {
    assert!(crate::repl::opens_block("time", &[]));
    assert!(crate::repl::opens_block("time -p", &[]));
    assert!(!crate::repl::opens_block("time sleep 1", &[]));
    assert!(crate::repl::opens_block("coproc", &[]));
    assert!(crate::repl::opens_block("coproc WORKER", &[]));
    assert!(!crate::repl::opens_block("coproc sh", &[]));
    assert!(!crate::repl::opens_block("coproc sh -c 'cat'", &[]));
}

/// alias and unalias, as bash's: the text with the words after it.
#[test]
fn aliases() {
    let (ns, out) = run(concat!(
        "alias say='echo said:'\n",
        "say hi there\n",
        "alias up='tr a-z A-Z'\n",
        "echo quiet | up\n",
        "alias echo='echo E:'\n",
        "echo looped\n",
        "alias say\n",
        "type say\n",
        "type -t say\n",
        "unalias echo\n",
        "echo plain\n",
        "missing = (alias nosuch 2>/dev/null)\n",
        "unalias -a\n",
        "gone = (type -t say 2>/dev/null)\n",
    ));
    assert_eq!(out, "said: hi there\nQUIET\nE: looped\nalias say='echo said:'\nsay is aliased to `echo said:'\nalias\nplain\n");
    Python::attach(|py| {
        let code = |k: &str| ns.bind(py).get_item(k).unwrap().unwrap().getattr("code").unwrap().extract::<i32>().unwrap();
        assert_eq!([code("missing"), code("gone")], [1, 1]);
    });
}

/// bash's own completions, borrowed: a program's -F function run by a bash
/// that loaded the completion script, its COMPREPLY offered.
#[test]
fn bash_completion_bridge() {
    let f = std::env::temp_dir().join(format!("tessh-bashcomp-{}", std::process::id()));
    std::fs::write(&f, "_mycmd() { COMPREPLY=($(compgen -W \"alpha beta $COMP_CWORD\" -- \"$2\")); }\ncomplete -F _mycmd mycmd\ncomplete -W 'one two' wordy\n").unwrap();
    let (ns, _) = run("def mine [x] = $x");
    Python::attach(|py| {
        let os = py.import("os").unwrap();
        os.getattr("environ").unwrap().set_item("TESSH_BASH_COMPLETION", f.to_string_lossy().to_string()).unwrap();
        let sh = py.import("__tessh_shell__").unwrap();
        let st = sh.getattr("_bash_state").unwrap();
        st.set_item("proc", py.None()).unwrap();
        st.set_item("script", py.None()).unwrap();
        st.set_item("failed", false).unwrap();
        let ns = ns.bind(py);
        let bc = sh.getattr("bash_complete").unwrap();
        let got = |b: &str, w: &str| -> Option<Vec<String>> { bc.call1((b, w, ns)).unwrap().extract().ok() };
        if sh.getattr("_full_bash").unwrap().call0().unwrap().is_none() {
            eprintln!("no bash with programmable completion here: skipped");
            return;
        }
        assert_eq!(got("mycmd ", "al").unwrap(), ["alpha"]);
        assert_eq!(got("ls | mycmd x ", "").unwrap(), ["alpha", "beta", "2"]);
        assert_eq!(got("wordy ", "t").unwrap(), ["two"]);
        assert!(got("nosuchcommand ", "").is_none(), "no spec: tessh's own");
        assert!(got("mine ", "").is_none(), "a tessh function: tessh's own");
        os.getattr("environ").unwrap().set_item("TESSH_BASH_COMPLETION", "0").unwrap();
        assert!(got("mycmd ", "al").is_none(), "off");
        os.getattr("environ").unwrap().del_item("TESSH_BASH_COMPLETION").unwrap();
        st.set_item("script", py.None()).unwrap();
    });
    let _ = std::fs::remove_file(&f);
}

/// bash's `{ …; } >f`, `( … ) | c`, `{ …; } &` and `( … )`: do or
/// subshell with a block under it and a redirection, a pipe or & after.
/// A function first in a pipe sends what it prints down it.
#[test]
fn block_redirections_pipes_and_subshells() {
    let (out, err, code) = run_forked(concat!(
        "import tempfile\n",
        "cd (tempfile.mkdtemp)\n",
        "do >log.txt\n  echo a\n  n = 5\n  print b\n",
        "print n $n\n",
        "cat log.txt\n",
        "do >>log.txt\n  echo c\n",
        "wc -l <log.txt\n",
        "do | sort -r\n  echo 1\n  echo 3\n  echo 2\n",
        "do 2>&1 | tr a-z A-Z\n  echo out\n  sh -c 'echo err >&2'\n",
        "x = do | wc -l\n  echo a\n  echo b\n",
        "print got ($x.strip)\n",
        "def nums []\n  print 1\n  print 2\n",
        "nums | tac\n",
        "print (nums | str.upper)\n",
        "here = (pwd)\n",
        "subshell\n  cd /\n  z = 1\n  pwd\n",
        "print same ((pwd) == $here) ('z' in (globals))\n",
        "subshell | tr a-z A-Z\n  echo lower\n  print py\n",
        "subshell\n  exit 3\n",
        "print sub $?\n",
        "do &\n  sleep 0.1\n  echo bg-done\n",
        "wait\n",
        "print end\n",
    ));
    assert_eq!(err, "");
    assert_eq!(out, "n 5\na\nb\n3\n3\n2\n1\nOUT\nERR\ngot 2\n2\n1\n1\n2\n\n/\nsame True False\nLOWER\nPY\nsub 3\nbg-done\nend\n");
    assert_eq!(code, 0);
    for (line, opens) in [("do >log", true), ("do | sort", true), ("do &", true), ("x = do | wc -l", true), ("subshell", true), ("subshell | sort", true), ("do print 1", false), ("do", true)] {
        assert_eq!(crate::repl::opens_block(line, &[]), opens, "{line}");
    }
}

/// `a |& b`, `<file cmd`, a bare `>file`, `*[1 2]`, `f k=[a b]`, docstrings.
#[test]
fn small_bash_forms() {
    let (out, err, _) = run_forked(concat!(
        "import tempfile os\n",
        "cd (tempfile.mkdtemp)\n",
        "sh -c 'echo err >&2' |& tr a-z A-Z\n",
        "printf 'x\\n' >in.txt\n",
        "<in.txt cat\n",
        "2>/dev/null ls nosuchfile\n",
        "print st $?\n",
        ">in.txt\n",
        "print size (os.path.getsize 'in.txt')\n",
        "def f [*xs]\n  'Says the items.'\n  print $xs\n",
        "f *[1 2]\n",
        "print $f.__doc__\n",
        "def g [**k]\n  print $k\n",
        "g languages=[fr de] one=[x]\n",
        "def h []\n  'only a string: its value'\n",
        "print (h) $h.__doc__\n",
    ));
    assert_eq!(err, "");
    assert_eq!(out, "ERR\nx\nst 2\nsize 0\n(1, 2)\nSays the items.\n{languages: ['fr' 'de'] one: ['x']}\nonly a string: its value None\n");
}

/// complete -o filenames (folders get /, specials a backslash) and -o
/// nospace (the options come back with the names); logout.tsh's place.
#[test]
fn complete_options_and_logout_file() {
    let (ns, _) = run(concat!(
        "import tempfile os\n",
        "d = (tempfile.mkdtemp)\n",
        "os.mkdir \"$d/sub dir\"\n",
        "touch \"$d/plain\"\n",
        "complete -o filenames -G \"$d/*\" fc1\n",
        "complete -o nospace -W 'key= other' ns1\n",
    ));
    Python::attach(|py| {
        let ns = ns.bind(py);
        let d: String = ns.get_item("d").unwrap().unwrap().extract().unwrap();
        let f = py.import("__tessh_shell__").unwrap().getattr("complete_for").unwrap();
        let (names, opts): (Vec<String>, Vec<String>) = f.call1(("fc1 ", "", ns)).unwrap().extract().unwrap();
        assert_eq!(names, [format!("{d}/plain"), format!("{d}/sub\\ dir/")]);
        assert!(opts.is_empty());
        let (names, opts): (Vec<String>, Vec<String>) = f.call1(("ns1 ", "k", ns)).unwrap().extract().unwrap();
        assert_eq!((names, opts), (vec!["key=".to_string()], vec!["nospace".to_string()]));
    });
    let p = crate::login::logout_file();
    assert!(p.ends_with("tessh/logout.tsh"));
}

/// cd -- -dir: after --, a word starting with - is a folder, not an option.
#[test]
fn cd_dashdash_completes_dash_folders() {
    let (ns, _) = run(concat!(
        "import tempfile os\n",
        "d = (tempfile.mkdtemp)\n",
        "os.mkdir \"$d/-odd\"\n",
        "os.mkdir \"$d/plain\"\n",
        "cd $d\n",
    ));
    Python::attach(|py| {
        let ns = ns.bind(py);
        let labels = |line: &str| -> Vec<String> { crate::repl::complete_items(py, ns, line, line.len()).2.into_iter().map(|i| i.insert).collect() };
        assert_eq!(labels("cd -- -"), ["-odd/"]);
        assert!(!labels("cd -").iter().any(|l| l == "-odd/"));
    });
}

/// A program redirected from a named pipe in the background doesn't stop
/// tessh until the other end opens (`cat <fifo &`); $HISTCMD is 1 in a script.
#[test]
fn fifo_redirection_and_histcmd() {
    let (out, err, code) = run_forked(concat!(
        "import tempfile\n",
        "cd (tempfile.mkdtemp)\n",
        "mkfifo ff\n",
        "cat <ff &\n",
        "print started\n",
        "echo through >ff\n",
        "wait\n",
        "cat ff >got.txt &\n",
        "echo again >ff\n",
        "wait\n",
        "cat got.txt\n",
        "print hc $HISTCMD\n",
    ));
    assert_eq!((out.as_str(), err.as_str(), code), ("started\nthrough\nagain\nhc 1\n", "", 0));
}

/// bash's break N and continue N; eval $code runs tessh text; and/or are
/// words only between two barewords.
#[test]
fn break_n_eval_and_bareword_and_or() {
    let (ns, out) = run(concat!(
        "for i in [1 2 3]\n  for j in [1 2 3]\n    if $j == 2\n      continue 2\n    print c $i $j\n",
        "for i in [1 2]\n  for j in [1 2 3]\n    for k in [1 2]\n      if $j == 2\n        break 2\n      print b $i $j $k\n",
        "def f []\n  n = 0\n  while true\n    for x in [1 2]\n      n += 1\n      if $n > 3\n        break 9\n  return $n\n",
        "print f (f)\n",
        "for i in [1 2]\n  break 1\nprint after $i\n",
        "x = 0\n",
        "print ($x or default) ($x == 0 and yes) (1 and $x)\n",
        "print 'salt and pepper'\n",
        "cmd = 'echo from eval'\n",
        "eval $cmd\n",
        "eval 'y = 7'\n",
        "z = (builtins.eval '2 ** 5')\n",
    ));
    assert_eq!(out, "c 1 1\nc 2 1\nc 3 1\nb 1 1 1\nb 1 1 2\nb 2 1 1\nb 2 1 2\nf 4\nafter 1\ndefault yes 0\nsalt and pepper\nfrom eval\n");
    assert_eq!(get::<i64>(&ns, "y"), 7);
    assert_eq!(get::<i64>(&ns, "z"), 32);
    let msg = |s: &str| check_one(s).into_iter().map(|e| e.3).collect::<Vec<_>>().join("; ");
    assert!(msg("break 2").contains("outside a loop"), "{}", msg("break 2"));
    assert!(msg("for i in [1]\n  break 0").contains("out of range"));
}

#[test]
fn none_coalesce_op() {
    let (ns, _) = run(concat!(
        "calls = [0]\n",
        "def bump\n  $calls[0] = $calls[0] + 1\n  return 99\n",
        "a = None ?? fallback\n",
        "b = \"\" ?? fallback\n",
        "c = 0 ?? 42\n",
        "d = False ?? True\n",
        "e = 7 ?? (bump)\n",
        "f = None ?? None ?? 11\n",
        "g = $env.TESSH_UNSET_TEST_VAR_XYZ ?? default_env\n",
    ));
    assert_eq!(get::<String>(&ns, "a"), "fallback");
    assert_eq!(get::<String>(&ns, "b"), "");
    assert_eq!(get::<i64>(&ns, "c"), 0);
    assert_eq!(get::<bool>(&ns, "d"), false);
    assert_eq!(get::<i64>(&ns, "e"), 7);
    assert_eq!(get::<i64>(&ns, "f"), 11);
    assert_eq!(get::<String>(&ns, "g"), "default_env");
    assert_eq!(get::<Vec<i64>>(&ns, "calls"), vec![0]);
}

#[test]
fn def_returning_none_does_not_implicit_return() {
    let (ns, _) = run(concat!(
        "def side_effect -> None\n",
        "  xs = [1 2 3]\n",
        "  xs.pop\n",
        "res = (side_effect)\n",
    ));
    assert!(get::<Option<i64>>(&ns, "res").is_none());
}

#[test]
fn bare_dotted_zero_arg_calls_in_expressions() {
    let (ns, _) = run(concat!(
        "import os\n",
        "from pathlib import Path\n",
        "here = os.getcwd\n",
        "p = Path /etc/hosts\n",
        "missing = Path /nonexistent_tessh_test_xyz\n",
        "is_f = p.is_file\n",
        "not_missing = not missing.is_file\n",
        "both = p.exists and not missing.exists\n",
        "filtered = [$x.name for x in [$p $missing] if x.is_file]\n",
        "bound_method_callable = callable $p.is_file\n",
        "bare_file = index.html\n",
        "builtin_file = list.txt\n",
        "cmd_arg = (echo p.is_file)\n",
    ));
    assert!(!get::<String>(&ns, "here").is_empty());
    assert_eq!(get::<bool>(&ns, "is_f"), true);
    assert_eq!(get::<bool>(&ns, "not_missing"), true);
    assert_eq!(get::<bool>(&ns, "both"), true);
    assert_eq!(get::<Vec<String>>(&ns, "filtered"), vec!["hosts".to_string()]);
    assert_eq!(get::<bool>(&ns, "bound_method_callable"), true);
    assert_eq!(get::<String>(&ns, "bare_file"), "index.html");
    assert_eq!(get::<String>(&ns, "builtin_file"), "list.txt");
    assert_eq!(get::<String>(&ns, "cmd_arg").trim(), "p.is_file");
}

#[test]
fn quoted_list_interpolation_uses_tessh_quoting() {
    let (ns, _) = run(concat!(
        "xs = [\"a b\" \"c\" \"it's\" '$HOME' \"\" 42]\n",
        "s = \"$xs\"\n",
        "t = \"$(tuple [\"x y\" \"z\"])\"\n",
        "empty = \"$([])\"\n",
        "r = \"${xs!r}\"\n",
    ));
    assert_eq!(get::<String>(&ns, "s"), "'a b' c \"it's\" '$HOME' '' 42");
    assert_eq!(get::<String>(&ns, "t"), "'x y' z");
    assert_eq!(get::<String>(&ns, "empty"), "");
    assert_eq!(get::<String>(&ns, "r"), "['a b', 'c', \"it's\", '$HOME', '', 42]");
}
