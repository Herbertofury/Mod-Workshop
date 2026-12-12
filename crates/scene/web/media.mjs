// All paths come from the reviewed project manifest. Dropped files stay in this tab.
// Local drafts use their byte digest as a temporary ID and cannot pass a library export.
import {Assets} from 'pixi.js'
const model=/\.(glb|gltf|vrm)$/i
const image=/\.(png|webp|jpe?g)$/i
const hex=bytes=>Array.from(new Uint8Array(bytes),b=>b.toString(16).padStart(2,'0')).join('')
const sha=bytes=>crypto.subtle.digest('SHA-256',bytes).then(hex)
const MAX_LOCAL=32*1024*1024
function guard(test,message){
  if(!test)throw Error(message)
}
function decode(bytes,filename,dependencies) {
  const binary=!/\.gltf$/i.test(filename)
  let raw=bytes
  if(binary){
    const v=new DataView(bytes)
    guard(v.byteLength>=20 && v.getUint32(0,true)===0x46546c67 && v.getUint32(4,true)===2 &&
      v.getUint32(8,true)===bytes.byteLength && v.getUint32(16,true)===0x4e4f534a,'Invalid GLB header')
    const size=v.getUint32(12,true)
    guard(size<=8*1024*1024&&size%4===0&&20+size<=bytes.byteLength,'Unsupported model metadata size')
    raw=new Uint8Array(bytes,20,size)
  }
  const data=JSON.parse(new TextDecoder('utf-8',{fatal:true}).decode(raw))
  guard(data.asset?.version==='2.0' && data.nodes?.length<=16384 &&
    data.meshes?.length<=4096 && (data.images?.length||0)<=128,'Choose a glTF 2.0 model within the editor limits')
  let count=0
  for(const accessor of data.accessors||[]) {
    guard(Number.isSafeInteger(accessor.count)&&accessor.count>0,'Invalid glTF accessor')
    count+=accessor.count
  }
  guard(count<=32000000,'Too many model samples for the live editor')
  const members=new Set(dependencies.map(dep=>dep.path))
  let external=false
  for (const resource of [...(data.buffers||[]),...(data.images||[])]) {
    const uri=resource.uri
    if(uri==null)continue
    if(/^data:(image\/(jpeg|png|webp|avif)|application\/(octet-stream|gltf-buffer));base64,/i.test(uri))continue
    const path=decodeURIComponent(uri)
    guard(!/[:?#\\%\x00-\x1f]/.test(path)&&!path.split('/').some(v=>!v||v==='.'||v==='..')&&members.has(path),
      'A model dependency is outside this package. Drop a self-contained GLB or import the full source into the library.')
    external=true
  }
  const stack=[],seen=new Set()
  for(const scene of data.scenes||[]){
    seen.clear()
    for(const n of scene.nodes||[])stack.push([n,0])
    while(stack.length){
      const [index,depth]=stack.pop()
      guard(Number.isInteger(index)&&data.nodes[index]&&!seen.has(index)&&depth<128,'Invalid or excessively deep glTF hierarchy')
      seen.add(index)
      for(const child of data.nodes[index].children||[])stack.push([child,depth+1])
    }
  }
  guard(!(data.extensionsRequired||[]).includes('KHR_draco_mesh_compression') &&
    !data.meshes.some(m=>m.primitives.some(p=>p.extensions?.KHR_draco_mesh_compression)),
    'Convert Draco to an uncompressed GLB for this offline player.')
  return {binary,external,materials:data.materials?.length||0,images:data.images?.length||0,skins:data.skins?.length||0}
}
export function createMedia(manifest) {
  const assets=new Map(),loaded=new Map(),urls=new Set(),drafts=new Map()
  let draftBytes=0
  for(const a of manifest.assets){
    if(!/^assets\/[a-f0-9]{64}\/[^/\\]+$/.test(a.path)||a.path!=='assets/'+a.id+'/'+a.filename)continue
    const src=new URL(a.path.split('/').map(encodeURIComponent).join('/'),new URL('./',import.meta.url))
    assets.set(a.id,{...a,src:src.href})
  }
  async function local(file) {
    guard(file && file.size>0 && file.size<=MAX_LOCAL && (image.test(file.name)||/\.(glb|vrm)$/i.test(file.name)),
      'Drop one GLB, VRM, PNG, JPEG or WebP up to 32 MB.')
    const bytes=await file.arrayBuffer(),id=await sha(bytes)
    const existing=Array.from(assets.values()).find(a=>a.sha256===id)
    if(existing)return existing
    guard(draftBytes+file.size<=MAX_LOCAL*3&&drafts.size<64,'Local preview storage is full. Save the map and reopen this tab.')
    if(image.test(file.name)){
      const sig=hex(bytes.slice(0,12))
      guard(sig.startsWith('89504e470d0a1a0a')||sig.startsWith('ffd8ff')||
        (sig.startsWith('52494646')&&sig.endsWith('57454250')),'Unsupported image type')
      const bitmap=await createImageBitmap(file)
      const pixels=bitmap.width*bitmap.height
      bitmap.close()
      guard(pixels<=16777216,'Local image exceeds 16 megapixels')
    } else decode(bytes,file.name,[])
    const entry={id,sha256:id,filename:file.name,bytes:file.size,local:true,dependencies:[]}
    drafts.set(id,bytes)
    draftBytes+=file.size
    assets.set(id,entry)
    return entry
  }
  async function prepare(asset){
    const {filename}=asset
    guard(image.test(filename)||model.test(filename),'Choose a web model or image')
    let bytes=drafts.get(asset.id)
    if(!bytes){
      guard(Number.isSafeInteger(asset.bytes)&&asset.bytes>0&&asset.bytes<=128*1024*1024,'Asset exceeds the web package limits')
      const response=await fetch(asset.src,{credentials:'omit',mode:'same-origin',redirect:'error'})
      guard(response.ok,'Packaged asset missing')
      bytes=await response.arrayBuffer()
      guard(bytes.byteLength===asset.bytes && await sha(bytes)===asset.sha256,'The asset no longer matches its pinned hash')
    }
    const raster=image.test(filename)
    const info=raster?{}:decode(bytes,filename,asset.dependencies||[])
    const type=raster?(/\.png$/i.test(filename)?'image/png':/\.webp$/i.test(filename)?'image/webp':'image/jpeg'):
      info.binary?'model/gltf-binary':'model/gltf+json'
    const src=info.external?asset.src:URL.createObjectURL(new Blob([bytes],{type}))
    if(!info.external)urls.add(src)
    const resource=await Assets.load({src,parser:raster?'texture':info.binary?'glb':'gltf'})
    const clips=raster?[]:Object.entries(resource.animations||{}).map(([name,t])=>({name,length:t.duration}))
    return {resource,src,raster,info,clips,filename}
  }
  async function get(node){
    const asset=assets.get(node.asset_id)
    guard(asset && asset.sha256===node.sha256,'Drop the original file again or open the matching asset package')
    if(!loaded.has(asset.id)){
      loaded.set(asset.id,prepare(asset).catch(e=>{loaded.delete(asset.id);throw e}))
    }
    return loaded.get(asset.id)
  }
  return {get,local,assets,dispose(){
    for(const url of urls)URL.revokeObjectURL(url)
    urls.clear();loaded.clear();drafts.clear()
  }}
}
export const rgb=([r,g,b])=>(r<<16)|(g<<8)|b
export function surfaceOptions(m) {
  return m ? {baseColor:rgb(m.tint),roughness:m.roughness,metallic:m.metallic,
    ...(m.opacity<1?{alpha:m.opacity,alphaMode:'blend'}:{}),
    ...(rgb(m.emissive)?{emissive:{color:rgb(m.emissive)}}:{})} : {}
}
export function clipTime(clip,seconds,length) {
  const t=clip.offset+seconds*clip.rate
  return length<=0?0:clip.looping?((t%length)+length)%length:Math.max(0,Math.min(t,length))
}
export function instantiate(d,p,input) {
  const {resource,raster,clips}=input,c=p.node.components||{}
  if(raster){
    p.material=new d.Material3D({baseColorTexture:resource,...surfaceOptions(c.material)})
    p.proxy.material=p.material
    return
  }
  const model=p.instance=new d.Model3D({source:resource,castShadow:true,receiveShadow:true,autoPlay:false})
  p.shape.addChild(model)
  if(c.material){
    p.overrides=[]
    model.materials=m=>{
      const clone=m.clone(surfaceOptions(c.material))
      p.overrides.push(clone)
      return clone
    }
  }
  if(model.player){
    model.player.autoUpdate=false
    const item=c.clip&&clips.find(row=>row.name===c.clip.name)
    if(item){
      p.animation=model.player.getState(item.name)
      p.animation.loop=false
      p.clipLength=item.length
    }
  }
  p.proxy.visible=false
}
export function seek(p,time) {
  if(!p.animation)return
  const t=clipTime(p.node.components.clip,time,p.clipLength)
  if(t===p.playhead)return
  p.animation.gotoAndStop(t)
  p.playhead=t
}
