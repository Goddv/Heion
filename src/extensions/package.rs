//! Snapshot package-local code before it can run. Both installed snapshots
//! and new imports take the same path. No loader here evaluates JavaScript.
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use html5ever::tokenizer::{
    BufferQueue, CharacterTokens, StartTag, Tag, TagToken, Token, TokenSink, TokenSinkResult,
    Tokenizer, states::RawKind,
};
use rquickjs::loader::{BuiltinLoader, ImportAttributes, Resolver};
use rquickjs::{Context, Ctx, Module, Runtime};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::manifest::{MAX_FILES, file_name};

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub(super) struct Program {
    pub background: Vec<String>,
    pub background_document: Option<Value>,
    pub module: bool,
    pub persistent: bool,
    pub popup: Vec<String>,
    pub popup_modules: BTreeSet<String>,
    pub document: Option<Value>,
    pub storage: bool,
    pub alarms: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Background {
    service_worker: Option<String>,
    scripts: Option<Vec<String>>,
    page: Option<String>,
    persistent: Option<bool>,
    #[serde(rename = "type")]
    kind: Option<String>,
}

fn suffix(path: &str) -> &'static str {
    if path.ends_with(".mjs") {
        ".mjs"
    } else {
        ".js"
    }
}

/// Package URLs never resolve against the filesystem, an extension-supplied
/// base URL or the active tab. Only ordinary JS paths may enter the snapshot.
pub(super) fn script_path(base: &str, reference: &str) -> Result<String, String> {
    let relative = reference.strip_prefix("./").unwrap_or(reference);
    let path = match base.rsplit_once('/') {
        Some((directory, _)) => format!("{directory}/{relative}"),
        None => relative.to_owned(),
    };
    file_name(&path, suffix(&path))?;
    Ok(path)
}

impl Program {
    pub(super) fn set_background(
        &mut self,
        mv: u8,
        spec: Background,
        load: &mut impl FnMut(&str, &str) -> Result<String, String>,
    ) -> Result<(), String> {
        self.module = match spec.kind.as_deref() {
            None | Some("classic") => false,
            Some("module") if mv == 3 => true,
            _ => return Err("Use classic scripts or a Manifest V3 module worker.".into()),
        };
        self.persistent = spec.persistent.unwrap_or(mv == 2);
        self.background = match (spec.service_worker, spec.scripts, spec.page) {
            (Some(worker), None, None) if mv == 3 && spec.persistent.is_none() => {
                vec![script_path("manifest.json", &worker)?]
            },
            (None, Some(scripts), None)
                if (mv == 2 || !self.persistent) && (1..=MAX_FILES).contains(&scripts.len()) =>
            {
                scripts
                    .into_iter()
                    .map(|name| script_path("manifest.json", &name))
                    .collect::<Result<_, _>>()?
            },
            (None, None, Some(path)) if mv == 2 => {
                let ext = if path.ends_with(".htm") {
                    ".htm"
                } else {
                    ".html"
                };
                let page = Page::read(&path, &load(&path, ext)?)?;
                if !page.modules.is_empty() {
                    return Err("Use classic scripts on a Manifest V2 background page.".into());
                }
                self.background_document = Some(serde_json::json!(page.nodes));
                page.scripts
            },
            _ => {
                return Err(
                    "Choose one background entry: V2 page, ordered scripts or a V3 service worker."
                        .into(),
                );
            },
        };
        Ok(())
    }

    pub(super) fn set_popup(&mut self, path: &str, html: &str) -> Result<(), String> {
        let page = Page::read(path, html)?;
        self.popup = page.scripts;
        self.popup_modules = page.modules;
        self.document = Some(serde_json::json!(page.nodes));
        Ok(())
    }

    pub(super) fn snapshot_scripts(
        &self,
        mut load: impl FnMut(&str, &str) -> Result<String, String>,
    ) -> Result<(), String> {
        let mut pending = BTreeSet::new();
        for path in &self.background {
            pending.insert((path.clone(), self.module));
        }
        for path in &self.popup {
            if self.popup_modules.contains(path) {
                pending.insert((path.clone(), true));
            } else {
                // importScripts is only exposed to classic background workers.
                load(path, suffix(path))?;
            }
        }
        let mut scanned = BTreeSet::new();
        while let Some((path, module)) = pending.pop_first() {
            if !scanned.insert((path.clone(), module)) {
                continue;
            }
            let source = load(&path, suffix(&path))?;
            let dependencies = if module {
                module_imports(&path, &source)?
            } else {
                // All importScripts calls, including nested ones, resolve
                // against the worker's entry URL.
                classic_imports(&self.background[0], &source)?
            };
            for dependency in dependencies {
                pending.insert((dependency, module));
            }
            if pending.len() > MAX_FILES * 2 {
                return Err("Too many imported extension scripts.".into());
            }
        }
        Ok(())
    }
}

