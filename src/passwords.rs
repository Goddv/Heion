//! Saved logins.
//!
//! Two things worth knowing before reading further.
//!
//! **What the engine tells Heion about logins.** Heion's Servo fork reports a
//! page's form being submitted with a filled password field
//! (`notify_form_submitted`), so Heion offers to save, or update, the login a
//! page's own sign-in form sent; `heion_core::form_login` picks out which
//! fields are the username and password, and the page that follows is asked
//! whether it shows the sign-in form again ([`SIGN_IN_FORM_SHOWN`]), which
//! means the site turned the login down and there is nothing to offer. Filling goes the other way, for
//! the same host only: on request (⌘⇧L), or from the list `controls.rs`
//! shows under a sign-in field once [`focused_sign_in_field_script`] says
//! the focused field is one. The engine also asks the embedder
//! for HTTP authentication, where a saved login is offered after the user
//! agrees.
//!
//! **Secrets go to the operating system, not into Heion's own files.** The
//! keychain on macOS and the Secret Service on Linux are built for exactly this
//! and are not worth reimplementing. What Heion stores is an index: which site
//! and username it knows about, so it can list them without asking the keychain
//! to unlock. Deleting `passwords.json` loses the index, not the secrets.
//!
//! Windows is the exception, and it is worth knowing before trusting the
//! sentence above. Windows has no credential command that will hand a password
//! back, so `store_secret` wraps the secret with DPAPI — per-user encryption,
//! which is the property that matters — and writes the result beside the index.
//! The file is useless to any other account on the machine, but it *is* a file
//! Heion wrote.

use crate::l10n::text as tr;
use std::process::Command;

use serde::{Deserialize, Serialize};

/// The parts the two scripts below share: which inputs count, and finding a
/// form's username field, the last text-like input before its first
/// password field.
const SIGN_IN_HELPERS: &str = r#"
  var texts = ['text', 'email', 'tel'];
  function usable(el) {
    return el && el.tagName === 'INPUT' && !el.disabled && !el.readOnly &&
      el.getClientRects().length > 0;
  }
  function kind(el) { return (el.getAttribute('type') || 'text').toLowerCase(); }
  function autocomplete(el) { return (el.getAttribute('autocomplete') || '').toLowerCase(); }
  function signInPassword(el) {
    return usable(el) && kind(el) === 'password' &&
      autocomplete(el).indexOf('new-password') === -1;
  }
  function inputs(scope) { return Array.prototype.slice.call(scope.querySelectorAll('input')); }
  function firstPassword(scope, after) {
    return inputs(scope).filter(function (el) {
      return signInPassword(el) &&
        (!after || (after.compareDocumentPosition(el) & Node.DOCUMENT_POSITION_FOLLOWING));
    })[0] || null;
  }
  function usernameFor(password) {
    var before = inputs(password.form || document).filter(function (el) {
      return usable(el) && texts.indexOf(kind(el)) !== -1 &&
        (el.compareDocumentPosition(password) & Node.DOCUMENT_POSITION_FOLLOWING);
    });
    return before[before.length - 1] || null;
  }
"#;

/// Run in a page whose text field just got focus: `"password"` for a sign-in
/// form's password field, `"username"` for its username field (or one marked
/// `autocomplete=username`, as a sign-in that asks for the password on a
/// second page does), and `""` for anything else, a new password included.
/// Only the top-level document is looked at: focus in a frame is the frame
/// element there, and is not offered. It only reads.
pub fn focused_sign_in_field_script() -> String {
    format!(
        r#"(function () {{{SIGN_IN_HELPERS}
  var el = document.activeElement;
  if (!usable(el)) return '';
  if (kind(el) === 'password') return signInPassword(el) ? 'password' : '';
  if (texts.indexOf(kind(el)) === -1) return '';
  if (/(^|\s)username(\s|$)/.test(autocomplete(el))) return 'username';
  var password = firstPassword(el.form || document, el);
  return password && usernameFor(password) === el ? 'username' : '';
}})()"#
    )
}

/// What [`focused_sign_in_field_script`] answered.
pub fn sign_in_field(
    answer: &Result<servo::JSValue, servo::JavaScriptEvaluationError>,
) -> Option<crate::controls::SignInField> {
    match answer {
        Ok(servo::JSValue::String(kind)) if kind == "username" => {
            Some(crate::controls::SignInField::Username)
        },
        Ok(servo::JSValue::String(kind)) if kind == "password" => {
            Some(crate::controls::SignInField::Password)
        },
        _ => None,
    }
}

