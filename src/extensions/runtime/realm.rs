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

use super::{Bundle, State};

#[derive(Deserialize)]
pub(super) struct Effects {
    pub state: Option<State>,
    pub close: bool,
    pub outgoing: Vec<Value>,
    pub controls: Option<Vec<Value>>,
    pub wake: Option<u64>,
}

pub(super) struct Realm {
    // Drop persistent handles before the context they belong to.
    bridge: Persistent<Object<'static>>,
    context: Context,
    deadline: Rc<Cell<Instant>>,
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
        let mut imports = serde_json::Map::new();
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
                    imports.insert(local.to_owned(), Value::String(text.clone()));
                }
            }
        }
        rt.set_loader(resolver, loader);
        let context = Context::full(&rt).map_err(|e| e.to_string())?;
        let (scripts, document) = if background {
            (&program.background, &program.background_document)
        } else {
            (&program.popup, &program.document)
        };
        let manifest: Value =
            serde_json::from_str(&bundle.files["manifest.json"]).map_err(|e| e.to_string())?;
        let config = json!({
            "manifest": manifest, "id":bundle.id, "state":state,
            "worker":background, "storage":program.storage, "alarms":program.alarms,
            "imports":(background && !program.module).then_some(imports), "session":session
        });
        let bridge = context
            .with(|ctx| -> rquickjs::Result<_> {
                let init: Function = ctx.eval(include_str!("api.js"))?;
                let api: Object = init.call((parse(&ctx, &config)?,))?;
                if let Some(tree) = document {
                    ctx.eval::<(), _>(include_str!("dom.js"))?;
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
                        program.popup_modules.contains(path)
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
        Ok(effects)
    }
}
