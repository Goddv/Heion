// A popup has a private tree. Its only output is a list of native controls.
// No resource loads, navigation or access to the page's JavaScript globals.
(() => {
    const listeners = new WeakMap();
    function on(type, callback, options) {
        if (!callback) return;
        if (!listeners.has(this)) listeners.set(this, new Map());
        const handlers = listeners.get(this);
        if (!handlers.has(type)) handlers.set(type, new Map());
        handlers.get(type).set(callback, options?.once);
    }
    function off(type, callback) {
        listeners.get(this)?.get(type)?.delete(callback);
    }
    class Event {
        constructor(type, options = {}) {
            this.type = type;
            this.bubbles = !!options.bubbles;
            this.cancelable = !!options.cancelable;
            this.defaultPrevented = false;
        }
        stopPropagation() { this.stopped = true; }
        preventDefault() { if (this.cancelable) this.defaultPrevented = true; }
    }
    function dispatch(event) {
        event.target = this;
        for (let node = this; node; node = node.parentNode) {
            event.currentTarget = node;
            if (node['on' + event.type]?.(event) === false) event.preventDefault();
            const callbacks = listeners.get(node)?.get(event.type);
            if (callbacks) {
                for (const [callback, once] of [...callbacks]) {
                    if (once) off.call(node, event.type, callback);
                    if (typeof callback === 'function') callback.call(node, event);
                    else callback.handleEvent(event);
                }
            }
            if (!event.bubbles || event.stopped) break;
        }
        event.currentTarget = null;
        return !event.defaultPrevented;
    }
    const emit = (node, type, bubbles = true) =>
        dispatch.call(node, new Event(type, { bubbles, cancelable: true }));

    // Compound tag, id, class and attribute selectors, with descendant combinators.
    function matches(node, selector) {
        const parts = selector.trim().replace(/>/g, ' > ').split(/\s+/);
        function simple(element, part) {
            const tokens = part.match(/\*|[.#]?[\w-]+|\[[\w-]+(?:=[^\]]+)?\]|:checked|:disabled/g);
            return tokens?.join('') === part && tokens.every(token => {
                if (token === '*') return true;
                if (token[0] === '#') return element.id === token.slice(1);
                if (token[0] === '.') return element.classList.contains(token.slice(1));
                if (token[0] === ':') return !!element[token.slice(1)];
                if (token[0] === '[') {
                    const [key, value] = token.slice(1, -1).split('=');
                    return value == null ? element.hasAttribute(key) :
                        element.getAttribute(key) === value.replace(/^["']|["']$/g, '');
                }
                return element.localName === token.toLowerCase();
            });
        }
        if (!simple(node, parts.pop())) return false;
        while (parts.length) {
            const part = parts.pop();
            if (part === '>') {
                node = node.parentElement;
                if (!node || !parts.length || !simple(node, parts.pop())) return false;
            } else {
                do { node = node.parentElement; } while (node && !simple(node, part));
                if (!node) return false;
            }
        }
        return true;
    }
    function* descendants(node) {
        for (const child of node.children) {
            yield child;
            yield* descendants(child);
        }
    }

    // The host exposes a bounded tokenizer only while installing the popup
    // realm. Content worlds get no HTML parser or dynamic resource loader.
    const parseFragment = globalThis.__parsePopupFragment;
    function materialize(nodes) {
        const elements = nodes.map(({ tag, attrs, text }) => new Element(tag, attrs, text));
        nodes.forEach(({ parent }, i) => {
            if (parent >= 0) elements[parent].appendChild(elements[i]);
        });
        return elements[0];
    }
    function fragment(value) {
        const text = String(value ?? '');
        if (!text) return [];
        const json = parseFragment && /[<&]/.test(text) && parseFragment(text);
        if (!json) return [document.createTextNode(text)];
        const body = materialize(JSON.parse(json));
        return [...(body.text ? [document.createTextNode(body.text)] : []), ...body.children];
    }
    function escapeHTML(text) {
        return String(text).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
    }
    let next = 0, focusSequence = 0;
    const cssStyle = Object.assign(Object.create(null), {
        setProperty(key, value) { this[key] = String(value); },
        getPropertyValue(key) { return this[key] ?? ''; },
        removeProperty(key) { const result = this[key]; delete this[key]; return result ?? ''; }
    });
    class Element {
        constructor(tag, attrs, text = '') {
            this.index = next++;
            this.localName = tag.toLowerCase();
            this.tagName = tag.toUpperCase();
            this.attrs = Object.assign(Object.create(null), attrs);
            this.children = [];
            this.parentNode = null;
            this.text = text;
            this.style = Object.create(cssStyle);
            this.dataset = Object.create(null);
            for (const [name, value] of Object.entries(this.attrs)) {
                if (name.startsWith('data-')) this.dataset[name.slice(5).replace(/-([a-z])/g, (_, c) => c.toUpperCase())] = value;
            }
            this.setStyle(this.attrs.style ?? '');
        }
        setStyle(text) {
            for (const k of Object.keys(this.style)) {
                if (typeof this.style[k] !== 'function') delete this.style[k];
            }
            for (const entry of String(text).split(';')) {
                const colon = entry.indexOf(':');
                if (colon > 0) this.style[entry.slice(0,colon).trim()] = entry.slice(colon+1).trim();
            }
        }
        get parentElement() { return this.parentNode instanceof Element ? this.parentNode : null; }
        get firstChild() { return this.children[0] ?? null; }
        get lastChild() { return this.children.at(-1) ?? null; }
        get ownerDocument() { return document; }
        get textContent() { return this.text + this.children.map(child => child.textContent).join(''); }
        set textContent(value) {
            for (const child of this.children) child.parentNode = null;
            this.children.length = 0;
            this.text = String(value ?? '');
        }
        get innerText() { return this.textContent; }
        set innerText(value) { this.textContent = value; }
        get innerHTML() {
            if (!parseFragment) return this.textContent;
            return escapeHTML(this.text) + this.children.map(node => node.outerHTML).join('');
        }
        get outerHTML() {
            if (this.localName === '#text') return escapeHTML(this.text);
            const attrs = Object.entries(this.attrs).map(([key,value]) =>
                ' ' + key + '="' + escapeHTML(value).replace(/"/g, '&quot;') + '"').join('');
            const start = '<' + this.localName + attrs + '>';
            return ['br','img','input','hr'].includes(this.localName) ? start :
                start + this.innerHTML + '</' + this.localName + '>';
        }
        set innerHTML(value) {
            if (!parseFragment || !/[<&]/.test(value)) this.textContent = value;
            else this.replaceChildren(...fragment(value));
        }
        insertAdjacentHTML(where, value) {
            const nodes = fragment(value);
            switch (where.toLowerCase()) {
                case 'afterbegin': this.prepend(...nodes); break;
                case 'beforeend': this.append(...nodes); break;
                case 'beforebegin': case 'afterend': {
                    if (!this.parentElement) return;
                    const siblings = this.parentElement.children;
                    const next = where.toLowerCase() === 'afterend' ? siblings[siblings.indexOf(this) + 1] : this;
                    for (const node of nodes) this.parentElement.insertBefore(node, next);
                    break;
                }
                default: throw new Error('Invalid insert position');
            }
        }
        get options() { return this.querySelectorAll('option'); }
        get selectedIndex() {
            const options = this.options;
            const i = options.findIndex(item => item.selected);
            return i < 0 && options.length ? 0 : i;
        }
        set selectedIndex(index) { this.options.forEach((item, i) => item.selected = i === index); }
        get value() {
            if (this.localName === 'select') return this.options[this.selectedIndex]?.value ?? '';
            if (this.localName === 'option') return this.attrs.value ?? this.textContent.trim();
            if (this.localName === 'textarea') return this.attrs.value ?? this.textContent;
            return this.attrs.value ?? '';
        }
        set value(value) {
            if (this.localName === 'select') this.selectedIndex = this.options.findIndex(item => item.value === String(value));
            else this.attrs.value = String(value);
        }
        get valueAsNumber() { return this.value === '' ? NaN : Number(this.value); }
        set valueAsNumber(value) { this.value = value; }
        get classList() {
            const set = new Set(this.className.split(/\s+/).filter(Boolean));
            const save = () => this.className = [...set].join(' ');
            return {
                contains: key => set.has(key),
                add: (...keys) => { keys.forEach(key => set.add(key)); save(); },
                remove: (...keys) => { keys.forEach(key => set.delete(key)); save(); },
                toggle: (key, force = !set.has(key)) => {
                    if (force) set.add(key); else set.delete(key);
                    save();
                    return force;
                }
            };
        }
        hasAttribute(key) { return Object.hasOwn(this.attrs, key); }
        getAttribute(key) { return this.attrs[key] ?? null; }
        setAttribute(key, value) {
            this.attrs[key] = String(value);
            if (key === 'style') this.setStyle(value);
        }
        removeAttribute(key) {
            delete this.attrs[key];
            if (key === 'style') this.setStyle('');
        }
        focus() {
            if (this.disabled || this === document.activeElement) return;
            document.activeElement?.blur();
            document.activeElement = this;
            this._focus = ++focusSequence;
            emit(this, 'focus', false);
        }
        blur() {
            if (this === document.activeElement) {
                this._focus = false;
                document.activeElement = null;
                emit(this, 'blur', false);
            }
        }
        matches(selector) { return selector.split(',').some(s => matches(this, s)); }
        closest(selector) { return this.matches(selector) ? this : this.parentElement?.closest(selector) ?? null; }
        querySelectorAll(selector) { return [...descendants(this)].filter(node => node.matches(selector)); }
        querySelector(selector) { return this.querySelectorAll(selector)[0] ?? null; }
        getElementsByClassName(name) { return this.querySelectorAll('.' + name); }
        getElementsByTagName(tag) { return this.querySelectorAll(tag); }
        appendChild(node) {
            if (!(node instanceof Element) || node === this || [...descendants(node)].includes(this)) throw Error('Invalid child');
            node.remove();
            node.parentNode = this;
            this.children.push(node);
            return node;
        }
        append(...items) {
            for (const item of items) this.appendChild(item instanceof Element ? item : document.createTextNode(item));
        }
        prepend(...items) {
            for (const item of items.reverse()) {
                this.appendChild(item instanceof Element ? item : document.createTextNode(item));
                this.children.unshift(this.children.pop());
            }
        }
        insertBefore(node, before) {
            if (before == null) return this.appendChild(node);
            if (!this.children.includes(before)) throw Error('No such child');
            if (before === node) return node;
            this.appendChild(node);
            this.children.pop();
            this.children.splice(this.children.indexOf(before), 0, node);
            return node;
        }
        replaceChild(node, previous) {
            if (node !== previous) {
                this.insertBefore(node, previous);
                this.removeChild(previous);
            }
            return previous;
        }
        removeChild(node) {
            const index = this.children.indexOf(node);
            if (index < 0) throw Error('No such child');
            this.children.splice(index, 1);
            node.parentNode = null;
            return node;
        }
        remove() { this.parentNode?.removeChild(this); }
        replaceChildren(...items) { this.textContent = ''; this.append(...items); }
        cloneNode(deep) {
            const node = new Element(this.localName, this.attrs, this.text);
            if (deep) for (const child of this.children) node.appendChild(child.cloneNode(true));
            return node;
        }
        click() {
            if (this.disabled) return;
            const toggle = this.type === 'checkbox' || this.type === 'radio';
            const original = this.checked;
            if (toggle) this.checked = this.type === 'radio' || !original;
            if (!emit(this, 'click')) {
                if (toggle) this.checked = original;
                return;
            }
            if (toggle && original !== this.checked) {
                if (this.type === 'radio' && this.name) {
                    for (const other of document.querySelectorAll('input[type=radio]'))
                        if (other !== this && other.name === this.name) other.checked = false;
                }
                emit(this, 'input');
                emit(this, 'change');
            }
            if (this.type === 'submit' || (this.localName === 'button' && !this.type)) {
                const form = this.closest('form');
                if (form) emit(form, 'submit');
            }
        }
    }
    for (const key of ['id', 'className', 'name', 'type', 'title', 'placeholder']) {
        const attr = key === 'className' ? 'class' : key;
        Object.defineProperty(Element.prototype, key, {
            get() {
                const value = this.attrs[attr] ?? '';
                return key === 'type' ? String(value).toLowerCase() : value;
            },
            set(value) { this.setAttribute(attr, value); }
        });
    }
    for (const key of ['checked', 'disabled', 'hidden', 'selected', 'readOnly']) {
        const attr = key.toLowerCase();
        Object.defineProperty(Element.prototype, key, {
            get() { return this.hasAttribute(attr); },
            set(value) { if (value) this.setAttribute(attr, ''); else this.removeAttribute(attr); }
        });
    }
    const events = { addEventListener: on, removeEventListener: off, dispatchEvent: dispatch };
    Object.assign(Element.prototype, events);
    const document = Object.assign(new Element('#document'), {
        parentNode: globalThis,
        readyState: 'loading',
        createElement: tag => new Element(tag),
        createTextNode: text => new Element('#text', {}, String(text)),
        getElementById: id => [...descendants(document)].find(node => node.id === id) ?? null
    });

    const clean = text => String(text).replace(/\s+/g, ' ').trim().slice(0, 1024);
    let interactive = new Map();
    let sheets = [];
    let styles, parsedSheets;
    function refreshStyles() {
        if (!globalThis.__popupStyles) return;
        const extra = document.querySelectorAll('style').map(n => n.textContent);
        const sources = [...sheets, ...extra];
        if (parsedSheets?.length === sources.length && sources.every((s,i) => s === parsedSheets[i])) return;
        if (!sources.some(Boolean) && ![...descendants(document)].some(n => Object.keys(n.style).length)) return;
        parsedSheets = sources;
        styles = globalThis.__popupStyles(sources);
    }
    function controls() {
        refreshStyles();
        const view = [];
        interactive = new Map();
        const labels = new Map(document.querySelectorAll('label[for]').map(n => [n.attrs.for, clean(n.textContent)]));
        function visit(node, disabled, parent, inherited) {
            const { localName: tag, type, attrs, index } = node;
            const css = styles?.cascade(node, inherited) ?? node.style;
            if (node.hidden || css.display === 'none' || css.visibility === 'hidden' ||
                ['script', 'style', 'template', 'noscript'].includes(tag) || ['hidden', 'password', 'file'].includes(type) || view.length >= 96) return;
            disabled ||= node.disabled;
            const label = clean(attrs['aria-label'] || labels.get(node.id) || node.closest('label')?.text || node.title || '');
            const style = styles?.layout(css, node);
            const add = (kind, fields) => {
                const control = { index, kind, disabled, label, ...fields };
                if (style) Object.assign(control, { style, parent });
                if (node._focus) {
                    control.focus = node._focus;
                    node._focus = false;
                }
                view.push(control);
                if (!control.disabled) interactive.set(index, node);
            };
            const clickable = ['a', 'div', 'span', 'li'].includes(tag) && !node.children.length &&
                (typeof node.onclick === 'function' || listeners.get(node)?.get('click')?.size);
            if (clickable || tag === 'button' || attrs.role === 'button' || (tag === 'input' && ['button', 'submit', 'reset'].includes(type))) {
                add('button', { label: clean(node.textContent) || clean(node.value) || label || clean(node.id || type) });
            } else if (tag === 'select') {
                add('select', { value: node.value, options: node.options.slice(0, 64).map(item =>
                    ({ label: clean(item.textContent), value: item.value, disabled: item.disabled })) });
            } else if (tag === 'input' && ['checkbox', 'radio'].includes(type)) {
                add(type, { checked: node.checked });
            } else if (tag === 'input' && type === 'range') {
                add('range', { min: Number(attrs.min ?? 0), max: Number(attrs.max ?? 100),
                               step: Number(attrs.step ?? 1), value: node.value });
            } else if (tag === 'input' || tag === 'textarea') {
                add(tag, { disabled: disabled || node.readOnly, value: node.value.slice(0, 4096), hint: clean(node.placeholder) });
            } else if (['', 'true', 'plaintext-only'].includes(attrs.contenteditable)) {
                add('input', { value: node.textContent.slice(0, 4096) });
            } else if (tag === 'hr') {
                add('divider');
            } else {
                const heading = /^h[1-6]$/.test(tag);
                const text = clean(heading ? node.textContent : node.text);
                const skipLabel = tag === 'label' && (attrs.for || node.querySelector('input,textarea,select'));
                if (style && !heading && (node === document.body || node.children.length)) {
                    add('box', {label:''});
                    parent = index;
                    if (text && !skipLabel && view.length < 96) {
                        view.push({ index: index + 0x40000000, kind:'text', label:text, parent,
                            style:{ color:style.color, size:style.size, bold:style.bold, align:style.align } });
                    }
                } else if (text && !skipLabel || style && style.minimum) {
                    add(heading ? 'heading' : 'text', { label: text });
                }
                if (!heading) for (const child of node.children) visit(child, disabled, parent, css);
            }
        }
        visit(document.body, false);
        return view;
    }
    Object.assign(globalThis, events, {
        document, window: globalThis, Event, Element, HTMLElement: Element,
        getComputedStyle(node) {
            refreshStyles();
            if (!styles) return node.style;
            const chain = [];
            for (let n=node; n && n !== document; n=n.parentElement) chain.unshift(n);
            const css = chain.reduce((parent,n) => styles.cascade(n,parent), null);
            const result = Object.assign(Object.create(null), css);
            for (const key of Object.keys(css))
                result[key.replace(/-([a-z])/g, (_,c) => c.toUpperCase())] = css[key];
            result.getPropertyValue = key => css[key] ?? '';
            return result;
        },
        __mount(nodes) {
            next = 0;
            sheets = nodes[0]?.sheets ?? [];
            styles = parsedSheets = undefined;
            document.body = materialize(nodes);
            document.documentElement = new Element('html');
            document.head = new Element('head');
            document.documentElement.append(document.head, document.body);
            document.replaceChildren(document.documentElement);
        },
        __ready() {
            document.readyState = 'interactive';
            emit(document, 'DOMContentLoaded');
            if (parseFragment && !document.activeElement) document.querySelector('[autofocus]')?.focus();
            document.readyState = 'complete';
            emit(globalThis, 'load', false);
        },
        __controls: controls,
        __event(index, kind, value) {
            const node = interactive.get(index);
            if (!node || node.disabled) return;
            if (kind === 'click') return node.click();
            if (kind === 'enter') {
                const key = type => Object.assign(new Event(type, { bubbles: true, cancelable: true }),
                    { key: 'Enter', code: 'Enter', keyCode: 13 });
                const form = node.closest('form');
                if (dispatch.call(node, key('keydown')) && form) {
                    const button = form.querySelectorAll('button,input').find(item =>
                        item.type === 'submit' || (item.localName === 'button' && !item.type));
                    if (button) button.click();
                    else emit(form, 'submit');
                }
                dispatch.call(node, key('keyup'));
                return;
            }
            if (kind === 'input' || kind === 'change') {
                if (node.hasAttribute('contenteditable')) node.textContent = value;
                else node.value = value;
            }
            if (kind === 'focus') {
                if (document.activeElement === node) return;
                document.activeElement = node;
            }
            if (kind === 'blur' && document.activeElement === node) document.activeElement = null;
            if (kind === 'change' && node.localName === 'select') emit(node, 'input');
            emit(node, kind, kind !== 'blur' && kind !== 'focus');
        }
    });
})();
