// Only browser-validated indices, scalar values and presentation operations.
// Check identity again in the selected document immediately before mutation.
((expected,patch)=>{
    if(location.href!==expected || !document.body)return;
    const resolved=patch.map(({path,id,tag})=>{
        let el=tag==='html'?document.documentElement:document.body;
        for(const index of path)el=el?.children[index];
        if(!el || el.namespaceURI!=='http://www.w3.org/1999/xhtml' ||
            el.localName!==tag || el.id!==id || el.isContentEditable ||
            el.closest('[contenteditable]'))return null;
        return el;
    });
    patch.forEach(({key,value},i)=>{
        const el=resolved[i];
        if(!el)return;
        switch(key){
            case '$remove': if(el!==document.body && el!==document.documentElement)el.remove(); break;
            case '$hidden': el.hidden=value==='1'; break;
            case '$text': if(!el.children.length)el.textContent=value; break;
            case '$class': el.className=value; break;
            default: el.style.setProperty(key,value);
        }
    });
})
