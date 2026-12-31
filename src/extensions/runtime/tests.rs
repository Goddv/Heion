use super::*;
use crate::extensions::{Extensions, manifest, stores};
use heion_extension_host::{Engine, State, Stored};
use serde_json::json;
use std::time::Instant;

fn sample(background: &str, popup: &str) -> Bundle {
    let manifest = json!({
        "name":"Test","version":"1","manifest_version":3,
        "background":{"service_worker":"worker.js"},
        "action":{"default_popup":"popup.html"},
        "permissions":["storage","alarms"]
    });
    let entry = manifest::read(1, false, |path| {
        Ok(match path {
            "manifest.json" => manifest.to_string(),
            "popup.html" => {
                r#"<button>Run</button><output>Ready</output><script src="panel.js"></script>"#
                    .into()
            },
            "panel.js" => popup.into(),
            "worker.js" => background.into(),
            _ => panic!("Unexpected lookup: {path}"),
        })
    })
    .unwrap();
    Bundle {
        id: "sample".into(),
        files: entry.files,
        program: entry.program,
        catalog: entry.catalog,
        language: "en-US".into(),
    }
}

fn click() -> Event {
    Event::Input(1, "click".into(), String::new())
}

#[test]
fn popup_is_disposable_and_can_message_a_separate_worker() {
    let bundle = sample(
        r#"
        const secret = "background";
        if (typeof document !== 'undefined' || typeof window !== 'undefined') throw Error();
        chrome.runtime.onInstalled.addListener(() => browser.storage.local.set({count:1}));
        browser.runtime.onMessage.addListener(async event => {
            const {count} = await browser.storage.local.get({count:0});
            await chrome.storage.local.set({count:count+event.add});
            return count+event.add;
        });
    "#,
        r#"
        if (typeof secret !== 'undefined' || typeof fetch !== 'undefined' || typeof process !== 'undefined') throw Error();
        const out = document.querySelector("output");
        document.querySelector("button").onclick = async () => {
            out.textContent = await chrome.runtime.sendMessage({add:3});
        };
    "#,
    );
    let mut engine = Engine::new(bundle, State::default()).unwrap();
    assert_eq!(
        engine.step(Event::Installed).unwrap().state.saved.local["count"],
        1
    );
    engine.step(Event::Open(1)).unwrap();
    let result = engine.step(click()).unwrap();
    assert_eq!(result.state.saved.local["count"], 4);
    assert_eq!(result.controls.unwrap()[1]["label"], "4");
    assert!(engine.step(Event::Close).unwrap().controls.is_none());
    assert_eq!(
        engine.step(Event::Open(2)).unwrap().controls.unwrap()[1]["label"],
        "Ready"
    );
    assert_eq!(engine.step(click()).unwrap().state.saved.local["count"], 7);
}

#[test]
fn ports_notify_disconnect_and_storage_changes_cross_realms() {
    let bundle = sample(
        r#"
        chrome.runtime.onConnect.addListener(port=>{
            port.onMessage.addListener(v=>port.postMessage(v+1));
            port.onDisconnect.addListener(()=>chrome.action.setBadgeText({text:'off'}));
        });
        chrome.storage.onChanged.addListener((changes,area)=>{
            if (area==='local') chrome.action.setBadgeText({text:String(changes.number.newValue)});
        });
    "#,
        r#"
        const port=chrome.runtime.connect({name:'popup'});
        port.onMessage.addListener(number=>chrome.storage.local.set({number}));
        document.querySelector('button').onclick=()=>port.postMessage(3);
    "#,
    );
    let mut app = Engine::new(bundle, State::default()).unwrap();
    app.step(Event::Open(4)).unwrap();
    assert_eq!(app.step(click()).unwrap().state.badge, "4");
    assert_eq!(app.step(Event::Close).unwrap().state.badge, "off");
}

#[test]
fn packaged_modules_and_classic_worker_dependencies_run_from_snapshots() {
    for module in [false, true] {
        let mut bundle = sample("", "window.close()");
        bundle.program.module = module;
        bundle.files.insert(
            "helper.js".into(),
            if module {
                "export const value = 'module';"
            } else {
                "const value = 'classic';"
            }
            .into(),
        );
        let load = if module {
            "import {value} from './helper.js';"
        } else {
            "importScripts('helper.js');"
        };
        bundle.files.insert("worker.js".into(),format!("{load} chrome.action.onClicked.addListener(()=>chrome.action.setBadgeText({{text:value}}));"));
        let mut app = Engine::new(bundle, State::default()).unwrap();
        let reply = app.step(Event::Click).unwrap();
        assert_eq!(reply.state.badge, if module { "module" } else { "classic" });
        assert!(app.step(Event::Open(3)).unwrap().close);
    }
}

