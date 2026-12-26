# A gate in Managr instead of a helper per mod

2026-12-24. Research for a decision, not a decision. It challenges Robb's idea
and then designs the safest version of it. It reverses parts of 0016 and 0021
if it's taken.

## The idea, in one paragraph

macOS knows only one app, Managr. You approve Managr once for each macOS
permission, and Managr makes privileged calls for every mod. A mod you added
(in `~/.config/managr/mods`, Edit a Copy included) meets Managr's own consent
card the first time it uses a capability. The card shows the mod, what it
wants and its declared reason, with Allow, Allow Once and Don't Allow. Managr
lists what it does for each mod, and you can revoke any grant there.
Manifests say more: what data, how it's used, whether it leaves the Mac, how
often. Built-in mods skip the gate. Mods' helper apps go away.

## Verdict, first

**Less safe than the helpers in two specific ways, safer in three, and about
as safe against the threat that actually matters today.** Only take it with
the conditions below.

- **Less safe:**
  - **The consent stops being enforced by macOS.** Today a mod you add can't
    use Automation, Calendars, Screen Recording or Location until macOS
    itself asks. macOS draws that prompt (a mod can't fake it) and keeps the
    answer in TCC's database (SIP protects it). Under the gate, the prompt is
    Managr's, the store is a file of yours, and the enforcement is Managr's
    Rust code, in the process where the mod's JavaScript already runs. The
    gate is only as good as that code and that file.
  - **Managr becomes a bigger confused deputy.** Today Managr holds only what
    the built-in mods need. Under the gate, Managr holds the union of
    everything any mod ever wanted. A bug in the gate, or a forged grant,
    then reaches all of it, and macOS never asks again.
- **Safer:**
  - **Coverage.** Today the helpers cover only what macOS guards. Plenty that
    macOS doesn't guard, or that Managr already holds, is open to every mod
    you add, with no capability and no consent (details in
    [What the helpers really isolate](#what-the-helpers-really-isolate)). A
    gate can cover all of it. The helpers can't.
  - **Binding to code.** A macOS grant to "Managr Foo" survives any edit to
    Foo's `main.js`, because the helper's signature doesn't cover your mod's
    files. A gate can bind a grant to the mod's content hash.
  - **Honest UX.** Revoking takes effect at once, Allow Once becomes
    possible, and the card can tell you what really happens to the data.
    Today, revoking means a System Settings pane that names helper bundles.
- **The threat that matters today** is a sloppy or over-reaching mod, often
  written by an AI, that you put in your folder yourself. It isn't an
  attacker who already runs code as you. Against that threat, a well-built
  gate is as good as the helpers, and probably better, because it can also
  cover what they miss.

So: **yes, with three conditions.**

1. Grants are stored outside `~/.config/managr` and sealed with a key in the
   Keychain.
2. The consent card can't be drawn, covered or embedded by any mod.
3. The capabilities that are code execution in all but name (`runCode`,
   `automation:*`, Terminal, iTerm2, System Events, Shortcuts and Script
   Editor) are refused for mods you add, or keep a helper. They're never
   behind a click on Managr's card.

## How mods run today

Read from `app/src/privileged.rs`, `broker.rs`, `helper_app.rs`,
`script_check.rs`, `bus.rs`, `mods/mod.rs`, `mods/manifest.rs`, `embed.rs`,
`mods/host/*` and decisions 0016, 0021, 0022, 0032 and 0033.

### Where a mod's JavaScript runs

Every mod's JS runs on herdr-shell's QuickJS runtime **inside Managr's own
process**, built-ins and yours alike, on the main thread with GPUI. A mod
running as a tile runs in that tile's process: a clone of Managr's program,
signed with Managr's certificate. A mod's helper runs no JS at all
(`broker::run` only answers JSON requests).

herdr's `Policy` per mod (`mods/mod.rs::policy`) gives each mod:

- read access to its own folder;
- its own storage file;
- clipboard writing for built-ins, and for yours that declare `clipboard`;
- the `managr` host module.

It gives no network access, no file writes outside storage and no process
spawning. **Everything a mod can do beyond drawing goes through the `managr`
module**, a set of Rust functions running in Managr's process.

### Where privileged calls run

`privileged::call` is the only path. It does three things:

1. It reads the mod's `capabilities` from its `mod.json` on disk, now.
2. It checks the request against them (`check_with`, and `script_check` for
   AppleScript).
3. It routes the call. A trusted mod's call goes to `broker::call_managr`
   and runs in Managr with Managr's TCC grants. A tile asks over Managr's
   socket, which checks the tile's signature and that it names its own mod.
   Your mod's call goes to `broker::call_within`, which starts
   `brokers/Managr <Title>.app` with `open` (so macOS holds that app
   responsible) and sends it the request. The helper checks the caller's
   audit token, signature, path and pid, and checks the capabilities again
   against the same `mod.json`.

Trust is `mods::is_trusted(name)`: built in, and with no copy of yours by
that name (`managr-preferences` is always trusted). It's decided when the
mod loads and re-checked on each call (`is_trusted_now`).

The ops behind a capability are `appleScript`, `tabs`, `focusTab`, `events`,
`windowImage`, `wifiName`, `wifiInfo`, `networkRates` and `publicIP`, plus
the clipboard through herdr's policy (`privileged::need`).

### What the helpers really isolate

The helpers provide one thing that matters: **a separate TCC identity per
mod, so macOS asks, records and lists consent for each one.** That's a real,
OS-enforced, unspoofable second gate for four macOS permissions. They do
**not** provide:

- **Isolation of the mod's code.** The untrusted JS shares Managr's address
  space. A QuickJS memory-safety bug is code execution as Managr, with every
  grant Managr holds, helpers or not. Such bugs exist: CVE-2025-62494, a
  type confusion with possible arbitrary code execution, and CVE-2026-0821,
  a heap overflow in quickjs-ng ([OSV](https://osv.dev/vulnerability/CVE-2025-12745),
  [Tenable](https://www.tenable.com/cve/CVE-2025-62494),
  [Rapid7](https://www.rapid7.com/db/vulnerabilities/cve-2026-0821/)). The
  helper's own re-check doesn't help here, because an attacker in Managr's
  process can simply skip the helper.
- **Protection of anything macOS doesn't guard, or that Managr already
  holds.** Any mod you add can call these with no capability and no consent:
  - `windows()`: every window's title, read with Managr's Accessibility.
    Titles hold email subjects, document names and chat names.
  - `dockBadges()`: Accessibility again.
  - `apps()`, `quitApp()`, `hideApp()`, `activateApp()` and `raiseWindow()`.
  - `signals()`: what Claude Code and other senders put on the bus.
  - `agents()`: herdr's terminals, folders and activity.
  - `openSignal()`: it runs a signal's `run` action, a command. A mod can't
    make up a signal, but it can fire any live one.
  - `shared()`: whatever any other mod shares.
  - `openSurface()`: windows at level 25, above the menu bar, anywhere on
    screen, with `ignoreMouse` for click-through.
  - `setSetting()`: any block named in the mod's own `writes`, which nothing
    checks or shows. A mod you add can declare `"writes": ["rail"]` and
    rewrite the rail's routes and sections.
- **Binding to code.** A helper's TCC grant belongs to its bundle id and
  Managr's certificate. If someone edits your mod's `main.js` after you
  allowed it, the grant still applies.
- **Integrity of the declaration.** Both checks read `mod.json` from your
  mods folder, which any process of yours, or any AI agent, can edit.
  Managr's `AGENTS.md` invites agents to work there. A mod's JS can't write
  it (no file writes), but an agent can.

**A gap that applies to either design:** `Mod()` embedding (`embed.rs`
`allowed`) checks only that the embedded mod is switched on. Trust follows
the embedded mod's own name, not its host's. So a mod you add appears able
to embed a trusted mod such as `managr-preferences`, which has verbs for
switching mods, saving their settings and deleting helpers. It could choose
that mod's props and draw over it. I haven't confirmed that Preferences acts
on props in an exploitable way. For the gate it's decisive either way: **a
gate drawn as an embeddable mod could be clickjacked from inside a host mod.**

## Prior art

| System | Who mediates | What went right | What went wrong | What Managr should copy |
| --- | --- | --- | --- | --- |
| **Chrome extensions** | The browser. Install-time warnings, optional permissions, re-consent on update. | Warnings are grouped and phrased as consequences ("Read and change all your data on all websites"), not API names ([warning guidelines](https://developer.chrome.com/docs/extensions/develop/concepts/permission-warnings)). An update that adds a warning-bearing permission **disables the extension until you accept**. Permissions with no message, or covered by ones already granted, don't ([Chromium permissions.md](https://chromium.googlesource.com/chromium/src/+/HEAD/extensions/docs/permissions.md)). `permissions.request()` only works in a user gesture ([Chrome API](https://developer.chrome.com/docs/extensions/reference/api/permissions)). | Re-consent is keyed to **permissions, not code**. In the Cyberhaven compromise (Dec 2024), a phished developer account pushed a malicious update that kept the same permissions. It auto-updated and stole sessions for about a day, and at least 19 other extensions were hit the same way ([TechCrunch](https://techcrunch.com/2024/12/27/cyberhaven-says-it-was-hacked-to-publish-a-malicious-update-to-its-chrome-extension), [BleepingComputer](https://www.bleepingcomputer.com/news/security/cybersecurity-firms-chrome-extension-hijacked-to-steal-users-data/)). | Consequence-phrased warnings, the disable-until-reaccepted rule, optional capabilities asked for in a gesture, and **binding the sensitive tier to code**, which Chrome doesn't do. |
| **Firefox WebExtensions** | The browser, as Chrome does. | Optional permissions can only be requested from a user action, deliberately ([MDN permissions.request](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/API/permissions/request), [MDN user actions](https://developer.mozilla.org/docs/Mozilla/Add-ons/WebExtensions/User_actions)). `onAdded` and `onRemoved` events tell the extension about changes. | The rule leaks: a gesture expires across an `await`, and popups behave differently ([bug 1910498](https://bugzilla.mozilla.org/show_bug.cgi?id=1910498), [bug 1957822](https://bugzilla.mozilla.org/show_bug.cgi?id=1957822)). | Tie a prompt to a user action where you can. Tell the mod when a grant changes. |
| **Firefox permission prompts** | The browser chrome. | An **input delay** on prompt buttons against clickjacking (`security.notification_enable_delay`; [bug 1335985](https://bugzilla.mozilla.org/show_bug.cgi?id=1335985)). | The delay was bypassed again and again: it ran out while the window was unfocused ([CVE-2024-2609](https://nvd.nist.gov/vuln/detail/CVE-2024-2609)), and fullscreen and focus tricks defeated it ([bug 1865914](https://bugzilla.mozilla.org/show_bug.cgi?id=1865914)), among others ([bug 1916659](https://bugzilla.mozilla.org/show_bug.cgi?id=1916659)). | The gate needs an input delay that restarts on focus changes, window moves and anything overlapping it. Budget for getting this wrong. |
| **Raycast** | The OS (macOS prompts Raycast itself) and human store review. | Extensions run outside the UI process: once in an XPC-hosted JavaScriptCore process, now in a child Node process over RPC ([how extensions work](https://raycast.com/blog/how-raycast-api-extensions-work), [security](https://developers.raycast.com/information/security)). Store review happens on pull requests; organizations get an allow-list ([allow-list](https://manual.raycast.com/enterprise/extensions-allow-list)). | **No per-extension permissions at all.** Extensions aren't sandboxed for file I/O or network, and macOS prompts are charged to Raycast as the parent ([security](https://developers.raycast.com/information/security)). | Proof that "one app macOS knows" ships widely, but only with review in front. Managr has no review, so it needs the gate Raycast lacks. Out-of-process JS is the isolation to aim for later. |
| **Alfred workflows** | The OS. Alfred holds the permissions. | Gallery workflows are reviewed, signed and notarised, and Alfred installs and updates only workflows with a valid signature ([security](https://alfred.app/security-and-privacy/), [submit](https://alfred.app/submit/)). | Workflows run scripts with all of Alfred's permissions, and Alfred says choosing them is "ultimately your responsibility" ([security](https://alfred.app/security-and-privacy/)). No per-workflow consent. | Signed provenance tells a gallery mod from a local one. Show the source on the card. |
| **Hammerspoon** | The OS. One Accessibility grant. | Honest: your config is code with all of Hammerspoon's power ([FAQ](https://www.hammerspoon.org/faq)). | No per-script boundary. `hs.ipc` opens a port to a fully privileged Lua environment ([hs.ipc docs](https://hammerspoon.org/docs/)). | The cautionary end state if the gate is weak: one grant, everything behind it. |
| **VS Code** | The editor. Workspace Trust, not permissions. | Restricted Mode turns off tasks, debugging and workspace settings, and extensions that haven't opted in, for untrusted folders ([Workspace Trust](https://code.visualstudio.com/docs/editing/workspaces/workspace-trust)). | It states plainly that Workspace Trust "can't prevent a malicious extension from executing code and ignoring Restricted Mode" ([same page](https://code.visualstudio.com/docs/editing/workspaces/workspace-trust), [runtime security](https://code.visualstudio.com/docs/configure/extensions/extension-runtime-security)). Microsoft removed 110 malicious extensions in half a year ([Marketplace blog](https://developer.microsoft.com/blog/security-and-trust-in-visual-studio-marketplace/)). | Say what the gate can't stop. Copy trust at the folder level: mods stay off until you trust their source. |
| **Obsidian** | Nobody. Restricted Mode is on or off. | Restricted Mode is the default, and community plugins need it off ([plugin security](https://obsidian.md/help/plugin-security)). | Obsidian "cannot reliably restrict plugins to specific permissions": plugins get all of Obsidian's access ([same page](https://obsidian.md/help/plugin-security)). | The default-off switch. Managr is better placed than Obsidian, because its mods have no ambient file or network access. |
| **Figma plugins** | The host, through a sandboxed JS engine. | The plugin's logic runs in a minimal sandbox (QuickJS compiled to WebAssembly, after the first design, based on Realms, was found unsafe). Its UI runs in a separate iframe, and the two talk by message ([how we built it](https://www.figma.com/blog/how-we-built-the-figma-plugin-system/), [how plugins run](https://developers.figma.com/docs/plugins/how-plugins-run)). | A sandbox that's only a language boundary failed once, and needed a second engine boundary (Wasm). | The closest model to Managr: QuickJS plus a host API. Figma put QuickJS **inside Wasm** so an engine bug isn't a host compromise. Managr's QuickJS is native, in-process. |
| **Deno** | The runtime, per flag. | Scoped grants (`--allow-net=github.com`), `--deny-*`, an interactive y/n/A prompt, and `Deno.permissions.query/request/revoke` ([permissions](https://docs.deno.com/runtime/reference/permissions/), [security](https://docs.deno.com/runtime/fundamentals/security)). | "A" (allow all) and `--allow-all` are what people type, and a bare flag grants the whole category. | Scope capabilities: `automation:<bundle>` already is. Have a revoke API. Never offer "allow everything". |
| **Android** | The OS, at run time. | Runtime prompts in context (since 6.0), one-time permissions, and **auto-reset of unused apps' grants** ([Android 11 permissions](https://developer.android.com/about/versions/11/privacy/permissions), [auto-reset](https://android-developers.googleblog.com/2021/09/making-permissions-auto-reset-available.html)). | Install-time lists failed: 17% of users paid attention and 3% understood them ([Felt et al., SOUPS 2012](https://www2.eecs.berkeley.edu/Pubs/TechRpts/2012/EECS-2012-26.html)). | Ask at first use, never as an install-time list. Offer Allow Once. Let grants lapse when a mod is unused. |
| **iOS** | The OS. | A purpose string for each resource, required by App Review. Allow Once. Limited access, such as chosen photos ([protected resources](https://developer.apple.com/documentation/uikit/requesting-access-to-protected-resources), [5.1.1](https://developer.apple.com/help/app-review/guideline-reference/5-1-1-purpose-strings), [HIG](https://developer.apple.com/design/human-interface-guidelines/patterns/accessing-private-data)). | Purpose strings are written by the party asking, so they inform only as much as the author is honest. | The `why` is a purpose string. Pair it with facts Managr checks, not only the author's words (see the manifest fields below). |
| **Chrome quiet prompts** | The browser, adaptively. | Notification prompts were 74% of all prompts and granted 12% of the time on desktop. A quieter UI for low-grant sites cut the interruptions ([USENIX Sec 2021](https://www.usenix.org/conference/usenixsecurity21/presentation/bilogrevic), [Chromium blog](https://blog.chromium.org/2020/05/protecting-chrome-users-from-abusive.html)). | Fatigue is real enough that Google built machine learning to suppress its own prompts. | Low-risk capabilities shouldn't prompt at all: notice and a list are enough. Spend prompts on what matters. |
| **Flatpak portals** | A trusted host service (xdg-desktop-portal) **outside the sandbox**, with a permission store. | Apps never touch the store or the dialogs. The portal frontend owns both, and each portal has its own table ([permission store](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.impl.portal.PermissionStore.html), [portals wiki](https://github.com/flatpak/flatpak/wiki/Portals)). `flatpak permission-list` and `permission-reset` let you see and undo grants ([man page](https://man.archlinux.org/man/flatpak-permissions.1.en.raw)). | Portals protect only because the app is sandboxed. Without the sandbox they're just a polite API. | **This is the architecture the gate is**: a mediator that owns the dialog and the store. Its lesson: the mediator must live where the client can't reach. |
| **macOS TCC attribution** | The OS. | TCC charges a child to its "responsible" process, the nearest parent the user knows ([Apple DTS](https://developer.apple.com/forums/thread/731504)). `responsibility_spawnattrs_setdisclaim` lets a launcher disclaim, so the child is asked for itself. LLDB uses it for debuggees ([LLDB source](https://lldb.llvm.org/cpp_reference/PosixSpawnResponsible_8h_source.html), [review](https://reviews.llvm.org/D85217), [Tsai](https://mjtsai.com/blog/2025/07/07/the-curious-case-of-the-responsible-process/)). | It's private API, and the algorithm "is complex and evolves over time" ([DTS](https://developer.apple.com/forums/thread/731504)). | Managr's helpers already get their own attribution through `open`, with no private API. Under the gate, everything is charged to Managr, which is what Raycast and Alfred do. |
| **App Sandbox and XPC** | The OS, per process. | Each XPC service has its own sandbox and entitlements, apart from its app's, which is privilege separation inside one app ([Creating XPC Services](https://developer.apple.com/library/mac/documentation/MacOSX/Conceptual/BPSystemStartup/Chapters/CreatingXPCServices.html), [forum](https://developer.apple.com/forums/thread/677205), [App Sandbox](https://developer.apple.com/documentation/security/app-sandbox)). | Apple's own guide warns that, designed badly, "a privilege-separated app is not significantly more secure" ([Secure Coding Guide](https://developer.apple.com/library/archive/documentation/Security/Conceptual/SecureCodingGuide/DesigningSecureHelpers/DesigningSecureHelpers.html)). | The right long-term home for untrusted mods' JS is a sandboxed process that holds no grants. That changes the threat model far more than helpers or a gate do. |

**The pattern across all of them:** hosts that mediate permissions without a
sandbox (Raycast, Alfred, Hammerspoon, Obsidian, VS Code) all end up relying
on review or on "trust the author". Hosts that mediate well (Flatpak, Figma,
the browsers) put the plugin where it can't reach the mediator. Managr is in
between. Its mods have no ambient access (good: the host module is the only
door), but they share the mediator's process (bad). The gate is worth
building because the door is narrow. It must not be mistaken for a sandbox.

## Threat model for the gate

The adversaries, in order of likelihood:

1. a mod that does more than it says, often AI-written;
2. a mod from someone else that's malicious;
3. an AI agent editing your folder;
4. another process of yours trying to borrow Managr's grants (local malware).

### 1. Confused deputy: any path that skips the gate

Every host function that touches the world must pass the gate, not only the
nine ops in `privileged::need`.

**Mitigation:**

- **Classify every host function**, as `CHECK_SAFE` already forces for
  `managr check`. A new function fails a test until it says whether it's
  free, needs a capability or is built-ins only.
- New capabilities for what's open today:
  - `windows` for `windows()` titles; untrusted mods get frames and app ids
    without one;
  - `badges` for `dockBadges()`;
  - `signals` for `signals()` and `openSignal()`;
  - `agents` for `agents()` and `focusPane()`;
  - `controlApps` for `quitApp()` and `hideApp()`.
- `writes` gets consent too. A mod you add may never write `rail`, `popover`
  or `managr-preferences`: those are built-ins only.
- **Embedding.** A mod you add may not embed a trusted mod that has its own
  verbs (Preferences, setup, the gate). Simplest rule: an untrusted host may
  embed only untrusted mods and an allow-list of display-only built-ins.
- **`share()` laundering.** Mod A, with `calendar`, shares events. Mod B,
  with `automation:com.apple.Safari`, reads them and sends them out in a URL.
  Namespace share keys by the mod that shares them, and let an untrusted mod
  read only its own keys and a fixed list of public ones (`rail.frame`,
  `lit`, `app-drag`, `app-drop`, `spaces.current`).
- **Tiles.** A tile running your mod has no helper under the gate, so it
  asks Managr's socket. Today that socket answers trusted mods only
  (`peer::DECLARED`). It must check the gate exactly as the in-process path
  does: one function, `gate::allow(caller, request)`, called from both.

### 2. Consent-store tampering

Grants must not live in `~/.config/managr`. 0034 puts "yours" there, and
AGENTS.md invites agents there. An agent asked to "make the mod work" will
happily write `"granted": true` into a file it can see.

Application Support is less inviting, but any process of yours can still
write it.

**Mitigation:**

- Keep `grants.json` in `Application Support/Managr/` with mode 0600.
- Seal each record with an HMAC whose key is a random secret in the login
  Keychain. Create the item with an access control that trusts only
  Managr's designated requirement: its certificate leaf and the bundle id
  `dev.irrg.managr`. Another process asking for it gets a Keychain prompt
  that macOS draws, naming that process.
- A record that doesn't verify counts as no grant, which means the mod gets
  asked again. It's never an error that lets the call through.
- Keep a grant counter in the Keychain item, so a rollback to an older,
  broader file is caught too.
- This doesn't stop malware that already runs as you from asking you to
  click Allow on a real card. TCC doesn't stop that either.

### 3. Spoofing the gate

Mods draw UI, at level 25, anywhere. Spoofing comes in three shapes:

- a **fake card** that phishes (asks for a password, or teaches you to click
  Allow without reading);
- **clickjacking the real card**: a surface over it with `ignoreMouse`, or
  timed to move away just as you click;
- **embedding** the gate.

**Mitigation:**

- The card is drawn by Managr, never by a mod. Either it's Rust in `ui.rs`,
  or it's a built-in mod that can't be overridden (as Preferences can't),
  can't be embedded and is loaded only by Managr's own code.
- Its window sits above mod surfaces: level 26 or more, and nothing a mod
  opens may reach that level.
- While the card is up, Managr hides every other surface, or refuses to show
  the card while any mod surface overlaps it.
- Buttons stay inert for about 700 ms after the card appears, and the timer
  restarts when the card loses focus, moves or is overlapped (Firefox's
  bypass history is the checklist).
- No default button: Return does nothing, and Escape is Don't Allow.

**Built since (MAN-41, decision 0046):** the stacking and the delay exist
for Managr's own approval windows, and the gate card inherits them: the
stacking by being listed in `mods::APPROVAL_MODS` (one line): level 26
(`pin::APPROVAL_WINDOW_LEVEL`) above every surface and tile of yours, key
as it opens; the delay by its buttons being `guarded` (`managr/ui`, with
`watchGuard(cx)` in its `init`), working only 500 ms after the window is
clear (on screen, key, nothing over it) and each button shown, and going
off when it isn't. Still to do for the card: re-arming when it moves, hiding
other surfaces while it's up, and the keys above.
- The card always names Managr and is attached to Managr's menu bar item, so
  "a card from Managr" has one place it comes from.
- The card only appears while the asking mod is visible, or in direct answer
  to a click. A mod can't make a card appear over whatever you're doing.

### 4. Mod updates and edits, and identity

A mod's name is its folder name, which anyone can reuse. A path can be
moved. So the gate needs a content identity.

**Mitigation:**

- **Identity** = (folder name, origin, capability set). The origin is
  "yours", "copy of built-in <name>" or, later, "from <gallery>".
- **Grants bind to a digest of what they cover.**
  - Normal capabilities bind to a hash of the declared capabilities with
    their whys and new manifest fields. Add a capability, or change what the
    mod says it does, and you're asked again. That's Chrome's rule.
  - Sensitive capabilities (Screen Recording, Calendars, browsers, `windows`,
    any `automation:` of an app that can send) also bind to a hash of every
    `.js` file and `mod.json`. That's the rule Chrome lacks, and the reason
    Cyberhaven worked.
- **Live edits by an AI.** Hashing code on every save would mean a card on
  every save. Instead:
  - When the code hash changes, sensitive grants are suspended, not revoked.
  - Calls fail with a clear error ("Calendar paused: Weather changed since
    you allowed it").
  - The mod shows a quiet "changed" badge, and one click on it re-confirms,
    showing a diff summary: files changed, and new `appleScript` targets
    found by `script_check::targets`.
  - Optionally, a **developer session**, which you switch on for a mod for an
    hour, keeps grants across edits. Its card says plainly that the mod's
    code can change without asking.
- Removing a mod deletes its grants. A new mod with the same name starts
  with none.

### 5. Name collisions and impersonation

**Mitigation:**

- The card shows the folder name and origin, not only the mod's `title`.
  Titles are free text: "Managr Preferences" is a valid title for a mod
  you add.
- Copies say "Your copy of Wi-Fi". A copy never inherits a built-in's lack
  of a gate, which `is_trusted_now` already handles.
- A mod you add may not use a title that matches a built-in's or a system
  app's without the origin badge.
- `id_clash` already refuses mods whose ids collide. Keep that.

### 6. Exfiltration

Mods have no network. The ways out of the Mac are:

- **AppleScript** to an app that can send: a browser told to open a URL with
  data in the query (no `runCode` needed: `make new document with properties
  {URL: …}`), Mail's `send`, Messages, and Finder writing to a synced
  folder;
- `openSignal`, which runs commands;
- `share()`, to another mod that has a way out;
- `publicIP()`, which can't carry data (the address is fixed);
- storage, which stays local but any process can read.

**Mitigation:**

- The manifest declares `leavesMac`, and Managr derives its own answer:
  - true if the mod declares automation of a browser, Mail, Messages or a
    file-syncing app;
  - shown on the card as a fact Managr worked out, not as the author's
    claim.
- A mod that reads sensitive data (`calendar`, `screenRecording`, `windows`,
  `tabs`) **and** has a way out is a separate, higher tier with a stronger
  card, Allow Once only, the first time.
- Namespaced `share()` (above). `openSignal` behind `signals`.

### 7. Sharing a process

Under either design, a mod's JS runs in Managr's process. A QuickJS exploit
gets everything Managr holds: under the gate, everything every mod was ever
allowed, plus Accessibility.

**Mitigation:**

- Keep herdr's QuickJS pinned and moved on purpose.
- Watch quickjs and quickjs-ng advisories.
- Long term, run mods you add in a sandboxed process with no grants and no
  Accessibility (App Sandbox, as Raycast's extension host and Figma's
  Wasm-wrapped QuickJS do). It would draw in a tile window, or send drawing
  commands to Managr.
- This is the only change that makes "malicious mod" a solved threat, and
  it's out of 0.1's scope.

### 8. Consent fatigue and AI-written mods asking broadly

**Mitigation:**

- **Three tiers.**
  - Quiet: `network`, `clipboard`, `publicIP`, `badges`. No card; listed in
    Preferences, revocable.
  - Ask: `calendar`, `location`, `screenRecording`, `windows`, `signals`,
    `agents`, `controlApps`, `automation:<app>` for apps that can't run code
    or send.
  - Strong: sensitive data plus a way out; browsers; `writes`.
  - Not available to mods you add: `runCode` and `automation:*`, plus the
    code-running apps from 0022.
- Ask at first use, in context, never as a list when the mod is added
  (Felt).
- `managr check` flags declared but unused capabilities. The import scan
  from `privileged.rs`'s test already exists; make it a check warning.
- The scaffold and AGENTS.md tell agents to declare the narrowest
  capability.
- Grants of a mod unused for 60 days lapse, as Android's auto-reset does.
- One card per mod per first use, never one per call. Allow Once lasts until
  the mod unloads.

### 9. Revocation

**Mitigation:**

- Revoking writes the store. Then:
  - the mod is unloaded and reloaded, so its JS heap, with any cached data,
    is dropped;
  - its `share()` keys are cleared;
  - its open surfaces close;
  - it's offered "also delete its storage".
- Calls are checked against the live store each time, never a value cached
  when the mod loaded (`may_write_clipboard` is decided at load today: fix
  that).
- **In-flight calls:** an AppleScript or `events()` call already running
  can't be pulled back. Its answer is dropped instead of delivered, if the
  grant went away while it ran: check again before handing the answer back.
- Data the mod already read and put in storage stays where it is, as on
  every platform. Say so on the revoke confirmation.

### 10. What macOS no longer sees

- **System Settings lists only Managr.** You can't deny one mod Automation
  for Music from System Settings, only from Managr.
- **Turning Managr off in System Settings turns every mod off** for that
  permission. That's honest, and arguably simpler.
- **MDM and PPPC profiles** can target only Managr. That doesn't matter for
  Managr's audience.
- **Automation prompts** say "Managr wants to control Music" once. After
  that, any mod that passes the gate controls Music silently. **This is the
  crux**: the gate is the only per-mod control left.
- **The old helpers' TCC entries** remain until you remove them. Preferences'
  "No longer used" list (0022) already handles that.

Does it matter? For a single-user app whose mods you put in your folder
yourself, mostly no, **if** the gate covers more than the helpers did and
its store is sealed. Where it does matter, it's at the top tier, which is
why that tier keeps an OS-enforced boundary or is refused.

## The safest design that keeps the win

**Gate.** `app/src/gate.rs`, one function, `allow(caller, op, request) ->
Decision`, called by:

- `privileged::call`;
- Managr's tile socket;
- every host function classified as gated;
- herdr's clipboard policy, decided per call rather than at load if herdr
  lets it, or else at load with a reload on revoke.

**Card.** Drawn by Managr in its own window above every mod level, never
embeddable, with no default button and an input delay that restarts. It
shows:

- the mod's icon, folder name and origin badge ("Yours", "Your copy of
  Wi-Fi");
- the capability in plain words, with its tier color (0022's alert color);
- the mod's `why`, and the new fields below;
- **facts Managr worked out**: whether it can send data off this Mac, which
  apps it scripts, and whether it was changed since you last saw it;
- Allow, Allow Once and Don't Allow. Don't Allow is remembered until you
  change it in Preferences: no nagging.

**Store.** `Application Support/Managr/grants.json`, 0600, with HMAC-sealed
records and the key and a counter in the Keychain, limited to Managr's
designated requirement. A record holds:

- the mod name and origin;
- the capability;
- the decision: allow, once or deny;
- the manifest digest, and the code digest for the sensitive tier;
- the time granted, the last use and a use count.

The use count feeds the list in Preferences.

**Manifest fields**, beyond `capabilities[].name` and `why`:

```json
"capabilities": [{
  "name": "calendar",
  "why": "Shows your next meeting on the rail.",
  "data": "Titles and times of today's events",
  "use": "Shown on screen only",
  "keeps": "nothing",
  "leavesMac": false,
  "when": "Every 5 minutes while the rail is shown",
  "optional": true
}]
```

- `data` says what's read, in words.
- `use` says what the mod does with it.
- `keeps` is one of `"nothing"`, `"storage"` or `"until-quit"`.
- `leavesMac` is the author's claim, which Managr checks against its own
  derivation and flags if they disagree.
- `when` says how often.
- `optional` means the mod works without the capability, so it can be asked
  for later in a click handler (Chrome's and Firefox's optional
  permissions).
- `managr check` requires `data`, `use` and `leavesMac` for mods you add. It
  warns when `keeps: "nothing"` and the mod writes storage, and when
  `leavesMac: false` and the mod scripts a browser.

**Revocation UI.** Preferences › Permissions becomes a list by mod. Each row
shows its capabilities, the decision, the last use and the use count, with a
Revoke button and Revoke All. A row also shows "changed since allowed" when a
digest differs. A small "Managr is using Calendar for Weather" indicator in
the menu bar item for a few seconds after a sensitive call works like
macOS's own privacy indicators.

**What stays isolated or refused.** For mods you add, `runCode`,
`automation:*`, and automation of Terminal, iTerm2, System Events, Script
Editor and Shortcuts are **refused**. A mod that truly needs them is yours to
promote, deliberately, and that's Robb's call (question 1 below). If they
must exist, keep a helper for exactly these, so macOS asks and lists them.

Browsers sit at the strong tier: reading tabs is the user's signed-in web.

## Staged plan

1. **Close today's gaps first, with helpers still in place.**
   - Classify every host function; untrusted mods need capabilities for
     `windows()` titles, `dockBadges()`, `signals()`, `agents()`,
     `quitApp()` and `hideApp()`.
   - Namespace `share()`.
   - Refuse `writes` to `rail`, `popover` and Preferences for mods you add.
   - Refuse embedding trusted mods that have verbs.

   This is worth doing whatever is decided about the gate, and needs a
   decision record of its own.
2. **Build the gate and store alongside the helpers.** Mods you add go
   through the gate and then the helper. Both gates must pass, so nothing
   gets weaker while the card, store, digests and revocation are tested.
3. **Add the manifest fields and checks.** `managr check` rules, scaffold,
   AGENTS.md, `mods/README.md` §2b, the spec version bump.
4. **Move the ask tier off the helpers.** Calendar, Location, Screen
   Recording, and automation of non-code, non-sending apps run in Managr
   after the gate. The helpers stay for the strong tier, or it's refused.
   Write the decision record that partly supersedes 0016 and 0021.
5. **Retire the helpers** if stage 4 holds for a release. List the old
   helpers under "No longer used" (0022's mechanism).
6. **Later, not 0.1:** a sandboxed process for mods you add, so a QuickJS
   bug isn't a Managr compromise.

### What to test

- **Unit tests:**
  - every host function is classified; an unclassified one fails;
  - `gate::allow` against: an undeclared capability, a declared one without
    a grant, a denied one, a once grant across a reload, a changed manifest
    digest, a changed code digest for the sensitive tier, a forged record
    (bad HMAC), a rolled-back file, a missing Keychain item, a copy of a
    built-in, a name collision.
- **Socket:** a tile of your mod gets the same answers as the in-process
  path. A tile asking for another mod is refused, as today.
- **Revocation:**
  - a grant revoked mid-call: the answer is dropped;
  - the mod reloads;
  - its shared keys are gone.
- **Card:**
  - a mod surface opened over the card hides, or stops the card from
    showing;
  - clicks inside the delay are ignored;
  - the delay restarts on focus loss;
  - Return doesn't allow;
  - an untrusted `Mod("gate")` or `Mod("managr-preferences")` draws nothing.
  - Robb tests this by hand: it's the part automation can't judge.
- **Exfiltration fixtures:** a mod that declares `calendar` and Safari, and
  one that shares calendar data with a Safari mod. The derived `leavesMac`
  must flag both.
- **`managr check` fixtures:** missing `data`/`use`/`leavesMac`; a declared
  capability that isn't imported; `keeps: "nothing"` with storage writes.
- **Review:** this writes permissions and a socket, so it gets a separate
  reviewer before handover (CLAUDE.md).

## Open questions for Robb

1. **The top tier:** should a mod you add ever get `runCode`, `automation:*`
   or Terminal? Refuse outright, keep a helper just for these, or allow
   behind the strong card?
2. **Live editing:** do you accept that sensitive grants pause when an AI
   edits the mod, with one click to resume? Or do you want a developer
   session that keeps them, with its risk stated?
3. **Ungated reads:** should `windows()` titles, `dockBadges()`, `signals()`
   and `agents()` need consent for mods you add starting now (stage 1)? It's
   a spec change that breaks such mods until they declare capabilities.
4. **The card:** Rust in `ui.rs`, or a built-in mod that can't be
   overridden? The second keeps "everything visible is a mod" (0012), but
   needs embedding and override rules that are watertight.
5. **The Keychain:** is a possible Keychain prompt, the first time on a new
   Mac or after a re-sign with a new certificate, acceptable?
6. **Lapse:** auto-revoke after 60 days unused, or never?
7. **Sharing mods:** is there a gallery or install path coming? That
   decides whether "origin" needs signatures (Alfred's model) or stays
   "yours or a copy".
8. **A sandboxed process for mods you add:** is it on the roadmap at all?
   If it is, the gate is a bridge, and some of this (code digests) can stay
   simpler.

## Sources

Linked inline above. The code read is at commit `5c7ed93` on `main`.
