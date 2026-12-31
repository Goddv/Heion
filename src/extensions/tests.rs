use std::fs;

use serde_json::{Value, json};
use tempfile::tempdir;
use url::Url;

use super::{Extensions, css};

const STYLE: &str = ".advert { display: none !important; }";

fn page(url: &str) -> Url {
    Url::parse(url).unwrap()
}

fn manifest(mv: u8) -> Value {
    json!({
        "name":"Reader", "version":"1.0", "manifest_version":mv,
        "content_scripts":[{
            "matches":["https://*.example.com/books/*"],
            "exclude_matches":["https://accounts.example.com/*"],
            "css":["theme/read.css"]
        }]
    })
}

fn source(dir: &std::path::Path, value: &Value) {
    fs::create_dir_all(dir.join("theme")).unwrap();
    fs::write(dir.join("manifest.json"), value.to_string()).unwrap();
    fs::write(dir.join("theme/read.css"), STYLE).unwrap();
}

#[test]
fn pinning_stays_with_a_profile_and_never_grants_site_access() {
    let root = tempdir().unwrap();
    let package = root.path().join("package");
    let file = root.path().join("a/extensions.json");
    let profile = Some(file.clone());
    source(&package, &manifest(3));
    let mut ext = Extensions::from_path(profile.clone());
    ext.install(&package).unwrap();
    let id = ext.all()[0].id;
    assert!(!ext.all()[0].pinned);
    ext.set_pinned(id, true).unwrap();
    let mut ext = Extensions::from_path(profile.clone());
    assert!(ext.all()[0].pinned);
    assert!(!ext.all()[0].enabled);
    assert!(
        ext.css_for(&page("https://example.com/books/"), false)
            .is_empty()
    );
    let mut other = Extensions::from_path(Some(root.path().join("b/extensions.json")));
    other.install(&package).unwrap();
    assert!(!other.all()[0].pinned);

    ext.set_enabled(id, true).unwrap();
    ext.set_pinned(id, false).unwrap();
    let mut ext = Extensions::from_path(profile.clone());
    assert!(!ext.all()[0].pinned);
    assert!(ext.all()[0].enabled);
    ext.path = None;
    assert!(ext.set_pinned(id, true).is_err());
    assert!(!ext.all()[0].pinned);

    // A snapshot from before the toolbar carried no pin state.
    let mut legacy: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    legacy[0].as_object_mut().unwrap().remove("pinned");
    fs::write(file, legacy.to_string()).unwrap();
    let ext = Extensions::from_path(profile);
    assert!(!ext.all()[0].pinned);
    assert!(ext.all()[0].enabled);
}

#[test]
fn import_is_reviewed_then_scoped_and_frozen_in_one_profile() {
    for version in [2, 3] {
        let root = tempdir().unwrap();
        let package = root.path().join("package");
        let profile = Some(root.path().join("a/extensions.json"));
        let mut ext = Extensions::from_path(profile.clone());
        source(&package, &manifest(version));
        ext.install(&package).unwrap();
        let site = page("https://example.com/books/1?view=plain#chapter");
        let entry = &ext.all()[0];
        let id = entry.id;
        assert_eq!(entry.manifest_version, version);
        assert_eq!(entry.hosts, ["https://*.example.com/books/*"]);
        assert!(!entry.enabled);
        assert!(ext.css_for(&site, false).is_empty());
        assert!(ext.install(&package).is_err());
        ext.set_enabled(id, true).unwrap();
        fs::remove_dir_all(&package).unwrap();
        let mut ext = Extensions::from_path(profile.clone());
        assert_eq!(ext.css_for(&site, false).trim(), STYLE);
        assert!(
            !ext.css_for(&page("https://a.example.com/books/"), false)
                .is_empty()
        );
        assert!(ext.css_for(&site, true).is_empty());
        for excluded in [
            "https://accounts.example.com/books/1",
            "https://notexample.com/books/1",
            "https://example.com.evil.org/books/1",
            "https://example.com/other/",
            "http://example.com/books/1",
            "heion://example.com/books/1",
            "file:///books/1",
            "about:blank",
        ] {
            assert!(ext.css_for(&page(excluded), false).is_empty(), "{excluded}");
        }
        let other = Extensions::from_path(Some(root.path().join("b/extensions.json")));
        assert!(other.all().is_empty());
        ext.set_enabled(id, false).unwrap();
        assert!(ext.css_for(&site, false).is_empty());
        ext.remove(id).unwrap();
        assert!(Extensions::from_path(profile).all().is_empty());
    }
}

