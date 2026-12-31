// This fixed function is the entire read surface in a Servo frame. No guest
// JS, selectors or callbacks are evaluated here. The result is untrusted.
(expected=>{
    if(location.href!==expected || !document.body)return '';
    const nodes=[];
    let budget=145000;
    function visit(node,parent,slot,depth){
        if(depth>40 || node.namespaceURI!=='http://www.w3.org/1999/xhtml' ||
           /^(script|style|template|noscript|iframe|object|embed|input|textarea|select|option|link|meta|base)$/.test(node.localName) ||
           node.isContentEditable || node.hasAttribute('contenteditable'))return;
        const attrs={};
        for(const key of ['class','id','role','aria-label','data-testid','data-test-id','hidden']){
            if(node.hasAttribute(key))attrs[key]=node.getAttribute(key).slice(0,320);
        }
        if(node.style?.display)attrs.style='display:'+node.style.display.slice(0,30);
        const row={parent,slot,tag:node.localName,attrs,text:''};
        if(parent<0)row.htmlClass=document.documentElement.className.slice(0,320);
        if(!node.children.length && node.firstChild?.nodeType===3)
            row.text=node.firstChild.data.slice(0,320);
        budget-=JSON.stringify(row).length;
        if(budget<0)return;
        const index=nodes.push(row)-1;
        for(let i=0;i<node.children.length && nodes.length<1800 && budget>0 && i<4096;i++)
            visit(node.children[i],index,i,depth+1);
    }
    visit(document.body,-1,0,0);
    return JSON.stringify(nodes);
})
