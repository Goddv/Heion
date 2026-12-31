// Tab metadata is already filtered by the browser. The guest cannot grant
// itself an active tab by constructing a query, click, or permission request.
(({api,config,signal,later,clone,makePort,send,connect})=>{
    const {manifest,language,catalog,id,content}=config;
    const permissions=(manifest.permissions||[]).filter(p=>!p.includes('://'));
    const origins=[...(manifest.host_permissions||[]),...(manifest.permissions||[]).filter(p=>p.includes('://'))];
    api.i18n={
        getUILanguage:()=>language,
        getAcceptLanguages:cb=>later([...new Set([language,language.split('-')[0]])],cb),
        getMessage(key, substitutions=[]) {
            key=String(key).toLowerCase();
            if(key==='@@extension_id')return id;
            if(key==='@@ui_locale')return language.replace('-','_');
            if(key==='@@bidi_dir')return /^(ar|he|fa|ur)\b/i.test(language)?'rtl':'ltr';
            const row=catalog?.[key];
            if(typeof row?.message!=='string')return '';
            const values=[].concat(substitutions);
            const placeholders=Object.create(null);
            for(const [k,v] of Object.entries(row.placeholders||{}))placeholders[k.toLowerCase()]=String(v.content||'');
            return row.message.replace(/\$([a-z_][\w]*)\$/gi,(_,k)=>placeholders[k.toLowerCase()]??'')
                .replace(/\$(\$|[1-9])/g,(_,n)=>n==='$'?'$':String(values[n-1]??''));
        }
    };
    api.runtime.getPlatformInfo=cb=>later(config.platform,cb);
    if(content)return;
    api.permissions={
        contains:(spec,cb)=>later((spec.permissions||[]).every(p=>permissions.includes(p)) &&
            (spec.origins||[]).every(p=>origins.includes(p)),cb),
        getAll:cb=>later({permissions,origins},cb)
    };
    if(!permissions.includes('tabs')&&!permissions.includes('activeTab'))return;
    let snapshot=config.tabs;
    function rejected(cb) {
        if(typeof cb!=='function')return Promise.reject(new Error('Tab unavailable'));
        queueMicrotask(()=>{
            api.runtime.lastError={message:'Tab unavailable'};
            try {cb();} finally {delete api.runtime.lastError;}
        });
    }
    function matches(tab,q) {
        return Object.keys(q).every(key=>{
            const value=q[key];
            if(value===undefined)return true;
            if(key==='windowId' && value===-2)return true;
            if(key==='lastFocusedWindow'||key==='currentWindow')return value===true;
            if(key==='muted')return tab.mutedInfo.muted===value;
            if(key==='url'||key==='title')return [].concat(value).some(pattern=>{
                if(pattern==='<all_urls>' && key==='url')return true;
                const parts=String(pattern).split('*');
                let text=tab[key];
                if(!text.startsWith(parts[0]))return false;
                if(parts.length===1)return text===parts[0];
                text=text.slice(parts.shift().length);
                const end=parts.pop();
                for(const part of parts){
                    const i=text.indexOf(part);
                    if(i<0)return false;
                    text=text.slice(i+part.length);
                }
                return text.endsWith(end);
            });
            return Object.hasOwn(tab,key)&&tab[key]===value;
        });
    }
    const tabs=api.tabs={
        TAB_ID_NONE:-1,
        query:(query,cb)=>later(snapshot.filter(t=>matches(t,query||{})),cb),
        get(id,cb){const t=snapshot.find(t=>t.id===id);return t?later(t,cb):rejected(cb);},
        getCurrent:cb=>later(undefined,cb),
        sendMessage(id,value,options,cb){
            if(typeof options==='function')cb=options;
            if(!snapshot.some(t=>t.id===id))return rejected(cb);
            return send({value,tab:id,frame:options?.frameId??0},cb);
        },
        connect(id,options={}){
            if(!snapshot.some(t=>t.id===id))throw Error('Tab unavailable');
            return connect(options,{tab:id,frame:options.frameId??0});
        },
        onActivated:signal(),onUpdated:signal(),onRemoved:signal(),onCreated:signal()
    };
    // Only the foreground top document may be requested. The browser
    // independently checks the user's grant immediately before each call.
    if(permissions.includes('activeTab')) {
        function inject(tab,files,func,args,cb) {
            if(!snapshot.some(t=>t.active && t.id===tab))return rejected(cb);
            if(files && (!Array.isArray(files)||files.length===0||files.length>16||
               !files.every(n=>typeof n==='string' && n.length<=240)))return rejected(cb);
            if(Boolean(files)===Boolean(func))return rejected(cb);
            if(func && typeof func!=='function')return rejected(cb);
            return send({kind:'inject',tab,files,fn:func?Function.prototype.toString.call(func):undefined,args},cb);
        }
        if(manifest.manifest_version===3 && permissions.includes('scripting')){
            api.scripting={executeScript(spec,cb) {
                if(!spec?.target || spec.target.allFrames || spec.target.documentIds ||
                    (spec.target.frameIds && (spec.target.frameIds.length!==1 || spec.target.frameIds[0]!==0)) ||
                    (spec.world && spec.world!=='ISOLATED'))return rejected(cb);
                return inject(spec.target.tabId,spec.files,spec.func,spec.args??[],cb);
            }};
        }else if(manifest.manifest_version===2){
            tabs.executeScript=(tab,options,cb)=>{
                if(typeof tab==='object'){cb=options;options=tab;tab=snapshot.find(t=>t.active)?.id;}
                if(!options?.file || options.code || options.allFrames || options.frameId)return rejected(cb);
                return inject(tab,[options.file],undefined,[],cb);
            };
        }
    }
    const current=(options,cb)=>later({id:1,type:'normal',incognito:false,
        ...(options?.populate?{tabs:snapshot}:{})},cb??options);
    api.windows={WINDOW_ID_CURRENT:-2,WINDOW_ID_NONE:-1,getCurrent:current,getLastFocused:current};
    return {
        active:()=>clone(snapshot.find(t=>t.active)),
        update(next){
            const old=new Map(snapshot.map(t=>[t.id,t]));
            snapshot=next;
            for(const t of snapshot){
                const previous=old.get(t.id);
                old.delete(t.id);
                if(!previous)tabs.onCreated.emit(clone(t));
                else{
                    const changed=Object.fromEntries(Object.entries(t).filter(([k,v])=>JSON.stringify(v)!==JSON.stringify(previous[k])));
                    if(Object.keys(changed).length)tabs.onUpdated.emit(t.id,clone(changed),clone(t));
                }
                if(t.active && !previous?.active)tabs.onActivated.emit({tabId:t.id,windowId:1});
            }
            for(const id of old.keys())tabs.onRemoved.emit(id,{windowId:1,isWindowClosing:false});
        }
    };
})
