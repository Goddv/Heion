//! Which username and password a submitted sign-in form holds.
//!
//! The engine reports a form being submitted with every text-like and password
//! input in it, in tree order. Forms are not labelled, so this reads them the
//! way password managers do: the page's `autocomplete` hints first, then the
//! shape of the form. When the shape does not say which password is the one to
//! keep (two different passwords and no hint, say), there is no answer rather
//! than a guess: offering to save the wrong password is worse than not offering.

/// One input of a submitted form.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Field {
    /// The input's type, lowercase: `text`, `email`, `password` and so on.
    pub kind: String,
    /// The `name` attribute.
    pub name: String,
    /// The `id` attribute.
    pub id: String,
    /// The `autocomplete` attribute, lowercase.
    pub autocomplete: String,
    pub value: String,
}

/// A text-like or password input of a form: the inputs the engine reports
/// with a sent form, and the ones the page script reports with a password
/// field it shows. Enough to tell whether two forms are the same one.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(default)]
pub struct Input {
    /// The input's type, lowercase.
    pub kind: String,
    /// The `autocomplete` attribute, lowercase.
    pub autocomplete: String,
    pub name: String,
    pub id: String,
}

impl Input {
    fn keyed(&self) -> bool {
        !self.name.is_empty() || !self.id.is_empty()
    }

    /// The same input: the same `name`, or the same `id`.
    fn same(&self, other: &Input) -> bool {
        (!self.name.is_empty() && self.name == other.name)
            || (!self.id.is_empty() && self.id == other.id)
    }

    fn new_password(&self) -> bool {
        self.autocomplete
            .split_whitespace()
            .any(|token| token.eq_ignore_ascii_case("new-password"))
    }
}

/// The sign-in form a login was sent from, kept to recognise it if the page
/// after shows it again.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SentForm {
    /// Where the form was sent.
    pub action: String,
    pub inputs: Vec<Input>,
}

impl SentForm {
    pub fn new(action: &str, fields: &[Field]) -> Self {
        SentForm {
            action: action.to_owned(),
            inputs: fields
                .iter()
                .map(|field| Input {
                    kind: field.kind.clone(),
                    autocomplete: field.autocomplete.clone(),
                    name: field.name.clone(),
                    id: field.id.clone(),
                })
                .collect(),
        }
    }
}

/// A password field the page after a sign-in shows, visible and enabled, with
/// the form it is in: where that form is sent, and its inputs.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(default)]
pub struct ShownPassword {
    #[serde(flatten)]
    pub field: Input,
    pub action: String,
    pub inputs: Vec<Input>,
}

/// A form's address without its query or fragment, which a site may change
/// from one showing of the same form to the next (`?error=1`).
fn address(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or_default()
}

/// The login a form submits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Credentials {
    pub username: String,
    pub password: String,
}

/// Whether `autocomplete` names `token`, among its space-separated tokens
/// (`section-login username`, `webauthn username`).
fn hints(field: &Field, token: &str) -> bool {
    field
        .autocomplete
        .split_ascii_whitespace()
        .any(|t| t == token)
}

fn is_password(field: &Field) -> bool {
    field.kind == "password"
}

/// The login in a submitted form, or `None` when it has no clear one.
pub fn credentials(fields: &[Field]) -> Option<Credentials> {
    let passwords: Vec<&Field> = fields
        .iter()
        .filter(|field| is_password(field) && !field.value.is_empty())
        .collect();
    let password = pick_password(&passwords)?;
    let username = pick_username(fields)?;
    Some(Credentials {
        username,
        password: password.to_owned(),
    })
}

fn pick_password<'a>(passwords: &[&'a Field]) -> Option<&'a str> {
    // A sign-up or change-password form names the new one.
    if let Some(new) = passwords.iter().find(|field| hints(field, "new-password")) {
        return Some(&new.value);
    }
    match passwords {
        [] => None,
        [only] => Some(&only.value),
        // A password and its confirmation (sign-up), or the current one, the
        // new one and its confirmation (change): the repeated one is the new.
        [.., second_last, last] if second_last.value == last.value => Some(&last.value),
        // Two or three that differ, with no hint: a mistyped confirmation, or
        // a current and a new password. Not knowing which, offer nothing.
        _ => None,
    }
}