/// Fill a login into a sign-in form, given the username and password as JSON
/// string literals, so a quote or a newline in either is data, not script.
///
/// With `from_focus`, the form is the one the focused field is in, which is
/// the field the login was offered under; a username field with no password
/// after it (a sign-in that asks for the password on its next page) gets the
/// username alone. Otherwise it is the first sign-in form on the page.
pub fn fill_script(username: &str, password: &str, from_focus: bool) -> String {
    format!(
        r#"(function () {{{SIGN_IN_HELPERS}
  var focused = {from_focus} ? document.activeElement : null;
  var u = null, p = null;
  if (focused && usable(focused)) {{
    if (kind(focused) === 'password') {{ p = focused; }}
    else {{ u = focused; p = firstPassword(focused.form || document, focused); }}
  }} else {{
    p = firstPassword(document, null);
  }}
  if (!u && p) u = usernameFor(p);
  if (!u && !p) return 'no sign-in field';
  function set(el, value) {{
    if (!el) return;
    var proto = Object.getPrototypeOf(el);
    var d = Object.getOwnPropertyDescriptor(proto, 'value');
    if (d && d.set) {{ d.set.call(el, value); }} else {{ el.value = value; }}
    el.dispatchEvent(new Event('input', {{ bubbles: true }}));
    el.dispatchEvent(new Event('change', {{ bubbles: true }}));
  }}
  set(u, {username});
  set(p, {password});
  return u && p ? 'filled' : (p ? 'password only' : 'username only');
}})()"#
    )
}

/// Run in a page a sign-in was sent from, once it has loaded and settled: each
/// password field it shows, visible and enabled, in the page and its
/// same-origin frames, with the form it is in (where it is sent, and its
/// enabled text-like and password inputs, as the engine reports a sent form's),
/// as JSON for [`heion_core::form_login::ShownPassword`]. It only reads.
pub const SIGN_IN_FORM_SHOWN: &str = r#"(function () {
  var kinds = ['text', 'email', 'tel', 'password', 'url', 'number', 'search'];
  function input(field) {
    return {
      kind: (field.type || '').toLowerCase(),
      autocomplete: (field.getAttribute('autocomplete') || '').toLowerCase(),
      name: field.getAttribute('name') || '',
      id: field.getAttribute('id') || ''
    };
  }
  var docs = [document];
  for (var i = 0; i < frames.length; i++) {
    try { if (frames[i].document) docs.push(frames[i].document); } catch (e) {}
  }
  var shown = [];
  docs.forEach(function (doc) {
    doc.querySelectorAll('input[type=password]').forEach(function (field) {
      if (field.disabled || !field.getClientRects().length) return;
      var style = doc.defaultView.getComputedStyle(field);
      if (style.visibility === 'hidden' || style.display === 'none') return;
      var form = field.form;
      var inputs = Array.prototype.filter.call(
        form ? form.elements : doc.querySelectorAll('input'),
        function (other) {
          return other.tagName === 'INPUT' && !other.disabled
            && (form || !other.form)
            && kinds.indexOf((other.type || '').toLowerCase()) >= 0;
        });
      var entry = input(field);
      entry.action = form ? form.action : doc.URL;
      entry.inputs = inputs.map(input);
      shown.push(entry);
    });
  });
  return JSON.stringify(shown);
})()"#;

/// Whether the page's answer to [`SIGN_IN_FORM_SHOWN`] says it shows the
/// `sent` sign-in form again. `None` when the script failed or answered
/// something else.
pub fn asks_again(
    answer: &Result<servo::JSValue, servo::JavaScriptEvaluationError>,
    sent: &heion_core::form_login::SentForm,
) -> Option<bool> {
    let Ok(servo::JSValue::String(json)) = answer else {
        return None;
    };
    let shown: Vec<heion_core::form_login::ShownPassword> = serde_json::from_str(json).ok()?;
    Some(heion_core::form_login::asks_again(sent, &shown))
}

/// Whether two hosts are the same site for logins: the same host, `www.`
/// aside, as [`Vault::all_for_fill`] matches them.
pub fn same_site(a: &str, b: &str) -> bool {
    let bare = |host: &str| {
        let host = host.to_ascii_lowercase();
        host.strip_prefix("www.").map(str::to_owned).unwrap_or(host)
    };
    bare(a) == bare(b)
}

/// The answers of the documents asked [`SIGN_IN_FORM_SHOWN`] after a login
/// was sent from one of them, gathered into one: the form is asked for
/// again if any document shows it, and the check failed only if no
/// document could answer.
pub struct FormShownAnswers {
    waiting: usize,
    answers: Vec<Option<bool>>,
}

impl FormShownAnswers {
    pub fn new(documents: usize) -> Self {
        Self {
            waiting: documents,
            answers: Vec::new(),
        }
    }

    /// Note one document's answer. Once every document has answered, the
    /// verdict, as [`asks_again`] gives one: `Some` of it when it is in.
    pub fn add(&mut self, answer: Option<bool>) -> Option<Option<bool>> {
        self.answers.push(answer);
        self.waiting = self.waiting.checked_sub(1)?;
        if self.waiting > 0 {
            return None;
        }
        Some(if self.answers.contains(&Some(true)) {
            Some(true)
        } else if self.answers.contains(&Some(false)) {
            Some(false)
        } else {
            None
        })
    }
}