#[test]
fn reject_scripts_unsupported_access_and_unsafe_paths() {
    let dir = tempdir().unwrap();
    let mut ext = Extensions::from_path(Some(dir.path().join("stored.json")));
    for (pointer, value) in [
        (
            "/content_scripts/0",
            json!({"matches":["https://a.example/*"],"js":["run.js"]}),
        ),
        ("/content_scripts/0/css", json!(["../style.css"])),
        ("/content_scripts/0/css", json!(["C:\\style.css"])),
        ("/content_scripts/0/matches", json!(["<all_urls>"])),
        ("/content_scripts/0/matches", json!(["*://*/*"])),
        ("/content_scripts/0/matches", json!(["https://*.co.uk/*"])),
        (
            "/content_scripts/0/matches",
            json!(["https://*.github.io/*"]),
        ),
        (
            "/content_scripts/0/matches",
            json!(["https://a.example@evil.example/*"]),
        ),
        ("/content_scripts/0/matches", json!(["file:///tmp/*"])),
    ] {
        let mut m = manifest(3);
        *m.pointer_mut(pointer).unwrap() = value;
        source(dir.path(), &m);
        assert!(ext.install(dir.path()).is_err(), "{m}");
    }
    for (key, value) in [
        ("background", json!({"service_worker":"run.js"})),
        ("permissions", json!(["cookies", "tabs"])),
        ("host_permissions", json!(["https://another.example/*"])),
        ("externally_connectable", json!({})),
    ] {
        let mut m = manifest(3);
        m[key] = value;
        source(dir.path(), &m);
        assert!(ext.install(dir.path()).is_err(), "{m}");
    }
    assert!(ext.all().is_empty());
}

#[test]
fn css_is_restricted_to_non_loading_tokens_and_properties() {
    for valid in [
        STYLE,
        "/* comment */ article > a:hover { color: rgb(1 2 3 / 90%); }",
        "[data-ad='true'] { visibility: hidden } p { font-size: 1.2em; }",
    ] {
        assert!(css::validate(valid).is_ok(), "{valid}");
    }
    for unsafe_css in [
        "@import 'remote.css';",
        "a{color:uRl('https://x.example/a')}",
        "a{background-image:image-set('https://x.example/a' 1x)}",
        "a{color:rgb(url(https://x.example/a))}",
        "a{color:var(--value)}",
        "a{--value:red}",
        "a{color:red;@import 'x';}",
        "a{color: red;",
        r"a{color:u\72l(test.png)}",
        r"@\69mport 'x';",
        "</style><script>1</script>",
    ] {
        assert!(css::validate(unsafe_css).is_err(), "{unsafe_css}");
    }
}

fn blocking() -> Value {
    json!({
        "manifest_version":3, "name":"Quiet", "version":"2",
        "permissions":["declarativeNetRequestWithHostAccess"],
        "host_permissions":["https://*.ads.example.com/*"],
        "declarative_net_request":{"rule_resources":[{"id":"local","enabled":true,"path":"rules.json"}]}
    })
}