// Ask QuickJS for the actual static module specifiers in compile-only mode.
// A single inert module satisfies resolution while the package reader is
// outside the VM. The real runtime can only see the approved copies later.
struct Imports(Rc<RefCell<BTreeSet<String>>>);

impl Resolver for Imports {
    fn resolve<'js>(
        &mut self,
        _: &Ctx<'js>,
        base: &str,
        name: &str,
        _: Option<ImportAttributes<'js>>,
    ) -> rquickjs::Result<String> {
        if !name.starts_with("./") {
            return Err(rquickjs::Error::new_resolving(base, name));
        }
        let mut paths = self.0.borrow_mut();
        let path =
            script_path(base, name).map_err(|_| rquickjs::Error::new_resolving(base, name))?;
        paths.insert(path);
        if paths.len() > MAX_FILES {
            return Err(rquickjs::Error::new_resolving(base, name));
        }
        Ok("stub".into())
    }
}

fn module_imports(path: &str, source: &str) -> Result<BTreeSet<String>, String> {
    let imports = Rc::new(RefCell::new(BTreeSet::new()));
    let runtime = Runtime::new().map_err(|_| "Cannot check extension modules.")?;
    runtime.set_memory_limit(8 << 20);
    runtime.set_max_stack_size(256 << 10);
    runtime.set_loader(
        Imports(imports.clone()),
        BuiltinLoader::default().with_module("stub", ""),
    );
    let context = Context::full(&runtime).map_err(|_| "Cannot check extension modules.")?;
    context
        .with(|ctx| Module::declare(ctx, path, source).map(|_| ()))
        .map_err(|_| format!("Cannot compile {path}. Check syntax and local module imports."))?;
    Ok(imports.take())
}

/// Only literal importScripts calls can add files to a classic worker's
/// snapshot. Computed paths cannot grant a worker access to further files.
fn classic_imports(path: &str, source: &str) -> Result<BTreeSet<String>, String> {
    let mut imports = BTreeSet::new();
    let mut chars = source.char_indices();
    while let Some((offset, c)) = chars.next() {
        // Skip quoted text and comments. The runtime still fails closed
        // for computed paths and any call the snapshot does not recognise.
        match c {
            '\'' | '"' | '`' => {
                while let Some((_, ch)) = chars.next() {
                    if ch == '\\' {
                        chars.next();
                    } else if ch == c {
                        break;
                    }
                }
                continue;
            },
            '/' if chars.as_str().starts_with('/') => {
                chars.find(|(_, ch)| matches!(ch, '\n' | '\r'));
                continue;
            },
            '/' if chars.as_str().starts_with('*') => {
                chars.next();
                while chars.find(|(_, ch)| *ch == '*').is_some() {
                    if chars.as_str().starts_with('/') {
                        chars.next();
                        break;
                    }
                }
                continue;
            },
            'i' => {},
            _ => continue,
        }
        let Some(mut args) = source[offset..]
            .strip_prefix("importScripts")
            .and_then(|tail| tail.trim_start().strip_prefix('('))
        else {
            continue;
        };
        let invalid = "Use literal local JavaScript paths in importScripts().";
        loop {
            args = args.trim_start();
            if args.starts_with(')') {
                break;
            }
            let quote = args
                .chars()
                .next()
                .filter(|c| matches!(c, '\'' | '"'))
                .ok_or(invalid)?;
            let (file, after) = args[1..].split_once(quote).ok_or(invalid)?;
            imports.insert(script_path(path, file)?);
            if imports.len() > MAX_FILES {
                return Err("Too many imported extension scripts.".into());
            }
            let after = after.trim_start();
            if after.starts_with(')') {
                break;
            }
            args = after.strip_prefix(',').ok_or(invalid)?;
        }
    }
    Ok(imports)
}

#[derive(Serialize)]
struct Node {
    tag: String,
    attrs: BTreeMap<String, String>,
    parent: i32,
    text: String,
}

struct Page {
    nodes: Vec<Node>,
    stack: Vec<usize>,
    skip: Option<String>,
    scripts: Vec<String>,
    modules: BTreeSet<String>,
}

