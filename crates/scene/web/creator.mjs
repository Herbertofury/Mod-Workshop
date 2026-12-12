// Loaded on first entry to the editor. The overlay forwards typed commands to mw-scene.
export function createTools({host,stage,manifest,notify,saveKey,active,engine,selected,select,replace,refresh,original}){
  host.innerHTML = '<div class="row"><h2>Map editor</h2><button id="undo">Undo</button><button id="redo">Redo</button></div>'+
    '<div class="choices" id="palette"></div><p>Click to add or drag onto the map. Drag a placed object to move it.</p>'+
    '<div id="assets" hidden><label>Packaged assets<select id="asset"></select></label><button id="place">Place asset</button></div>'+
    '<div class="row"><label>Selection<select id="object" aria-label="Selection"></select></label>'+
      '<label style="max-width:95px">Grid<select id="snap"><option value="0">Free</option><option value=".25" selected>0.25 m</option><option value=".5">0.5 m</option><option value="1">1 m</option></select></label></div>'+
    '<section id="properties"><label>Name<input id="nodeName" autocomplete="off"></label>'+
      '<div id="transform"></div><div class="row"><button id="duplicate">Duplicate</button><button id="remove" class="danger">Delete</button></div>'+
      '<details><summary>Advanced</summary>'+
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
  let current,doc,drag
  const snap=()=>Number(field('snap').value)
  const snapTo=v=>snap()?Math.round(v/snap())*snap():v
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
    const at=position || [0,0,0]
    if(kind==='asset'){
      const asset=manifest.assets.find(a=>a.id===field('asset').value)
      if(!asset)return
      return apply({op:'place',asset_id:asset.id,sha256:asset.sha256,name:asset.filename,position:[at[0],.5,at[2]]},id)
    }
    const height={box:.5,spawn:0,objective:.8,terrain:-.1,group:0,light:3,camera:2}[kind]
    const name=({objective:'Bell',box:'Box',group:'Group',spawn:'Spawn',terrain:'Ground',light:'Light',camera:'Camera'})[kind]
    apply({op:'add',kind,name:name+' '+id,position:[snapTo(at[0]),height,snapTo(at[2])]},id)
  }
  function palette(button,kind){
    button.onclick=()=>add(kind)
    button.draggable=true
    button.ondragstart=e=>{e.dataTransfer.setData('application/x-mw-kind',kind);e.dataTransfer.effectAllowed='copy'}
  }
  for(const [kind,label] of [['box','Box'],['objective','Bell'],['spawn','Spawn'],['group','Group'],['light','Light'],['terrain','Ground']]){
    const button=document.createElement('button')
    button.textContent=label
    button.dataset.kind=kind
    field('palette').appendChild(button)
    palette(button,kind)
  }
  if(manifest.assets.length){
    field('assets').hidden=false
    for(const a of manifest.assets)field('asset').appendChild(new Option(a.filename,a.id))
    palette(field('place'),'asset')
  }
  const canvas=stage.canvas
  const local=e=>{const rect=canvas.getBoundingClientRect();return [e.clientX-rect.x,e.clientY-rect.y]}
  canvas.addEventListener('dragover',e=>{if(active()&&e.dataTransfer.types.includes('application/x-mw-kind'))e.preventDefault()})
  canvas.addEventListener('drop',e=>{
    if(!active())return
    e.preventDefault()
    const kind=e.dataTransfer.getData('application/x-mw-kind')
    const pos=stage.unproject(...local(e))
    if(pos&&['box','objective','spawn','group','light','terrain','asset'].includes(kind))add(kind,pos)
  })
  canvas.addEventListener('pointerdown',e=>{
    if(!active()||e.button!==0)return
    const [x,y]=local(e),part=stage.pick(x,y)
    select(part?.node.id)
    if(!part||part.node.locked)return
    const at=stage.unproject(x,y,part.y)
    if(!at)return
    drag={id:part.node.id,x,y,dx:part.x-at[0],dz:part.z-at[2],height:part.y}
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
    const pos=next(e)
    if(!pos)return
    const [x,y]=local(e)
    if(Math.hypot(x-drag.x,y-drag.y)<3)return
    drag.pos=pos
    try{stage.preview(engine().preview_world(drag.id,...pos))}
    catch(error){end();refresh();notify(String(error));return}
    field('position0').value=pos[0].toFixed(2)
    field('position2').value=pos[2].toFixed(2)
  })
  canvas.addEventListener('pointerup',e=>{
    if(!active() || !drag)return
    const {id,pos}=drag
    end()
    if(pos)safe(()=>{engine().translate_world(id,...pos,0);refresh()})
  })
  canvas.addEventListener('lostpointercapture',()=>{if(drag){end();refresh()}})
  function vector(name){return [0,1,2].map(i=>field(name+i).valueAsNumber)}
  function fill(name,values){values.forEach((x,i)=>{field(name+i).value=Number(x.toFixed(4))})}
  function render(data,id){
    doc=data
    current=data.nodes.find(n=>n.id===id)
    field('undo').disabled=!engine().can_undo()
    field('redo').disabled=!engine().can_redo()
    field('object').replaceChildren(new Option('Choose object',''))
    field('parent').replaceChildren(new Option('Scene root',''))
    for(const n of data.nodes){
      const option=new Option((n.parent?'↳ ':'')+n.name+' · '+n.id,String(n.id))
      field('object').appendChild(option)
      if(n!==current)field('parent').appendChild(option.cloneNode(true))
    }
    field('properties').hidden=!current
    if(!current)return
    field('object').value=String(id)
    field('parent').value=current.parent??''
    field('nodeName').value=current.name
    field('body').value=current.body
    field('body').disabled=!['box','asset','terrain'].includes(current.kind)
    field('color').value='#'+current.color.slice(0,3).map(c=>c.toString(16).padStart(2,'0')).join('')
    for(const name of ['visible','locked'])field(name).checked=current[name]
    for(const name of controls)fill(name,name==='velocity'?current.velocity:current.transform[name])
  }
  for(const name of controls){
    for(let i=0;i<3;i++)field(name+i).onchange=()=>{
      const values=vector(name)
      if(values.some(n=>!Number.isFinite(n))){render(doc,selected());return}
      if(name==='velocity')apply({op:'velocity',id:current.id,velocity:values})
      else apply({op:'transform',id:current.id,transform:{...current.transform,[name]:values}})
    }
  }
  field('object').onchange=e=>select(Number(e.target.value)||undefined)
  field('nodeName').onchange=e=>apply({op:'rename',id:current.id,name:e.target.value})
  field('parent').onchange=e=>apply({op:'reparent',id:current.id,parent:Number(e.target.value)||null,keep_world:true})
  field('body').onchange=e=>apply({op:'body',id:current.id,body:e.target.value})
  field('color').onchange=e=>apply({op:'color',id:current.id,color:[...e.target.value.slice(1).match(/../g).map(x=>parseInt(x,16)),current.color[3]]})
  field('visible').onchange=e=>apply({op:'visibility',id:current.id,visible:e.target.checked})
  field('locked').onchange=e=>apply({op:'lock',id:current.id,locked:e.target.checked})
  field('duplicate').onclick=()=>{if(current)apply({op:'duplicate',id:current.id,offset:[1,0,0]},doc.next_id)}
  field('remove').onclick=()=>{if(current)apply({op:'remove',id:current.id})}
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
      const raw=await file.text()
      if(active()&&window.confirm('Open this map and replace unsaved edits?'))replace(raw)
    }catch(error){notify(String(error))}
  }
  window.addEventListener('keydown',e=>{
    if(!active()||['INPUT','SELECT','TEXTAREA'].includes(e.target.tagName))return
    const ctrl=e.ctrlKey||e.metaKey
    const action=ctrl?({KeyZ:e.shiftKey?'redo':'undo',KeyY:'redo',KeyD:'duplicate',KeyS:'save'}[e.code]):
      ({Delete:'remove',Backspace:'remove'}[e.code])
    if(action){e.preventDefault();field(action).click()}
    if(e.code==='Escape'){end();select(undefined);refresh()}
  })
  return {render}
}
