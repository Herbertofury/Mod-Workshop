// Projection-only adapter. The WASM module owns validation, hierarchy, movement and collision.
import { Application, Assets, Container, Graphics, RendererType, Sprite } from 'pixi.js'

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
  const textures = new Map()
  const assetData = new Map()
  const missing = new Set()
  const mapTiles = new Container()
  const mapUnits = new Container()
  const selection = new Graphics()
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
  for(const asset of manifest.assets) {
    const path=asset.path
    if (!path || !/^assets\/[a-f0-9]{64}\/[^/\\]+$/.test(path) || path.split('/')[1]!==asset.id) continue
    assetData.set(asset.id,{...asset,src:'./'+path.split('/').map(encodeURIComponent).join('/')})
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

  function sailor(root) {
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
    mesh(avatar,'cylinder',0xee6843,0,.77,0,.59,.56,.49)
    mesh(avatar,'cylinder',0xffcf61,0,.84,0,.61,.09,.52)
    cube(avatar,0x1b4451,0,.83,-.29,.4,.47,.2)
    mesh(avatar,'sphere',0xffbd8b,0,1.28,0,.69,.62,.66)
    mesh(avatar,'sphere',0x2a262b,0,1.31,-.13,.72,.65,.51)
    for(const x of [-.129,.129]) mesh(avatar,'sphere',0x29262c,x,1.3,.296,.07,.093,.055)
    mesh(avatar,'sphere',0xffbb3f,0,1.52,0,.76,.39,.8)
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
    if(n.kind==='spawn') p.actor=sailor(g)
    else if(n.kind==='objective') {
      mesh(g,'bell',0xffaf23,0,0,0,1,.71,1)
      mesh(g,'sphere',0xffcd42,0,.29,0,.56,.35,.56)
      mesh(g,'cylinder',0xffd05b,0,-.34,0,1.15,.12,1.15)
      mesh(g,'sphere',0xc95122,0,-.47,0,.33,.29,.33)
      mesh(g,'ring',0xffbb34,0,.49,0,.55,.44,.56)
    } else if(n.kind==='light') {
      model.addChild(new d.PointLight({color:rgb(n.color),intensity:9,range:12}))
      mesh(g,'sphere',0xffeda6,0,0,0,.3,.3,.3)
    } else if(n.kind==='camera') cube(g,0x334859,0,0,0,.4,.25,.25)
    else if(n.kind!=='group') {
      p.proxy=cube(g,rgb(n.color),0,0,0,1,1,1)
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
    if (n.kind==='spawn') {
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
    mapUnits.addChild(unit)
    if(n.kind==='asset') renderAsset(p)
  }
  async function renderAsset(p){
    const asset=assetData.get(p.node.asset_id)
    if(!asset || asset.sha256!==p.node.sha256) return showProxy(p.node.name)
    const raster=/\.(png|jpe?g|webp)$/i.test(asset.path)
    const meshAsset=/\.(glb|gltf)$/i.test(asset.path)
    if(!raster && !meshAsset) return showProxy(p.node.name)
    if(!raster && !p.shape) return
    try {
      if (!textures.has(asset.id)) textures.set(asset.id,Assets.load(asset.src))
      const resource=await textures.get(asset.id)
      if (p.revision!==revision) return
      if (raster && p.unit && !p.sprite) {
        p.sprite=new Sprite(resource)
        p.sprite.anchor.set(.5)
        p.sprite.width=1; p.sprite.height=1
        p.graphic.visible=false
        p.unit.addChild(p.sprite)
      }
      if(p.shape && !p.loaded){
        if (meshAsset) {
          p.shape.addChild(d.Model3D.from(resource,{castShadow:true,receiveShadow:true}))
          p.proxy.visible=false
        } else {
          p.material=new d.Material3D({baseColorTexture:resource})
          p.proxy.material=p.material
        }
        p.loaded=true
      }
      render()
    } catch { showProxy(p.node.name) }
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
    for(const part of parts) {part.material?.destroy();part.unit.destroy({children:true})}
    byId.clear()
    completed.clear()
    parts=doc.nodes.map(node=>({node,revision}))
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
    zoom=1;pan=[0,0]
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
      const aim={x:x-margin*.5/pixels,y:.25-bottom*.52/pixels,z}
      if(mode==='iso'){
        camera.useOrthographic(span*1.12,.1,500)
        camera.position.set(aim.x+12,aim.y+12.75,z+12)
      }else{
        camera.usePerspective(40,.1,500)
        const distance=span/Math.tan(20*Math.PI/180)/aspect*1.13
        camera.position.set(aim.x+distance*.23,aim.y+distance*.64,z+distance*.738)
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
        if(edit&&selected===p.node.id){
          selection.rect(p.x-p.w*.5-.08,p.z-p.h*.5-.08,p.w+.16,p.h+.16).stroke({width:.045,color:0xfffc8a})
          if(indicator){
            indicator.visible=true
            indicator.position.set(p.x,p.y+.07,p.z)
            indicator.scale.set(p.w+1,p.h+1,.4)
          }
        }
      }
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
  canvas.addEventListener('wheel',ev=>{
    ev.preventDefault();adjustZoom(Math.exp(-ev.deltaY*.001))
  },{passive:false})
  return {
    canvas,renderer,reset,frame,render,changeMode,adjustZoom,pick,unproject,
    preview(layout){applyRows(layout);render()},
    part:id=>byId.get(id),mode:()=>mode,player:()=>walker,goals:goalParts,
    select(id){selected=id;render()},
    editing(value){edit=value;render()},
    positions(){return parts.filter(p=>p.visible).map(p=>{
      const screen=screenPosition(p)
      return {id:p.node.id,kind:p.node.kind,x:p.x,y:p.y,z:p.z,screen:screen&&[screen.x,screen.y]}
    })},
    destroy(){resizeObserver.disconnect();app.destroy({removeView:true},{children:true})}
  }
}
