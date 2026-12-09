# Advanced bensh Scripting Guide
<!-- help: advanced abs advanced-guide abs-guide bash-to-bensh porting -->

This is Mendel Cooper's *Advanced Bash-Scripting Guide* (the ABS Guide,
version 10, 10 March 2014), ported to bensh. Every chapter follows the
original, and every example script is there twice: a bensh version, with
what it printed, and the original bash. Compare them to see how a bash
habit is written in bensh, and where bensh does it another way.

`help advanced` shows this page in bensh, and `help abs-loops` (or any
chapter's `abs-` name) one chapter. In Tessera it's the second guide on the
bensh Guide page.

## Licence
<!-- help: abs-licence abs-license public-domain -->

The ABS Guide is in the public domain. Its title page says it "is herewith
granted to the Public Domain. No copyright!", and its copyright appendix
(Appendix S, <https://tldp.org/LDP/abs/html/copyright.html>) that "There
can be NO restrictions" on copying and distributing it or any derivative.
The original text and example scripts used here come from that release (the
`abs-guide_10` source archive). This port keeps the author's name and
credits, as a courtesy: the scripts' own credit lines are kept in the bash
versions, and examples contributed by others say so. The author asked, not
as a condition, that the book not be used in lawsuits against the open
source community.

## How to read it
<!-- help: abs-conventions abs-how-to-read -->

Each example has two versions. On Tessera's Guide page and in bensh's
full-screen guide they're two tabs, **bensh** (shown first) and **bash
(original)**, and switching one switches every example's (`t` does it by
key in bensh's). In `help` and in the Markdown the bash comes first, then
the bensh.

- **bash**: the original script, as the ABS Guide has it (its file name is
  in the heading). Where it printed something else than the bensh version,
  an `output bash` block shows what.
- **bensh**: the same script in bensh, starting `#!/usr/bin/env bensh`, and
  under it the **output** it printed. It runs: the guide's test runs every
  one as a script, `ex.ben`, in a scratch folder and checks what it prints.
  (A few run bensh itself again, through `/proc/self/exe`; they're marked
  `bensh script` and checked with the bensh program instead.)

Scripts that need root, delete files, read a terminal or reach the network
are shown working on a scratch folder or on made-up input instead, and say
so. What bensh can't do yet is marked **Gap** where it comes up, and the
last chapter lists them all.

bensh is Python underneath, so a lot of what the ABS Guide teaches as
tricks (arrays, string slicing, arithmetic, `printf -v`, `eval`) is plain
Python in bensh, and its programs (`grep`, `sed`, `awk`, `find`) run as
they do in bash. The bensh guide (`help`) explains the language; this guide
assumes you've skimmed it.

The prose here is a short summary of the ABS Guide's, with bensh's side of
it; the original is at <https://tldp.org/LDP/abs/html/>.