/// One saved login. No password here — see the module docs.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Login {
    /// Host the login belongs to, e.g. `example.com`.
    pub site: String,
    pub username: String,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Vault {
    logins: Vec<Login>,
}

/// What went wrong, in words worth showing someone.
pub type Failure = String;

impl Vault {
    pub fn load() -> Self {
        crate::store::load_or_default(index_path())
    }

    fn save_index(&self) {
        let _ = crate::store::save(index_path(), self);
    }

    pub fn logins(&self) -> &[Login] {
        &self.logins
    }

    pub fn is_empty(&self) -> bool {
        self.logins.is_empty()
    }

    /// Add or replace a login. Storing under a site and username that already
    /// exist overwrites the password, which is what saving again means.
    pub fn set(&mut self, site: &str, username: &str, password: &str) -> Result<(), Failure> {
        let site = normalise(site);
        if site.is_empty() || username.is_empty() {
            return Err(tr("password-a-site-and-a-username-are-both").to_owned());
        }
        store_secret(&site, username, password)?;
        let login = Login {
            site,
            username: username.to_owned(),
        };
        if !self.logins.contains(&login) {
            self.logins.push(login);
        }
        self.logins
            .sort_by(|a, b| (&a.site, &a.username).cmp(&(&b.site, &b.username)));
        self.save_index();
        Ok(())
    }

    pub fn remove(&mut self, site: &str, username: &str) {
        let _ = delete_secret(site, username);
        forget_legacy_secret(site, username);
        self.logins
            .retain(|login| !(login.site == site && login.username == username));
        self.save_index();
    }

    /// Whether this exact site and username are saved.
    pub fn contains(&self, site: &str, username: &str) -> bool {
        let site = normalise(site);
        self.logins
            .iter()
            .any(|login| login.site == site && login.username == username)
    }

    /// The best match for a host, used when the engine asks for HTTP
    /// authentication. Exact host first, then the *most specific* parent
    /// domain, so a login for `example.com` covers `www.example.com`.
    ///
    /// Most specific rather than first found: the list is sorted by site, so a
    /// challenge from `deep.sub.example.com` with logins saved for both
    /// `example.com` and `sub.example.com` used to be offered `example.com` —
    /// the wrong one, and the one shared with more of the internet.
    ///
    /// No password comes back with it. What to do about a match is a question
    /// for the person sitting there, and the secret is read only once they have
    /// answered it.
    pub fn for_host(&self, host: &str) -> Option<Login> {
        let host = normalise(host);
        self.logins
            .iter()
            .filter(|login| login.site == host || host.ends_with(&format!(".{}", login.site)))
            .max_by_key(|login| login.site.len())
            .cloned()
    }

    /// The login to fill into the page on `host`, when the user asks for one.
    ///
    /// Narrower than [`Vault::for_host`]: filling puts the password into a
    /// page without a prompt naming the login, so only a login saved for this
    /// very host qualifies, with `www.` and no `www.` counted as one site.
    /// A login for `example.com` is not filled into `user.example.com`,
    /// which may be a host anyone can publish on.
    pub fn for_fill(&self, host: &str) -> Option<Login> {
        self.all_for_fill(host).into_iter().next()
    }

    /// Every login that may be filled on `host`, by the rule of
    /// [`Vault::for_fill`]: those saved under the host's exact spelling first,
    /// then by username.
    pub fn all_for_fill(&self, host: &str) -> Vec<Login> {
        let host = normalise(host);
        let bare = |site: &str| site.strip_prefix("www.").unwrap_or(site).to_owned();
        let wanted = bare(&host);
        let mut logins: Vec<Login> = self
            .logins
            .iter()
            .filter(|login| bare(&login.site) == wanted)
            .cloned()
            .collect();
        logins.sort_by(|a, b| {
            (a.site != host)
                .cmp(&(b.site != host))
                .then_with(|| a.username.to_lowercase().cmp(&b.username.to_lowercase()))
        });
        logins
    }

    /// The password saved for exactly this site and username, if any, read
    /// from the keychain now.
    pub fn saved_password(&self, site: &str, username: &str) -> Option<String> {
        let site = normalise(site);
        let login = self
            .logins
            .iter()
            .find(|login| login.site == site && login.username == username)?;
        self.secret(login)
    }

    /// The secret behind a login, read at the moment it is wanted.
    pub fn secret(&self, login: &Login) -> Option<String> {
        read_secret(&login.site, &login.username)
            .or_else(|| adopt_legacy_secret(&login.site, &login.username))
    }

