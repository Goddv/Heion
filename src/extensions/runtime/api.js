// Installed once in each QuickJS realm. The only exchange with the host is
// bounded JSON. No native file, page, network or process APIs are installed.
(config => {
    const {manifest, id, worker, imports} = config;
    const clone = value => value === undefined ? undefined : JSON.parse(JSON.stringify(value));
    const own = (o,k) => Object.prototype.hasOwnProperty.call(o,k);
    const later = (value, callback) => {
        const promise = Promise.resolve(clone(value));
        if (typeof callback !== 'function') return promise;
        promise.then(callback);
    };
    function signal() {
        const listeners = new Set();
        return {
            addListener(fn) { if (typeof fn === 'function') listeners.add(fn); },
            removeListener(fn) { listeners.delete(fn); },
            hasListener(fn) { return listeners.has(fn); },
            hasListeners() { return listeners.size !== 0; },
            // Private to this realm. Dispatch on a snapshot so a listener can unsubscribe.
            emit(...args) { for (const fn of [...listeners]) fn(...args); },
            listeners
        };
    }

    let state = config.state;
    let dirty = false, close = false;
    if (!worker) globalThis.close = () => { close = true; };
    const outgoing = [];
    function post(event) {
        if (outgoing.length >= 64) throw new RangeError('Too many messages');
        const copy = JSON.stringify(event);
        if (copy.length > 65536) throw new RangeError('Message is too large');
        outgoing.push(JSON.parse(copy));
    }
    const storage = {onChanged: signal()};
    function area(name) {
        const onChanged = signal();
        function update(values, remove = []) {
            const previous = state[name];
            const next = Object.assign(Object.create(null),previous);
            for (const k of remove) delete next[k];
            Object.assign(next, clone(values));
            if (JSON.stringify(next).length > 65536) throw new RangeError('Storage quota reached');
            const changes = Object.create(null);
            for (const key of new Set([...Object.keys(values), ...remove])) {
                const oldValue = previous[key], newValue = next[key];
                if (JSON.stringify(oldValue) !== JSON.stringify(newValue))
                    changes[key] = {oldValue, newValue};
            }
            if (!Object.keys(changes).length) return;
            state[name] = next;
            dirty = true;
            post({kind:'changes', name, changes});
            queueMicrotask(() => {
                onChanged.emit(clone(changes));
                storage.onChanged.emit(clone(changes), name);
            });
        }
        return {
            onChanged,
            get(keys, cb) {
                if (typeof keys === 'function') { cb = keys; keys = null; }
                const source = state[name];
                if (keys == null) return later(source,cb);
                const result = Object.create(null);
                const list = typeof keys === 'string' ? [keys] : Array.isArray(keys) ? keys : Object.keys(keys);
                for (const k of list) {
                    if (own(source,k)) result[k] = source[k];
                    else if (!Array.isArray(keys) && typeof keys === 'object') result[k] = keys[k];
                }
                return later(result,cb);
            },
            getKeys(cb) { return later(Object.keys(state[name]),cb); },
            set(values,cb) { update(values); return later(undefined,cb); },
            remove(keys,cb) { update({},[].concat(keys)); return later(undefined,cb); },
            clear(cb) { update({},Object.keys(state[name])); return later(undefined,cb); }
        };
    }
    if (config.storage) for (const name of ['local','sync','session']) storage[name] = area(name);

    const messages = new Map();
    let serial = config.session * 1000000;
    const runtime = {
        id, onInstalled: signal(), onStartup: signal(), onMessage: signal(), onSuspend: signal(),
        getManifest: () => clone(manifest),
        getURL: path => 'chrome-extension://' + id + '/' + String(path).replace(/^\/+/, ''),
        sendMessage(value, options, cb) {
            if (typeof options === 'function') cb = options;
            if (messages.size >= 64) throw new RangeError('Too many pending messages');
            const seq = ++serial;
            post({kind:'message',seq,value});
            const promise = new Promise((resolve,reject) => messages.set(seq,{resolve,reject}));
            if (!cb) return promise;
            promise.then(cb, error => {
                runtime.lastError = {message: String(error)};
                try { cb(); } finally { delete runtime.lastError; }
            });
        }
    };
    function receive(event) {
        let answered = false, pending = false;
        const reply = (value, error) => {
            if (!answered) post({kind:'reply',seq:event.seq,value,error});
            answered = true;
        };
        for (const handler of [...runtime.onMessage.listeners]) {
            const result = handler(clone(event.value),{id},value => reply(value));
            if (result === true) pending = true;
            if (result && typeof result.then === 'function') {
                pending = true;
                result.then(value => reply(value), err => reply(undefined,String(err)));
            }
        }
        if (!pending && !answered) reply(undefined, 'No listener answered this message');
    }

    // Port IDs include the popup generation. A delayed worker reply can
    // never attach to a port from a subsequent popup.
    const ports = new Map();
    function makePort(seq, name) {
        if (ports.size >= 32) throw new RangeError('Too many connections');
        const port = {
            name, sender:{id}, onDisconnect:signal(), onMessage:signal(),
            postMessage(value) {
                if (!ports.has(seq)) throw new Error('Port is closed');
                post({kind:'port',seq,value});
            },
            disconnect() {
                if (ports.delete(seq)) post({kind:'disconnect',seq});
            }
        };
        ports.set(seq,port);
        return port;
    }
    function disconnect(seq) {
        const port = ports.get(seq);
        if (ports.delete(seq)) port.onDisconnect.emit(port);
    }
    runtime.onConnect = signal();
    runtime.connect = (options = {}) => {
        if (typeof options !== 'object') throw new TypeError('External connections are unavailable');
        const name = String(options.name ?? '');
        const seq = ++serial;
        post({kind:'connect',name,seq});
        return makePort(seq,name);
    };
    const action = {
        onClicked: signal(),
        setBadgeText({text},cb) { state.badge = String(text ?? '').slice(0,12); dirty=true; return later(undefined,cb); },
        getBadgeText(options,cb) { return later(state.badge,cb ?? options); },
        setBadgeBackgroundColor({color},cb) { state.color = clone(color); dirty=true; return later(undefined,cb); },
        getBadgeBackgroundColor(options,cb) { return later(state.color,cb ?? options); },
        setTitle({title},cb) { state.title = String(title).slice(0,100); dirty=true; return later(undefined,cb); },
        getTitle(options,cb) { return later(state.title,cb ?? options); }
    };
    const alarms = {
        onAlarm: signal(),
        create(name, info) {
            if (typeof name !== 'string') { info = name; name = ''; }
            if (name.length > 128 || state.alarms.length >= 32) throw new RangeError('Alarm limit');
            const when = info.when ?? Date.now() + 60000 * (info.delayInMinutes ?? info.periodInMinutes);
            if (!Number.isFinite(when)) throw new TypeError('Invalid alarm time');
            const item = {name, scheduledTime:Math.ceil(Math.max(Date.now() + 100,when))};
            if (Number.isFinite(info.periodInMinutes)) item.periodInMinutes = Math.max(0.5,info.periodInMinutes);
            state.alarms = state.alarms.filter(a => a.name !== name).concat(item);
            dirty = true;
            return Promise.resolve();
        },
        get(name,cb) { return later(state.alarms.find(a => a.name === (typeof name === 'string' ? name : '')),cb ?? name); },
        getAll(cb) { return later(state.alarms,cb); },
        clear(name,cb) {
            const before = state.alarms.length;
            state.alarms = state.alarms.filter(a => a.name !== (typeof name === 'string' ? name : ''));
            dirty = true;
            return later(before !== state.alarms.length,cb ?? name);
        },
        clearAll(cb) { const had = state.alarms.length > 0; state.alarms = []; dirty=true; return later(had,cb); }
    };
    const api = {runtime, action, browserAction:action};
    if (config.storage) api.storage = storage;
    if (config.alarms) api.alarms = alarms;
    const timers = new Map();
    function timer(fn, ms, repeat, args) {
        if (typeof fn !== 'function' || timers.size >= 64) throw new TypeError('Invalid timer');
        const delay = Math.min(2147483647,Math.max(worker ? 100 : 16,Math.ceil(Number(ms)||0)));
        timers.set(++serial,{fn,args,due:Date.now()+delay,period:repeat ? delay : 0});
        return serial;
    }
    const noop = () => {};
    Object.assign(globalThis,{
        self:globalThis, browser:api, chrome:api,
        console:{log:noop,debug:noop,info:noop,warn:noop,error:noop,table:noop},
        setTimeout:(fn,ms,...args) => timer(fn,ms,false,args),
        setInterval:(fn,ms,...args) => timer(fn,ms,true,args),
        clearTimeout:key => timers.delete(key), clearInterval:key => timers.delete(key)
    });
    if (!worker || !manifest.background?.service_worker) {
        globalThis.localStorage = {
            get length() { return Object.keys(state.web).length; },
            key(i) { return Object.keys(state.web)[i] ?? null; },
            getItem(k) { return own(state.web,k) ? state.web[k] : null; },
            setItem(k,v) {
                const next = {...state.web,[String(k)]:String(v)};
                if (JSON.stringify(next).length > 65536) throw new RangeError('Storage quota reached');
                state.web = next; dirty=true;
            },
            removeItem(k) { delete state.web[k]; dirty=true; },
            clear() { state.web = {}; dirty=true; }
        };
    }
    if (imports) {
        const run = globalThis.eval;
        globalThis.importScripts = (...paths) => {
            for (const raw of paths) {
                const path = String(raw).replace(/^\.\//,'');
                if (!own(imports,path)) throw new Error('Unpackaged import');
                run(imports[path]);
            }
        };
    }
    const events = new Map();
    if (worker) {
        globalThis.addEventListener = (name,fn) => {
            if (!events.has(name)) events.set(name,signal());
            events.get(name).addListener(fn);
        };
        globalThis.removeEventListener = (name,fn) => events.get(name)?.removeListener(fn);
    }
    // Always transfer values as JSON, including between realms of this extension.
    return {
        dispatch(snapshot, event) {
            state = snapshot;
            switch (event.kind) {
                case 'install':
                    events.get('install')?.emit({waitUntil:noop});
                    runtime.onInstalled.emit({reason:'install'});
                    events.get('activate')?.emit({waitUntil:noop});
                    break;
                case 'startup': runtime.onStartup.emit(); break;
                case 'suspend': runtime.onSuspend.emit(); break;
                case 'click': action.onClicked.emit({}); break;
                case 'changes':
                    if (config.storage) {
                        storage[event.name].onChanged.emit(clone(event.changes));
                        storage.onChanged.emit(event.changes,event.name);
                    }
                    break;
                case 'connect':
                    if (runtime.onConnect.hasListeners()) runtime.onConnect.emit(makePort(event.seq,event.name));
                    else post({kind:'disconnect',seq:event.seq});
                    break;
                case 'port': {
                    const port = ports.get(event.seq);
                    port?.onMessage.emit(event.value,port);
                    break;
                }
                case 'disconnect': disconnect(event.seq); break;
                case 'unload':
                    for (const seq of [...ports.keys()]) disconnect(seq);
                    for (const pending of messages.values()) pending.reject(new Error('Popup closed'));
                    messages.clear();
                    break;
                case 'message': receive(event); break;
                case 'reply': {
                    const handler = messages.get(event.seq);
                    messages.delete(event.seq);
                    if (event.error) handler?.reject(new Error(event.error));
                    else handler?.resolve(event.value);
                    break;
                }
                case 'input': __event(event.index,event.type,event.value); break;
                case 'tick':
                    for (const [k,t] of [...timers]) {
                        if (t.due > Date.now() || !timers.has(k)) continue;
                        if (t.period) t.due = Date.now()+t.period;
                        else timers.delete(k);
                        t.fn(...t.args);
                    }
                    break;
                case 'alarm':
                    if (config.alarms) alarms.onAlarm.emit(event.alarm);
                    break;
            }
        },
        collect() {
            const output = {
                state:dirty ? state : null,
                outgoing:outgoing.splice(0),
                wake:timers.size ? Math.min(...[...timers.values()].map(t => t.due)) : null,
                close, controls:worker ? null : __controls()
            };
            const text = JSON.stringify(output);
            dirty = false;
            return text;
        }
    };
})