#[test]
fn stores_are_excluded_even_when_a_site_pattern_matches() {
    let root = tempdir().unwrap();
    let mut ext = Extensions::from_path(Some(root.path().join("stored.json")));
    let mut spec = blocking();
    spec["host_permissions"] = json!([
        "https://*.ads.example.com/*",
        "https://*.google.com/*",
        "https://*.mozilla.org/*"
    ]);
    spec["content_scripts"] = json!([{
        "matches":["https://*.google.com/*", "https://*.mozilla.org/*"],
        "css":["theme/read.css"]
    }]);
    source(root.path(), &spec);
    let rules = json!([{"id":1, "action":{"type":"block"},
        "condition":{"requestDomains":["ads.example.com"]}}]);
    fs::write(root.path().join("rules.json"), rules.to_string()).unwrap();
    ext.install(root.path()).unwrap();
    ext.set_enabled(ext.all()[0].id, true).unwrap();
    let ad = page("https://ads.example.com/pixel");
    let ordinary = page("https://www.mozilla.org/");
    assert!(ext.blocks(&ordinary, &ad, false));
    assert!(ext.css_for(&ordinary, false).contains(STYLE));
    for url in [
        "https://addons.mozilla.org/firefox/",
        "https://chrome.google.com/webstore/",
        "https://chromewebstore.google.com/detail/example",
    ] {
        let listing = page(url);
        assert!(ext.css_for(&listing, false).is_empty());
        assert!(!ext.blocks(&listing, &ad, false));
    }
}

#[test]
fn static_rules_require_host_access_and_keep_all_conditions() {
    let root = tempdir().unwrap();
    let mut ext = Extensions::from_path(Some(root.path().join("stored.json")));
    source(root.path(), &blocking());
    let file = root.path().join("rules.json");
    let site = page("https://news.example.com/");
    let ad = page("https://a.ads.example.com/banner.png");
    for condition in [
        json!({"requestDomains":["ads.example.com"]}),
        json!({"urlFilter":"||ads.example.com^"}),
    ] {
        let mut condition = condition;
        condition["initiatorDomains"] = json!(["news.example.com"]);
        fs::write(
            &file,
            json!([{"id":1, "action":{"type":"block"},"condition":condition}]).to_string(),
        )
        .unwrap();
        ext.install(root.path()).unwrap();
        let id = ext.all()[0].id;
        assert!(!ext.blocks(&site, &ad, false));
        ext.set_enabled(id, true).unwrap();
        assert!(ext.blocks(&site, &ad, false));
        assert!(!ext.blocks(&site, &ad, true));
        assert!(!ext.blocks(&page("https://unrelated.example/"), &ad, false));
        assert!(!ext.blocks(&page("heion://news.example.com/"), &ad, false));
        assert!(!ext.blocks(&site, &page("http://ads.example.com/"), false));
        assert!(!ext.blocks(&site, &page("https://notads.example.com/"), false));
        ext.remove(id).unwrap();
        assert!(!ext.blocks(&site, &ad, false));
    }
    for condition in [
        json!({"requestDomains":["ungranted.example.org"]}),
        json!({"requestDomains":["ads.example.com"],"resourceTypes":["image"]}),
        json!({"urlFilter":"ads"}),
        json!({}),
    ] {
        fs::write(
            &file,
            json!([{"id":1, "action":{"type":"block"},"condition":condition}]).to_string(),
        )
        .unwrap();
        assert!(ext.install(root.path()).is_err());
    }
}

#[test]
fn cannot_save_does_not_change_live_access() {
    let root = tempdir().unwrap();
    source(root.path(), &manifest(2));
    let mut ext = Extensions::default();
    assert!(ext.install(root.path()).is_err());
    assert!(ext.all().is_empty());
    ext.path = Some(root.path().join("stored.json"));
    ext.install(root.path()).unwrap();
    let id = ext.all()[0].id;
    ext.path = None;
    assert!(ext.set_enabled(id, true).is_err());
    assert!(!ext.all()[0].enabled);
    assert!(ext.remove(id).is_err());
    assert_eq!(ext.all().len(), 1);
}

#[cfg(unix)]
#[test]
fn symlinked_folder_component_is_not_imported() {
    let root = tempdir().unwrap();
    let folder = root.path().join("source");
    source(&folder, &manifest(2));
    fs::rename(folder.join("theme"), root.path().join("outside")).unwrap();
    std::os::unix::fs::symlink("../outside", folder.join("theme")).unwrap();
    let mut ext = Extensions::from_path(Some(root.path().join("stored.json")));
    assert!(ext.install(&folder).unwrap_err().contains("linked"));
}
