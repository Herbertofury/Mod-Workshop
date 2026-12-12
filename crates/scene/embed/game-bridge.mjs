// Loaded only alongside the exact, hash-qualified Free Roam module in a temporary page.
// These imports share its module graph and singleton. Never instantiate another game.
import {t as Game} from '/flagship/free-roam/assets/Game-C2LmNR9t.js'
import {en as BoxGeometry,or as Mesh,sr as Material,ar as Matrix4,Fi as Vector3,Er as Quaternion,jn as Group,Pn as IcosahedronGeometry} from '/flagship/free-roam/assets/three.webgpu-Dd8Aybam.js'

const rgb = ([r,g,b])=>(r<<16)|(g<<8)|b
const colorFor = (mesh,vehicle)=>{
  const color = mesh.material?.color?.getHex?.()
  if (color && color!==0xffffff) return color
  const name=(mesh.name+' '+(mesh.material?.name||'')).toLowerCase()
  if (/tire|wheel|tyre/.test(name))return 0x172434
  if (/glass|window/.test(name))return 0x9bc7d6
  if (vehicle)return /body|paint/.test(name)?0xf5aa46:0xf4f0df
  if (/tree|leaf|leav|bush|foliage|plant|grass/.test(name))return 0x388561
  if (/stone|rock|metal|rail/.test(name))return 0x7d8897
  if (/wood|log|plank|board|bench/.test(name))return 0xae714c
  return [0xeb9f68,0xf0c88c,0x659fad,0xc1d3b6,0xc58169,0x87b5a5][mesh.id%6]
}

