// Projection-only adapter. The WASM module owns validation, hierarchy, movement and collision.
import { Application, Container, Graphics, RendererType, Sprite } from 'pixi.js'
import { createMedia, instantiate, seek, surfaceOptions } from './media.mjs'

const STRIDE = 28
const origin = { x: 0, y: 0, z: 0 }
const rgb = c => (c[0] << 16) + (c[1] << 8) + c[2]
const point = ([x,y,z]) => ({x,y,z})
const isGraphic = kind => !['light','group','camera'].includes(kind)
const drawBell = g => g.circle(0,0,0.75).fill(0xb25b25)
  .circle(0,0,0.65).fill(0xffb632).circle(-0.16,-0.17,0.3).fill(0xffeb8e)

export async function createProjection(host, manifest, notify) {
  // Registration happens before Application.init, even on the WebGL fallback path.
  let d
  try { d = await import('@pixi/3d') } catch { notify('3D is unavailable. Using the top-down map.') }
  const app = new Application()
  await app.init({
    resizeTo: host, autoStart: false, antialias: true, autoDensity: true,
    resolution: window.devicePixelRatio, background: 0x62c0c5,
    preference: navigator.gpu ? ['webgpu','webgl','canvas'] : ['webgl','canvas'],
  })
  host.appendChild(app.canvas)
  app.canvas.setAttribute('aria-label','Playfield')
  const renderer = app.renderer.type===RendererType.WEBGPU?'WebGPU':
    app.renderer.type===RendererType.WEBGL?'WebGL':'Canvas'
  const map = new Container()
  app.stage.addChild(map)
  const media=createMedia(manifest)
  const missing = new Set()
  const mapTiles = new Container()
  const mapUnits = new Container()
  const selection = new Graphics()
  const axes=new Graphics()
  app.stage.addChild(axes)
  let tool='position',localAxes=false,handles=[],yaw=.302,pitch=.694,aimY=.25
  let marked=new Set()
  const grid = new Graphics()
  map.addChild(mapTiles, grid, mapUnits, selection)
  const patterns = ['Pier','Seaward rail','Landward rail','Near mooring','Far mooring','Bell plinth']
  let view, shapes, materials, objects, indicator, sky, worldReady=false
  let edit=false, mode='map', zoom=1, focus=[0,0], radius=9, selected, revision=0, clock=0
  let parts=[], byId=new Map(), completed=new Set(), walker, facing=1, stride=0
  let pan=[0,0], busy=false, harbor=false, ground=true, studioFloor
  const goalParts=()=>parts.filter(p=>p?.visible && p.node.kind==='objective')
  const showProxy=label=>{
    missing.add(label)
    notify('Box preview for '+[...missing].join(', ')+'. Original files stay in the package.')
  }
  function mesh(root,kind,color,x,y,z,w,h,depth,tilt=0) {
    if (!materials.has(color)) materials.set(color,new d.Material3D({baseColor:color,roughness:.8,metallic:0}))
    const m=new d.Mesh3D({geometry:shapes[kind],material:materials.get(color),castShadow:true,receiveShadow:true})
    m.position.set(x,y,z)
    m.scale.set(w,h,depth)
    if (tilt) m.rotation.z=tilt
    root.addChild(m)
    return m
  }
  const cube=(...args)=>mesh(args[0],'cube',...args.slice(1))
  function landscape() {
    // Scenery is decorative. Collisions come only from the map document.
    sky=new d.Container3D()
    view.root.addChild(sky)
    const water=cube(sky,0x41b2ba,0,-.49,0,500,.2,500)
    water.castShadow=false
    let seed=33139
    const noise=()=>((seed=(Math.imul(seed,1664525)+1013904223)>>>0)/4294967296)
    for(let i=0;i<112;i++){
      const x=(noise()-.5)*36,z=(noise()-.5)*26
      if(Math.abs(z)<2.65 && Math.abs(x)<7.5) continue
      const glint=cube(sky,i%4?0x78d1cf:0xc7ede2,x,-.371,z,noise()*.7+.14,.015,.037)
      glint.castShadow=false
    }
    for(const [x,z,s] of [[-8,-6,1.15],[8.7,-5.1,.98],[-10,3,.7],[8.2,6.5,.65]]){
      mesh(sky,'sphere',0xf3cd90,x,-.61,z,s*5,1.5,s*3.2)
      mesh(sky,'sphere',0x7fc186,x-.25,-.38,z-.2,s*3.9,1.25,s*2.6)
      for(const [dx,dz,h] of [[-.72,.24,1.35],[.16,0,1.92],[.8,-.3,1.23]]){
        const tx=x+dx*s,tz=z+dz*s
        cube(sky,0x774c40,tx,.49,tz,.16,.95,.16)
        mesh(sky,'cone',0x177366,tx,.62+h*.34,tz,h*.8,h,h*.8)
        mesh(sky,'cone',0x359568,tx,.92+h*.39,tz,h*.66,h*.85,h*.66)
      }
    }
    for(const [x,z,s] of [[-4.4,-5,.75],[5.8,4.6,.95],[-6,6.1,.56]]){
      mesh(sky,'boat',0xf05f40,x,-.14,z,1.75*s,.4,.84*s)
      cube(sky,0xf4d5a7,x,.84*s,z,.048,2*s,.05)
      const sail=mesh(sky,'cone',0xfff4dc,x+.19*s,.96*s,z+.035,.87*s,1.5*s,.096,.18)
      sail.rotation.y=.3
      cube(sky,0xe14333,x-.19*s,1.7*s,z,.4*s,.21*s,.04)
    }
  }
  function setup3d() {
    if(!d || renderer==='Canvas') return false
    if(worldReady) return true
    view = new d.View3D({
      autoResize:true,background:0x83cfd0,
      environment:{skyColor:0xfff9ea,groundColor:0x8faec0,intensity:1.35},
    })
    app.stage.addChild(view)
    app.stage.addChild(axes)
    shapes={
      cube:new d.CubeGeometry(),
      cylinder:new d.CylinderGeometry({radiusTop:.5,radiusBottom:.5,height:1,radialSegments:16}),
      bell:new d.CylinderGeometry({radiusTop:.26,radiusBottom:.5,height:1,radialSegments:16}),
      boat:new d.CylinderGeometry({radiusTop:.5,radiusBottom:.33,height:1,radialSegments:10}),
      sphere:new d.SphereGeometry({radius:.5,widthSegments:14,heightSegments:10}),
      cone:new d.ConeGeometry({radius:.5,height:1,radialSegments:9}),
      ring:new d.TorusGeometry({radius:.37,tube:.11,radialSegments:8,tubularSegments:20}),
    }
    materials=new Map()
    const key=new d.DirectionalLight({color:0xffecd1,intensity:2.3,castShadow:true})
    key.position.set(-6,10,4)
    key.lookAt(origin)
    view.root.addChild(key)
    landscape()
    studioFloor=cube(view.root,0xbad6c9,0,-.22,0,500,.4,500)
    studioFloor.castShadow=false
    indicator=mesh(view.root,'ring',0xe9ff67,0,0,0,1.6,1.6,.36)
    indicator.rotation.x=Math.PI/2
    indicator.visible=false
    worldReady=true
    return true
  }

  function sailor(root,shirt=0xee6843,cap=0xffbb3f) {
    const avatar=new d.Container3D()
    root.addChild(avatar)
    const limbs=[]
    for (const side of [-1,1]) {
      const leg=new d.Container3D()
      leg.position.set(side*.135,.56,0)
      avatar.addChild(leg)
      cube(leg,0x305477,0,-.17,0,.19,.41,.24)
      cube(leg,0x203444,0,-.45,.046,.212,.2,.36)
      const arm=new d.Container3D()
      avatar.addChild(arm)
      arm.position.set(side*.32,.91,0)
      cube(arm,0xff7845,0,-.15,0,.135,.35,.195)
      mesh(arm,'sphere',0xffbb85,0,-.355,0,.17,.19,.2)
      limbs.push({arm,leg,side})
    }
    mesh(avatar,'cylinder',shirt,0,.77,0,.59,.56,.49)
    mesh(avatar,'cylinder',0xffcf61,0,.84,0,.61,.09,.52)
    cube(avatar,0x1b4451,0,.83,-.29,.4,.47,.2)
    mesh(avatar,'sphere',0xffbd8b,0,1.28,0,.69,.62,.66)
    mesh(avatar,'sphere',0x2a262b,0,1.31,-.13,.72,.65,.51)
    for(const x of [-.129,.129]) mesh(avatar,'sphere',0x29262c,x,1.3,.296,.07,.093,.055)
    mesh(avatar,'sphere',cap,0,1.52,0,.76,.39,.8)
    mesh(avatar,'cylinder',0xe35831,0,1.46,.09,.81,.09,.9)
    mesh(avatar,'sphere',0xfff0d4,0,1.72,0,.18,.16,.18)
    return {avatar,limbs}
  }

  function createWorldObject(p) {
    const n=p.node
    const model=new d.Container3D({label:n.name})
    p.model=model
    const g=new d.Container3D()
    model.addChild(g)
    p.shape=g
    if(p.particles){
      p.flares=Array.from({length:16},()=>{
        const flare=mesh(g,'sphere',p.particleColor,0,0,0,.08,.08,.08)
        flare.castShadow=false
        return flare
      })
    }
    if(n.kind==='spawn') p.actor=sailor(g)
    else if(n.kind==='npc'||n.kind==='enemy'){
      p.actor=sailor(g,rgb(n.color),n.kind==='npc'?0x75e4d0:0x843c5c)
      p.actor.avatar.rotation.y=-.55
    }
    else if(n.kind==='objective') {
      mesh(g,'bell',0xffaf23,0,0,0,1,.71,1)
      mesh(g,'sphere',0xffcd42,0,.29,0,.56,.35,.56)
      mesh(g,'cylinder',0xffd05b,0,-.34,0,1.15,.12,1.15)
      mesh(g,'sphere',0xc95122,0,-.47,0,.33,.29,.33)
      mesh(g,'ring',0xffbb34,0,.49,0,.55,.44,.56)
    } else if(n.kind==='light') {
      p.lamp=new d.PointLight({color:rgb(n.color),intensity:9,range:12,...n.components?.light})
      model.addChild(p.lamp)
      mesh(g,'sphere',0xffeda6,0,0,0,.3,.3,.3)
    } else if(n.kind==='camera') cube(g,0x334859,0,0,0,.4,.25,.25)
    else if(n.kind!=='group') {
      const shape=n.components?.collider
      p.proxy=mesh(g,shape==='sphere'?'sphere':shape==='cylinder'?'cylinder':'cube',rgb(n.color),0,0,0,1,1,1)
      if(shape==='capsule'){
        const [x,y,z]=n.transform.scale,r=Math.min(x,y,z)*.5
        p.ownedShape=new d.CapsuleGeometry({radius:r,height:y,radialSegments:16})
        p.proxy.geometry=p.ownedShape
        p.proxy.scale.set(1/x,1/y,1/z)
      }
      if(n.components?.material&&n.kind!=='asset'){
        p.material=new d.Material3D(surfaceOptions(n.components.material))
        p.proxy.material=p.material
      }
      if(n.kind==='asset') renderAsset(p)
      if(harbor&&n.name==='Pier'){
        for(let i=0;i<34;i++){
          const x=(i+.5)/34-.5
          cube(g,[0xc88758,0xd29660,0xc78655,0xcf935b][i%4],x,.47,0,.028,.095,1)
        }
      } else if(harbor&&patterns.slice(1,3).includes(n.name)){
        cube(g,0xffdb9b,0,.473,0,1,.13,1.15)
        for(let i=0;i<9;i++){
          const x=i/8-.5
          cube(g,0x975940,x,0,0,.017,1.7,1.35)
          cube(g,0xffdea4,x,.84,0,.018,.16,1.42)
        }
      } else if(harbor&&n.name==='Bell plinth'){
        cube(g,0x58baac,0,.455,0,1.04,.14,1.04)
        cube(g,0xf4c769,0,-.1,0,1.01,.08,1.01)
      }
    }
  }
  function createMapObject(p) {
    const n=p.node
    const unit=new Container()
    const g=new Graphics()
    unit.addChild(g)
    if(n.kind==='npc'||n.kind==='enemy'){
      g.circle(0,0,.44).fill(rgb(n.color)).stroke({width:.08,color:0xffffff})
        .roundRect(-.06,-.29,.12,.32,.05).fill(0xffffff).circle(0,.17,.063).fill(0xffffff)
    }else if (n.kind==='spawn') {
      g.ellipse(0,.11,.38,.33).fill({color:0x20404f,alpha:.42})
        .roundRect(-.24,-.32,.48,.61,.15).fill(0x14384b)
        .circle(.05,-.05,.31).fill(0xf3643d)
        .roundRect(.18,-.265,.24,.44,.09).fill(0xffbb55)
        .circle(-.03,-.05,.235).fill(0xffcf5f)
        .circle(-.07,-.09,.072).fill(0xfff6d8)
    } else if(n.kind==='objective') drawBell(g)
    else if(n.kind==='light') g.circle(0,0,.22).fill(0xffda54)
    else if(n.kind==='camera') g.rect(-.19,-.14,.38,.28).fill(0x213e4b)
    else if(n.kind!=='group') {
      g.roundRect(-.5,-.5,1,1,.016).fill(harbor&&n.name==='Pier'?0xdb995d:rgb(n.color))
      if(harbor&&n.name==='Pier'){
        for(let i=1;i<34;i++)g.rect(i/34-.5,-.5,.0014,1).fill(0xb06e48)
      }
      if(harbor&&n.name==='Bell plinth')g.rect(-.46,-.46,.92,.92).fill(0x60bcab)
    }
    p.unit=unit
    p.graphic=g
    if(n.components?.material){
      unit.alpha=n.components.material.opacity
      if(n.kind==='asset')unit.tint=rgb(n.components.material.tint)
    }
    if(p.particleColor){
      p.particles=new Graphics()
      unit.addChild(p.particles)
    }
    mapUnits.addChild(unit)
    if(n.kind==='asset') renderAsset(p)
  }
  async function renderAsset(p){
    try {
      const input=await media.get(p.node)
      const {raster,resource}=input
      if (p.revision!==revision) return
      p.media=input
      if (raster && p.unit && !p.sprite) {
        p.sprite=new Sprite(resource)
        p.sprite.anchor.set(.5)
        p.sprite.width=1; p.sprite.height=1
        p.graphic.visible=false
        p.unit.addChild(p.sprite)
      }
      if(p.shape && !p.loaded){
        instantiate(d,p,input)
        p.loaded=true
      }
      render()
    } catch(error) {
      if(p.revision===revision)showProxy(p.node.name+' ('+(error.message||error)+')')
    }
  }

  function waterMap() {
    const sea=new Graphics()
    for(let i=0;i<130;i++){
      const x=((i*17.127)%32)-16,z=((i*7.141)%20)-10
      sea.roundRect(x,z,.21+(i%5)*.11,.037,.018).fill({color:0xd2faf0,alpha:.32})
    }
    for(const [x,z] of [[-4.4,-5],[5.8,4.6],[-6,6.1]]){
      sea.ellipse(x,z,.78,.29).fill(0xe95836).ellipse(x,z,.66,.21).fill(0xffedbb)
        .poly([x-.33,z+.18,x,z-.42,x+.49,z+.18]).fill(0xfffaf0)
    }
    for(const [x,z] of [[-8,-6],[8.7,-5.1],[-10,3],[8.2,6.5]]){
      sea.ellipse(x,z,2.1,1.18).fill(0xefcf91).ellipse(x,z,1.82,.99).fill(0x82c881)
      for(const sign of [-1,0,1])sea.circle(x+.86*sign,z+sign*.2,.47).fill(0x207565).circle(x+.86*sign-.03,z+sign*.2-.1,.34).fill(0x379471)
    }
    mapTiles.addChild(sea)
    for(let i=-25;i<=25;i++)grid.moveTo(i,-25).lineTo(i,25).moveTo(-25,i).lineTo(25,i)
    grid.stroke({width:.011,color:0xedfff0,alpha:.45})
  }
  waterMap()

  function rebuild3d() {
    if(!worldReady)return
    if(objects){view.root.removeChild(objects);objects.destroy({children:true})}
    objects=new d.Container3D()
    view.root.addChild(objects)
    for(const p of parts)createWorldObject(p)
    for(const p of parts)(byId.get(p.node.parent)?.model||objects).addChild(p.model)
    for(const p of parts) synchronize(p,p.pose)
  }
  function synchronize(p,row) {
    const n=p.node
    p.pose=row
    p.visible=!!row[1]
    p.x=row[24]; p.y=row[25]; p.z=row[26]
    const w=Math.hypot(row[12],row[13],row[14])
    const h=Math.hypot(row[20],row[21],row[22])
    p.w=w;p.h=h
    p.unit.position.set(p.x,p.z)
    p.unit.scale.set(w,h)
    p.unit.rotation=Math.atan2(row[14],row[12])
    p.unit.zIndex=n.kind==='spawn'?100000:n.kind==='objective'?90000:p.y
    if(p.model){
      p.model.position.set(row[2],row[3],row[4])
      p.model.quaternion.set(row[5],row[6],row[7],row[8])
      p.model.scale.set(row[9],row[10],row[11])
    }
  }
  function applyRows(data) {
    for(let i=0;i<data.length;i+=STRIDE) {
      const row=data.subarray(i,i+STRIDE)
      synchronize(parts[row[0]],row)
    }
  }
  function reset(doc,layout,fit=true){
    revision++
    harbor=doc.theme==='harbor'
    ground=doc.ground
    mapTiles.visible=harbor
    app.renderer.background.color=harbor?0x62c0c5:0x87abae
    for(const part of parts) {
      part.material?.destroy();part.unit.destroy({children:true})
      part.ownedShape?.destroy()
      for(const m of part.overrides||[])m.destroy()
    }
    clock=0
    byId.clear()
    completed.clear()
    let emitters=0
    parts=doc.nodes.map(node=>{
      const type=node.components?.particles
      const particleColor=type&&emitters++<128?({embers:0xff822e,fireflies:0xfff9ad,snow:0xffffff})[type]:undefined
      return {node,revision,particleColor}
    })
    if(emitters>128)notify('This viewport previews the first 128 particle emitters.')
    for(const p of parts){byId.set(p.node.id,p);createMapObject(p)}
    applyRows(layout)
    mapUnits.sortableChildren=true
    walker=parts.filter(p=>p.node.kind==='spawn'&&p.visible).sort((a,b)=>a.node.id-b.node.id)[0]
    facing=1; stride=0
    if(fit) fitMap()
    if(worldReady)rebuild3d()
    render()
  }
  function fitMap() {
    const visible=parts.filter(p=>p.visible&&isGraphic(p.node.kind))
    if (!visible.length){focus=[0,0];radius=9}
    else {
      let x1=Infinity,z1=Infinity,x2=-Infinity,z2=-Infinity
      for(const p of visible) {
        x1=Math.min(x1,p.x-p.w/2);z1=Math.min(z1,p.z-p.h/2)
        x2=Math.max(x2,p.x+p.w/2);z2=Math.max(z2,p.z+p.h/2)
      }
      focus=[(x1+x2)/2,(z1+z2)/2]
      radius=Math.max(6,(x2-x1)*.61,(z2-z1)*.82)
    }
    zoom=1;pan=[0,0];yaw=.302;pitch=.694;aimY=.25
  }
  function resize(){
    const {width,height}=app.screen
    const panel=edit?document.querySelector('#creator').getBoundingClientRect():null
    const drawer=edit&&width<=570
    const margin=panel&&!drawer?panel.right:0
    const bottom=drawer?Math.max(0,height-panel.top-65):0
    const widthAvailable=width-margin
    const aspect=width/height
    const span=radius*Math.max(1,aspect*.65,width/Math.max(widthAvailable,100))/zoom
    const pixels=width/(span*2)
    const x=focus[0]+pan[0],z=focus[1]+pan[1]
    map.scale.set(pixels)
    map.position.set(width/2+margin/2-x*pixels,(height-bottom)/2-z*pixels+10)
    if(view && mode!=='map'){
      const camera=view.camera
      const aim={x:x-margin*.5/pixels,y:aimY-bottom*.52/pixels,z}
      if(mode==='iso'){
        camera.useOrthographic(span*1.12,.1,500)
        camera.position.set(aim.x+12,aim.y+12.75,z+12)
      }else{
        camera.usePerspective(40,.1,500)
        const distance=span/Math.tan(20*Math.PI/180)/aspect*1.13
        const run=distance*Math.cos(pitch)
        camera.position.set(aim.x+run*Math.sin(yaw),aim.y+distance*Math.sin(pitch),z+run*Math.cos(yaw))
      }
      camera.lookAt(aim)
    }
  }
  function render(){
    if(busy)return
    busy=true
    try{
      resize()
      if(sky)sky.visible=harbor
      if(studioFloor)studioFloor.visible=!harbor&&ground
      grid.visible=edit
      selection.clear()
      if(indicator)indicator.visible=false
      for(const p of parts){
        const kind=p.node.kind
        const show=p.visible&&!completed.has(p.node.id)&&
          (edit || (kind!=='camera' && kind!=='light' && (kind!=='spawn'||p===walker)))
        p.unit.visible=show
        if(p.model){
          p.model.visible=p.visible
          p.shape.visible=show
        }
        if(!show)continue
        seek(p,clock)
        if(p.particles){
          const kind=p.node.components.particles
          const t=clock*(kind==='embers'?.64:kind==='snow'?.33:.26)
          p.particles.clear()
          for(let i=0;i<16;i++){
            const a=i*2.39996+p.node.id*.6
            const f=(t+i*.618)%1
            const r=.38+.38*Math.cos(8*a)+f*.35
            const size=.037+.068*Math.sin(f*Math.PI)
            const x=Math.cos(a+t)*r,z=Math.sin(a+t)*r
            const y=kind==='fireflies'?.7+Math.sin(a+t*4)*.29:kind==='snow'?2.4-f*2.15:.25+f*1.7
            if(p.flares){
              p.flares[i].position.set(x,y,z)
              p.flares[i].scale.set(size,size,size)
            }
            if(mode==='map')p.particles.circle(x,z-y*.12,size*.55).fill(p.particleColor)
          }
        }
        if(kind==='objective'){
          const wave=Math.sin(clock*3+p.node.id)
          p.unit.scale.set(p.w*(1+wave*.07),p.h*(1+wave*.07))
          if(p.shape)p.shape.position.y=wave*.085
        }
        if(p===walker){
          p.unit.scale.x=p.w*facing
          p.unit.position.y=p.z-Math.min(p.y*.34,1)
          if(p.actor){
            p.actor.avatar.rotation.y=facing*.88
            for(const {leg,arm,side} of p.actor.limbs) {
              leg.rotation.x=Math.sin(stride)*.53*side
              arm.rotation.x=-Math.sin(stride)*.48*side
            }
          }
        }
        if(edit&&(selected===p.node.id||marked.has(p.node.id))){
          selection.rect(p.x-p.w*.5-.08,p.z-p.h*.5-.08,p.w+.16,p.h+.16).stroke({width:.045,color:0xfffc8a})
          if(indicator&&selected===p.node.id){
            indicator.visible=true
            indicator.position.set(p.x,p.y+.07,p.z)
            indicator.scale.set(p.w+1,p.h+1,.4)
          }
        }
      }
      gizmos()
      app.render()
    } catch(error){
      if(mode==='map')throw error
      mode='map';map.visible=true
      if(view)view.visible=false
      notify('The 3D view could not render. Switched to 2D. '+error.message)
      app.render()
    } finally {busy=false}
  }
  function changeMode(next) {
    if(next!=='map'){
      try{
        if(!setup3d())throw new Error('No compatible GPU renderer')
        if(!objects)rebuild3d()
      }catch(error){
        notify('Using 2D. '+error.message)
        next='map'
      }
    }
    mode=next
    map.visible=mode==='map'
    if(view)view.visible=!map.visible
    render()
    return mode
  }
  function frame(delta,ids,time){
    const lastX=walker?.x,lastZ=walker?.z
    applyRows(delta)
    if(walker){
      const dx=walker.x-lastX,dz=walker.z-lastZ
      if(Math.abs(dx)>.002)facing=Math.sign(dx)
      const dist=Math.hypot(dx,dz)
      stride=dist>.001?stride+dist*3.8:0
      if(!edit){
        const x=(walker.x-focus[0]),z=(walker.z-focus[1])
        const threshold=radius*.76/zoom
        pan[0]=Math.sign(x)*Math.max(0,Math.abs(x)-threshold)
        pan[1]=Math.sign(z)*Math.max(0,Math.abs(z)-threshold*.54)
      }
    }
    clock=time
    completed=new Set(ids)
    render()
  }
  function screenPosition(p){
    if(mode==='map')return map.toGlobal({x:p.x,y:p.z})
    return view.worldToScreen(point([p.x,p.y,p.z]))
  }
  function gizmos(){
    handles=[]
    axes.clear()
    if(!edit)return
    const p=byId.get(selected)
    for(const id of marked){
      const item=byId.get(id)
      if(!item?.visible||id===selected)continue
      const q=screenPosition(item)
      if(q)axes.circle(q.x,q.y,10).stroke({width:3,color:0xfffe93})
    }
    if(!p?.visible||p.node.locked||!tool)return
    const at=screenPosition(p)
    if(!at)return
    const point=(x,y,z)=>screenPosition({x,y,z})
    const colors=[0xe74d42,0x15a46c,0x3577df]
    for(const axis of [0,1,2]){
      const j=12+axis*4
      const b=Array.from(p.pose.subarray(j,j+3))
      const length=Math.hypot(...b)
      const unit=b.map((v,i)=>localAxes||tool!=='position'?v/length:Number(i===axis))
      const q=point(p.x+unit[0],p.y+unit[1],p.z+unit[2])
      let dx=(q?.x??at.x)-at.x,dy=(q?.y??at.y)-at.y
      if(Math.hypot(dx,dy)<4){dx=0;dy=-Math.max(12,map.scale.x)}
      const pixels=Math.hypot(dx,dy)
      dx/=pixels;dy/=pixels
      const x=at.x+dx*70,y=at.y+dy*70,color=colors[axis]
      for(const [width,ink] of [[6,0xfffdf6],[3,color]]){
        axes.moveTo(at.x,at.y).lineTo(x,y).stroke({width,color:ink})
      }
      if(tool==='scale')axes.rect(x-7,y-7,14,14)
      else if(tool==='rotation')axes.circle(x,y,9)
      else axes.poly([x+dx*9,y+dy*9,x-dx*7-dy*7,y-dy*7+dx*7,x-dx*7+dy*7,y-dy*7-dx*7])
      axes.fill(color).stroke({width:2,color:0xfffdf6})
      if(tool==='rotation')axes.circle(x,y,4).fill(0xfffdf6)
      handles.push({axis,tool,x,y,dx,dy,pixels,unit,id:selected})
    }
    axes.circle(at.x,at.y,5).fill(0x123847).stroke({width:2,color:0xffffff})
  }
  function pick(x,y){
    let best,dist=Infinity
    for(const p of parts){
      if(!p.visible || p.node.kind==='group')continue
      const pt=screenPosition(p)
      if(!pt)continue
      const r=Math.hypot(x-pt.x,y-pt.y)
      if(r<dist && r<Math.max(24,Math.min(84,Math.max(p.w,p.h)*map.scale.x*.4))){
        best=p;dist=r
      }
    }
    return best
  }
  function unproject(x,y,height=0){
    if(mode==='map'){const pos=map.toLocal({x,y});return [pos.x,height,pos.y]}
    const ray=view.screenToRay({x,y})
    const distance=(height-ray.origin.y)/ray.direction.y
    if(distance<0 || !Number.isFinite(distance))return null
    return [ray.origin.x+ray.direction.x*distance,height,ray.origin.z+ray.direction.z*distance]
  }
  function adjustZoom(factor){
    if(factor===0)fitMap()
    else zoom=Math.max(.1,Math.min(zoom*factor,15))
    render()
  }
  const resizeObserver=new ResizeObserver(()=>{app.resize();render()})
  resizeObserver.observe(host)
  const canvas=app.canvas
  let panDrag
  canvas.addEventListener('contextmenu',e=>{if(edit)e.preventDefault()})
  canvas.addEventListener('pointerdown',e=>{
    if(!edit||![1,2].includes(e.button))return
    panDrag={x:e.clientX,y:e.clientY,orbit:mode==='world'&&e.button===2&&!e.shiftKey}
    canvas.setPointerCapture(e.pointerId);e.preventDefault()
  })
  canvas.addEventListener('pointermove',e=>{
    if(!edit||!panDrag)return
    const dx=e.clientX-panDrag.x,dy=e.clientY-panDrag.y
    panDrag.x=e.clientX;panDrag.y=e.clientY
    if(panDrag.orbit){
      yaw-=dx*.009;pitch=Math.min(1.51,Math.max(.06,pitch+dy*.009))
      render()
    }else{
      const rect=canvas.getBoundingClientRect()
      const x=e.clientX-rect.left,y=e.clientY-rect.top
      const before=unproject(x-dx,y-dy),after=unproject(x,y)
      if(!before||!after)return
      pan[0]+=before[0]-after[0];pan[1]+=before[2]-after[2]
      render()
    }
  })
  canvas.addEventListener('lostpointercapture',()=>{panDrag=null})
  canvas.addEventListener('wheel',ev=>{
    ev.preventDefault();adjustZoom(Math.exp(-ev.deltaY*.001))
  },{passive:false})
  return {
    canvas,renderer,reset,frame,render,changeMode,adjustZoom,pick,unproject,media,
    preview(layout,seconds=0){clock=seconds;applyRows(layout);render()},
    part:id=>byId.get(id),mode:()=>mode,player:()=>walker,goals:goalParts,
    gizmo(mode,local){tool=mode;localAxes=local;render()},
    mark(ids){marked=new Set(ids);render()},
    handle:(x,y)=>handles.find(h=>Math.hypot(h.x-x,h.y-y)<15),
    handles:()=>handles.map(({axis,x,y,tool})=>({axis,x,y,tool})),
    center:()=>[focus[0]+pan[0],0,focus[1]+pan[1]],
    surface(x,z){
      let floor=-Infinity
      for(const p of parts){
        if(!p.visible||!['terrain','box','asset'].includes(p.node.kind))continue
        const m=p.pose
        const det=m[12]*m[22]-m[14]*m[20]
        if(Math.abs(det)<1e-6)continue
        const half=Number(m[17]>=0)-.5
        const dx=x-p.x-m[16]*half,dz=z-p.z-m[18]*half
        const u=(dx*m[22]-dz*m[20])/det,v=(dz*m[12]-dx*m[14])/det
        if(Math.abs(u)<=.50001&&Math.abs(v)<=.50001)floor=Math.max(floor,p.y+u*m[13]+half*m[17]+v*m[21])
      }
      return Number.isFinite(floor)?floor:0
    },
    focus(id){
      const p=byId.get(id)
      if(!p)return
      focus=[p.x,p.z];radius=Math.max(2.8,Math.max(p.w,p.h)*2);aimY=p.y
      pan=[0,0];zoom=1;render()
    },
    select(id){selected=id;render()},
    editing(value){edit=value;render()},
    positions(){return parts.filter(p=>p.visible).map(p=>{
      const screen=screenPosition(p)
      return {id:p.node.id,kind:p.node.kind,x:p.x,y:p.y,z:p.z,screen:screen&&[screen.x,screen.y],
        media:p.media&&{...p.media.info,clips:p.media.clips,loaded:!!p.loaded,time:p.playhead,
          override:p.overrides?.length,textured:p.instance?.source?.materials?.filter(m=>m.textures?.baseColor?.width>1).length,
          offset:p.instance?.children?.[0]?.position?.x}}
    })},
    destroy(){resizeObserver.disconnect();media.dispose();app.destroy({removeView:true},{children:true})}
  }
}
