// Loaded only while authoring. The native command transaction remains the sole writer.
const hex=colors=>'#'+colors.slice(0,3).map(c=>c.toString(16).padStart(2,'0')).join('')
const rgb=field=>field.value.slice(1).match(/../g).map(x=>parseInt(x,16))
const enumerate=(field,items)=>field.replaceChildren(...items.map(([name,value])=>new Option(name,value)))
export function studio({host,stage,field,engine,apply,safe,fill,active,notify,refresh,saveKey,replace,select,marked}){
  const editor=field('properties')
  editor.insertAdjacentHTML('beforeend','<details id="navigation"><summary>Patrol route</summary>'+
    '<label>Terrain group<select id="routeGrid"></select></label>'+
    '<label>Start tile<select id="routeStart"></select></label>'+
    '<label>Destination<select id="routeEnd"></select></label>'+
    '<div class="row"><label>Speed m/s<input type="number" value="2" step=".25" min=".1" max="32" id="routeSpeed"></label>'+
    '<label>Step height<input type="number" value=".3" step=".1" min="0" max="4" id="routeStep"></label></div>'+
    '<button id="route">Build patrol</button><p>Use a generated tilemap. This creates a looping path in Animation. Rebuild after editing the terrain.</p></details>')
  editor.insertAdjacentHTML('beforeend','<details id="links"><summary>Interaction</summary>'+
    '<div class="row"><label>When<select id="trigger"><option value="use">Press E</option><option value="nearby">Approach</option></select></label>'+
    '<label>Radius<input id="proximity" type="number" min=".25" max="64" step=".25" value="2"></label></div>'+
    '<label>Action<select id="action"><option value="">None</option><option value="message">Show message</option>'+
    '<option value="open">Open gate</option><option value="toggle">Toggle visibility</option>'+
    '<option value="complete">Complete objective</option><option value="respawn">Return to spawn</option></select></label>'+
    '<label id="destination">Target<select id="target"></select></label>'+
    '<label>Message<input id="dialogue" maxlength="256"></label>'+
    '<button id="link">Apply interaction</button><p id="graph"></p></details>')
  field('terrainTools').innerHTML='<details id="land"><summary>Terrain and tilemaps</summary>'+
    '<div class="row"><label>Pattern<select id="pattern"><option value="tiles">Tiles</option><option value="terraces">Terraces</option><option value="island">Island</option><option value="labyrinth">Maze</option></select></label>'+
    '<label>Seed<input type="number" min="0" max="4294967295" value="42" id="seed"></label></div>'+
    '<div class="row"><label>Columns<input type="number" min="1" max="31" step="2" value="7" id="columns"></label>'+
    '<label>Rows<input type="number" min="1" max="31" step="2" value="7" id="rows"></label></div>'+
    '<div class="row"><label>Tile size<input type="number" min=".25" max="32" step=".25" value="1" id="spacing"></label>'+
    '<label>Height<input type="number" min=".1" max="32" step=".1" value="1.4" id="relief"></label></div>'+
    '<button id="generate">Build at view center</button><p>Use odd sizes of at least 5 for a maze. Pick a tile to sculpt the surface.</p>'+
    '<div class="row"><label>Brush radius<input type="number" min="0" max="128" value="1" step=".25" id="radius"></label>'+
    '<label>Strength<input type="number" min=".05" max="32" value=".25" step=".05" id="power"></label></div>'+
    '<div class="row"><button id="raise">Raise</button><button id="lower">Lower</button><button id="flatten">Flatten</button></div></details>'+
    '<div id="multi" hidden><strong id="multiTitle"></strong>'+
    '<div class="row"><button id="group">Group</button><button id="unmark">Clear</button>'+
    '<select id="axis" aria-label="Alignment axis"><option>X</option><option>Y</option><option>Z</option></select></div>'+
    '<div class="row"><button id="align">Align</button><button id="spread">Distribute</button></div></div>'
  field('palette').nextElementSibling.textContent='Drag objects to place. Shift-click to select several. Right-drag to orbit in 3D and middle-drag to pan.'
  editor.insertAdjacentHTML('beforeend',
    '<details id="surface"><summary>Surface and effects</summary>'+
      '<div class="row"><label>Collision<select id="collider"><option>box</option><option>sphere</option><option>cylinder</option><option>capsule</option></select></label>'+
        '<label>Particles<select id="particles"><option value="">None</option><option value="embers">Embers</option><option value="fireflies">Fireflies</option><option value="snow">Snow</option></select></label></div>'+
      '<div class="row" id="lamp"><label>Intensity<input type="number" min="0" max="10000" step=".5" id="intensity"></label>'+
        '<label>Range in m<input type="number" min=".01" max="10000" step=".5" id="range"></label></div>'+
      '<div id="coating"><label class="flag"><input type="checkbox" id="replaceMaterial">Customize material</label>'+
      '<div id="finish"><div class="row"><label>Tint<input type="color" id="tint"></label><label>Glow<input type="color" id="glow"></label></div>'+
      ['Metallic','Roughness','Opacity'].map(name=>'<label>'+name+'<input type="range" id="'+name.toLowerCase()+'" min="0" max="1" step="0.01"></label>').join('')+
      '</div></div></details>'+
    '<details id="animation"><summary>Animation</summary>'+
      '<p id="sourceInfo" hidden></p><div id="modelAnimation" hidden>'+
      '<label>Model clip<select id="clip"></select></label>'+
      '<div class="row"><label>Speed<input id="clipRate" type="number" step="0.1" min="-16" max="16"></label>'+
        '<label>Offset in s<input id="clipOffset" type="number" step=".05" min="0" max="6000"></label></div>'+
      '<label class="flag"><input type="checkbox" id="clipLoop">Repeat clip</label></div>'+
      '<div class="row"><label>Frame<input id="frame" type="number" value="0" min="0" max="360000"></label>'+
      '<label>End<input id="duration" type="number" min="1" max="360000" value="120"></label>'+
      '<button id="audition">Preview</button></div>'+
      '<input aria-label="Timeline" id="playhead" type="range" min="0" max="120" step="1" value="0">'+
      '<div id="keyList" class="row"></div>'+
      '<div class="row"><button id="key">Set key</button><button id="eraseKey">Remove key</button></div>'+
      '<label class="flag"><input type="checkbox" id="record">Record transform changes</label>'+
      '<div class="row"><label>Curve<select id="curve"><option value="linear">Linear</option><option value="smooth">Smooth</option><option value="step">Hold</option></select></label>'+
      '<label class="flag"><input type="checkbox" id="loopKeys" checked>Loop path</label></div>'+
      '<button id="base">Return to base pose</button>'+
      '<p>60 frames per second. Keyed objects use fixed or decorative physics. The last key ends the path.</p></details>')
  field('restore').insertAdjacentHTML('afterend','<button id="recover">Recover autosave</button><p id="draftStatus" role="status"></p>')
  field('duplicate').parentElement.insertAdjacentHTML('afterend','<div class="row"><button id="copy">Copy prefab</button><button id="paste" disabled>Paste</button><button id="focus">Focus</button></div>')
  let current,documentData,busy=0,sourceTicket=0,draftTimer,previous,clipboard,preview=false
  const frame=()=>Math.min(360000,Math.max(0,Math.round(+field('frame').value)||0))
  const number=name=>field(name).valueAsNumber
  const set=(name,value)=>{field(name).value=value}
  field('generate').onclick=()=>{
    const grid={pattern:field('pattern').value,seed:number('seed'),width:number('columns'),
      depth:number('rows'),step:number('spacing'),height:number('relief'),origin:stage.center()}
    apply({op:'generate',grid},documentData.next_id)
  }
  for(const id of ['raise','lower','flatten'])field(id).onclick=()=>{
    if(current?.kind!=='terrain')return notify('Pick a terrain tile to use the brush.')
    apply({op:'sculpt',id:current.id,radius:number('radius'),delta:(id==='lower'?-1:1)*number('power'),flatten:id==='flatten'})
  }
  field('unmark').onclick=()=>{marked.clear();select(current?.id)}
  field('group').onclick=()=>{
    const group=documentData.next_id
    const nodes=Array.from(marked,id=>stage.part(id))
    const center=['x','y','z'].map(axis=>nodes.reduce((sum,p)=>sum+p[axis],0)/nodes.length)
    const commands=[{op:'add',kind:'group',name:'Group '+group,position:center},
      ...nodes.map(p=>({op:'reparent',id:p.node.id,parent:group,keep_world:true}))]
    marked.clear()
    apply(commands,group)
  }
  function align(spread){
    if(!current||marked.size<2)return
    const key=field('axis').value.toLowerCase()
    const nodes=Array.from(marked,id=>stage.part(id)).sort((a,b)=>a[key]-b[key])
    const min=nodes[0][key],max=nodes.at(-1)[key]
    const index=['x','y','z'].indexOf(key)
    const commands=nodes.map((p,i)=>{
      const pos=[p.x,p.y,p.z]
      pos[index]=spread?min+(max-min)*i/(nodes.length-1):stage.part(current.id)[key]
      const layout=engine().preview_world(p.node.id,...pos)
      const start=documentData.nodes.findIndex(n=>n.id===p.node.id)*28+2
      return {op:'transform',id:p.node.id,transform:{...p.node.transform,position:Array.from(layout.subarray(start,start+3))}}
    })
    apply(commands)
  }
  field('align').onclick=()=>safe(()=>align(false))
  field('spread').onclick=()=>safe(()=>align(true))
  const support=n=>['box','terrain','asset'].includes(n.kind)
  function routes(){
    const id=Number(field('routeGrid').value),grid=documentData.nodes.find(n=>n.id===id)?.components?.grid
    const tiles=documentData.nodes.filter(n=>n.kind==='terrain'&&n.parent===id&&n.visible&&n.body==='fixed')
    for(const name of ['routeStart','routeEnd'])enumerate(field(name),tiles.map(n=>[n.name,String(n.id)]))
    field('route').disabled=tiles.length<2
    if(tiles.length){
      const maze=grid?.pattern==='labyrinth'
      field('routeStart').selectedIndex=maze?Math.min(grid.width,tiles.length-1):0
      field('routeEnd').selectedIndex=maze?Math.max(0,tiles.length-grid.width-1):tiles.length-1
    }
  }
  field('routeGrid').onchange=routes
  field('route').onclick=()=>{
    if(current.components?.timeline&&!confirm('Replace the existing animation path? You can undo this change.'))return
    apply({op:'patrol',id:current.id,start:Number(field('routeStart').value),goal:Number(field('routeEnd').value),
      speed:number('routeSpeed'),step_height:number('routeStep')})
  }
  function destinations(){
    const action=field('action').value
    const available=documentData.nodes.filter(n=>n.id!==current?.id&&!n.components?.interaction&&(
      action==='complete'?n.kind==='objective':(support(n)||n.kind==='light')&&n.body!=='dynamic'&&!n.components?.timeline))
    enumerate(field('target'),available.map(n=>[n.name+' · '+n.id,String(n.id)]))
    field('destination').hidden=!['complete','toggle','open'].includes(action)
    field('link').disabled=!field('destination').hidden&&!available.length
    field('graph').textContent=field('link').disabled?'Add a compatible target first. Gates need fixed physics.':''
  }
  field('action').onchange=destinations
  field('link').onclick=()=>{
    const action=field('action').value
    change('interaction',action?{action,when:field('trigger').value,radius:number('proximity'),message:field('dialogue').value,
      target:field('destination').hidden?null:Number(field('target').value)}:null)
  }
  function stop(){
    if(busy)cancelAnimationFrame(busy)
    busy=0
    field('audition').textContent='Preview'
  }
  function sample(){
    return preview&&current?JSON.parse(engine().transform_at(current.id,frame())):current?.transform
  }
  function scrub(value){
    if(!current||!active())return
    preview=true
    set('frame',Math.min(360000,Math.max(0,Math.round(+value)||0)))
    const limit=Math.min(360000,Math.max(1,frame(),Math.round(number('duration'))||120))
    set('duration',limit)
    field('playhead').max=limit;set('playhead',frame())
    stage.preview(engine().preview_frame(frame()),frame()/60)
    const x=sample()
    for(const name of ['position','rotation','scale'])fill(name,x[name])
    field('eraseKey').disabled=!current.components?.timeline?.keys.some(k=>k.frame===frame())
    for(const b of field('keyList').children)b.setAttribute('aria-pressed',String(Number(b.value)===frame()))
  }
  function base(){
    stop();preview=false
    set('frame',0);set('playhead',0);field('record').checked=false
    if(active()&&current){
      stage.preview(engine().layout(),0)
      for(const name of ['position','rotation','scale'])fill(name,current.transform[name])
    }
  }
  field('base').onclick=base
  for(const id of ['frame','playhead','duration'])field(id).addEventListener(id==='playhead'?'input':'change',()=>{
    stop();safe(()=>scrub(id==='playhead'?field(id).value:frame()))
  })
  field('audition').onclick=()=>{
    if(busy)return stop()
    const start=performance.now(),first=frame(),last=Math.max(1,Math.round(number('duration'))||120)
    field('audition').textContent='Pause'
    function update(now){
      if(!active()||!current||!field('animation').open)return stop()
      safe(()=>scrub((first+Math.round((now-start)*.06))%(last+1)))
      busy=requestAnimationFrame(update)
    }
    busy=requestAnimationFrame(update)
  }
  function change(name,value,extra=[]){
    if(!current)return
    stop()
    const c={...current.components}
    if(value==null)delete c[name]
    else c[name]=value
    apply([...extra,{op:'configure',id:current.id,components:c}])
  }
  function key(transform){
    if(!current)return
    const keys=(current.components?.timeline?.keys||[]).filter(k=>k.frame!==frame())
    if(transform)keys.push({frame:frame(),transform})
    keys.sort((a,b)=>a.frame-b.frame)
    preview=true
    const extra=keys.length&&current.body==='dynamic'?[{op:'body',id:current.id,body:'fixed'}]:[]
    if(extra.length)notify('Timeline controls this body. Its collision now follows the keyed path.')
    change('timeline',keys.length?{keys,interpolation:field('curve').value,looping:field('loopKeys').checked}:null,extra)
  }
  field('key').onclick=()=>safe(()=>key(sample()))
  field('eraseKey').onclick=()=>key(null)
  field('record').onchange=()=>{stop();if(field('record').checked)safe(()=>scrub(frame()))}
  for(const name of ['curve','loopKeys'])field(name).onchange=()=>{
    const track=current?.components?.timeline
    if(track)change('timeline',{...track,interpolation:field('curve').value,looping:field('loopKeys').checked})
  }
  function transform(name,value){
    stop()
    if(field('record').checked)return key({...sample(),[name]:value})
    if(preview)base()
    apply({op:'transform',id:current.id,transform:{...current.transform,[name]:value}})
  }
  for(const id of ['clip','clipRate','clipLoop','clipOffset'])field(id).onchange=()=>{
    const name=field('clip').value
    change('clip',name?{name,rate:number('clipRate'),offset:number('clipOffset'),looping:field('clipLoop').checked}:null)
  }
  for(const id of ['replaceMaterial','metallic','roughness','tint','opacity','glow'])field(id).onchange=()=>{
    change('material',field('replaceMaterial').checked?{tint:rgb(field('tint')),metallic:number('metallic'),
      roughness:number('roughness'),opacity:number('opacity'),emissive:rgb(field('glow'))}:null)
  }
  field('particles').onchange=()=>change('particles',field('particles').value||null)
  field('collider').onchange=()=>change('collider',field('collider').value)
  for(const name of ['intensity','range'])field(name).onchange=()=>change('light',{intensity:number('intensity'),range:number('range')})
  field('focus').onclick=()=>stage.focus(current.id)
  field('copy').onclick=()=>safe(()=>{
    clipboard=JSON.parse(engine().prefab(current.id))
    field('paste').disabled=false
    notify('Copied '+clipboard.nodes.length+' objects with their properties.')
  })
  field('paste').onclick=()=>{if(clipboard)apply({op:'instantiate',prefab:clipboard,offset:[1,0,1]},documentData.next_id+clipboard.nodes.findIndex(n=>!n.parent))}
  const recovery=saveKey+'/recovery'
  function autosave(){
    if(!previous)return
    try{
      localStorage.setItem(recovery,previous)
      field('recover').disabled=false
      field('draftStatus').textContent='Autosaved on this device.'
    }catch{field('draftStatus').textContent='Autosave unavailable. Export the map to keep your changes.'}
  }
  field('recover').onclick=()=>safe(()=>{
    const restored=localStorage.getItem(recovery)
    if(!restored)throw Error('No autosave for this map yet.')
    if(confirm('Open the latest autosave? This replaces unsaved edits.')){
      clearTimeout(draftTimer);previous=restored;replace(restored)
    }
  })
  window.addEventListener('pagehide',()=>{if(draftTimer)autosave()})
  try{field('recover').disabled=!localStorage.getItem(recovery)}catch{field('recover').disabled=true}
  function render(doc,n){
    documentData=doc
    const data=engine().authored()
    if(previous&&previous!==data){
      clearTimeout(draftTimer)
      draftTimer=setTimeout(()=>{autosave();draftTimer=null},380)
    }
    previous=data
    if(current?.id!==n?.id){stop();preview=false;field('record').checked=false;set('frame',0);set('playhead',0)}
    current=n
    field('multi').hidden=marked.size<=1
    field('multiTitle').textContent=marked.size+' selected'
    field('spread').disabled=marked.size<3
    for(const id of ['raise','lower','flatten'])field(id).disabled=n?.kind!=='terrain'
    if(n?.components?.grid) {
      const g=n.components.grid
      for(const [id,x] of Object.entries({pattern:g.pattern,seed:g.seed,columns:g.width,rows:g.depth,spacing:g.step,relief:g.height}))set(id,x)
    }
    const ticket=++sourceTicket
    if(!n)return
    const c=n.components||{},m=c.material,t=c.timeline
    field('navigation').hidden=!['npc','enemy'].includes(n.kind)||!!n.parent
    if(!field('navigation').hidden){
      enumerate(field('routeGrid'),doc.nodes.filter(n=>n.components?.grid).map(n=>[n.name+' · '+n.id,String(n.id)]))
      routes()
    }
    field('links').hidden=n.kind==='spawn'||n.body==='dynamic'
    const rule=c.interaction
    set('trigger',rule?.when||'use');set('proximity',rule?.radius||2);set('action',rule?.action||'')
    set('dialogue',rule?.message||'');destinations()
    if(rule){
      if(rule.target)set('target',rule.target)
      field('graph').textContent=(rule.when==='use'?'Use ':'Approach ')+n.name+' → '+field('action').selectedOptions[0].textContent+
        (rule.target?' → '+field('target').selectedOptions[0]?.textContent:'')
    }
    field('coating').hidden=!support(n)
    field('collider').disabled=!support(n)
    set('collider',c.collider||'box')
    set('particles',c.particles||'')
    field('lamp').hidden=n.kind!=='light'
    set('intensity',c.light?.intensity??9);set('range',c.light?.range??12)
    field('replaceMaterial').checked=!!m;field('finish').hidden=!m
    set('tint',hex(m?.tint||(n.kind==='asset'?[255,255,255]:n.color)))
    set('glow',hex(m?.emissive||[0,0,0]));set('metallic',m?.metallic??0)
    set('roughness',m?.roughness??.8);set('opacity',m?.opacity??1)
    field('sourceInfo').hidden=n.kind!=='asset'
    field('modelAnimation').hidden=true
    if(n.kind==='asset'){
      field('sourceInfo').textContent='Reading source…'
      stage.media.get(n).then(({info,raster,clips})=>{
        if(ticket!==sourceTicket)return
        field('sourceInfo').textContent=raster?'Image texture':[[info.materials,'material'],[info.images,'image'],[info.skins,'rig'],[clips.length,'clip']].map(([n,label])=>n+' '+label+(n===1?'':'s')).join(' · ')
        if(!clips.length)return
        field('modelAnimation').hidden=false
        enumerate(field('clip'),[['Rest pose',''],...clips.map(a=>[a.name+' · '+a.length.toFixed(2)+' s',a.name])])
        set('clip',c.clip?.name||'');set('clipRate',c.clip?.rate??1);set('clipOffset',c.clip?.offset??0)
        field('clipLoop').checked=c.clip?.looping??true
      }).catch(e=>{if(ticket===sourceTicket)field('sourceInfo').textContent=String(e)})
    }
    const keys=t?.keys||[]
    field('keyList').replaceChildren()
    for(const k of keys.slice(0,128)){
      const b=document.createElement('button')
      b.textContent=k.frame;b.value=k.frame;b.title='Key at '+k.frame
      b.onclick=()=>{stop();safe(()=>scrub(k.frame))}
      field('keyList').appendChild(b)
    }
    field('eraseKey').disabled=!keys.some(k=>k.frame===frame())
    field('record').disabled=field('key').disabled=n.kind==='spawn'||n.locked
    set('curve',t?.interpolation||'linear');field('loopKeys').checked=t?.looping??true
    if(keys.length&&keys.at(-1).frame>number('duration'))set('duration',keys.at(-1).frame)
    if(preview)scrub(frame())
  }
  function close(){
    stop()
    if(draftTimer){clearTimeout(draftTimer);draftTimer=null;autosave()}
  }
  return {render,transform,base,stop:close,sample}
}
