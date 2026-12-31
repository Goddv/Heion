//! A QuickJS runtime per global environment. In particular a closed popup
//! cannot leave promises, event handlers or globals in the background page.
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use rquickjs::context::EvalOptions;
use rquickjs::loader::{BuiltinLoader, BuiltinResolver};
use rquickjs::{Context, Ctx, Function, Module, Object, Persistent, Runtime};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Bundle, Page, State};

#[derive(Deserialize)]
pub(super) struct Effects {
    pub state: Option<State>,
    pub close: bool,
    pub outgoing: Vec<Value>,
    #[serde(default)]
    pub edits: Vec<Value>,
    #[serde(default)]
    pub observing: bool,
    pub controls: Option<Vec<Value>>,
    pub wake: Option<u64>,
}

pub(super) struct Realm {
    // Drop persistent handles before the context they belong to.
    bridge: Persistent<Object<'static>>,
    context: Context,
    deadline: Rc<Cell<Instant>>,
    pub observing: bool,
    pub wake: Option<u64>,
}

const BUDGET: Duration = Duration::from_millis(100);

fn parse<'js>(
    ctx: &Ctx<'js>,
    value: &impl serde::Serialize,
) -> rquickjs::Result<rquickjs::Value<'js>> {
    ctx.json_parse(serde_json::to_vec(value).map_err(|_| rquickjs::Error::Unknown)?)
}

