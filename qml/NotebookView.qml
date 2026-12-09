import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtWebEngine
import QtQuick.Dialogs
import Tessera
import Tessera.Native

// The pane as a notebook (like Jupyter): one card per cell. A command run in
// the pane (typed in the editor, or in the terminal) becomes a cell, its
// output shown for what it is: terminal text with its colors, JSON, a table,
// HTML (a real browser view), Markdown, SVG, a picture. The kind is
// recognised (rules, then the AI for the rest) and can be changed per cell.
//
// It's also a Jupyter notebook: cells can be written and run here, with this
// pane's shell or any Jupyter kernel (Python from Nix, an installed one), and
// Markdown cells sit between them. It opens and saves .ipynb files; one that
// isn't a file yet is kept with the pane's session.
//
// Keys, while editing a cell (as in the pane's editor): Enter runs it and goes
// on, a tap of right Shift (or Shift+Enter) is a new line, Ctrl+Enter runs
// it, Alt+Enter runs it and adds one below, Tab completes (from the kernel),
// Esc leaves the cell. Between cells: Up/Down (or k/j) move, Enter edits, A/B
// add above/below, D D deletes (Z brings it back), M/Y make it Markdown/code,
// O hides its output, Ctrl+S saves.
FocusScope {
    id: nb
    property var view: null             // the pane's TerminalView (its shell runs cells)
    property var controller: null
    property var themeData: ({})
    property string fontFamily: "monospace"
    property string path: ""            // the .ipynb, or "" for the pane's own notebook
    property string storeKey: ""        // the session an unsaved notebook is kept with
    property string markdownStyle: "rich"  // Markdown by default: "rich" or "text"
    signal markdownStylePicked(string style)
    signal pathPicked(string path)      // saved as a file
    property bool jobsOnly: false       // a terminal tab's: only its jobs list shows
    signal commandRequested(string command)   // run in the pane's shell, as if typed
    signal insertRequested(string text)       // into the pane's editor
    signal viewRequested(string path)         // a file, shown over the pane
    signal focusInputRequested()              // focus the pane's input box

    // The notebook's kernels, in its host's tesserad ("host//nb-..." for
    // another host's). A pane's notebook keeps its key with it, so its
    // kernels (run on while the window was closed) are found again.
    property string sshHost: ""
    property string keyBase: "nb-" + Math.random().toString(36).slice(2)
    // A notebook file's kernels are known by the file (they run on while the
    // window is closed, and are found when it opens again).
    function fileKey(p) { let h = 5381; for (let i = 0; i < p.length; ++i) h = ((h * 33) ^ p.charCodeAt(i)) >>> 0; return "nb-f-" + h.toString(36) }
    property bool quitting: false       // the app is quitting: kernels stay
    property bool keepKernels: false    // its window is closing: kernels stay
    readonly property string key: (sshHost !== "" ? sshHost + "//" : "") + keyBase
    readonly property string fileName: path.replace(/^.*\//, "")
    readonly property string folder: path.indexOf("/") >= 0 ? path.replace(/\/[^/]*$/, "") : (view ? view.pwd : "")
    property bool dirty: false
    property int shellPid: 0            // the pane's shell (kernels start with its environment)
    property string loadError: ""
    property string saveError: ""
    property var metadata: ({})
    property bool loaded: false

    // ---- kernel -------------------------------------------------------------------
    property var kernels: []            // [{name, display, language}]
    // tessh's indentation (as in the pane's editor): the lines that take a
    // block, and where an else, elif, except or finally goes.
    readonly property var tesshBlocks: ["def", "class", "if", "elif", "else", "while", "for", "try", "except", "except*", "finally", "with", "match", "case", "defmacro", "quasi", "do", "async", "fn", "lambda"]
    readonly property var tesshOpeners: ({ "if": ["elif", "else"], "elif": ["elif", "else"], "for": ["else"], "while": ["else"], "try": ["except", "finally"], "except": ["except", "else", "finally"], "else": ["finally"] })
    function tesshHead(line) {
        const w = line.trim().split(/\s+/)
        let h = w[0] || ""
        if (w.length > 2 && /^(=|\+=|-=)$/.test(w[1])) h = w[2]
        if (h === "async" && w.length > 1) h = w[1]
        return h
    }
    function tesshOpens(line) {
        const t = line.trim(), w = t.split(/\s+/), h = tesshHead(line)
        if (t === "" || t[0] === "#") return false
        if (/[([{]$/.test(t)) return true
        if ((h === "def" || h === "class") && w.indexOf("=") > 0) return false
        if ((h === "fn" || h === "lambda") && w.length > 2) return false
        if ((h === "quasi" || h === "do") && w.length > 1) return false
        if (h === "if" && w.indexOf("then") > 0) return false
        return tesshBlocks.indexOf(h) >= 0
    }
    function tesshAlign(above, word, ind) {
        const lines = above.split("\n")
        for (let i = lines.length - 1; i >= 0; i--) {
            const l = lines[i]
            if (l.trim() === "") continue
            const li = l.length - l.replace(/^ +/, "").length
            if (li > ind) continue
            const ok = tesshOpeners[tesshHead(l)]
            if (ok && ok.indexOf(word) >= 0) return li
            if (li < ind && li === 0) break
        }
        return ind
    }
    property string kernelName: "tessera-shell"
    // What a pane's notebook (and a new notebook) runs cells in until one is
    // picked in its own list (Preferences › Notebook kernel; settings'
    // notebook_kernel): a kernel's name ("tessh", "python3",
    // "tessera-sh-zsh"), a language ("python", "fish") or "tessera-shell",
    // the pane's own shell. One it can't find: the pane's shell.
    property string defaultKernel: "bensh"
    // (Picked in this notebook's list: kept, whatever the default.)
    property bool kernelPicked: false
    function defaultKernelName() {
        const v = defaultKernel.trim()
        const shell = view ? "tessera-shell" : (kernels.length ? kernels[0].name : "")
        if (v === "" || v === "tessera-shell" || v === "shell") return shell
        const k = kernels.find(x => x.name === v) || langSpec(v)
        return k ? k.name : shell
    }
    onDefaultKernelChanged: {
        if (!loaded || kernelPicked) return
        const n = defaultKernelName()
        if (n !== kernelName) { setKernel(n); touch() }
    }
    // (The default kernel only in the list later (tesserad just started,
    // another host's kernels found): a notebook nothing has run in yet takes it.)
    function takeDefault() {
        if (!loaded || kernelPicked || path !== "" || kernelState !== "") return
        const n = defaultKernelName()
        if (n !== "" && n !== kernelName) setKernel(n)
    }
    onKernelsChanged: takeDefault()
    onViewChanged: { kernelDir = ""; takeDefault() }
    // (The shell placeholder alone means the real list hasn't arrived yet:
    // keep asking, so a first answer before the daemon was ready isn't final.)
    Timer { interval: 2000; repeat: true; running: nb.visible && nb.controller !== null && nb.kernels.length <= 1; onTriggered: nb.listKernels() }
    property string kernelState: ""     // "", starting, idle, busy, dead
    property string kernelMessage: ""
    property string language: "bash"
    property string languageVersion: ""
    property var directoryReports: ({})
    function directoryFor(l) {
        const k = sameLang(l, runsIn) ? key : langKey(l), r = directoryReports[k]
        return r && r.cwd && (r.mode === "fixed" || r.mode === "blocked" || path !== "") ? r.cwd : shellDir
    }
    readonly property var kernel: kernels.find(k => k.name === kernelName) || null
    readonly property bool shellKernel: kernelName === "tessera-shell"
    // (A language with no kernel at all, Jupyter's or Tessera's own (replk:
    // data, config and document languages): each cell on its own, as a
    // program, in the pane's shell, as the input editor runs it.)
    readonly property bool oneShot: kernelName.startsWith("tessera-run:")
    readonly property bool viaShell: shellKernel || oneShot
    readonly property bool kernelUp: viaShell || kernelState === "idle" || kernelState === "busy"
    readonly property string codeLang: shellKernel ? "bash" : language
    // (What runs a cell with no language of its own: the pane's shell by its
    // name, so bash from a zsh pane goes to bash's kernel, not to zsh.)
    readonly property string runsIn: shellKernel ? (shellName || "bash") : language
    property var queue: []              // cells waiting for the kernel to come up

    // (Asked in the background; `done` runs once the list is in.)
    property int kernelsSeq: 0
    property int kernelsApplied: 0
    function listKernels(done) {
        const s = ++kernelsSeq, h = sshHost
        const apply = (json) => {
            // (An older answer than one shown, or another host's: not shown.)
            if (s > kernelsApplied && h === sshHost) {
                let got = []
                try { got = JSON.parse(json) } catch (e) {}
                // (An empty answer once kernels are known: tesserad was busy
                // or just starting; keep the list rather than losing it.)
                if (got.length === 0 && kernels.length > 1) { if (done) done(); return }
                kernelsApplied = s
                let ks = []
                if (view) ks.push({ name: "tessera-shell", display: "This pane's shell", language: "bash" })
                ks = ks.concat(got)
                // (Then every language Tessera can run code in without a kernel.)
                let run = []
                try { run = JSON.parse(controller.runnableLanguages()) } catch (e) {}
                const more = run.filter(r => !ks.some(k => k.name !== "tessera-shell" && sameLang(k.language, r[0])))
                    .map(r => ({ name: "tessera-run:" + r[0], display: r[1] + " (each cell on its own)", language: r[0], oneShot: true }))
                    .sort((a, b) => a.display.toLowerCase() < b.display.toLowerCase() ? -1 : 1)
                kernels = ks.concat(more)
                // (Logged when it went wrong, so the journal says why.)
                if (kernels.length <= 1 || (controller && controller.testEnv("KERNEL_LOG") !== ""))
                    console.log("kernels: " + kernels.length + " host=" + JSON.stringify(sshHost) + " got=" + got.length + " json=" + json.length)
            }
            if (done) done()
        }
        if (!controller) { if (done) done(); return }   // (no controller yet: don't clear what's there)
        Async.call(controller, k => controller.jupyterKernels(k, h), apply)
    }
    function pickKernel(spec) {
        // The notebook's own kernel, else one for its language; a shell
        // notebook (or none said) runs in the pane's shell.
        const want = spec && spec.name ? spec.name : ""
        const lang = (spec && spec.language) || (metadata.language_info && metadata.language_info.name) || ""
        if (want === "" && lang === "") {
            kernelName = defaultKernelName()
            language = kernel ? kernel.language : "bash"
            return
        }
        if (want === "bash" || lang === "bash" || want === "tessera-shell") {
            kernelName = view ? "tessera-shell" : (kernels.length ? kernels[0].name : "")
            language = "bash"
            return
        }
        const k = kernels.find(x => x.name === want)
            || kernels.find(x => x.language === lang && x.name === "python3")
            || kernels.find(x => x.language === lang && x.name !== "tessera-nix-python")
            || kernels.find(x => x.language === lang)
        kernelName = k ? k.name : (kernels.length ? kernels[0].name : "")
        language = k ? k.language : lang
    }
    function startKernel() {
        if (!controller || kernelName === "" || viaShell) return
        kernelState = "starting"
        kernelMessage = ""
        controller.jupyterStart(key, kernelName, path !== "" ? folder : shellDir, shellPid, storeKey)
    }
    function stopRunning() {
        // (Background jobs go on: they're not the kernel's.)
        for (let i = 0; i < cells.count; ++i) if (cells.get(i).running && cells.get(i).tid <= 0 && cells.get(i).job <= 0) cells.setProperty(i, "running", false)
        queue = []
    }
    function restartKernel() {
        if (viaShell) return
        controller.jupyterStop(key)
        const dirs = Object.assign({}, directoryReports); delete dirs[key]; directoryReports = dirs
        stopRunning()
        kernelState = ""
        startKernel()
    }
    function changeKernel(name) {
        kernelPicked = true
        setKernel(name)
    }
    function setKernel(name) {
        if (name === kernelName) return
        controller.jupyterStop(key)
        const dirs = Object.assign({}, directoryReports); delete dirs[key]; directoryReports = dirs
        stopRunning()
        kernelState = ""
        kernelName = name
        language = kernel ? kernel.language : language
        touch()
    }
    Connections {
        target: nb.controller
        function onKernelsReady(host) {
            if (host !== nb.sshHost) return
            nb.listKernels()
        }
        function onJupyterEvent(key, json) {
            if (key === "tesserad" || key.endsWith("//tesserad")) {
                let ue
                try { ue = JSON.parse(json) } catch (x) { return }
                if (ue.type !== "daemon.updated" || key !== (nb.sshHost ? nb.sshHost + "//tesserad" : "tesserad")) return
                const retry = nb.updateRetry
                nb.updateRetry = null
                if (!ue.ok) { if (retry) nb.kernelMessage = "tesserad didn't update: " + (ue.error || "no answer"); return }
                // (The kernels were stopped for the update: back, as before it.)
                if (nb.kernelState === "dead" && !nb.viaShell) { nb.kernelState = ""; nb.startKernel() }
                if (retry) retry()
                return
            }
            if (key.startsWith(nb.key + "~")) {
                let le
                try { le = JSON.parse(json) } catch (x) { return }
                nb.langEvent(key.substring(nb.key.length + 1), le)
                return
            }
            if (key !== nb.key) return
            let e
            try { e = JSON.parse(json) } catch (x) { return }
            if (e.type !== "complete") nb.kernelEvent(e)
        }
    }
    function indexOf(cid) {
        for (let i = 0; i < cells.count; ++i) if (cells.get(i).cid === cid) return i
        return -1
    }
    // Kernels asking for input (input(), readline): cid -> {prompt, password, key}.
    property var asking: ({})
    function setAsking(cid, a) { const m = Object.assign({}, asking); if (a) m[cid] = a; else delete m[cid]; asking = m }
    function answer(cid, text) {
        const a = asking[cid]
        if (!a) return
        controller.jupyterInput(a.key, text)
        // (What was asked and answered stays in the output, as Jupyter shows it.)
        const i = indexOf(cid)
        if (i >= 0) addOutput(i, { output_type: "stream", name: "stdout", text: (a.prompt || "") + (a.password ? "\u2022\u2022\u2022\u2022" : text) + "\n" })
        setAsking(cid, null)
    }
    function kernelEvent(e, fromKey) {
        const reported = e.cwd_after || (e.type === "info" ? e.cwd : "")
        if (reported) {
            const dirs = Object.assign({}, directoryReports)
            dirs[fromKey || key] = { cwd: reported, mode: e.directory_mode || "mutable" }
            directoryReports = dirs
        }
        // (A tessh program to run in the terminal: the event's tty, or, through
        // an older tesserad that passes only the prompt on, in the prompt.)
        if (e.type === "input") {
            let tty = e.tty || null
            const M = "\x1b]tessera-tty;", p = e.prompt || ""
            if (!tty && p.startsWith(M)) { try { tty = JSON.parse(p.substring(M.length)) } catch (x) {} }
            if (tty) { if (e.again) adoptTty(e.cell, tty, fromKey || key); else runTty(e.cell, tty, fromKey || key); return }
        }
        if (e.type === "input") { setAsking(e.cell, { prompt: e.prompt || "", password: !!e.password, key: fromKey || key }); return }
        if (e.type === "status") {
            kernelState = e.state
            if (e.message !== undefined) kernelMessage = e.message
            if (e.no_nix) Window.window.nixHelp(kernelName, sshHost)
            if (e.state === "idle" && queue.length > 0) { const q = queue; queue = []; for (const c of q) execute(c) }
            if (e.state === "dead") stopRunning()
        } else if (e.type === "info") {
            if (e.language) language = e.language
            languageVersion = e.version || ""
        } else {
            const i = indexOf(e.cell)
            if (i < 0) return
            if (e.type === "count") cells.setProperty(i, "count", e.count)
            else if (e.type === "clear") {
                nb.flushOutput(e.cell)
                if (e.wait) cells.setProperty(i, "clearPending", true)
                else cells.setProperty(i, "outputs", "[]")
            } else if (e.type === "output") addOutput(i, e.output)
            else if (e.type === "exec") {
                // (A program a tessh cell runs, and what with: its details.)
                let xs = []
                try { xs = JSON.parse(cells.get(i).execs) } catch (x) {}
                cells.setProperty(i, "execs", JSON.stringify(xs.concat([e.exec]).slice(-50)))
            }
            else if (e.type === "done") {
                if (asking[e.cell]) setAsking(e.cell, null)
                // (Its program went to the background: the card is the job's now.)
                if (cells.get(i).jobTty && cells.get(i).job > 0) { if (e.count !== null && e.count !== undefined) cells.setProperty(i, "count", e.count); return }
                cells.setProperty(i, "running", false)
                // (Whether a card still has the terminal: this one doesn't now.)
                updateOwnRun()
                if (e.count !== null && e.count !== undefined) cells.setProperty(i, "count", e.count)
                cells.setProperty(i, "ended", Date.now())
                cells.setProperty(i, "failed", e.status !== "ok" || (e.exit || 0) !== 0)
                if (e.exit) cells.setProperty(i, "status", e.exit)
                if (e.cwd) cells.setProperty(i, "cwd", e.cwd)
                if (e.cwd_after) {
                    cells.setProperty(i, "cwdAfter", e.cwd_after)
                    if (path === "" && e.directory_mode !== "fixed" && e.directory_mode !== "unavailable" && e.directory_mode !== "blocked") kernelDir = e.cwd_after
                }
                if (e.directory_warning) addOutput(i, { output_type: "stream", name: "stderr", text: e.directory_warning + "\n" })
                // The backend reads and hands back directory changes before
                // sending done, including while no window is attached.
                // (Stopped at an error: the cells waiting after it don't run.)
                if (e.status === "error") for (let j = 0; j < cells.count; ++j) if (cells.get(j).running && cells.get(j).tid <= 0 && cells.get(j).job <= 0 && cells.get(j).started > cells.get(i).started) cells.setProperty(j, "running", false)
                touch()
            }
        }
    }
    // Output as it comes, in batches: a chatty program sends thousands of
    // chunks, and each one used to read and write the card's whole output
    // again (and lay it all out again): a long ls -R took gigabytes and
    // crawled. Stream text waits here (cid -> [outputs]) a moment, then goes
    // in at once.
    property var outPending: ({})
    Timer { id: outFlush; interval: 120; onTriggered: nb.flushOutputs() }
    function addOutput(i, out) {
        const c0 = cells.get(i)
        if (out.output_type === "stream" && c0 && !(c0.jobTty && c0.job > 0)) {
            const p = outPending[c0.cid] || (outPending[c0.cid] = [])
            const l = p[p.length - 1]
            if (l && l.name === out.name) l.text += out.text
            else p.push({ output_type: "stream", name: out.name, text: out.text })
            if (!outFlush.running) outFlush.start()
            return
        }
        if (c0) flushOutput(c0.cid)
        addOutputNow(i, out)
    }
    function flushOutputs() { for (const cid in outPending) flushOutput(cid) }
    function flushOutput(cid) {
        const p = outPending[cid]
        if (!p) return
        delete outPending[cid]
        const i = indexOf(cid)
        if (i < 0) return
        for (const o of p) addOutputNow(i, o)
    }
    function addOutputNow(i, out) {
        let outs = []
        try { outs = JSON.parse(cells.get(i).outputs) } catch (x) {}
        if (cells.get(i).clearPending) { outs = []; cells.setProperty(i, "clearPending", false) }
        // (A card whose terminal program went to the background: the job's
        // text stays last, what else comes goes before it.)
        const c = cells.get(i)
        const tail = c.jobTty && c.job > 0 ? outs.splice(Math.min(c.jobAt, outs.length)) : []
        // (Stream text goes on the last stream output of the same name.)
        const last = outs[outs.length - 1]
        if (out.output_type === "stream" && last && last.output_type === "stream" && last.name === out.name) last.text += out.text
        else outs.push(out)
        // (A folder card (ls, cd) shows the folder, not what the program
        // printed: only the end of that is kept — an ls -lR's megabytes, read
        // and written again with each batch, held the whole window up.)
        if (out.output_type === "stream" && isFolderCard(c)) {
            const cap = 65536
            let total = 0
            for (const o of outs) if (o.output_type === "stream") total += o.text.length
            for (const o of outs) {
                if (total <= cap) break
                if (o.output_type !== "stream") continue
                const cut = Math.min(o.text.length, total - cap)
                o.text = o.text.slice(cut)
                total -= cut
            }
            outs = outs.filter(o => o.output_type !== "stream" || o.text !== "")
        }
        if (c.jobTty && c.job > 0) cells.setProperty(i, "jobAt", outs.length)
        cells.setProperty(i, "outputs", JSON.stringify(outs.concat(tail)))
        touch()
    }

    // ---- the cells ----------------------------------------------------------------
    // tid: the terminal's cell (a command the shell ran), its output read from
    // the terminal; otherwise the outputs are Jupyter's (JSON).
    ListModel {
        id: cells
        onDataChanged: Qt.callLater(nb.updateJobsRunning)
        onCountChanged: {
            Qt.callLater(nb.updateJobsRunning)
            if (count === 0 && nb.visible && !nb.jobsView && nb.activeFocus) Qt.callLater(nb.focusInputRequested)
        }
    }
    readonly property int cellCount: cells.count
    property int current: 0
    property int nextId: 1
    property var kinds: ({})            // cid -> chosen view (the dropdown)
    property var streamViews: ({})      // cid -> "all", "stdout" or "stderr" (a card's output)
    function setStreamView(cid, v) { const m = Object.assign({}, streamViews); m[cid] = v; streamViews = m }
    property var fileViews: ({})        // cid -> an ls card's own view, sort, ... (FileBrowser)
    function setFileView(cid, key, value) {
        const m = Object.assign({}, fileViews)
        m[cid] = Object.assign({}, m[cid] || {})
        m[cid][key] = value
        fileViews = m
        touch()
    }
    property var aiKinds: ({})          // cid -> what the AI made of it
    property var heights: ({})          // cid -> output height the user dragged to
    // cid -> the output's last natural height, changed in place (no
    // notifications): a card made again (scrolled back into the list's
    // buffer) starts at it while its output loads in the background,
    // instead of small and then growing. (Small-then-growing in a narrow
    // pane pushed other cards out of the buffer, which were then made
    // again small, and so on without end.)
    property var seenH: ({})
    // The guide for the cells' language, in a tab of its own (Main's openGuide).
    readonly property string guideLang: Window.window && Window.window.guideFor
        ? ((kernelName === "bensh" || kernelName === "tessh" || kernelName.endsWith("-bensh") || kernelName.endsWith("-tessh")) ? "bensh" : Window.window.guideFor(String(runsIn).toLowerCase(), "")) : ""
    function openGuide() { if (guideLang !== "") Window.window.openGuide(guideLang) }
    // ---- a card's command, colored as the editor colors it -------------------
    readonly property var synColors: ({
        keyword: nb.ansi(5, "#c678dd"), string: nb.ansi(2, "#98c379"), comment: Theme.textDim,
        number: nb.ansi(3, "#d19a66"), constant: nb.ansi(3, "#d19a66"), function: nb.ansi(4, "#61afef"),
        operator: nb.ansi(6, "#56b6c2"), property: nb.ansi(6, "#56b6c2"),
        embedded: nb.ansi(13, "#c678dd"), type: nb.ansi(3, "#e5c07b"), constructor: nb.ansi(3, "#e5c07b"),
        punctuation: Theme.textDim, escape: nb.ansi(6, "#56b6c2"), attribute: nb.ansi(3, "#e5c07b"),
        tag: nb.ansi(1, "#e06c75")
    })
    // (Each character's color, kept per language and text: the syntax is
    // read once per command, not on every redraw.)
    property var colorCache: ({})
    function charColors(text, lang) {
        const key = lang + "\u0000" + text
        if (colorCache[key]) return colorCache[key]
        const col = new Array(text.length).fill("")
        try {
            const r = JSON.parse(nb.controller.syntax(lang, text))
            for (const s of r.spans) {
                const c = synColors[s[2]]
                if (!c) continue
                for (let i = s[0]; i < s[0] + s[1] && i < text.length; i++) col[i] = "" + c
            }
        } catch (e) {}
        const keys = Object.keys(colorCache)
        if (keys.length > 400) colorCache = ({})
        colorCache[key] = col
        return col
    }
    // `text` (its first `upTo` characters) as StyledText (rich: HTML for a
    // tooltip, line breaks kept).
    function coloredCode(text, lang, upTo, rich) {
        const col = charColors(text, lang)
        const n = upTo >= 0 ? Math.min(upTo, text.length) : text.length
        const esc = t => { t = t.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/ /g, "&nbsp;"); return rich ? t.replace(/\n/g, "<br>") : t }
        let out = "", i = 0
        while (i < n) {
            let j = i
            while (j < n && col[j] === col[i]) j++
            const t = esc(text.substring(i, j))
            out += col[i] !== "" ? "<font color=\"" + col[i] + "\">" + t + "</font>" : t
            i = j
        }
        return out
    }
    property string expandedId: ""      // the cell filling the window, if any
    Connections { target: cells; function onCountChanged() { if (nb.expandedId !== "" && nb.indexOf(nb.expandedId) < 0) nb.expandedId = "" } }
    property int execCount: 0
    function setHeight(cid, h) { const m = Object.assign({}, heights); if (h > 0) m[cid] = h; else delete m[cid]; heights = m; touch() }
    function newCell(type, source) {
        return { cid: "c" + (nextId++) + "-" + Math.random().toString(36).slice(2, 8), nbid: Math.random().toString(36).slice(2, 10),
                 type: type, source: source || "", tid: 0, mine: false, outputs: "[]", count: -1, running: false, failed: false,
                 started: 0, ended: 0, cwd: "", cwdAfter: "", status: 0, tkind: "", tsize: 0,
                 editing: false, meta: "{}", clearPending: false, hideOutput: false, lang: "", ranIn: "", viewPath: "", viewLang: "", execs: "[]", job: 0, jobAt: 0, jobTty: false, bgHidden: false }
    }
    function insertCell(at, type, edit) {
        at = Math.max(0, Math.min(cells.count, at))
        const c = newCell(type, "")
        c.editing = true
        cells.insert(at, c)
        current = at
        touch()
        if (edit !== false) Qt.callLater(focusCell, at, true)
    }
    function deleteCell(i) { deleteCells([i]) }
    // (Several at once, the picked cards; Z brings the last lot back.)
    function deleteCells(idxs) {
        idxs = idxs.filter(i => i >= 0 && i < cells.count).sort((a, b) => b - a)
        if (idxs.length === 0) return
        const gone = []
        for (const i of idxs) {
            const c = cells.get(i)
            gone.unshift({ at: i, cell: JSON.parse(JSON.stringify(c)) })
            if (c.tid > 0) retire(c.tid)
            cells.remove(i)
        }
        undoCells = gone
        picked = ({})
        current = Math.max(0, Math.min(idxs[idxs.length - 1], cells.count - 1))
        touch()
        if (cells.count > 0) Qt.callLater(focusCell, current, false)
        else Qt.callLater(focusInputRequested)
    }
    property var undoCells: []
    function undoDelete() {
        if (undoCells.length === 0) return
        for (const u of undoCells) {
            cells.insert(Math.min(u.at, cells.count), u.cell)
            if (u.cell.tid > 0) { retired = retired.filter(t => t !== u.cell.tid); link(u.cell.tid, u.cell.cid) }
        }
        current = undoCells[0].at
        undoCells = []
        touch()
    }

    // ---- picking several cards: Ctrl+click, Shift+click ----
    property var picked: ({})           // cid -> true
    readonly property int pickedCount: Object.keys(picked).length
    function isPicked(cid) { return picked[cid] === true }
    function pickToggle(i) {
        const c = cells.get(i); if (!c) return
        const m = Object.assign({}, picked)
        if (m[c.cid]) delete m[c.cid]; else m[c.cid] = true
        picked = m
        current = i
    }
    function pickRange(i) {
        if (!cells.get(i)) return
        const m = Object.assign({}, picked)
        const a = Math.min(current, i), b = Math.max(current, i)
        for (let k = a; k <= b; ++k) if (cells.get(k)) m[cells.get(k).cid] = true
        picked = m
        current = i
    }
    function pickAll() { const m = {}; for (let k = 0; k < cells.count; ++k) m[cells.get(k).cid] = true; picked = m }
    function clearPicks() { if (pickedCount > 0) picked = ({}) }
    // (What a move or delete acts on: the picked cards, else the current one.)
    function targets() {
        const out = []
        for (let k = 0; k < cells.count; ++k) if (picked[cells.get(k).cid]) out.push(k)
        return out.length > 0 ? out : (cells.get(current) ? [current] : [])
    }
    // Move cards (kept in their order) to just before row `to` (cells.count: the end).
    function moveCells(idxs, to, quiet) {
        idxs = idxs.slice().sort((a, b) => a - b)
        if (idxs.length === 0) return
        const ids = idxs.map(i => cells.get(i).cid)
        const inSet = {}; for (const id of ids) inSet[id] = true
        while (to < cells.count && inSet[cells.get(to).cid]) ++to
        const anchor = to < cells.count ? cells.get(to).cid : ""
        for (const id of ids) {
            const cur = indexOf(id)
            const dest = anchor !== "" ? indexOf(anchor) : cells.count
            if (cur < dest) cells.move(cur, dest - 1, 1); else if (cur > dest) cells.move(cur, dest, 1)
        }
        current = indexOf(ids[0])
        if (quiet) return
        touch()
        Qt.callLater(() => list.positionViewAtIndex(current, ListView.Contain))
    }
    function moveTargets(d) {
        const t = targets()
        if (t.length === 0) return
        if (d < 0) { if (t[0] > 0) moveCells(t, t[0] - 1) }
        else if (t[t.length - 1] < cells.count - 1) moveCells(t, t[t.length - 1] + 2)
    }
    // A card dragged by its grip: where it would land (a row, or -1).
    property point dragScene: Qt.point(0, 0)
    // The dragged card (and the picked ones with it) moves as the pointer
    // passes the middle of the card next to it.
    function dragStep() {
        if (dragCid === "") return
        const pl = list.mapFromItem(null, dragScene.x, dragScene.y)
        dragScroll.dir = pl.y < 30 ? -1 : pl.y > list.height - 30 ? 1 : 0
        const pc = list.contentItem.mapFromItem(null, dragScene.x, dragScene.y)
        const set = isPicked(dragCid) && pickedCount > 1 ? targets() : [indexOf(dragCid)]
        const first = set[0], last = set[set.length - 1]
        const above = first > 0 ? list.itemAtIndex(first - 1) : null
        const below = last < cells.count - 1 ? list.itemAtIndex(last + 1) : null
        if (above && pc.y < above.y + above.height / 2) moveCells(set, first - 1, true)
        else if (below && pc.y > below.y + below.height / 2) moveCells(set, last + 2, true)
    }
    property string dragCid: ""
    // (Test hook: TESSERA_TEST_DRAGCARD="a,b" drags card a's grip down/up to
    // a quarter of the way into card b at 12 s, in steps, and holds it 1 s before letting go.)
    Timer {
        interval: 12000
        running: nb.controller !== null && nb.controller.testEnv("DRAGCARD") !== ""
        onTriggered: {
            const ab = nb.controller.testEnv("DRAGCARD").split(",").map(Number)
            const A = list.itemAtIndex(ab[0]), B = list.itemAtIndex(ab[1])
            if (!A || !B) return
            const g = A.gripPos(), t = B.mapToItem(null, 0, B.height / 4)
            dragDrive.p = [g.x, g.y, g.x, t.y]; dragDrive.step = 0; dragDrive.start()
        }
    }
    Timer {
        id: dragDrive
        property var p: []
        property int step: 0
        interval: 40; repeat: true
        onTriggered: {
            const [x, y1, x2, y2] = p
            if (step === 0) nb.controller.testMouse(0, x, y1, 1, 0)
            else if (step <= 20) nb.controller.testMouse(1, x, y1 + (y2 - y1) * step / 20, 1, 0)
            else if (step === 45) { nb.controller.testMouse(2, x, y2, 1, 0); stop() }
            ++step
        }
    }
    // (Test hook: TESSERA_TEST_PICK picks the first and third cards at 12 s,
    // moves them to the end at 15 s, and deletes them at 18 s; =menu opens
    // their menu instead.)
    Timer { interval: 12000; running: nb.controller !== null && nb.controller.testEnv("PICK") !== ""; onTriggered: { nb.pickToggle(0); nb.pickToggle(2); if (nb.controller.testEnv("PICK") === "menu") pickMenu.popup(list, 200, 120); else pickStep.start() } }
    Timer { id: pickStep; interval: 3000; property int n: 0; onTriggered: { if (n++ === 0) { nb.moveCells(nb.targets(), cells.count); start() } else nb.deleteCells(nb.targets()) } }
    function moveCell(i, d) { moveCells([i], d < 0 ? i - 1 : i + 2) }
    function setType(i, type) {
        if (cells.get(i).type === type) return
        // (A file's card stays one: M on it made it a Markdown cell of its path.)
        if (cells.get(i).viewPath !== "") return
        if (cells.get(i).tid > 0) retire(cells.get(i).tid)
        cells.setProperty(i, "type", type)
        cells.setProperty(i, "tid", 0)
        cells.setProperty(i, "outputs", "[]")
        cells.setProperty(i, "count", -1)
        cells.setProperty(i, "ended", 0)
        cells.setProperty(i, "cwdAfter", "")
        cells.setProperty(i, "editing", true)
        touch()
    }
    // A new card from a command: the view goes to the end and stays there as
    // the card is laid out and its output grows, until it's scrolled up.
    property bool sticking: false
    property bool wasAtEnd: true        // (shown again: back to the end, if it was there)
    // (At once, before the frame is drawn, so a tab switched to shows its
    // end straight away; and again once it's laid out.)
    onVisibleChanged: if (visible) { if (wasAtEnd) { sticking = true; pin(); Qt.callLater(pin) } listKernels() }
    property bool pinning: false
    function follow() { sticking = true; Qt.callLater(pin) }
    function pin() {
        if (!sticking || unseenCid !== "") return   // (a card on its way: when it shows)
        // (Hidden, a terminal pane's: not scrolled. Scrolling made the new
        // card, menus and all, on the UI thread with every command; shown
        // again, it's pinned to the end then.)
        if (!visible) return
        pinning = true
        list.positionViewAtEnd()
        pinning = false
    }
    function focusCell(i, edit) {
        if (i < 0 || i >= cells.count) return
        current = i
        sticking = false
        list.positionViewAtIndex(i, ListView.Contain)
        if (edit) {
            cells.setProperty(i, "editing", true)
            Qt.callLater(() => { const x = list.itemAtIndex(i); if (x) x.focusEditor() })
        } else {
            list.forceActiveFocus()
        }
    }
    function stopEditing(i) {
        const c = cells.get(i)
        if (!c) return
        // (Code that was run, or Markdown with something in it, goes back to its card.)
        if (c.type === "markdown" ? c.source.trim() !== "" : c.ended > 0 || c.tid > 0 || c.running) cells.setProperty(i, "editing", false)
        list.forceActiveFocus()
    }

    // ---- running ------------------------------------------------------------------
    function run(i, bg, retried) {
        // (A card run is the notebook's again: shown there.)
        if (jobsView) setJobsView(false)
        const c = cells.get(i)
        if (!c) return
        if (c.type === "markdown") { if (c.source.trim() !== "") cells.setProperty(i, "editing", false); return }
        if (c.type !== "code" || c.source.trim() === "") return
        // (A file card: read the file again.)
        if (c.viewPath !== "") { fileRev++; return }
        if (c.tid > 0) retire(c.tid)
        cells.setProperty(i, "tid", 0)
        delete outPending[c.cid]
        cells.setProperty(i, "outputs", "[]")
        cells.setProperty(i, "execs", "[]")
        cells.setProperty(i, "job", 0)
        cells.setProperty(i, "jobAt", 0)
        cells.setProperty(i, "jobTty", false)
        cells.setProperty(i, "bgHidden", false)
        cells.setProperty(i, "running", true)
        cells.setProperty(i, "failed", false)
        cells.setProperty(i, "status", 0)
        cells.setProperty(i, "started", Date.now())
        cells.setProperty(i, "ended", 0)
        cells.setProperty(i, "mine", true)
        cells.setProperty(i, "editing", false)
        // (Where it runs: the pane's folder, which the kernel is brought to.)
        if (c.tid <= 0) cells.setProperty(i, "cwd", shellDir)
        // (What runs it, kept with it: the shell or kernel then, not now.)
        cells.setProperty(i, "ranIn", c.lang !== "" && !sameLang(c.lang, runsIn) ? ((langKernels[c.lang] && langKernels[c.lang].display) || (langSpec(c.lang) || {}).display || c.lang)
                                     : shellKernel ? (shellName || "shell") : (kernel ? kernel.display : kernelName))
        touch()
        // (In the background: a line ending in &, or asked for. It runs on its
        // own, in tesserad, and the notebook carries on.)
        const bl = bgLang(c)
        if (bl !== "" && (bg || isBgLine(c.source))) { runJob(i, c.source.trim().replace(/\s*&$/, ""), bl, retried); return }
        // (Another language asked for in the background: its own runner's
        // command line (python3 -c ..., as the editor runs a snippet), as a
        // shell job.)
        if (bg) {
            const L = c.lang !== "" ? c.lang : language, cid = c.cid
            Async.call(controller, k => controller.snippetCommand(k, L, c.source, shellDir, shellName, sshHost), cmd => {
                const j = indexOf(cid)
                if (j < 0) return
                if (cmd !== "") { runJob(j, cmd, "shell", retried); cells.setProperty(j, "ranIn", L + " \u00b7 bg"); return }
                cells.setProperty(j, "running", false); cells.setProperty(j, "failed", true); cells.setProperty(j, "ended", Date.now())
                addOutput(j, { output_type: "error", ename: "Not started", evalue: "", traceback: ["Couldn't run " + L + " in the background: no way to run it on its own."] })
            })
            return
        }
        // (A cell in another language: that language's kernel.)
        if (c.lang !== "" && !sameLang(c.lang, runsIn)) { runLang(c.cid, c.lang); return }
        if (shellKernel) { shellRun(c.cid, c.source); return }
        if (oneShot) { runOnce(c.cid, language, c.source); return }
        if (kernelUp) execute(c.cid)
        else {
            queue = queue.concat([c.cid])
            if (kernelState === "" || kernelState === "dead") startKernel()
        }
    }
    // The shell's folder now (kernels follow it, and its environment).
    // A kernel can move before the pane's next prompt applies its handoff.
    property string kernelDir: ""
    readonly property string shellDir: { const p = view ? view.pwd : ""; let x = (p || "").replace(/^file:\/\/[^/]*/, ""); try { x = decodeURIComponent(x) } catch (e) {} return kernelDir || (x !== "" ? x : folder) }
    function execute(cid) {
        const i = indexOf(cid)
        if (i < 0) return
        if (path === "") controller.jupyterSync(key, shellPid, shellDir)
        Async.call(controller, k => controller.jupyterExecute(k, key, cid, cells.get(i).source), ok => {
            const j = indexOf(cid)
            if (ok === "true" || j < 0) return
            cells.setProperty(j, "running", false)
            addOutput(j, { output_type: "error", ename: "Not sent", evalue: "The kernel isn't reachable.", traceback: ["The kernel isn't reachable: restart it."] })
        })
    }
    // ---- background jobs (src/jobs.rs, in tesserad) ----
    // A cell run in the background: its card shows the job's output as it
    // comes, its pid and status, and Stop; the Jobs list has them all.
    // What runs it: "shell" (the pane's shell), "tessh", or "" (can't).
    function bgLang(c) {
        if (!c) return ""
        const L = c.lang !== "" ? c.lang : shellKernel ? "shell" : language
        if (L === "bensh" || L === "tessh") return "bensh"
        if (L === "shell" || ["bash", "zsh", "sh", "fish"].indexOf(L) >= 0) return view || L !== "shell" ? "shell" : ""
        return ""
    }
    function isBgLine(src) { const t = src.trim(); return t.indexOf("\n") < 0 && /[^&]&$/.test(t) }
    function runJob(i, command, lang, retried) {
        const cid = cells.get(i).cid
        cells.setProperty(i, "ranIn", ((lang === "bensh" || lang === "tessh") ? "bensh" : (shellName || "shell")) + " \u00b7 bg")
        Async.call(controller, k => controller.jobCall(k, sshHost, "job.start", JSON.stringify({ command: command, lang: lang, cwd: shellDir, pid: shellPid, owner: key, cell: cid })), json => {
            const j = indexOf(cid)
            if (j < 0) return
            let r = {}
            try { r = JSON.parse(json) } catch (e) {}
            if (!r.id) {
                // (A tesserad from before jobs: asked whether to update it now,
                // and run again once it has.)
                if (/no request/.test(r.error || "")) {
                    r.error = "tesserad here is an older build, from before background jobs."
                    if (!retried) askUpdate("background jobs", "runs this one in the background", () => { const t = indexOf(cid); if (t >= 0) run(t, true, true) })
                }
                cells.setProperty(j, "running", false)
                cells.setProperty(j, "failed", true)
                cells.setProperty(j, "ended", Date.now())
                addOutput(j, { output_type: "error", ename: "Not started", evalue: r.error || "tesserad didn't answer", traceback: ["Couldn't start it in the background: " + (r.error || "tesserad didn't answer")] })
                return
            }
            cells.setProperty(j, "job", r.id)
            cells.setProperty(j, "execs", JSON.stringify([r.exec]))
            hideJob(j, true)
            touch()
            refreshJobs()
        })
    }
    // ---- a running card's command to the background, and back ----
    // Its terminal (the pane's, shell and all) goes on in tesserad as a job;
    // the pane gets a new shell in the same folder with the same exports, and
    // the notebook carries on. Foreground gives it the pane again.
    property string fgJob: ""           // the card whose job has the pane now
    function canBg(c) {
        // (One brought to the foreground goes back.)
        if (c && c.job > 0 && c.jobTty && c.running && fgJob === c.cid) return true
        if (!c || !c.running || c.job > 0 || !view || storeKey === "") return false
        return c.tid > 0 || (ttyRun !== null && ttyRun.cid === c.cid && ttyRun.tid > 0)
    }
    // (Ctrl+Alt+Z: the current card, else the one running in the pane.)
    function bgTarget() {
        if (current >= 0 && current < cells.count && canBg(cells.get(current))) return current
        if (ttyRun) { const t = indexOf(ttyRun.cid); if (t >= 0 && canBg(cells.get(t))) return t }
        for (let i = cells.count - 1; i >= 0; --i) if (canBg(cells.get(i))) return i
        return -1
    }
    // tesserad too old for what was asked: the window asks whether to update
    // it (Main.qml); once it has, `retry`.
    property var updateRetry: null
    function askUpdate(feature, retryText, retry) {
        updateRetry = retry
        controller.jupyterEvent(sshHost ? sshHost + "//tesserad" : "tesserad", JSON.stringify({ type: "daemon.old", feature: feature, retry: retryText }))
    }
    // Cards whose job is in the background are in the Jobs list, out of the
    // notebook (Show or Foreground there brings one back).
    function hiddenAt(i) { const c = cells.get(i); return !!c && c.job > 0 && c.bgHidden }
    function step(i, d) {
        let j = i + d
        while (j >= 0 && j < cells.count && hiddenAt(j)) j += d
        return j < 0 || j >= cells.count ? i : j
    }
    function hideJob(i, on) {
        if (!cells.get(i) || cells.get(i).job <= 0) return
        cells.setProperty(i, "bgHidden", on)
        if (on && current === i) current = step(i, 1) !== i ? step(i, 1) : step(i, -1)
        touch()
    }
    function backgroundJob(i) {
        const c = cells.get(i), cid = c.cid
        Async.call(controller, k => controller.jobCall(k, sshHost, "job.background", JSON.stringify({ id: c.job })), json => {
            let r = {}
            try { r = JSON.parse(json) } catch (e) {}
            const j = indexOf(cid)
            if (!r.ok) { if (j >= 0) addOutput(j, { output_type: "stream", name: "stderr", text: "Couldn't move it to the background: " + (r.error || "tesserad didn't answer") + "\n" }); return }
            if (fgJob === cid) fgJob = ""
            updateOwnRun()
            refreshJobs()
            if (j >= 0) hideJob(j, true)
        })
    }
    function moveToBg(i, retried) {
        const c = cells.get(i)
        if (!canBg(c)) return
        if (c.job > 0) { backgroundJob(i); return }
        const cid = c.cid, tty = ttyRun && ttyRun.cid === cid ? ttyRun : null
        Async.call(controller, k => controller.jobCall(k, sshHost, "job.adopt", JSON.stringify({ session: storeKey, owner: key, cell: cid })), json => {
            const j = indexOf(cid)
            let r = {}
            try { r = JSON.parse(json) } catch (e) {}
            if (!r.id) {
                if (/no request/.test(r.error || "")) {
                    r.error = "tesserad here is an older build, from before moving a running command to the background."
                    // (Stopping the kernels ends its cell here, not the command:
                    // the card runs again, a tessh cell's program back with it.)
                    if (!retried) askUpdate("moving a running command to the background", "moves this one to the background", () => {
                        const t = indexOf(cid)
                        if (t < 0) return
                        if (tty && !ttyRun) ttyRun = tty
                        cells.setProperty(t, "running", true)
                        moveToBg(t, true)
                    })
                }
                if (j >= 0) addOutput(j, { output_type: "stream", name: "stderr", text: "Couldn't move it to the background: " + (r.error || "tesserad didn't answer") + "\n" })
                return
            }
            // (A tessh cell's program: the kernel goes on with the cell.)
            if (tty) { if (ttyRun && ttyRun.cid === cid) ttyRun = null; controller.jupyterInput(tty.key, "0") }
            if (j < 0) return
            const t = cells.get(j).tid
            if (t > 0) retire(t)
            let outs = []
            try { outs = JSON.parse(cells.get(j).outputs) } catch (e) {}
            cells.setProperty(j, "tid", 0)
            cells.setProperty(j, "job", r.id)
            cells.setProperty(j, "jobTty", true)
            // (jobAt: the card's outputs before the job's text.)
            cells.setProperty(j, "jobAt", tty && tty.base >= 0 ? tty.base : tty ? outs.length : 0)
            if (r.exec) cells.setProperty(j, "execs", JSON.stringify([r.exec]))
            if (!/ \u00b7 bg$/.test(cells.get(j).ranIn)) cells.setProperty(j, "ranIn", cells.get(j).ranIn + " \u00b7 bg")
            cells.setProperty(j, "running", true)
            hideJob(j, true)
            updateOwnRun()
            updateJobsRunning()
            refreshJobs()
            touch()
        })
    }
    function foregroundJob(i) {
        const c = cells.get(i)
        if (!c || c.job <= 0 || !c.jobTty || !c.running) return
        const cid = c.cid
        Async.call(controller, k => controller.jobCall(k, sshHost, "job.foreground", JSON.stringify({ id: c.job })), json => {
            let r = {}
            try { r = JSON.parse(json) } catch (e) {}
            const j = indexOf(cid)
            if (!r.ok) { if (j >= 0) addOutput(j, { output_type: "stream", name: "stderr", text: "Couldn't bring it to the foreground: " + (r.error || "tesserad didn't answer") + "\n" }); return }
            fgJob = cid
            updateOwnRun()
            refreshJobs()
            if (j >= 0) { cells.setProperty(j, "bgHidden", false); jobsView = false; current = j; findLive(); Qt.callLater(followLive) }
            if (view) Qt.callLater(() => view.forceActiveFocus())
        })
    }
    // (A terminal job's text so far, after the card's outputs from before it.)
    function jobText(i, r) {
        if (r.fg !== undefined) {
            const cid = cells.get(i).cid
            if (r.fg && fgJob !== cid) { fgJob = cid; updateOwnRun() }
            else if (!r.fg && fgJob === cid) { fgJob = ""; updateOwnRun() }
        }
        let outs = []
        try { outs = JSON.parse(cells.get(i).outputs) } catch (e) {}
        outs = outs.slice(0, cells.get(i).jobAt)
        // (A terminal app's screen as text is a jumble: what it is instead.)
        const text = r.screen && r.running ? "(A terminal app, running in the background: \u2196 Foreground shows it here again.)\n"
                   : (r.text || "").trim() === "" ? "" : r.text.replace(/\n*$/, "\n")
        if (text !== "") outs.push({ output_type: "stream", name: "stdout", text: text })
        const js = JSON.stringify(outs)
        if (js !== cells.get(i).outputs) { cells.setProperty(i, "outputs", js); touch() }
    }
    function stopJob(i) {
        const c = cells.get(i)
        if (c.job > 0) controller.jobCall("", sshHost, "job.stop", JSON.stringify({ id: c.job }))
    }
    // (Each running job's new output, every half second; one round at a time.)
    property bool jobPolling: false
    property bool jobsRunning: false
    Timer {
        interval: 500; repeat: true
        running: nb.jobsRunning && !nb.jobPolling
        onTriggered: nb.pollJobs()
    }
    function updateJobsRunning() {
        let r = false
        for (let i = 0; i < cells.count && !r; ++i) r = cells.get(i).job > 0 && cells.get(i).running
        jobsRunning = r
    }
    function pollJobs() {
        const want = []
        for (let i = 0; i < cells.count; ++i) { const c = cells.get(i); if (c.job > 0 && c.running) want.push({ cid: c.cid, id: c.job, from: c.jobAt }) }
        if (want.length === 0) { jobsRunning = false; return }
        jobPolling = true
        let left = want.length
        for (const w of want) {
            Async.call(controller, k => controller.jobCall(k, sshHost, "job.output", JSON.stringify({ id: w.id, from: w.from })), json => {
                if (--left === 0) jobPolling = false
                const i = indexOf(w.cid)
                if (i < 0 || cells.get(i).job !== w.id) return
                let r = {}
                try { r = JSON.parse(json) } catch (e) { return }
                if (r.error) return
                if (r.gone) { cells.setProperty(i, "running", false); cells.setProperty(i, "ended", Date.now()); updateJobsRunning(); touch(); return }
                if (r.tty) jobText(i, r)
                else {
                    for (const o of r.out || []) addOutput(i, { output_type: "stream", name: o[0] === 2 ? "stderr" : "stdout", text: o[1] })
                    if (r.next !== undefined) cells.setProperty(i, "jobAt", r.next)
                }
                if (!r.running) {
                    if (fgJob === w.cid) { fgJob = ""; updateOwnRun() }
                    cells.setProperty(i, "running", false)
                    cells.setProperty(i, "status", r.status || 0)
                    cells.setProperty(i, "failed", (r.status || 0) !== 0)
                    cells.setProperty(i, "ended", r.ended || Date.now())
                    if (cells.get(i).count < 0) cells.setProperty(i, "count", ++execCount)
                    updateJobsRunning()
                    refreshJobs()
                    touch()
                }
            })
        }
    }
    // Every job on this host (the Jobs list): [{id, owner, cell, command, pid, started, ended, running, status}].
    property var hostJobs: []
    readonly property int jobsActive: hostJobs.filter(j => j.running).length
    function refreshJobs() {
        Async.call(controller, k => controller.jobCall(k, sshHost, "job.list", "{}"), json => {
            let r = []
            try { r = JSON.parse(json) } catch (e) {}
            if (!Array.isArray(r)) return
            hostJobs = r
            // (A job cleared from the list: its card is back in the notebook.)
            for (let i = 0; i < cells.count; ++i) {
                const c = cells.get(i)
                if (c.job > 0 && c.bgHidden && !r.some(j => j.id === c.job && j.owner === key)) hideJob(i, false)
            }
        })
    }
    // (Every 10 s otherwise: the input bar's jobs badge counts them in the
    // terminal too, jobs started in other windows with them.)
    Timer { interval: nb.jobsActive > 0 || nb.jobsView ? 2000 : 10000; repeat: true; running: nb.controller !== null; onTriggered: nb.refreshJobs() }
    // The background jobs: a notebook of their own, out of sight. Shown, the
    // notebook has only their cards (live output, Stop, Foreground), with
    // other notebooks' jobs listed over them; shown again, the notebook as it was.
    property bool jobsView: false
    property real jobsNow: Date.now()
    Timer { interval: 1000; repeat: true; running: nb.jobsView && nb.visible; onTriggered: nb.jobsNow = Date.now() }
    function toggleJobs() { setJobsView(!jobsView) }
    function setJobsView(on) {
        if (on === jobsView) return
        jobsView = on
        refreshJobs()
        Qt.callLater(() => list.positionViewAtEnd())
    }
    // (Jobs this notebook has no card for: other notebooks', other windows'.)
    readonly property var otherJobs: hostJobs.filter(j => !(j.owner === key && indexOf(j.cell) >= 0)).reverse()
    function showJobCell(cid) {
        const i = indexOf(cid)
        if (i < 0) return
        if (cells.get(i).bgHidden) cells.setProperty(i, "bgHidden", false)
        jobsView = false
        current = i
        Qt.callLater(() => list.positionViewAtIndex(i, ListView.Beginning))
    }

    function runAll() { for (let i = 0; i < cells.count; ++i) if (cells.get(i).type === "code") run(i) }
    function runAbove(n) { for (let i = 0; i < n; ++i) if (cells.get(i).type === "code") run(i) }
    // ---- signals to a running card ----
    // (A command in the pane's terminal, a tessh cell's program there, or a
    // job brought to the front: whatever is in front of the shell. A
    // background job: its own process group. A kernel's cell: interrupt only.)
    function signalWay(i) {
        const c = cells.get(i)
        if (!c || !c.running) return ""
        if (c.job > 0 && fgJob !== c.cid) return "job"
        if (c.tid > 0 || (ttyRun && ttyRun.cid === c.cid) || fgJob === c.cid || viaShell) return "term"
        return "kernel"
    }
    function signalCell(i, sig) {
        const c = cells.get(i), way = signalWay(i)
        // (A tesserad from before signals: asked whether to update it, then sent again.)
        const old = (r) => {
            let e = ""
            try { e = (JSON.parse(r) || {}).error || "" } catch (x) {}
            if (!/no request/.test(e)) return false
            const cid = c.cid
            askUpdate("sending signals to cards", "sends " + sig, () => { const t = indexOf(cid); if (t >= 0) signalCell(t, sig) })
            return true
        }
        if (way === "job")
            Async.call(controller, k => controller.jobCall(k, sshHost, "job.signal", JSON.stringify({ id: c.job, sig: sig })), r => old(r))
        else if (way === "term")
            Async.call(controller, k => controller.jobCall(k, sshHost, "job.signal_front", JSON.stringify({ pid: shellPid, sig: sig })), r => {
                if (old(r)) return
                // (Nothing in front of the shell to signal: Ctrl+C to the terminal.)
                if (r !== "true" && sig === "INT" && view) view.sendText("\x03")
            })
        else if (way === "kernel" && sig === "INT") interrupt()
    }
    readonly property var signalNames: [
        ["INT", "Interrupt (SIGINT, Ctrl+C)"], ["TERM", "Terminate (SIGTERM)"], ["KILL", "Kill (SIGKILL): can't be caught"],
        ["HUP", "Hang up (SIGHUP)"], ["QUIT", "Quit (SIGQUIT, Ctrl+\\)"], ["TSTP", "Suspend (SIGTSTP, Ctrl+Z)"],
        ["STOP", "Stop (SIGSTOP): can't be caught"], ["CONT", "Continue (SIGCONT)"], ["USR1", "SIGUSR1"], ["USR2", "SIGUSR2"],
        ["WINCH", "Window size changed (SIGWINCH)"]]
    SlimMenu {
        id: sigMenu
        property int row: -1
        Repeater {
            model: nb.signalNames
            delegate: SlimMenuItem {
                required property var modelData
                text: modelData[1]
                enabled: sigMenu.row >= 0 && (nb.signalWay(sigMenu.row) !== "kernel" || modelData[0] === "INT")
                onTriggered: nb.signalCell(sigMenu.row, modelData[0])
            }
        }
    }
    // (Test hook: TESSERA_TEST_SIGNAL=<name>[,ms] sends it to the running card at 16 s, or ms.)
    Timer { interval: Number((nb.controller ? nb.controller.testEnv("SIGNAL") : "").split(",")[1] || 16000)
            running: nb.controller !== null && nb.controller.testEnv("SIGNAL") !== ""
            onTriggered: { for (let i = cells.count - 1; i >= 0; --i) if (cells.get(i).running) { console.warn("test signal " + nb.signalWay(i)); nb.signalCell(i, nb.controller.testEnv("SIGNAL").split(",")[0]); return } } }
    function interrupt() {
        if (viaShell) { if (view) view.sendText("\x03"); return }
        if (ttyRun && view) view.sendText("\x03")
        controller.jupyterInterrupt(key)
    }
    function clearOutputs() {
        for (let i = 0; i < cells.count; ++i) {
            const c = cells.get(i)
            if (c.running) continue
            if (c.tid > 0) retire(c.tid)
            cells.setProperty(i, "tid", 0)
            cells.setProperty(i, "outputs", "[]")
            cells.setProperty(i, "count", -1)
            cells.setProperty(i, "ended", 0)
        }
        touch()
    }
    // ---- the kernels running, every notebook's (the bar's Kernels list) ----
    property var runningKernels: []
    property int runningSeq: 0
    property int runningApplied: 0
    function refreshKernels() {
        if (!controller) return
        const s = ++runningSeq
        Async.call(controller, k => controller.jupyterRunning(k), r => {
            if (s < runningApplied) return   // (a later answer is shown already)
            runningApplied = s
            try { runningKernels = JSON.parse(r) } catch (e) { runningKernels = [] }
        })
    }
    Timer { interval: kernelsPop.opened ? 1500 : 4000; running: nb.visible && nb.controller !== null; repeat: true; triggeredOnStart: true; onTriggered: nb.refreshKernels() }
    // (Test hook: TESSERA_TEST_NB_KERNELS=<ms>: the list opened after that long.)
    Timer { interval: nb.controller ? parseInt(nb.controller.testEnv("NB_KERNELS") || "0") : 0; running: interval > 0 && nb.visible; onTriggered: { nb.refreshKernels(); kernelsPop.open() } }
    function stopKernel(k) {
        controller.jupyterStop(k.key)
        // (This notebook's own: forgotten, so the next run starts it again.)
        if (k.key === key) { kernelState = ""; stopRunning() }
        else if (k.key.startsWith(key + "~")) { const m = Object.assign({}, langKernels); delete m[k.key.substring(key.length + 1)]; langKernels = m }
        Qt.callLater(refreshKernels)
    }
    function restartKernelOf(k) {
        if (k.key === key) { restartKernel(); return }
        if (k.key.startsWith(key + "~")) {
            const l = k.key.substring(key.length + 1)
            stopKernel(k)
            setLang(l, { name: k.name, display: k.display, state: "starting", message: "", queue: [] })
            controller.jupyterStart(langKey(l), k.name, shellDir, shellPid)
            return
        }
        stopKernel(k)   // (another notebook's: it starts again when that one runs)
    }
    Popup {
        id: kernelsPop
        parent: nb
        x: Math.max(8, nb.width - width - 8)
        y: 36
        width: Math.min(nb.width - 16, 560)
        padding: 8
        topPadding: 8.001   // (off the half pixel: 130% scale smears native text there)
        background: Rectangle { radius: 8; color: Theme.mix(Theme.bg, Theme.fg, Theme.dark ? 0.08 : 0.04); border.color: Theme.divider }
        contentItem: Column {
            spacing: 4
            Row {
                width: parent.width
                Text { text: "Kernels running"; color: Theme.text; font.pixelSize: 13; font.weight: Font.DemiBold; width: parent.width - stopAll.width }
                Chip { id: stopAll; base: Theme.panel; label: "Stop all"; onClicked: { for (const k of nb.runningKernels) nb.stopKernel(k) } }
            }
            Text { visible: nb.runningKernels.length === 0; text: "None."; color: Theme.textDim; font.pixelSize: 12 }
            Repeater {
                model: nb.runningKernels
                delegate: Rectangle {
                    required property var modelData
                    readonly property bool mine: modelData.key === nb.key || modelData.key.startsWith(nb.key + "~")
                    width: parent.width
                    height: 30
                    radius: 5
                    color: kh.hovered ? Theme.tabHover : "transparent"
                    HoverHandler { id: kh }
                    Rectangle {
                        x: 6
                        anchors.verticalCenter: parent.verticalCenter
                        width: 8; height: 8; radius: 4
                        color: modelData.state === "busy" ? nb.ansi(3, "#e5c07b") : modelData.state === "starting" ? nb.ansi(4, "#61afef") : nb.ansi(2, "#98c379")
                    }
                    Column {
                        x: 22
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - x - kbtns.width - 8
                        Text { width: parent.width; elide: Text.ElideRight; text: modelData.display + (modelData.host ? " on " + modelData.host : "") + (parent.parent.mine ? "" : "  (another notebook)"); color: Theme.text; font.pixelSize: 12 }
                        Text {
                            text: modelData.state + " \u00b7 " + (modelData.rss_kb > 0 ? (modelData.rss_kb / 1024).toFixed(0) + " MB" : "") + " \u00b7 "
                                  + (modelData.seconds < 3600 ? Math.round(modelData.seconds / 60) + " min" : (modelData.seconds / 3600).toFixed(1) + " h")
                            color: Theme.textDim
                            font.pixelSize: 10
                        }
                    }
                    Row {
                        id: kbtns
                        anchors.right: parent.right
                        anchors.rightMargin: 4
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 4
                        Chip { base: Theme.panel; label: "Restart"; tip: "Its variables are lost"; onClicked: nb.restartKernelOf(modelData) }
                        Chip { base: Theme.panel; label: "Stop"; tip: "It starts again when that language runs"; onClicked: nb.stopKernel(modelData) }
                    }
                }
            }
        }
    }

    // ---- a kernel per language (cells in another language than the notebook's) ----
    property var langKernels: ({})      // lang -> {name, display, state, message, queue: [cid]}
    property string shellName: ""       // the pane's shell (zsh, bash, fish, ...)
    // A file shown in a card (a text file clicked in a listing): its lines,
    // highlighted, in Tessera's viewer.
    property int fileRev: 0
    function addFileCard(path) {
        const c = newCell("code", path)
        c.viewPath = path
        c.ranIn = "file"
        c.cwd = path.replace(/\/[^\/]*$/, "") || "/"
        c.started = Date.now()
        c.ended = c.started
        // (Unseen until its lines are counted, up to 1 s: the list moves
        // once, to it drawn, not to an empty card that then fills.)
        hideUntilReady(c.cid, 1000)
        cells.append(c)
        current = cells.count - 1
        touch()
        follow()
    }
    // A link in a file card's page (a Markdown file's): another file opens
    // in the same card, with Back and Forward (fileHist: cid -> {back, fwd},
    // paths); a folder, outside.
    property var fileHist: ({})
    property var fileAnchors: ({})      // cid -> the #part to scroll to once the page is drawn
    function takeAnchor(cid) { const m = Object.assign({}, fileAnchors); delete m[cid]; fileAnchors = m }
    function followFileLink(cid, u, page) {
        const m = /^file:\/\/([^#?]*)(?:\?[^#]*)?(?:#(.*))?$/.exec(String(u))
        if (!m) { Qt.openUrlExternally(u); return }
        let p = m[1]
        try { p = decodeURIComponent(p) } catch (e) {}
        p = p.replace(/^localhost(?=\/)/, "")
        const i = indexOf(cid)
        if (i < 0) return
        const cur = cells.get(i).viewPath
        // (An SSH file's links are on that host.)
        const host = (/^ssh:\/\/[^\/]*/.exec(cur) || [""])[0]
        if (host + p === cur) { if (page) page.scrollTo(m[2] || ""); return }
        if (p === "" || p.endsWith("/")) { Qt.openUrlExternally(u); return }
        const h = fileHist[cid] || { back: [], fwd: [] }
        setFileHist(cid, { back: h.back.concat([cur]), fwd: [] })
        showInCard(i, host + p, m[2] || "")
    }
    function showInCard(i, p, anchor) {
        const cid = cells.get(i).cid
        cells.setProperty(i, "viewPath", p)
        cells.setProperty(i, "source", p)
        cells.setProperty(i, "viewLang", "")
        cells.setProperty(i, "cwd", p.replace(/\/[^\/]*$/, "") || "/")
        if (kinds[cid] === "mdtext") { const k = Object.assign({}, kinds); delete k[cid]; kinds = k }
        const a = Object.assign({}, fileAnchors); a[cid] = anchor; fileAnchors = a
        touch()
    }
    function setFileHist(cid, h) { const m = Object.assign({}, fileHist); m[cid] = h; fileHist = m }
    function fileBack(i, forward) {
        const c = cells.get(i)
        const h = fileHist[c.cid]
        if (!h || (forward ? h.fwd : h.back).length === 0) return
        const to = forward ? h.fwd[h.fwd.length - 1] : h.back[h.back.length - 1]
        setFileHist(c.cid, forward ? { back: h.back.concat([c.viewPath]), fwd: h.fwd.slice(0, -1) }
                                   : { back: h.back.slice(0, -1), fwd: h.fwd.concat([c.viewPath]) })
        showInCard(i, to, "")
    }
    // (Cards made before the shell's name was known get it now.)
    onShellNameChanged: if (shellName !== "") for (let i = 0; i < cells.count; ++i) if (cells.get(i).tid > 0 && cells.get(i).ranIn === "") cells.setProperty(i, "ranIn", shellName)
    // What a cell's exit status means: the shell's codes or the command's man
    // page, else (asked when hovered) the AI's reading of it.
    property var exitNotes: ({})        // cid -> the AI's meaning ("…" while asked)
    readonly property string exitKey: "nb-exit-" + Math.random().toString(36).slice(2) + "-"
    function exitTip(c) {
        const st = c.fromTerm ? c.status : (c.failed ? 1 : 0)
        if (!c.fromTerm) return c.failed ? "Failed (an error)" : "Done"
        const m = exitMeaning(c.source, st)
        const ai = exitNotes[c.cid] || ""
        return "Exit " + st + (m !== "" ? ": " + m : ai === "…" ? ": asking the AI…" : ai !== "" ? ": " + ai + " (AI)" : "")
    }
    // (The shell's or man page's meaning, asked in the background and kept
    // by host, status and command: "" until it's in, then the tip shows it.)
    property var exitMeanings: ({})
    property var exitAsking: ({})       // (changed in place: no binding depends on it)
    function exitMeaning(src, st, done) {
        const k = sshHost + "\n" + st + "\n" + src
        if (exitMeanings[k] !== undefined) { if (done) done(exitMeanings[k]); return exitMeanings[k] }
        if (exitAsking[k]) { if (done) exitAsking[k].push(done); return "" }
        exitAsking[k] = done ? [done] : []
        const h = sshHost
        // (Later, not inside the tip's binding.)
        Qt.callLater(() => {
            const answer = (r) => {
                const m = Object.assign({}, exitMeanings); m[k] = r; exitMeanings = m
                const w = exitAsking[k] || []
                delete exitAsking[k]
                for (const f of w) f(r)
            }
            if (!controller) { answer(""); return }
            Async.call(controller, q => controller.exitMeaning(q, src, st, h), answer)
        })
        return ""
    }
    function askExit(c, i) {
        if (!controller || !(c.tid > 0) || c.status === 0 || exitNotes[c.cid] !== undefined) return
        const cid = c.cid, src = c.source, st = c.status, cwd = c.cwd
        exitMeaning(src, st, m => {
            if (m !== "" || !controller || !controller.aiReady("inline") || exitNotes[cid] !== undefined) return
            // (The cell again by its id: it may have moved or gone.)
            const j = indexOf(cid)
            if (j < 0) return
            const n = Object.assign({}, exitNotes); n[cid] = "…"; exitNotes = n
            const out = outputText(j).split("\n").slice(-30).join("\n")
            controller.aiRun(exitKey + cid, "exit", JSON.stringify([{ role: "user", content: "Command: " + src + "\nExit status: " + st + "\nIts output (the end):\n" + out }]), JSON.stringify({ cwd: cwd, shell: shellName }))
        })
    }
    // (Test hook: TESSERA_TEST_EXIT_AI: the last cell's status asked about at
    // 12 s, its tip logged at 30 s.)
    Timer { interval: 12000; running: nb.controller !== null && nb.controller.testEnv("EXIT_AI") !== ""; onTriggered: { const i = cells.count - 1; if (i >= 0) nb.askExit(cells.get(i), i) } }
    Timer { interval: 30000; running: nb.controller !== null && nb.controller.testEnv("EXIT_AI") !== ""; onTriggered: { const i = cells.count - 1; if (i >= 0) console.log("exit tip: " + nb.exitTip(Object.assign({ fromTerm: cells.get(i).tid > 0 }, cells.get(i)))) } }
    Connections {
        target: nb.controller
        function onAiDone(key, reply, error) {
            if (!key.startsWith(nb.exitKey)) return
            const r = (reply || "").replace(/<think>[\s\S]*?<\/think>/g, "").trim().split("\n")[0].replace(/^["']|["'.]$/g, "")
            const n = Object.assign({}, nb.exitNotes); n[key.substring(nb.exitKey.length)] = error || r === "" || /^unknown$/i.test(r) ? "" : r; nb.exitNotes = n
        }
    }
    // What ran a cell: the pane's shell, its language's kernel, or the
    // notebook's kernel.
    function ranBy(c) {
        if (c.ranIn !== "") return c.ranIn
        if (c.lang !== "") return (c.langKernel && c.langKernel.display) || c.lang
        if (c.fromTerm || shellKernel) return shellName !== "" ? shellName : "shell"
        return kernel ? kernel.display : kernelName
    }
    function langKey(l) { return key + "~" + l }
    // (Names the editor and kernels give a language.)
    function sameLang(a, b) {
        const n = (x) => { x = (x || "").toLowerCase(); return ({ "c++": "cpp", "cxx": "cpp", "js": "javascript", "ts": "typescript", "sh": "bash", "shell": "bash", "pwsh": "powershell", "r": "r", "tessh": "bensh" })[x] || x }
        const x = n(a), y = n(b)
        return x === y || (x === "javascript" && y === "typescript") || (x === "typescript" && y === "javascript")
    }
    // The kernel for a language: one installed, else one Tessera fetches.
    function langSpec(l) {
        // (A run-once entry isn't a kernel: none, and the cell runs once in the shell.)
        const ks = kernels.filter(k => k.name !== "tessera-shell" && !k.oneShot && sameLang(k.language, l))
        // (A shell: Tessera's own shell kernel first.)
        return ks.find(k => k.name.startsWith("tessera-sh-")) || ks.find(k => !k.name.startsWith("tessera-")) || ks.find(k => k.name === "tessera-" + l) || ks[0] || null
    }
    function hasKernelFor(l) { if (kernels.length === 0) listKernels(); return l !== "" && langSpec(l) !== null }
    function setLang(l, patch) { const m = Object.assign({}, langKernels); m[l] = Object.assign({}, m[l] || {}, patch); langKernels = m }
    function runLang(cid, l, listed) {
        // (No list yet: run once it's in.)
        if (kernels.length === 0 && !listed) { listKernels(() => runLang(cid, l, true)); return }
        const e = langKernels[l]
        if (e && (e.state === "idle" || e.state === "busy")) { execLang(cid, l); return }
        setLang(l, { queue: ((e && e.queue) || []).concat([cid]) })
        if (e && e.state === "starting") return
        const spec = langSpec(l)
        if (!spec) {
            setLang(l, { queue: [] })
            const i = indexOf(cid)
            const none = () => {
                const j = indexOf(cid)
                if (j < 0) return
                cells.setProperty(j, "running", false)
                addOutput(j, { output_type: "error", ename: "No kernel", evalue: "No Jupyter kernel for " + l, traceback: ["No Jupyter kernel for " + l + " (installed or from Nix)."] })
                setLang(l, { queue: [] })
            }
            // (No kernel for it: run once, as a program, in the pane's shell.)
            if (i >= 0) runOnce(cid, l, cells.get(i).source, none)
            else none()
            return
        }
        setLang(l, { name: spec.name, display: spec.display, state: "starting", message: "" })
        controller.jupyterStart(langKey(l), spec.name, shellDir, shellPid, storeKey)
    }
    // Start a language's kernel ahead of its first cell (a shell picked in
    // the editor), so the run doesn't wait for it to come up.
    function warmLang(l, listed) {
        if (kernels.length === 0 && !listed) { listKernels(() => warmLang(l, true)); return }
        const e = langKernels[l]
        if (e && e.state !== "dead") return
        const spec = langSpec(l)
        if (!spec) return
        setLang(l, { name: spec.name, display: spec.display, state: "starting", message: "", queue: [] })
        controller.jupyterStart(langKey(l), spec.name, shellDir, shellPid, storeKey)
    }
    function execLang(cid, l) {
        const i = indexOf(cid)
        if (i < 0) return
        controller.jupyterSync(langKey(l), shellPid, shellDir)
        Async.call(controller, k => controller.jupyterExecute(k, langKey(l), cid, cells.get(i).source), ok => {
            const j = indexOf(cid)
            if (ok === "true" || j < 0) return
            cells.setProperty(j, "running", false)
            addOutput(j, { output_type: "error", ename: "Not sent", evalue: "The kernel isn't reachable.", traceback: ["The " + l + " kernel isn't reachable: run it again to restart it."] })
            setLang(l, { state: "dead" })
        })
    }
    function langEvent(l, e) {
        if (e.type === "status") {
            const patch = { state: e.state }
            if (e.message !== undefined) patch.message = e.message
            if (e.no_nix) Window.window.nixHelp(l, sshHost)
            setLang(l, patch)
            const q = (langKernels[l] && langKernels[l].queue) || []
            if (e.state === "idle" && q.length > 0) { setLang(l, { queue: [] }); for (const c of q) execLang(c, l) }
            if (e.state === "dead") {
                for (const c of q.concat()) {
                    const i = indexOf(c)
                    if (i < 0) continue
                    cells.setProperty(i, "running", false)
                    addOutput(i, { output_type: "error", ename: "Kernel stopped", evalue: e.message || "", traceback: ["The " + l + " kernel stopped" + (e.message ? ": " + e.message : ".")] })
                }
                for (let i = 0; i < cells.count; ++i) if (cells.get(i).running && cells.get(i).lang === l && cells.get(i).tid <= 0 && cells.get(i).job <= 0) cells.setProperty(i, "running", false)
                setLang(l, { queue: [] })
            }
        } else if (e.type === "info") {
            if (e.cwd) { const dirs = Object.assign({}, directoryReports); dirs[langKey(l)] = { cwd: e.cwd, mode: e.directory_mode || "mutable" }; directoryReports = dirs }
        } else if (e.type !== "complete") kernelEvent(e, langKey(l))
    }
    function stopLangKernels() { for (const l in langKernels) controller.jupyterStop(langKey(l)); langKernels = ({}) }
    // Code in another language from the pane's editor: a cell in that
    // language at the end, run in its kernel.
    function submitLang(code, l) {
        const c = newCell("code", code)
        hideUntilReady(c.cid)
        c.lang = sameLang(l, runsIn) ? "" : l
        cells.append(c)
        current = cells.count - 1
        run(cells.count - 1)
        follow()
    }
    // A cell as a program run once in the pane's shell (snippets.rs's runner
    // for its language); `failed` runs if there's none. (The command is
    // worked out in the background; runs go to the shell in the order asked.)
    property var onceQueue: []          // (changed in place)
    function runOnce(cid, l, code, failed) {
        const e = { cid: cid, l: l, failed: failed, cmd: "", done: false }
        onceQueue.push(e)
        const answer = (cmd) => {
            e.cmd = cmd; e.done = true
            while (onceQueue.length > 0 && onceQueue[0].done) onceRun(onceQueue.shift())
        }
        if (!controller) { answer(""); return }
        Async.call(controller, k => controller.snippetCommand(k, l, code, shellDir, shellName || "bash", sshHost), answer)
    }
    function onceRun(e) {
        const i = indexOf(e.cid)
        if (i < 0) return   // (the cell's gone)
        if (e.cmd === "" || !view) {
            cells.setProperty(i, "running", false)
            addOutput(i, { output_type: "error", ename: "Can't run", evalue: e.l, traceback: ["Tessera has no way to run " + e.l + " here."] })
            if (e.failed) e.failed()
            return
        }
        if (!cells.get(i).running) return   // (stopped meanwhile)
        shellRun(e.cid, e.cmd)
    }
    // Code from the pane's editor, for a kernel that isn't the shell: a new
    // cell at the end, run.
    // A card just sent stays unseen (its room kept, so nothing moves) until
    // it's done and drawn — a folder card's listing in — so it comes up as
    // it'll stay, not empty, then filling, then done. A slow one shows after
    // 250 ms, running.
    // (Meanwhile the list doesn't make room for it: the cards above stay put
    // as its size settles, and move once, as it shows.)
    property string unseenCid: ""
    property real unseenRoom: 0         // (its height and the gap before it)
    Timer { id: unseenCap; interval: 250; onTriggered: nb.showUnseen() }
    function hideUntilReady(cid, cap) { unseenCid = cid; unseenRoom = 0; unseenCap.interval = cap || 250; unseenCap.restart() }
    function showUnseen() {
        if (unseenCid === "") return
        unseenCid = ""; unseenRoom = 0; unseenCap.stop()
        if (sticking) pin()
        if (liveIndex >= 0) followLive()
    }
    function reveal(cid) { if (unseenCid === cid) Qt.callLater(() => { if (nb.unseenCid === cid) nb.showUnseen() }) }
    // In the background at once (Ctrl+Enter, a tap of right Ctrl): a card run
    // as a job alongside whatever runs, as a shell's & does, in any language
    // (`lang`: the editor's; "" the notebook's).
    function submitBackground(code, lang) {
        expandedId = ""
        const c = newCell("code", code)
        if (lang && !sameLang(lang, runsIn)) c.lang = lang
        cells.append(c)
        current = cells.count - 1
        run(cells.count - 1, true)
        follow()
    }
    function submit(code) {
        expandedId = ""         // (a new card shows: nothing hides it)
        const c = newCell("code", code)
        hideUntilReady(c.cid)
        cells.append(c)
        current = cells.count - 1
        run(cells.count - 1)
        follow()
    }
    property bool ownRun: false         // a cell run from here is running in the shell
    function updateOwnRun() {
        let on = false
        for (let i = 0; i < cells.count && !on; ++i) { const c = cells.get(i); on = c.running && c.mine && (c.tid > 0 || shellWaiting.indexOf(c.cid) >= 0) }
        ownRun = on || ttyRun !== null || fgJob !== ""
    }

    // ---- the shell: cells the terminal made ----------------------------------------
    // Each command the shell runs (shell integration's marks) is a terminal
    // cell. One sent from here fills the cell that sent it; any other (typed
    // in the editor or the terminal) is added at the end.
    property var shellWaiting: []       // our cells sent to the shell, in order
    property var linked: ({})           // terminal cell id -> our cell
    property var retired: []            // terminal cells not shown (deleted, run again)
    property int fileStart: 0            // a file's notebook: the terminal's cells before it opened aren't its
    function link(tid, cid) { const m = Object.assign({}, linked); m[tid] = cid; linked = m }
    // A terminal command that's no card: starting or leaving a shell switched
    // to from the editor.
    function hideTerm(tid) {
        retire(tid)
        for (let i = cells.count - 1; i >= 0; --i) if (cells.get(i).tid === tid && cells.get(i).cid !== undefined) { cells.remove(i); touch() }
    }
    // (No command and nothing to read in its output: a shell starting up.)
    function blankTerm(t) {
        if (!t.done || (t.command || "").trim() !== "") return false
        if (!(t.size > 0)) return true
        return view.cellOutput(t.id, "text").replace(/[\s\u23ce%]/g, "") === ""
    }
    function retire(tid) {
        if (retired.indexOf(tid) < 0) retired = retired.concat([tid])
        const m = Object.assign({}, linked); delete m[tid]; linked = m
    }
    // A program a tessh cell runs: the kernel hands it here and it runs in
    // this pane's terminal, as a shell cell's does. Its output goes in the
    // cell's card as it comes; a terminal app (one on the alternate screen)
    // gets the live terminal in the card instead, and leaves no text. Its
    // exit status goes back. {cid, key, tid (its terminal cell), base (the
    // card's outputs before it)}
    property var ttyRun: null
    function runTty(cid, tty, k) {
        if (!view) { controller.jupyterInput(k, "127"); return }
        const q = s => "'" + String(s).replace(/'/g, "'\\''") + "'"
        const vp = (() => { const p = view ? view.pwd : ""; let x = (p || "").replace(/^file:\/\/[^/]*/, ""); try { x = decodeURIComponent(x) } catch (e) {} return x })()
        const cmd = (tty.cwd && tty.cwd !== vp ? "cd " + q(tty.cwd) + " && " : "") + tty.command
        // (since: the terminal's newest command now; the one this starts comes
        // after it, and reads as cmd.)
        const ts = termCells()
        ttyRun = { cid: cid, key: k, tid: 0, base: -1, before: "", cmd: cmd, since: ts.length ? ts[ts.length - 1].id : 0, left: false }
        updateOwnRun()
        touch()
        // (On a clean screen, the last one's kept in the scrollback: its card
        // shows only its own.)
        atPromptThen(() => {
            if (!view || !ttyRun || ttyRun.key !== k) return
            view.sendText(cmd + "\r")
            ttyLiveTimer.restart()
        })
        findLive()
        Qt.callLater(followLive)
    }
    // A tessh program a window before this one sent to the terminal (the
    // kernel still waits on it): taken up where it is, not run again. Done
    // already, the shell back at its prompt: its status goes back now.
    function adoptTty(cid, tty, k) {
        if (!view || (ttyRun && ttyRun.key === k)) return
        const q = s => "'" + String(s).replace(/'/g, "'\\''") + "'"
        const vp = (() => { const p = view ? view.pwd : ""; let x = (p || "").replace(/^file:\/\/[^/]*/, ""); try { x = decodeURIComponent(x) } catch (e) {} return x })()
        const cmd = (tty.cwd && tty.cwd !== vp ? "cd " + q(tty.cwd) + " && " : "") + tty.command
        const ts = termCells()
        let t = null
        for (let i = ts.length - 1; i >= 0 && !t; --i) if ((ts[i].command || "").trim() === cmd.trim() || (ts[i].command || "").trim() === String(tty.command).trim()) t = ts[i]
        ttyRun = { cid: cid, key: k, tid: t ? t.id : 0, base: -1, before: "", cmd: cmd, since: t ? t.id - 1 : 0, left: true }
        updateOwnRun()
        touch()
        if (!view.atPrompt) return
        Qt.callLater(() => {
            const r = ttyRun
            if (!r || r.key !== k) return
            const tt = r.tid > 0 ? termCells().find(x => x.id === r.tid) : null
            if (tt) { finishTty(Object.assign({}, tt, { status: tt.done ? tt.status : view.lastStatus })); return }
            ttyRun = null
            updateOwnRun()
            touch()
            controller.jupyterInput(k, String(view.lastStatus))
        })
    }
    // (Its output so far, after what the card had before it.)
    // A folder card (ls, cd shown as the folder): what its program prints
    // isn't shown, so only its end is kept, and none of it read while it runs.
    function isFolderCard(c) { return !!c && (c.lang === "" || c.lang === "bensh" || c.lang === "tessh") && builtinKind(c.source) === "files" }
    function ttyText(t, ended) {
        const r = ttyRun
        const i = indexOf(r.cid)
        if (i < 0) return
        // (An ls -lR's megabytes, read out of the terminal every 300 ms, held
        // the window up and its end back: read once, when it's done.)
        const folder = isFolderCard(cells.get(i))
        if (folder && !ended) return
        let outs = []
        try { outs = JSON.parse(cells.get(i).outputs) } catch (x) {}
        // (It goes on the text before it, as a stream's next text would.)
        if (r.base < 0) {
            const last = outs[outs.length - 1]
            const joins = last && last.output_type === "stream" && last.name === "stdout"
            ttyRun = Object.assign({}, r, { base: joins ? outs.length - 1 : outs.length, before: joins ? last.text : "" })
            return ttyText(t, ended)
        }
        outs = outs.slice(0, r.base)
        let text = t.screen ? "" : view.cellOutput(t.id, "text")
        if (folder && text.length > 65536) text = text.slice(-65536)
        text = text.trim() === "" ? "" : text.replace(/\n*$/, "\n")
        if (r.before + text !== "") outs.push({ output_type: "stream", name: "stdout", text: r.before + text })
        // (Only when it changed: a card set again redraws, and can take the
        // keys from a terminal app running in it.)
        const j = JSON.stringify(outs)
        if (j !== cells.get(i).outputs) cells.setProperty(i, "outputs", j)
    }
    Timer {
        interval: 300; repeat: true
        running: nb.ttyRun !== null && nb.ttyRun.tid > 0
        // (Its end too: the terminal's word that it finished can come while
        // the notebook isn't listening, and the cell would spin on.)
        onTriggered: {
            const t = nb.termCells().find(x => x.id === nb.ttyRun.tid)
            if (t) { if (t.done) nb.finishTty(t); else nb.ttyText(t) }
            else nb.askKept()
        }
    }
    // (A window that came back while it ran never saw it start, and won't see
    // it end: tesserad keeps it once it's done, so that's asked, now and then.)
    property bool keptAsking: false
    property real keptAsked: 0
    function askKept() {
        if (keptAsking || !controller || storeKey === "" || Date.now() - keptAsked < 1000) return
        keptAsking = true
        keptAsked = Date.now()
        const r = ttyRun, h = sshHost, sk = storeKey
        Async.call(controller, k => controller.keptCell(k, h, sk, r.tid), text => {
            keptAsking = false
            if (text === "" || !ttyRun || ttyRun.key !== r.key || ttyRun.tid !== r.tid) return
            let c = null
            try { c = JSON.parse(text) } catch (e) { return }
            finishTty({ id: c.id, done: true, status: c.status, screen: true })
        })
    }
    // (The shell back at its prompt after it: the program's done, whether or
    // not its own terminal command was found, two sent quickly can land in
    // one, and the cell would spin on until the next command. The shell's
    // own mark says so; its status is the program's.)
    Connections {
        target: nb.view
        enabled: nb.ttyRun !== null
        function onPromptChanged() {
            const r = nb.ttyRun
            if (!r) return
            if (!nb.view.atPrompt) { r.left = true; return }
            if (r.left) Qt.callLater(() => {
                if (nb.ttyRun === null || nb.ttyRun.key !== r.key) return
                nb.syncTerm()
                const now = nb.ttyRun
                if (now === null || now.key !== r.key) return
                const t = now.tid > 0 ? nb.termCells().find(x => x.id === now.tid) : null
                if (t) { nb.finishTty(Object.assign({}, t, { status: t.done ? t.status : nb.view.lastStatus })); return }
                nb.ttyRun = null
                nb.updateOwnRun()
                nb.touch()
                controller.jupyterInput(r.key, String(nb.view.lastStatus))
            })
        }
    }
    function finishTty(t) {
        ttyLiveTimer.stop()
        ttyLive = false
        ttyText(t, true)
        const r = ttyRun
        ttyRun = null
        updateOwnRun()
        touch()
        controller.jupyterInput(r.key, String(t.status))
    }
    function shellRun(cid, code) {
        if (!view) return
        shellWaiting = shellWaiting.concat([cid])
        updateOwnRun()
        atPromptThen(() => {
            if (!view) return
            if (code.indexOf("\n") < 0) view.sendText(code + "\r")
            else { view.pasteText(code); view.sendText("\r") }
        })
    }
    // Clear the screen (a card's program on a clean one), then `then`:
    // when the shell is waiting at its prompt. Its marks say so; a window
    // just back hasn't heard one, so the terminal's foreground process is
    // asked: none, or a shell (tessh under a login one), is its prompt.
    readonly property var shellNamesRe: /^(bash|zsh|fish|nu|xonsh|tessh|tessh-static|sh|dash|ksh|mksh|elvish|pwsh)$/
    function atPromptThen(then) {
        if (!view) return
        if (view.atPrompt || !controller || view.sessionId === "") { if (view.atPrompt) view.clearScreen(); then(); return }
        const id = view.sessionId
        Async.call(controller, k => controller.sessionJob(k, id), job => {
            if (view && view.sessionId === id && (job === "" || shellNamesRe.test(job))) view.clearScreen()
            then()
        })
    }
    function termCells() { try { return JSON.parse(view.cells()) } catch (e) { return [] } }
    function fromTerm(i, t) {
        const c = cells.get(i)
        if (c.source === "" && t.command !== "") cells.setProperty(i, "source", t.command.replace(/\n+$/, ""))
        cells.setProperty(i, "cwd", t.cwd)
        cells.setProperty(i, "started", t.started)
        cells.setProperty(i, "running", !t.done)
        cells.setProperty(i, "status", t.status)
        cells.setProperty(i, "failed", t.done && t.status !== 0)
        cells.setProperty(i, "ended", t.done ? t.started + t.duration : 0)
        cells.setProperty(i, "tkind", t.kind)
        cells.setProperty(i, "tsize", t.size)
        // (What it ran with, from shell integration: kept with the card.)
        if (c.execs === "[]") {
            let x = null
            try { x = JSON.parse(view.cellOutput(t.id, "exec") || "null") } catch (e) {}
            if (x && (x.user || (x.env && x.env.length))) cells.setProperty(i, "execs", JSON.stringify([x]))
        }
        if (t.done && c.mine && c.count < 0) cells.setProperty(i, "count", ++execCount)
    }
    function syncTerm() {
        if (!view || !loaded) return
        const ts = termCells()
        const byId = {}
        for (const t of ts) byId[t.id] = t
        // (Cells the terminal no longer keeps go, unless they're a file's.)
        const oldest = ts.length ? ts[0].id : 0
        for (let i = cells.count - 1; i >= 0; --i) {
            const c = cells.get(i)
            if (c.tid <= 0) continue
            const bt = byId[c.tid]
            if (bt && nb.blankTerm(bt)) { cells.remove(i); retire(c.tid); continue }
            if (bt) fromTerm(i, bt)
            else if (path === "" && oldest > 0 && c.tid < oldest) cells.remove(i)
        }
        // (A tessh cell's program: its terminal command found by what it ran,
        // newer than when it was sent; shown in that cell, no card of its own.
        // Not by the ids kept from before: a new shell numbers from 1 again.)
        if (ttyRun && ttyRun.tid === 0) {
            const want = (ttyRun.cmd || "").trim()
            const t = ts.find(x => x.id > (ttyRun.since || 0) && (want === "" || (x.command || "").trim() === want))
            if (t) { ttyRun = Object.assign({}, ttyRun, { tid: t.id }); retire(t.id); delete linked[t.id]; touch() }
        }
        let added = false
        for (const t of ts) {
            if (ttyRun && t.id === ttyRun.tid) continue
            if (linked[t.id] !== undefined || retired.indexOf(t.id) >= 0 || t.id <= fileStart) continue
            // (Nothing typed and nothing shown: a shell starting up, no card.)
            if (nb.blankTerm(t)) { retire(t.id); continue }
            let at = -1
            if (shellWaiting.length > 0) {
                at = indexOf(shellWaiting[0])
                shellWaiting = shellWaiting.slice(1)
            }
            if (at < 0) {
                const c = newCell("code", "")
                cells.append(c)
                at = cells.count - 1
                added = true
            }
            cells.setProperty(at, "tid", t.id)
            if (cells.get(at).ranIn === "" && shellName !== "") cells.setProperty(at, "ranIn", shellName)
            link(t.id, cells.get(at).cid)
            fromTerm(at, t)
            touch()
        }
        if (ttyRun && ttyRun.tid > 0 && byId[ttyRun.tid]) {
            if (byId[ttyRun.tid].done) finishTty(byId[ttyRun.tid])
            else ttyText(byId[ttyRun.tid])
        }
        updateOwnRun()
        if (added) follow()
    }
    Connections {
        target: nb.view
        function onPwdChanged() { if (nb.view && nb.localPath(nb.view.pwd) === nb.kernelDir) nb.kernelDir = "" }
        function onCellsChanged(id, done) {
            if (done && id > 0 && !nb.ttyRun) nb.kernelDir = ""
            // (0: the terminal's kept cells came back after a restart.)
            // (The kept notebook first, then the terminal's cells.)
            if (id === 0 && nb.path === "" && !nb.storeFound) { nb.loadStore(() => { nb.termRev++; nb.syncTerm() }); return }
            if (id === 0) nb.termRev++
            nb.syncTerm()
            if (done && id > 0) nb.classify(id)
        }
    }
    // While a command runs, its cell's output is read again now and then.
    property int tick: 0
    // ---- a full-screen program in its card ----------------------------------
    // The running command's card holds the pane's live terminal while a
    // full-screen program (vim, htop, mdfried, ...) runs: the terminal moves
    // into liveHost (TerminalPane's termSlot), which sits over that card's
    // output, at its size; Expand makes it the window's.
    property bool shown: true               // (the pane shows the notebook)
    // A terminal app's card: most of the notebook, at least 300 px.
    Timer { id: restoreFollow; interval: 120; onTriggered: nb.followLive() }
    // (A terminal app's card: a regular card, 25 rows; less if the notebook
    // is smaller. Expand for more.)
    readonly property int liveHeight: Math.min(Math.round((outputRow > 0 ? outputRow : 18) * 25 + 12), Math.max(200, list.height - 120))
    // (A full-screen program's, and any card's running in the pane's
    // terminal past a moment, a tessh program, a shell cell, a job brought
    // back: it has the terminal, a real one, to ask for a password or a
    // finger, and you type into it there.)
    readonly property bool liveWanted: view !== null && (view.fullScreen || ttyLive) && shown
    property bool ttyLive: false
    onOwnRunChanged: if (ownRun) ttyLiveTimer.restart(); else { ttyLiveTimer.stop(); ttyLive = false }
    Timer {
        id: ttyLiveTimer
        // (Not for a quick one, date or ls: it'd flash a terminal.)
        interval: 400
        onTriggered: if (nb.ownRun) { nb.ttyLive = true; if (nb.view) Qt.callLater(() => nb.view.forceActiveFocus()) }
    }
    property int liveIndex: -1
    property Item liveBox: null            // the card's place for it (set by the card)
    readonly property Item liveSlot: liveWanted && liveIndex >= 0 ? liveHost : null
    function findLive() {
        if (ttyRun) { liveIndex = indexOf(ttyRun.cid); return }
        if (fgJob !== "") { liveIndex = indexOf(fgJob); return }
        let n = -1
        for (let i = cells.count - 1; i >= 0; --i) if (cells.get(i).running && cells.get(i).job <= 0) { n = i; break }
        liveIndex = n
    }
    // (The terminal app ended with its card expanded: the card goes back to its
    // own size.)
    onLiveWantedChanged: {
        const was = liveIndex >= 0 && liveIndex < cells.count ? cells.get(liveIndex).cid : ""
        findLive()
        if (liveWanted) { autoExpanded = ""; Qt.callLater(followLive); autoExpand() }
        else if (was !== "" && expandedId === was) toggleExpand(indexOf(was))
    }
    // (A full-screen program (vim, htop, ...) fills the notebook as it starts,
    // once per run; Restore puts it back in its card, and it goes back there
    // itself when the program ends.)
    property string autoExpanded: ""
    function autoExpand() {
        if (!liveWanted || !view.fullScreen || liveIndex < 0 || liveIndex >= cells.count) return
        const cid = cells.get(liveIndex).cid
        if (autoExpanded === cid) return
        autoExpanded = cid
        if (expandedId !== cid) toggleExpand(liveIndex)
    }
    Timer { interval: 150; repeat: true; running: nb.liveWanted; onTriggered: { nb.findLive(); nb.autoExpand(); nb.placeLive() } }
    function placeLive() {
        if (!liveBox || !liveBox.visible) { liveHost.visible = false; return }
        const p = liveBox.mapToItem(liveClip, 0, 0)
        liveHost.x = Math.round(p.x); liveHost.y = Math.round(p.y)
        liveHost.width = liveBox.width; liveHost.height = liveBox.height
        liveHost.visible = true
    }
    // (Test hook, with EXPAND_CYCLE: each frame's time after a toggle.)
    property real expandT: 0
    property int expandFrames: -1
    property real expandLast: 0
    Connections {
        target: nb.Window.window
        enabled: nb.expandFrames >= 0
        function onFrameSwapped() {
            const t = Date.now() - nb.expandT
            if (t > 2500) { nb.expandFrames = -1; return }
            if (t - nb.expandLast > 40 || nb.expandFrames === 0) console.log("expand: frame " + nb.expandFrames + " at +" + t + " ms (gap " + (t - nb.expandLast) + ")")
            nb.expandFrames++; nb.expandLast = t
        }
    }
    // Expand (fill the notebook with card i) or Restore.
    function toggleExpand(i) {
        if (controller && controller.testEnv("EXPAND_CYCLE") !== "") { expandT = Date.now(); expandFrames = 0; expandLast = 0 }
        const cid = cells.get(i).cid
        expandedId = expandedId === cid ? "" : cid
        cells.setProperty(i, "hideOutput", false)
        // (Back from expanded, a terminal app's card stays in view.)
        Qt.callLater(() => { list.positionViewAtIndex(i, expandedId === "" && i === liveIndex ? ListView.Contain : ListView.Beginning); placeLive() })
        // (The other cards come back and lay out first: then again.)
        if (expandedId === "" && i === liveIndex) restoreFollow.restart()
        // (A terminal app's card: the keys go back to it, not to the button
        // clicked; a :q typed then went nowhere and it ran on.)
        if (i === liveIndex && liveWanted && view) Qt.callLater(() => view.forceActiveFocus())
    }
    function isMarkdownFile(p) { return /\.(md|markdown|mdx)$/i.test(p || "") }
    function isPictureFile(p) { return !/^ssh:/.test(p || "") && /\.(png|jpe?g|gif|webp|svg|bmp|avif)$/i.test(p || "") }
    function followLive() { if (visible && liveIndex >= 0 && unseenCid === "") { list.positionViewAtIndex(liveIndex, ListView.Contain); Qt.callLater(placeLive) } }
    property int termRev: 0             // the terminal's cells came back: read outputs again
    Timer { interval: 400; repeat: true; running: nb.visible && nb.ownRunOrAny; onTriggered: nb.tick++ }
    property bool ownRunOrAny: false
    Timer { interval: 300; repeat: true; running: nb.visible; onTriggered: { let r = false; for (let i = 0; i < cells.count && !r; ++i) r = cells.get(i).running && cells.get(i).tid > 0; nb.ownRunOrAny = r } }

    // The rules found nothing: ask the AI (the suggestions model) what it is.
    readonly property string aiKey: "nbk-" + Math.random().toString(36).slice(2)
    function classify(tid) {
        const cid = linked[tid]
        const i = cid !== undefined ? indexOf(cid) : -1
        if (i < 0) return
        const c = cells.get(i)
        if (c.tkind !== "" || c.tsize < 80 || !controller || !controller.aiReady("inline")) return
        const sample = view.cellOutput(tid, "text").slice(0, 2000)
        controller.aiRun(aiKey + "-" + cid, "classify", JSON.stringify([{ role: "user", content: sample }]), JSON.stringify({ cwd: c.cwd }))
    }
    Connections {
        target: nb.controller
        function onAiDone(key, reply, error) {
            if (!key.startsWith(nb.aiKey + "-") || error) return
            const cid = key.slice(nb.aiKey.length + 1)
            const k = reply.trim().toLowerCase().replace(/[^a-z]/g, "")
            if (["json", "csv", "tsv", "html", "markdown", "svg", "diff", "yaml", "xml"].indexOf(k) < 0) return
            // (A guess of JSON has to read as JSON, or JSON lines.)
            if (k === "json") {
                const i = nb.indexOf(cid)
                const t = i >= 0 && nb.view ? nb.view.cellOutput(cells.get(i).tid, "text").trim() : ""
                const parses = (x) => { try { JSON.parse(x); return true } catch (e) { return false } }
                if (!parses(t) && !t.split("\n").every(l => l.trim() === "" || parses(l))) return
            }
            const a = Object.assign({}, nb.aiKinds); a[cid] = k; nb.aiKinds = a
        }
    }
    readonly property var viewNames: [["auto", "Auto"], ["terminal", "Terminal"], ["text", "Plain text"], ["json", "JSON"], ["csv", "Table (CSV)"], ["tsv", "Table (TSV)"],
                                      ["html", "HTML"], ["markdown", "Markdown (rich)"], ["mdtext", "Markdown (text)"], ["svg", "SVG"], ["diff", "Diff"], ["image", "Image"],
                                      ["files", "Files"], ["env", "Variables"]]
    // ls (lsd, eza, ...) and env: Tessera's own views, to click and edit.
    // A command's words as the shell reads them: quotes and backslashes
    // taken off ('7th Heaven'/ is one word). (A pattern outside quotes is
    // marked: ls *.txt.)
    function shellWords(c) {
        const out = []
        let w = "", has = false, glob = false, q = ""
        for (let i = 0; i < c.length; ++i) {
            const ch = c[i]
            if (q === "'") { if (ch === "'") q = ""; else w += ch; continue }
            if (q === '"') { if (ch === '"') q = ""; else if (ch === "\\" && i + 1 < c.length) w += c[++i]; else w += ch; continue }
            if (ch === "'" || ch === '"') { q = ch; has = true; continue }
            if (ch === "\\" && i + 1 < c.length) { w += c[++i]; has = true; continue }
            if (/\s/.test(ch)) { if (has) out.push({ text: w, glob: glob }); w = ""; has = false; glob = false; continue }
            if ("*?[".indexOf(ch) >= 0) glob = true
            w += ch; has = true
        }
        if (has) out.push({ text: w, glob: glob })
        return out
    }
    function builtinKind(command) {
        const c = (command || "").trim()
        if (c === "" || /[|;&<>`$(]/.test(c)) return ""
        const sw = shellWords(c)
        const w = sw.map(x => x.text)
        let first = w[0]
        try { const al = JSON.parse(view ? view.aliases : "{}"); if (al[first]) first = al[first].trim().split(/\s+/)[0] } catch (e) {}
        // (ls with what the folder view shows as ls would: one folder (or
        // none), and only these options. Any other (-R, -d, -i, -s, -F, two
        // folders, ...): ls's own output, as it printed it.)
        // (ls an alias of lsd, eza or exa counts too: what it lists is the same.)
        if (["ls", "ll", "la", "l", "lsd", "eza", "exa", "dir"].indexOf(first) >= 0 && lsPlan(sw.slice(1), "/", "/") !== null) return "files"
        // (cd, then the folder it went to: any cd, its own options and all.)
        if (["cd", "pushd", "popd", "z", "zi"].indexOf(w[0]) >= 0) return "files"
        if ((first === "env" || first === "printenv") && w.length === 1) return "env"
        if (c === "export" || c === "export -p" || c === "declare -x" || c === "typeset -x") return "env"
        return ""
    }
    // An ls (its words after the name, as shellWords gives them) as the
    // folder view shows it: flags, and the panes. null: something the view
    // can't (--help, a pattern in a folder's name).
    //   single: one folder, its contents (ls, ls dir)
    //   groups: [{dir, names, patterns}] — entries picked from a folder
    //           (ls a b, ls *.txt, ls -d x); their folders get panes of
    //           their own after them (unless -d)
    function lsPlan(args, base, home) {
        const o = { all: false, long: false, sort: "", reverse: false, foldersFirst: false, selfOnly: false, recursive: false, ignore: [], operands: [], opts: {} }
        let human = false
        let opts = true
        const sortOf = { t: "date", S: "size", X: "type", U: "none", f: "none", v: "", c: "date", u: "date" }
        for (let i = 0; i < args.length; ++i) {
            const w = args[i], a = w.text
            if (opts && a === "--") { opts = false; continue }
            if (opts && a.startsWith("--") && a.length > 2) {
                const [k, v] = a.indexOf("=") > 0 ? [a.slice(0, a.indexOf("=")), a.slice(a.indexOf("=") + 1)] : [a, null]
                if (k === "--help" || k === "--version") return null
                if (k === "--all" || k === "--almost-all") o.all = true
                else if (k === "--directory") o.selfOnly = true
                else if (k === "--recursive") o.recursive = true
                else if (k === "--reverse") o.reverse = true
                else if (k === "--group-directories-first") o.foldersFirst = true
                else if (k === "--ignore-backups") o.ignore.push("~$")
                else if (k === "--ignore" || k === "--hide") { const pat = v !== null ? v : (args[++i] || {}).text; if (pat) o.ignore.push(globRegex(pat)) }
                else if (k === "--sort") { const m = { time: "date", size: "size", extension: "type", none: "none", name: "", version: "", width: "" }; if (v in m) o.sort = m[v] }
                else if (k === "--format") { o.long = v === "long" || v === "verbose"; o.opts.commas = v === "commas" }
                else if (k === "--full-time") { o.long = true; o.opts.fullTime = true }
                else if (k === "--time-style" && v !== null) o.opts.fullTime = /iso/.test(v) && v !== "iso"
                else if (k === "--time" && v !== null) o.opts.time = /^(ctime|status)$/.test(v) ? "ctime" : /^(atime|access|use)$/.test(v) ? "atime" : ""
                else if (k === "--inode") o.opts.inode = true
                else if (k === "--size") o.opts.blocks = true
                else if (k === "--numeric-uid-gid") { o.long = true; o.opts.numeric = true }
                else if (k === "--no-group") o.opts.noGroup = true
                else if (k === "--human-readable" || k === "--si") human = true
                else if (k === "--classify" || k === "-F") o.opts.classify = "F"
                else if (k === "--file-type") o.opts.classify = "p"
                else if (k === "--indicator-style" && v !== null) o.opts.classify = v === "classify" ? "F" : v === "none" ? "none" : "p"
                else if (k === "--quote-name") o.opts.quote = "c"
                else if (k === "--escape") o.opts.quote = "escape"
                else if (k === "--literal") o.opts.quote = "literal"
                else if (k === "--quoting-style" && v !== null) o.opts.quote = v === "c" || v === "c-maybe" ? "c" : v === "escape" ? "escape" : v.startsWith("shell") ? (v === "shell-always" ? "shell-always" : "shell") : "literal"
                else if (["--width", "--tabsize", "--time", "--time-style", "--block-size", "--quoting-style", "--indicator-style"].indexOf(k) >= 0 && v === null) ++i
                continue
            }
            if (opts && a.startsWith("-") && a.length > 1) {
                for (let j = 1; j < a.length; ++j) {
                    const c = a[j]
                    if (c === "a" || c === "A") o.all = true
                    else if ("lgon".indexOf(c) >= 0) {
                        o.long = true
                        if (c === "g") o.opts.noOwner = true
                        if (c === "o") o.opts.noGroup = true
                        if (c === "n") o.opts.numeric = true
                    }
                    else if ("1Cxm".indexOf(c) >= 0) { o.long = false; o.opts.commas = c === "m" }
                    else if (c === "i") o.opts.inode = true
                    else if (c === "s") o.opts.blocks = true
                    else if (c === "G") o.opts.noGroup = true
                    else if (c === "h") human = true
                    else if (c === "F") o.opts.classify = "F"
                    else if (c === "p") o.opts.classify = "p"
                    else if (c === "Q") o.opts.quote = "c"
                    else if (c === "b") o.opts.quote = "escape"
                    else if (c === "N") o.opts.quote = "literal"
                    else if (c === "c" || c === "u") { o.opts.time = c === "c" ? "ctime" : "atime"; if (/t/.test(a) || !/l/.test(a)) o.sort = "date" }
                    else if (c === "d") o.selfOnly = true
                    else if (c === "R") o.recursive = true
                    else if (c === "r") o.reverse = true
                    else if (c === "B") o.ignore.push("~$")
                    else if (c in sortOf && (c !== "c" && c !== "u" || /t/.test(a))) { o.sort = sortOf[c]; if (c === "f") o.all = true }
                    else if (c === "I" || c === "T" || c === "w") {
                        const rest = a.slice(j + 1), val = rest !== "" ? rest : (args[++i] || {}).text
                        if (c === "I" && val) o.ignore.push(globRegex(val))
                        break
                    }
                }
                continue
            }
            o.operands.push(w)
        }
        // (ls -l's sizes are exact unless -h.)
        o.opts.bytes = o.long && !human
        const abs = (t) => {
            const p = t.replace(/^~(?=\/|$)/, home)
            return ((p.startsWith("/") ? p : base + "/" + p).replace(/\/+$/, "")) || "/"
        }
        const parentOf = (p) => p.replace(/\/[^\/]*$/, "") || "/"
        const nameOf = (p) => p.replace(/^.*\//, "")
        o.single = ""
        o.groups = []
        o.headers = o.recursive
        if (o.operands.length === 0) {
            if (o.selfOnly && base !== "/") o.groups = [{ dir: parentOf(base), names: [nameOf(base)], patterns: [] }]
            else o.single = base
            return o
        }
        if (o.operands.length === 1 && !o.operands[0].glob && !o.selfOnly) { o.single = abs(o.operands[0].text); return o }
        const by = {}
        for (const w of o.operands) {
            const p = abs(w.text)
            if (p === "/") { if (o.selfOnly) return null; o.groups.push({ dir: "/", names: [], patterns: [".*"], all: true }); continue }
            const dir = parentOf(p), name = nameOf(p)
            if (w.glob && /[*?\[]/.test(dir.replace(base, ""))) return null   // (a pattern in a folder's name)
            const g = by[dir] || (by[dir] = { dir: dir, names: [], patterns: [] })
            if (w.glob) g.patterns.push(globRegex(name)); else g.names.push(name)
            if (name.startsWith(".")) g.all = true
        }
        for (const d in by) o.groups.push(by[d])
        o.headers = o.recursive || o.operands.length > 1 || o.operands.some(w => w.glob)
        return o
    }
    // A shell pattern (*.txt, ?, [a-c]) as a regex for one name; * and ?
    // don't match a leading dot, as in the shell.
    function globRegex(g) {
        let r = "^" + (g.startsWith(".") ? "" : "(?!\\.)")
        for (let i = 0; i < g.length; ++i) {
            const c = g[i]
            if (c === "*") r += ".*"
            else if (c === "?") r += "."
            else if (c === "[") {
                const j = g.indexOf("]", i + 2)
                if (j < 0) { r += "\\["; continue }
                let body = g.slice(i + 1, j)
                if (body[0] === "!" || body[0] === "^") body = "^" + body.slice(1)
                r += "[" + body.replace(/\\/g, "\\\\") + "]"
                i = j
            }
            else r += c.replace(/[.+^${}()|\\\/]/g, "\\$&")
        }
        return r + "$"
    }
    // (Where a cd took the shell: the folder the next card started in, or the
    // shell's own if it's the last; cd's options, ~user and CDPATH included.)
    function cwdAfter(cid) {
        const i = indexOf(cid)
        if (i >= 0 && cells.get(i).cwdAfter) return localPath(cells.get(i).cwdAfter)
        for (let j = i + 1; j >= 1 && j < cells.count; ++j) { const c = cells.get(j); if (c.cwd) return localPath(c.cwd) }
        return shellDir
    }
    // A tessh cell whose code is an ls (or cd) alone, its view not changed by hand.
    function tesshFiles(cid, lang, source) {
        const tessh = lang !== "" ? (lang === "bensh" || lang === "tessh") : (kernelName === "bensh" || kernelName === "tessh" || kernelName.endsWith("-bensh") || kernelName.endsWith("-tessh") || language === "bensh" || language === "tessh")
        return tessh && (!kinds[cid] || kinds[cid] === "auto") && builtinKind(source) === "files"
    }
    function shownKind(cid, tkind, command) {
        const chosen = kinds[cid]
        if (chosen && chosen !== "auto") return chosen
        const b = builtinKind(command)
        if (b !== "") return b
        const k = tkind !== "" ? tkind : aiKinds[cid] || "terminal"
        return k === "markdown" && markdownStyle === "text" ? "mdtext" : k
    }

    // ---- reading and writing .ipynb -------------------------------------------------
    function joined(v) { return Array.isArray(v) ? v.join("") : (v === undefined || v === null ? "" : String(v)) }
    function lines(s) {
        // Jupyter's way: a list of lines, each keeping its newline.
        const out = []
        let at = 0
        while (at < s.length) {
            const n = s.indexOf("\n", at)
            if (n < 0) { out.push(s.slice(at)); break }
            out.push(s.slice(at, n + 1))
            at = n + 1
        }
        return out
    }
    function normalOutput(o) {
        const r = Object.assign({}, o)
        if (r.text !== undefined) r.text = joined(r.text)
        if (r.data) {
            const d = {}
            for (const k in r.data) d[k] = typeof r.data[k] === "string" || Array.isArray(r.data[k]) ? (k.startsWith("text/") || k === "image/svg+xml" ? joined(r.data[k]) : joined(r.data[k]).replace(/\n/g, "")) : r.data[k]
            r.data = d
        }
        return r
    }
    // Cells from a notebook's JSON (a file, or the pane's kept one).
    function fill(nbj, keepTids) {
        cells.clear()
        metadata = nbj.metadata || {}
        const t = metadata.tessera || {}
        // (Its kernels' key, kept with it: taken up, and them with it. The
        // first attach can have gone out before the session was known, under
        // a key of its own, and found nothing: no word of a cell ending, or
        // of a tessh program it waits on, ever came.)
        if (keepTids && t.kernel_key && t.kernel_key !== keyBase) {
            keyBase = t.kernel_key
            Qt.callLater(() => reattach())
        }
        let maxCount = 0
        for (const c of nbj.cells || []) {
            const x = newCell(c.cell_type === "markdown" ? "markdown" : c.cell_type === "raw" ? "raw" : "code", joined(c.source))
            if (c.id) x.nbid = c.id
            const m = Object.assign({}, c.metadata || {})
            const tm = m.tessera || {}
            delete m.tessera
            x.meta = JSON.stringify(m)
            if (keepTids && tm.tid > 0) { x.tid = tm.tid; x.mine = !!tm.mine; if (tm.cid) x.cid = tm.cid }
            if (tm.cwd) x.cwd = tm.cwd
            if (tm.cwd_after) x.cwdAfter = tm.cwd_after
            if (!(tm.tid > 0) && tm.started > 1) { x.started = tm.started; x.ended = tm.started + (tm.duration_ms || 0); x.failed = !!tm.failed }
            if (keepTids && !(tm.tid > 0) && tm.cid) { x.cid = tm.cid; if (tm.running) { x.running = true; x.ended = 0 } }
            if (keepTids && tm.job > 0) { x.job = tm.job; x.jobAt = tm.job_at || 0; x.jobTty = !!tm.job_tty; x.bgHidden = !!tm.bg_hidden }
            if (tm.lang) x.lang = tm.lang
            if (tm.ran_in) x.ranIn = tm.ran_in
            if (tm.view) x.viewPath = tm.view
            if (tm.view_lang) x.viewLang = tm.view_lang
            if (Array.isArray(tm.exec) && tm.exec.length) x.execs = JSON.stringify(tm.exec)
            if (x.type === "code") {
                x.outputs = JSON.stringify((c.outputs || []).map(normalOutput))
                x.count = c.execution_count === null || c.execution_count === undefined ? -1 : c.execution_count
                maxCount = Math.max(maxCount, x.count)
                x.hideOutput = !!(c.metadata && c.metadata.jupyter && c.metadata.jupyter.outputs_hidden)
                if (tm.status !== undefined) { x.status = tm.status; x.failed = tm.status !== 0 }
                if (tm.duration_ms !== undefined) { x.started = tm.started || 1; x.ended = x.started + tm.duration_ms }
                x.editing = x.source === "" && x.tid <= 0
            } else {
                x.editing = x.source.trim() === ""
                if (c.attachments) x.meta = JSON.stringify(Object.assign({}, m, { "tessera.attachments": c.attachments }))
            }
            cells.append(x)
        }
        execCount = maxCount
        const l = {}
        for (let i = 0; i < cells.count; ++i) if (cells.get(i).tid > 0) l[cells.get(i).tid] = cells.get(i).cid
        linked = l
        retired = keepTids ? (t.retired || []) : []
        kinds = t.kinds || {}
        fileViews = t.fileViews || {}
        heights = t.heights || {}
        // (A pane's notebook runs in the default kernel unless one was picked
        // in it; one kept from before there was a default, as a shell
        // notebook, does too.)
        kernelPicked = !!t.kernel_picked
        if (path === "" && t.tty_run && t.tty_run.cid && t.tty_run.key) ttyRun = t.tty_run
        const ks = metadata.kernelspec
        pickKernel(path === "" && !kernelPicked && (!ks || ks.name === "bash") ? null : ks)
    }
    // (Each step answers in the background; a later load() drops an
    // earlier one's answers.)
    property int loadSeq: 0
    function load() {
        const s = ++loadSeq
        loaded = false
        shadowed = false
        loadError = ""
        saveError = ""
        // (Kernels are kept, a pane's notebook's and a file's: reattach()
        // finds them.)
        if (path !== "") keyBase = fileKey(path)
        kernelState = ""
        shellWaiting = []
        listKernels(() => {
            if (s !== loadSeq) return
            if (path === "") loadOwn(s)
            else loadFile(s)
        })
    }
    function loadOwn(s) {
        // The pane's own notebook: what was kept with its session, then the
        // terminal's cells.
        cells.clear(); linked = ({}); retired = []; kinds = ({}); fileViews = ({}); heights = ({}); metadata = ({})
        fileStart = 0
        pickKernel(null)
        loadStore(() => {
            if (s !== loadSeq) return
            reattach(() => { if (s === loadSeq) finishLoad() })
        })
    }
    function loadFile(s) {
        const p = path, h = sshHost, kb = keyBase
        Async.call(controller, k => controller.readTextFile(k, p), text => {
            if (s !== loadSeq) return
            const r = JSON.parse(text)
            cells.clear(); metadata = ({})
            if (r.error !== undefined) {
                // A new notebook (nothing there yet), or one that can't be read.
                if (!/No such file/i.test(r.error)) loadError = r.error
                pickKernel(null)
                cells.append(Object.assign(newCell("code", ""), { editing: true }))
            } else {
                try { fill(JSON.parse(r.text), false) }
                catch (e) { loadError = "Not a notebook: " + e; pickKernel(null) }
                if (cells.count === 0) cells.append(Object.assign(newCell("code", ""), { editing: true }))
            }
            // (Kept when the app quit with its kernels running: the cells as
            // they were then, their ids and outputs, so what the kernels
            // printed since lands in them. Unsaved changes, as they were.)
            Async.call(controller, k => controller.notebookRead(k, h, kb), kept => {
                if (s !== loadSeq) return
                let shadow = null
                try { shadow = JSON.parse(kept) } catch (e) {}
                if (shadow && shadow.text) {
                    try { fill(JSON.parse(shadow.text), true); shadowed = true } catch (e) {}
                }
                // (The terminal's cells from before it opened aren't the file's.)
                const ts = view ? termCells() : []
                fileStart = ts.length ? ts[ts.length - 1].id : 0
                finishLoad()
            })
        })
    }
    function finishLoad() {
        dirty = shadowed
        shadowed = false
        current = 0
        loaded = true
        syncTerm()
        if (path !== "") reattach()
        // (A notebook opens at its end, the latest cells, and stays there
        // while its cards lay out.)
        follow()
    }
    property bool shadowed: false
    // ---- the pane's own notebook, kept with its session ----
    property bool storeFound: false
    function storePath() { return controller && storeKey !== "" ? controller.stateFolder() + "/notebooks/" + storeKey + ".ipynb" : "" }
    // (Read in the background, one read at a time: a call while one is out
    // waits for it, and `done` runs once it's filled in.)
    property bool storeLoading: false
    property var storeWaiting: []
    function loadStore(done) {
        if (done) storeWaiting = storeWaiting.concat([done])
        if (!controller || storeKey === "") {
            if (storeLoading) return
            const w = storeWaiting; storeWaiting = []
            for (const f of w) f()
            return
        }
        if (storeLoading) return
        storeLoading = true
        const h = sshHost, sk = storeKey
        Async.call(controller, k => controller.notebookRead(k, h, sk), text => {
            storeLoading = false
            // (Another session's since: that one's read instead.)
            if (h !== sshHost || sk !== storeKey) { loadStore(); return }
            const w = storeWaiting; storeWaiting = []
            const r = JSON.parse(text)
            if (r.error === undefined) {
                try { fill(JSON.parse(r.text), true); storeFound = true } catch (e) {}
                dirty = false
            }
            for (const f of w) f()
        })
    }
    // (The pane's shell started again (exit, restart): a new session, and the
    // notebook carries on in it, its cards as they were.)
    property string prevStoreKey: ""
    onStoreKeyChanged: {
        const was = prevStoreKey
        prevStoreKey = storeKey
        if (loaded && path === "" && was !== "" && storeKey !== "" && cells.count > 0) {
            const doc = JSON.parse(serialize(false))
            fill(doc, false)
            retired = []
            linked = ({})
            fileStart = 0
            storeFound = true
            touch()
            return
        }
        if (loaded && path === "" && !storeFound) loadStore(() => reattach(() => syncTerm()))
    }
    // The pane's notebook's kernels that ran on in tesserad (the window was
    // closed, or rebuilt): taken back, with what they printed meanwhile.
    function reattach(done) {
        if (!controller) { if (done) done(); return }
        const ak = key
        Async.call(controller, q => controller.jupyterAttach(q, ak, storeKey), text => {
            // (Another notebook's kernels by now: not these.)
            if (ak === key) attached(text)
            if (done) done()
        })
    }
    function attached(text) {
        let r = null
        try { r = JSON.parse(text) } catch (e) { return }
        const up = (s) => s === "busy" ? "busy" : s === "starting" ? "starting" : "idle"
        for (const k of (r && r.kernels) || []) {
            if (k.key === key) {
                if (k.name !== kernelName && k.name !== "") { kernelName = k.name; language = k.language || language }
                kernelState = up(k.state)
            } else if (k.key.startsWith(key + "~")) {
                setLang(k.key.substring(key.length + 1), { name: k.name, display: k.display, state: up(k.state), message: "", queue: [] })
            }
        }
        // (A cell left running whose kernel is gone, or is idle, running
        // nothing: it ended unseen, its word that it was done lost to a
        // window that was going.)
        const ks = (r && r.kernels) || []
        const live = ks.map(k => k.key)
        const idle = ks.filter(k => up(k.state) === "idle").map(k => k.key)
        for (let i = 0; i < cells.count; ++i) {
            const c = cells.get(i)
            if (!c.running || c.tid > 0 || c.job > 0) continue
            const ck = c.lang !== "" ? langKey(c.lang) : key
            if (live.indexOf(ck) < 0 || (idle.indexOf(ck) >= 0 && !(ttyRun && ttyRun.cid === c.cid))) {
                cells.setProperty(i, "running", false)
                // (Kept so, once it's loaded: before then it isn't saved.)
                Qt.callLater(touch)
            }
        }
    }
    function touch() {
        dirty = true
        if (path === "" && loaded) storeTimer.restart()
    }
    Timer { id: storeTimer; interval: 1500; onTriggered: nb.keep() }
    // (Quitting: what came since the last save is kept now. Kernels' output
    // after this is kept by tesserad for the next start.)
    Connections {
        target: Qt.application
        function onAboutToQuit() {
            nb.quitting = true
            if (nb.path === "" && nb.dirty) { storeTimer.stop(); nb.keep() }
            // (A file's notebook with kernels running: kept as it is now, for
            // the next start, without touching the file.)
            if (nb.path !== "" && nb.kernelsRunning()) nb.controller.notebookWrite(nb.sshHost, nb.keyBase, nb.serialize(true))
        }
    }
    function keep() {
        // (Not while loading: the cells aren't all in.)
        if (!controller || storeKey === "" || path !== "" || !loaded) return
        controller.notebookWrite(sshHost, storeKey, serialize(true))
        storeFound = true
        dirty = false
    }
    // Keys sorted, as Jupyter writes them (smaller diffs).
    function sorted(v) {
        if (Array.isArray(v)) return v.map(sorted)
        if (v && typeof v === "object") { const o = {}; for (const k of Object.keys(v).sort()) o[k] = sorted(v[k]); return o }
        return v
    }
    // The terminal's output of a cell, as Jupyter outputs.
    function termOutputs(tid) {
        const outs = []
        if (!view) return outs
        const text = view.cellOutput(tid, "text")
        if (text.trim() !== "") outs.push({ name: "stdout", output_type: "stream", text: text.endsWith("\n") ? text : text + "\n" })
        const img = view.cellOutput(tid, "image")
        if (img !== "") outs.push({ data: { "image/png": img }, metadata: {}, output_type: "display_data" })
        return outs
    }
    // kept: the pane's own copy (terminal cells by reference, not their output).
    readonly property int savedStreamMax: 1000000   // characters of a stream kept on save
    function serialize(kept) {
        const out = []
        let n = 0
        for (let i = 0; i < cells.count; ++i) {
            const c = cells.get(i)
            let meta = {}
            try { meta = JSON.parse(c.meta) } catch (e) {}
            const att = meta["tessera.attachments"]
            delete meta["tessera.attachments"]
            const cell = { cell_type: c.type, id: c.nbid, metadata: meta, source: lines(c.source) }
            if (c.type === "code") {
                let outs = []
                if (c.tid > 0) {
                    outs = kept ? [] : termOutputs(c.tid)
                    meta.tessera = { cwd: c.cwd, status: c.status, duration_ms: Math.max(0, c.ended - c.started), started: c.started }
                    if (kept) Object.assign(meta.tessera, { tid: c.tid, mine: c.mine, cid: c.cid })
                } else {
                    try { outs = JSON.parse(c.outputs) } catch (e) {}
                    // (Where, when and how it ran, kept with it.)
                    if (c.started > 1) meta.tessera = Object.assign({}, meta.tessera || {}, { cwd: c.cwd, cwd_after: c.cwdAfter, started: c.started, duration_ms: Math.max(0, c.ended - c.started), failed: !!c.failed })
                    // (Kept with the pane: its id, for the kernel's output that
                    // comes after a restart, and whether it was still running.)
                    if (kept) meta.tessera = Object.assign({}, meta.tessera || {}, { cid: c.cid, running: !!c.running })
                    // (A background job: which, and how much of its output is in.)
                    if (kept && c.job > 0) meta.tessera = Object.assign({}, meta.tessera || {}, { job: c.job, job_at: c.jobAt, job_tty: c.jobTty, bg_hidden: c.bgHidden })
                }
                if (c.lang !== "") meta.tessera = Object.assign({}, meta.tessera || {}, { lang: c.lang })
                if (c.ranIn !== "") meta.tessera = Object.assign({}, meta.tessera || {}, { ran_in: c.ranIn })
                // (What each program ran with: command line, folder, user, environment.)
                if (c.execs !== "[]") { try { meta.tessera = Object.assign({}, meta.tessera || {}, { exec: JSON.parse(c.execs) }) } catch (e) {} }
                if (c.viewPath !== "") { meta.tessera = Object.assign({}, meta.tessera || {}, c.viewLang !== "" ? { view: c.viewPath, view_lang: c.viewLang } : { view: c.viewPath }); outs = [] }
                cell.execution_count = c.count >= 0 ? c.count : (c.tid > 0 && !kept ? ++n : null)
                if (c.hideOutput) meta.jupyter = Object.assign({}, meta.jupyter || {}, { outputs_hidden: true })
                cell.outputs = outs.map(o => {
                    const r = Object.assign({}, o)
                    // (A huge stream keeps its last megabyte: a notebook that
                    // comes back with every start shouldn't bring a giant
                    // command's whole output each time.)
                    if (r.output_type === "stream" && typeof r.text === "string" && r.text.length > nb.savedStreamMax) {
                        const cut = r.text.indexOf("\n", r.text.length - nb.savedStreamMax)
                        const kept = r.text.substring(cut >= 0 ? cut + 1 : r.text.length - nb.savedStreamMax)
                        r.text = "\u22ef (" + Math.round((r.text.length - kept.length) / 1024).toLocaleString() + " KB before this not kept)\n" + kept
                    }
                    if (typeof r.text === "string") r.text = lines(r.text)
                    if (r.data) {
                        const d = {}
                        for (const k in r.data) d[k] = typeof r.data[k] === "string" && (k.startsWith("text/") || k === "image/svg+xml") ? lines(r.data[k]) : r.data[k]
                        r.data = d
                    }
                    if ((r.output_type === "display_data" || r.output_type === "execute_result") && !r.metadata) r.metadata = {}
                    return r
                })
            } else if (att) cell.attachments = att
            out.push(cell)
        }
        const md = Object.assign({}, metadata)
        delete md.tessera
        if (shellKernel) md.kernelspec = { name: "bash", display_name: "Bash", language: "bash" }
        else if (kernel) md.kernelspec = { name: kernel.name, display_name: kernel.display, language: kernel.language }
        md.language_info = Object.assign({}, md.language_info || {}, { name: codeLang })
        if (languageVersion !== "" && !shellKernel) md.language_info.version = languageVersion
        const t = {}
        if (Object.keys(kinds).length) t.kinds = kinds
        if (Object.keys(fileViews).length) t.fileViews = fileViews
        if (Object.keys(heights).length) t.heights = heights
        if (kept && retired.length) t.retired = retired.slice(-500)
        if (kept) t.kernel_key = keyBase
        if (kernelPicked) t.kernel_picked = true
        // (A tessh program running in the terminal for a cell: still waited on
        // by the kernel when the window comes back.)
        if (kept && ttyRun) t.tty_run = ttyRun
        if (Object.keys(t).length) md.tessera = t
        return JSON.stringify(sorted({ cells: out, metadata: md, nbformat: 4, nbformat_minor: 5 }), null, 1) + "\n"
    }
    // ---- Jupytext: the notebook as a script (percent format) or Markdown ----
    // (Each language's file extension and line comment, as Jupytext has them.)
    readonly property var jupytextLangs: ({
        python: ["py", "#"], bensh: ["ben", "#"], tessh: ["ben", "#"], bash: ["sh", "#"], zsh: ["zsh", "#"], fish: ["fish", "#"], sh: ["sh", "#"],
        powershell: ["ps1", "#"], xonsh: ["xsh", "#"], nu: ["nu", "#"], r: ["R", "#"], ruby: ["rb", "#"], perl: ["pl", "#"],
        julia: ["jl", "#"], tcl: ["tcl", "#"], elixir: ["exs", "#"], crystal: ["cr", "#"], nim: ["nim", "#"], nix: ["nix", "#"],
        javascript: ["js", "//"], typescript: ["ts", "//"], rust: ["rs", "//"], go: ["go", "//"], c: ["c", "//"], cpp: ["cpp", "//"],
        java: ["java", "//"], kotlin: ["kt", "//"], scala: ["scala", "//"], swift: ["swift", "//"], dart: ["dart", "//"],
        zig: ["zig", "//"], v: ["v", "//"], d: ["d", "//"], "c-sharp": ["cs", "//"], fsharp: ["fsx", "//"], groovy: ["groovy", "//"],
        php: ["php", "//"], odin: ["odin", "//"], hare: ["ha", "//"], gleam: ["gleam", "//"], koka: ["kk", "//"], inko: ["inko", "#"],
        lua: ["lua", "--"], luau: ["luau", "--"], haskell: ["hs", "--"], sql: ["sql", "--"], lean: ["lean", "--"], ada: ["adb", "--"],
        clojure: ["clj", ";;"], racket: ["rkt", ";;"], scheme: ["scm", ";;"], "common-lisp": ["lisp", ";;"], fennel: ["fnl", ";;"],
        janet: ["janet", "#"], elisp: ["el", ";;"], octave: ["m", "%"], matlab: ["m", "%"], prolog: ["pl", "%"], erlang: ["erl", "%"],
        ocaml: ["ml", "//"], sml: ["sml", "//"], fortran: ["f90", "!"], pascal: ["pas", "//"], koto: ["koto", "#"], amber: ["ab", "//"]
    })
    readonly property var jupytextLang: jupytextLangs[shellKernel ? (shellName || "bash") : codeLang] || ["txt", "#"]
    // (fmt: "percent" or "md". No outputs, as Jupytext keeps none.)
    function jupytext(fmt) {
        const lang = shellKernel ? (shellName || "bash") : codeLang
        const cm = jupytextLang[1]
        const ks = shellKernel ? { name: "bash", display_name: "Bash", language: "bash" }
                 : kernel ? { name: kernel.name, display_name: kernel.display, language: kernel.language } : null
        const head = ["jupyter:", "  jupytext:", "    text_representation:", "      extension: ." + (fmt === "md" ? "md" : jupytextLang[0]),
                      "      format_name: " + (fmt === "md" ? "markdown" : "percent")]
        if (ks) head.push("  kernelspec:", "    display_name: " + JSON.stringify(ks.display_name), "    language: " + ks.language, "    name: " + ks.name)
        const out = []
        if (fmt === "md") out.push("---", ...head, "---", "")
        else out.push(cm + " ---", ...head.map(l => cm + " " + l), cm + " ---", "")
        for (let i = 0; i < cells.count; ++i) {
            const c = cells.get(i)
            if (c.viewPath !== "") continue     // (a file's card: the file is its own)
            const src = c.source.replace(/\n+$/, "")
            // (Another language than the notebook's, or a shell command run in
            // the terminal: its cell magic, as IPython and Jupytext write it.)
            const other = c.lang !== "" && !sameLang(c.lang, lang) ? c.lang : (c.tid > 0 && !shellKernel ? (shellName || "bash") : "")
            if (fmt === "md") {
                if (c.type === "markdown") out.push(src, "")
                else out.push("```" + (other || lang), src, "```", "")
            } else if (c.type === "markdown") {
                out.push(cm + " %% [markdown]", ...src.split("\n").map(l => l === "" ? cm : cm + " " + l), "")
            } else {
                out.push(cm + " %%", ...(other ? ["%%" + other] : []), src, "")
            }
        }
        return out.join("\n").replace(/\n+$/, "") + "\n"
    }
    function exportTo(p) {
        const fmt = /\.md$/i.test(p) ? "md" : "percent"
        Async.call(controller, k => controller.writeTextFile(k, p, jupytext(fmt)), err => { saveError = err; if (controller.testEnv("JUPYTEXT") !== "") console.log("jupytext test: " + p + " -> " + (err || "written")) })
    }
    FileDialog {
        id: exportDialog
        title: "Export as Jupytext"
        fileMode: FileDialog.SaveFile
        defaultSuffix: nb.jupytextLang[0]
        nameFilters: ["Jupytext script, percent format (*." + nb.jupytextLang[0] + ")", "Jupytext Markdown (*.md)"]
        currentFolder: nb.folder !== "" ? "file://" + nb.folder : ""
        onAccepted: nb.exportTo(decodeURIComponent(String(selectedFile).replace(/^file:\/\//, "")))
    }
    // (Test hook: TESSERA_TEST_JUPYTEXT=<path> exports there at 16 s.)
    Timer { interval: 16000; running: nb.controller !== null && nb.controller.testEnv("JUPYTEXT") !== ""
            onTriggered: { for (const p of nb.controller.testEnv("JUPYTEXT").split(",")) nb.exportTo(p) } }
    property string written: ""         // the path just saved to (not read back)
    function save() {
        if (path === "") { saveDialog.open(); return }
        writeTo(path)
    }
    function writeTo(p) {
        const was = path, h = sshHost, kb = keyBase
        Async.call(controller, k => controller.writeTextFile(k, p, serialize(false)), err => {
            // (Saved: the copy kept for after a restart isn't needed.)
            if (err === "" && p === was) controller.notebookWrite(h, kb, "")
            // (Another notebook here since: nothing more of this one's.)
            if (path !== was) return
            if (err !== "") { saveError = err; return }
            saveError = ""
            dirty = false
            if (p !== path) {
                // (The pane's notebook is now this file's: the shell's cells so far are in it.)
                written = p
                pathPicked(p)
            }
        })
    }
    onPathChanged: {
        if (!controller) return
        if (path !== "" && path === written) { written = ""; return }
        load()
    }
    Component.onCompleted: if (controller) { load(); refreshJobs(); listKernels() }
    onControllerChanged: if (controller) { if (!loaded) load(); listKernels() }
    // (A pane's notebook's kernels stay, in tesserad, as long as its session:
    // the window closing doesn't end them. A file's go with it.)
    function kernelsRunning() {
        if (!viaShell && (kernelState === "idle" || kernelState === "busy" || kernelState === "starting")) return true
        for (const l in langKernels) if (langKernels[l].state && langKernels[l].state !== "dead") return true
        return false
    }
    // (A pane's notebook's kernels stay, in tesserad, as long as its session.
    // A file's go when its pane is closed; quitting or closing the window
    // keeps them, like the shells.)
    Component.onDestruction: {
        if (!controller) return
        if (path === "" && dirty) keep()
        if (path !== "" && !quitting && !keepKernels) { controller.jupyterStop(key); stopLangKernels(); controller.notebookWrite(sshHost, keyBase, "") }
        else if (path !== "" && keepKernels && kernelsRunning()) controller.notebookWrite(sshHost, keyBase, serialize(true))
    }
    property string editorKeys: "emacs"   // the input editor's (Emacs, VS Code, vi): file cards edit with them
    signal editorKeysPicked(string keys)  // (picked on a file card: for the input editor too)
    property int saveAsCell: -1
    FileDialog {
        id: fileSaveDialog
        title: "Save the file as"
        fileMode: FileDialog.SaveFile
        onAccepted: {
            const p = decodeURIComponent(String(selectedFile).replace(/^file:\/\//, ""))
            const i = nb.saveAsCell
            const it = list.itemAtIndex(i)
            // (The card's viewer does it: it has the text.)
            if (it) for (let k = 0; k < it.children.length; ++k) { const c = it.children[k]; if (c.objectName === "cardBody" && c.viewer) c.viewer.saveAs(p) }
        }
    }
    FileDialog {
        id: saveDialog
        title: "Save as Jupyter Notebook"
        fileMode: FileDialog.SaveFile
        defaultSuffix: "ipynb"
        nameFilters: ["Jupyter notebooks (*.ipynb)"]
        currentFolder: nb.folder !== "" ? "file://" + nb.folder : ""
        onAccepted: nb.writeTo(decodeURIComponent(String(selectedFile).replace(/^file:\/\//, "")))
    }
    Shortcut { sequence: "Ctrl+S"; enabled: nb.visible && nb.activeFocus; context: Qt.WindowShortcut; onActivated: nb.save() }
    // The toolbar's, while this notebook is the window's active pane's (its
    // tooltips say them). Ctrl+Alt: free in shells and editors; not L or T,
    // which the desktop takes.
    readonly property bool keysHere: nb.visible && view !== null && Window.window !== null && Window.window.activePane !== null && Window.window.activePane !== undefined && Window.window.activePane.view === view
    Shortcut { sequence: "Ctrl+Alt+Return"; enabled: nb.keysHere; context: Qt.WindowShortcut; onActivated: nb.runAll() }
    Shortcut { sequence: "Ctrl+Alt+C"; enabled: nb.keysHere; context: Qt.WindowShortcut; onActivated: nb.interrupt() }
    Shortcut { sequence: "Ctrl+Alt+R"; enabled: nb.keysHere && !nb.viaShell; context: Qt.WindowShortcut; onActivated: nb.restartKernel() }
    Shortcut { sequence: "Ctrl+Alt+X"; enabled: nb.keysHere; context: Qt.WindowShortcut; onActivated: nb.clearOutputs() }
    Shortcut { sequence: "Ctrl+Alt+K"; enabled: nb.keysHere; context: Qt.WindowShortcut; onActivated: { nb.refreshKernels(); kernelsPop.open() } }
    Shortcut { sequence: "Ctrl+Alt+Z"; enabled: nb.keysHere; context: Qt.WindowShortcut; onActivated: { const i = nb.bgTarget(); if (i >= 0) nb.moveToBg(i) } }
    Shortcut { sequence: "Ctrl+Alt+J"; enabled: nb.keysHere; context: Qt.WindowShortcut; onActivated: nb.toggleJobs() }
    Shortcut { sequence: "Ctrl+Alt+B"; enabled: nb.keysHere; context: Qt.WindowShortcut; onActivated: nb.insertCell(nb.current + 1, "code") }
    Shortcut { sequence: "Ctrl+Alt+M"; enabled: nb.keysHere; context: Qt.WindowShortcut; onActivated: nb.insertCell(nb.current + 1, "markdown") }
    // (Opened from Main.qml's window shortcut too: the kernel picker, as the
    // toolbar's kernel combo shows it.)
    function openKernelPicker() { listKernels(); kernelBox.popup.open() }
    // (Test hook: TESSERA_TEST_SAVE_MENU opens the Save menu at 12 s.)
    Timer { interval: 12000; running: nb.controller !== null && nb.controller.testEnv("SAVE_MENU") !== ""; onTriggered: saveMenu.popup(saveTool, 0, saveTool.height + 2) }
    // (Test hook: TESSERA_TEST_KERNEL_LIST opens the kernels list at 12 s.)
    Timer { interval: 12000; running: nb.controller !== null && nb.controller.testEnv("KERNEL_LIST") !== ""; onTriggered: nb.listKernels(() => { kernelBox.popup.open(); console.log("kernel list test: " + kernelBox.count + " rows, field " + kernelBox.width + ", list " + kernelBox.popup.width + ", widest " + kernelBox.widest()) }) }
    // (Expand or Restore: the expanded card, else the chosen one, else a
    // running terminal app's, else the last.)
    Shortcut { sequence: "Ctrl+Alt+F"; enabled: nb.keysHere && cells.count > 0; context: Qt.WindowShortcut
               onActivated: nb.toggleExpand(nb.expandedId !== "" ? nb.indexOf(nb.expandedId) : nb.current >= 0 && nb.current < cells.count ? nb.current : nb.liveIndex >= 0 ? nb.liveIndex : cells.count - 1) }

    // (Test hook: TESSERA_TEST_OPEN_GUIDE opens the guide's tab at 8 s.)
    Timer { interval: 8000; running: nb.controller !== null && nb.path === "" && nb.controller.testEnv("OPEN_GUIDE") !== ""; onTriggered: nb.openGuide() }
    Shortcut { sequence: "F1"; enabled: nb.visible && nb.guideLang !== ""; context: Qt.WindowShortcut; onActivated: nb.openGuide() }


    // (Test hooks: TESSERA_TEST_NB_RUN_ALL runs every cell once it's open,
    // NB_SAVE saves, NB_SCROLL_END scrolls down, NB_EXPORT=<path> saves there.)
    Timer { interval: 1500; running: nb.controller !== null && nb.visible && nb.controller.testEnv("NB_RUN_ALL") !== ""; onTriggered: nb.runAll() }
    Timer { interval: 20000; running: nb.controller !== null && nb.visible && nb.controller.testEnv("NB_SAVE") !== ""; onTriggered: nb.save() }
    Timer { interval: 16000; running: nb.controller !== null && nb.visible && nb.controller.testEnv("NB_SCROLL_END") !== ""; onTriggered: list.positionViewAtEnd() }
    // (Test hook: TESSERA_TEST_NB_KERNEL=<name> picks that kernel at 9.5 s;
    // TESSERA_TEST_NB_CELL=<code> then runs a cell of it at 11 s.)
    Timer { interval: 9500; running: nb.controller !== null && nb.controller.testEnv("NB_KERNEL") !== ""
            onTriggered: nb.listKernels(() => { nb.changeKernel(nb.controller.testEnv("NB_KERNEL")); console.log("nb kernel test: " + nb.kernels.length + " in the list, picked " + nb.kernelName + " oneShot " + nb.oneShot) }) }
    Timer { interval: 11000; running: nb.controller !== null && nb.controller.testEnv("NB_CELL") !== ""; onTriggered: nb.submit(nb.controller.testEnv("NB_CELL").replace(/\\n/g, "\n")) }
    // (Test hooks: TESSERA_TEST_NB_BG=<ms> moves the running card to the
    // background then; NB_FG=<ms> brings the last job card back;
    // NB_CELL2=<ms>:<code> runs another cell then.)
    Timer { interval: nb.controller ? parseInt(nb.controller.testEnv("NB_BG") || "0") : 0; running: interval > 0
            onTriggered: { const i = nb.bgTarget(); console.log("nb bg test: card " + i); if (i >= 0) nb.moveToBg(i) } }
    // (NB_BG2: again, later: a card brought to the foreground goes back.)
    Timer { interval: nb.controller ? parseInt(nb.controller.testEnv("NB_BG2") || "0") : 0; running: interval > 0
            onTriggered: { const i = nb.bgTarget(); console.log("nb bg2 test: card " + i); if (i >= 0) nb.moveToBg(i) } }
    Timer { interval: nb.controller ? parseInt(nb.controller.testEnv("NB_FG") || "0") : 0; running: interval > 0
            onTriggered: { for (let i = cells.count - 1; i >= 0; --i) if (cells.get(i).job > 0 && cells.get(i).jobTty) { console.log("nb fg test: card " + i); nb.foregroundJob(i); break } } }
    Timer { interval: nb.controller ? parseInt((nb.controller.testEnv("NB_CELL2") || "0").split(":")[0]) : 0; running: interval > 0
            onTriggered: { nb.testFrames = 0; nb.submit(nb.controller.testEnv("NB_CELL2").replace(/^[0-9]+:/, "")) } }
    // (Test hook: TESSERA_TEST_STALLS logs each time the UI thread was held over 60 ms.)
    readonly property bool stallLog: controller !== null && controller.testEnv("STALLS") !== ""
    property real stallLast: 0
    Timer {
        interval: 16; repeat: true; running: nb.stallLog
        onTriggered: { const t = Date.now(); if (nb.stallLast > 0 && t - nb.stallLast > 60) console.log("stall " + (t - nb.stallLast) + "ms ending " + t % 1000000); nb.stallLast = t }
    }
    // (Test hook: TESSERA_TEST_ITEMS=<ms> logs then (1: at 18 s) how many items the notebook has made, by type.)
    Timer {
        interval: nb.controller ? Math.max(1000, parseInt(nb.controller.testEnv("ITEMS")) || 18000) : 18000
        running: nb.controller !== null && nb.controller.testEnv("ITEMS") !== ""
        onTriggered: {
            const n = {}
            let all = 0
            const walk = (it) => { all++; const t = String(it).replace(/[_(].*$/, ""); n[t] = (n[t] || 0) + 1; for (const c of it.children) walk(c) }
            walk(nb)
            console.log("items " + all + ": " + Object.keys(n).sort((a, b) => n[b] - n[a]).slice(0, 25).map(k => k + " " + n[k]).join(", "))
        }
    }
    // (TESSERA_TEST_NB_FRAMES=<dir>: the 40 frames after NB_CELL2 is sent, grabbed there.)
    property int testFrames: -1
    // (For the frame log: each card in view, its kind and what its body shows.)
    function visibleCardsState() {
        let out = []
        for (let i = 0; i < cells.count; ++i) {
            const it = list.itemAtIndex(i)
            if (!it || it.y + it.height < list.contentY || it.y > list.contentY + list.height) continue
            const b = it.bodyItem
            out.push(i + ":" + it.kind + ":" + (b ? (b.raw !== undefined ? "raw" + b.raw.length + (b.listed ? "L" : "") + ":" + b.dir : "item") : "none") + ":op" + it.opacity + ":" + Math.round(it.height))
        }
        return out.join(" ")
    }
    Connections {
        target: nb.testFrames >= 0 && nb.controller && nb.controller.testEnv("NB_FRAMES") !== "" ? nb.Window.window : null
        function onFrameSwapped() {
            if (nb.testFrames < 0 || nb.testFrames >= 40) return
            const n = nb.testFrames++
            const last = list.itemAtIndex(cells.count - 1)
            console.log("nbframe " + n + " t=" + Date.now() % 100000 + " nbh=" + Math.round(nb.height) + " nby=" + Math.round(nb.mapToItem(null, 0, 0).y) + " cy=" + Math.round(list.contentY) + " ch=" + Math.round(list.contentHeight) + " oy=" + Math.round(list.originY) + " h=" + Math.round(list.height) + " last=" + (last ? Math.round(last.height) + "@" + Math.round(last.y) + " kind=" + last.kind + " outs=" + last.outs.length + " run=" + last.running + " has=" + last.hasOutput + " tid=" + last.tid + " live=" + nb.liveWanted : "-") + " unseen=" + (nb.unseenCid !== "") + " count=" + cells.count + " cards=" + nb.visibleCardsState())
            if (n % 2 === 0 && nb.controller.testEnv("NB_FRAMES") !== "") nb.grabToImage(r => r.saveToFile(nb.controller.testEnv("NB_FRAMES") + "/f" + (n < 10 ? "0" : "") + n + ".png"))
        }
    }
    // (Test hook: TESSERA_TEST_EXPAND_LAST expands the last card at 16 s, as
    // its Expand button does, focus taken first as a click takes it.)
    Timer { interval: 16000; running: nb.controller !== null && nb.controller.testEnv("EXPAND_LAST") !== ""; onTriggered: if (cells.count > 0) { list.forceActiveFocus(); nb.toggleExpand(cells.count - 1) } }
    // (TESSERA_TEST_EXPAND_CYCLE=n: Expand/Restore the last card n times, every 1.5 s from 12 s.)
    Timer {
        property int left: nb.controller !== null ? 2 * Number(nb.controller.testEnv("EXPAND_CYCLE") || 0) : 0
        interval: 12000; repeat: true; running: left > 0
        onTriggered: { interval = 1500; list.forceActiveFocus(); nb.toggleExpand(cells.count - 1); --left }
    }
    // (TESSERA_TEST_EXPAND_LAST=restore: and back to its own size at 19 s.)
    Timer { interval: 19000; running: nb.controller !== null && nb.controller.testEnv("EXPAND_LAST") === "restore"; onTriggered: if (nb.expandedId !== "") { list.forceActiveFocus(); nb.toggleExpand(nb.indexOf(nb.expandedId)) } }
    // (Test hook: TESSERA_TEST_FILE_CARD=<path>: a file card for it at 10 s; MD_TEXT=1: shown as text.)
    Timer { interval: 10000; running: nb.controller !== null && nb.controller.testEnv("FILE_CARD") !== ""; onTriggered: { nb.addFileCard(nb.controller.testEnv("FILE_CARD")); if (nb.controller.testEnv("MD_TEXT") !== "") { const k = Object.assign({}, nb.kinds); k[cells.get(cells.count - 1).cid] = "mdtext"; nb.kinds = k } } }
    // (TESSERA_TEST_FILE_LINK=<url>[|back]: that link followed in the last card at 14 s, then Back at 17 s.)
    Timer { interval: 14000; running: nb.controller !== null && nb.controller.testEnv("FILE_LINK") !== ""
            onTriggered: { const l = nb.controller.testEnv("FILE_LINK").split("|"); nb.followFileLink(cells.get(cells.count - 1).cid, l[0], null); if (l[1] === "back") backHook.start() } }
    Timer { id: backHook; interval: 3000; onTriggered: nb.fileBack(cells.count - 1, false) }
    // (Test hook: TESSERA_TEST_EDIT_FILE: the last card edited at 12 s, saved at 20 s.)
    function lastViewer() { const it = list.itemAtIndex(cells.count - 1); if (it) for (let k = 0; k < it.children.length; ++k) { const c = it.children[k]; if (c.objectName === "cardBody") return c.viewer } return null }
    Timer { interval: 12000; running: nb.controller !== null && nb.controller.testEnv("EDIT_FILE") !== ""; onTriggered: { const v = nb.lastViewer(); if (v) v.startEdit() } }
    Timer { interval: 20000; running: nb.controller !== null && nb.controller.testEnv("EDIT_FILE") !== ""; onTriggered: { const v = nb.lastViewer(); if (v) console.log("edit test: saved " + v.save() + " dirty " + v.dirty) } }
    // (Test hook: TESSERA_TEST_TABLE_SQL=<sql>: run on the last card's table at 14 s, saved at 18 s.)
    Timer { interval: 14000; running: nb.controller !== null && nb.controller.testEnv("TABLE_SQL") !== ""; onTriggered: { const v = nb.lastViewer(); if (v && v.runSql) v.runSql(nb.controller.testEnv("TABLE_SQL")) } }
    Timer { interval: 18000; running: nb.controller !== null && nb.controller.testEnv("TABLE_SQL") !== ""; onTriggered: { const v = nb.lastViewer(); if (v && v.saveTo) { v.saveTo(""); console.log("table test: " + v.note + " " + v.error) } } }
    // (Test hook: TESSERA_TEST_NB_SCROLL_TOP=<ms>: to the top then.)
    Timer { interval: Number(nb.controller ? nb.controller.testEnv("NB_SCROLL_TOP") || 0 : 0); running: nb.controller !== null && nb.visible && nb.controller.testEnv("NB_SCROLL_TOP") !== ""; onTriggered: { nb.sticking = false; list.positionViewAtBeginning() } }
    Timer { interval: 3000; running: nb.visible && nb.controller !== null && nb.controller.testEnv("NB_EXPORT") !== ""; onTriggered: nb.writeTo(nb.controller.testEnv("NB_EXPORT")) }

    // ---- colors -----------------------------------------------------------------------
    function ansi(n, d) { const a = themeData.ansi || []; return a[n] || d }
    function paletteColor(n) {
        const a = themeData.ansi || []
        if (n < 16) return a[n] || ["#000000", "#cd3131", "#0dbc79", "#e5e510", "#2472c8", "#bc3fbc", "#11a8cd", "#e5e5e5"][n % 8]
        if (n < 232) {
            const v = (x) => x === 0 ? 0 : 55 + x * 40, i = n - 16
            return Qt.rgba(v(Math.floor(i / 36)) / 255, v(Math.floor(i / 6) % 6) / 255, v(i % 6) / 255, 1).toString()
        }
        const g = (8 + (n - 232) * 10) / 255
        return Qt.rgba(g, g, g, 1).toString()
    }
    // Output lines closer together than the font's own spacing (the
    // terminal's rows are this tight).
    // (Each line one terminal row high, at the terminal's font size: output
    // reads as it did in the terminal.)
    // (A terminal app's card: whole rows, no strip under its last one.)
    function liveFit(h) {
        if (!view || outputRow <= 0) return h
        const pad = 2 * view.padding
        return Math.floor((h - pad) / outputRow) * outputRow + pad + 1
    }
    readonly property real outputRow: view && view.cellHeight > 0 ? view.cellHeight : 0
    readonly property real outputPointSize: view && view.fontPointSize > 0 ? view.fontPointSize : 10
    function tight(html) { return "<div style=\"line-height:" + (outputRow > 0 ? Math.round(outputRow) + "px" : "100%") + "\">" + html + "</div>" }
    function tightText(t) { return tight("<span style=\"white-space:pre-wrap\">" + t.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;") + "</span>") }
    function palette(html) { return html.replace(/var\(--vt-dim\)/g, Theme.textDim).replace(/var\(--vt-palette-(\d+)\)/g, (m, n) => paletteColor(parseInt(n))) }
    function colored(text) { return controller ? tight(palette(controller.ansiHtml(text))) : "" }
    // A long output's last lines only: all of it as rich text took a layout
    // of every line (gigabytes for an ls -R of a big tree). The rest is
    // still the card's: Copy and Save have it.
    readonly property int outTailLines: 500
    function tailColored(text) {
        let at = text.length, n = 0
        while (n < outTailLines && at > 0) { at = text.lastIndexOf("\n", at - 1); if (at < 0) break; n++ }
        if (at <= 0) return colored(text)
        let earlier = 0
        for (let k = text.indexOf("\n"); k >= 0 && k < at; k = text.indexOf("\n", k + 1)) earlier++
        return "<div style='color:" + Theme.textDim + "'>\u22ef " + (earlier + 1).toLocaleString() + " earlier lines not shown (Copy has them all)</div>"
             + colored(text.substring(at + 1))
    }
    function seconds(ms) { ms = Math.max(0, ms); return ms < 1000 ? ms + " ms" : ms < 60000 ? (ms / 1000).toFixed(1) + " s" : Math.floor(ms / 60000) + " m " + Math.round((ms % 60000) / 1000) + " s" }
    function htmlPage(body) {
        const c = (x) => String(x)
        return "<!doctype html><html><head><meta charset='utf-8'><style>"
            + "html,body{margin:0;padding:0}body{background:" + c(Theme.bg) + ";color:" + c(Theme.text) + ";font:13px/1.5 'Noto Sans','Segoe UI',system-ui,sans-serif;padding:4px 2px;overflow-x:auto}"
            + "a{color:" + c(Theme.accent) + "}table{border-collapse:collapse;font-size:12px}th,td{border:1px solid " + c(Theme.divider) + ";padding:3px 8px;text-align:right}"
            + "th{background:" + c(Theme.field) + "}tr:nth-child(even) td{background:" + c(Theme.mix(Theme.bg, Theme.fg, 0.03)) + "}"
            + "code,pre{font-family:'" + fontFamily + "',monospace}pre{background:" + c(Theme.field) + ";padding:8px;border-radius:6px;overflow:auto}"
            + "img,svg{max-width:100%}"
            + "</style></head><body>" + body + "</body></html>"
    }
    readonly property var mimeOrder: ["text/html", "image/svg+xml", "image/png", "image/jpeg", "image/gif", "text/markdown", "text/latex", "application/json", "text/plain"]
    function bestMime(data) {
        for (const m of mimeOrder) if (data[m] !== undefined) return m
        const ks = Object.keys(data)
        return ks.length ? ks[0] : ""
    }
    // Markdown as a page: rich (headings, tables, a proportional font) or as
    // a terminal Markdown viewer draws it (monospace, #s kept in color).
    function markdownCss(asText) {
        const c = (x) => String(x), a = themeData.ansi || []
        const col = (n, d) => c(a[n] || d)
        if (asText) return "body{background:" + c(Theme.bg) + ";color:" + c(Theme.text) + ";font:13px/1.45 '" + fontFamily + "',monospace;margin:8px 10px}"
            + "h1,h2,h3,h4,h5,h6{font-size:1em;font-weight:bold;margin:1em 0 .4em}"
            + "h1{color:" + col(5, "#c678dd") + "}h2{color:" + col(4, "#61afef") + "}h3{color:" + col(6, "#56b6c2") + "}h4,h5,h6{color:" + col(2, "#98c379") + "}"
            + "h1::before{content:'# '}h2::before{content:'## '}h3::before{content:'### '}h4::before{content:'#### '}h5::before{content:'##### '}h6::before{content:'###### '}"
            + "h1{text-decoration:underline}p{margin:.5em 0}"
            + "a{color:" + col(4, "#61afef") + "}strong{color:" + c(Theme.fg) + "}em{color:" + col(3, "#e5c07b") + "}"
            + "code{font:inherit;color:" + col(3, "#e5c07b") + "}"
            + "pre{background:" + c(Theme.field) + ";padding:6px 10px;margin:.5em 0;overflow:auto}pre code{color:" + c(Theme.text) + "}"
            + "ul{list-style:none;padding-left:2ch}ul>li::before{content:'\\2022';color:" + col(4, "#61afef") + ";display:inline-block;width:2ch;margin-left:-2ch}"
            + "ol{padding-left:3ch}li{margin:.1em 0}"
            + "blockquote{margin:.5em 0;padding-left:1ch;color:" + c(Theme.textDim) + ";border-left:2px solid " + col(8, "#5c6370") + "}"
            + "table{border-collapse:collapse}th,td{border:1px solid " + c(Theme.divider) + ";padding:0 1ch}th{color:" + c(Theme.fg) + "}"
            + "img{max-width:100%}hr{border:0;border-top:1px dashed " + c(Theme.divider) + "}"
            + "::-webkit-scrollbar{width:9px;height:9px}::-webkit-scrollbar-thumb{background:" + c(Theme.divider) + ";border-radius:5px}"
        return "body{background:" + c(Theme.bg) + ";color:" + c(Theme.text) + ";font:14px/1.6 'Noto Sans','Segoe UI',system-ui,sans-serif;margin:12px 18px;max-width:900px}"
            + "a{color:" + c(Theme.accent) + "}h1,h2{border-bottom:1px solid " + c(Theme.divider) + ";padding-bottom:.25em}"
            + "h1{font-size:1.8em}h2{font-size:1.4em}h1,h2,h3,h4{margin:1.1em 0 .5em;line-height:1.25}"
            + "body>:first-child{margin-top:0}"
            + "code{font-family:" + fontFamily + ",monospace;font-size:.88em;background:" + c(Theme.field) + ";padding:.15em .35em;border-radius:5px}"
            + "pre{background:" + c(Theme.field) + ";padding:10px 12px;border-radius:7px;overflow:auto}pre code{background:none;padding:0}"
            + "blockquote{margin:0;padding:0 1em;color:" + c(Theme.textDim) + ";border-left:3px solid " + c(Theme.divider) + "}"
            + "table{border-collapse:collapse}th,td{border:1px solid " + c(Theme.divider) + ";padding:5px 10px}th{background:" + c(Theme.field) + "}"
            + "img{max-width:100%}hr{border:0;border-top:1px solid " + c(Theme.divider) + "}"
            + "::-webkit-scrollbar{width:9px;height:9px}::-webkit-scrollbar-thumb{background:" + c(Theme.divider) + ";border-radius:5px}"
    }

    // ---- the strip: running, the kernel, saving -------------------------------------------
    component Tool: Chip {
        base: Theme.panel
        Layout.minimumWidth: implicitWidth
    }
    readonly property bool narrow: width < 900
    readonly property bool tiny: width < 560
    Rectangle {
        id: bar
        width: parent.width
        height: 32
        color: Theme.panel
        z: 2
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.divider }
        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 10
            anchors.rightMargin: 8
            spacing: 6
            clip: true
            Text { topPadding: 0.001;
                visible: !nb.tiny
                text: nb.path !== "" ? nb.fileName + (nb.dirty ? " •" : "") : "Notebook"
                color: Theme.text
                font.pixelSize: 12
                font.weight: Font.DemiBold
                elide: Text.ElideMiddle
                Layout.maximumWidth: nb.narrow ? 120 : 240
                renderType: Text.NativeRendering
                ToolTip.visible: nameHover.hovered
                ToolTip.text: nb.path === "" ? "This pane's notebook: kept with its session. Save it as a .ipynb to keep it as a file." : nb.path
                ToolTip.delay: 400
                HoverHandler { id: nameHover }
            }
            Item { width: 2; visible: !nb.tiny }
            Tool { label: nb.narrow ? "▶▶" : "▶▶ Run All"; tip: "Run every cell, top to bottom (Ctrl+Alt+Enter)"; onClicked: nb.runAll() }
            Tool { label: "■"; tip: "Interrupt (Ctrl+Alt+C)"; onClicked: nb.interrupt() }
            Tool { visible: !nb.viaShell; label: nb.narrow ? "↻" : "↻ Restart"; tip: "Restart the kernel: its variables are lost (Ctrl+Alt+R)"; onClicked: nb.restartKernel() }
            Tool { label: nb.narrow ? "⌫" : "Clear"; tip: "Clear every cell's output (Ctrl+Alt+X)"; onClicked: nb.clearOutputs() }
            Tool {
                id: kernelsTool
                visible: nb.runningKernels.length > 0
                label: (nb.narrow ? "\u2699 " : "Kernels ") + nb.runningKernels.length
                tip: "The kernels running (every notebook's): see, restart or stop them (Ctrl+Alt+K)"
                onClicked: { nb.refreshKernels(); kernelsPop.open() }
            }
            Tool {
                visible: nb.hostJobs.length > 0
                // (A badge while any runs.)
                base: nb.jobsActive > 0 ? Theme.mix(Theme.panel, Theme.accent, 0.3) : Theme.panel
                label: (nb.narrow ? "\u29d7 " : "Background jobs ") + nb.jobsActive + (nb.hostJobs.length > nb.jobsActive ? "/" + nb.hostJobs.length : "")
                tip: "Background jobs (running/all): show them (their cards, live) or the notebook again (Ctrl+Alt+J)"
                onClicked: nb.toggleJobs()
            }
            Rectangle { width: 1; height: 14; color: Theme.divider }
            Tool { label: nb.narrow ? "+" : "+ Code"; tip: "Add a code cell below (Ctrl+Alt+B)"; onClicked: nb.insertCell(nb.current + 1, "code") }
            Tool { label: nb.narrow ? "+M↓" : "+ Markdown"; tip: "Add a Markdown cell below (Ctrl+Alt+M)"; onClicked: nb.insertCell(nb.current + 1, "markdown") }
            Item { Layout.fillWidth: true }
            // The kernel: which, and how it's doing.
            Rectangle {
                width: 8; height: 8; radius: 4
                color: nb.viaShell || nb.kernelState === "idle" ? nb.ansi(2, "#98c379")
                     : nb.kernelState === "busy" ? nb.ansi(3, "#e5c07b")
                     : nb.kernelState === "starting" ? Theme.accent
                     : nb.kernelState === "dead" ? nb.ansi(1, "#e06c75") : Theme.textDim
                SequentialAnimation on opacity {
                    running: nb.kernelState === "starting" || nb.kernelState === "busy"
                    loops: Animation.Infinite
                    NumberAnimation { to: 0.3; duration: 500 }
                    NumberAnimation { to: 1; duration: 500 }
                    onRunningChanged: if (!running) parent.opacity = 1
                }
                ToolTip.visible: dotHover.hovered
                ToolTip.text: nb.viaShell ? "ready" : nb.kernelState === "" ? "not started (starts with the first run)" : nb.kernelState
                HoverHandler { id: dotHover }
            }
            SlimCombo {
                id: kernelBox
                implicitWidth: nb.narrow ? 140 : 190
                Layout.minimumWidth: 90
                Layout.preferredWidth: implicitWidth
                model: nb.kernels.length ? nb.kernels.map(k => k.display) : ["No kernels found"]
                currentIndex: Math.max(0, nb.kernels.findIndex(k => k.name === nb.kernelName))
                onActivated: (i) => { if (nb.kernels[i]) nb.changeKernel(nb.kernels[i].name); Qt.callLater(nb.focusInputRequested) }
                onPressedChanged: if (pressed) nb.listKernels()
                ToolTip.visible: hovered && !popup.visible
                ToolTip.delay: 500
                ToolTip.text: (clipped ? displayText + "\n" : "") + "What runs the code cells: this pane's shell, or a Jupyter kernel (Ctrl+Alt+P)"
            }
            Tool {
                visible: nb.guideLang !== ""
                label: nb.narrow ? "?" : "Guide"
                tip: (nb.guideLang === "bensh" || nb.guideLang === "tessh") ? "The bensh guide, in a tab: every feature, with examples (F1)"
                    : "The " + ((Window.window && Window.window.guides ? Window.window.guides[nb.guideLang] : "") || nb.guideLang) + ", in a tab: the language's own documentation (F1)"
                onClicked: nb.openGuide()
            }
            // (Saving, one menu: the notebook as a .ipynb, or as Jupytext.)
            Tool {
                id: saveTool
                label: (nb.path === "" ? "Save" : nb.dirty ? "Save" : "Saved") + " \u25be"
                tip: "Save the notebook: as a Jupyter notebook (.ipynb), or export it as Jupytext (Ctrl+S saves)"
                onClicked: saveMenu.popup(saveTool, 0, saveTool.height + 2)
            }
            SlimMenu {
                id: saveMenu
                SlimMenuItem { text: nb.path === "" ? "Save as Jupyter notebook (.ipynb)…\tCtrl+S" : "Save " + nb.fileName + "\tCtrl+S"; onTriggered: nb.save() }
                SlimMenuItem { text: "Save as Jupyter notebook (.ipynb)…"; visible: nb.path !== ""; height: visible ? implicitHeight : 0; onTriggered: saveDialog.open() }
                SlimMenuItem { text: "Export as Jupytext (." + nb.jupytextLang[0] + " script or .md)…"; onTriggered: exportDialog.open() }
            }
        }
    }
    // Starting, failing: said under the strip.
    Rectangle {
        id: banner
        anchors.top: bar.bottom
        width: parent.width
        // (Not `visible ?`: that's false in a tab in the background too, and
        // the notebook mustn't change height there.)
        readonly property bool wanted: bannerText.text !== ""
        visible: wanted
        height: wanted ? bannerText.implicitHeight + 14 : 0
        z: 2
        color: nb.kernelState === "dead" || nb.loadError !== "" || nb.saveError !== "" ? Theme.mix(Theme.panel, nb.ansi(1, "#e06c75"), 0.18) : Theme.mix(Theme.panel, Theme.accent, 0.12)
        Text { topPadding: 0.001;
            id: bannerText
            x: 12
            width: parent.width - 24 - (bannerActions.visible ? bannerActions.width + 8 : 0)
            anchors.verticalCenter: parent.verticalCenter
            // (All of it, however long: errors are never cut short.)
            wrapMode: Text.Wrap
            color: Theme.text
            font.pixelSize: 12
            text: nb.loadError !== "" ? "Couldn't read " + nb.fileName + ": " + nb.loadError
                : nb.saveError !== "" ? "Couldn't save: " + nb.saveError
                : nb.shellKernel ? ""
                : nb.kernelState === "dead" ? (nb.kernelMessage || "The kernel stopped.")
                : nb.kernelState === "starting" ? (nb.kernelName === "tessera-nix-python"
                      ? "Starting Python from Nix… the first time, Nix fetches it (a minute or two)."
                      : nb.kernelMessage || "Starting the kernel…")
                : nb.kernels.length <= 1 && nb.kernelName === "" ? "No Jupyter kernel found. Install one (pip install ipykernel), or pick This pane's shell."
                : ""
        }
        Row {
            id: bannerActions
            visible: nb.kernelState === "dead"
            anchors.right: parent.right
            anchors.rightMargin: 10
            anchors.verticalCenter: parent.verticalCenter
            spacing: 6
            Chip { base: banner.color; label: "Install Nix…"; visible: nb.kernelMessage.indexOf("needs Nix") >= 0; onClicked: Window.window.nixHelp(nb.kernelName, nb.sshHost) }
            Chip { base: banner.color; label: "Restart"; onClicked: nb.restartKernel() }
        }
    }

    // ---- the cards -----------------------------------------------------------------------
    Rectangle {
        id: nbBg
        anchors.fill: parent
        color: Theme.bg
        z: -1
        TapHandler {
            onTapped: (eventPoint) => {
                const p = list.mapFromItem(nbBg, eventPoint.position.x, eventPoint.position.y)
                if (p.y < 0 || p.y > list.height) return
                const cp = list.contentItem.mapFromItem(nbBg, eventPoint.position.x, eventPoint.position.y)
                if (list.itemAt(cp.x, cp.y) !== null) return
                if (emptyActions.visible && emptyActions.contains(emptyActions.mapFromItem(nbBg, eventPoint.position.x, eventPoint.position.y))) return
                if (list.footerItem && list.footerItem.visible && list.footerItem.contains(list.footerItem.mapFromItem(nbBg, eventPoint.position.x, eventPoint.position.y))) return
                if (listBar.visible && listBar.contains(listBar.mapFromItem(nbBg, eventPoint.position.x, eventPoint.position.y))) return
                nb.clearPicks()
                nb.focusInputRequested()
            }
        }
    }
    property bool dPending: false
    Timer { id: dTimer; interval: 700; onTriggered: nb.dPending = false }
    // (Over the list, clipped to it: where the live terminal goes; it follows
    // its card as the list scrolls.)
    Item {
        id: liveClip
        z: 50
        anchors.fill: list
        clip: true
        visible: nb.liveSlot !== null
        Item { id: liveHost; visible: false }
    }
    Connections { target: list; function onContentYChanged() { if (nb.liveWanted) nb.placeLive() } }
    // (An expanded card stays where it fills the list as the others change.)
    Connections {
        target: list
        enabled: nb.expandedId !== ""
        function onContentHeightChanged() { const i = nb.indexOf(nb.expandedId); if (i >= 0) Qt.callLater(() => list.positionViewAtIndex(i, ListView.Beginning)) }
    }
    // The jobs view's head: what's there, other notebooks' jobs, the way back.
    Rectangle {
        id: jobsHead
        anchors.top: banner.bottom
        width: parent.width
        visible: nb.jobsView
        height: visible ? jobsCol.implicitHeight + 14 : 0
        z: 2
        color: Theme.mix(Theme.panel, Theme.accent, 0.12)
        ColumnLayout {
            id: jobsCol
            x: 12
            y: 7
            width: parent.width - 24
            spacing: 4
            RowLayout {
                Layout.fillWidth: true
                spacing: 6
                Text {
                    text: "Background jobs" + (nb.sshHost !== "" ? " on " + nb.sshHost : "") + " \u00b7 " + nb.jobsActive + " running"
                        + (nb.hostJobs.length > nb.jobsActive ? ", " + (nb.hostJobs.length - nb.jobsActive) + " done" : "")
                    color: Theme.text; font.pixelSize: 12; font.weight: Font.DemiBold; topPadding: 0.001; Layout.fillWidth: true
                }
                Chip { base: jobsHead.color; label: "Clear finished"; visible: nb.hostJobs.some(j => !j.running)
                       tip: "Take the finished jobs off the list (their cards go back to the notebook)"
                       onClicked: { for (const j of nb.hostJobs) if (!j.running) nb.controller.jobCall("", nb.sshHost, "job.forget", JSON.stringify({ id: j.id })); Qt.callLater(nb.refreshJobs) } }
                Chip { base: jobsHead.color; label: nb.jobsOnly ? "\u2190 Terminal" : "\u2190 Notebook"; tip: (nb.jobsOnly ? "Back to the terminal" : "Back to the notebook") + " (Ctrl+Alt+J)"; onClicked: nb.setJobsView(false) }
            }
            Text {
                visible: nb.hostJobs.length === 0
                text: "None. End a shell or bensh line with & (or \u22ef \u2192 Run in the background), or move a running card there (Ctrl+Alt+Z)."
                color: Theme.textDim; font.pixelSize: 12; wrapMode: Text.Wrap; Layout.fillWidth: true; topPadding: 0.001
            }
            Repeater {
                model: nb.jobsView ? nb.otherJobs.slice(0, 8) : []
                delegate: RowLayout {
                    required property var modelData
                    Layout.fillWidth: true
                    spacing: 6
                    Text {
                        text: modelData.running ? "\u25cf" : modelData.status === 0 ? "\u2713" : "\u2718"
                        color: modelData.running ? Theme.accent : modelData.status === 0 ? nb.ansi(2, "#98c379") : nb.ansi(1, "#e06c75")
                        font.pixelSize: 12; font.weight: Font.Bold; topPadding: 0.001
                    }
                    Text {
                        text: modelData.command
                        color: Theme.text; font.family: nb.fontFamily; font.pixelSize: 12; topPadding: 0.001
                        elide: Text.ElideRight; Layout.fillWidth: true
                    }
                    Text {
                        text: "another notebook \u00b7 pid " + modelData.pid + " \u00b7 " + (modelData.running ? nb.ago(nb.jobsNow - modelData.started) : "exit " + modelData.status)
                        color: Theme.textDim; font.pixelSize: 11; topPadding: 0.001
                    }
                    Chip { base: jobsHead.color; label: "\u24d8"; tip: "What it ran with"
                           onClicked: Async.call(nb.controller, k => nb.controller.jobCall(k, nb.sshHost, "job.output", JSON.stringify({ id: modelData.id, from: 1e15, exec: true })), json => {
                               let r = {}
                               try { r = JSON.parse(json) } catch (e) {}
                               if (!r.exec) return
                               execPop.records = [r.exec]; execPop.sel = 0; execPop.note = ""; execPop.open()
                           }) }
                    Chip { base: jobsHead.color; label: "\u25a0 Stop"; visible: modelData.running; onClicked: { nb.controller.jobCall("", nb.sshHost, "job.stop", JSON.stringify({ id: modelData.id })); Qt.callLater(nb.refreshJobs) } }
                }
            }
        }
    }
    // Picked cards: how many, and what to do with them.
    Rectangle {
        id: pickBar
        anchors.top: jobsHead.bottom
        width: parent.width
        visible: nb.pickedCount > 0 && !nb.jobsView
        height: visible ? 34 : 0
        z: 2
        color: Theme.mix(Theme.panel, Theme.accent, 0.12)
        RowLayout {
            x: 12; width: parent.width - 24
            anchors.verticalCenter: parent.verticalCenter
            spacing: 6
            Text { text: nb.pickedCount + (nb.pickedCount === 1 ? " card" : " cards") + " picked"; color: Theme.text; font.pixelSize: 12; font.weight: Font.DemiBold; topPadding: 0.001; Layout.fillWidth: true }
            Chip { base: pickBar.color; label: "\u2191 Up"; tip: "Move them up a card (Alt+Up)"; onClicked: nb.moveTargets(-1) }
            Chip { base: pickBar.color; label: "\u2193 Down"; tip: "Move them down a card (Alt+Down)"; onClicked: nb.moveTargets(1) }
            Chip { base: pickBar.color; label: "\u2912 Top"; tip: "Move them to the top"; onClicked: nb.moveCells(nb.targets(), 0) }
            Chip { base: pickBar.color; label: "\u2913 Bottom"; tip: "Move them to the end"; onClicked: nb.moveCells(nb.targets(), cells.count) }
            Chip { base: pickBar.color; label: "\u2715 Delete"; tip: "Delete them (Delete; Z brings them back)"; onClicked: nb.deleteCells(nb.targets()) }
            Chip { base: pickBar.color; label: "All"; tip: "Pick every card (Ctrl+A)"; onClicked: nb.pickAll() }
            Chip { base: pickBar.color; label: "None"; tip: "Unpick them all"; onClicked: nb.clearPicks() }
            Chip { id: pickMore; base: pickBar.color; label: "\u22ef"; tip: "Everything for the picked cards (right-click a picked card too)"; onClicked: pickMenu.popup(pickMore, 0, pickMore.height + 2) }
        }
    }
    // What can be done to the picked cards together: a right-click on one of
    // them, or the bar's ⋯.
    function pickedCells() { return targets().map(i => cells.get(i)).filter(c => c) }
    function copyPicked(what) {
        const parts = []
        for (const i of targets()) {
            const c = cells.get(i)
            if (what === "code") parts.push(c.source)
            else if (what === "output") parts.push(outputText(i))
            else parts.push((c.type === "markdown" ? "" : "$ ") + c.source + (c.type === "markdown" ? "" : "\n" + outputText(i)))
        }
        copyText(parts.join("\n\n"))
    }
    function setPickedOutputHidden(h) { for (const i of targets()) cells.setProperty(i, "hideOutput", h); touch() }
    function runPicked() { for (const i of targets()) if (cells.get(i).type === "code" && cells.get(i).viewPath === "" && !cells.get(i).running) run(i) }
    SlimMenu {
        id: pickMenu
        SlimMenuItem { text: nb.pickedCount + (nb.pickedCount === 1 ? " card picked" : " cards picked"); enabled: false }
        SlimMenuItem { text: "Run them, in order"; enabled: nb.pickedCells().some(c => c.type === "code" && c.viewPath === "" && !c.running); onTriggered: nb.runPicked() }
        SlimMenuItem { text: "Copy their commands"; onTriggered: nb.copyPicked("code") }
        SlimMenuItem { text: "Copy their output"; onTriggered: nb.copyPicked("output") }
        SlimMenuItem { text: "Copy commands and output"; onTriggered: nb.copyPicked("both") }
        SlimMenuItem { text: "Hide their output"; onTriggered: nb.setPickedOutputHidden(true) }
        SlimMenuItem { text: "Show their output"; onTriggered: nb.setPickedOutputHidden(false) }
        SlimMenuItem { text: "Move up\tAlt+Up"; onTriggered: nb.moveTargets(-1) }
        SlimMenuItem { text: "Move down\tAlt+Down"; onTriggered: nb.moveTargets(1) }
        SlimMenuItem { text: "Move to the top"; onTriggered: nb.moveCells(nb.targets(), 0) }
        SlimMenuItem { text: "Move to the end"; onTriggered: nb.moveCells(nb.targets(), cells.count) }
        SlimMenuItem { text: "Pick all\tCtrl+A"; onTriggered: nb.pickAll() }
        SlimMenuItem { text: "Unpick all"; onTriggered: nb.clearPicks() }
        SlimMenuItem { text: "Delete them\tDelete"; onTriggered: nb.deleteCells(nb.targets()) }
    }
    // (Dragged near the top or bottom: the list scrolls.)
    Timer {
        id: dragScroll
        property real dir: 0
        interval: 30; repeat: true; running: nb.dragCid !== "" && dir !== 0
        onTriggered: { list.contentY = Math.max(list.originY - list.topMargin, Math.min(list.contentY + dir * 14, list.originY + list.contentHeight + list.bottomMargin - list.height)); nb.dragStep() }
    }
    ListView {
        id: list
        anchors.top: pickBar.bottom
        anchors.bottom: parent.bottom
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.leftMargin: 10
        anchors.rightMargin: 10
        // (A pane's notebook fills up from the bottom, by the input editor,
        // like a terminal; a document starts at the top.)
        topMargin: nb.expandedId !== "" ? 4 : nb.path === "" ? Math.max(10, height - (contentHeight - nb.unseenRoom) - bottomMargin) : 10
        bottomMargin: nb.expandedId !== "" ? 4 : 10
        spacing: 12
        model: cells
        // (A card dragged past another slides it out of the way.)
        move: Transition { NumberAnimation { property: "y"; duration: 120; easing.type: Easing.OutQuad } }
        moveDisplaced: Transition { NumberAnimation { property: "y"; duration: 120; easing.type: Easing.OutQuad } }
        clip: true
        focus: true
        onActiveFocusChanged: if (activeFocus && cells.count === 0 && nb.visible && !nb.jobsView) Qt.callLater(nb.focusInputRequested)
        cacheBuffer: 400
        interactive: false   // (a drag selects text; the wheel, touchpad and bar scroll)
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { id: listBar; visible: nb.expandedId === ""; onPressedChanged: if (pressed) nb.sticking = false }
        // (A wheel or touchpad scroll up lets go of the end; cards laying out don't.)
        MomentumWheel { id: listWheel; flick: list; enabled: nb.expandedId === "" }
        Connections { target: listWheel; function onWheel(w) { if (w.angleDelta.y > 0 || w.pixelDelta.y > 0) nb.sticking = false } }
        property real lastY: 0
        property real lastH: 0
        onContentHeightChanged: if (nb.sticking) { nb.pin(); Qt.callLater(nb.pin) }
        onHeightChanged: if (nb.sticking) { nb.pin(); Qt.callLater(nb.pin) }
        onContentYChanged: {
            // (Scrolled up by hand lets go; cards being laid out don't.)
            lastH = contentHeight
            if (nb.visible && height > 0) nb.wasAtEnd = atYEnd || nb.sticking
            lastY = contentY
        }
        Keys.onPressed: (e) => {
            const i = nb.current
            const plain = !(e.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier))
            const enter = e.key === Qt.Key_Return || e.key === Qt.Key_Enter
            if (enter && (e.modifiers & Qt.ShiftModifier)) { nb.run(i); nb.focusCell(nb.step(i, 1), false); e.accepted = true }
            else if (enter && (e.modifiers & Qt.ControlModifier)) { nb.run(i); e.accepted = true }
            else if (enter) { nb.focusCell(i, true); e.accepted = true }
            // (Alt+Up/Down moves the card, or the picked ones; Shift+Up/Down picks
            // as it goes; Ctrl+A picks them all.)
            else if ((e.key === Qt.Key_Up || e.key === Qt.Key_Down) && (e.modifiers & Qt.AltModifier) && !(e.modifiers & Qt.ControlModifier)) { nb.moveTargets(e.key === Qt.Key_Up ? -1 : 1); e.accepted = true }
            else if ((e.key === Qt.Key_Up || e.key === Qt.Key_Down) && (e.modifiers & Qt.ShiftModifier) && plain) {
                const j = nb.step(i, e.key === Qt.Key_Up ? -1 : 1)
                if (nb.pickedCount === 0) nb.pickToggle(i)
                nb.pickRange(j); nb.focusCell(j, false); e.accepted = true
            }
            else if (e.key === Qt.Key_A && (e.modifiers & Qt.ControlModifier)) { nb.pickAll(); e.accepted = true }
            else if ((e.key === Qt.Key_Up || e.key === Qt.Key_K) && plain) { nb.focusCell(nb.step(i, -1), false); e.accepted = true }
            else if ((e.key === Qt.Key_Down || e.key === Qt.Key_J) && plain) { nb.focusCell(nb.step(i, 1), false); e.accepted = true }
            else if (e.key === Qt.Key_A && plain) { nb.insertCell(i, "code"); e.accepted = true }
            else if (e.key === Qt.Key_B && plain) { nb.insertCell(i + 1, "code"); e.accepted = true }
            else if (e.key === Qt.Key_M && plain) { nb.setType(i, "markdown"); e.accepted = true }
            else if (e.key === Qt.Key_Y && plain) { nb.setType(i, "code"); e.accepted = true }
            else if (e.key === Qt.Key_Z && plain) { nb.undoDelete(); e.accepted = true }
            else if (e.key === Qt.Key_O && plain && cells.get(i)) { cells.setProperty(i, "hideOutput", !cells.get(i).hideOutput); nb.touch(); e.accepted = true }
            else if (e.key === Qt.Key_D && plain) {
                if (nb.dPending) { nb.dPending = false; nb.deleteCells(nb.targets()) } else { nb.dPending = true; dTimer.restart() }
                e.accepted = true
            } else if (e.key === Qt.Key_Delete && plain) { nb.deleteCells(nb.targets()); e.accepted = true }
        }

        delegate: Rectangle {
            id: cell
            required property int index
            required property string cid
            required property string type
            required property string source
            required property int tid
            required property bool mine
            required property string outputs
            required property int count
            required property bool running
            // (Running for a moment: before that a quick run's card stays as
            // it'll end up, not flashing Signal and bg on and off.)
            property bool slowRun: false
            onRunningChanged: { slowRun = false; if (running) slowTimer.restart(); else { slowTimer.stop(); checkReady() } }
            // (Sent just now: unseen until it's done and drawn; see hideUntilReady.)
            opacity: nb.unseenCid === cid ? 0 : 1
            onHeightChanged: if (nb.unseenCid === cid) nb.unseenRoom = height + list.spacing
            Component.onCompleted: {
                if (running) slowTimer.restart()
                if (nb.unseenCid === cid) nb.unseenRoom = height + list.spacing
            }
            readonly property var bodyItem: loader.item
            function checkReady() {
                if (nb.unseenCid !== cid || running) return
                if (kind === "files" && !(loader.item && loader.item.listed)) return
                if (viewPath !== "" && !(loader.item && (loader.item.lines > 0 || loader.item.counted || loader.item.mdText))) return
                nb.reveal(cid)
            }
            Connections {
                target: loader.item; ignoreUnknownSignals: true
                function onListedChanged() { cell.checkReady() }
                function onLinesChanged() { cell.checkReady() }
                function onCountedChanged() { cell.checkReady() }
                function onMdTextChanged() { cell.checkReady() }
            }
            Timer { id: slowTimer; interval: 400; onTriggered: cell.slowRun = cell.running }
            required property bool failed
            required property double started
            required property double ended
            required property string cwd
            required property int status
            required property string tkind
            required property bool editing
            required property bool hideOutput
            required property string lang
            required property string ranIn     // what ran it, as it was then (a shell's name, a kernel's)
            required property string viewPath  // a file card: the file it shows
            required property string viewLang  // and the language picked for it ("": by its name, "-": none)
            required property string execs     // what its programs ran with: [{command, line, argv, cwd, user, env}]
            required property int job          // a background job running it (tesserad's id), or 0
            required property bool jobTty      // it's a command moved to the background with its terminal
            required property bool bgHidden    // its job is in the background: it's in the Jobs list, not here
            readonly property var ask: nb.asking[cid] || null
            readonly property var langKernel: lang !== "" ? nb.langKernels[lang] || null : null
            readonly property bool selected: nb.current === index
            readonly property bool picked: nb.isPicked(cid)
            readonly property bool code: type !== "markdown"
            readonly property bool fromTerm: tid > 0
            readonly property var outs: { try { return JSON.parse(outputs) } catch (e) { return [] } }
            // (A tessh cell that's an ls or cd: Tessera's own folder view, as a shell cell's.)
            readonly property string kind: fromTerm ? nb.shownKind(cid, tkind, source) : nb.tesshFiles(cid, lang, source) ? "files" : ""
            // (A terminal app running in it counts: it needs the card's room.)
            readonly property bool hasOutput: code && (fromTerm || outs.length > 0 || viewPath !== "" || kind === "files" || (nb.liveWanted && index === nb.liveIndex))
            readonly property bool expanded: nb.expandedId === cid
            readonly property bool plainMd: !code && !editing
            width: list.width - 12
            // (Its own say, not `visible`, which a tab in the background turns
            // off too: its cards mustn't fold to nothing there, or every one is
            // laid out again and the list rebuilt when the tab comes back.
            // One card expanded fills the list, held there; the others stay as
            // they are, out of sight: folding them all to nothing brought every
            // card into the list at once, and Expand took a second.)
            readonly property bool wanted: nb.jobsView ? job > 0 : !(job > 0 && bgHidden)
            visible: wanted
            height: !wanted ? 0 : (plainMd ? mdBody.height + 8 : header.height + (editing ? editorBox.height + 8 : 0)
                     + (hasOutput ? (hideOutput ? 22 : body.height + (body.live ? 14 : 12)) : 4) + (ask ? askBox.height + 6 : 0))
            radius: 8
            // (A background job's card: a faint tint of the theme's blue, told
            // apart from the rest at a glance.)
            color: picked ? Theme.mix(Theme.bg, Theme.accent, 0.12) : plainMd ? "transparent"
                 : cell.job > 0 ? Theme.mix(Theme.mix(Theme.bg, Theme.fg, 0.035), nb.ansi(4, "#61afef"), 0.06)
                 : Theme.mix(Theme.bg, Theme.fg, 0.035)
            readonly property bool dragged: nb.dragCid !== "" && (nb.dragCid === cid || (picked && nb.isPicked(nb.dragCid)))
            z: dragged ? 3 : 0
            scale: dragged ? 1.01 : 1
            border.width: picked ? 2 : 1
            border.color: picked ? Theme.accent : selected && list.activeFocus ? Theme.mix(Theme.divider, Theme.accent, 0.55)
                        : plainMd ? (cellHover.hovered || selected ? Theme.divider : "transparent") : Theme.divider
            function focusEditor() { if (editorLoader.item) editorLoader.item.focusIn() }
            function gripPos() { return moveGrip.mapToItem(null, moveGrip.width / 2, moveGrip.height / 2) }
            HoverHandler { id: cellHover }
            // (Ctrl+click picks or unpicks a card, Shift+click a range; a plain
            // click unpicks them all.)
            TapHandler { acceptedModifiers: Qt.NoModifier; onTapped: { nb.clearPicks(); nb.current = cell.index; if (!(editorLoader.item && editorLoader.item.hasFocus)) list.forceActiveFocus() } }
            TapHandler { acceptedModifiers: Qt.ControlModifier; onTapped: { nb.pickToggle(cell.index); list.forceActiveFocus() } }
            // (Right-click: the picked cards' menu on one of them; on any other
            // card, its own ⋯ menu.)
            TapHandler {
                acceptedButtons: Qt.RightButton
                onTapped: (pt) => {
                    // (On the header only: the output's own right-click is its
                    // own: a folder's files, the terminal, a viewer.)
                    if (!cell.plainMd && pt.position.y > header.y + header.height) return
                    if (cell.picked && nb.pickedCount > 1) pickMenu.popup()
                    else { nb.clearPicks(); nb.current = cell.index; moreMenu.popup() }
                }
            }
            TapHandler { acceptedModifiers: Qt.ShiftModifier; onTapped: { if (nb.pickedCount === 0) nb.pickToggle(nb.current); nb.pickRange(cell.index); list.forceActiveFocus() } }

            // ---- header: status, the code, folder, time, view ----
            RowLayout {
                id: header
                visible: !cell.plainMd
                x: 10
                width: parent.width - 20
                // (Taller when a path in it needs two lines: paths are shown whole.)
                height: Math.max(26, implicitHeight + 6)
                spacing: 6
                // Drag to move the card (the picked ones with it, if it's picked).
                Text {
                    id: moveGrip
                    topPadding: 0.001
                    text: "\u283f"
                    color: gripDragC.active || gripHoverC.hovered ? Theme.accent : Theme.textDim
                    opacity: cellHover.hovered || gripDragC.active ? 1 : 0.35
                    font.pixelSize: 14
                    Layout.minimumWidth: 10
                    HoverHandler { id: gripHoverC; cursorShape: gripDragC.active ? Qt.ClosedHandCursor : Qt.OpenHandCursor }
                    ToolTip.visible: gripHoverC.hovered && !gripDragC.active
                    ToolTip.delay: 600
                    ToolTip.text: "Drag to move the card" + (nb.pickedCount > 0 ? " (the picked ones go together)" : "")
                    DragHandler {
                        id: gripDragC
                        target: null
                        cursorShape: Qt.ClosedHandCursor
                        onActiveChanged: {
                            if (active) {
                                nb.dragCid = cell.cid; nb.current = cell.index; nb.sticking = false
                                // (Picked cards travel together: gathered by this one first.)
                                if (cell.picked && nb.pickedCount > 1) nb.moveCells(nb.targets(), nb.targets()[0], true)
                                return
                            }
                            nb.dragCid = ""; dragScroll.dir = 0
                            nb.touch()
                        }
                        onCentroidChanged: if (active) { nb.dragScene = centroid.scenePosition; nb.dragStep() }
                    }
                }
                // Status; a click runs it (or stops it). (The spinner turns on its
                // own, so the mark after it is never left at an angle.)
                Text { topPadding: 0.001;
                    text: cell.viewPath !== "" ? "\u2261" : cell.running ? "" : cell.ended > 0 || cell.fromTerm ? (cell.failed ? "✘" : "✓") : cell.code ? "▶" : "M↓"
                    color: cell.running ? Theme.accent : cell.ended > 0 || cell.fromTerm ? (cell.failed ? nb.ansi(1, "#e06c75") : nb.ansi(2, "#98c379"))
                         : statusHover.hovered ? Theme.accent : Theme.textDim
                    font.pixelSize: 13
                    font.weight: Font.Bold
                    Layout.minimumWidth: 14
                    horizontalAlignment: Text.AlignHCenter
                    Text {
                        anchors.centerIn: parent
                        visible: cell.running
                        text: "◌"
                        color: Theme.accent
                        font.pixelSize: 13
                        font.weight: Font.Bold
                        RotationAnimation on rotation { running: cell.running; from: 0; to: 360; duration: 1200; loops: Animation.Infinite }
                    }
                    HoverHandler { id: statusHover; cursorShape: Qt.PointingHandCursor; onHoveredChanged: if (hovered && cell.failed) nb.askExit(cells.get(cell.index), cell.index) }
                    TapHandler { onTapped: { nb.current = cell.index; cell.running ? (cell.job > 0 ? nb.stopJob(cell.index) : nb.interrupt()) : nb.run(cell.index) } }
                    ToolTip.visible: statusHover.hovered
                    ToolTip.delay: 400
                    // (Done: its exit status, and what it means for the command.)
                    ToolTip.text: cell.viewPath !== "" ? "A file: click to read it again"
                        : cell.running ? "Interrupt"
                        : (cell.ended > 0 || cell.fromTerm) && cell.code ? nb.exitTip(cell) + "\nClick to run it again"
                        : cell.code ? "Run (Ctrl+Enter)" : "Show it (Ctrl+Enter)"
                }
                // (What runs it: the shell, a language's kernel (and it coming
                // up), the notebook's kernel.)
                Text { topPadding: 0.001;
                    visible: cell.code && text !== ""
                    text: nb.ranBy(cell) + (cell.running && cell.langKernel && cell.langKernel.state === "starting" ? " \u00b7 " + (cell.langKernel.message || ("starting " + (cell.langKernel.display || "its kernel") + "\u2026")) : "")
                    color: nb.ansi(5, "#c678dd")
                    font.pixelSize: 10
                    font.weight: Font.DemiBold
                    elide: Text.ElideRight
                    Layout.maximumWidth: 360
                }
                Text { topPadding: 0.001;
                    visible: cell.count >= 0 && cell.code
                    text: "[" + cell.count + "]"
                    color: Theme.textDim
                    font.family: nb.fontFamily
                    font.pixelSize: 10
                }
                Text { topPadding: 0.001;
                    id: srcText
                    Layout.fillWidth: true
                    // (A file card: its whole path, wrapped if need be, never cut short.)
                    // (Another host's: its name as typed, not URL-encoded.)
                    // (A command or code: its first line, cut short at the edge;
                    // the whole of it in the tooltip, and in ⓘ Details.)
                    readonly property string whole: cell.source.replace(/^\s*\n|\s+$/g, "")
                    readonly property bool more: whole.indexOf("\n") >= 0
                    // (Code: colored as the editor colors it.)
                    readonly property bool colored: cell.viewPath === "" && !cell.editing && cell.code && whole !== ""
                    readonly property string codeLang: cell.lang !== "" ? cell.lang : nb.codeLang
                    textFormat: colored ? Text.StyledText : Text.PlainText
                    text: cell.viewPath !== "" ? cell.viewPath.replace(/^ssh:\/\/([^\/]*)/, (m, h) => { try { return "ssh://" + decodeURIComponent(h) } catch (e) { return m } })
                        : cell.editing ? (cell.code ? "" : "Markdown")
                        : colored ? nb.coloredCode(whole, codeLang, more ? whole.indexOf("\n") : -1, false) + (more ? "&nbsp;&nbsp;\u2026" : "")
                        : whole !== "" ? whole.split("\n")[0] + (more ? "  \u2026" : "") : "(empty)"
                    maximumLineCount: cell.viewPath !== "" ? 6 : 1
                    wrapMode: cell.viewPath !== "" ? Text.WrapAnywhere : Text.NoWrap
                    elide: cell.viewPath !== "" ? Text.ElideNone : Text.ElideRight
                    ToolTip.visible: srcHover.hovered && cell.viewPath === "" && !cell.editing && (truncated || more)
                    ToolTip.delay: 500
                    ToolTip.text: colored ? "<tt>" + nb.coloredCode(whole, codeLang, -1, true) + "</tt>" : whole
                    color: cell.editing ? Theme.textDim : Theme.text
                    font.family: nb.fontFamily
                    font.pointSize: 9
                    font.weight: Font.DemiBold
                    font.underline: srcHover.hovered && !cell.editing
                    renderType: Text.NativeRendering
                    HoverHandler { id: srcHover; cursorShape: Qt.IBeamCursor }
                    TapHandler { onTapped: if (cell.viewPath === "") nb.focusCell(cell.index, true) }
                }
                // (The folder it ran in, whole: wrapped when there's no room on
                // one line. A file card's path has its folder already.)
                Text { topPadding: 0.001; visible: cell.cwd !== "" && cell.viewPath === ""; text: cell.cwd; color: Theme.textDim; font.pixelSize: 10
                       wrapMode: Text.WrapAnywhere; Layout.maximumWidth: Math.max(120, header.width * 0.4) }
                Text { topPadding: 0.001;
                    visible: cell.started > 1
                    text: (cell.ended > 0 ? nb.seconds(cell.ended - cell.started) + "  ·  " : "") + Qt.formatTime(new Date(cell.started), "hh:mm")
                          + (cell.ended > 0 && (cell.fromTerm || cell.failed) && cell.status > 0 ? "  ·  exit " + cell.status : "")
                    color: Theme.textDim
                    font.pixelSize: 10
                }
                // (A file card, editing: save, save as, read again, done; ● unsaved.)
                readonly property var fileView: cell.viewPath !== "" && loader.item && loader.item.editing !== undefined ? loader.item : null
                // (Edit; while editing, Save (written, back to viewing) and
                // Discard (the changes dropped, back to viewing). Ctrl+S saves and
                // stays. The keys button comes next.)
                Chip {
                    visible: header.fileView !== null && !header.fileView.editing && !header.fileView.inTerm
                    base: cell.color
                    Layout.minimumWidth: implicitWidth
                    label: "✎ Edit"
                    tip: "Edit the file (in a terminal editor: ⋯)"
                    onClicked: header.fileView.startEdit()
                }
                // (The file open in a terminal editor in the card: quit it there, or here.)
                Chip {
                    visible: header.fileView !== null && header.fileView.inTerm
                    base: cell.color
                    Layout.minimumWidth: implicitWidth
                    label: "✕ Close the editor"
                    tip: "Close the terminal editor (anything it hasn't saved is lost)"
                    onClicked: header.fileView.closeTerminal()
                }
                Chip {
                    visible: header.fileView !== null && header.fileView.editing
                    base: cell.color
                    Layout.minimumWidth: implicitWidth
                    label: "✓ Save"
                    tip: "Save the file and go back to viewing (Ctrl+S saves and stays)"
                    onClicked: { const v = header.fileView; if (v.save()) v.stopEdit() }
                }
                Chip {
                    visible: header.fileView !== null && header.fileView.editing
                    base: cell.color
                    Layout.minimumWidth: implicitWidth
                    label: "✕ Discard"
                    tip: header.fileView && header.fileView.dirty ? "Drop the changes and go back to viewing" : "Back to viewing"
                    onClicked: header.fileView.stopEdit()
                }
                // (Editing: the keys it edits with, in sight (vi's mode too), ●
                // when there are changes; a click picks other keys. Saving and
                // the rest are in the ⋯ menu.)
                Chip {
                    id: keysChip
                    visible: header.fileView !== null && header.fileView.editing
                    base: cell.color
                    Layout.minimumWidth: implicitWidth
                    label: (header.fileView && header.fileView.dirty ? "● " : "") + ({ emacs: "Emacs", vscode: "VS Code", vi: "vi" })[nb.editorKeys]
                           + (nb.editorKeys === "vi" && header.fileView ? (header.fileView.viNormal ? " · NORMAL" : " · INSERT") : "") + " ▾"
                    tip: "Editing keys (" + (header.fileView && header.fileView.dirty ? "unsaved changes; " : "") + "save from ⋯)"
                    onClicked: keysMenu.popup(keysChip, 0, keysChip.height + 2)
                }
                SlimMenu {
                    id: keysMenu
                    SlimMenuItem { text: "Emacs"; checkable: true; checked: nb.editorKeys === "emacs"; onTriggered: nb.editorKeysPicked("emacs") }
                    SlimMenuItem { text: "VS Code"; checkable: true; checked: nb.editorKeys === "vscode"; onTriggered: nb.editorKeysPicked("vscode") }
                    SlimMenuItem { text: "vi"; checkable: true; checked: nb.editorKeys === "vi"; onTriggered: nb.editorKeysPicked("vi") }
                }
                // (A Markdown file: its formatted page or its highlighted text.)
                Chip {
                    visible: header.fileView !== null && !header.fileView.editing && nb.isMarkdownFile(cell.viewPath)
                    base: cell.color
                    Layout.minimumWidth: implicitWidth
                    label: nb.kinds[cell.cid] === "mdtext" ? "\u2261 Text \u2192 Formatted" : "\u00b6 Formatted \u2192 Text"
                    tip: nb.kinds[cell.cid] === "mdtext" ? "Showing the Markdown as highlighted text: click for the formatted page"
                                                          : "Showing the formatted page: click for the Markdown as highlighted text"
                    onClicked: { const k = Object.assign({}, nb.kinds); if (k[cell.cid] === "mdtext") delete k[cell.cid]; else k[cell.cid] = "mdtext"; nb.kinds = k; nb.touch() }
                }
                // (A JSON file: laid out, or as written.)
                Chip {
                    visible: header.fileView !== null && !header.fileView.editing && !header.fileView.inTerm && header.fileView.isJson
                    base: cell.color
                    Layout.minimumWidth: implicitWidth
                    label: header.fileView && header.fileView.pretty ? "{ } Pretty \u2192 As written" : "{ } As written \u2192 Pretty"
                    tip: header.fileView && header.fileView.pretty ? "Showing the JSON laid out, a level an indent: click for the file as written"
                                                                    : "Showing the file as written: click to lay the JSON out, a level an indent (keys stay in order)"
                    onClicked: nb.setFileView(cell.cid, "pretty", !(header.fileView && header.fileView.pretty))
                }
                // (A file card that followed a link: back and forward.)
                Chip {
                    readonly property var hist: nb.fileHist[cell.cid]
                    visible: cell.viewPath !== "" && !!hist && (hist.back.length > 0 || hist.fwd.length > 0)
                    enabled: !!hist && hist.back.length > 0
                    opacity: enabled ? 1 : 0.45
                    base: cell.color
                    label: "\u25c0"
                    tip: "Back" + (hist && hist.back.length ? " to " + hist.back[hist.back.length - 1].replace(/^.*\//, "") : "")
                    onClicked: nb.fileBack(cell.index, false)
                }
                Chip {
                    readonly property var hist: nb.fileHist[cell.cid]
                    visible: cell.viewPath !== "" && !!hist && (hist.back.length > 0 || hist.fwd.length > 0)
                    enabled: !!hist && hist.fwd.length > 0
                    opacity: enabled ? 1 : 0.45
                    base: cell.color
                    label: "\u25b6"
                    tip: "Forward" + (hist && hist.fwd.length ? " to " + hist.fwd[hist.fwd.length - 1].replace(/^.*\//, "") : "")
                    onClicked: nb.fileBack(cell.index, true)
                }
                // (A file card: the language it's highlighted as, to change.)
                Chip {
                    id: typeChip
                    visible: cell.viewPath !== ""
                    base: cell.color
                    Layout.minimumWidth: implicitWidth
                    label: (nb.isTableFile(cell.viewPath) && cell.viewLang === "" ? "Table" : cell.viewLang === "-" ? "Plain text" : loader.item && loader.item.lang ? loader.item.lang : "Plain text") + (cell.viewLang === "" ? " · auto" : "") + " ▾"
                    tip: "Highlight it as…"
                    onClicked: nb.pickFileType(cell.index, typeChip)
                }
                Chip {
                    id: kindChip
                    visible: cell.fromTerm
                    base: cell.color
                    Layout.minimumWidth: implicitWidth
                    label: (nb.viewNames.find(v => v[0] === cell.kind) || ["", cell.kind])[1] + ((nb.kinds[cell.cid] || "auto") === "auto" ? " · auto" : "") + " ▾"
                    tip: "Show the output as…"
                    onClicked: kindMenu.popup(kindChip, 0, kindChip.height + 2)
                }
                // (A background job: its pid, and Stop while it runs.)
                Chip { visible: cell.job > 0; base: cell.color
                       label: "bg" + (cell.running ? " \u00b7 pid " + (((nb.parseList(cell.execs)[0] || {}).pid) || "") : "")
                       tip: "Running in the background (it goes on when the window closes): see every job"
                       Layout.minimumWidth: implicitWidth; onClicked: nb.setJobsView(true) }
                Chip { visible: cell.job > 0 && cell.running; base: cell.color; label: "\u25a0 Stop"; tip: "Stop it (TERM, then KILL after 3 s)"
                       Layout.minimumWidth: implicitWidth; onClicked: nb.stopJob(cell.index) }
                // (Running in the pane: to the background; a background one with its terminal: back.)
                Chip { visible: cell.running && cell.slowRun && (cell.job <= 0 && (cell.tid > 0 || nb.ttyRun !== null) || nb.fgJob === cell.cid) && nb.canBg(cells.get(cell.index)); base: cell.color; label: "\u2198 bg"
                       tip: "Move to the background (Ctrl+Alt+Z): it goes on as a job, the notebook carries on"
                       Layout.minimumWidth: implicitWidth; onClicked: nb.moveToBg(cell.index) }
                Chip { visible: cell.job > 0 && cell.jobTty && cell.running && nb.fgJob !== cell.cid; base: cell.color; label: "\u2196 Foreground"
                       tip: "Bring to the foreground: it takes the pane again (a terminal app gets its screen back here)"
                       Layout.minimumWidth: implicitWidth; onClicked: nb.foregroundJob(cell.index) }
                // (A background job's card shown from the Jobs list: back there.)
                Chip { visible: !nb.jobsView && cell.job > 0 && !cell.bgHidden && nb.fgJob !== cell.cid; base: cell.color; label: "Hide"
                       tip: "Back to the Jobs list (Ctrl+Alt+J): it's out of the notebook while it's a background job"
                       Layout.minimumWidth: implicitWidth; onClicked: nb.hideJob(cell.index, true) }
                // (What it ran with: command line, folder, user, environment.)
                Chip { visible: cell.code && cell.viewPath === "" && (cell.fromTerm || cell.ended > 0 || cell.running || cell.execs !== "[]")
                       base: cell.color; label: "\u24d8"; tip: "Details: the command line as run, folder, user and environment"
                       Layout.minimumWidth: implicitWidth; onClicked: nb.showExec(cell.index) }
                Chip { id: sigChip; visible: cell.running && cell.slowRun; base: cell.color; label: "\u26a1 Signal"; Layout.minimumWidth: implicitWidth
                       tip: "Send it a signal: interrupt, terminate, kill, hang up, suspend, continue, ..."
                       onClicked: { sigMenu.row = cell.index; sigMenu.popup(sigChip, 0, sigChip.height + 2) } }
                Chip { visible: cell.hasOutput; base: cell.color; label: "Copy"; tip: "Copy the output"; Layout.minimumWidth: implicitWidth
                       onClicked: { const c = cells.get(cell.index)
                                    // (A file card's text: read now, then copied.)
                                    if (c && c.tid <= 0 && c.viewPath !== "") nb.fileText(c.viewPath, t => nb.copyText(t))
                                    else nb.copyText(nb.outputText(cell.index)) } }
                Chip { visible: cell.code && (!cell.running || !cell.slowRun) && cell.source.trim() !== ""; base: cell.color; label: "↻"; tip: "Run it again"; Layout.minimumWidth: implicitWidth
                       onClicked: if (!cell.running) { nb.current = cell.index; nb.run(cell.index) } }
                Chip {
                    // (A terminal app running in it counts as output.)
                    visible: cell.hasOutput || cell.expanded || (nb.liveWanted && cell.index === nb.liveIndex)
                    base: cell.color
                    Layout.minimumWidth: implicitWidth
                    label: cell.expanded ? "⤡ Restore" : "⤢ Expand"
                    tip: (cell.expanded ? "Back to its own size" : "Fill the window with this output") + " (Ctrl+Alt+F)"
                    onClicked: nb.toggleExpand(cell.index)
                }
                Chip { id: moreChip; base: cell.color; label: "⋯"; tip: "More"; Layout.minimumWidth: implicitWidth
                       onClicked: moreMenu.popup(moreChip, 0, moreChip.height + 2) }
                // (Delete in reach, not in the menu: Z in the notebook brings it back.)
                Chip { base: cell.color; label: "\u2715"; tip: cell.picked && nb.pickedCount > 1 ? "Delete the " + nb.pickedCount + " picked cards (Z brings them back)" : "Delete this card (Z brings it back)"; Layout.minimumWidth: implicitWidth
                       onClicked: cell.picked ? nb.deleteCells(nb.targets()) : nb.deleteCell(cell.index) }
                // (Test hook: TESSERA_TEST_EXPAND_CELL fills the window with the first cell.)
                Timer { interval: 2500; running: cell.index === 0 && nb.controller !== null && nb.controller.testEnv("EXPAND_CELL") !== ""; onTriggered: nb.expandedId = cell.cid }
                // (Test hook: TESSERA_TEST_OPEN_MORE_MENU opens the first card's ⋯ menu.)
                Timer { interval: 13000; running: cell.index === 0 && nb.controller !== null && nb.controller.testEnv("OPEN_MORE_MENU") !== ""; onTriggered: moreMenu.popup(moreChip, 0, moreChip.height + 2) }
                // (Test hook: TESSERA_TEST_OPEN_KIND_MENU opens the first cell's menu.)
                Timer { interval: 1500; running: cell.index === 0 && cell.fromTerm && nb.controller !== null && nb.controller.testEnv("OPEN_KIND_MENU") !== ""; onTriggered: kindMenu.popup(kindChip, 0, kindChip.height + 2) }
            }
            SlimMenu {
                id: kindMenu
                Repeater {
                    model: nb.viewNames
                    delegate: SlimMenuItem {
                        required property var modelData
                        text: modelData[1]
                        checkable: true
                        checked: (nb.kinds[cell.cid] || "auto") === modelData[0]
                        onTriggered: {
                            const k = Object.assign({}, nb.kinds); k[cell.cid] = modelData[0]; nb.kinds = k
                            nb.touch()
                            // (Rich or text Markdown becomes the default too.)
                            if (modelData[0] === "markdown" || modelData[0] === "mdtext") nb.markdownStylePicked(modelData[0] === "mdtext" ? "text" : "rich")
                        }
                    }
                }
            }
            SlimMenu {
                id: moreMenu
                // (A file card: the file's own; a cell: its code.)
                SlimMenuItem { text: "Edit the file"; visible: header.fileView !== null && !header.fileView.editing && !header.fileView.inTerm; onTriggered: header.fileView.startEdit() }
                // (A Markdown file: as a page, or its text.)
                SlimMenuItem { text: nb.kinds[cell.cid] === "mdtext" ? "Show it rendered" : "Show the source"; visible: header.fileView !== null && !header.fileView.editing && nb.isMarkdownFile(cell.viewPath); height: visible ? implicitHeight : 0
                               onTriggered: { const k = Object.assign({}, nb.kinds); if (k[cell.cid] === "mdtext") delete k[cell.cid]; else k[cell.cid] = "mdtext"; nb.kinds = k; nb.touch() } }
                SlimMenuItem { text: "Edit in " + (header.fileView ? nb.termEditorName(header.fileView.termEditor) : ""); visible: header.fileView !== null && !header.fileView.inTerm; onTriggered: header.fileView.openInTerminal() }
                SlimMenu {
                    title: "Edit in another terminal editor ▸"
                    enabled: header.fileView !== null && !header.fileView.inTerm
                    topPadding: 4.001
                    Repeater {
                        model: header.fileView ? header.fileView.termEditors : []
                        delegate: SlimMenuItem {
                            required property var modelData
                            text: modelData[1]
                            checkable: true
                            checked: header.fileView !== null && header.fileView.termEditor === modelData[0]
                            onTriggered: header.fileView.openInTerminal(modelData[0])
                        }
                    }
                }
                SlimMenuItem { text: "Close the terminal editor"; visible: header.fileView !== null && header.fileView.inTerm; onTriggered: header.fileView.closeTerminal() }
                SlimMenuItem { text: "Find and replace…\tCtrl+F"; visible: header.fileView !== null && header.fileView.editing; onTriggered: Qt.callLater(header.fileView.showFind) }
                SlimMenuItem { text: "Go to line…\tCtrl+G"; visible: header.fileView !== null && header.fileView.editing; onTriggered: Qt.callLater(header.fileView.showGoTo) }
                SlimMenuItem { text: "Undo\tCtrl+Z"; visible: header.fileView !== null && header.fileView.editing; enabled: header.fileView !== null && header.fileView.canUndo; onTriggered: header.fileView.undo() }
                SlimMenuItem { text: "Redo\tCtrl+Shift+Z"; visible: header.fileView !== null && header.fileView.editing; enabled: header.fileView !== null && header.fileView.canRedo; onTriggered: header.fileView.redo() }
                SlimMenuItem { text: "Wrap long lines"; checkable: true; checked: header.fileView !== null && header.fileView.wrap; visible: header.fileView !== null && header.fileView.editing; onTriggered: header.fileView.wrap = !header.fileView.wrap }
                SlimMenuItem { text: "Windows line ends (CRLF)"; checkable: true; checked: header.fileView !== null && header.fileView.crlf; visible: header.fileView !== null && header.fileView.editing; onTriggered: header.fileView.crlf = !header.fileView.crlf }
                SlimMenuItem { text: header.fileView && header.fileView.toolsShown ? "Hide the edit bar" : "Show the edit bar"; visible: header.fileView !== null && header.fileView.editing; onTriggered: header.fileView.toolsShown = !header.fileView.toolsShown }
                SlimMenuItem { text: "Save\tCtrl+S"; visible: header.fileView !== null && header.fileView.editing; onTriggered: header.fileView.save() }
                SlimMenuItem { text: "Save as…"; visible: header.fileView !== null && header.fileView.editing
                               onTriggered: { nb.saveAsCell = cell.index; fileSaveDialog.currentFolder = nb.saveFolder(cell.viewPath); fileSaveDialog.open() } }
                SlimMenuItem { text: "Discard changes"; visible: header.fileView !== null && header.fileView.editing; enabled: header.fileView !== null && header.fileView.dirty; onTriggered: header.fileView.reload() }
                SlimMenuItem { text: header.fileView && header.fileView.dirty ? "Done, discarding the changes" : "Done editing"; visible: header.fileView !== null && header.fileView.editing; onTriggered: header.fileView.stopEdit() }
                SlimMenuItem { text: "\u24d8 Details (command line, environment)"; visible: cell.code && cell.viewPath === ""; onTriggered: nb.showExec(cell.index) }
                SlimMenuItem { text: cell.code ? "Edit" : "Edit the Markdown"; visible: cell.viewPath === ""; onTriggered: nb.focusCell(cell.index, true) }
                SlimMenuItem { text: "Run in the background"; visible: cell.code && cell.viewPath === "" && !cell.running; onTriggered: nb.run(cell.index, true) }
                SlimMenuItem { text: "Move to the background\tCtrl+Alt+Z"; visible: cell.running && (cell.job <= 0 && (cell.tid > 0 || nb.ttyRun !== null) || nb.fgJob === cell.cid) && nb.canBg(cells.get(cell.index)); onTriggered: nb.moveToBg(cell.index) }
                SlimMenuItem { text: "Bring to the foreground"; visible: cell.job > 0 && cell.jobTty && cell.running && nb.fgJob !== cell.cid; onTriggered: nb.foregroundJob(cell.index) }
                SlimMenuItem { text: "Stop the background job"; visible: cell.job > 0 && cell.running; onTriggered: nb.stopJob(cell.index) }
                SlimMenuItem { text: "Send a signal\u2026"; visible: cell.running; onTriggered: { sigMenu.row = cell.index; Qt.callLater(() => sigMenu.popup()) } }
                SlimMenuItem { text: "Run the cells above"; visible: cell.code && cell.viewPath === ""; onTriggered: nb.runAbove(cell.index) }
                SlimMenuItem { text: cell.code ? "Make it Markdown" : "Make it code"; visible: cell.viewPath === ""; onTriggered: nb.setType(cell.index, cell.code ? "markdown" : "code") }
                SlimMenuItem { text: cell.hideOutput ? "Show the output" : "Hide the output"; visible: cell.hasOutput; onTriggered: { cells.setProperty(cell.index, "hideOutput", !cell.hideOutput); nb.touch() } }
                SlimMenuItem { text: "Move up"; enabled: cell.index > 0; onTriggered: nb.moveCell(cell.index, -1) }
                SlimMenuItem { text: "Move down"; enabled: cell.index < cells.count - 1; onTriggered: nb.moveCell(cell.index, 1) }
                SlimMenuItem { text: "Add code below"; onTriggered: nb.insertCell(cell.index + 1, "code") }
                SlimMenuItem { text: "Add Markdown below"; onTriggered: nb.insertCell(cell.index + 1, "markdown") }
            }

            // ---- the code (or Markdown) being written ----
            Rectangle {
                id: editorBox
                visible: cell.editing
                anchors.top: header.bottom
                x: 10
                width: parent.width - 20
                height: cell.editing ? editorLoader.height + 2 : 0
                radius: 6
                color: Theme.field
                border.color: editorLoader.item && editorLoader.item.hasFocus ? Theme.accent : Theme.divider
                Loader {
                    id: editorLoader
                    active: cell.editing
                    width: parent.width - 2
                    x: 1; y: 1
                    sourceComponent: cellEditor
                    onLoaded: { item.cellIndex = Qt.binding(() => cell.index); item.lang = Qt.binding(() => cell.type === "markdown" ? "markdown" : cell.type === "raw" ? "" : cell.lang !== "" ? cell.lang : nb.codeLang) }
                }
            }

            // ---- a Markdown cell, shown ----
            Item {
                id: mdBody
                visible: cell.plainMd
                x: 4
                y: 4
                width: parent.width - 8
                height: cell.plainMd ? Math.max(24, mdView.implicitHeight) : 0
                Loader {
                    id: mdView
                    active: cell.plainMd
                    width: parent.width
                    height: item ? item.implicitHeight : 0
                    sourceComponent: markdownPage
                    onLoaded: { item.md = Qt.binding(() => cell.source); item.baseDir = Qt.binding(() => nb.folder); item.asText = Qt.binding(() => nb.markdownStyle === "text") }
                }
                // (The page takes the clicks: double-click to write, a chip for more.)
                Row {
                    anchors.right: parent.right
                    anchors.rightMargin: 6
                    y: 4
                    z: 3
                    spacing: 4
                    visible: cellHover.hovered || cell.selected
                    Chip { base: Theme.bg; label: "Edit"; tip: "Write the Markdown"; onClicked: nb.focusCell(cell.index, true) }
                    Chip { id: mdMore; base: Theme.bg; label: "⋯"; tip: "More"; onClicked: moreMenu.popup(mdMore, 0, mdMore.height + 2) }
                }
            }

            // ---- the output, in its own scrolling pane ----
            Text { topPadding: 0.001;
                visible: cell.hasOutput && cell.hideOutput
                anchors.top: cell.editing ? editorBox.bottom : header.bottom
                x: 12
                text: "… output hidden (O shows it)"
                color: Theme.textDim
                font.pixelSize: 11
                font.underline: hiddenHover.hovered
                HoverHandler { id: hiddenHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: { cells.setProperty(cell.index, "hideOutput", false); nb.touch() } }
            }
            Item {
                id: body
                objectName: "cardBody"
                readonly property var viewer: loader.item
                // (The card a full-screen program runs in: its terminal here.)
                readonly property bool live: nb.liveWanted && cell.index === nb.liveIndex
                readonly property bool wanted: (cell.hasOutput || live) && !cell.hideOutput
                visible: wanted
                anchors.top: cell.editing ? editorBox.bottom : header.bottom
                // (A terminal app: as much room above it as under it, where
                // the grip is.)
                anchors.topMargin: cell.editing || live ? 6 : 0
                x: 10
                width: parent.width - 20
                // Its natural size up to 460 px, or what it was dragged to, or the
                // whole window when expanded.
                readonly property real itemH: loader.item ? loader.item.implicitHeight : 0
                // (Its first moments: no smaller than it last was, while what
                // it shows loads; after that, whatever it is.)
                property bool fresh: true
                Timer { running: body.fresh; interval: 1500; onTriggered: body.fresh = false }
                readonly property real natural: fresh ? Math.max(itemH, nb.seenH[cell.cid] || 0) : itemH
                onItemHChanged: if (!fresh || itemH >= (nb.seenH[cell.cid] || 0)) nb.seenH[cell.cid] = itemH
                height: !wanted ? 0 : cell.expanded ? Math.max(80, list.height - list.topMargin - list.bottomMargin - header.height - 12 - (cell.editing ? editorBox.height + 8 : 0))
                      // (A terminal app running in it: room for it, whatever
                      // size the card was dragged to before.)
                      : live ? nb.liveFit(Math.max(nb.heights[cell.cid] || 0, nb.liveHeight))
                      : nb.heights[cell.cid] > 0 ? nb.heights[cell.cid]
                      : Math.min(Math.max(natural, 16), 460)
                clip: true
                Item {
                    id: liveBox
                    anchors.fill: parent
                    visible: body.live
                    z: 4
                    onVisibleChanged: { if (visible) { nb.liveBox = liveBox; Qt.callLater(nb.followLive) } else if (nb.liveBox === liveBox) nb.liveBox = null }
                    onWidthChanged: if (visible) Qt.callLater(nb.placeLive)
                    onHeightChanged: if (visible) Qt.callLater(nb.placeLive)
                    Component.onDestruction: if (nb.liveBox === liveBox) nb.liveBox = null
                    // (A card made again (the list drops and remakes cards as
                    // Expand/Restore hide and show the others) that shows it
                    // from the start: no visible change comes, and the
                    // terminal would stay hidden, black.)
                    Component.onCompleted: if (visible) { nb.liveBox = liveBox; Qt.callLater(nb.followLive) }
                }
                Loader {
                    id: loader
                    anchors.fill: parent
                    // (Re-read while the command runs, only when its output size changes.)
                    // (and once more when it's done)
                    // (and when the terminal's kept cells come back after a restart)
                    property int liveSize: cell.running && cell.tid > 0 && nb.view ? (nb.tick, parseInt(nb.view.cellOutput(cell.tid, "size")) || 0) : -1
                    property var tick: [cell.running ? liveSize : cell.ended, nb.termRev]
                    property int tid: cell.tid
                    property var outs: cell.outs
                    property string cwd: cell.cwd
                    property string command: cell.source
                    property string cid: cell.cid
                    property bool running: cell.running
                    property string viewPath: cell.viewPath
                    property string viewLang: cell.viewLang
                    readonly property string kind: cell.kind
                    sourceComponent: cell.viewPath !== "" ? (nb.isTableFile(cell.viewPath) && cell.viewLang === "" ? tableCardView : fileCardView)
                                   : !cell.fromTerm ? (cell.kind === "files" ? filesView : jupyterOutputs)
                                   : cell.kind === "html" ? htmlView
                                   : cell.kind === "markdown" || cell.kind === "mdtext" ? markdownView
                                   : cell.kind === "image" ? imageView
                                   : ["json", "csv", "tsv", "svg"].indexOf(cell.kind) >= 0 ? richView
                                   : cell.kind === "diff" ? diffView
                                   : cell.kind === "files" ? filesView
                                   : cell.kind === "env" ? envView
                                   : cell.kind === "text" ? plainView : termView
                }
            }

            // ---- the kernel asking for input: its prompt, a field, Enter sends ----
            Row {
                id: askBox
                visible: cell.ask !== null
                anchors.top: body.wanted ? body.bottom : header.bottom
                anchors.topMargin: 4
                x: 12
                width: parent.width - 24
                height: cell.ask !== null ? 26 : 0
                spacing: 6
                Text {
                    id: askPrompt
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.verticalCenterOffset: 0.001
                    text: cell.ask ? (cell.ask.prompt || (cell.ask.password ? "Password:" : "Input:")) : ""
                    color: Theme.text
                    font.family: nb.fontFamily
                    font.pointSize: nb.outputPointSize
                }
                TextField {
                    id: askField
                    width: Math.max(160, parent.width - askPrompt.width - 12)
                    height: 24
                    echoMode: cell.ask && cell.ask.password ? TextInput.Password : TextInput.Normal
                    color: Theme.text
                    font.family: nb.fontFamily
                    font.pointSize: nb.outputPointSize
                    placeholderText: "Enter sends it"
                    background: Rectangle { radius: 4; color: Theme.bg; border.color: askField.activeFocus ? Theme.accent : Theme.divider }
                    onVisibleChanged: if (visible) { text = ""; Qt.callLater(forceActiveFocus) }
                    onAccepted: nb.answer(cell.cid, text)
                }
            }

            // ---- the bottom edge: drag to resize, double-click for its own size ----
            Item {
                id: grip
                visible: body.visible
                anchors.bottom: parent.bottom
                width: parent.width
                height: 10
                property real startHeight: 0
                Rectangle {
                    anchors.centerIn: parent
                    width: 36; height: 3; radius: 1.5
                    color: gripDrag.active ? Theme.accent : Theme.divider
                    opacity: gripHover.hovered || gripDrag.active ? 1 : 0.5
                }
                HoverHandler { id: gripHover; cursorShape: Qt.SizeVerCursor }
                DragHandler {
                    id: gripDrag
                    target: null
                    xAxis.enabled: false
                    cursorShape: Qt.SizeVerCursor
                    onActiveChanged: if (active) { grip.startHeight = body.height; if (cell.expanded) nb.expandedId = "" }
                    onTranslationChanged: if (active) nb.setHeight(cell.cid, Math.max(48, Math.round(grip.startHeight + translation.y)))
                }
                TapHandler { onDoubleTapped: { nb.setHeight(cell.cid, 0); if (cell.expanded) nb.expandedId = "" } }
            }
        }
        // (Not while a card is expanded: it fills the notebook, and this under
        // it pushed its header, with Restore, off the top.)
        footer: Item {
            width: list.width
            height: cells.count > 0 && nb.expandedId === "" ? 40 : 0
            Row {
                anchors.centerIn: parent
                spacing: 8
                visible: cells.count > 0 && nb.expandedId === ""
                Chip { base: Theme.bg; label: "+ Code"; tip: "Add a code cell at the end"; onClicked: nb.insertCell(cells.count, "code") }
                Chip { base: Theme.bg; label: "+ Markdown"; tip: "Add a Markdown cell at the end"; onClicked: nb.insertCell(cells.count, "markdown") }
            }
        }
        // (A new notebook: where its first cell goes, at the bottom, by the
        // input editor, as the cards fill up from there.)
        Row {
            id: emptyActions
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 10
            spacing: 8
            visible: cells.count === 0
            Chip { base: Theme.bg; label: "+ Code"; tip: "Add a code cell"; onClicked: nb.insertCell(0, "code") }
            Chip { base: Theme.bg; label: "+ Markdown"; tip: "Add a Markdown cell"; onClicked: nb.insertCell(0, "markdown") }
        }
    }
    TextEdit { id: clip; visible: false }
    // A file card's text, read in the background and kept by path: what was
    // read last until the new read is in (`done` gets the new one).
    property var fileTexts: ({})
    property var fileAsking: ({})       // (changed in place: no binding depends on it)
    function fileText(p, done) {
        if (fileAsking[p]) { if (done) fileAsking[p].push(done) }
        else {
            fileAsking[p] = done ? [done] : []
            Qt.callLater(() => {
                const answer = (text) => {
                    let t = ""
                    try { t = JSON.parse(text).text || "" } catch (e) {}
                    const m = Object.assign({}, fileTexts); m[p] = t; fileTexts = m
                    const w = fileAsking[p] || []
                    delete fileAsking[p]
                    for (const f of w) f(t)
                }
                if (!controller) { answer(""); return }
                Async.call(controller, k => controller.readTextFile(k, p), answer)
            })
        }
        return fileTexts[p] || ""
    }
    function copyText(t) { clip.text = t; clip.selectAll(); clip.copy() }
    // A card's state, for the assistant waiting on one it added (null: gone).
    function cellState(cid) {
        const i = indexOf(cid)
        if (i < 0) return null
        const c = cells.get(i)
        return { running: c.running, ended: c.ended, status: c.status, failed: c.failed, output: c.running ? "" : outputText(i) }
    }
    function lastCid() { return cells.count > 0 ? cells.get(cells.count - 1).cid : "" }
    function outputText(i) {
        const c = cells.get(i)
        if (!c) return ""
        if (c.tid > 0) return view ? view.cellOutput(c.tid, "text") : ""
        // (A file card: its text, the first 3 MB at most of a big one.)
        if (c.viewPath !== "") return fileText(c.viewPath)
        let outs = []
        try { outs = JSON.parse(c.outputs) } catch (e) {}
        return outs.map(o => o.output_type === "stream" ? o.text
                           : o.output_type === "error" ? o.ename + ": " + o.evalue + "\n"
                           : o.data && o.data["text/plain"] !== undefined ? o.data["text/plain"] : "").join("")
    }

    // ---- a cell's editor ------------------------------------------------------------------
    Component {
        id: cellEditor
        Item {
            id: ed
            property int cellIndex: -1
            property string lang: "bash"
            readonly property bool hasFocus: edit.activeFocus
            implicitHeight: edit.implicitHeight + 14
            height: implicitHeight
            function focusIn() { edit.forceActiveFocus(); if (edit.cursorPosition === 0 && edit.length > 0) edit.cursorPosition = edit.length }
            TextEdit {
                id: edit
                x: 10; y: 7
                width: parent.width - 20
                text: cells.get(ed.cellIndex) ? cells.get(ed.cellIndex).source : ""
                font.family: nb.fontFamily
                font.pointSize: 10
                color: Theme.text
                selectionColor: Theme.mix(Theme.field, Theme.accent, 0.45)
                selectedTextColor: Theme.text
                wrapMode: TextEdit.Wrap
                selectByMouse: true
                persistentSelection: false
                renderType: Text.NativeRendering
                textFormat: TextEdit.PlainText
                tabStopDistance: 4 * fm.advanceWidth(" ")
                FontMetrics { id: fm; font: edit.font }
                onTextChanged: {
                    if (ed.cellIndex < 0 || ed.cellIndex >= cells.count || cells.get(ed.cellIndex).source === text) return
                    cells.setProperty(ed.cellIndex, "source", text)
                    nb.touch()
                    hlTimer.restart()
                    comp.visible = false
                }
                onActiveFocusChanged: if (activeFocus) nb.current = ed.cellIndex
                Keys.onPressed: (e) => ed.key(e)
                // (As in the pane's editor: a tap of right Shift is a new line.)
                Keys.onReleased: (e) => {
                    if (e.key === Qt.Key_Shift && ed.shiftRight && Date.now() - ed.shiftAt < 450) { ed.newline(); e.accepted = true }
                    if (e.key === Qt.Key_Shift) ed.shiftRight = false
                }
                Text { topPadding: 0.001;
                    visible: edit.text === ""
                    text: cells.get(ed.cellIndex) && cells.get(ed.cellIndex).type === "markdown" ? "Markdown — Enter shows it, right Shift for a new line"
                        : nb.shellKernel ? "A command — Enter runs it in this pane's shell, right Shift for a new line" : "Code — Enter runs it, right Shift for a new line"
                    color: Theme.textDim
                    font: edit.font
                }
            }
            SyntaxHighlighter {
                id: hl
                document: edit.textDocument
                errorColor: "transparent"
                colors: ({
                    keyword: nb.ansi(5, "#c678dd"), string: nb.ansi(2, "#98c379"), comment: Theme.textDim,
                    number: nb.ansi(3, "#d19a66"), constant: nb.ansi(3, "#d19a66"), function: nb.ansi(4, "#61afef"),
                    operator: nb.ansi(6, "#56b6c2"), property: nb.ansi(6, "#56b6c2"), variable: Theme.text,
                    embedded: nb.ansi(13, "#c678dd"), type: nb.ansi(3, "#e5c07b"), constructor: nb.ansi(3, "#e5c07b"),
                    punctuation: Theme.textDim, escape: nb.ansi(6, "#56b6c2"), attribute: nb.ansi(3, "#e5c07b"),
                    tag: nb.ansi(1, "#e06c75")
                })
            }
            Timer { id: hlTimer; interval: 120; onTriggered: ed.highlight() }
            Component.onCompleted: highlight()
            onLangChanged: highlight()
            function highlight() {
                if (!nb.controller || lang === "") return
                try {
                    const r = JSON.parse(nb.controller.syntax(lang, edit.text))
                    r.errors = []
                    hl.analysis = JSON.stringify(r)
                } catch (e) {}
            }
            function indentOf(line) { const m = line.match(/^[ \t]*/); return m ? m[0] : "" }
            // Run, then go on: the next cell, or a new one at the end.
            function runAndAdvance() {
                const i = cellIndex
                nb.run(i)
                if (i + 1 >= cells.count) nb.insertCell(cells.count, "code", true)
                else nb.focusCell(i + 1, cells.get(i + 1).editing)
            }
            property bool shiftRight: false
            property double shiftAt: 0
            // A new line, indented like this one (more after a ":"; in tessh,
            // after a block's head, and an else goes back to its if).
            function newline() {
                if (lang === "bensh" || lang === "tessh") {
                    const s0 = edit.text.lastIndexOf("\n", edit.cursorPosition - 1) + 1
                    const m = /^( +)(else|elif|except\*?|finally)\b/.exec(edit.text.slice(s0, edit.cursorPosition))
                    if (m) {
                        const want = nb.tesshAlign(edit.text.slice(0, Math.max(0, s0 - 1)), m[2], m[1].length)
                        if (want < m[1].length) edit.remove(s0, s0 + m[1].length - want)
                    }
                }
                const before = edit.text.slice(0, edit.cursorPosition)
                const line = before.slice(before.lastIndexOf("\n") + 1)
                let ind = indentOf(line)
                if (lang === "python" && /:\s*$/.test(line)) ind += "    "
                if ((lang === "bensh" || lang === "tessh") && nb.tesshOpens(line)) ind += "  "
                edit.remove(edit.selectionStart, edit.selectionEnd)
                edit.insert(edit.cursorPosition, "\n" + ind)
            }
            function key(e) {
                // (X11/Wayland keycode 62, Windows 54, macOS 60: right Shift.)
                if (e.key === Qt.Key_Shift && !e.isAutoRepeat) {
                    shiftRight = e.nativeScanCode === 62 || e.nativeScanCode === 54 || e.nativeVirtualKey === 60 || e.nativeVirtualKey === 0xffe2
                    shiftAt = Date.now()
                } else shiftRight = false
                const ctrl = e.modifiers & Qt.ControlModifier, shift = e.modifiers & Qt.ShiftModifier, alt = e.modifiers & Qt.AltModifier
                const enter = e.key === Qt.Key_Return || e.key === Qt.Key_Enter
                if (comp.visible) {
                    if (e.key === Qt.Key_Down) { comp.pick = Math.min(comp.items.length - 1, comp.pick + 1); e.accepted = true; return }
                    if (e.key === Qt.Key_Up) { comp.pick = Math.max(0, comp.pick - 1); e.accepted = true; return }
                    if (enter || e.key === Qt.Key_Tab) { comp.accept(); e.accepted = true; return }
                    if (e.key === Qt.Key_Escape) { comp.visible = false; e.accepted = true; return }
                }
                // As in the pane's editor: Enter runs, Shift+Enter (or a tap of
                // right Shift) is a new line.
                if (enter && shift) { newline(); e.accepted = true }
                else if (enter && ctrl) { nb.run(cellIndex); list.forceActiveFocus(); e.accepted = true }
                else if (enter && alt) { nb.run(cellIndex); nb.insertCell(cellIndex + 1, "code"); e.accepted = true }
                else if (enter) { runAndAdvance(); e.accepted = true } else if (e.key === Qt.Key_Escape) { nb.current = cellIndex; nb.stopEditing(cellIndex); e.accepted = true }
                else if (e.key === Qt.Key_Tab && !ctrl) {
                    const before = edit.text.slice(0, edit.cursorPosition)
                    if (edit.selectedText === "" && /[\w.\]\)'"]$/.test(before) && !nb.viaShell && nb.kernelUp) comp.ask()
                    else edit.insert(edit.cursorPosition, "    ")
                    e.accepted = true
                } else if (e.key === Qt.Key_Backtab) {
                    // Dedent the line.
                    const p = edit.cursorPosition, start = edit.text.lastIndexOf("\n", p - 1) + 1
                    const n = edit.text.slice(start, start + 4).match(/^ {1,4}/)
                    if (n) edit.remove(start, start + n[0].length)
                    e.accepted = true
                } else if (e.key === Qt.Key_Up && !shift && edit.text.lastIndexOf("\n", edit.cursorPosition - 1) < 0 && cellIndex > 0) {
                    nb.focusCell(cellIndex - 1, cells.get(cellIndex - 1).editing); e.accepted = true
                } else if (e.key === Qt.Key_Down && !shift && edit.text.indexOf("\n", edit.cursorPosition) < 0 && cellIndex + 1 < cells.count) {
                    nb.focusCell(cellIndex + 1, cells.get(cellIndex + 1).editing); e.accepted = true
                }
            }
            // Completion from the kernel.
            Rectangle {
                id: comp
                visible: false
                z: 10
                property var items: []
                property int pick: 0
                property int start: 0
                property int end: 0
                property string req: ""
                width: Math.min(360, Math.max(160, compList.contentItem.childrenRect.width + 16))
                height: Math.min(8, items.length) * 22 + 8
                radius: 6
                color: Theme.mix(Theme.bg, Theme.fg, 0.08)
                border.color: Theme.divider
                x: Math.min(parent.width - width, edit.x + edit.cursorRectangle.x)
                y: edit.y + edit.cursorRectangle.y + edit.cursorRectangle.height + 2
                function ask() {
                    req = nb.key + "-comp-" + Math.random().toString(36).slice(2)
                    nb.controller.jupyterComplete(nb.key, req, edit.text, edit.cursorPosition)
                }
                function accept() {
                    const m = items[pick]
                    visible = false
                    if (!m) return
                    edit.remove(start, Math.max(start, edit.cursorPosition))
                    edit.insert(start, m)
                }
                Connections {
                    target: nb.controller
                    function onJupyterEvent(key, json) {
                        if (key !== nb.key || json.indexOf(comp.req) < 0) return
                        const e = JSON.parse(json)
                        if (e.type !== "complete" || e.request !== comp.req) return
                        comp.items = (e.matches || []).slice(0, 200)
                        comp.start = e.start; comp.end = e.end; comp.pick = 0
                        if (comp.items.length === 1) { comp.accept(); return }
                        comp.visible = comp.items.length > 0
                    }
                }
                ListView {
                    id: compList
                    anchors.fill: parent
                    anchors.margins: 4
                    clip: true
                    model: comp.items
                    currentIndex: comp.pick
                    delegate: Rectangle {
                        required property string modelData
                        required property int index
                        width: compList.width
                        height: 22
                        radius: 4
                        color: index === comp.pick ? Theme.mix(Theme.panel, Theme.accent, 0.35) : "transparent"
                        Text { topPadding: 0.001;
                            x: 6
                            anchors.verticalCenter: parent.verticalCenter
                            text: modelData
                            color: Theme.text
                            font.family: nb.fontFamily
                            font.pointSize: 9
                        }
                        TapHandler { onTapped: { comp.pick = index; comp.accept() } }
                    }
                }
            }
        }
    }

    // ---- a terminal cell's output, by kind ---------------------------------------------------
    // (Each reads its Loader: tid, tick, kind, cwd, command.)
    component OutText: TextEdit {
        BlockSelect { }
        readOnly: true
        selectByMouse: true
        selectionColor: Theme.mix(Theme.bg, Theme.accent, 0.45)
        selectedTextColor: Theme.text
        color: Theme.text
        font.family: nb.fontFamily
        font.pointSize: nb.outputPointSize
        renderType: Text.NativeRendering
    }
    Component {
        id: termView
        Flickable {
            id: tf
            readonly property var src: parent
            interactive: false   // (a drag selects text; the wheel and bar scroll)
            implicitHeight: Math.max(16, tt.implicitHeight + 8)
            contentWidth: Math.max(width, tt.implicitWidth)
            contentHeight: tt.implicitHeight + 8
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: tf.contentHeight > tf.height ? ScrollBar.AlwaysOn : ScrollBar.AsNeeded }
            ScrollBar.horizontal: ScrollBar {}
            MomentumWheel { flick: tf }
            OutText {
                id: tt
                y: 4
                textFormat: TextEdit.RichText
                text: { tf.src.tick; return nb.view ? nb.tight(nb.palette(nb.view.cellOutput(tf.src.tid, "html"))) : "" }
            }
        }
    }
    // ---- ls and cd: the folder, to browse (FileBrowser.qml) ----
    // A path in the pane's shell's world: on another host, "ssh://<host>/...",
    // which the controller reads there.
    // Where Save as… starts for a card's file: its folder, or home for
    // another host's file (the dialog shows this computer's folders; the
    // copy is saved here).
    // Another host's home folder, asked in the background and kept by host
    // ("" until it's in; one not connected yet is asked again next time).
    property var hostHomes: ({})
    property var homeAsking: ({})       // (changed in place: no binding depends on it)
    function homeOn(h) {
        if (!homeAsking[h] && !hostHomes[h]) {
            homeAsking[h] = true
            Qt.callLater(() => {
                if (!controller) { delete homeAsking[h]; return }
                Async.call(controller, k => controller.hostHome(k, h), home => {
                    delete homeAsking[h]
                    if (home === "") return
                    const m = Object.assign({}, hostHomes); m[h] = home; hostHomes = m
                })
            })
        }
        return hostHomes[h] || ""
    }
    function saveFolder(p) { return p.startsWith("ssh://") ? "file://" + (controller ? controller.homeDir() : "") : "file://" + p.replace(/\/[^\/]*$/, "") }
    function onHost(p) { return sshHost === "" || p.startsWith("ssh://") ? p : "ssh://" + encodeURIComponent(sshHost) + p }
    function localPath(p) { let x = (p || "").replace(/^file:\/\/[^/]*/, ""); try { x = decodeURIComponent(x) } catch (e) {} return x }
    function termEditorName(e) { return e === "" ? "your $EDITOR" : ({ vim: "Vim", nvim: "Neovim", "emacs -nw": "Emacs", hx: "Helix", kak: "Kakoune" })[e] || e }
    function shq(s) { return /^[A-Za-z0-9_\/.~+:@-]+$/.test(s) ? s : "'" + s.replace(/'/g, "'\\''") + "'" }
    // A folder view pane of an ls card: the card's flags and choices.
    component LsPane: FileBrowser {
        property var card: null
        readonly property var plan: card ? card.plan : ({})
        // (A hidden notebook's (a terminal pane's) folder cards read nothing:
        // every cd and ls read its whole folder, a big one tens of MB of
        // JSON on the UI thread, for a card no one saw. Read when shown.)
        wanted: nb.visible
        controller: nb.controller
        themeData: nb.themeData
        fontFamily: nb.fontFamily
        pointSize: nb.outputPointSize
        rowHeight: nb.outputRow > 0 ? nb.outputRow : 18
        flagAll: !!plan.all
        flagLong: !!plan.long
        flagSort: plan.sort || ""
        flagReverse: !!plan.reverse
        flagFoldersFirst: !!plan.foldersFirst
        ignorePatterns: plan.ignore || []
        lsOpts: plan.opts || ({})
        refresh: card && card.src.tick ? card.src.tick.length : 0
        kept: card ? (nb.fileViews[card.src.cid] || null) : null
        onKeptChanged2: (c) => { if (!card) return; const m = Object.assign({}, nb.fileViews); m[card.src.cid] = c; nb.fileViews = m; nb.touch() }
        onCommandRequested: (c) => nb.commandRequested(c)
        onInsertRequested: (t) => nb.insertRequested(t)
        onViewRequested: (p) => nb.viewRequested(p)
        onFileCardRequested: (p) => nb.addFileCard(p)
        onListedChanged: if (listed && card) { card.listed = true; if (card.debug) console.log("ls card: read " + dir) }
        // (The part of it that shows, from the card, as the card or the
        // notebook scrolls: only those rows are made.)
        readonly property int tick: card ? card.viewTick : 0
        function updateView() {
            if (!card) return
            const r = card.viewOf(this)
            viewTop = r[0]; viewBottom = r[1]
        }
        onTickChanged: updateView()
        onYChanged: updateView()
        onHeightChanged: updateView()
        Component.onCompleted: updateView()
    }
    Component {
        id: filesView
        // An ls or cd card, as ls shows it: the entries named (ls a.txt b,
        // ls *.txt, ls -d x), then a pane for each folder (ls a b, ls *),
        // headed "name:" when there's more than one, and with -R every
        // folder under them too.
        // (In a scroller: the card's room is capped, and -R's panes go on
        // well below it.)
        Flickable {
            id: lsf
            readonly property var src: parent
            property alias listed: lsc.listed
            width: parent ? parent.width : 0
            implicitHeight: lsc.implicitHeight
            contentWidth: width
            contentHeight: lsc.implicitHeight
            clip: contentHeight > height
            interactive: false   // (a drag selects; the wheel and bar scroll)
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: lsf.contentHeight > lsf.height ? ScrollBar.AlwaysOn : ScrollBar.AsNeeded }
            MomentumWheel { flick: lsf }
            onContentYChanged: lsc.viewTick++
            onHeightChanged: lsc.viewTick++
            // (Test hook: TESSERA_TEST_LS_SCROLL=steps scrolls an ls card down 300 px every 50 ms
            // from 10 s, 60 times, and logs the frames meanwhile: how smooth it is.)
            property var frameAt: []
            Timer {
                id: lsSteps
                interval: 50; repeat: true
                property int n: 0
                running: false
                onTriggered: {
                    lsf.contentY = Math.min(Math.max(0, lsf.contentHeight - lsf.height), lsf.contentY + 300)
                    if (++n >= 60) {
                        stop()
                        const t = lsf.frameAt, gaps = []
                        for (let i = 1; i < t.length; ++i) gaps.push(t[i] - t[i - 1])
                        gaps.sort((a, b) => a - b)
                        console.log("ls scroll: " + t.length + " frames in " + (t.length ? t[t.length - 1] - t[0] : 0) + " ms; gap median " + (gaps[gaps.length >> 1] || 0) + " ms, p95 " + (gaps[Math.floor(gaps.length * 0.95)] || 0) + " ms, max " + (gaps[gaps.length - 1] || 0) + " ms; content " + Math.round(lsf.contentHeight) + " px")
                        lsf.frameAt = []
                    }
                }
            }
            Timer {
                // (10 s after the command's done: its output streaming in isn't part of it.)
                interval: 10000
                running: nb.controller !== null && nb.controller.testEnv("LS_SCROLL") === "steps" && !lsf.src.running
                onTriggered: { lsf.frameAt = []; lsSteps.n = 0; lsSteps.start() }
            }
            Connections {
                target: lsSteps.running ? lsf.Window.window : null
                function onFrameSwapped() { lsf.frameAt.push(Date.now()) }
            }
            // (Test hook: TESSERA_TEST_LS_SCROLL scrolls an ls card to its end at 8 s; LS_DEBUG logs its size.)
            Timer {
                interval: 8000
                running: nb.controller !== null && (nb.controller.testEnv("LS_SCROLL") !== "" || lsc.debug)
                onTriggered: {
                    if (lsc.debug) console.log("ls card: view " + lsf.height + " of " + lsf.contentHeight + " (column " + lsc.implicitHeight + ")")
                    if (nb.controller.testEnv("LS_SCROLL") === "end") lsf.contentY = Math.max(0, lsf.contentHeight - lsf.height)
                }
            }
        Column {
            id: lsc
            readonly property var src: lsf.src
            width: lsf.width
            readonly property var sw: nb.shellWords((src.command || "").trim())
            readonly property bool isCd: sw.length > 0 && ["cd", "pushd", "popd", "z", "zi"].indexOf(sw[0].text) >= 0
            readonly property string home: nb.controller ? (nb.sshHost !== "" ? nb.homeOn(nb.sshHost) : nb.controller.homeDir()) : "~"
            readonly property string base: nb.localPath(src.cwd) || nb.shellDir
            readonly property var plan: {
                const plain = { single: base, groups: [], all: false, long: false, sort: "", reverse: false, foldersFirst: false, ignore: [], recursive: false, headers: false, selfOnly: false }
                // (cd: where it went, as the shell has it.)
                if (isCd) return Object.assign(plain, { single: nb.cwdAfter(src.cid) || home })
                const p = nb.lsPlan(sw.slice(1), base, home) || plain
                if (sw.length > 0 && sw[0].text === "ll") p.long = true
                if (sw.length > 0 && sw[0].text === "la") { p.long = true; p.all = true }
                return p
            }
            // (The folders shown whole, in order: -R puts each one's folders
            // right after it, as ls does; at most 200.)
            // (A model, added to in place: the panes there stay, with their
            // listings, as -R finds more.)
            ListModel { id: sections }
            property var have: ({})
            property bool listed: false   // (a pane's folder read: the card can show)
            function reset() {
                sections.clear(); have = {}
                if (plan.single !== "") { sections.append({ path: plan.single }); have[plan.single] = true }
            }
            // (Again only when the ls itself is different: the card's folder
            // being set as it runs, and the like, keep what's been found.)
            property string planKey: ""
            onPlanChanged: { const k = JSON.stringify(plan); if (k !== planKey) { planKey = k; reset() } }
            Component.onCompleted: { planKey = JSON.stringify(plan); reset() }
            // (Test hook: TESSERA_TEST_LS_DEBUG logs the plan and each pane added.)
            readonly property bool debug: nb.controller !== null && nb.controller.testEnv("LS_DEBUG") !== ""
            onSectionsCountChanged: if (debug) console.log("ls card: " + sections.count + " panes; plan " + JSON.stringify(plan))
            readonly property int sectionsCount: sections.count
            function addAfter(after, dirs) {
                if (debug) console.log("ls card: after " + after + " +" + dirs.length + " " + JSON.stringify(dirs.slice(0, 3)))
                let at = sections.count
                if (after !== "") for (let i = 0; i < sections.count; ++i) if (sections.get(i).path === after) { at = i + 1; break }
                for (const d of dirs.slice().sort()) {
                    if (have[d] || sections.count >= 200) continue
                    have[d] = true
                    sections.insert(at++, { path: d })
                }
            }
            // (Streaming: a pane is read when it comes within a screen of
            // the notebook's view, not before.)
            property int viewTick: 0
            Connections {
                target: list
                function onContentYChanged() { lsc.viewTick++ }
                function onHeightChanged() { lsc.viewTick++ }
            }
            // (What of an item shows: its top and bottom in its own
            // coordinates, within the card's view and the notebook's.)
            function viewOf(item) {
                const p = item.mapToItem(lsf, 0, 0).y, q = item.mapToItem(list, 0, 0).y
                return [Math.max(-p, -q), Math.min(lsf.height - p, list.height - q)]
            }
            function nearView(item, screens) {
                if (!item || !item.visible) return false
                // (Within `screens` (1) of what shows: the notebook's view, and the card's.)
                const n = screens || 1
                const p = item.mapToItem(list, 0, 0), q = item.mapToItem(lsf, 0, 0)
                return p.y < list.height * (n + 1) && p.y + item.height > -list.height * n
                    && q.y < lsf.height * (n + 1) && q.y + item.height > -lsf.height * n
            }
            function label(d) {
                const b = base.replace(/\/$/, "")
                return (d === b ? "." : d.startsWith(b + "/") ? d.slice(b.length + 1) : d) + ":"
            }
            Repeater {
                model: lsc.plan.groups
                delegate: LsPane {
                    required property var modelData
                    required property int index
                    card: lsc
                    width: lsc.width
                    showBar: index === 0
                    startDir: nb.onHost(modelData.dir)
                    onlyNames: modelData.names
                    namePatterns: modelData.patterns
                    flagAll: !!lsc.plan.all || !!modelData.all
                    hideDirs: !lsc.plan.selfOnly
                    collapseEmpty: !lsc.plan.selfOnly
                    onMatchedDirsChanged: if (!lsc.plan.selfOnly) lsc.addAfter("", matchedDirs.map(nb.localPath))
                }
            }
            Repeater {
                model: sections
                delegate: Column {
                    id: sec
                    required property string path
                    required property int index
                    readonly property string modelData: path
                    width: lsc.width
                    // (Made and read once it's come within a screen of the view;
                    // let go again past three, its height kept in its place: an
                    // ls * of a big folder, or an ls -R, kept every pane it had
                    // shown, hundreds of MB. The first, with the card's
                    // toolbar, stays.)
                    property bool reached: index === 0
                    // (Not read yet: a line's height, as an empty pane has.)
                    property real held: (nb.outputRow > 0 ? nb.outputRow : 18) + 8
                    property string lastView: ""
                    function check() {
                        try {
                            if (!reached && lsc.nearView(sec)) reached = true
                            else if (reached && index !== 0 && !lsc.nearView(sec, 3)) { if (!letGo.running) letGo.start() }
                            else letGo.stop()
                        } catch (e) {}   // (gone since: nothing)
                    }
                    // (Let go once it's stayed away 2 s: not while it's being
                    // scrolled past, when it'd cost frames.)
                    Timer { id: letGo; interval: 2000; onTriggered: { try { if (!lsc.nearView(sec, 3)) sec.reached = false } catch (e) {} } }
                    Connections { target: lsc; function onViewTickChanged() { sec.check() } }
                    onYChanged: Qt.callLater(check)
                    Component.onCompleted: Qt.callLater(check)
                    Text {
                        // (-R of one folder in the table: a tree, no heading needed.)
                        visible: lsc.plan.headers && !(lsc.plan.recursive && lsc.plan.single !== "" && sec.lastView === "details")
                        topPadding: 6.001
                        text: lsc.label(modelData)
                        color: Theme.textDim
                        font.family: nb.fontFamily
                        font.pointSize: nb.outputPointSize
                        renderType: Text.NativeRendering
                    }
                    Loader {
                        id: paneLoader
                        width: lsc.width
                        active: sec.reached
                        // (Until it's read again, the height it had. Its own
                        // height, not .height: a Loader sizes its item to itself.)
                        height: !item ? sec.held : item.listed ? item.implicitHeight : Math.max(item.implicitHeight, sec.held)
                        Connections {
                            target: paneLoader.item
                            function onImplicitHeightChanged() { if (paneLoader.item.listed) sec.held = paneLoader.item.implicitHeight }
                            function onListedChanged() { if (paneLoader.item.listed) sec.held = paneLoader.item.implicitHeight }
                            function onViewChanged() { sec.lastView = paneLoader.item.view }
                        }
                        onLoaded: sec.lastView = item.view
                        sourceComponent: secPaneComp
                    }
                    Component {
                        id: secPaneComp
                    LsPane {
                        card: lsc
                        width: lsc.width
                        // (One toolbar a card: the first pane's.)
                        showBar: sec.index === 0 && lsc.plan.groups.length === 0
                        startDir: nb.onHost(modelData)
                        // (ls -R: in the table, a tree with every folder open; in the
                        // columns, a pane for each folder after its own, as ls has it.
                        // Either way read as it comes near the view.)
                        expandAll: !!lsc.plan.recursive && view === "details"
                        onSubDirsChanged: if (lsc.plan.recursive && view !== "details") lsc.addAfter(modelData, subDirs.map(nb.localPath))
                        onViewChanged: if (lsc.plan.recursive && view !== "details") lsc.addAfter(modelData, subDirs.map(nb.localPath))
                    }
                    }
                }
            }
        }
        }
    }

    // A file card's language: a searchable list (Helix's hundreds), with
    // Automatic (by its name) and Plain text first.
    readonly property var syntaxLanguages: { try { return JSON.parse(controller.syntaxLanguages()) } catch (e) { return [] } }
    property int typeFor: -1
    function pickFileType(i, chip) {
        typeFor = i
        const p = chip.mapToItem(nb, 0, chip.height + 2)
        typePop.x = Math.max(4, Math.min(p.x, nb.width - typePop.width - 4))
        typePop.y = Math.min(p.y, nb.height - typePop.height - 4)
        typePop.open()
    }
    // (Test hook: TESSERA_TEST_VIEWLANG=<lang>: the last card's picked at 12 s.)
    Timer { interval: 12000; running: nb.controller !== null && nb.controller.testEnv("VIEWLANG") !== ""; onTriggered: { nb.typeFor = cells.count - 1; typePop.pick(nb.controller.testEnv("VIEWLANG")) } }
    Popup {
        id: typePop
        width: 260
        height: Math.min(380, typeList.contentHeight + typeFilter.height + 24)
        padding: 6
        topPadding: 6.001   // (off the half pixel: 130% scale smears native text there)
        background: Rectangle { radius: 8; color: Theme.mix(Theme.bg, Theme.fg, Theme.dark ? 0.08 : 0.04); border.color: Theme.divider }
        onOpened: { typeFilter.text = ""; typeFilter.forceActiveFocus() }
        readonly property var options: [["", nb.typeFor >= 0 && nb.typeFor < cells.count && nb.isTableFile(cells.get(nb.typeFor).viewPath) ? "Table (CSV/TSV)" : "Automatic (by its name)"], ["-", "Plain text"]].concat(nb.syntaxLanguages.filter(l => l[0] !== ""))
        readonly property var shown: options.filter(o => typeFilter.text === "" || (o[1] + " " + o[0]).toLowerCase().indexOf(typeFilter.text.toLowerCase()) >= 0)
        function pick(id) {
            if (nb.typeFor >= 0 && nb.typeFor < cells.count) { cells.setProperty(nb.typeFor, "viewLang", id); nb.touch() }
            typePop.close()
        }
        contentItem: Column {
            spacing: 4
            TextField {
                id: typeFilter
                width: parent.width
                placeholderText: "Search " + nb.syntaxLanguages.length + " languages"
                color: Theme.text
                font.pixelSize: 12
                background: Rectangle { radius: 6; color: Theme.bg; border.color: typeFilter.activeFocus ? Theme.accent : Theme.divider }
                Keys.onReturnPressed: if (typePop.shown.length > 0) typePop.pick(typePop.shown[0][0])
                Keys.onEscapePressed: typePop.close()
            }
            ListView {
                id: typeList
                width: parent.width
                height: Math.min(320, contentHeight)
                clip: true
                model: typePop.shown
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar {}
                MomentumWheel { flick: typeList }
                delegate: Rectangle {
                    required property var modelData
                    width: typeList.width
                    height: 24
                    radius: 5
                    readonly property bool picked: nb.typeFor >= 0 && nb.typeFor < cells.count && cells.get(nb.typeFor).viewLang === modelData[0]
                    color: th.hovered ? Theme.tabHover : picked ? Theme.mix(Theme.bg, Theme.accent, 0.25) : "transparent"
                    Text { x: 8; anchors.verticalCenter: parent.verticalCenter; anchors.verticalCenterOffset: 0.001; text: modelData[1]; color: Theme.text; font.pixelSize: 12; renderType: Text.NativeRendering }
                    HoverHandler { id: th; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: typePop.pick(modelData[0]) }
                }
            }
        }
    }

    function parseList(s) { try { return JSON.parse(s) } catch (e) { return [] } }
    function ago(ms) {
        const s = Math.max(0, Math.round(ms / 1000))
        return s < 60 ? s + " s" : s < 3600 ? Math.floor(s / 60) + " min " + (s % 60) + " s" : Math.floor(s / 3600) + " h " + Math.floor(s % 3600 / 60) + " min"
    }
    // ---- a card's details: what its programs ran with ----
    // Command line (typed, and as run), folder, user and environment: a shell
    // card's from shell integration, a tessh card's from its kernel, one per
    // program it ran.
    function execRecords(i) {
        const c = cells.get(i)
        let xs = []
        try { xs = JSON.parse(c.execs) } catch (e) {}
        if (xs.length === 0 && c.tid > 0 && view) {
            try { const x = JSON.parse(view.cellOutput(c.tid, "exec") || "null"); if (x) xs = [x] } catch (e) {}
        }
        // (Not reported: what the card itself knows.)
        if (xs.length === 0) xs = [{ command: c.source, cwd: c.cwd, missing: c.tid > 0 ? "shell" : "kernel" }]
        return xs
    }
    // (Test hook: TESSERA_TEST_NB_JOBS=<ms>: the Jobs list opened then.)
    Timer { interval: nb.controller ? +nb.controller.testEnv("NB_JOBS") || 1 : 1; running: nb.controller !== null && nb.controller.testEnv("NB_JOBS") !== ""; onTriggered: nb.setJobsView(true) }
    // (Test hook: TESSERA_TEST_NB_DETAILS=<n>[,ms]: the nth card's details (1 the first, -1 the last) at 14 s (or ms).)
    Timer {
        readonly property var arg: nb.controller ? nb.controller.testEnv("NB_DETAILS").split(",") : [""]
        interval: arg.length > 1 ? +arg[1] : 14000
        running: arg[0] !== ""
        onTriggered: { const n = +arg[0]; nb.showExec(n > 0 ? n - 1 : cells.count + n) }
    }
    function showExec(i) {
        if (i < 0 || i >= cells.count) return
        execPop.records = execRecords(i)
        execPop.sel = Math.max(0, execPop.records.length - 1)
        execPop.note = ""
        execPop.open()
        // (A shell that didn't report it, here on this computer: its process's
        // user and environment, as it started.)
        const r = execPop.records[0]
        if (r.missing === "shell" || (cells.get(i).tid > 0 && !r.env)) {
            if (sshHost === "" && shellPid > 0) {
                const want = execPop.records
                Async.call(controller, k => controller.processExec(k, shellPid), json => {
                    let x = null
                    try { x = JSON.parse(json || "null") } catch (e) {}
                    if (!x || execPop.records !== want) return
                    execPop.records = [Object.assign({}, r, { user: x.user, env: x.env })]
                    execPop.note = "This shell's integration is from before it reported each command's: this is the shell's own environment as it started (open a new tab or run exec $SHELL for each command's own)."
                })
            } else execPop.note = "This shell's integration is from before it reported each command's environment: open a new tab (or run exec $SHELL) to get it."
        } else if (r.missing === "kernel") execPop.note = "This kernel didn't report the programs it ran (it's from before it did): restart the kernel."
        if (controller && controller.testEnv("NB_DETAILS") !== "") console.log("nb details: card " + i + " " + JSON.stringify(execPop.rec).slice(0, 200))
    }
    Popup {
        id: execPop
        parent: nb
        property var records: []
        property int sel: 0
        property string note: ""
        readonly property var rec: records[sel] || ({})
        // (The words as run: the shell's expansion, or tessh's argv.)
        readonly property string ran: rec.argv ? rec.command : (rec.line || rec.command || "")
        readonly property var envs: {
            const f = envFilter.text.toLowerCase()
            const all = (rec.env || []).map(e => { const k = e.indexOf("="); return { k: e.substring(0, k), v: e.substring(k + 1) } })
            return f === "" ? all : all.filter(x => (x.k + "=" + x.v).toLowerCase().indexOf(f) >= 0)
        }
        x: Math.round((nb.width - width) / 2)
        y: 40
        width: Math.min(nb.width - 32, 820)
        height: Math.min(nb.height - 60, implicitHeight)
        padding: 10
        topPadding: 10.001   // (off the half pixel: 130% scale smears native text there)
        modal: false
        focus: true
        background: Rectangle { radius: 8; color: Theme.mix(Theme.bg, Theme.fg, Theme.dark ? 0.08 : 0.04); border.color: Theme.divider }
        onOpened: envFilter.text = ""
        // (Taller than the room: it scrolls, with a bar that stays while there's more.)
        contentItem: Flickable {
            id: execFlick
            clip: true
            implicitHeight: execCol.implicitHeight
            contentWidth: width
            contentHeight: execCol.implicitHeight
            boundsBehavior: Flickable.StopAtBounds
            interactive: false   // (the wheel and the bar scroll; a drag selects text)
            ScrollBar.vertical: ThemeBar { id: execBar; policy: execFlick.contentHeight > execFlick.height + 1 ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff }
            MomentumWheel { flick: execFlick }
            ColumnLayout {
                id: execCol
                width: execFlick.width - (execBar.policy === ScrollBar.AlwaysOn ? 14 : 0)
                spacing: 6
                RowLayout {
                    Layout.fillWidth: true
                    Text { text: "Details"; color: Theme.text; font.pixelSize: 13; font.weight: Font.DemiBold; Layout.fillWidth: true }
                    Chip { base: Theme.panel; label: "Close"; onClicked: execPop.close() }
                }
                // (A tessh cell that ran several programs: one at a time.)
                Flow {
                    Layout.fillWidth: true
                    visible: execPop.records.length > 1
                    spacing: 4
                    Repeater {
                        model: execPop.records
                        delegate: Chip {
                            required property var modelData
                            required property int index
                            base: index === execPop.sel ? Theme.mix(Theme.bg, Theme.accent, 0.3) : Theme.panel
                            label: (index + 1) + ". " + (modelData.cell ? "the cell" : (modelData.argv && modelData.argv[0] && modelData.argv[0][0]) || (modelData.command || "").split(" ")[0])
                            tip: modelData.command || ""
                            onClicked: execPop.sel = index
                        }
                    }
                }
                Text {
                    visible: execPop.note !== ""
                    Layout.fillWidth: true
                    text: execPop.note
                    wrapMode: Text.Wrap
                    color: Theme.textDim
                    font.pixelSize: 12
                    font.italic: true
                }
                GridLayout {
                    Layout.fillWidth: true
                    columns: 3
                    columnSpacing: 8
                    rowSpacing: 4
                    Text { text: execPop.rec.cell ? "Code (no programs)" : "Command line"; color: Theme.textDim; font.pixelSize: 12; Layout.alignment: Qt.AlignTop; topPadding: 3.001 }
                    // (Laid out and colored as treetop's process details: a line a
                    // word when it's long; Copy takes it as one line.)
                    TextEdit {
                        objectName: "execLine"
                        text: nb.controller && !execPop.rec.cell ? nb.controller.prettyCommand(execPop.ran, execPop.rec.argv ? JSON.stringify(execPop.rec.argv) : "", Theme.dark, String(Theme.text))
                                                                : execPop.ran.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/\n/g, "<br>")
                        readOnly: true; selectByMouse: true; wrapMode: TextEdit.WrapAnywhere; textFormat: TextEdit.RichText
                        color: Theme.text; selectionColor: Theme.accent; font.family: nb.fontFamily; font.pixelSize: 12
                        topPadding: 3.001; Layout.fillWidth: true
                    }
                    Chip { base: Theme.panel; label: "Copy"; Layout.alignment: Qt.AlignTop; onClicked: nb.copyText(execPop.ran) }
                    Text { text: "Typed"; color: Theme.textDim; font.pixelSize: 12; Layout.alignment: Qt.AlignTop; topPadding: 3.001; visible: typed.visible }
                    TextEdit {
                        id: typed; visible: !execPop.rec.argv && !!execPop.rec.line && execPop.rec.line !== execPop.rec.command; text: execPop.rec.command || ""
                        readOnly: true; selectByMouse: true; wrapMode: TextEdit.WrapAnywhere; textFormat: TextEdit.PlainText
                        color: Theme.text; selectionColor: Theme.accent; font.family: nb.fontFamily; font.pixelSize: 12
                        topPadding: 3.001; Layout.fillWidth: true
                    }
                    Item { visible: typed.visible; width: 1; height: 1 }
                    Text { text: "Folder"; color: Theme.textDim; font.pixelSize: 12; Layout.alignment: Qt.AlignTop; topPadding: 3.001 }
                    TextEdit {
                        text: execPop.rec.cwd || "—"
                        readOnly: true; selectByMouse: true; wrapMode: TextEdit.WrapAnywhere; textFormat: TextEdit.PlainText
                        color: Theme.text; selectionColor: Theme.accent; font.family: nb.fontFamily; font.pixelSize: 12
                        topPadding: 3.001; Layout.fillWidth: true
                    }
                    Chip { base: Theme.panel; label: "Copy"; Layout.alignment: Qt.AlignTop; onClicked: nb.copyText(execPop.rec.cwd || "") }
                    Text { text: "User"; color: Theme.textDim; font.pixelSize: 12; Layout.alignment: Qt.AlignTop; topPadding: 3.001 }
                    TextEdit {
                        text: execPop.rec.user || "—"
                        readOnly: true; selectByMouse: true; wrapMode: TextEdit.WrapAnywhere; textFormat: TextEdit.PlainText
                        color: Theme.text; selectionColor: Theme.accent; font.family: nb.fontFamily; font.pixelSize: 12
                        topPadding: 3.001; Layout.fillWidth: true
                    }
                    Item { width: 1; height: 1 }
                }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6
                    Text { text: "Environment" + (execPop.rec.env ? " (" + execPop.rec.env.length + ")" : ": not reported"); color: Theme.textDim; font.pixelSize: 12 }
                    TextField {
                        id: envFilter
                        visible: !!execPop.rec.env
                        Layout.preferredWidth: 240
                        placeholderText: "Filter"
                        color: Theme.text
                        font.pixelSize: 12
                        background: Rectangle { radius: 5; color: Theme.bg; border.color: envFilter.activeFocus ? Theme.accent : Theme.divider }
                        Keys.onEscapePressed: execPop.close()
                    }
                    Item { Layout.fillWidth: true }
                    Chip { base: Theme.panel; label: "Copy all"; visible: !!execPop.rec.env; onClicked: nb.copyText(execPop.envs.map(x => x.k + "=" + x.v).join("\n") + "\n") }
                }
                ListView {
                    id: envList
                    Layout.fillWidth: true
                    Layout.preferredHeight: Math.min(contentHeight, Math.max(120, nb.height - 340))
                    visible: !!execPop.rec.env
                    clip: true
                    model: execPop.envs
                    boundsBehavior: Flickable.StopAtBounds
                    ScrollBar.vertical: ThemeBar { policy: envList.contentHeight > envList.height + 1 ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff }
                    MomentumWheel { flick: envList }
                    delegate: Row {
                        required property var modelData
                        width: envList.width - 12
                        spacing: 8
                        Text {
                            topPadding: 2.001
                            width: Math.min(240, envList.width * 0.3)
                            text: modelData.k
                            elide: Text.ElideRight
                            color: nb.ansi(4, "#61afef")
                            font.family: nb.fontFamily
                            font.pixelSize: 12
                            font.weight: Font.DemiBold
                        }
                        TextEdit {
                            topPadding: 2.001
                            width: parent.width - Math.min(240, envList.width * 0.3) - 8
                            text: modelData.v
                            readOnly: true; selectByMouse: true; wrapMode: TextEdit.WrapAnywhere
                            textFormat: TextEdit.PlainText
                            color: Theme.text; selectionColor: Theme.accent
                            font.family: nb.fontFamily
                            font.pixelSize: 12
                        }
                    }
                }
        }
        }
    }

    function isTableFile(p) { return /\.(csv|tsv|tab)$/i.test(p) }
    // ---- a CSV or TSV file card: a table ----
    Component {
        id: tableCardView
        CsvTable {
            readonly property var src: parent
            anchors.fill: parent
            onSaveAsRequested: { nb.saveAsCell = nb.indexOf(src.cid); fileSaveDialog.currentFolder = nb.saveFolder(src.viewPath); fileSaveDialog.open() }
            controller: nb.controller
            path: src.viewPath
            fontFamily: nb.fontFamily
            pointSize: nb.outputPointSize
            themeData: nb.themeData
        }
    }

    // ---- a file card: the file in Tessera's viewer ----
    Component {
        id: fileCardView
        FileView {
            id: fcv
            readonly property var src: parent
            anchors.fill: parent
            // A Markdown file: drawn as a page over it (⋯ → Show the source:
            // its text, highlighted; Edit shows the text too).
            // (A picture, a link from a Markdown file followed here: shown as one.)
            readonly property bool picture: nb.isPictureFile(path) && !editing && !inTerm
            readonly property bool mdRendered: picture || nb.isMarkdownFile(path) && (langOverride === "" || langOverride === "markdown") && !editing && !inTerm && nb.kinds[src.cid] !== "mdtext"
            fullHeight: picture
            property string mdText: ""
            function readMd() {
                if (picture) { mdText = "![" + path.replace(/^.*\//, "") + "](" + encodeURI(path.replace(/^.*\//, "")) + ")"; return }
                if (!mdRendered || !nb.controller) return
                const p = path
                Async.call(nb.controller, k => nb.controller.readTextFile(k, p), r => { try { const o = JSON.parse(r); if (p === fcv.path) fcv.mdText = o.text || "" } catch (e) {} })
            }
            // (Once the bindings have caught up with the new path: read at
            // once, they could still say what the last file was.)
            onMdRenderedChanged: Qt.callLater(readMd)
            onPathChanged: Qt.callLater(readMd)
            Component.onCompleted: readMd()
            Loader {
                id: mdLoader
                anchors.fill: parent
                z: 20
                active: fcv.mdRendered
                sourceComponent: markdownPage
                onLoaded: {
                    item.md = Qt.binding(() => fcv.mdText)
                    item.baseDir = Qt.binding(() => fcv.path.replace(/\/[^/]*$/, ""))
                    item.baseFile = Qt.binding(() => fcv.path.startsWith("ssh://") ? "" : fcv.path)
                    item.scrolls = true
                    item.inPlace = true
                    item.pendingAnchor = nb.fileAnchors[fcv.src.cid] || ""
                    if (nb.fileAnchors[fcv.src.cid] !== undefined) Qt.callLater(nb.takeAnchor, fcv.src.cid)
                    item.linkClicked.connect(u => nb.followFileLink(fcv.src.cid, u, item))
                }
                // (A link to a part of another Markdown file: scrolled to once it's drawn.)
                Connections {
                    target: nb
                    function onFileAnchorsChanged() {
                        const a = nb.fileAnchors[fcv.src.cid]
                        if (a !== undefined && mdLoader.item) { mdLoader.item.pendingAnchor = a; nb.takeAnchor(fcv.src.cid) }
                    }
                }
            }
            controller: nb.controller
            path: src.viewPath
            langOverride: src.viewLang
            pretty: !!(nb.fileViews[src.cid] || {}).pretty
            editorKeys: nb.editorKeys
            // (Saved under another name: the card shows that file now.)
            onSavedAs: (p) => { const i = nb.indexOf(src.cid); if (i >= 0) { cells.setProperty(i, "viewPath", p); cells.setProperty(i, "source", p); nb.touch() } }
            fontFamily: nb.fontFamily
            pointSize: nb.outputPointSize
            themeData: nb.themeData
            property int rev: nb.fileRev
            onRevChanged: { reload(); readMd() }
        }
    }

    // ---- env: the variables, to edit (each change runs export/unset) ----
    Component {
        id: envView
        Column {
            id: ev
            readonly property var src: parent
            property string filter: ""
            readonly property var vars: {
                src.tick
                const out = []
                const text = nb.view ? nb.view.cellOutput(src.tid, "text") : ""
                for (let l of text.split("\n")) {
                    l = l.replace(/^(declare -x|typeset -x|export)\s+/, "")
                    const i = l.indexOf("=")
                    if (i <= 0 || !/^[A-Za-z_][A-Za-z0-9_]*$/.test(l.substring(0, i))) continue
                    let v = l.substring(i + 1)
                    if (/^".*"$/.test(v) || /^'.*'$/.test(v)) v = v.slice(1, -1)
                    out.push({ k: l.substring(0, i), v: v })
                }
                out.sort((a, b) => a.k.localeCompare(b.k))
                const f = filter.toLowerCase()
                return f === "" ? out : out.filter(x => (x.k + "=" + x.v).toLowerCase().indexOf(f) >= 0)
            }
            spacing: 4
            topPadding: 4
            Row {
                spacing: 6
                width: parent.width
                TextField {
                    width: Math.min(260, parent.width / 3)
                    placeholderText: "Filter"
                    color: Theme.text
                    font.pixelSize: 12
                    background: Rectangle { radius: 5; color: Theme.bg; border.color: parent.activeFocus ? Theme.accent : Theme.divider }
                    onTextChanged: ev.filter = text
                }
                TextField {
                    id: newVar
                    width: Math.min(360, parent.width / 2)
                    placeholderText: "NEW_NAME=value, Enter to set"
                    color: Theme.text
                    font.family: nb.fontFamily
                    font.pixelSize: 12
                    background: Rectangle { radius: 5; color: Theme.bg; border.color: parent.activeFocus ? Theme.accent : Theme.divider }
                    onAccepted: {
                        const i = text.indexOf("=")
                        if (i > 0) { nb.commandRequested("export " + text.substring(0, i) + "=" + nb.shq(text.substring(i + 1))); text = "" }
                    }
                }
            }
            Repeater {
                model: ev.vars
                delegate: Row {
                    required property var modelData
                    width: ev.width
                    spacing: 8
                    Text { topPadding: 0.001;
                        width: Math.min(240, ev.width * 0.3)
                        anchors.verticalCenter: parent.verticalCenter
                        text: modelData.k
                        elide: Text.ElideRight
                        color: nb.ansi(4, "#61afef")
                        font.family: nb.fontFamily
                        font.pixelSize: 12
                        font.weight: Font.DemiBold
                        renderType: Text.NativeRendering
                    }
                    TextField {
                        id: vf
                        width: ev.width - Math.min(240, ev.width * 0.3) - 40
                        height: 22
                        text: modelData.v
                        color: Theme.text
                        font.family: nb.fontFamily
                        font.pixelSize: 12
                        padding: 3
                        background: Rectangle { radius: 4; color: vf.activeFocus ? Theme.bg : "transparent"; border.color: vf.activeFocus ? Theme.accent : "transparent" }
                        Component.onCompleted: cursorPosition = 0
                        onActiveFocusChanged: if (!activeFocus) cursorPosition = 0
                        // (Enter: export it with the new value.)
                        onAccepted: if (text !== modelData.v) nb.commandRequested("export " + modelData.k + "=" + nb.shq(text))
                    }
                    Text { topPadding: 0.001;
                        anchors.verticalCenter: parent.verticalCenter
                        text: "×"
                        color: xh.hovered ? nb.ansi(1, "#e06c75") : Theme.textDim
                        font.pixelSize: 14
                        renderType: Text.NativeRendering
                        HoverHandler { id: xh; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: nb.commandRequested("unset " + modelData.k) }
                        ToolTip.visible: xh.hovered
                        ToolTip.text: "unset " + modelData.k
                    }
                }
            }
        }
    }
    Component {
        id: plainView
        Flickable {
            id: pf
            readonly property var src: parent
            interactive: false
            implicitHeight: Math.max(16, pt.implicitHeight + 8)
            contentHeight: pt.implicitHeight + 8
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: pf.contentHeight > pf.height ? ScrollBar.AlwaysOn : ScrollBar.AsNeeded }
            MomentumWheel { flick: pf }
            OutText {
                id: pt
                y: 4
                width: pf.width - 12
                wrapMode: TextEdit.Wrap
                textFormat: TextEdit.RichText
                text: { pf.src.tick; return nb.view ? nb.tightText(nb.view.cellOutput(pf.src.tid, "text_tail")) : "" }
            }
        }
    }
    Component {
        id: diffView
        Flickable {
            id: df
            readonly property var src: parent
            interactive: false
            implicitHeight: Math.max(16, dt.implicitHeight + 8)
            contentHeight: dt.implicitHeight + 8
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: df.contentHeight > df.height ? ScrollBar.AlwaysOn : ScrollBar.AsNeeded }
            MomentumWheel { flick: df }
            OutText {
                id: dt
                y: 4
                width: df.width - 12
                textFormat: TextEdit.RichText
                wrapMode: TextEdit.WrapAnywhere
                text: {
                    df.src.tick
                    const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/ /g, "&nbsp;")
                    return (nb.view ? nb.view.cellOutput(df.src.tid, "text_tail") : "").split("\n").map(l =>
                        l.startsWith("+") && !l.startsWith("+++") ? "<font color='" + nb.ansi(2, "#98c379") + "'>" + esc(l) + "</font>"
                        : l.startsWith("-") && !l.startsWith("---") ? "<font color='" + nb.ansi(1, "#e06c75") + "'>" + esc(l) + "</font>"
                        : l.startsWith("@@") ? "<font color='" + nb.ansi(6, "#56b6c2") + "'>" + esc(l) + "</font>" : esc(l)).join("<br>")
                }
            }
        }
    }
    Component {
        id: richView
        RichViewer {
            readonly property var src: parent
            embedded: true
            maxHeight: 100000
            kind: src.kind
            text: { src.tick; return nb.view ? nb.view.cellOutput(src.tid, "text") : "" }
            fontFamily: nb.fontFamily
            themeData: nb.themeData
        }
    }
    Component {
        id: imageView
        Item {
            readonly property var src: parent
            implicitHeight: (pic.sourceSize.height > 0 ? pic.sourceSize.height * Math.min(1, width / pic.sourceSize.width) : 100) + 8
            Image {
                id: pic
                anchors.fill: parent
                anchors.topMargin: 4
                anchors.bottomMargin: 4
                fillMode: Image.PreserveAspectFit
                horizontalAlignment: Image.AlignLeft
                source: { const b = nb.view ? nb.view.cellOutput(parent.src.tid, "image") : ""; return b !== "" ? "data:image/png;base64," + b : "" }
            }
        }
    }
    Component {
        id: markdownView
        // A command's Markdown (cat README.md): relative pictures from the
        // file's folder.
        Item {
            id: mv
            readonly property var src: parent
            implicitHeight: page.implicitHeight
            function baseDir() {
                const cwd = src.cwd || "/"
                const f = (src.command || "").trim().split(/\s+/).pop()
                if (!/\.(md|markdown|mdx)$/i.test(f) || f.indexOf("/") < 0) return cwd
                let d = f.replace(/\/[^/]*$/, "")
                if (d.startsWith("~")) d = (nb.controller ? nb.controller.homeDir() : "") + d.slice(1)
                return d.startsWith("/") ? d : cwd + "/" + d
            }
            Loader {
                id: page
                anchors.fill: parent
                sourceComponent: markdownPage
                onLoaded: {
                    item.html = Qt.binding(() => { mv.src.tick; return nb.view ? nb.view.cellOutput(mv.src.tid, "markdown") : "" })
                    item.baseDir = Qt.binding(() => mv.baseDir())
                    item.asText = Qt.binding(() => mv.src.kind === "mdtext")
                    item.scrolls = true
                }
            }
        }
    }
    Component {
        id: htmlView
        WebEngineView {
            id: web
            readonly property var src: parent
            // (Shown again by the desktop, or the window back in use: the page
            // drawn afresh, now and once more shortly after; Theme.redrawWeb.)
            Connections {
                target: web.Window.window
                ignoreUnknownSignals: true
                function onReexposed() { Theme.redrawWeb(web); webKick.restart() }
                function onActiveChanged() { if (web.Window.window && web.Window.window.active) { Theme.redrawWeb(web); webKick.restart() } }
            }
            Timer { id: webKick; interval: 400; onTriggered: Theme.redrawWeb(web) }
            implicitHeight: 360
            backgroundColor: "white"
            // Pages may not reach local files or run plugins.
            settings.localContentCanAccessFileUrls: false
            settings.pluginsEnabled: false
            Component.onCompleted: loadHtml(nb.view ? nb.view.cellOutput(src.tid, "text") : "", "about:blank")
            onLoadingChanged: (r) => {
                if (r.status === WebEngineView.LoadSucceededStatus)
                    runJavaScript("Math.ceil(document.body ? document.body.getBoundingClientRect().height + 24 : 0)", (h) => { if (h > 0) web.implicitHeight = Math.max(60, h) })
            }
            WebKicker {}
            onNewWindowRequested: (req) => Qt.openUrlExternally(req.requestedUrl)
        }
    }
    // Markdown drawn as a page, in the theme's colors (scripts never run):
    // `md` (Markdown) or `html` (already made), pictures from baseDir.
    Component {
        id: markdownPage
        WebEngineView {
            id: mp
            property string md: ""
            // (Shown again by the desktop, or the window back in use: the page
            // drawn afresh, now and once more shortly after; Theme.redrawWeb.)
            Connections {
                target: mp.Window.window
                ignoreUnknownSignals: true
                function onReexposed() { Theme.redrawWeb(mp); mpKick.restart() }
                function onActiveChanged() { if (mp.Window.window && mp.Window.window.active) { Theme.redrawWeb(mp); mpKick.restart() } }
            }
            Timer { id: mpKick; interval: 400; onTriggered: Theme.redrawWeb(mp) }
            property string html: ""
            property string baseDir: ""
            // (A file's page: links resolve from the file itself, so #part
            // links stay on it.)
            property string baseFile: ""
            property bool asText: false
            property bool scrolls: false    // its own scrollbar (an output), or as tall as it is (a cell)
            // (A file card's page: links to files go to linkClicked, to open
            // in the card; others open outside.)
            property bool inPlace: false
            property string pendingAnchor: ""
            signal linkClicked(url u)
            // To a #part: the element with that id or name, else the heading
            // whose GitHub-style slug it is ("" = the top).
            function scrollTo(frag) {
                runJavaScript("(function(f){try{f=decodeURIComponent(f)}catch(x){}f=f.toLowerCase();var e=f?(document.getElementById(f)||document.getElementsByName(f)[0]):null;"
                              + "if(!e&&f){var hs=document.querySelectorAll('h1,h2,h3,h4,h5,h6');for(var i=0;i<hs.length;i++){var s=hs[i].textContent.trim().toLowerCase().replace(/[^\\w\\- ]+/g,'').replace(/ /g,'-');if(s===f){e=hs[i];break}}}"
                              + "if(e)e.scrollIntoView();else window.scrollTo(0,0)})(" + JSON.stringify(frag || "") + ")", WebEngineScript.ApplicationWorld)
            }
            implicitHeight: 40
            backgroundColor: "transparent"
            settings.javascriptEnabled: false
            settings.pluginsEnabled: false
            settings.localContentCanAccessFileUrls: true
            settings.localContentCanAccessRemoteUrls: true
            settings.showScrollBars: scrolls
            function show() {
                if (!nb.controller) return
                const body = md !== "" ? nb.controller.markdownHtml(md) : html
                loadHtml("<!doctype html><html><head><meta charset='utf-8'><style>" + nb.markdownCss(asText) + (scrolls ? "" : "body{margin:4px 10px;overflow:hidden}") + "</style></head><body>" + body + "</body></html>",
                         baseFile !== "" ? "file://" + encodeURI(baseFile) : "file://" + (baseDir || "/") + "/")
            }
            Timer { id: again; interval: 60; onTriggered: mp.show() }
            WebKicker {}
            onMdChanged: again.restart()
            onHtmlChanged: again.restart()
            onAsTextChanged: again.restart()
            onBaseDirChanged: again.restart()
            onBaseFileChanged: again.restart()
            Component.onCompleted: again.restart()
            // (Its height: measured a few times as it lays out, fonts and pictures coming in.)
            onLoadingChanged: (r) => {
                if (r.status !== WebEngineView.LoadSucceededStatus) return
                measure.n = 0; measure.start()
                if (pendingAnchor !== "") { const a = pendingAnchor; pendingAnchor = ""; scrollTo(a) }
            }
            onContentsSizeChanged: if (contentsSize.height > 0) mp.implicitHeight = Math.max(24, Math.ceil(contentsSize.height))
            Timer {
                id: measure
                interval: 80
                repeat: true
                property int n: 0
                onTriggered: {
                    mp.runJavaScript("Math.ceil(document.body.getBoundingClientRect().bottom + parseFloat(getComputedStyle(document.body).marginBottom || 0))", (h) => { if (h > 0) mp.implicitHeight = Math.max(24, h) })
                    if (++n > 12) stop()
                }
            }
            onNewWindowRequested: (req) => Qt.openUrlExternally(req.requestedUrl)
            onNavigationRequested: (req) => {
                // (Links open in the browser, not in the cell; a #part of
                // this page scrolls to it; a file card's file links open in
                // the card.)
                if (req.navigationType !== WebEngineNavigationRequest.LinkClickedNavigation) return
                req.reject()
                const u = String(req.url), h = u.indexOf("#")
                const here = baseFile !== "" ? "file://" + encodeURI(baseFile) : "file://" + (baseDir || "/") + "/"
                if (h >= 0 && (u.substring(0, h) === here || u.substring(0, h) === "about:blank")) { scrollTo(u.substring(h + 1)); return }
                if (inPlace && u.startsWith("file://")) { linkClicked(req.url); return }
                Qt.openUrlExternally(req.url)
            }
        }
    }

    // A browser view drawn afresh (it could stay black after the desktop
    // hid the window and showed it again unfocused): kicked when the window
    // is shown again, when the app is in use again (twice, a little apart),
    // and now and then while it isn't. An invisible layer over the page has
    // its opacity changed and back, which composites the whole page anew,
    // with no change of size (no flicker). (As Almanac's message pane.)
    component WebKicker: Item {
        id: kicker
        readonly property var web: parent
        property int passes: 0
        function kickNow() {
            if (!web || !web.visible) return
            web.runJavaScript("(function(d){if(!d||!document.body)return;var k=document.getElementById('tessera-kick');if(!k){k=document.createElement('div');k.id='tessera-kick';"
                              + "k.style.cssText='position:fixed;left:0;top:0;right:0;bottom:0;pointer-events:none;background:rgba(0,0,0,0.002);opacity:1;will-change:opacity;z-index:2147483647';document.body.appendChild(k)}"
                              + "k.style.opacity='0.999';d.style.outline='0 solid transparent';requestAnimationFrame(function(){k.style.opacity='1';d.style.outline=''})})(document.documentElement)",
                              WebEngineScript.ApplicationWorld)
            web.update()
        }
        function kick() { passes = 2; pass.interval = 50; pass.restart() }
        Timer { id: pass; interval: 50; onTriggered: { kicker.kickNow(); if (--kicker.passes > 0) { interval = 350; restart() } } }
        Connections { target: kicker.Window.window; ignoreUnknownSignals: true; function onReexposed() { kicker.kick() } }
        Connections { target: Qt.application; function onStateChanged() { if (Qt.application.state === Qt.ApplicationActive) kicker.kick() } }
        Timer { interval: 15000; repeat: true; running: kicker.web.visible && !!kicker.Window.window && !kicker.Window.window.active; onTriggered: kicker.kickNow() }
    }

    // ---- a Jupyter cell's outputs ----------------------------------------------------------
    Component {
        id: jupyterOutputs
        Flickable {
            id: jf
            readonly property var src: parent
            interactive: false
            implicitHeight: oc.height + 4
            contentHeight: oc.height + 4
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: jf.contentHeight > jf.height ? ScrollBar.AlwaysOn : ScrollBar.AsNeeded }
            MomentumWheel { flick: jf }
            // stdout and stderr together (in order, marked in the margin), or
            // one at a time: the card's choice (nb.streamViews).
            readonly property bool both: jf.src.outs.some(o => o.output_type === "stream" && o.name === "stdout")
                                         && jf.src.outs.some(o => (o.output_type === "stream" && o.name === "stderr") || o.output_type === "error")
            // (TESSERA_TEST_STREAM_VIEW: the tab cards start on, for tests.)
            readonly property string pick: both ? (nb.streamViews[jf.src.cid] || (nb.controller ? nb.controller.testEnv("STREAM_VIEW") : "") || "all") : "all"
            readonly property var shown: pick === "all" ? jf.src.outs
                : jf.src.outs.filter(o => pick === "stderr" ? (o.output_type === "error" || (o.output_type === "stream" && o.name === "stderr"))
                                                            : !(o.output_type === "error" || (o.output_type === "stream" && o.name === "stderr")))
            Column {
                id: oc
                y: 2
                width: jf.width - 10
                spacing: 4
                Row {
                    visible: jf.both
                    spacing: 4
                    Repeater {
                        model: [["all", "All"], ["stdout", "stdout"], ["stderr", "stderr"]]
                        delegate: Chip {
                            required property var modelData
                            base: jf.pick === modelData[0] ? Theme.mix(Theme.panel, Theme.accent, 0.35) : Theme.panel
                            label: modelData[1]
                            tip: modelData[0] === "all" ? "Both, in the order they came (stderr marked red)" : "Only " + modelData[1]
                            onClicked: nb.setStreamView(jf.src.cid, modelData[0])
                        }
                    }
                }
                Repeater {
                    model: jf.shown
                    delegate: Loader {
                        required property var modelData
                        width: oc.width
                        property var out: modelData
                        sourceComponent: {
                            const o = modelData
                            if (o.output_type === "stream" || o.output_type === "error") return textOut
                            if ((o.data || {})["application/vnd.tessh.tree+json"] !== undefined) return treeOut
                            const m = nb.bestMime(o.data || {})
                            if (m === "image/png" || m === "image/jpeg" || m === "image/gif") return imageOut
                            if (m === "text/html" || m === "image/svg+xml") return htmlOut
                            if (m === "text/markdown") return markdownOut
                            return textOut
                        }
                    }
                }
                Text { topPadding: 0.001;
                    visible: jf.src.outs.length === 0
                    text: jf.src.running ? "" : "(no output)"
                    color: Theme.textDim
                    font.pixelSize: 11
                    // (A line of output's room, so the first line doesn't grow the card.)
                    height: Math.max(implicitHeight, nb.outputRow + 8)
                    verticalAlignment: Text.AlignVCenter
                }
            }
        }
    }
    Component {
        id: textOut
        // stdout/stderr, a traceback, a value's text: with its colors.
        Rectangle {
            id: tbox
            readonly property var o: parent ? parent.out : ({})
            readonly property bool bad: o.output_type === "error" || (o.output_type === "stream" && o.name === "stderr")
            readonly property bool stream: o.output_type === "stream" || o.output_type === "error"
            implicitHeight: tv.implicitHeight + 8
            height: implicitHeight
            color: "transparent"
            radius: 4
            // (Where it came from, in the margin: stderr and errors red, stdout plain.)
            Rectangle {
                visible: tbox.stream
                width: 3
                height: parent.height
                radius: 1.5
                color: tbox.bad ? nb.ansi(1, "#e06c75") : Theme.divider
            }
            Flickable {
                id: tf
                interactive: false
                anchors.fill: parent
                anchors.margins: 4
                anchors.leftMargin: tbox.stream ? 10 : 4
                contentWidth: Math.max(width, tv.implicitWidth)
                contentHeight: tv.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.horizontal: ScrollBar {}
                OutText {
                    id: tv
                    textFormat: TextEdit.RichText
                    text: {
                        const o = tbox.o
                        if (!o) return ""
                        if (o.output_type === "stream") return nb.tailColored((o.text || "").replace(/\n$/, ""))
                        if (o.output_type === "error") return nb.colored((o.traceback || []).join("\n") || (o.ename + ": " + o.evalue))
                        const d = o.data || {}
                        const t = d["text/plain"] !== undefined ? d["text/plain"]
                                : d["application/json"] !== undefined ? JSON.stringify(d["application/json"], null, 2)
                                : d["text/latex"] !== undefined ? d["text/latex"]
                                : d["application/vnd.jupyter.widget-view+json"] !== undefined ? "(an interactive widget: not shown here)"
                                : "(" + Object.keys(d).join(", ") + ")"
                        return nb.tailColored(t)
                    }
                }
            }
        }
    }
    Component {
        id: treeOut
        // A tessh value: lists, dicts and records that fold (▸/▾).
        Flickable {
            id: trf
            readonly property var o: parent ? parent.out : ({})
            interactive: false
            implicitHeight: vtree.implicitHeight + 8
            height: implicitHeight
            contentWidth: Math.max(width, vtree.implicitWidth + 8)
            contentHeight: vtree.implicitHeight + 8
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.horizontal: ScrollBar {}
            ValueTree {
                id: vtree
                x: 0
                y: 4
                colored: nb.colored
                fontFamily: nb.fontFamily
                pointSize: nb.outputPointSize
                node: (trf.o.data || {})["application/vnd.tessh.tree+json"] || ({})
            }
        }
    }
    Component {
        id: imageOut
        Item {
            readonly property var o: parent ? parent.out : ({})
            readonly property string mime: nb.bestMime(o.data || {})
            implicitHeight: pic.status === Image.Ready ? Math.min(pic.sourceSize.height, pic.sourceSize.height * width / Math.max(1, pic.sourceSize.width)) + 4 : 40
            height: implicitHeight
            Image {
                id: pic
                width: Math.min(parent.width, sourceSize.width)
                height: parent.height - 4
                fillMode: Image.PreserveAspectFit
                horizontalAlignment: Image.AlignLeft
                smooth: true
                mipmap: true
                source: o.data ? "data:" + mime + ";base64," + String(o.data[mime]).replace(/\s/g, "") : ""
            }
        }
    }
    Component {
        id: htmlOut
        // HTML (tables, plots) and SVG in a browser view; links open outside.
        WebEngineView {
            id: web
            readonly property var o: parent ? parent.out : ({})
            // (Shown again by the desktop, or the window back in use: the page
            // drawn afresh, now and once more shortly after; Theme.redrawWeb.)
            Connections {
                target: web.Window.window
                ignoreUnknownSignals: true
                function onReexposed() { Theme.redrawWeb(web); webKick.restart() }
                function onActiveChanged() { if (web.Window.window && web.Window.window.active) { Theme.redrawWeb(web); webKick.restart() } }
            }
            Timer { id: webKick; interval: 400; onTriggered: Theme.redrawWeb(web) }
            implicitHeight: 60
            height: implicitHeight
            backgroundColor: Theme.bg
            settings.localContentCanAccessFileUrls: false
            settings.pluginsEnabled: false
            settings.showScrollBars: true
            Component.onCompleted: {
                const d = o.data || {}
                loadHtml(nb.htmlPage(d["text/html"] !== undefined ? d["text/html"] : d["image/svg+xml"]), "about:blank")
            }
            WebKicker {}
            onLoadingChanged: (r) => { if (r.status === WebEngineView.LoadSucceededStatus) measure.start() }
            // (Plots draw after loading: measured again shortly.)
            Timer {
                id: measure
                interval: 60
                repeat: true
                property int n: 0
                onTriggered: {
                    web.runJavaScript("Math.ceil(document.documentElement.scrollHeight)", (h) => { if (h > 0) web.implicitHeight = Math.min(900, Math.max(24, h)) })
                    if (++n > 20) { stop(); n = 0 }
                }
            }
            onNewWindowRequested: (req) => Qt.openUrlExternally(req.requestedUrl)
            onNavigationRequested: (req) => {
                if (req.navigationType === WebEngineNavigationRequest.LinkClickedNavigation) { req.reject(); Qt.openUrlExternally(req.url) }
            }
        }
    }
    Component {
        id: markdownOut
        Loader {
            readonly property var o: parent ? parent.out : ({})
            height: item ? item.implicitHeight : 40
            sourceComponent: markdownPage
            onLoaded: { item.md = o.data ? nb.joined(o.data["text/markdown"]) : ""; item.baseDir = nb.folder; item.asText = nb.markdownStyle === "text" }
        }
    }
}