#[test]
fn timers_fire_and_alarms_survive_worker_recreation() {
    let mut bundle = sample(
        r#"
        browser.runtime.onInstalled.addListener(()=>browser.alarms.create('check',{delayInMinutes:0.123456}));
        chrome.alarms.onAlarm.addListener(a=>chrome.storage.local.set({alarm:a.name}));
    "#,
        "setTimeout(()=>document.querySelector('output').textContent='Ready now',1000/60);",
    );
    let mut app = Engine::new(
        sample(&bundle.files["worker.js"], &bundle.files["panel.js"]),
        State::default(),
    )
    .unwrap();
    app.step(Event::Installed).unwrap();
    let mut report = app.step(Event::Open(9)).unwrap();
    assert!(report.wake.is_some());
    std::thread::sleep(Duration::from_millis(25));
    assert_eq!(
        app.step(Event::Tick).unwrap().controls.unwrap()[1]["label"],
        "Ready now"
    );
    report.state.saved.alarms[0]["scheduledTime"] = json!(0);
    bundle.program.persistent = false;
    let mut resumed = Engine::new(bundle, report.state).unwrap();
    let reply = resumed.step(Event::Tick).unwrap();
    assert_eq!(reply.state.saved.local["alarm"], "check");
    assert!(reply.state.saved.alarms.is_empty());
}

#[test]
fn runtime_interrupts_loops_and_denies_undeclared_apis() {
    assert!(Engine::new(sample("for(;;){}", ""), State::default()).is_err());
    let mut bundle = sample(
        r#"
        if (chrome.storage || chrome.alarms || browser.tabs || browser.cookies || globalThis.fetch
            || globalThis.process || globalThis.require || globalThis.localStorage) throw Error();
    "#,
        "",
    );
    bundle.program.alarms = false;
    bundle.program.storage = false;
    Engine::new(bundle, State::default()).unwrap();
}

pub(super) fn wait(host: &Host, check: impl Fn(&View) -> bool) {
    let start = Instant::now();
    loop {
        {
            let view = host.view.lock().unwrap();
            assert!(!view.failed, "Extension failed");
            if check(&view) {
                return;
            }
            assert!(
                start.elapsed() < Duration::from_secs(8),
                "No matching state: {view:?}"
            );
        }
        std::thread::sleep(Duration::from_millis(15));
    }
}

fn input(host: &Host, kind: &str, label: &str, event: &str, value: &str) {
    let controls = host.view.lock().unwrap().controls.clone().unwrap();
    let row = controls
        .iter()
        .find(|row| row.kind == kind && row.label.contains(label))
        .unwrap_or_else(|| panic!("Missing {kind}/{label} in {controls:?}"));
    host.input(row.index, event, value);
}
fn has(view: &View, expected: &str) -> bool {
    view.controls
        .iter()
        .flat_map(|rows| rows.iter())
        .any(|row| row.label == expected || row.value == expected)
}

