// Loaded on first entry to the editor. The overlay forwards typed commands to mw-scene.
import {studio} from './studio.mjs'
export function createTools({host,stage,manifest,notify,saveKey,active,engine,selected,select,replace,refresh,original}){
  host.innerHTML = '<div class="row"><h2>Map editor</h2><button id="undo">Undo</button><button id="redo">Redo</button></div>'+
    '<div class="choices" id="palette"></div><p>Click to add or drag onto the map. Drag a placed object to move it.</p>'+
    '<div id="assets" hidden><label>Available assets<select id="asset"></select></label><button id="place">Place asset</button></div>'+
    '<button id="local">Open local model or image</button><input type="file" accept=".glb,.vrm,.jpg,.jpeg,.png,.webp" id="localFile" hidden>'+
    '<div id="terrainTools"></div>'+
    '<label class="flag"><input type="checkbox" id="stack">Snap drops and drags to surfaces</label>'+
    '<div class="row"><label>Selection<select id="object" aria-label="Selection"></select></label>'+
      '<label style="max-width:95px">Grid<select id="snap"><option value="0">Free</option><option value=".25" selected>0.25 m</option><option value=".5">0.5 m</option><option value="1">1 m</option></select></label></div>'+
    '<section id="properties"><label>Name<input id="nodeName" autocomplete="off"></label>'+
      '<button id="ungroup" hidden>Ungroup and keep children</button>'+
      '<div class="row" id="gizmos"><button id="position" title="Translate (W)">Move</button>'+
      '<button id="rotation" title="Rotate (E)">Rotate</button><button id="scale" title="Resize (R)">Scale</button>'+
      '<label class="flag"><input id="localAxes" type="checkbox">Local</label></div>'+
      '<div id="transform"></div><div class="row"><button id="duplicate">Duplicate</button><button id="remove" class="danger">Delete</button></div>'+
      '<details id="advanced"><summary>Advanced</summary>'+
        '<label>Parent<select id="parent"></select></label>'+
        '<div class="row"><label>Physics<select id="body"><option>none</option><option>fixed</option><option>dynamic</option></select></label>'+
        '<label>Color<input type="color" id="color"></label></div>'+
        '<div class="row"><label class="flag"><input type="checkbox" id="visible">Visible</label>'+
        '<label class="flag"><input type="checkbox" id="locked">Locked</label></div>'+
        '<div id="velocity"></div></details></section><hr>'+
    '<div class="row"><button id="save">Save locally</button><button id="load">Load save</button></div>'+
    '<div class="row"><button id="export">Export JSON</button><button id="import">Open JSON</button></div>'+
    '<input type="file" id="file" accept=".json" hidden><button id="restore">Restore packaged map</button>'+
    '<p>Play tests your edits. Save a local copy or export the map before leaving this page.</p>'
  const field=id=>host.querySelector('#'+id)
  const controls=['position','rotation','scale','velocity']
  for (const name of controls){
    const title={position:'Position',rotation:'Rotation °',scale:'Scale',velocity:'Velocity m/s'}[name]
    const section=name==='velocity'?field('velocity'):field('transform')
    const row=document.createElement('div')
    row.innerHTML='<label>'+title+'</label><div class="row">'+['X','Y','Z'].map((axis,i)=>
      '<input aria-label="'+name+' '+axis+'" id="'+name+i+'" type="number" step="'+(name==='rotation'?5:0.25)+'" title="'+axis+'">').join('')+'</div>'
    section.appendChild(row)
  }
  let current,doc,drag,locked=new Set()
  let tool='position'
  const marked=new Set()
  function choose(next){
    tool=next
    for(const id of ['position','rotation','scale'])field(id).setAttribute('aria-pressed',String(id===next))
    field('localAxes').disabled=next!=='position'
    stage.gizmo(next,field('localAxes').checked)
  }
  for(const id of ['position','rotation','scale'])field(id).onclick=()=>choose(id)
  field('localAxes').onchange=()=>choose(tool)
  choose(tool)
  const snap=()=>Number(field('snap').value)
  const snapTo=v=>snap()?Math.sign(v)*Math.round(Math.abs(v)/snap())*snap():v
  function safe(action) {
    try {return action()}
    catch(e){notify(String(e));if(doc)render(doc,selected())}
  }
  function apply(command,target=selected()){
    safe(()=>{
      engine().apply(JSON.stringify(command))
      refresh()
      if(target!==selected())select(target)
    })
  }
  function add(kind,position){
    const id=doc.next_id
    const at=position||[0,0,0]
    const x=snapTo(at[0]),z=snapTo(at[2])
    const surface=field('stack').checked
    if(kind==='asset'){
      const asset=stage.media.assets.get(field('asset').value)
      if(!asset)return
      return apply({op:'place_at',asset_id:asset.id,sha256:asset.sha256,name:asset.filename,
        placement:{xz:[at[0],at[2]],grid:snap(),surface,elevation:surface?0:.5}},id)
    }
    const floor=surface?(JSON.parse(engine().surface_at(x,z))?.height??0):0
    const height={box:.5,spawn:0,objective:.8,terrain:-.1,group:0,light:3,camera:2,npc:0,enemy:0}[kind]
    const name=({objective:'Bell',box:'Box',group:'Group',spawn:'Spawn',terrain:'Ground',light:'Light',camera:'Camera',npc:'Guide',enemy:'Guard'})[kind]
    apply({op:'add',kind,name:name+' '+id,position:[x,height+floor,z]},id)
  }
  function palette(button,kind){
    button.onclick=()=>add(kind)
    button.draggable=true
    button.ondragstart=e=>{e.dataTransfer.setData('application/x-mw-kind',kind);e.dataTransfer.effectAllowed='copy'}
  }
  for(const [kind,label] of [['box','Box'],['objective','Bell'],['spawn','Spawn'],['group','Group'],['light','Light'],['terrain','Ground'],['npc','NPC'],['enemy','Enemy'],['camera','Camera']]){
    const button=document.createElement('button')
    button.textContent=label
    button.dataset.kind=kind
    field('palette').appendChild(button)
    palette(button,kind)
  }
  if(manifest.assets.length){
    field('assets').hidden=false
    for(const a of manifest.assets)field('asset').appendChild(new Option(a.filename,a.id))
  }
  palette(field('place'),'asset')
  async function include(file,pos){
    if(!file)return
    try{
      const asset=await stage.media.local(file)
      if(!active())return
      const match=doc.nodes.find(n=>n.asset_id===asset.id&&n.sha256===asset.sha256)
      const known=Array.from(field('asset').options).some(o=>o.value===asset.id)
      if(!known)field('asset').appendChild(new Option('Local · '+asset.filename,asset.id))
      field('assets').hidden=false
      field('asset').value=asset.id
      if(match&&!known){refresh();select(match.id)}
      else add('asset',pos)
      if(asset.local)notify('Local preview. Reopen this file after a reload. Import into your library before packaging.',7500)
    }catch(e){notify(String(e))}
  }
  field('local').onclick=()=>field('localFile').click()
  field('localFile').onchange=e=>{const f=e.target.files[0];e.target.value='';void include(f)}
  const canvas=stage.canvas
  const local=e=>{const rect=canvas.getBoundingClientRect();return [e.clientX-rect.x,e.clientY-rect.y]}
  canvas.addEventListener('dragover',e=>{if(active()&&e.dataTransfer.types.some(t=>['Files','application/x-mw-kind'].includes(t)))e.preventDefault()})
  canvas.addEventListener('drop',e=>{
    if(!active())return
    e.preventDefault()
    const kind=e.dataTransfer.getData('application/x-mw-kind')
    const pos=stage.unproject(...local(e))
    if(pos&&e.dataTransfer.files.length){void include(e.dataTransfer.files[0],pos);return}
    if(pos&&['box','objective','spawn','group','light','terrain','asset','camera','npc','enemy'].includes(kind))add(kind,pos)
  })
  canvas.addEventListener('pointerdown',e=>{
    if(!active()||e.button!==0)return
    const [x,y]=local(e),handle=stage.handle(x,y),part=handle?stage.part(handle.id):stage.pick(x,y)
    if(e.shiftKey&&part){
      const id=part.node.id
      if(current)marked.add(current.id)
      if(marked.has(id))marked.delete(id);else marked.add(id)
      select(marked.has(id)?id:[...marked].at(-1))
      return
    }
    marked.clear()
    select(part?.node.id)
    if(!part||locked.has(part.node.id))return
    const at=stage.unproject(x,y,part.y)
    if(!at&&!handle)return
    drag={id:part.node.id,x,y,dx:part.x-(at?.[0]||0),dz:part.z-(at?.[2]||0),height:part.y,
      handle,origin:[part.x,part.y,part.z],transform:advanced.sample(),index:doc.nodes.findIndex(n=>n.id===part.node.id)}
    canvas.setPointerCapture(e.pointerId)
    canvas.style.cursor='grabbing'
  })
  function next(e){
    const [x,y]=local(e)
    const pos=stage.unproject(x,y,drag.height)
    if(!pos)return
    return [snapTo(pos[0]+drag.dx),drag.height,snapTo(pos[2]+drag.dz)]
  }
  // Preview on a temporary Rust document. Only pointer-up commits an undo transaction.
  const end=()=>{drag=undefined;canvas.style.cursor=''}
  canvas.addEventListener('pointermove',e=>{
    if(!active()||!drag)return
    const [x,y]=local(e)
    if(Math.hypot(x-drag.x,y-drag.y)<3)return
    try{
      const h=drag.handle
      const distance=h?(x-drag.x)*h.dx+(y-drag.y)*h.dy:0
      const axis=h?.axis
      if(h&&h.tool!=='position'){
        const values=[...drag.transform[h.tool]]
        if(h.tool==='rotation')values[axis]+=e.altKey?distance:Math.round(distance/15)*15
        else values[axis]=Math.max(.05,snapTo(values[axis]+distance/70))
        const transform={...drag.transform,[h.tool]:values}
        stage.preview(engine().preview_apply(JSON.stringify({op:'transform',id:drag.id,transform})))
        drag.update=[h.tool,values]
        fill(...drag.update)
      }else{
        const pos=h?drag.origin.map((v,i)=>v+h.unit[i]*snapTo(distance/h.pixels)):next(e)
        if(!pos)return
        if(!h&&!field('record').checked)drag.command={op:'relocate',id:drag.id,xz:[pos[0],pos[2]],grid:0,surface:field('stack').checked}
        const layout=drag.command?engine().preview_apply(JSON.stringify(drag.command)):engine().preview_world(drag.id,...pos)
        const offset=drag.index*28+2
        drag.update=['position',Array.from(layout.subarray(offset,offset+3))]
        stage.preview(layout)
        fill(...drag.update)
      }
    }catch(error){end();refresh();notify(String(error));return}
  })
  canvas.addEventListener('pointerup',e=>{
    if(!active() || !drag)return
    const {update,command}=drag
    end()
    if(command){advanced.base();apply(command);return}
    if(update)safe(()=>advanced.transform(...update))
  })
  canvas.addEventListener('lostpointercapture',()=>{if(drag){end();refresh()}})
  function vector(name){return [0,1,2].map(i=>field(name+i).valueAsNumber)}
  function fill(name,values){values.forEach((x,i)=>{field(name+i).value=Number(x.toFixed(4))})}
  function render(data,id){
    doc=data
    current=data.nodes.find(n=>n.id===id)
    const ids=new Set(doc.nodes.map(n=>n.id))
    for(const key of marked)if(!ids.has(key))marked.delete(key)
    stage.mark(marked)
    field('object').setAttribute('aria-description',marked.size>1?marked.size+' objects selected':'Select an object')
    field('undo').disabled=!engine().can_undo()
    field('redo').disabled=!engine().can_redo()
    field('object').replaceChildren(new Option('Choose object',''))
    field('parent').replaceChildren(new Option('Scene root',''))
    let branch
    locked=new Set()
    for(const row of JSON.parse(engine().hierarchy())){
      const n=data.nodes[row.index]
      if(row.locked)locked.add(n.id)
      if(branch!==undefined&&row.depth<=branch)branch=undefined
      if(n===current)branch=row.depth
      const label='\u00a0\u00a0'.repeat(Math.min(row.depth,12))+(row.depth?'↳ ':'')+n.name+' · '+n.id
      const option=new Option(label+(row.locked?' · locked':'')+(row.visible?'':' · hidden'),String(n.id))
      field('object').appendChild(option)
      if(branch===undefined&&(!row.locked||current?.parent===n.id))field('parent').appendChild(option.cloneNode(true))
    }
    field('properties').hidden=!current
    if(!current){advanced.render(data,null);return}
    field('object').value=String(id)
    field('parent').value=current.parent??''
    field('nodeName').value=current.name
    field('ungroup').hidden=current.kind!=='group'||!!current.components||locked.has(id)||!data.nodes.some(n=>n.parent===id)
    field('body').value=current.body
    field('body').disabled=!['box','asset','terrain'].includes(current.kind)
    field('color').value='#'+current.color.slice(0,3).map(c=>c.toString(16).padStart(2,'0')).join('')
    for(const name of ['visible','locked'])field(name).checked=current[name]
    for(const name of controls)fill(name,name==='velocity'?current.velocity:current.transform[name])
    advanced.render(data,current)
  }
  for(const name of controls){
    for(let i=0;i<3;i++)field(name+i).onchange=()=>{
      const values=vector(name)
      if(values.some(n=>!Number.isFinite(n))){render(doc,selected());return}
      if(name==='velocity')apply({op:'velocity',id:current.id,velocity:values})
      else safe(()=>advanced.transform(name,values))
    }
  }
  field('object').onchange=e=>{marked.clear();select(Number(e.target.value)||undefined)}
  field('nodeName').onchange=e=>apply({op:'rename',id:current.id,name:e.target.value})
  field('parent').onchange=e=>apply({op:'reparent',id:current.id,parent:Number(e.target.value)||null,keep_world:true})
  field('body').onchange=e=>apply({op:'body',id:current.id,body:e.target.value})
  field('color').onchange=e=>apply({op:'color',id:current.id,color:[...e.target.value.slice(1).match(/../g).map(x=>parseInt(x,16)),current.color[3]]})
  field('visible').onchange=e=>apply({op:'visibility',id:current.id,visible:e.target.checked})
  field('locked').onchange=e=>apply({op:'lock',id:current.id,locked:e.target.checked})
  field('duplicate').onclick=()=>{if(current)apply({op:'duplicate',id:current.id,offset:[1,0,0]},doc.next_id)}
  field('remove').onclick=()=>{if(current)apply({op:'remove',id:current.id})}
  field('ungroup').onclick=()=>{if(current)apply({op:'ungroup',id:current.id},doc.nodes.find(n=>n.parent===current.id)?.id)}
  function restore(direction){
    const prior=new Set(doc.nodes.map(n=>n.id))
    if(!engine()[direction]())return
    refresh()
    const returned=doc.nodes.find(n=>!prior.has(n.id)&&(!n.parent||prior.has(n.parent)))
    if(returned)select(returned.id)
  }
  field('undo').onclick=()=>safe(()=>restore('undo'))
  field('redo').onclick=()=>safe(()=>restore('redo'))
  field('save').onclick=()=>safe(()=>{localStorage.setItem(saveKey,engine().authored());notify('Map saved on this device.')})
  field('load').onclick=()=>safe(()=>{
    const raw=localStorage.getItem(saveKey)
    if(!raw)throw Error('No local map has been saved yet.')
    if(window.confirm('Replace current edits with your saved map?'))replace(raw)
  })
  field('restore').onclick=()=>safe(()=>{
    if(window.confirm('Restore the packaged map? Your local save is preserved.'))replace(original)
  })
  field('export').onclick=()=>{
    const blob=new Blob([engine().authored()],{type:'application/json'})
    const url=URL.createObjectURL(blob)
    const anchor=document.createElement('a')
    anchor.download='scene.json';anchor.href=url;anchor.click()
    setTimeout(()=>URL.revokeObjectURL(url),1000)
  }
  field('import').onclick=()=>field('file').click()
  field('file').onchange=async e=>{
    const file=e.target.files[0]
    if(!file)return
    e.target.value=''
    try{
      if(file.size>8*1024*1024)throw Error('Map JSON exceeds 8 MiB.')
      const raw=await file.text()
      if(active()&&window.confirm('Open this map and replace unsaved edits?'))replace(raw)
    }catch(error){notify(String(error))}
  }
  window.addEventListener('keydown',e=>{
    if(!active()||['INPUT','SELECT','TEXTAREA'].includes(e.target.tagName))return
    const ctrl=e.ctrlKey||e.metaKey
    const action=ctrl?({KeyZ:e.shiftKey?'redo':'undo',KeyY:'redo',KeyD:'duplicate',KeyS:'save',KeyC:'copy',KeyV:'paste'}[e.code]):
      ({Delete:'remove',Backspace:'remove',KeyW:'position',KeyE:'rotation',KeyR:'scale'}[e.code])
    if(action){e.preventDefault();field(action).click()}
    if(e.code==='Escape'){end();marked.clear();select(undefined);refresh()}
  })
  const advanced=studio({host,stage,field,engine,apply,safe,fill,active,notify,refresh,saveKey,replace,select,marked})
  return {render,stop:advanced.stop}
}