    /// Write every login, passwords included, as JSON.
    ///
    /// The file is plaintext. Every browser's export works this way and there
    /// is no way around it — an export nothing else can read is not an export —
    /// but it does mean the result deserves the same care as the passwords
    /// themselves.
    pub fn export(&self, path: &std::path::Path) -> Result<usize, Failure> {
        let mut exported = Vec::new();
        for login in &self.logins {
            // A keychain read that fails used to export an empty password. That
            // is the worst of the three possible answers: the file looks
            // complete, so it is the one somebody keeps after deleting the
            // originals, and the passwords it was supposed to carry are gone.
            // Refusing outright at least says so while the originals still
            // exist.
            let Some(password) = self.secret(login) else {
                return Err(crate::l10n::message(
                    "password-export-secret-unavailable",
                    [
                        ("site", login.site.as_str().into()),
                        ("username", login.username.as_str().into()),
                    ],
                ));
            };
            exported.push(Exported {
                site: login.site.clone(),
                username: login.username.clone(),
                password,
            });
        }
        let json = serde_json::to_vec_pretty(&exported).map_err(|error| {
            crate::l10n::message(
                "password-export-encode-error",
                [("error", error.to_string().into())],
            )
        })?;
        // Owner-readable only, and written whole or not at all. This is every
        // password in the vault in plaintext; it should not spend even a moment
        // at whatever the umask happens to say.
        crate::store::write_private(path, &json).map_err(|error| {
            crate::l10n::message(
                "password-write-file-error",
                [
                    ("path", path.display().to_string().into()),
                    ("error", error.to_string().into()),
                ],
            )
        })?;
        Ok(exported.len())
    }

    /// Read an export back. Existing logins for the same site and username are
    /// overwritten.
    pub fn import(&mut self, path: &std::path::Path) -> Result<usize, Failure> {
        let contents = std::fs::read_to_string(path).map_err(|error| {
            crate::l10n::message(
                "password-read-file-error",
                [
                    ("path", path.display().to_string().into()),
                    ("error", error.to_string().into()),
                ],
            )
        })?;
        let entries: Vec<Exported> = serde_json::from_str(&contents).map_err(|error| {
            crate::l10n::message(
                "password-import-format-error",
                [("error", error.to_string().into())],
            )
        })?;
        let mut imported = 0;
        for entry in entries {
            if self
                .set(&entry.site, &entry.username, &entry.password)
                .is_ok()
            {
                imported += 1;
            }
        }
        Ok(imported)
    }
}

#[derive(Serialize, Deserialize)]
struct Exported {
    site: String,
    username: String,
    password: String,
}

/// Compare hosts, not URLs: `https://example.com/login` and `example.com` are
/// the same site as far as a saved login is concerned.
///
/// Parsed as a URL, so a port, `user:pass@`, a query or a fragment never
/// becomes part of the site, an IPv6 address keeps its brackets, and an
/// internationalised name is compared in the same ASCII form a challenge
/// names it in. Input that does not parse is kept as typed, lowercased.
fn normalise(site: &str) -> String {
    let site = site.trim();
    if site.is_empty() {
        return String::new();
    }
    let with_scheme = if site.contains("://") {
        site.to_owned()
    } else {
        format!("https://{site}")
    };
    match url::Url::parse(&with_scheme) {
        Ok(url) => url
            .host_str()
            .map(|host| host.trim_end_matches('.').to_ascii_lowercase())
            .unwrap_or_default(),
        Err(_) => site.to_lowercase(),
    }
}

/// Secrets go into the store hex-encoded.
///
/// `security find-generic-password -w` prints the password as-is when it is
/// printable ASCII and as a hex dump when it is not, with nothing to say which
/// you got — so a password containing any non-ASCII character came back as
/// gibberish. Encoding it here means what goes in is always ASCII, and what
/// comes out is always something we know how to read.
fn encode(secret: &str) -> String {
    secret.bytes().map(|byte| format!("{byte:02x}")).collect()
}

fn decode(stored: &str) -> Option<String> {
    if stored.is_empty()
        || !stored.len().is_multiple_of(2)
        || !stored.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return None;
    }
    let bytes: Option<Vec<u8>> = (0..stored.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&stored[at..at + 2], 16).ok())
        .collect();
    String::from_utf8(bytes?).ok()
}

#[cfg(not(target_os = "windows"))]
fn service(site: &str) -> String {
    service_in(
        &crate::profiles::keychain_namespace(crate::profiles::active()),
        site,
    )
}

/// The service a login for `site` is filed under in the profile whose
/// Keychain name is `namespace`.
#[cfg(not(target_os = "windows"))]
fn service_in(namespace: &str, site: &str) -> String {
    format!("{namespace} — {site}")
}