#[test]
#[ignore = "Downloads real store packages. Set HEION_EXTENSION_TEST_BINARY to a built Heion executable."]
#[expect(
    clippy::print_stderr,
    reason = "Record the package versions in the live test report"
)]
fn live_scripted_extensions() {
    let chrome = "https://chromewebstore.google.com/detail/";
    let firefox = "https://addons.mozilla.org/firefox/addon/";
    for (root, slug, scenario) in [
        (chrome, "obmlbfmagbgddcnmhnegnljdmhfnfgmc", "counter"),
        (firefox, "my-click-counter/", "counter"),
        (chrome, "jkhaonbenebnidjjimojchckijjamapg", "temperature"),
        (firefox, "my-text-counter-tool/", "text"),
        (chrome, "mclldohjeggncjimdghmdpoihhbjddlo", "dice"),
        (firefox, "click-counter-badge/", "badge"),
        (firefox, "coin-flip/", "coin"),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        let path = Some(tmp.path().join("extensions.json"));
        let mut extensions = Extensions::from_path(path.clone());
        let entry = stores::download(&format!("{root}{slug}")).unwrap();
        eprintln!(
            "{} {} (V{})",
            entry.name, entry.version, entry.manifest_version
        );
        extensions.add(entry).unwrap();
        let entry = &extensions.all()[0];
        let saved = entry.storage_path(path.as_deref()).unwrap();
        assert!(!entry.enabled && !saved.exists() && entry.host.is_none());
        extensions.set_enabled(1, true).unwrap();
        let host = extensions.all()[0].host.as_ref().unwrap();
        if scenario == "badge" {
            host.click();
            wait(host, |v| v.badge == "1");
        } else {
            host.open();
            wait(host, |view| view.controls.is_some());
            match scenario {
                "counter" => {
                    assert!(has(&host.view.lock().unwrap(), "0"));
                    input(host, "button", "+", "click", "");
                    wait(host, |v| has(v, "1"));
                    host.end_frame();
                    host.end_frame();
                    wait(host, |v| v.controls.is_none());
                    host.open();
                    wait(host, |v| has(v, "1"));
                },
                "temperature" => {
                    input(host, "input", "", "input", "32");
                    wait(host, |v| has(v, "89.60"));
                    input(host, "select", "", "change", "FtoC");
                    wait(host, |v| has(v, "0.00"));
                },
                "text" => {
                    input(host, "textarea", "", "input", "Heion Fjord");
                    wait(host, |v| has(v, "11") && has(v, "2"));
                },
                "coin" => {
                    input(host, "button", "", "click", "");
                    wait(host, |v| has(v, "Heads!") || has(v, "Tails!"));
                },
                "dice" => {
                    input(host, "button", "Roll", "click", "");
                    wait(host, |v| (1..=6).any(|n| has(v, &format!("Roll: {n}"))));
                    let state: Stored = crate::store::load_or_default(Some(saved.clone()));
                    assert_eq!(state.sync["history"].as_array().unwrap().len(), 1);
                },
                _ => unreachable!(),
            }
        }
        extensions.set_enabled(1, false).unwrap();
        assert!(extensions.all()[0].host.is_none());
        drop(extensions);
        let mut extensions = Extensions::from_path(path);
        if scenario == "counter" {
            extensions.set_enabled(1, true).unwrap();
            let host = extensions.all()[0].host.as_ref().unwrap();
            host.open();
            wait(host, |v| has(v, "1"));
        }
        extensions.remove(1).unwrap();
        assert!(!saved.exists());
    }
}

#[test]
fn alarms_reach_both_realms_and_private_input_types_are_omitted() {
    let bundle = sample(
        "browser.alarms.onAlarm.addListener(({name}) => browser.action.setBadgeText({text:name}));",
        r#"
        for (const type of ['PASSWORD','hIDDen','File']) {
            const field = document.createElement('input');
            field.type = type;
            document.body.appendChild(field);
        }
        chrome.alarms.onAlarm.addListener(({name}) => document.querySelector('output').textContent = name);
    "#,
    );
    let mut state = State::default();
    state
        .saved
        .alarms
        .push(json!({"name":"done","scheduledTime":0}));
    let mut app = Engine::new(bundle, state).unwrap();
    assert_eq!(app.step(Event::Open(1)).unwrap().controls.unwrap().len(), 2);
    let result = app.step(Event::Tick).unwrap();
    assert!(result.state.saved.alarms.is_empty());
    assert_eq!(result.state.badge, "done");
    assert_eq!(result.controls.unwrap()[1]["label"], "done");
}

#[test]
#[ignore = "Set HEION_EXTENSION_TEST_BINARY to a built Heion executable."]
fn process_watchdog_bounds_blocked_io_and_worker_lifetime() {
    use super::process::Guest;
    let stop = AtomicBool::new(false);
    let state = State::default();
    let bundle = sample("function loop(){queueMicrotask(loop)} loop();", "");
    let guest = Guest::start(&bundle, &state, &stop).unwrap();
    let start = Instant::now();
    // Larger than a typical pipe, with a guest still in its startup jobs.
    assert!(
        guest
            .step(
                &Event::Input(1, "input".into(), "x".repeat(512 * 1024)),
                &stop
            )
            .is_err()
    );
    drop(guest);
    assert!(start.elapsed() < Duration::from_secs(5));
    let fresh = sample(
        "chrome.action.onClicked.addListener(()=>chrome.action.setBadgeText({text:'ok'}))",
        "",
    );
    let guest = Guest::start(&fresh, &state, &stop).unwrap();
    assert_eq!(guest.step(&Event::Click, &stop).unwrap().state.badge, "ok");
}