fn pick_username(fields: &[Field]) -> Option<String> {
    let filled = |field: &&Field| {
        !is_password(field) && !field.value.trim().is_empty() && !hints(field, "one-time-code")
    };
    let candidate =
        |field: &&Field| filled(field) && field.kind != "search" && field.kind != "number";
    let trimmed = |field: &Field| field.value.trim().to_owned();

    // The page says which it is.
    if let Some(field) = fields
        .iter()
        .filter(filled)
        .find(|field| hints(field, "username"))
    {
        return Some(trimmed(field));
    }
    // Otherwise the last text-like field before the first password: the
    // username sits above the password in nearly every sign-in form, and the
    // last one before it skips a name or search box higher up.
    let first_password = fields.iter().position(is_password).unwrap_or(fields.len());
    if let Some(field) = fields[..first_password].iter().rev().find(candidate) {
        return Some(trimmed(field));
    }
    // An email address the page marked as one, anywhere in the form.
    fields
        .iter()
        .filter(candidate)
        .find(|field| hints(field, "email") || field.kind == "email")
        .map(trimmed)
}

/// Whether a login sent from a page at `scheme` and `host` is worth keeping.
///
/// Heion only ever sends a saved password over https, so only https logins
/// are offered for saving, as with the HTTP sign-in prompt. Plain http on this
/// machine is the exception: nothing leaves it, and it is where a site under
/// development, or a test page, runs.
pub fn keeps_logins_from(scheme: &str, host: &str) -> bool {
    let host = host.trim_start_matches('[').trim_end_matches(']');
    scheme == "https"
        || (scheme == "http"
            && (host == "localhost"
                || host.ends_with(".localhost")
                || host == "127.0.0.1"
                || host == "::1"))
}