impl Page {
    fn read(path: &str, html: &str) -> Result<Self, String> {
        if html.len() > 32 * 1024 {
            return Err("Extension HTML must fit in 32 KiB.".into());
        }
        let root = Node {
            tag: "body".into(),
            attrs: BTreeMap::new(),
            parent: -1,
            text: String::new(),
        };
        let page = Self {
            nodes: vec![root],
            stack: vec![0],
            skip: None,
            scripts: vec![],
            modules: BTreeSet::new(),
        };
        let tokenizer = Tokenizer::new(
            Sink {
                path,
                page: RefCell::new(Ok(page)),
            },
            Default::default(),
        );
        let input = BufferQueue::default();
        input.push_back(html.into());
        let _ = tokenizer.feed(&input);
        tokenizer.end();
        let page = tokenizer.sink.page.into_inner()?;
        if page.scripts.is_empty() || page.skip.is_some() {
            return Err("Use supported static markup or include a packaged script with a closing script tag.".into());
        }
        Ok(page)
    }

    fn token(&mut self, path: &str, token: Token) -> Result<TokenSinkResult<()>, String> {
        let next = TokenSinkResult::Continue;
        match token {
            CharacterTokens(text) => match self.skip.as_deref() {
                Some("script") if !text.trim().is_empty() => {
                    return Err("Inline extension scripts are unsupported.".into());
                },
                None => self.nodes[*self.stack.last().unwrap()].text.push_str(&text),
                _ => {},
            },
            TagToken(tag) if tag.kind == StartTag => return self.start(path, tag),
            TagToken(tag) => {
                let name = tag.name.as_ref();
                if self.skip.as_deref() == Some(name) {
                    self.skip = None;
                } else if let Some(position) =
                    self.stack.iter().rposition(|i| self.nodes[*i].tag == name)
                {
                    self.stack.truncate(position.max(1));
                }
            },
            _ => {},
        }
        Ok(next)
    }

    fn start(&mut self, path: &str, tag: Tag) -> Result<TokenSinkResult<()>, String> {
        let name = tag.name.as_ref();
        if tag.attrs.len() > 64
            || tag.had_duplicate_attributes
            || tag.attrs.iter().any(|a| a.name.local.starts_with("on"))
        {
            return Err("Use simple attributes and register events in a local script.".into());
        }
        let attrs: BTreeMap<String, String> = tag
            .attrs
            .into_iter()
            .map(|attr| (attr.name.local.to_string(), attr.value.to_string()))
            .collect();
        match name {
            "script" => {
                let src = attrs
                    .get("src")
                    .ok_or("Use a local JavaScript file instead of an inline script.")?;
                let script = script_path(path, src)?;
                if self.scripts.len() >= MAX_FILES || self.scripts.contains(&script) {
                    return Err("Too many scripts or a repeated script tag.".into());
                }
                match attrs.get("type").map(String::as_str) {
                    None | Some("" | "text/javascript" | "application/javascript") => {},
                    Some("module") => {
                        self.modules.insert(script.clone());
                    },
                    _ => return Err("Unsupported script type.".into()),
                }
                self.scripts.push(script);
                self.skip = Some(name.into());
                return Ok(TokenSinkResult::RawData(RawKind::ScriptData));
            },
            "title" | "style" => {
                self.skip = Some(name.into());
                return Ok(TokenSinkResult::RawData(RawKind::Rawtext));
            },
            "html" | "head" | "meta" | "link" => return Ok(TokenSinkResult::Continue),
            "body" => {
                self.nodes[0].attrs = attrs;
                return Ok(TokenSinkResult::Continue);
            },
            "iframe" | "frame" | "object" | "embed" | "base" | "template" | "noscript" => {
                return Err("Embedded pages and executable templates are unsupported.".into());
            },
            _ => {},
        }
        if self.nodes.len() >= 512 || self.stack.len() >= 32 {
            return Err("Extension page exceeds 512 elements or 32 levels.".into());
        }
        let parent = *self.stack.last().unwrap() as i32;
        self.nodes.push(Node {
            tag: name.into(),
            attrs,
            parent,
            text: String::new(),
        });
        if !tag.self_closing
            && !matches!(
                name,
                "area" | "br" | "col" | "hr" | "img" | "input" | "source" | "track" | "wbr"
            )
        {
            self.stack.push(self.nodes.len() - 1);
        }
        Ok(if name == "textarea" {
            TokenSinkResult::RawData(RawKind::Rcdata)
        } else {
            TokenSinkResult::Continue
        })
    }
}

struct Sink<'a> {
    path: &'a str,
    page: RefCell<Result<Page, String>>,
}

