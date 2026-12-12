import {readFile,realpath,mkdir} from 'node:fs/promises'
import {join,resolve,relative,isAbsolute} from 'node:path'
import {createRequire} from 'node:module'
const tools=resolve('target/mw-scene-tests')
process.env.TEMP=process.env.TMP=tools
const {chromium}=createRequire(resolve(tools,'package.json'))('playwright')
import {createHash} from 'node:crypto'
if(!process.argv[2])throw Error('Pass the authorized, read-only Free Roam runtime folder.')
const root=await realpath(process.argv[2])
const manifest=JSON.parse(await readFile(join(root,'manifest.json')))
if(manifest.revision!=='70764a94756cc4de564e493c8ba46c4b5fe03ed1')throw Error('Requalify the changed baseline before serving it.')
const approved=new Map(manifest.files.map(r=>[r.path,r]))
const origin="http://127.0.0.1:39971"
const base=origin+"/flagship/free-roam/"
const artifacts=resolve('target/mw-scene-tests/output/playwright')
await mkdir(artifacts,{recursive:true})
const browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-background-networking','--disable-sync','--disable-extensions','--no-first-run']})
const ctx=await browser.newContext({viewport:{width:1024,height:600},serviceWorkers:'block'})
const page=await ctx.newPage()
const issues=[]
let requests=0
try {
  await ctx.route('**/*',async route=>{
    const url=route.request().url()
    if(url===origin+"/"){return route.fulfill({contentType:"text/html",body:'<!doctype html><html><body style="margin:0"><iframe src="/flagship/free-roam/index.html" title="INTA Free Roam world" style="border:0;width:100vw;height:100vh"></iframe></body></html>'})}
    if(!url.startsWith(base)){issues.push('blocked off-manifest request');return route.abort()}
    let rel=decodeURIComponent(new URL(url).pathname).slice('/flagship/free-roam/'.length)
    const rec=approved.get(rel)
    if(!rec){issues.push("missing "+rel);return route.abort()}
    const file=join(root,rel)
    if(relative(root,file).startsWith('..') || isAbsolute(relative(root,file)) || (await realpath(file))!==file)throw Error('redirected path '+rel)
    const bytes=await readFile(file)
    if(createHash('sha256').update(bytes).digest('hex')!==rec.sha256)throw Error('changed '+rel)
    requests++
    return route.fulfill({path:file})
  })
  page.on('pageerror',e=>issues.push(e.message.slice(0,200)))
  page.on("console",ev=>{if(ev.type()==='error')issues.push(ev.text().slice(0,150))})
  const start=performance.now()
  await page.goto(origin+'/')
  let frame=page.frames().find(f=>f.url().startsWith(base))
  const button=frame.getByRole('button',{name:'Start exploring'})
  await button.waitFor({state:'visible',timeout:60000})
  const ready=Math.round(performance.now()-start)
  await button.press('Space')
  await frame.locator('html.input-filter-wandering').waitFor({state:'attached',timeout:25000})
  const before=await frame.locator('title').textContent()
  await page.keyboard.down('ArrowUp')
  await page.waitForTimeout(1600)
  await page.keyboard.up('ArrowUp')
  const after=await frame.locator('title').textContent()
  const size=await frame.locator('canvas').first().boundingBox()
  await page.screenshot({path:join(artifacts,'inta-baseline.png')})
  const details=await frame.evaluate(()=>({classes:document.documentElement.className,resources:performance.getEntriesByType('resource').length}))
  console.log({revision:manifest.revision,ready,requests,changed:before!==after,size,...details})
  const map=frame.getByRole('button',{name:'World map'})
  await map.click({timeout:8000})
  const classes=await frame.locator('html').getAttribute('class')
  console.log('map',classes)
  if(before===after || !classes.includes('input-filter-modal') || issues.length)throw Error('Baseline checks did not pass.')
}catch(e){
  console.error(e.message.slice(0,480))
  await page.screenshot({path:join(artifacts,'inta-baseline.png')})
  process.exitCode=1
}finally{
 console.log('requests',requests,'issues',issues.slice(0,9))
 await browser.close()
}
