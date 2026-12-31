//! Use the same store downloads and worker process as a normal install.
//! Only the document snapshots are fixtures. No third-party scripts are bundled.
use super::{Event, Page, View, tests::wait};
use crate::extensions::{Extensions, stores};
use serde_json::json;
use url::Url;

fn hidden(view: &View, doc: u64, index: usize) -> bool {
    let expected = json!({"index":index, "key":"display", "value":"none"});
    view.changes
        .iter()
        .any(|batch| batch.doc == doc && batch.edits.contains(&expected))
}

#[test]
#[ignore = "Downloads real store packages. Set HEION_EXTENSION_TEST_BINARY to a built Heion executable."]
#[expect(clippy::print_stderr, reason = "Record live store package versions")]
fn live_content_scripts() {
    let youtube = "https://www.youtube.com/watch?v=fixture";
    let body = json!({"tag":"body", "parent":-1, "attrs":{}, "text":""});
    for (listing, url, mut nodes, index, observe) in [
        (
            "https://chromewebstore.google.com/detail/fgjpmppidnklgkglimoihipcjimbkohe",
            youtube,
            json!([
                body,
                {"tag":"div", "parent":0, "attrs":{"class":"ytd-video-primary-info-renderer"}, "text":""},
                {"tag":"span", "parent":1, "attrs":{"id":"text"}, "text":"42"}
            ]),
            2,
            false,
        ),
        (
            "https://chromewebstore.google.com/detail/licdmjjpnoaeookllmlhgemlmaabbidp",
            "https://x.com/home",
            json!([
                body,
                {"tag":"aside", "parent":0, "attrs":{"data-testid":"sidebarColumn"}, "text":""},
                {"tag":"section", "parent":1, "attrs":{}, "text":"News"}
            ]),
            2,
            true,
        ),
        (
            "https://addons.mozilla.org/firefox/addon/hides-youtube-comments/",
            youtube,
            json!([
                body,
                {"tag":"div", "parent":0, "attrs":{"id":"comments"}, "text":"Comment"}
            ]),
            1,
            false,
        ),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        let mut extensions = Extensions::from_path(Some(tmp.path().join("extensions.json")));
        let entry = stores::download(listing).unwrap_or_else(|e| panic!("{listing}: {e}"));
        eprintln!(
            "{} {} (V{})",
            entry.name, entry.version, entry.manifest_version
        );
        extensions.add(entry).unwrap();
        assert!(extensions.all()[0].host.is_none());
        extensions.set_enabled(1, true).unwrap();
        let entry = &extensions.all()[0];
        let host = entry.host.as_ref().unwrap();
        let url = Url::parse(url).unwrap();
        let scripts: Vec<_> = entry
            .content
            .iter()
            .filter(|group| group.matches(&url))
            .flat_map(|group| group.js.iter().cloned())
            .collect();
        assert!(!scripts.is_empty(), "No matching content script for {url}");
        let doc = 37;
        host.send(Event::Page(Page {
            doc,
            tab: 5,
            frame: 0,
            url: url.into(),
            scripts,
            nodes: nodes.clone(),
        }));
        // The supervisor must wake the worker for delayed changes, including
        // the Firefox add-on's 600 ms interval. Never tick it manually.
        wait(host, |view| hidden(view, doc, index));
        if observe {
            wait(host, |view| view.observing.contains(&doc));
            // A new child tests the observer separately from the load handler.
            nodes.as_array_mut().unwrap().push(json!({
                "tag":"section", "parent":1, "attrs":{}, "text":"More trends"
            }));
            host.send(Event::Refresh(doc, nodes));
            wait(host, |view| hidden(view, doc, 3));
        }
        host.send(Event::Forget(doc));
        if observe {
            wait(host, |view| !view.observing.contains(&doc));
        }
        extensions.set_enabled(1, false).unwrap();
        assert!(extensions.all()[0].host.is_none());
    }
}

#[test]
#[ignore = "Downloads a real Chrome extension. Set HEION_EXTENSION_TEST_BINARY to a built Heion executable."]
fn live_action_updates_open_documents_and_icon() {
    let tmp = tempfile::tempdir().unwrap();
    let mut extensions = Extensions::from_path(Some(tmp.path().join("extensions.json")));
    let entry = stores::download(
        "https://chromewebstore.google.com/detail/ekooomlnaghfabpbbcihikpakihlhaag",
    )
    .unwrap();
    extensions.add(entry).unwrap();
    extensions.set_enabled(1, true).unwrap();
    let entry = &extensions.all()[0];
    let host = entry.host.as_ref().unwrap();
    let url = Url::parse("https://www.youtube.com/watch?v=fixture").unwrap();
    assert!(extensions.css_for(&url, false).contains("visibility"));
    for doc in 1..=2 {
        host.send(Event::Page(Page {
            doc,
            tab: doc,
            frame: 0,
            url: url.to_string(),
            scripts: entry
                .content
                .iter()
                .filter(|group| group.matches(&url))
                .flat_map(|group| group.js.iter().cloned())
                .collect(),
            nodes: json!([{"tag":"body","attrs":{},"text":"","parent":-1}]),
        }));
    }
    let class_changed = |v: &View, value: &str| {
        (1..=2).all(|doc| {
            v.changes.iter().any(|b| {
                b.doc == doc
                    && b.edits
                        .contains(&json!({"index":-1,"key":"$class","value":value}))
            })
        })
    };
    wait(host, |v| {
        v.icon.ends_with("icon-48.png") && class_changed(v, "ych-comments-hidden")
    });
    host.click();
    wait(host, |v| {
        v.icon.ends_with("icon-disabled-48.png") && class_changed(v, "")
    });
}
