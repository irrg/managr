# 0033. Public IP: one request on a click, to Cloudflare

2026-12-23. Accepted. Revisits 0025's "no public IP".

## Decision

A host verb, `publicIP()`, makes one HTTPS GET to a fixed address,
`https://1.1.1.1/cdn-cgi/trace`, and answers the `ip=` line of its plain-
text reply as `{ ip, family, at }`, or null when anything goes wrong. It's
the first request Managr makes on a mod's behalf, so it's narrow:

- **The host is fixed.** No argument, setting or mod picks it. Redirects
  are refused (the session's delegate answers nil), and an answer from
  anywhere else, or not a 200, or not a lone IPv4 or IPv6 address, is null.
- **Small and short.** 5 s for the whole request, 4 KB for the answer,
  one ask at a time per process and at most one a second.
- **Nothing of yours goes with it.** An ephemeral NSURLSession: no cookies,
  cache or credentials. The User-Agent is `Managr`, with no version or
  device. It goes the way the Mac's other requests go (its proxy and VPN),
  so the answer is the address the internet sees for you.
- **Nothing is kept.** The address goes back to the mod and nowhere else:
  never written to disk, never logged (the log says answered or failed,
  and why). Cloudflare sees your address and the time, as any server would.
- **Its own capability**, `publicIP`, with a `why`. Preferences shows it as
  sensitive, as it does `network`. A built-in mod's request is made in
  Managr; yours in your mod's helper, which checks the declaration again.
  During `managr check` it does nothing and answers null.

The built-in `wifi` card shows a Public IP row with Show: nothing is asked
until it's clicked, each click is one request, and the address stays until
Hide, the network changing (name, router or local IP) or the card closing.
It's not stored or shared between the mod's copies. The rail item never
asks.

## Why

Your public address is the one fact about your connection the Mac can't
know by itself, and the one people look up when something's wrong. Asking
on a click keeps it from being a request every refresh, or at launch.

Cloudflare's trace needs no key or account, answers plain text that's
easy to parse strictly, is reached by an IP address (no DNS lookup first),
and comes from a large operator with a published privacy policy.

A host verb rather than network access for mods: a mod that can make
requests can send anything it reads (tabs, events, window pictures) to
anyone. One verb with one fixed destination gives the fact and nothing
else, and it can be explained in a sentence in Preferences.

## Considered

- **OpenDNS's DNS answer** (`myip.opendns.com` at `resolver1.opendns.com`):
  no HTTP, but a raw DNS query to a fixed resolver, past the system's,
  which VPNs and filters treat as odd; and IPv4 only without a second query.
- **"What is my IP" sites** (ipify, icanhazip, ifconfig.me): fine answers,
  but smaller operators with thinner or no privacy policies, some behind
  redirects or rate limits that change.
- **A setting for the service**: lets the request go anywhere the setting
  says, which is the general network access this avoids, and one more thing
  to explain. Changing the service is a code change and a new record.

## Costs

- Cloudflare learns your address and when you looked. The `why` and
  Preferences say so.
- Behind a proxy or VPN the answer is its address, which is what the
  internet sees but may surprise someone expecting their ISP's.
- On a network that blocks 1.1.1.1 (some captive portals and offices) it
  fails, with no fallback.
- The trace page isn't a documented API; if its format changes, the verb
  answers null until it's fixed.