#[test]
fn unpacked_tally_runs_its_popup_module_and_service_worker() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/extensions/tally");
    let entry = manifest::read(1, false, |name| manifest::local_file(&dir, name)).unwrap();
    let bundle = Bundle {
        id: "tally".into(),
        files: entry.files,
        program: entry.program,
        catalog: entry.catalog,
        language: "en-US".into(),
    };
    let mut engine = Engine::new(bundle, State::default()).unwrap();
    engine.step(Event::Installed).unwrap();
    let report = engine.step(Event::Open(1)).unwrap();
    assert_eq!(report.state.badge, "0");
    for (label, expected) in [("Add one", "1"), ("Add one", "2"), ("Reset", "0")] {
        let controls = report.controls.as_ref().unwrap();
        let id = controls.iter().find(|row| row["label"] == label).unwrap()["index"]
            .as_u64()
            .unwrap() as usize;
        let result = engine
            .step(Event::Input(id, "click".into(), String::new()))
            .unwrap();
        assert_eq!(result.state.badge, expected);
        assert_eq!(result.controls.unwrap()[0]["label"], expected);
    }
}

#[test]
#[ignore = "Runs for one idle period. Set HEION_EXTENSION_TEST_BINARY to a built Heion executable."]
fn alarm_wakes_idle_worker_with_saved_and_session_state() {
    let tmp = tempfile::tempdir().unwrap();
    let mut ext = Extensions::from_path(Some(tmp.path().join("extensions.json")));
    let worker = r#"
        let initial = false;
        chrome.runtime.onInstalled.addListener(() => {
            initial = true;
            chrome.storage.local.set({saved:3});
            chrome.storage.session.set({live:4});
            chrome.alarms.create('wake',{when:Date.now()+32000});
        });
        chrome.runtime.onSuspend.addListener(()=>chrome.action.setBadgeText({text:'idle'}));
        chrome.alarms.onAlarm.addListener(async () => {
            const {saved}=await chrome.storage.local.get('saved');
            const {live}=await chrome.storage.session.get('live');
            await chrome.action.setBadgeText({text:initial ? 'old' : String(saved+live)});
        });
    "#;
    let sample = sample(worker, "");
    let entry = manifest::read(1, false, |name| Ok(sample.files[name].clone())).unwrap();
    ext.add(entry).unwrap();
    ext.set_enabled(1, true).unwrap();
    let host = ext.all()[0].host.as_ref().unwrap();
    std::thread::sleep(IDLE);
    wait(host, |view| view.badge == "idle");
    wait(host, |view| view.badge == "7");
}

fn document(doc: u64, tab: u64) -> Event {
    Event::Page(Page {
        doc,
        tab,
        frame: 0,
        url: format!("https://example.org/article/{tab}"),
        scripts: vec!["page.js".into()],
        nodes: json!([{"tag":"body","attrs":{},"text":"","parent":-1},{"tag":"div","attrs":{"id":"comments"},"text":"Before","parent":0}]),
    })
}

