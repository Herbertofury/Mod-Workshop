// Run with a nodejs-targeted wasm-bindgen package in argv[2]. This exercises the
// WebAssembly export surface under V8 without a DOM, filesystem or network dependency.
const { strict: assert } = require('node:assert')
const { resolve } = require('node:path')
const { SceneEditor } = require(resolve(process.argv[2]))
const scene = new SceneEditor(JSON.stringify({
  schema: 1,
  name: 'Windswept pier',
  nodes: [],
  next_id: 1,
  gravity: [0, -9.81, 0],
  ground: true,
}))
try {
  scene.apply(JSON.stringify([
    { op: 'add', kind: 'spawn', name: 'Start', position: [0, 0, 0] },
    { op: 'add', kind: 'objective', name: 'Bell', position: [2, 0.5, 0] },
    { op: 'add', kind: 'box', name: 'Parcel', position: [0, 4, 5] },
  ]))
  const authored = scene.authored()
  assert(scene.undo())
  assert.equal(JSON.parse(scene.snapshot()).nodes.length, 0)
  assert(scene.redo())
  assert.equal(scene.authored(), authored)
  assert.throws(() => scene.apply('{"op":"remove","id":5}'))
  assert.equal(scene.authored(), authored)
  scene.start_play()
  assert.throws(() => scene.undo())
  for (let i = 0; i < 120; ++i) scene.step(1, 0, false)
  const world = JSON.parse(scene.snapshot())
  assert.equal(scene.tick(), 120)
  assert.deepEqual(Array.from(scene.completed()), [2])
  assert(world.nodes[0].transform.position[0] > 5)
  assert(Math.abs(world.nodes[2].transform.position[1] - 0.5) < 0.01)
  assert.equal(scene.authored(), authored)
  console.log(JSON.stringify({
    ok: true,
    ticks: scene.tick(),
    position: world.nodes[0].transform.position,
    dropped: world.nodes[2].transform.position,
    completed: Array.from(scene.completed()),
  }))
  scene.stop_play()
  assert.equal(scene.snapshot(), authored)
} finally {
  scene.free()
}
