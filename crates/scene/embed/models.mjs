// Use the verified host application's own loader, renderer and resources in its iframe.
// These instance objects are owned by the preview and are disposed on every exit.
import {en as BoxGeometry,or as Mesh,lr as Material,gi as SphereGeometry,gn as CylinderGeometry,
  Sr as PointLight,si as SRGBColorSpace,jn as Group,Ft as texture,L as color,U as float} from '/flagship/free-roam/assets/three.webgpu-Dd8Aybam.js'
import {f as HostMaterial} from '/flagship/free-roam/assets/Game-C2LmNR9t.js'
const rgb=([r,g,b])=>(r<<16)|(g<<8)|b
function surface(m,v){
  if(!v)return
  m.color?.setHex(rgb(v.tint))
  if(rgb(v.emissive))m.emissive?.setHex(rgb(v.emissive))
  m.metalness=v.metallic
  m.roughness=v.roughness
  if(v.opacity<1){
    m.transparent=true
    m.opacity=v.opacity
  }
}
// Free Roam computes the scene lighting and water response in its node material.
// Use the same equations for local additions without creating global lights or
// adding anything to the game's shared palette.
function hostSurface(m) {
  const paint=color(m.color)
  const albedo=m.map?texture(m.map).rgb.mul(paint):paint
  const material=new HostMaterial({
    colorNode:m.emissive?.getHex()?albedo.add(color(m.emissive)):albedo,
    alphaNode:m.map?texture(m.map).a.mul(m.opacity):float(m.opacity),
    transparent:m.transparent,alphaTest:m.alphaTest||.01,side:m.side,
  })
  material.name=m.name
  material.userData.ownedSource=m
  return material
}
function clipPlayer(source,settings){
  if(!settings)return
  const clip=source.animations.find(a=>a.name===settings.name)
  if(!clip)throw Error('Choose an animation present in the model.')
  const channels=clip.tracks.map(track=>{
    const i=track.name.lastIndexOf('.')
    const target=source.scene.getObjectByName(track.name.slice(0,i))
    const key=track.name.slice(i+1)
    if(!target||!['position','scale','quaternion','morphTargetInfluences'].includes(key))throw Error('Unsupported animation channel for the original renderer.')
    const sample=track.createInterpolant()
    return t=>{
      const values=sample.evaluate(t)
      if(key==='morphTargetInfluences'){
        const weights=target.morphTargetInfluences
        if(weights)for(let i=0;i<weights.length;i++)weights[i]=values[i]
      }else target[key].fromArray(values)
    }
  })
  const length=clip.duration
  return seconds=>{
    const value=seconds*settings.rate+settings.offset
    const t=length<=0?0:settings.looping?((value%length)+length)%length:Math.max(0,Math.min(length,value))
    for(const step of channels)step(t)
    return t
  }
}
export function dispose(object) {
  const resources=new Set()
  object.removeFromParent()
  object.traverse(n=>{
    if(n.geometry)resources.add(n.geometry)
    if(n.skeleton)resources.add(n.skeleton)
    if(n.isLight)resources.add(n)
    for(const m of n.material?[n.material].flat().flatMap(m=>[m,...(m.userData.ownedSource?[m.userData.ownedSource]:[])]):[]) {
      for(const v of Object.values(m))if(v?.isTexture)resources.add(v)
      resources.add(m)
    }
  })
  for(const item of resources)item.dispose?.()
}
export function collider(R,node,s) {
  const a=s.x*.5,b=s.y*.5,c=s.z*.5,r=Math.min(a,b,c)
  switch(node.components?.collider){
    case 'sphere':return R.ColliderDesc.ball(r)
    case 'cylinder':return R.ColliderDesc.cylinder(b,Math.min(a,c))
    case 'capsule':return R.ColliderDesc.capsule(b-r,r)
    default:return R.ColliderDesc.cuboid(a,b,c)
  }
}
export async function instance(game,node,input) {
  const props=node.components||{}
  const object=new Group()
  const data={object,models:0,textures:0,skins:0,update:null,clip:null}
  try{
    if(node.kind==='light'){
      object.add(new PointLight(rgb(node.color),props.light?.intensity??9,props.light?.range??12))
    }else if(node.kind==='asset'&&input&&!input.raster){
      const result=await game.resourcesLoader.getLoader('gltf').loadAsync(input.src)
      object.add(result.scene)
      result.scene.traverse(n=>{
        if(!n.isMesh)return
        n.castShadow=true
        n.receiveShadow=true
        data.models++
        if(n.isSkinnedMesh) data.skins++
        for(const m of [n.material].flat()){
          if(m.map)data.textures++
          surface(m,props.material)
        }
        n.material=Array.isArray(n.material)?n.material.map(hostSurface):hostSurface(n.material)
      })
      if(!data.models)throw Error('No visible model geometry found in this file.')
      data.update=clipPlayer(result,props.clip)
      data.clip=data.update?.(0)??null
    }else{
      if(node.kind==='asset'&&!input)throw Error('Open the matching model or image before testing this asset.')
      const shape=props.collider
      const geometry=shape==='sphere'||node.kind==='objective'?new SphereGeometry(.5,18,12):
        shape==='cylinder'?new CylinderGeometry(.5,.5,1,20):new BoxGeometry(1,1,1)
      const material=new Material({color:input?.raster?0xffffff:rgb(node.color)})
      const mesh=new Mesh(geometry,material)
      object.add(mesh)
      if(input?.raster){
        const map=await game.resourcesLoader.getLoader('texture').loadAsync(input.src)
        map.colorSpace=SRGBColorSpace
        material.map=map
        data.textures++
      }
      surface(material,props.material)
      mesh.material=hostSurface(material)
      mesh.receiveShadow=true
      mesh.castShadow=true
    }
    return data
  }catch(e){dispose(object);throw e}
}
