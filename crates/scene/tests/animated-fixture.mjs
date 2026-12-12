// Tiny original, rigged and textured glTF. No remote models or generated attribution.
import {deflateSync} from 'node:zlib'
function png(){
  const be=n=>{const b=Buffer.alloc(4);b.writeUInt32BE(n>>>0);return b}
  function chunk(type,content){
    const bytes=Buffer.concat([Buffer.from(type),content])
    let crc=0xffffffff
    for(const b of bytes){crc^=b;for(let j=0;j<8;j++)crc=(crc>>>1)^(-(crc&1)&0xedb88320)}
    return Buffer.concat([be(content.length),bytes,be(~crc)])
  }
  const rows=[]
  for(let y=0;y<16;y++){
    rows.push(0)
    for(let x=0;x<16;x++)rows.push(...(((x>>2)+(y>>2))%2?[237,89,37]:[254,219,91]))
  }
  return Buffer.concat([Buffer.from('89504e470d0a1a0a','hex'),
    chunk('IHDR',Buffer.concat([be(16),be(16),Buffer.from([8,2,0,0,0])])),
    chunk('IDAT',deflateSync(Buffer.from(rows))),chunk('IEND',Buffer.alloc(0))])
}
export function fixture(remote=false){
  const accessors=[],bufferViews=[],buffers=[]
  let length=0
  const view=bytes=>{
    const index=bufferViews.length
    bufferViews.push({buffer:0,byteOffset:length,byteLength:bytes.length})
    const pad=(4-bytes.length%4)%4
    buffers.push(bytes,Buffer.alloc(pad));length+=bytes.length+pad
    return index
  }
  function accessor(type,count,array,kind=5126,metadata={}){
    const data=kind===5126?new Float32Array(array):new Uint16Array(array)
    const i=accessors.length
    accessors.push({bufferView:view(Buffer.from(data.buffer)),componentType:kind,type,count,...metadata})
    return i
  }
  const positions=[],uvs=[],normals=[],weights=[],joints=[],faces=[]
  for(const [axis,side] of [[0,-1],[0,1],[1,-1],[1,1],[2,-1],[2,1]]){
    const i=positions.length/3
    for(const [a,b] of [[0,0],[1,0],[1,1],[0,1]]){
      const p=[0,0,0],n=[0,0,0]
      p[axis]=side*.5;n[axis]=side;p[(axis+1)%3]=a-.5;p[(axis+2)%3]=b-.5
      positions.push(...p);uvs.push(a,b);normals.push(...n);weights.push(1,0,0,0);joints.push(0,0,0,0)
    }
    faces.push(...(side===1?[i,i+1,i+2,i,i+2,i+3]:[i,i+2,i+1,i,i+3,i+2]))
  }
  const attributes={
    POSITION:accessor('VEC3',24,positions,5126,{min:[-.5,-.5,-.5],max:[.5,.5,.5]}),
    NORMAL:accessor('VEC3',24,normals),TEXCOORD_0:accessor('VEC2',24,uvs),
    JOINTS_0:accessor('VEC4',24,joints,5123),WEIGHTS_0:accessor('VEC4',24,weights)
  }
  const indices=accessor('SCALAR',36,faces,5123)
  const bind=accessor('MAT4',1,[1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1])
  const input=accessor('SCALAR',3,[0,.5,1],5126,{min:[0],max:[1]})
  const position=accessor('VEC3',3,[0,0,0,.75,.4,0,0,0,0])
  const rotation=accessor('VEC4',3,[0,0,0,1,0,Math.sin(.4),0,Math.cos(.4),0,0,0,1])
  const image=remote?{uri:'https://invalid.example/texture.png'}:{bufferView:view(png()),mimeType:'image/png'}
  const gltf={asset:{version:'2.0',generator:'Mod Workshop test'},scene:0,scenes:[{nodes:[0]}],
    nodes:[{name:'Root',children:[1,2]},{name:'Pivot'},{name:'Crate',mesh:0,skin:0}],
    meshes:[{name:'Checkerboard',primitives:[{attributes,indices,material:0}]}],
    skins:[{name:'Joint',joints:[1],inverseBindMatrices:bind,skeleton:1}],
    animations:[{name:'Bounce',samplers:[{input,output:position},{input,output:rotation}],
      channels:[{sampler:0,target:{node:0,path:'translation'}},{sampler:1,target:{node:1,path:'rotation'}}]}],
    images:[image],textures:[{source:0}],materials:[{name:'Checks',doubleSided:true,pbrMetallicRoughness:{
      baseColorTexture:{index:0},metallicFactor:.1,roughnessFactor:.68}}],
    buffers:[{byteLength:length}],accessors,bufferViews}
  const raw=JSON.stringify(gltf)
  const json=Buffer.from(raw+' '.repeat((4-raw.length%4)%4))
  const header=Buffer.alloc(20),binary=Buffer.alloc(8)
  header.write('glTF');header.writeUInt32LE(2,4);header.writeUInt32LE(28+length+json.length,8)
  header.writeUInt32LE(json.length,12);header.write('JSON',16)
  binary.writeUInt32LE(length);binary.write('BIN',4)
  return Buffer.concat([header,json,binary,...buffers])
}
