// Invoked only by the ignored synthetic receipt test. All browser state is temporary.
import { strict as assert } from 'node:assert'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { readFile, realpath } from 'node:fs/promises'
import { createRequire } from 'node:module'
import { basename, dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const target = await realpath(resolve(dirname(fileURLToPath(import.meta.url)), '../../../target'))
const work = await realpath(process.cwd())
assert.equal(dirname(work), target)
assert.match(basename(work), /^mw-scene-cli-/)
const {chromium} = createRequire(join(target, 'mw-scene-tests', 'package.json'))('playwright')
const site=process.argv[3]
assert.ok(['game','split'].includes(site))
const [receipt] = JSON.parse(await readFile(join(site,'assets.json'), 'utf8')).assets
assert.equal(receipt.filename, site==='game'?'animated.glb':'animated.gltf')
assert.notEqual(receipt.id, receipt.sha256)
const server = spawn(process.argv[2],
  ['--vault','vault','scene','--root','library','serve',site], {windowsHide:true})
server.stderr.pipe(process.stderr)

async function check(url, renderer) {
  const browser=await chromium.launch({channel:'chrome',headless:true,args:[
    '--disable-background-networking','--disable-sync','--disable-extensions','--mute-audio','--no-first-run'
  ]})
  try {
    const ctx=await browser.newContext({viewport:{width:1280,height:760},serviceWorkers:'block'})
    const issues=[]
    let fetches=0
    const companions=new Map(receipt.dependencies.map(dep=>[url+'assets/'+receipt.id+'/'+dep.path,0]))
    await ctx.route('**/*',route=>{
      const path=route.request().url()
      if(!path.startsWith(url)){
        issues.push('external request blocked')
        return route.abort()
      }
      if(path===url+receipt.path) fetches++
      if(companions.has(path)) companions.set(path,companions.get(path)+1)
      return route.continue()
    })
    const page=await ctx.newPage()
    if(renderer==='WebGL') await page.addInitScript(()=>Object.defineProperty(navigator,'gpu',{get:()=>undefined}))
    page.setDefaultTimeout(12000)
    page.on('pageerror',e=>issues.push(e.message))
    page.on('console',m=>{if(m.type()==='error')issues.push(m.text())})
    const state=()=>page.evaluate(()=>JSON.parse(window.render_game_to_text()))
    const models=async()=>(await state()).objects.filter(n=>n.kind==='asset')
    const loaded=count=>page.waitForFunction(expected=>{
      const s=window.render_game_to_text?.()
      return s && JSON.parse(s).objects.filter(n=>n.media?.loaded).length===expected
    },count)
    const near=(a,b)=>assert.ok(Math.abs(a-b)<1e-5,'Expected '+b+', got '+a)
    const advance=frames=>page.evaluate(n=>window.advanceTime(n*1000/60),frames)
    await page.goto(url+'?manual=1')
    await loaded(1)
    assert.equal((await state()).renderer,renderer)
    const [first]=await models()
    assert.equal(first.media.textured,1)
    assert.equal(first.media.skins,1)
    assert.equal(first.media.clips[0].name,'Bounce')
    assert.equal(first.media.external,site==='split')
    const initial=fetches
    near(first.media.time,0.125)
    await advance(15)
    const [moving]=await models()
    near(moving.media.time,0.375)
    assert.notEqual(first.media.offset,moving.media.offset)
    await page.click('#create')
    await page.locator('#place').waitFor({state:'visible'})
    assert.equal(await page.locator('#asset option').count(),1)
    assert.equal(await page.inputValue('#asset'),receipt.id)
    await page.click('#place')
    await loaded(2)
    await page.click('#animation summary')
    await page.selectOption('#clip','Bounce')
    await loaded(2)
    const pending=page.waitForEvent('download')
    await page.click('#export')
    const exported=JSON.parse(await readFile(await (await pending).path(),'utf8'))
    const entries=exported.nodes.filter(n=>n.kind==='asset')
    assert.equal(entries.length,2)
    for(const entry of entries) {
      assert.equal(entry.asset_id,receipt.id)
      assert.equal(entry.sha256,receipt.sha256)
    }
    await page.click('#create')
    await loaded(2)
    await advance(30)
    const [original,copy]=await models()
    near(original.media.time,0.625)
    near(copy.media.time,0.5)
    assert.equal(copy.media.textured,1)
    assert.ok(fetches>0)
    if(site==='game')assert.equal(fetches,1)
    assert.equal(fetches,initial)
    for(const count of companions.values())assert.equal(count,1)
    assert.deepEqual(issues,[])
    console.log(JSON.stringify({renderer, site, fetches,companions:companions.size, instances:2,
      sampledSeconds:[original.media.time,copy.media.time],issues}))
  } finally {
    await browser.close()
  }
}

try {
  const line=await Promise.race([
    once(server.stdout,'data').then(([data])=>String(data)),
    once(server,'exit').then(([code])=>{throw Error('Local preview exited with '+code)})
  ])
  const local=JSON.parse(line)
  assert.equal(local.status,'listening')
  assert.match(local.url,/^http:\/\/127\.0\.0\.1:\d+\/$/)
  await check(local.url,'WebGPU')
  await check(local.url,'WebGL')
} finally {
  if(server.exitCode==null&&server.signalCode==null) {
    const closed=once(server,'exit')
    server.kill()
    await closed
  }
}