impl TokenSink for Sink<'_> {
    type Handle = ();

    fn process_token(&self, token: Token, _: u64) -> TokenSinkResult<()> {
        let mut page = self.page.borrow_mut();
        if let Ok(ref mut document) = *page {
            match document.token(self.path, token) {
                Ok(result) => return result,
                Err(error) => *page = Err(error),
            }
        }
        TokenSinkResult::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn local_scripts_and_controls_are_snapshotted_in_tree_order() {
        let mut program = Program::default();
        program
            .set_popup(
                "tools/panel.html",
                r#"
            <head><title>Hidden</title><script src="./first.js" defer></script></head>
            <body class=menu><div><button id=increment>Add &amp; save</button>
            <input id=notify type=checkbox checked><textarea>2 &lt; 4</textarea></div>
            <script src="panel.js" type=module></script></body>
        "#,
            )
            .unwrap();
        assert_eq!(program.popup, ["tools/first.js", "tools/panel.js"]);
        assert!(program.popup_modules.contains("tools/panel.js"));
        let nodes = program.document.unwrap();
        assert_eq!(nodes[0]["attrs"]["class"], "menu");
        assert_eq!(nodes[2]["text"], "Add & save");
        assert_eq!(nodes[2]["parent"], 1);
        assert_eq!(nodes[3]["attrs"]["checked"], "");
        assert_eq!(nodes[4]["parent"], 1);
        assert_eq!(nodes[4]["text"], "2 < 4");
    }

    #[test]
    fn compile_only_discovery_resolves_cycles_and_shared_sources() {
        let program = Program {
            module: true,
            background: vec!["lib/worker.js".into()],
            ..Default::default()
        };
        let mut files = BTreeMap::from([
            (
                "lib/worker.js",
                "import { counter } from './state.js'; import './other.mjs'; throw new Error('never run');",
            ),
            (
                "lib/state.js",
                "import './worker.js'; export const counter = 0;",
            ),
            ("lib/other.mjs", "export {counter} from './state.js';"),
        ]);
        program
            .snapshot_scripts(|path, _| Ok(files.remove(path).unwrap().to_owned()))
            .unwrap();
        assert!(files.is_empty());
    }

    #[test]
    fn classic_workers_snapshot_literal_imports() {
        let imports =
            classic_imports("tools/worker.js", r#"self.importScripts('a.js', "./b.js")"#).unwrap();
        assert_eq!(
            imports,
            BTreeSet::from(["tools/a.js".into(), "tools/b.js".into()])
        );
        assert!(classic_imports("worker.js", "importScripts(variable)").is_err());
        let comments = r#"
          // importScripts('removed.js')
          /* importScripts('old.js') */
          const help = "importScripts('not-a-dependency.js')";
        "#;
        assert!(classic_imports("worker.js", comments).unwrap().is_empty());
    }

    #[test]
    fn pages_and_workers_reject_unapproved_script_sources() {
        for html in [
            "<script>run()</script>",
            "<script src='valid.js'>run()</script>",
            "<script src='valid.js'></script><div ONCLICK='run()'>Click</div>",
            "<base href='https://example.org/'><script src='valid.js'></script>",
            "<script src='valid.js'></script><iframe src='https://example.org/'>",
            "<script src='valid.js'>",
        ] {
            assert!(Page::read("popup.html", html).is_err(), "{html}");
        }
        for file in [
            "../bad.js",
            "/bad.js",
            "https://example.org/bad.js",
            "data:text/javascript,bad.js",
            "a%2fb.js",
            "..\\bad.js",
            "bad.css",
        ] {
            assert!(Page::read("popup.html", &format!("<script src='{file}'></script>")).is_err());
            assert!(module_imports("worker.js", &format!("import '{file}';")).is_err());
            assert!(classic_imports("worker.js", &format!("importScripts('{file}')")).is_err());
        }
        for source in ["<div>".repeat(40), "<input>".repeat(512)] {
            assert!(Page::read("popup.html", &(source + "<script src='p.js'></script>")).is_err());
        }
    }

    #[test]
    fn background_kinds_follow_the_manifest_version() {
        let background = |mv, value: Value| {
            let mut program = Program::default();
            let spec = serde_json::from_value(value).unwrap();
            program.set_background(mv, spec, &mut |_, _| {
                Ok("<div id=log></div><script src='./events.js'></script>".into())
            })?;
            Ok::<_, String>(program)
        };
        let page = background(2, json!({"page":"bg/page.html"})).unwrap();
        assert!(page.persistent && page.background_document.is_some());
        assert_eq!(page.background, ["bg/events.js"]);
        let list = background(3, json!({"scripts":["first.js", "second.js"]})).unwrap();
        assert_eq!(list.background, ["first.js", "second.js"]);
        assert!(!list.persistent);
        for (mv, spec) in [
            (2, json!({"service_worker":"worker.js"})),
            (3, json!({"page":"page.html"})),
            (3, json!({"scripts":[]})),
            (
                3,
                json!({"scripts":["all.js"],"service_worker":"worker.js"}),
            ),
            (3, json!({"service_worker":"worker.js","persistent":true})),
            (3, json!({"service_worker":"worker.js","type":"unknown"})),
        ] {
            assert!(background(mv, spec).is_err());
        }
    }
}