// A bounded, read-only geometry snapshot of the active scene. Positions are evaluated
// using the renderer's own world matrices. No source assets leave this page.
function geometry(objects,root,limit){
  const positions=[],normals=[],colors=[],indices=[],marks=[]
  const xyz=new Vector3(),normal=new Vector3(),matrix=new Matrix4()
  let meshes=0
  for(const {mesh,world,color} of objects){
    const g=mesh.geometry, p=g.attributes.position, n=g.attributes.normal, idx=g.index
    const count=idx?.count??p.count, offset=positions.length/3
    if(count<3 || count%3 || p.count+offset>limit || indices.length+count>limit*5)continue
    matrix.multiplyMatrices(root,world)
    const r=((color>>16)&255)/255,green=((color>>8)&255)/255,b=(color&255)/255
    let minX=Infinity,maxX=-Infinity,minZ=Infinity,maxZ=-Infinity
    for(let i=0;i<p.count;i++){
      xyz.fromBufferAttribute(p,i).applyMatrix4(matrix)
      minX=Math.min(minX,xyz.x);maxX=Math.max(maxX,xyz.x)
      minZ=Math.min(minZ,xyz.z);maxZ=Math.max(maxZ,xyz.z)
      positions.push(xyz.x,xyz.y,xyz.z)
      if(n)normal.fromBufferAttribute(n,i).transformDirection(matrix)
      else normal.set(0,1,0)
      normals.push(normal.x,normal.y,normal.z)
      colors.push(r*r,green*green,b*b,1)
    }
    for(let i=0;i<count;i++)indices.push(offset+(idx?idx.getX(i):i))
    if(maxX-minX>.12&&maxZ-minZ>.12&&maxX-minX<28&&maxZ-minZ<28)marks.push([minX,minZ,maxX-minX,maxZ-minZ,color])
    meshes++
  }
  return {meshes,marks,attributes:{
    positions:new Float32Array(positions),normals:new Float32Array(normals),
    colors:new Float32Array(colors),indices:new Uint32Array(indices)
  }}
}
function connect(){
  const game=Game.getInstance()
  if(!game?.physics?.world || !game?.player || !game?.physicalVehicle || window===parent)return
  const owned=new Group(),placed=[],world=game.physics.world,R=game.RAPIER
  const canopy={geometry:new IcosahedronGeometry(1.04,0)}
  let anchor,ready=false,pause=false
  const vehicle=()=>game.world.visualVehicle?.parts?.chassis
  const top=(x,z)=>{
    const hit=game.world.floor?.physical?.colliders?.[0]?.castRay(new R.Ray({x,y:12,z},{x:0,y:-1,z:0}),50,true)
    return Number.isFinite(hit)&&hit>=0?12-hit:0
  }
  const origin=()=>{
    if(!anchor){
      const {x,z}=game.player.position
      anchor=new Vector3(Math.round(x),0,Math.round(z))
      anchor.y=top(anchor.x,anchor.z)
    }
    return anchor
  }
  function pose(){
    const v=vehicle(),p=v?.position||game.player.position,q=v?.quaternion||game.physicalVehicle.quaternion,o=origin()
    return {position:[p.x-o.x,p.y-o.y,p.z-o.z],rotation:[q.x,q.y,q.z,q.w],
      player:game.player.position.toArray(),elapsed:game.ticker.elapsed,
      speed:game.physicalVehicle.xzSpeed||0,owned:placed.length,
      bodies:placed.filter(row=>row.body).length,paused:pause}
  }
  function snapshot(){
    const o=origin(),chassis=vehicle(),near=[],car=[],point=new Vector3()
    const player=game.player.position
    const collect=(root,target,vehicleOnly,override)=>{
      if(!root)return
      root.traverseVisible(mesh=>{
        const g=mesh.geometry
        if(!mesh.isMesh || !g?.attributes?.position || mesh.material?.visible===false || mesh.isSkinnedMesh || target.length>=4500)return
        const center=g.boundingSphere?.center
        for(let i=0;i<(mesh.isInstancedMesh?Math.min(500,mesh.count):1);i++){
          if(target.length>=4500)break
          const world=mesh.matrixWorld.clone()
          if(mesh.isInstancedMesh){const local=new Matrix4();mesh.getMatrixAt(i,local);world.multiply(local)}
          if(center)point.copy(center).applyMatrix4(world)
          else point.setFromMatrixPosition(world)
          const dist=point.distanceToSquared(player)
          if(!vehicleOnly && (dist>42*42 || Math.abs(point.y-player.y)>13))continue
          target.push({mesh,world,color:override||colorFor(mesh,vehicleOnly),dist})
        }
      })
    }
    for(const item of game.objects.list.values()){
      if(!item.visual?.object3D || item.physical?.body?.isEnabled?.()===false)continue
      collect(item.visual.object3D,near,false)
    }
    for(const [key,color] of [['benches',0xa96b3b],['fences',0xf0dbb5],['lanterns',0xef9d35],['bricks',0xbc5440]]){
      for(const item of game.world[key]?.instancedGroup?.meshes||[])collect(item.instance,near,false,color)
    }
    // The host renders leaves as camera-facing shader particles. Use their real
    // placement matrices with a small, view-independent canopy for the alternate cameras.
    for(const key of ['oakTrees','birchTrees','cherryTrees','bushes']){
      const tree=game.world[key]
      if(!tree)continue
      if(tree.bodies)collect(tree.bodies,near,false,0x77452d)
      const foliage=tree.leaves||tree.foliage
      const colors=tree.colorA?[parseInt(tree.colorA.slice(1),16),parseInt(tree.colorB.slice(1),16)]:[0x57934b,0x8cb354]
      let counter=0
      for(const matrix of foliage?.transformMatrices||[]){
        if(near.length>=4500)break
        const dist=point.setFromMatrixPosition(matrix).distanceToSquared(player)
        if(dist<35*35)near.push({mesh:canopy,world:matrix,color:colors[counter++%2],dist})
      }
    }
    // The active car body and wheels share its live chassis transform.
    collect(chassis,car,true)
    const wheels=game.world.visualVehicle?.wheels?.items||[]
    for(const wheel of wheels)collect(wheel.container?.isObject3D?wheel.container:null,car,true)
    near.sort((a,b)=>a.dist-b.dist)
    const landscape=geometry(near,new Matrix4().makeTranslation(-o.x,-o.y,-o.z),180000)
    const model=geometry(car,chassis?chassis.matrixWorld.clone().invert():new Matrix4(),60000)
    const center=[Math.round(player.x-o.x),Math.round(player.z-o.z)]
    const heights=[]
    for(let z=-64;z<=64;z+=2)for(let x=-64;x<=64;x+=2)heights.push(top(o.x+center[0]+x,o.z+center[1]+z)-o.y)
    const night=game.dayCycles.intervalEvents.get('night')?.inInterval===true
    return {landscape,model,heights,center,origin:[o.x,o.z],size:game.terrain.size,
      map:'/flagship/free-roam/ui/map/map-'+(night?'night':'day')+'.webp'}
  }
  function remove(){
    for(const {mesh,body} of placed){
      if(body&&body.isValid())world.removeRigidBody(body)
      mesh.removeFromParent();mesh.geometry.dispose();mesh.material.dispose()
    }
    owned.removeFromParent()
    placed.length=0
  }
  function apply(doc,layout){
    remove()
    if(!doc)return
    if(doc.nodes.length>2048)throw Error('Choose up to 2,048 local objects for a Free Roam playtest.')
    const o=origin()
    try{
      for(let i=0;i<doc.nodes.length;i++){
        const node=doc.nodes[i],start=i*28
        if(!layout[start+1]||!['box','terrain','asset','objective'].includes(node.kind))continue
        const matrix=new Matrix4().fromArray(layout,start+12)
        const p=new Vector3(),q=new Quaternion(),s=new Vector3()
        matrix.decompose(p,q,s)
        p.add(o)
        if(p.distanceTo(o)>2048 || Math.max(s.x,s.y,s.z)>128 || Math.min(s.x,s.y,s.z)<.01)throw Error('Local playtest object is outside the supported area or size range.')
        const mesh=new Mesh(new BoxGeometry(1,1,1),new Material({color:rgb(node.color)}))
        mesh.position.copy(p);mesh.quaternion.copy(q);mesh.scale.copy(s)
        owned.add(mesh)
        const obj={index:i,mesh,body:null}
        placed.push(obj)
        if(node.body!=='none'){
          const desc=node.body==='dynamic'?R.RigidBodyDesc.dynamic():R.RigidBodyDesc.fixed()
          desc.setTranslation(p.x,p.y,p.z).setRotation(q)
          if(node.body==='dynamic')desc.setLinvel(...node.velocity)
          obj.body=world.createRigidBody(desc)
          world.createCollider(R.ColliderDesc.cuboid(s.x*.5,s.y*.5,s.z*.5),obj.body)
        }
      }
      if(placed.length)game.scene.add(owned)
    }catch(error){remove();throw error}
  }
  function sync(){
    for(const {body,mesh} of placed){
      if(body?.isDynamic()&&body.isValid()){
        mesh.position.copy(body.translation());mesh.quaternion.copy(body.rotation())
      }
    }
  }
  function movement(){
    const moving=[],o=origin()
    for(const {index,body,mesh} of placed){
      if(body?.isDynamic()&&body.isValid()){
        const p=mesh.position,q=mesh.quaternion
        moving.push([index,[p.x-o.x,p.y-o.y,p.z-o.z],[q.x,q.y,q.z,q.w]])
      }
    }
    return moving
  }
  game.ticker.events.on('tick',sync,30)
  window.addEventListener('pagehide',()=>{game.ticker.events.off('tick',sync);remove()},{once:true})
  window.addEventListener('message',event=>{
    if(event.source===parent && event.origin===location.origin && event.data?.type==='inta:free-roam-state')pause=!event.data.visible
  })
  const driver=Object.freeze({
    revision:'mw-free-roam/1',pose,snapshot,apply,movement,
    canProject:()=>document.documentElement.classList.contains('input-filter-wandering'),
  })
  function announce(){
    if(!ready&&driver.canProject()){
      ready=true
      observer.disconnect()
      parent.dispatchEvent(new parent.CustomEvent('mw-game-ready',{detail:{driver,frame:window}}))
    }
  }
  const observer=new MutationObserver(announce)
  observer.observe(document.documentElement,{attributes:true,attributeFilter:['class']})
  announce()
}
window.addEventListener('inta-world-ready',connect,{once:true})
