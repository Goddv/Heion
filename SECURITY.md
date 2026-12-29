# Security policy

Heion is a web browser, so it handles untrusted content all day. Thank you for
taking the time to report a problem privately.

## Supported versions

Only the [latest release](https://github.com/Goddv/Heion/releases/latest)
gets security fixes. Fixes ship as a new release, which installed copies pick
up through their usual update channel (Sparkle on macOS, the signed update feed
on Linux and Windows, or the Snap Store and Flathub).

| Version | Supported |
| --- | --- |
| Latest release | Yes |
| Anything older | No: update first, then check whether the problem remains |

## Reporting a vulnerability

Please **do not open a public issue** for a security problem.

Report it privately through GitHub instead: open the repository's
[Security tab](https://github.com/Goddv/Heion/security) and choose
**Report a vulnerability**. Only the maintainer can see the report.

A useful report includes:

- the Heion version (Settings → About & Updates in 0.3, or `heion://updates`) and your operating system,
- what an attacker can do, and what they need first (a page you visit, a
  file you open, a local account),
- steps or a small test page that reproduces it.

You should hear back within a week. Once a fix is out, the advisory is
published and you are credited, unless you would rather not be.

## Heion or Servo?

Heion is the browser around the [Servo](https://servo.org) engine. Problems
in how pages are parsed, laid out, scripted or isolated from each other are
usually Servo's. If you are sure the bug is in the engine and also affects
upstream Servo, report it to the Servo project as described in its
[security policy](https://github.com/servo/servo/security/policy). If you are
not sure, report it here and it will be passed on.

Things that are Heion's own include the address bar and anything that decides
what a page looks like it is, saved passwords and the keychain, site
permissions, downloads, the updater and its signatures, and the installers.

## Out of scope

- Sites that render wrongly or crash the engine without a security impact:
  open a normal [issue](https://github.com/Goddv/Heion/issues).
- The unsigned-build warnings macOS Gatekeeper and Windows SmartScreen show:
  see [Packaging](docs/PACKAGING.md).