#[test]
fn isolated_tabs_route_replies_and_dispose_documents() {
    let mut bundle = sample(
        r#"
        const backgroundOnly=true;
        chrome.runtime.onMessage.addListener((message,sender,send)=>{
          if(sender.url!==sender.tab.url || sender.frameId!==0) throw Error();
          send(sender.tab.id);
        });
        "#,
        r#"
        const output=document.querySelector('output');
        if(typeof pageOnly!=='undefined') throw Error();
        const ask=async()=>{
            const [tab]=await browser.tabs.query({currentWindow:true,active:true});
            const data=await browser.tabs.sendMessage(tab.id,{text:tab.title});
            output.textContent=String(data.id);
        };
        document.querySelector('button').onclick=()=>ask().catch(()=>output.textContent='closed');
        "#,
    );
    let mut manifest: Value = serde_json::from_str(&bundle.files["manifest.json"]).unwrap();
    manifest["permissions"] = json!(["storage", "tabs"]);
    bundle
        .files
        .insert("manifest.json".into(), manifest.to_string());
    bundle.files.insert("page.js".into(),r#"
        if(typeof backgroundOnly!=='undefined'||chrome.tabs||chrome.storage.session||chrome.action||globalThis.fetch||globalThis.localStorage)throw Error();
        const pageOnly=chrome.runtime.sendMessage({ready:true});
        browser.runtime.onMessage.addListener(async message=>{
            document.getElementById('comments').textContent=message.text;
            return {id:await pageOnly};
        });
    "#.into());
    let mut engine = Engine::new(bundle, State::default()).unwrap();
    engine.step(document(1, 11)).unwrap();
    engine.step(document(2, 12)).unwrap();
    engine
        .step(Event::Tabs(vec![
            json!({"id":11,"active":false}),
            json!({"id":12,"active":true,"title":"Updated"}),
        ]))
        .unwrap();
    engine.step(Event::Open(1)).unwrap();
    let reply = engine.step(click()).unwrap();
    assert_eq!(reply.controls.unwrap()[1]["label"], "12");
    assert_eq!(reply.changes.len(), 1);
    assert_eq!(reply.changes[0].doc, 2);
    assert_eq!(
        reply.changes[0].edits,
        [json!({"index":1,"key":"$text","value":"Updated"})]
    );
    engine.step(Event::Forget(2)).unwrap();
    let reply = engine.step(click()).unwrap();
    assert_eq!(reply.controls.unwrap()[1]["label"], "closed");
    assert!(reply.changes.is_empty());
    assert!(!engine.step(Event::Forget(1)).unwrap().live);
}

#[test]
fn installed_page_tools_handles_query_and_two_clicks() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/extensions/page-tools");
    let entry = manifest::read(1, false, |path| manifest::local_file(&dir, path)).unwrap();
    assert!(entry.active_tab && !entry.tabs);
    let bundle = Bundle {
        id: "tools".into(),
        catalog: entry.catalog,
        language: "fr".into(),
        files: entry.files,
        program: entry.program,
    };
    let mut engine = Engine::new(bundle, State::default()).unwrap();
    let Event::Page(mut page) = document(70, 5) else {
        unreachable!()
    };
    page.url = "http://127.0.0.1:8765/article/".into();
    page.scripts = entry.content[0].js.clone();
    engine.step(Event::Page(page)).unwrap();
    engine
        .step(Event::Tabs(vec![json!({"id":5,"active":true})]))
        .unwrap();
    let reply = engine.step(Event::Open(1)).unwrap();
    let button = reply
        .controls
        .unwrap()
        .into_iter()
        .find(|r| r["kind"] == "button")
        .unwrap();
    assert_eq!(button["label"], "Hide comments");
    for display in ["none", "block"] {
        let reply = engine
            .step(Event::Input(
                button["index"].as_u64().unwrap() as usize,
                "click".into(),
                String::new(),
            ))
            .unwrap();
        assert_eq!(
            reply.changes[0].edits[0],
            json!({"index":1,"key":"display","value":display})
        );
    }
}

#[test]
fn tab_events_ports_and_locale_catalogue_are_scoped() {
    let mut bundle = sample(
        r#"
        chrome.tabs.onActivated.addListener(({tabId})=>chrome.action.setTitle({title:String(tabId)}));
        chrome.tabs.onRemoved.addListener(()=>chrome.action.setTitle({title:'gone'}));
        "#,
        r#"
        const port=chrome.tabs.connect(9,{name:'panel'});
        port.onMessage.addListener(v=>document.querySelector('output').textContent=v);
        port.onDisconnect.addListener(()=>document.querySelector('output').textContent='offline');
        port.postMessage(browser.i18n.getMessage('Greeting',['Fjord']));
    "#,
    );
    bundle.files.insert(
        "manifest.json".into(),
        json!({"name":"Example","manifest_version":3,"permissions":["tabs"]}).to_string(),
    );
    bundle.catalog =
        json!({"greeting":{"message":"Hello $NAME$","placeholders":{"name":{"content":"$1"}}}});
    bundle.files.insert(
        "page.js".into(),
        "browser.runtime.onConnect.addListener(p=>p.onMessage.addListener(m=>p.postMessage(m)))"
            .into(),
    );
    let mut engine = Engine::new(bundle, State::default()).unwrap();
    engine.step(document(91, 9)).unwrap();
    assert_eq!(
        engine
            .step(Event::Tabs(vec![json!({"id":9,"active":true})]))
            .unwrap()
            .state
            .title,
        "9"
    );
    assert_eq!(
        engine.step(Event::Open(3)).unwrap().controls.unwrap()[1]["label"],
        "Hello Fjord"
    );
    assert_eq!(
        engine.step(Event::Forget(91)).unwrap().controls.unwrap()[1]["label"],
        "offline"
    );
    assert_eq!(
        engine.step(Event::Tabs(vec![])).unwrap().state.title,
        "gone"
    );
}

