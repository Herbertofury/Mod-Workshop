// Reusable parent-side bridge. The host owns one live simulation. Only user edits are persisted.
const $=id=>document.getElementById(id)
const frame=$('world')
const header=document.querySelector('header')
const buttons=Array.from(document.querySelectorAll('[data-view]'))
const vec=(x=0,y=0,z=0)=>[x,y,z]
const identity=[0,0,0,1]
const worldID=-1, vehicleID=-2, stride=28
let timeout
function notice(message,delay=4200){
  clearTimeout(timeout)
  $('notice').textContent=message
  $('notice').hidden=!message
  if(message&&delay)timeout=setTimeout(()=>notice(''),delay)
}
function visible(on){
  frame.contentWindow.postMessage({type:'inta:free-roam-state',visible:on},location.origin)
}
function assign(row,index,p,q,s=[1,1,1]){
  const [x,y,z,w]=q
  const [a,b,c]=s
  row.set([index,1,...p,...q,...s,
    a*(1-2*(y*y+z*z)),a*2*(x*y+z*w),a*2*(x*z-y*w),0,
    b*2*(x*y-z*w),b*(1-2*(x*x+z*z)),b*2*(y*z+x*w),0,
    c*2*(x*z+y*w),c*2*(y*z-x*w),c*(1-2*(x*x+y*y)),0,...p,1])
}
function surface({heights,center,origin,size}){
  const positions=[],normals=[],uvs=[],indices=[]
  for(let r=0;r<65;r++)for(let c=0;c<65;c++){
    const i=r*65+c,h=heights[i],x=center[0]+(c-32)*2,z=center[1]+(r-32)*2
    positions.push(x,h-.025,z)
    const dx=(heights[i-1]??h)-(heights[i+1]??h),dz=(heights[i-65]??h)-(heights[i+65]??h)
    const length=Math.hypot(dx,4,dz)
    normals.push(dx/length,4/length,dz/length)
    uvs.push(.5+(origin[0]+x)/size,.5+(origin[1]+z)/size)
    if(r<64&&c<64)indices.push(i,i+65,i+1,i+1,i+65,i+66)
  }
  return {positions:new Float32Array(positions),normals:new Float32Array(normals),uvs:new Float32Array(uvs),indices:new Uint32Array(indices)}
}
async function request(path){
  const r=await fetch('/'+path,{credentials:'omit'})
  if(!r.ok)throw Error('Could not read '+path)
  return r.json()
}
async function attach(driver){
  if(driver.revision!=='mw-free-roam/1')throw Error('Unsupported host bridge')
  header.hidden=false
  let mode='native',editing=false,testing=false,selection,engine,doc,layout,stage,tools,source,pixi,d,preparing
  let scenery,car,scanned,terrain,frames=0,intervals=[],lastTime=0,prior=0
  let liveRows,leafMask
  const selected=()=>selection
  const select=id=>{selection=id;stage.select(id);tools.render(doc,id)}
  const clearMeshes=()=>{
    for(const group of [scenery,car]){
      if(!group)continue
      group.parent?.removeChild(group)
      for(const mesh of group.children){mesh.geometry.destroy();mesh.material.destroy?.()}
      group.destroy({children:true})
    }
    scenery=car=null
  }
  function addGeometry(group,attributes,texture,leaves=false){
    if(!attributes.indices.length)return
    // Typed array constructors differ across the iframe boundary. Reuse the same
    // underlying bytes in parent-realm views accepted by Pixi's attribute checks.
    const local={}
    for(const [name,array] of Object.entries(attributes)){
      const ctor=name==='indices'?Uint32Array:Float32Array
      local[name]=new ctor(array.buffer,array.byteOffset,array.length)
    }
    const geometry=new d.Geometry3D(local)
    const material=new d.Material3D({baseColor:leaves?0xffffff:texture?0xc7d1cc:0xdfdfdf,baseColorTexture:texture,vertexColors:!!local.colors,roughness:.92,metallic:0,
      ...(leaves?{alphaMode:'mask',alphaCutoff:.3,doubleSided:true}:{})})
    const mesh=new d.Mesh3D({geometry,material,castShadow:!texture,receiveShadow:true})
    group.addChild(mesh)
  }
  function attachMeshes(){
    const host=stage.part(worldID),actor=stage.part(vehicleID)
    if(!host?.model||!actor?.model)return
    if(!scenery){
      scenery=new d.Container3D()
      car=new d.Container3D()
      addGeometry(scenery,surface(scanned),terrain)
      addGeometry(scenery,scanned.landscape.attributes)
      if(scanned.cards?.meshes){
        if(!leafMask){
          const {data,w,h}=scanned.foliageMask
          const canvas=document.createElement('canvas')
          canvas.width=w;canvas.height=h
          const image=new ImageData(w,h)
          for(let i=0;i<data.length;i+=4)image.data.set([255,255,255,data[i]],i)
          canvas.getContext('2d').putImageData(image,0,0)
          leafMask=pixi.Texture.from(canvas)
        }
        addGeometry(scenery,scanned.cards.attributes,leafMask,true)
      }
      addGeometry(car,scanned.model.attributes)
    }
    if(actor.actor)actor.actor.avatar.visible=false
    if(scenery.parent!==host.model)host.model.addChild(scenery)
    if(car.parent!==actor.model)actor.model.addChild(car)
  }
  function drawMap(){
    const host=stage.part(worldID),vehicle=stage.part(vehicleID)
    host.unit.zIndex=-100000
    const g=host.graphic
    g.clear()
    if(!host.sheet){
      host.sheet=new pixi.Sprite(terrain)
      host.sheet.width=host.sheet.height=scanned.size
      host.sheet.position.set(-scanned.size/2-scanned.origin[0],-scanned.size/2-scanned.origin[1])
      host.unit.addChildAt(host.sheet,0)
    }
    for(const [x,z,w,h,color] of scanned.landscape.marks){
      if(!editing)break
      g.rect(x,z,w,h).fill({color,alpha:.18}).stroke({width:.025,color:0x94e3d8,alpha:.42})
    }
    vehicle.graphic.clear().ellipse(0,.12,1.45,.83).fill({color:0x092b38,alpha:.23})
      .roundRect(-1.36,-.73,2.72,1.46,.33).fill(0xffb02d).stroke({width:.08,color:0x55282e})
      .roundRect(-.67,-.58,1.28,1.16,.19).fill(0x204353)
      .poly([1.67,0,1.11,-.4,1.11,.4]).fill(0xffffff)
  }
  function refresh(fit=false){
    doc=JSON.parse(engine.authored())
    layout=engine.layout()
    if(selection!==undefined&&!doc.nodes.find(n=>n.id===selection))selection=undefined
    const nodes=[...doc.nodes,
        {id:worldID,kind:'group',name:'Host geometry',visible:true},
        {id:vehicleID,kind:'spawn',name:'Live vehicle',visible:true}]
    const buffers=liveRows=new Float32Array(nodes.length*stride)
    buffers.set(layout)
    assign(buffers.subarray(layout.length),doc.nodes.length,vec(),identity)
    const live=driver.pose()
    assign(buffers.subarray(layout.length+stride),doc.nodes.length+1,fit?vec():live.position,live.rotation)
    scenery?.parent?.removeChild(scenery)
    car?.parent?.removeChild(car)
    stage.reset({...doc,nodes,ground:false,theme:'studio'},buffers,fit)
    if(fit)stage.adjustZoom(.34)
    drawMap();attachMeshes();stage.render()
    tools.render(doc,selection)
  }
  async function prepare(){
    if(stage&&tools)return
    if(preparing)return preparing
    preparing=(async()=>{
      const [api,adapter,builder,raw,manifest,graphics,three]=await Promise.all([
        import('/mw_scene.js'),import('/adapter.mjs'),import('/creator.mjs'),request('scene.json'),request('assets.json'),import('pixi.js'),import('@pixi/3d')
      ])
      await api.default()
      pixi=graphics;d=three
      source=JSON.stringify(raw)
      engine=new api.SceneEditor(source)
      await driver.projectionTextures()
      scanned=driver.snapshot()
      stage=await adapter.createProjection($('stage'),manifest,notice)
      terrain=await pixi.Assets.load(scanned.map)
      const facade={...stage,pick:(x,y)=>{const hit=stage.pick(x,y);return hit?.node.id>0?hit:undefined}}
      tools=builder.createTools({host:$('creator'),stage:facade,manifest,notify:notice,
        saveKey:'mw-embedded/1/'+driver.revision+'/'+raw.name,original:source,active:()=>editing,
        engine:()=>engine,selected,select,refresh,
        replace:raw=>{
          const replacement=new api.SceneEditor(raw)
          engine.free();engine=replacement;selection=undefined;refresh(true)
        }})
      refresh(true)
    })()
    try{await preparing}finally{preparing=null}
  }
  function applyMode(next){
    mode=next==='native'?'native':stage.changeMode(next)
    const native=mode==='native'
    $('stage').classList.toggle('off',native)
    $('readout').hidden=native||editing
    if(!native){
      attachMeshes()
      $('projection').textContent=({map:'2D',iso:'Iso',world:'3D'})[mode]+' · '+stage.renderer
    }
    for(const b of buttons)b.setAttribute('aria-pressed',String(mode===b.dataset.view))
    if(!editing)frame.contentWindow.focus()
  }
  async function switchMode(next){
    if(next==='native'&&editing)return
    if(next!=='native')await prepare()
    applyMode(next)
    if(!editing&&!document.hidden)visible(true)
  }
  function toggleEditor(value){
    editing=value
    if(!editing)tools?.stop?.()
    $('game').toggleAttribute('data-editing',editing)
    $('creator').hidden=!editing
    $('create').textContent=editing?'Test drive':'Build'
    buttons[0].disabled=editing
    if(stage)stage.editing(editing)
    if(stage)drawMap()
    $('readout').hidden=mode==='native'||editing
    visible(!editing&&!document.hidden)
  }
  function end(){
    driver.apply(null)
    testing=false
    $('clear').hidden=true
    if(stage)refresh(false)
  }
  async function build(){
    if(!editing){
      await prepare()
      end()
      toggleEditor(true)
      applyMode(mode==='native'?'iso':mode)
      notice('Drive paused. Place objects here or open an existing map.')
    }else{
      const inputs=new Map()
      $('create').disabled=true
      try{
        for(const [i,n] of doc.nodes.entries())if(n.kind==='asset'&&layout[i*stride+1]&&!inputs.has(n.asset_id)){
          if(!stage.media)throw Error('Repackage the map with the current editor before testing a model.')
          inputs.set(n.asset_id,await stage.media.get(n))
        }
        await driver.apply(doc,layout,inputs,frame=>engine.playback_frame(frame))
      }finally{$('create').disabled=false}
      testing=true
      $('clear').hidden=false
      toggleEditor(false)
      applyMode('native')
      notice(doc.nodes.some(n=>n.components?.interaction||['npc','enemy'].includes(n.kind))?
        'Test drive active. Character interactions play in the standalone map only.':
        'Test drive active. Your local objects use the live game renderer and physics.')
    }
  }
  function fail(error){
    notice('Workshop preview stopped. '+String(error),6500)
    try{end()}catch{}
    toggleEditor(false)
    applyMode('native')
  }
  const run=fn=>async()=>{try{await fn()}catch(error){fail(error)}}
  for(const b of buttons)b.onclick=run(()=>switchMode(b.dataset.view))
  $('create').onclick=run(build)
  $('clear').onclick=run(()=>{end();applyMode('native');notice('Local objects removed.')})
  document.addEventListener('visibilitychange',()=>visible(!document.hidden&&!editing))
  function tick(now){
    requestAnimationFrame(tick)
    if(lastTime>0&&now>lastTime){
      intervals.push(now-lastTime)
      if(intervals.length>240)intervals.shift()
    }
    lastTime=now
    if(mode==='native'||editing||!stage)return
    if(!driver.canProject()){applyMode('native');return}
    try{
      const current=driver.pose()
      if(Math.hypot(current.position[0]-scanned.center[0],current.position[2]-scanned.center[1])>22){
        clearMeshes();scanned=driver.snapshot();drawMap();attachMeshes()
      }
      const [cx,cy,cz]=current.position
      const rows=liveRows
      rows.set(testing?driver.layout()??layout:layout)
      assign(rows.subarray(layout.length),doc.nodes.length,[-cx,0,-cz],identity)
      assign(rows.subarray(layout.length+stride),doc.nodes.length+1,[0,cy,0],current.rotation)
      const moving=testing?driver.movement():[]
      for(const [index,p,q] of moving){
        assign(rows.subarray(stride*index),index,p,q,doc.nodes[index].transform.scale)
      }
      for(let i=0;i<doc.nodes.length;i++){
        const offset=stride*i
        if(!doc.nodes[i].parent){rows[offset+2]-=cx;rows[offset+4]-=cz}
        rows[offset+24]-=cx;rows[offset+26]-=cz
      }
      stage.frame(rows,[],testing?current.playTime:current.elapsed)
      const unit=stage.part(vehicleID).unit
      unit.scale.x=Math.abs(unit.scale.x)
      frames++
      if(now-prior>200){
        $('speed').textContent=Math.round(current.speed*3.6)+' km/h'
        $('placed').textContent=doc.nodes.length+' local · '+scanned.landscape.meshes+' scene meshes'
        prior=now
      }
      if(stage.mode()!==mode)applyMode(stage.mode())
    }catch(error){fail(error)}
  }
  requestAnimationFrame(tick)
  window.render_game_to_text=()=>{
    const sorted=[...intervals].sort((a,b)=>a-b)
    const pct=p=>sorted[Math.floor((sorted.length-1)*p)]??0
    return JSON.stringify({schema:'mw-embedded/1',mode,editing,testing,frames,renderer:stage?.renderer,
      frame_ms:{samples:sorted.length,median:pct(.5),p95:pct(.95)},live:driver.pose(),selection,
      visible_meshes:scanned?.landscape.meshes,vehicle_meshes:scanned?.model.meshes,
      painted_meshes:scanned?scanned.landscape.painted+scanned.model.painted:0,leaf_clusters:scanned?.cards.meshes,
      nodes:doc?.nodes.map(n=>({id:n.id,name:n.name,position:n.transform.position})),
      projected:mode==='native'?undefined:stage?.positions().filter(p=>p.id>0)})
  }
  frame.contentWindow.focus()
}
window.addEventListener('mw-game-ready',event=>{
  if(event.detail?.frame===frame.contentWindow)attach(event.detail.driver).catch(error=>notice(String(error),0))
})
frame.src='/flagship/free-roam/workshop.html'
