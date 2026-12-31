// Popup CSS is data. Resolve only declarations that the native renderer
// understands. There is no URL resolver, import hook or expression evaluator.
globalThis.__popupStyles = sheets => {
    const rules = [];
    const named = {
        black: '#000000', white: '#ffffff', red: '#ff0000', blue: '#0000ff',
        gray: '#808080', grey: '#808080', green: '#008000', orange: '#ffa500',
        yellow: '#ffff00', purple: '#800080', navy: '#000080', silver: '#c0c0c0'
    };
    function color(value) {
        if (!value) return;
        const text = value.toLowerCase();
        if (Object.hasOwn(named, text)) return named[text];
        if (/^#(?:[0-9a-f]{3,4}|[0-9a-f]{6}|[0-9a-f]{8})$/.test(text)) return text;
        const rgb = text.match(/^rgba?\(([^)]*)\)$/);
        if (!rgb) return;
        const channels = rgb[1].trim().split(/[\s,/]+/);
        if (channels.length < 3 || channels.length > 4 ||
            !channels.every(s => /^\d*\.?\d+%?$/.test(s))) return;
        return '#' + channels.map((s, i) => {
            const scale = s.endsWith('%') ? 2.55 : i === 3 ? 255 : 1;
            return Math.min(255, Math.round(parseFloat(s) * scale)).toString(16).padStart(2, '0');
        }).join('');
    }
    function declarations(text) {
        const result = Object.create(null);
        for (const pair of text.split(';')) {
            const i = pair.indexOf(':');
            if (i <= 0) continue;
            const key = pair.slice(0, i).trim().toLowerCase();
            const value = pair.slice(i+1).trim().replace(/\s*!important\s*$/i, '');
            if (key.length <= 64 && value.length <= 256) result[key] = value;
        }
        return result;
    }
    for (const sheet of sheets) {
        const source = sheet.replace(/\/\*[^]*?\*\//g, '');
        for (const [, selectors, body] of source.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
            const attrs = declarations(body);
            for (const raw of selectors.split(',')) {
                const selector = raw.trim();
                if (selector.length > 128 || selector.includes('@') || rules.length >= 256) continue;
                const count = re => (selector.match(re) || []).length;
                const priority = count(/#/g) * 100 + count(/[.:\[]/g) * 10 + count(/(?:^|\s)[a-z]/gi);
                const state = selector.endsWith(':hover') ? 'hover' : selector.endsWith(':active') ? 'active' : null;
                rules.push({ selector: state ? selector.slice(0, -state.length-1) : selector, attrs, priority, state });
            }
        }
    }
    rules.sort((a,b) => a.priority - b.priority);
    function cascade(node, parent) {
        const css = Object.create(null);
        if (parent) for (const key of Object.keys(parent)) {
            if (key.startsWith('--') || ['color','font-size','font-weight','text-align','text-transform'].includes(key))
                css[key] = parent[key];
        }
        if (/^h[1-6]$/.test(node.localName)) {
            css['font-size'] = '18px';
            css['font-weight'] = 'bold';
        }
        for (const {selector, attrs, state} of rules) {
            if (!(selector === ':root' ? node === document.body : node.matches(selector))) continue;
            if (state) css[state] = attrs['background-color'] || attrs.background;
            else Object.assign(css, attrs);
        }
        for (const [key, value] of Object.entries(node.style)) {
            if (typeof value === "function") continue;
            const property = key.replace(/[A-Z]/g, c => '-' + c.toLowerCase());
            css[property] = String(value).trim();
        }
        for (const name of Object.keys(css)) if (css[name]?.startsWith('var(')) {
            css[name] = css[name].replace(/var\((--[\w-]+)(?:,\s*([^)]*))?\)/g,
                (_, key, fallback) => css[key] || fallback || '');
        }
        const inherited = parseFloat(parent?.['font-size']) || 14;
        css['font-size'] = (pixels(css['font-size'], inherited) || inherited) + 'px';
        return css;
    }
    function pixels(value, em) {
        if (!value || !/^\d*\.?\d+(px|rem|em|pt)?$/.test(value)) return;
        const n = parseFloat(value);
        return Math.min(1024, value.endsWith('rem') ? n*16 : value.endsWith('em') ? n*em : n);
    }
    function layout(css, node) {
        const size = parseFloat(css['font-size']);
        const px = s => pixels(s, size);
        const box = prop => {
            const [t, r=t, b=t, l=r] = (css[prop] || '').split(/\s+/);
            const values = ['top','right','bottom','left'].map((side,i) => px(css[prop+'-'+side] ?? [t,r,b,l][i]) || 0);
            if (css[prop] || values.some(Boolean)) return values;
        };
        const border = (css.border || '').split(/\s+/);
        const columns = css['grid-template-columns'] || '';
        const repeat = columns.match(/^repeat\(\s*(\d+)\s*,/);
        const row = css.display?.includes('flex') ? !css['flex-direction']?.startsWith('column') :
            node.children.length > 0 && node.children.every(c => c.localName === 'button');
        const align = css['text-align'];
        const result = {
            color: color(css.color), fill: color(css['background-color'] || css.background),
            hover: color(css.hover), active: color(css.active),
            size, bold: css['font-weight'] === 'bold' || +css['font-weight'] >= 600,
            align, row, wrap: css['flex-wrap'] === 'wrap',
            items: css['align-items'], justify: css['justify-content'] || (row ? align : undefined),
            gap: px(css.gap), grow: parseFloat(css['flex-grow'] || css.flex) || undefined,
            width: px(css.width), full: css.width === '100%', height: px(css.height),
            minimum: px(css['min-height']), padding: box('padding'), margin: box('margin'),
            radius: css['border-radius'] === '50%' ? 512 : px(css['border-radius']),
            border: px(css['border-width'] || border[0]),
            line: color(css['border-color'] || border.at(-1))
        };
        if (css.display?.includes('grid')) {
            result.columns = Math.min(8, repeat ? +repeat[1] : columns.split(/\s+/).length);
        }
        return result;
    }
    return {cascade, layout};
};
