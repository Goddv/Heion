// Runs in a fresh QuickJS realm. The mirror has no links to Servo, the page's
// JavaScript global, form values, or any of the browser's native objects.
((nodes, location, main) => {
    location.toString=()=>location.href;
    document.URL=document.documentURI=location.href;
    document.location=globalThis.location=Object.freeze(location);
    globalThis.top=globalThis.parent=main?globalThis:null;
    globalThis.Node=Element;
    globalThis.requestAnimationFrame=callback=>setTimeout(()=>callback(Date.now()),16);
    globalThis.cancelAnimationFrame=clearTimeout;
    const observers=new Set();
    globalThis.MutationObserver=class {
        constructor(callback) { this.callback=callback; }
        observe(target,options) { this.target=target;this.options=options;observers.add(this); }
        disconnect() { observers.delete(this); }
        takeRecords() { return []; }
    };
    function properties(node) {
        const values=Object.create(null);
        if(!node.parentNode) { values['$remove']='1';return values; }
        values['$class']=node.className;
        values['$hidden']=node.hidden?'1':'0';
        if(!node.children.length)values['$text']=node.text;
        if(typeof node.style==='string') {
            for(const pair of node.style.split(';')){
                const i=pair.indexOf(':');
                if(i>0)values[pair.slice(0,i).trim()]=pair.slice(i+1).trim();
            }
        } else {
            for(const k of Object.keys(node.style))
                values[k.replace(/[A-Z]/g,c=>'-'+c.toLowerCase())]=String(node.style[k]);
        }
        return values;
    }
    let previous, elements;
    function mount(tree) {
        __mount(tree);
        document.documentElement.className=tree[0].htmlClass||'';
        elements=[document.documentElement,document.body,...document.body.querySelectorAll('*')];
        previous=elements.map(properties);
    }
    mount(nodes);
    globalThis.__refresh=tree=>{
        mount(tree);
        for(const obs of [...observers]){
            const target=obs.target===document?document:
                obs.target?.id?document.getElementById(obs.target.id):document.body;
            if(target)obs.callback([{type:'childList',target,addedNodes:target.children,removedNodes:[]}],obs);
        }
    };
    globalThis.__collectPage=timed=>{
        const edits=[];
        for(let i=0;i<elements.length;i++){
            const element=elements[i], before=previous[i], next=properties(element);
            for(const key of new Set([...Object.keys(before),...Object.keys(next)])){
                if(next[key]===before[key] || edits.length>=256)continue;
                edits.push({index:i===0?-1:element.index,key,value:next[key]??''});
            }
            previous[i]=next;
        }
        return {edits, observing:timed || observers.size>0};
    };
})