impl Realm {
    pub fn new(
        bundle: &Bundle,
        state: &State,
        background: bool,
        session: u64,
        page: Option<&Page>,
        tabs: &[Value],
    ) -> Result<Self, String> {
        let rt = Runtime::new().map_err(|e| e.to_string())?;
        rt.set_memory_limit(16 << 20);
        rt.set_max_stack_size(384 << 10);
        let deadline = Rc::new(Cell::new(Instant::now() + BUDGET));
        let interrupt = deadline.clone();
        rt.set_interrupt_handler(Some(Box::new(move || Instant::now() >= interrupt.get())));
        let mut loader = BuiltinLoader::default();
        let mut resolver = BuiltinResolver::default();
        let program = &bundle.program;
        let mut imports = std::collections::BTreeMap::new();
        let directory = program
            .background
            .first()
            .and_then(|path| path.rsplit_once('/'))
            .map_or(String::new(), |(dir, _)| format!("{dir}/"));
        for (path, text) in &bundle.files {
            if path.ends_with(".js") || path.ends_with(".mjs") {
                loader.add_module(path, text.as_str());
                resolver.add_module(path);
                if background
                    && !program.module
                    && let Some(local) = path.strip_prefix(&directory)
                {
                    imports.insert(local.to_owned(), text.clone());
                }
            }
        }
        rt.set_loader(resolver, loader);
        let context = Context::full(&rt).map_err(|e| e.to_string())?;
        let (scripts, document) = if let Some(page) = page {
            (&page.scripts, &None)
        } else if background {
            (&program.background, &program.background_document)
        } else {
            (&program.popup, &program.document)
        };
        let manifest: Value =
            serde_json::from_str(&bundle.files["manifest.json"]).map_err(|e| e.to_string())?;
        let config = json!({
            "manifest": manifest, "id":bundle.id, "state":state,
            "tabs":tabs, "language":bundle.language, "catalog":bundle.catalog,
            "platform":{"os":if cfg!(target_os="macos"){"mac"}else if cfg!(windows){"win"}else{"linux"},
            "arch":if cfg!(target_arch="aarch64"){"arm64"}else{std::env::consts::ARCH}},
            "content":page.is_some(),
            "worker":background, "storage":program.storage, "alarms":program.alarms,
            "session":session
        });
        let bridge = context
            .with(|ctx| -> rquickjs::Result<_> {
                // importScripts loads classic scripts in this global scope. A
                // JavaScript eval would discard top-level const and let bindings.
                if background && !program.module {
                    let import=Function::new(ctx.clone(),move |ctx:Ctx<'_>,paths:rquickjs::function::Rest<String>|{
                        for path in paths.0{
                            let name=path.strip_prefix("./").unwrap_or(&path);
                            let code=imports.get(name).ok_or_else(||rquickjs::Exception::throw_type(&ctx,"Unpackaged import"))?;
                            let mut opts=EvalOptions::default();
                            opts.strict=false;
                            opts.filename=Some(path);
                            ctx.eval_with_options::<(),_>(code.as_str(),opts)?;
                        }
                        Ok::<_,rquickjs::Error>(())
                    })?;
                    ctx.globals().set("importScripts",import)?;
                }
                let init: Function = ctx.eval(include_str!("api.js"))?;
                let install:Function=ctx.eval(include_str!("browser.js"))?;
                let api: Object = init.call((parse(&ctx, &config)?,install))?;
                if let Some(page)=page {
                    ctx.eval::<(),_>(include_str!("dom.js"))?;
                    let init:Function=ctx.eval(include_str!("content.js"))?;
                    let url=url::Url::parse(&page.url).map_err(|_|rquickjs::Error::Unknown)?;
                    let location=json!({"href":page.url,"hostname":url.host_str(),"host":&url[url::Position::BeforeHost..url::Position::AfterPort],
                        "protocol":format!("{}:",url.scheme()),"origin":url.origin().ascii_serialization(),
                        "pathname":url.path(),"search":url.query().map(|q|format!("?{q}")).unwrap_or_default(),
                        "hash":url.fragment().map(|h|format!("#{h}")).unwrap_or_default()});
                    init.call::<_,()>((parse(&ctx,&page.nodes)?,parse(&ctx,&location)?,page.frame==0))?;
                }else if let Some(tree) = document {
                    crate::extensions::package::install_popup_dom(&ctx)?;
                    ctx.globals()
                        .get::<_, Function>("__mount")?
                        .call::<_, ()>((parse(&ctx, tree)?,))?;
                } else if background && manifest["background"]["service_worker"].is_null() {
                    ctx.eval::<(), _>(include_str!("dom.js"))?;
                    ctx.eval::<(), _>("__mount([{tag:'body',attrs:{},parent:-1,text:''}])")?;
                }
                for path in scripts {
                    let code = bundle.files.get(path).ok_or(rquickjs::Error::Unknown)?;
                    let module = if background {
                        program.module
                    } else {
                        page.is_none() && program.popup_modules.contains(path)
                    };
                    if module {
                        let promise = Module::evaluate(ctx.clone(), path.as_str(), code.as_str())?;
                        ctx.drain_jobs().map_err(|_| rquickjs::Error::Unknown)?;
                        if let Some(result) = promise.result::<()>() {
                            result?;
                        }
                    } else {
                        let mut opts = EvalOptions::default();
                        opts.strict = false;
                        opts.filename = Some(path.clone());
                        ctx.eval_with_options::<(), _>(code.as_str(), opts)?;
                    }
                }
                if ctx.globals().contains_key("__ready")? {
                    ctx.globals()
                        .get::<_, Function>("__ready")?
                        .call::<_, ()>(())?;
                }
                Ok(Persistent::save(&ctx, api))
            })
            .map_err(|e| format!("initialisation: {e}"))?;
        Ok(Self {
            bridge,
            context,
            deadline,
            wake: None,
            observing: false,
        })
    }

    pub fn run(&mut self, input: Option<(&State, &Value)>) -> Result<Effects, String> {
        self.deadline.set(Instant::now() + BUDGET);
        let text = self
            .context
            .with(|ctx| -> rquickjs::Result<String> {
                let bridge = self.bridge.clone().restore(&ctx)?;
                if let Some((state, event)) = input {
                    bridge
                        .get::<_, Function>("dispatch")?
                        .call::<_, ()>((parse(&ctx, state)?, parse(&ctx, event)?))?;
                }
                ctx.drain_jobs().map_err(|_| rquickjs::Error::Unknown)?;
                bridge.get::<_, Function>("collect")?.call(())
            })
            .map_err(|e| format!("event: {e}"))?;
        if text.len() > super::MAX_RESPONSE {
            return Err("Extension exceeded its output quota".into());
        }
        let effects: Effects = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        self.wake = effects.wake;
        self.observing = effects.observing;
        Ok(effects)
    }
}
