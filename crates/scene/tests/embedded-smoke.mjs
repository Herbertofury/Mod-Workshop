// CLI-only, temporary browser profile. Only local routes of the verified test snapshot are allowed.
import {resolve,join} from 'node:path'
import {mkdir,writeFile} from 'node:fs/promises'
import {createRequire} from 'node:module'
import {spawn} from 'node:child_process'
import {once} from 'node:events'
import {strict as assert} from 'node:assert'
import {fixture} from './animated-fixture.mjs'
const tools=resolve('target/mw-scene-tests')
process.env.TEMP=process.env.TMP=tools
const {chromium}=createRequire(join(tools,'package.json'))('playwright')
const webgl=process.env.MW_EMBED_WEBGL==='1'
const reportDir=join(tools,'output',webgl?'embedded-webgl':'embedded')
await mkdir(reportDir,{recursive:true})
const cli=process.argv[2]??join(tools,'scene-cli.exe')
const server=spawn(cli,['scene','serve',process.argv[3]||join(tools,'free'),'--inta',join(tools,'private-game')],{windowsHide:true})
server.stderr.pipe(process.stderr)
let browser,page
const issues=[],events=[]
const save=name=>page.screenshot({path:join(reportDir,name+'.png')})
const snap=()=>page.evaluate(()=>JSON.parse(window.render_game_to_text()))
async function record(step){
  const state=await snap()
  events.push({step,...state})
  console.log(step,state.mode,state.live.position,state.frame_ms,state.visible_meshes,state.vehicle_meshes,state.nodes?.length)
  return state
}
try{
  const line=await Promise.race([
    once(server.stdout,'data').then(([line])=>line),
    once(server,'exit').then(([code])=>{throw Error('Server exited with '+code)})
  ])
  const local=JSON.parse(String(line))
  assert.equal(local.status,'listening')
  const origin=new URL(local.url).origin
  browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-background-networking','--disable-sync','--disable-extensions','--no-first-run','--mute-audio',...(webgl?['--disable-webgpu','--disable-features=WebGPU']:[])]})
  const ctx=await browser.newContext({viewport:{width:1280,height:720},serviceWorkers:'block'})
  let requests=0
  await ctx.route('**/*',async route=>{
    const url=route.request().url()
    if(!url.startsWith(origin+'/')){issues.push('blocked external request');return route.abort()}
    requests++
    return route.continue()
  })
  page=await ctx.newPage()
  if(webgl)await page.addInitScript(()=>{Object.defineProperty(navigator,'gpu',{get:()=>undefined})})
  page.on('pageerror',e=>{issues.push(e.message.slice(0,180));console.error(e.message.slice(0,180))})
  page.on('console',event=>{if(event.type()==='error'){issues.push(event.text().slice(0,150));console.error(event.text().slice(0,150))}})
  page.on('response',response=>{if(response.status()>=400)issues.push('HTTP '+response.status()+' '+new URL(response.url()).pathname.slice(0,110))})
  page.on('dialog',d=>d.accept())
  const start=performance.now()
  await page.goto(local.url,{waitUntil:'domcontentloaded'})
  const frame=page.frameLocator('iframe')
  const explore=frame.getByRole('button',{name:'Start exploring'})
  await explore.waitFor({timeout:90000})
  const readyMs=Math.round(performance.now()-start)
  await explore.press('Space')
  await page.waitForFunction(()=>typeof window.render_game_to_text==='function',null,{timeout:40000})
  await page.evaluate(()=>{
    const notice=document.querySelector('#notice')
    new MutationObserver(()=>{if(notice.textContent)console.log('NOTICE',notice.textContent)}).observe(notice,{childList:true})
  })
  page.on('console',event=>{if(event.text().startsWith('NOTICE'))console.log(event.text().slice(0,350))})
  await page.waitForTimeout(1200)
  const before=await record('original')
  await save('original')
  assert.equal(before.live.owned,0)
  const mode=async name=>{
    await page.locator('[data-view="'+name+'"]').click()
    await page.waitForFunction(expected=>JSON.parse(window.render_game_to_text()).mode===expected,name,{timeout:6000})
    await page.waitForTimeout(450)
  }
  const drive=async()=>{
    await page.keyboard.down('ArrowUp')
    await page.waitForTimeout(1450)
    await page.keyboard.up('ArrowUp')
  }
  await mode('map')
  await drive()
  const after=await record('drive-2d')
  if(webgl)assert.equal(after.renderer,'WebGL')
  assert.notDeepEqual(before.live.player,after.live.player)
  assert.ok(after.frames>0 && after.visible_meshes>0)
  assert.ok(after.painted_meshes>0&&after.leaf_clusters>0)
  await save('drive-2d')
  await mode('iso')
  await record('iso')
  await save('iso')
  await mode('world')
  await drive()
  const world=await record('drive-3d')
  assert.ok(world.vehicle_meshes>0)
  assert.notDeepEqual(after.live.player,world.live.player)
  await save('drive-3d')
  await page.locator('#create').click()
  await page.waitForFunction(()=>JSON.parse(window.render_game_to_text()).live.paused)
  const paused=await record('paused')
  await page.locator('[data-kind="box"]').click()
  await page.locator('#position0').fill('4')
  await page.locator('#position0').press('Tab')
  await page.locator('#position2').fill('2')
  await page.locator('#position2').press('Tab')
  await page.locator('#advanced summary').click()
  await page.locator('#body').selectOption('fixed')
  await page.locator('#save').click()
  const placed=await record('box')
  assert.deepEqual(placed.nodes[0].position,[4,.5,2])
  assert.equal(placed.live.elapsed,paused.live.elapsed)
  await page.locator('#duplicate').click()
  assert.equal((await snap()).nodes.length,2)
  await page.locator('#undo').click()
  assert.equal((await snap()).nodes.length,1)
  await page.locator('#redo').click()
  assert.equal((await snap()).nodes.length,2)
  await page.locator('#load').click()
  await page.waitForFunction(()=>JSON.parse(window.render_game_to_text()).nodes.length===1)
  await mode('map')
  const item=(await snap()).projected[0]
  if(item?.screen){
    const [x,y]=item.screen
    await page.mouse.move(x,y)
    await page.mouse.down()
    await page.mouse.move(x+35,y-18,{steps:6})
    await page.mouse.up()
    assert.notDeepEqual((await snap()).nodes[0].position,[4,.5,2])
    await page.locator('#undo').click()
  }
  await mode('iso')
  await save('creator')
  await page.locator('#create').click()
  await page.waitForFunction(()=>JSON.parse(window.render_game_to_text()).testing)
  const tested=await record('test-drive')
  assert.equal(tested.live.owned,1)
  assert.equal(tested.live.bodies,1)
  await drive()
  await save('test-drive')
  await page.locator('#clear').click()
  assert.equal((await snap()).live.owned,0)
  if(await page.locator('#localFile').count()){
    await page.locator('#create').click()
    await page.waitForFunction(()=>JSON.parse(window.render_game_to_text()).live.paused)
    await page.locator('#localFile').setInputFiles({name:'painted.glb',mimeType:'model/gltf-binary',buffer:fixture()})
    await page.waitForFunction(()=>JSON.parse(window.render_game_to_text()).nodes.length===2)
    const [cx,cy,cz]=(await snap()).live.position
    for(const [i,n] of [cx-2,cy+2,cz+1].entries()){
      await page.locator('#position'+i).fill(n.toFixed(3))
      await page.locator('#position'+i).press('Tab')
    }
    await page.locator('#animation summary').click()
    await page.selectOption('#clip','Bounce')
    await page.locator('#key').click()
    await page.locator('#record').click()
    await page.locator('#frame').fill('120')
    await page.locator('#frame').press('Tab')
    await page.locator('#position1').fill((cy+3).toFixed(3))
    await page.locator('#position1').press('Tab')
    await page.locator('#base').click()
    await page.locator('#create').click()
    await page.waitForFunction(()=>JSON.parse(window.render_game_to_text()).testing,null,{timeout:10000})
    const shot=await record('model')
    assert.equal(shot.live.owned,2)
    assert.equal(shot.live.bodies,2)
    assert.equal(shot.live.assets[0].models,1)
    assert.equal(shot.live.assets[0].textures,1)
    assert.equal(shot.live.assets[0].skins,1)
    await page.waitForFunction(()=>JSON.parse(window.render_game_to_text()).live.assets[0]?.pose>.6,null,{timeout:8000})
    await save('model')
    await mode('world')
    const active=await record('model-3d')
    assert.equal(active.projected[1].media.loaded,true)
    assert.equal(active.projected[1].media.textured,1)
    await save('model-3d')
    await page.locator('#clear').click()
    assert.equal((await snap()).live.owned,0)
    assert.equal((await snap()).live.bodies,0)
  }
  await mode('native')
  await frame.getByRole('button',{name:'World map'}).click()
  await frame.locator('html.input-filter-modal').waitFor({state:'attached'})
  await record('original-map')
  const summary={schema:'mw-embedded-smoke/1',files:local.files,readyMs,requests,events,issues}
  await writeFile(join(reportDir,'report.json'),JSON.stringify(summary,null,2))
  console.log('loaded',readyMs,'requests',requests,'issues',issues.slice(0,8))
  assert.deepEqual(issues,[])
}catch(error){
  console.error(error.message.slice(0,750),issues.slice(0,8))
  if(page){
    console.error('notice',await page.locator('#notice').textContent({timeout:1000}).catch(()=>''),await snap().catch(()=>null))
    await save('failure').catch(()=>{})
  }
  process.exitCode=1
}finally{
  await browser?.close()
  server.kill()
}
