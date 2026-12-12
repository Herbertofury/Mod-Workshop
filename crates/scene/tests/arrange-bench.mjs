// Reproduce a multi-selection alignment with the earlier per-object command sequence
// or the shared Rust command. Each run verifies every object and the undo preimage.
import { strict as assert } from 'node:assert'
import { readFile } from 'node:fs/promises'
import { join } from 'node:path'
import { createHash } from 'node:crypto'

const [method, root] = process.argv.slice(2)
assert.ok(['per-object', 'batch'].includes(method))
const source = await readFile(join(root, 'mw_scene.js'))
const wasm = await readFile(join(root, 'mw_scene_bg.wasm'))
const runtime = JSON.parse(await readFile(join(root, 'runtime.json')))
for (const [name, bytes] of [['mw_scene.js',source], ['mw_scene_bg.wasm',wasm]]) {
  assert.equal(createHash('sha256').update(bytes).digest('hex'), runtime.files[name])
}
const { initSync, SceneEditor } = await import('data:text/javascript;base64,' + source.toString('base64'))
initSync({module: wasm})
const nodes = Array.from({length:128}, (_,i)=>({
  id:i+1,name:'Post '+i,kind:'box',parent:null,visible:true,locked:false,
  transform:{position:[i%16,0.5,Math.floor(i/16)],rotation:[0,0,0],scale:[1,1,1]},
  body:'fixed',velocity:[0,0,0],color:[200,120,80,255],asset_id:null,sha256:null
}))
const selected = nodes.slice(0,48)
const editor = new SceneEditor(JSON.stringify({schema:1,name:'Alignment',next_id:129,
  gravity:[0,-9.81,0],ground:true,nodes}))
try {
  const before = editor.authored()
  for (let pass=0; pass<5; ++pass) {
    if (method==='per-object') {
      const commands = selected.map((n,index)=>{
        const [x,y] = n.transform.position
        const data = editor.preview_world(n.id,x,y,0)
        const position = Array.from(data.subarray(index*28+2,index*28+5))
        return {op:'transform',id:n.id,transform:{...n.transform,position}}
      })
      editor.apply(JSON.stringify(commands))
    } else {
      editor.apply(JSON.stringify({op:'arrange',ids:selected.map(n=>n.id),axis:'z',
        operation:{mode:'align',anchor:selected[0].id}}))
    }
    const result = JSON.parse(editor.authored())
    for (const [index,n] of result.nodes.entries()) {
      const [x,y,z] = nodes[index].transform.position
      assert.deepEqual(n.transform.position,[x,y,index<selected.length?0:z])
    }
    assert.ok(editor.undo())
    assert.equal(editor.authored(),before)
  }
  console.log('Verified five alignments of 48 selections in 128 objects')
} finally {
  editor.free()
}