/// Delete the secrets a profile that is not in use filed in the credential
/// store, read from the index in its folder. On Windows they live in the
/// folder itself and go with it.
pub fn forget_profile(dir: &std::path::Path, namespace: &str) {
    let vault: Vault = crate::store::load_or_default(Some(dir.join("passwords.json")));
    #[cfg(not(target_os = "windows"))]
    for login in &vault.logins {
        let _ = delete_secret_from(&service_in(namespace, &login.site), &login.username);
    }
    #[cfg(target_os = "windows")]
    let _ = (vault, namespace);
}

/// The keychain service a login was filed under before the rename.
#[cfg(not(target_os = "windows"))]
fn legacy_service(site: &str) -> Option<String> {
    // Only the first profile is old enough to have logins from before it.
    (!cfg!(feature = "local-widget-test") && crate::profiles::active() == crate::profiles::DEFAULT)
        .then(|| format!("Zervo — {site}"))
}

/// Move a login saved before the rename to its current keychain service, and
/// return its secret. Windows keeps secrets inside the profile folder, which
/// moves as a whole, so there is nothing to do there.
#[cfg(not(target_os = "windows"))]
fn adopt_legacy_secret(site: &str, username: &str) -> Option<String> {
    let legacy = legacy_service(site)?;
    let secret = read_secret_from(&legacy, username)?;
    if store_secret(site, username, &secret).is_ok() {
        let _ = delete_secret_from(&legacy, username);
    }
    Some(secret)
}

#[cfg(target_os = "windows")]
fn adopt_legacy_secret(_site: &str, _username: &str) -> Option<String> {
    None
}

#[cfg(not(target_os = "windows"))]
fn forget_legacy_secret(site: &str, username: &str) {
    if let Some(legacy) = legacy_service(site) {
        let _ = delete_secret_from(&legacy, username);
    }
}

#[cfg(target_os = "windows")]
fn forget_legacy_secret(_site: &str, _username: &str) {}

fn index_path() -> Option<std::path::PathBuf> {
    Some(crate::settings::data_dir()?.join("passwords.json"))
}

// ── The OS credential store.
//
// Shelling out to the platform tool rather than binding its library: the
// commands are stable, this is not a hot path, and it keeps a security-critical
// dependency out of the build. On macOS it also keeps the Keychain from asking
// again after every update: the items trust `/usr/bin/security`, whose
// signature never changes, rather than Heion's.
//
// A secret never goes on a command line, where anyone who can list processes
// could read it. secret-tool takes it on stdin; on macOS, `security -i` reads
// the whole command from stdin; on Windows, PowerShell reads the secret and
// the DPAPI blob from stdin.

#[cfg(target_os = "macos")]
fn store_secret(site: &str, username: &str, password: &str) -> Result<(), Failure> {
    use std::io::Write;
    use std::process::Stdio;

    let failed = |detail: String| {
        crate::l10n::message("password-keychain-save-error", [("error", detail.into())])
    };
    let line = format!(
        "add-generic-password -s {} -a {} -w {} -U\n",
        security_quote(&service(site))
            .ok_or_else(|| failed(tr("password-no-line-breaks").to_owned()))?,
        security_quote(username).ok_or_else(|| failed(tr("password-no-line-breaks").to_owned()))?,
        // Hex, so always a single plain word.
        encode(password),
    );
    let mut child = Command::new("security")
        .arg("-i")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| failed(error.to_string()))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(line.as_bytes())
            .map_err(|error| failed(error.to_string()))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|error| failed(error.to_string()))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(failed(
            String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        ))
    }
}

/// One argument for a line of `security -i`, which splits on spaces and
/// reads `"…"` with backslash escapes. `None` for a line break, which would
/// end the command early.
#[cfg(any(target_os = "macos", test))]
fn security_quote(argument: &str) -> Option<String> {
    if argument.contains(['\n', '\r', '\0']) {
        return None;
    }
    let mut quoted = String::with_capacity(argument.len() + 2);
    quoted.push('"');
    for c in argument.chars() {
        if matches!(c, '"' | '\\') {
            quoted.push('\\');
        }
        quoted.push(c);
    }
    quoted.push('"');
    Some(quoted)
}

#[cfg(target_os = "macos")]
fn read_secret(site: &str, username: &str) -> Option<String> {
    read_secret_from(&service(site), username)
}

#[cfg(target_os = "macos")]
fn read_secret_from(service: &str, username: &str) -> Option<String> {
    let output = Command::new("security")
        .args(["find-generic-password", "-s", service, "-a", username, "-w"])
        .output()
        .ok()?;
    let stored = output.status.success().then(|| {
        String::from_utf8_lossy(&output.stdout)
            .trim_end()
            .to_owned()
    })?;
    // Anything saved before the encoding went in reads back as itself.
    Some(decode(&stored).unwrap_or(stored))
}

#[cfg(target_os = "macos")]
fn delete_secret(site: &str, username: &str) -> Result<(), Failure> {
    delete_secret_from(&service(site), username)
}