/// Whether the page shown after a sign-in was sent shows the sign-in form
/// again, which is how a site says no: a wrong password brings the form back,
/// or leaves a `fetch()` sign-in's form on screen, while a login that worked
/// moves on.
///
/// A page that moved on may still show a password field of its own, such as a
/// step that asks to confirm the password before a sensitive change. So a
/// shown field counts only if it is the field that was sent, by `name` or
/// `id`, and is in the same form: one sent to the same address, or one that
/// still has every named input that was sent. A confirm step posts somewhere
/// else and drops the username, so it does not count, even when its field
/// reuses the sign-in field's name.
///
/// When the sent password field had neither a name nor an id, any password
/// field counts. That may miss an offer, but never offers a password the site
/// refused. A field marked `new-password` asks for a new password, not the
/// one just sent, so it never counts.
pub fn asks_again(sent: &SentForm, shown: &[ShownPassword]) -> bool {
    let passwords: Vec<&Input> = sent
        .inputs
        .iter()
        .filter(|input| input.kind == "password")
        .collect();
    let named = passwords.iter().any(|input| input.keyed());
    shown.iter().any(|shown| {
        if shown.field.new_password() {
            return false;
        }
        if named && !passwords.iter().any(|sent| sent.same(&shown.field)) {
            return false;
        }
        let same_address = address(&shown.action) == address(&sent.action);
        let same_inputs = sent
            .inputs
            .iter()
            .filter(|input| input.keyed())
            .all(|sent| shown.inputs.iter().any(|input| sent.same(input)));
        same_address || same_inputs
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(kind: &str, autocomplete: &str, value: &str) -> Field {
        Field {
            kind: kind.to_owned(),
            name: String::new(),
            id: String::new(),
            autocomplete: autocomplete.to_owned(),
            value: value.to_owned(),
        }
    }

    fn login(username: &str, password: &str) -> Credentials {
        Credentials {
            username: username.to_owned(),
            password: password.to_owned(),
        }
    }

    #[test]
    fn a_plain_sign_in_form() {
        let fields = [
            field("email", "", " ada@example.com "),
            field("password", "", "hunter2"),
        ];
        assert_eq!(
            credentials(&fields),
            Some(login("ada@example.com", "hunter2"))
        );
    }

    #[test]
    fn the_field_just_above_the_password_wins_over_a_search_box() {
        let fields = [
            field("search", "", "cats"),
            field("text", "", "my name"),
            field("text", "", "ada"),
            field("password", "", "hunter2"),
        ];
        assert_eq!(credentials(&fields), Some(login("ada", "hunter2")));
    }

    #[test]
    fn autocomplete_username_wins_wherever_it_is() {
        let fields = [
            field("password", "current-password", "hunter2"),
            field("text", "", "remember me"),
            field("text", "section-login username", "ada"),
        ];
        assert_eq!(credentials(&fields), Some(login("ada", "hunter2")));
    }

    #[test]
    fn an_email_below_the_password_is_used_when_nothing_is_above_it() {
        let fields = [
            field("password", "", "hunter2"),
            field("email", "", "ada@example.com"),
        ];
        assert_eq!(
            credentials(&fields),
            Some(login("ada@example.com", "hunter2"))
        );
    }

    #[test]
    fn a_one_time_code_is_not_a_username() {
        let fields = [
            field("text", "one-time-code", "123456"),
            field("password", "", "hunter2"),
        ];
        assert_eq!(credentials(&fields), None);
    }

    #[test]
    fn sign_up_keeps_the_confirmed_password() {
        let fields = [
            field("text", "", "ada"),
            field("password", "", "s3cret"),
            field("password", "", "s3cret"),
        ];
        assert_eq!(credentials(&fields), Some(login("ada", "s3cret")));
    }

    #[test]
    fn a_change_keeps_the_new_password() {
        let fields = [
            field("text", "username", "ada"),
            field("password", "current-password", "old"),
            field("password", "", "new"),
            field("password", "", "new"),
        ];
        assert_eq!(credentials(&fields), Some(login("ada", "new")));
    }

    #[test]
    fn new_password_hint_beats_the_shape() {
        let fields = [
            field("text", "", "ada"),
            field("password", "current-password", "old"),
            field("password", "new-password", "new"),
        ];
        assert_eq!(credentials(&fields), Some(login("ada", "new")));
    }

    #[test]
    fn two_different_passwords_with_no_hint_offer_nothing() {
        let fields = [
            field("text", "", "ada"),
            field("password", "", "one"),
            field("password", "", "two"),
        ];
        assert_eq!(credentials(&fields), None);
    }

    #[test]
    fn logins_are_kept_from_https_and_this_machine_only() {
        assert!(keeps_logins_from("https", "example.com"));
        assert!(keeps_logins_from("http", "localhost"));
        assert!(keeps_logins_from("http", "app.localhost"));
        assert!(keeps_logins_from("http", "127.0.0.1"));
        assert!(keeps_logins_from("http", "[::1]"));
        assert!(!keeps_logins_from("http", "example.com"));
        assert!(!keeps_logins_from("http", "localhost.example.com"));
        assert!(!keeps_logins_from("ftp", "localhost"));
    }

    #[test]
    fn no_username_or_no_password_offers_nothing() {
        assert_eq!(credentials(&[field("password", "", "hunter2")]), None);
        assert_eq!(
            credentials(&[field("text", "", "ada"), field("password", "", "")]),
            None
        );
    }

    fn input(kind: &str, autocomplete: &str, name: &str, id: &str) -> Input {
        Input {
            kind: kind.to_owned(),
            autocomplete: autocomplete.to_owned(),
            name: name.to_owned(),
            id: id.to_owned(),
        }
    }

    const SIGN_IN: &str = "https://example.com/session";

    /// A sign-in form with a username and a password field, sent to `SIGN_IN`.
    fn sign_in(password_name: &str, password_id: &str) -> SentForm {
        SentForm {
            action: SIGN_IN.to_owned(),
            inputs: vec![
                input("email", "username", "login", ""),
                input("password", "current-password", password_name, password_id),
            ],
        }
    }

    /// A password field the page shows, in a form sent to `action` holding
    /// `others` besides the field.
    fn shown(field: Input, action: &str, others: &[Input]) -> ShownPassword {
        let mut inputs = others.to_vec();
        inputs.push(field.clone());
        ShownPassword {
            field,
            action: action.to_owned(),
            inputs,
        }
    }

    fn password(autocomplete: &str, name: &str, id: &str) -> Input {
        input("password", autocomplete, name, id)
    }

    fn login_box() -> Input {
        input("email", "username", "login", "")
    }

    #[test]
    fn a_page_without_a_password_field_took_the_login() {
        assert!(!asks_again(&sign_in("pass", ""), &[]));
    }

    #[test]
    fn the_sign_in_form_back_again_turned_it_down() {
        let sent = sign_in("pass", "pw");
        let back = |field| shown(field, SIGN_IN, &[login_box()]);
        assert!(asks_again(&sent, &[back(password("", "pass", ""))]));
        assert!(asks_again(&sent, &[back(password("", "", "pw"))]));
        // A query added to say what went wrong is still the same form.
        let flagged = shown(
            password("", "pass", ""),
            "https://example.com/session?error=1",
            &[],
        );
        assert!(asks_again(&sent, &[flagged]));
        // So is the same form drawn on another page, with the username kept.
        let elsewhere = shown(
            password("", "pass", ""),
            "https://example.com/login",
            &[login_box()],
        );
        assert!(asks_again(&sent, &[elsewhere]));
    }

    #[test]
    fn another_password_field_is_not_the_sign_in_form() {
        let sent = sign_in("pass", "pw");
        let other = shown(password("", "sudo_password", ""), SIGN_IN, &[login_box()]);
        assert!(!asks_again(&sent, &[other]));
    }

    #[test]
    fn a_confirm_step_reusing_the_field_name_is_not_the_sign_in_form() {
        let sent = sign_in("password", "");
        let confirm = shown(
            password("current-password", "password", ""),
            "https://example.com/sudo",
            &[],
        );
        assert!(!asks_again(&sent, &[confirm]));
    }

    #[test]
    fn an_unnamed_sign_in_field_counts_any_password_field() {
        let sent = SentForm {
            action: SIGN_IN.to_owned(),
            inputs: vec![input("text", "", "", ""), password("", "", "")],
        };
        assert!(asks_again(
            &sent,
            &[shown(password("", "", ""), "https://example.com/x", &[])]
        ));
        assert!(asks_again(
            &sent,
            &[shown(
                password("", "confirm", ""),
                "https://example.com/x",
                &[]
            )]
        ));
        assert!(!asks_again(
            &sent,
            &[shown(password("new-password", "", ""), SIGN_IN, &[])]
        ));
    }

    #[test]
    fn a_new_password_field_is_not_the_sign_in_form() {
        let sent = sign_in("pass", "");
        let new = |autocomplete| shown(password(autocomplete, "pass", ""), SIGN_IN, &[]);
        assert!(!asks_again(&sent, &[new("new-password")]));
        assert!(!asks_again(&sent, &[new("section-signup New-Password")]));
        assert!(asks_again(
            &sent,
            &[new("new-password"), new("current-password")]
        ));
    }

    #[test]
    fn reads_what_the_page_script_reports() {
        let json = r#"[{"kind":"password","autocomplete":"current-password","name":"pass","id":"",
            "action":"https://example.com/session","inputs":[
            {"kind":"email","autocomplete":"username","name":"login","id":""},
            {"kind":"password","autocomplete":"current-password","name":"pass","id":""}]}]"#;
        let shown: Vec<ShownPassword> = serde_json::from_str(json).unwrap();
        assert_eq!(shown[0].field, password("current-password", "pass", ""));
        assert_eq!(shown[0].inputs.len(), 2);
        assert!(asks_again(&sign_in("pass", ""), &shown));
    }
}