#[test]
fn scripting_needs_host_authorization_and_never_exposes_function_to_the_browser() {
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/extensions/reading-mode");
    let entry = manifest::read(1, false, |path| manifest::local_file(&dir, path)).unwrap();
    assert!(entry.active_tab && entry.invoke);
    let bundle = Bundle {
        id: "reading-mode".into(),
        catalog: entry.catalog,
        language: "fr".into(),
        files: entry.files,
        program: entry.program,
    };
    let mut engine = Engine::new(bundle, State::default()).unwrap();
    engine
        .step(Event::Tabs(vec![json!({"id":5,"active":true})]))
        .unwrap();
    let reply = engine.step(Event::Open(1)).unwrap();
    let button = reply
        .controls
        .unwrap()
        .into_iter()
        .find(|r| r["kind"] == "button")
        .unwrap();
    let press = || {
        Event::Input(
            button["index"].as_u64().unwrap() as usize,
            "click".into(),
            String::new(),
        )
    };
    let ask = engine.step(press()).unwrap();
    assert!(ask.changes.is_empty());
    assert_eq!(ask.requests.len(), 1);
    let (seq, tab) = ask.requests[0];
    assert_eq!(tab, 5);
    assert!(!serde_json::to_string(&ask).unwrap().contains("classList"));
    assert!(
        engine
            .step(Event::Authorize(seq, None))
            .unwrap()
            .changes
            .is_empty()
    );
    let Event::Page(mut page) = document(91, 5) else {
        unreachable!()
    };
    page.scripts.clear();
    engine.step(Event::Page(page)).unwrap();
    for size in ["22px", "18px"] {
        let ask = engine.step(press()).unwrap();
        let reply = engine
            .step(Event::Authorize(ask.requests[0].0, Some(91)))
            .unwrap();
        assert_eq!(reply.changes.len(), 1);
        assert!(
            reply.changes[0]
                .edits
                .contains(&json!({"index":0,"key":"font-size","value":size}))
        );
        assert!(
            reply
                .controls
                .unwrap()
                .iter()
                .any(|c| c["label"] == format!("Text is now {size}."))
        );
    }
}

#[test]
fn v2_executes_only_packaged_files_on_approved_documents() {
    let entry=manifest::read(1,false,|file|Ok(match file {
        "manifest.json"=>json!({"name":"Manual","version":"1","manifest_version":2,"permissions":["activeTab"],"background":{"scripts":["bg.js"]},"browser_action":{"default_title":"Read"}}).to_string(),
        "bg.js"=>r#"chrome.browserAction.onClicked.addListener(t=>chrome.tabs.executeScript(t.id,{file:"content.js"},([title])=>chrome.browserAction.setTitle({title})))"#.into(),
        "content.js"=>"document.body.style.color='blue'; 'Changed'".into(),
        _=>panic!("Unexpected path {file}")
    })).unwrap();
    let bundle = Bundle {
        id: "manual".into(),
        catalog: entry.catalog,
        language: "en".into(),
        files: entry.files,
        program: entry.program,
    };
    let mut engine = Engine::new(bundle, State::default()).unwrap();
    engine
        .step(Event::Tabs(vec![json!({"id":9,"active":true})]))
        .unwrap();
    let Event::Page(mut page) = document(11, 9) else {
        unreachable!()
    };
    page.scripts.clear();
    engine.step(Event::Page(page)).unwrap();
    let ask = engine.step(Event::Click).unwrap();
    let state = engine
        .step(Event::Authorize(ask.requests[0].0, Some(11)))
        .unwrap();
    assert_eq!(state.state.title, "Changed");
    assert_eq!(
        state.changes[0].edits,
        [json!({"index":0,"key":"color","value":"blue"})]
    );
}
