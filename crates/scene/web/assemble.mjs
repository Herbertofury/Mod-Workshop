// Assemble only the deployable runtime. Project data is added later by "mw scene web".
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { mkdir, readdir, readFile, writeFile } from 'node:fs/promises'
import { basename, dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const template = dirname(fileURLToPath(import.meta.url))
const root = resolve(template, '../../..')
const deps = resolve(root, 'target/mw-scene-tests')
const output = process.env.MW_SCENE_CANDIDATE==='1' ? resolve(deps,'candidate-runtime') : resolve(root, 'target/mw-scene-web')
const wasm = resolve(root, 'target/scene-bindgen-0.2.130/web')
const runtime = { schema: 'mw-scene-web/2', files: {} }
const readJSON = async p => JSON.parse(await readFile(p, 'utf8'))
const hashes = new Map()
const notices = []
const identity = text => createHash('sha256').update(text).digest('hex')
function cargo(...args) {
  return execFileSync('cargo', ['+' + (process.argv[2] || '1.99.1'), ...args, '--offline', '--locked',
    '-p','mw-scene','--target','wasm32-unknown-unknown'], {cwd: root, encoding:'utf8'})
}

async function notice(folder, name) {
  const names = (await readdir(folder)).filter(n => /^(licen[sc]e|copying|notice)([_.-].*)?$/i.test(n)).sort()
  const refs = []
  for (const file of names) {
    const text = (await readFile(join(folder,file), 'utf8')).trim()
    if (!text) continue
    const hash = identity(text)
    if (!hashes.has(hash)) {
      const id = hashes.size + 1
      hashes.set(hash, id)
      notices.push('['+id+'] '+file+'\n\n'+text)
    }
    refs.push('['+hashes.get(hash)+']')
  }
  return name+' '+refs.join(' ')
}

async function thirdParty() {
  const packages = await readJSON(join(template,'package-lock.json'))
  const list = []
  for (const [path,info] of Object.entries(packages.packages)) {
    if (!path || info.dev) continue
    const folder=join(deps,path)
    const meta=await readJSON(join(folder,'package.json'))
    if (meta.version!==info.version) throw new Error('Update the pinned install before building '+path)
    list.push(await notice(folder,meta.name+' '+info.version+' ('+info.license+')'))
  }
  const licenses = new Map(cargo('tree','--prefix','none','--edges','normal','--no-dedupe','--format','{p}|{l}')
    .trim().split(/\r?\n/).map(line=>line.split('|')))
  const artifacts = cargo('build','--message-format','json-render-diagnostics','--release')
    .trim().split(/\r?\n/).map(row=>JSON.parse(row))
    .filter(row=>row.reason==='compiler-artifact'&&row.manifest_path)
    .sort((a,b)=>basename(dirname(a.manifest_path))<basename(dirname(b.manifest_path))?-1:1)
  const seen = new Set()
  for (const {reason, manifest_path} of artifacts) {
    if (reason!=='compiler-artifact' || !manifest_path || seen.has(manifest_path)) continue
    seen.add(manifest_path)
    const folder = dirname(manifest_path)
    const pkg = basename(folder).replace(/-(?=\d+\.\d+\.\d+)/,' v')
    if (licenses.has(pkg)) list.push(await notice(folder,pkg+' ('+licenses.get(pkg)+')'))
  }
  return ['Mod Workshop web runtime dependencies',list.sort().join('\n'),...notices].join('\n\n')+'\n'
}

await mkdir(output,{recursive:true})
async function emit(file, bytes) {
  await writeFile(join(output,file),bytes)
  runtime.files[file]=identity(bytes)
}
async function copy(folder, names) {
  for (const name of names) await emit(name,await readFile(join(folder,name)))
}
await copy(template,['index.html','style.css','adapter.mjs','game.mjs','creator.mjs','preview.mjs','media.mjs','studio.mjs'])
await copy(wasm,['mw_scene.js','mw_scene_bg.wasm'])
await copy(join(deps,'node_modules/pixi.js/dist'),['pixi.min.mjs'])
await copy(join(deps,'node_modules/@pixi/3d/dist'),[
  'pixijs-3d.min.mjs','pixijs-3d-webgl.min.mjs','pixijs-3d-webgpu.min.mjs','pixijs-3d-meshopt.min.mjs'
])
await emit('THIRD-PARTY.txt',await thirdParty())
await writeFile(join(output,'runtime.json'),JSON.stringify(runtime,null,2))
console.log('Ready',output)