#[cfg(target_os = "macos")]
fn delete_secret_from(service: &str, username: &str) -> Result<(), Failure> {
    run(
        Command::new("security").args(["delete-generic-password", "-s", service, "-a", username]),
        "password-keychain-remove-error",
    )
}

/// Run a PowerShell script with `input` on its standard input.
///
/// Secrets and DPAPI blobs travel on stdin, never in the script: the script
/// is a command-line argument, which anyone on the machine can read while it
/// runs, and a value spliced into it is code PowerShell will run.
#[cfg(target_os = "windows")]
fn powershell(script: &str, input: &str) -> std::io::Result<std::process::Output> {
    use std::io::Write;
    use std::process::Stdio;

    let mut child = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(input.as_bytes())?;
    }
    child.wait_with_output()
}

#[cfg(target_os = "windows")]
fn store_secret(site: &str, username: &str, password: &str) -> Result<(), Failure> {
    // DPAPI through PowerShell. Windows has no keychain command that hands a
    // password back, but it does have per-user encryption, which is the
    // property that matters: the file is useless to any other account.
    let path = secret_path(site, username)?;
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let output = powershell(
        "$p = [Console]::In.ReadToEnd().Trim(); \
         ConvertTo-SecureString -String $p -AsPlainText -Force | ConvertFrom-SecureString",
        &encode(password),
    )
    .map_err(|error| {
        crate::l10n::message(
            "password-encrypt-error",
            [("error", error.to_string().into())],
        )
    })?;
    let blob = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if !output.status.success() || blob.is_empty() {
        return Err(tr("password-windows-would-not-encrypt-the-password").to_owned());
    }
    // This file *is* the secret on Windows, DPAPI-wrapped. It gets the same
    // write-and-rename as everything else in `store`, so a half-written blob
    // never replaces a good one.
    crate::store::write_private(&path, blob.as_bytes()).map_err(|error| {
        crate::l10n::message("password-save-error", [("error", error.to_string().into())])
    })?;
    // A login saved under the old file name now has its own.
    if let Some(legacy) = legacy_secret_path(site, username) {
        let _ = std::fs::remove_file(legacy);
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn read_secret(site: &str, username: &str) -> Option<String> {
    let path = secret_path(site, username).ok()?;
    if let Some(secret) = std::fs::read_to_string(&path)
        .ok()
        .and_then(|blob| unprotect(&blob))
    {
        return Some(secret);
    }
    // Saved before the files were named by hash: move it across.
    let legacy = legacy_secret_path(site, username)?;
    let secret = unprotect(&std::fs::read_to_string(&legacy).ok()?)?;
    if store_secret(site, username, &secret).is_ok() {
        let _ = std::fs::remove_file(legacy);
    }
    Some(secret)
}

/// Unwrap a DPAPI blob written by `store_secret`.
#[cfg(target_os = "windows")]
fn unprotect(blob: &str) -> Option<String> {
    let output = powershell(
        "$s = ConvertTo-SecureString ([Console]::In.ReadToEnd().Trim()); \
         $b = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($s); \
         try { [Runtime.InteropServices.Marshal]::PtrToStringBSTR($b) } \
         finally { [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($b) }",
        blob.trim(),
    )
    .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        .and_then(|hex| decode(&hex))
}

#[cfg(target_os = "windows")]
fn delete_secret(site: &str, username: &str) -> Result<(), Failure> {
    if let Some(legacy) = legacy_secret_path(site, username) {
        let _ = std::fs::remove_file(legacy);
    }
    let path = secret_path(site, username)?;
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(crate::l10n::message(
            "password-remove-error",
            [("error", error.to_string().into())],
        )),
    }
}

/// Where one encrypted secret lives. Named from the site and username rather
/// than an index, so the file and the entry cannot drift apart.
#[cfg(target_os = "windows")]
fn secret_path(site: &str, username: &str) -> Result<std::path::PathBuf, Failure> {
    crate::settings::data_dir()
        .map(|dir| {
            dir.join("credentials")
                .join(secret_file_name(site, username))
        })
        .ok_or_else(|| tr("password-no-place-to-keep-credentials").to_owned())
}

/// The file name for one login's secret: a SHA-256 of the site and the
/// username. Replacing every other character with `_`, as the first version
/// did, gave `a.b`/`c` and `a_b`/`c` the same file, so saving one login
/// overwrote another's password. The NUL between them keeps `ab` + `c` apart
/// from `a` + `bc`; neither part can contain one.
#[cfg(any(target_os = "windows", test))]
fn secret_file_name(site: &str, username: &str) -> String {
    let key = format!("{site}\0{username}");
    format!("{}.dpapi", crate::favicons::sha256_hex(key.as_bytes()))
}

/// The name the first version gave a secret's file.
#[cfg(target_os = "windows")]
fn legacy_secret_path(site: &str, username: &str) -> Option<std::path::PathBuf> {
    let safe: String = format!("{site}-{username}")
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect();
    crate::settings::data_dir().map(|dir| dir.join("credentials").join(format!("{safe}.dpapi")))
}

#[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
fn store_secret(site: &str, username: &str, password: &str) -> Result<(), Failure> {
    use std::io::Write;
    use std::process::Stdio;

    let mut child = Command::new("secret-tool")
        .args([
            "store",
            "--label",
            &service(site),
            "service",
            &service(site),
            "account",
            username,
        ])
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|_| {
            tr("password-no-credential-store-found-install-libsecret-secret").to_owned()
        })?;
    // secret-tool takes the secret on stdin, which keeps it out of the process
    // list — better than the macOS path manages.
    if let Some(stdin) = child.stdin.as_mut() {
        let _ = stdin.write_all(encode(password).as_bytes());
    }
    match child.wait() {
        Ok(status) if status.success() => Ok(()),
        _ => Err(tr("password-the-credential-store-refused-to-save-the").to_owned()),
    }
}

#[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
fn read_secret(site: &str, username: &str) -> Option<String> {
    read_secret_from(&service(site), username)
}

#[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
fn read_secret_from(service: &str, username: &str) -> Option<String> {
    let output = Command::new("secret-tool")
        .args(["lookup", "service", service, "account", username])
        .output()
        .ok()?;
    let stored = output.status.success().then(|| {
        String::from_utf8_lossy(&output.stdout)
            .trim_end()
            .to_owned()
    })?;
    Some(decode(&stored).unwrap_or(stored))
}

#[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
fn delete_secret(site: &str, username: &str) -> Result<(), Failure> {
    delete_secret_from(&service(site), username)
}

#[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
fn delete_secret_from(service: &str, username: &str) -> Result<(), Failure> {
    run(
        Command::new("secret-tool").args(["clear", "service", service, "account", username]),
        "password-remove-error",
    )
}

#[cfg(not(target_os = "windows"))]
fn run(command: &mut Command, error_message: &'static str) -> Result<(), Failure> {
    match command.output() {
        Ok(output) if output.status.success() => Ok(()),
        Ok(output) => {
            let detail = String::from_utf8_lossy(&output.stderr);
            Err(crate::l10n::message(
                error_message,
                [("error", detail.trim().into())],
            ))
        },
        Err(error) => Err(crate::l10n::message(
            error_message,
            [("error", error.to_string().into())],
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The entire reason `encode` exists: `security find-generic-password -w`
    /// prints a password as-is when it is printable ASCII and as a hex dump
    /// when it is not, with nothing to say which you got. Anything that does
    /// not survive this round trip comes back as gibberish.
    #[test]
    fn a_password_survives_the_round_trip_whatever_is_in_it() {
        for secret in [
            "hunter2",
            "pässwörd",
            "日本語のパスワード",
            "🔐 emoji 🔑",
            " leading and trailing ",
            "quotes \" and ' and \\ backslash",
        ] {
            assert_eq!(
                decode(&encode(secret)).as_deref(),
                Some(secret),
                "secret did not survive round trip"
            );
        }
    }

    #[test]
    fn anything_that_is_not_an_encoded_secret_is_refused() {
        assert_eq!(decode(""), None);
        // Odd length — half a byte.
        assert_eq!(decode("abc"), None);
        // Not hexadecimal.
        assert_eq!(decode("zzzz"), None);
        // Valid hex that is not valid UTF-8.
        assert_eq!(decode("ff"), None);
    }

    /// A login is saved against a host, and a host is what a challenge names.
    #[test]
    fn a_site_is_reduced_to_its_host() {
        assert_eq!(normalise("https://example.com/login"), "example.com");
        assert_eq!(normalise("  HTTPS://Example.COM/  "), "example.com");
        assert_eq!(normalise("example.com"), "example.com");
        assert_eq!(normalise("example.com/path"), "example.com");
        assert_eq!(normalise("example.com:8443"), "example.com");
        assert_eq!(normalise("https://user:pass@example.com/x"), "example.com");
        assert_eq!(normalise("example.com?next=/a#top"), "example.com");
        assert_eq!(normalise("example.com#frag"), "example.com");
        assert_eq!(normalise("http://[::1]:8080/"), "[::1]");
        assert_eq!(normalise("[2001:DB8::1]"), "[2001:db8::1]");
        assert_eq!(normalise("Bücher.example"), "xn--bcher-kva.example");
        assert_eq!(normalise("example.com."), "example.com");
        assert_eq!(normalise(""), "");
    }

    /// Every login for the host is offered, its exact spelling first and
    /// then by name; never one for another host.
    #[test]
    fn same_site_ignores_www_and_case() {
        assert!(same_site("www.Example.com", "example.com"));
        assert!(same_site("example.com", "example.com"));
        assert!(!same_site("login.example.com", "example.com"));
        assert!(!same_site("example.com.evil.test", "example.com"));
    }

    #[test]
    fn form_shown_answers_gather_every_document() {
        // Any document showing the form again turns the login down.
        let mut answers = FormShownAnswers::new(3);
        assert_eq!(answers.add(Some(false)), None);
        assert_eq!(answers.add(None), None);
        assert_eq!(answers.add(Some(true)), Some(Some(true)));
        // None showing it: the login went through.
        let mut answers = FormShownAnswers::new(2);
        assert_eq!(answers.add(None), None);
        assert_eq!(answers.add(Some(false)), Some(Some(false)));
        // No document could say.
        let mut answers = FormShownAnswers::new(1);
        assert_eq!(answers.add(None), Some(None));
        // An answer past the last one says nothing more.
        assert_eq!(answers.add(Some(true)), None);
    }

    #[test]
    fn filling_offers_every_login_for_the_host() {
        let login = |site: &str, username: &str| Login {
            site: site.to_owned(),
            username: username.to_owned(),
        };
        let vault = Vault {
            logins: vec![
                login("example.com", "zoe"),
                login("example.com", "Adam"),
                login("www.example.com", "web"),
                login("sub.example.com", "sub"),
            ],
        };
        let names = |host| -> Vec<String> {
            vault
                .all_for_fill(host)
                .into_iter()
                .map(|login| login.username)
                .collect()
        };
        assert_eq!(names("www.example.com"), ["web", "Adam", "zoe"]);
        assert_eq!(names("example.com"), ["Adam", "zoe", "web"]);
        assert!(names("other.example.com").is_empty());
    }

    /// Filling has no prompt naming the login, so it never reaches across
    /// hosts the way the authentication prompt does.
    #[test]
    fn filling_wants_the_same_host() {
        let vault = Vault {
            logins: vec![
                Login {
                    site: "example.com".to_owned(),
                    username: "bare".to_owned(),
                },
                Login {
                    site: "sub.example.com".to_owned(),
                    username: "sub".to_owned(),
                },
            ],
        };
        assert_eq!(vault.for_fill("example.com").unwrap().username, "bare");
        assert_eq!(vault.for_fill("www.example.com").unwrap().username, "bare");
        assert_eq!(vault.for_fill("sub.example.com").unwrap().username, "sub");
        assert!(vault.for_fill("user.example.com").is_none());
        assert!(vault.for_fill("deep.sub.example.com").is_none());
        assert!(vault.for_fill("notexample.com").is_none());
    }

    /// Two logins whose names differ only in punctuation used to share a
    /// file on Windows, so saving one overwrote the other's password.
    #[test]
    fn every_login_has_its_own_secret_file() {
        let names = [
            secret_file_name("a.example", "me"),
            secret_file_name("a_example", "me"),
            secret_file_name("a-example", "me"),
            secret_file_name("ab", "c"),
            secret_file_name("a", "bc"),
        ];
        for (i, name) in names.iter().enumerate() {
            assert!(name.ends_with(".dpapi") && name.len() == 64 + 6, "{name}");
            assert!(!names[i + 1..].contains(name), "{name} is shared");
        }
        assert_eq!(secret_file_name("a", "b"), secret_file_name("a", "b"));
    }

    #[test]
    fn keychain_arguments_are_quoted_for_the_interactive_tool() {
        assert_eq!(security_quote("plain").as_deref(), Some("\"plain\""));
        assert_eq!(
            security_quote("Heion — a b.com").as_deref(),
            Some("\"Heion — a b.com\"")
        );
        assert_eq!(
            security_quote(r#"we'ird "user" \ x"#).as_deref(),
            Some(r#""we'ird \"user\" \\ x""#)
        );
        assert_eq!(security_quote("two\nlines"), None);
    }

    /// The rule that decides which saved password a challenge is offered.
    #[test]
    fn the_most_specific_saved_login_wins() {
        let vault = Vault {
            logins: vec![
                Login {
                    site: "example.com".to_owned(),
                    username: "broad".to_owned(),
                },
                Login {
                    site: "sub.example.com".to_owned(),
                    username: "narrow".to_owned(),
                },
            ],
        };

        // Exact match.
        assert_eq!(vault.for_host("example.com").unwrap().username, "broad");
        // A parent domain covers a host beneath it...
        assert_eq!(vault.for_host("www.example.com").unwrap().username, "broad");
        // ...but the most specific one wins. Taking the first match in sort
        // order handed `deep.sub.example.com` the `example.com` login: the
        // wrong one, and the one shared with more of the internet.
        assert_eq!(
            vault.for_host("deep.sub.example.com").unwrap().username,
            "narrow"
        );

        // A host that merely ends with the same letters is not a subdomain.
        assert!(vault.for_host("notexample.com").is_none());
        assert!(vault.for_host("example.com.evil.test").is_none());
        assert!(vault.for_host("elsewhere.test").is_none());
    }
}
