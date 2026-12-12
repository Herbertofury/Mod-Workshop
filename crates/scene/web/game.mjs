import init, { SceneEditor } from './mw_scene.js'
import { createProjection } from './adapter.mjs'

const $ = id => document.getElementById(id)
const keyboard = new Set()
const codes = ['ArrowUp','ArrowDown','ArrowLeft','ArrowRight','KeyW','KeyA','KeyS','KeyD','Space','KeyE']
const tickMs = 1000/60
const query = new URLSearchParams(location.search)
const manual = query.has('manual')
let context, timer
function notify(text,duration=3800) {
  clearTimeout(timer)
  $('notice').textContent=text
  $('notice').hidden=!text
  if (duration && text) timer=setTimeout(()=>notify(''),duration)
}
function sound(notes){
  if($('sound').getAttribute('aria-pressed')==='false')return
  try {
    context??=new AudioContext()
    if(context.state==='suspended')void context.resume()
    notes.forEach((hz,i)=>{
      const oscillator=context.createOscillator(),gain=context.createGain()
      const start=context.currentTime+i*.106
      oscillator.frequency.value=hz
      gain.gain.setValueAtTime(.0001,start)
      gain.gain.exponentialRampToValueAtTime(.078,start+.012)
      gain.gain.exponentialRampToValueAtTime(.0001,start+.42)
      oscillator.connect(gain);gain.connect(context.destination)
      oscillator.start(start);oscillator.stop(start+.45)
    })
  } catch { $('sound').disabled=true }
}
async function file(name){
  const response=await fetch('./'+name,{credentials:'omit'})
  if (!response.ok)throw new Error('Missing project file '+name)
  return response.json()
}
async function launch(){
  const [documentData,manifest] = await Promise.all([file('scene.json'),file('assets.json'),init()])
  if (manifest.mode!=='package'||manifest.schema!==1)throw new Error('This map needs a packaged asset manifest.')
  const original=JSON.stringify(documentData)
  const saveKey='mw-scene/1/'+location.pathname+'/'+documentData.name
  let engine=new SceneEditor(original), harbor=documentData.theme==='harbor'
  const stage=await createProjection($('stage'),manifest,notify)
  let state='playing',time=0,previous=performance.now(),acc=0,collected=[],creator,selected
  let queuedJump=false,opened=false,record=[]
  let queuedUse=false,eventRevision=0
  const active=()=>state==='playing'
  const editing=()=>state==='editing'
  const doc=()=>JSON.parse(engine.authored())
  const goals=()=>stage.goals().length
  document.title=$('name').textContent=documentData.name
  function setCamera(mode) {
    const result=stage.changeMode(mode)
    for(const b of document.querySelectorAll('[data-projection]'))b.setAttribute('aria-pressed',String(result===b.dataset.projection))
  }
  function refreshScore(){
    $('score').textContent=collected.length+' / '+goals()
    $('clock').textContent=time.toFixed(1)+' s'
    $('mission').textContent=!stage.player()?'Add a spawn point in Edit map to control a player':
      goals()===0?'Explore the map':collected.length===0?'Ring every bell':harbor&&collected.length===goals()-1?'One to go. Jump onto the platform.':'Keep going'
  }
  function draw(){
    if(editing())return
    time=engine.tick()/60
    const current=Array.from(engine.completed())
    if(current.length>collected.length)sound([523,659,784])
    collected=current
    stage.frame(engine.motion(),current,time)
    const prompt=stage.part(engine.prompt())
    $('interact').hidden=!prompt
    if(prompt)$('interact').textContent='E · '+prompt.node.name
    if(eventRevision!==engine.event_revision()){
      eventRevision=engine.event_revision()
      const message=engine.message()
      if(message)notify(message)
      sound([523,659])
    }
    refreshScore()
    if(active()&&goals()>0&&current.length===goals()) {
      state='won'
      $('dialogTitle').textContent='All bells rung'
      $('result').textContent=current.length+' bells in '+time.toFixed(2)+' seconds'
      $('dialog').hidden=false
      $('continue').hidden=true
      $('restart').classList.add('accent')
      $('pause').disabled=true
      sound([523,659,784,1046])
    }
  }
  function release(){
    keyboard.clear()
    queuedJump=false
    queuedUse=false
  }
  function pause(){
    if(editing() || state==='won')return
    release()
    state=active()?'paused':'playing'
    $('pause').textContent=active()?'Ⅱ':'▶'
    $('pause').setAttribute('aria-label',active()?'Pause':'Resume')
    $('dialog').hidden=active()
    $('result').textContent=collected.length+' of '+goals()+' bells'
    $('dialogTitle').textContent='Paused'
    $('continue').hidden=false
    previous=performance.now()
    renderSaveButtons()
  }
  function runTick(x,z,jump,use) {
    if(jump&&engine.grounded())sound([360,527])
    engine.step_action(x,z,jump,use)
    const last=record.at(-1)
    if(last&&last[1]===x&&last[2]===z&&last[3]===jump&&!!last[4]===use)last[0]++
    else record.push([1,x,z,jump,use])
  }
  function advance(ms){
    if(!active())return
    acc+=ms
    const pressed=(a,b)=>Number(keyboard.has(a)||keyboard.has(b))
    const x=pressed('ArrowRight','KeyD')-pressed('ArrowLeft','KeyA')
    const z=pressed('ArrowDown','KeyS')-pressed('ArrowUp','KeyW')
    let changes=false
    while (acc+1e-7>=tickMs && active()){
      runTick(x,z,queuedJump,queuedUse)
      queuedJump=queuedUse=false
      acc-=tickMs
      changes=true
      if(goals()&&engine.completed().length===goals())break
    }
    if(changes)draw()
  }
  function loop(now){
    const elapsed=now-previous
    previous=now
    if(!manual&&active() && !document.hidden){
      try{advance(Math.min(elapsed,250))}
      catch(e){pause();notify(String(e),0)}
    }
    requestAnimationFrame(loop)
  }
  function reset(){
    creator?.stop()
    notify('')
    try{engine.start_play()}
    catch(e){notify(String(e),0);return}
    state='playing'
    release()
    selected=undefined
    record=[]
    eventRevision=0
    document.body.classList.remove('editing')
    $('creator').hidden=true
    $('dialog').hidden=true
    $('create').textContent='Edit map'
    $('pause').textContent='Ⅱ'
    $('pause').disabled=false
    $('pause').setAttribute('aria-label','Pause')
    $('restart').classList.remove('accent')
    for (const b of $('dialog').querySelectorAll('[data-save]'))b.remove()
    stage.editing(false)
    stage.reset(doc(),engine.layout())
    previous=performance.now();time=0;acc=0;collected=[]
    draw()
  }
  function renderSaveButtons(){
    for(const b of $('dialog').querySelectorAll('[data-save]'))b.remove()
    if(state!=='paused')return
    const add=(label,fn)=>{
      const el=document.createElement('button')
      el.textContent=label;el.dataset.save=''
      el.addEventListener('click',()=>{try{fn()}catch(e){notify(String(e))}})
      $('dialog').appendChild(el)
    }
    add('Save run',()=>{
      localStorage.setItem(saveKey+'/play',JSON.stringify({schema:1,authored:engine.authored(),record}))
      notify('Run saved on this device.')
      renderSaveButtons()
    })
    add('Load run',()=>{
      const raw=localStorage.getItem(saveKey+'/play')
      if(!raw)throw Error('There is no saved run for this map.')
      const saved=JSON.parse(raw)
      if(saved.schema!==1 || saved.authored!==engine.authored() || !Array.isArray(saved.record)) throw Error('Open the matching map to load this run.')
      let total=0
      for(const row of saved.record) {
        if(!Array.isArray(row)||![4,5].includes(row.length)||!Number.isSafeInteger(row[0])||row[0]<=0||
          (row.length===5&&typeof row[4]!=='boolean')||
          ![-1,0,1].includes(row[1])||![-1,0,1].includes(row[2])||typeof row[3]!=='boolean')
          throw Error('Saved controls are invalid.')
        total+=row[0]
        if(total>360000)throw Error('Run is too long to replay safely in this tab.')
      }
      engine.start_play()
      for(const [frames,x,z,jump,use] of saved.record)for(let i=0;i<frames;i++)engine.step_action(x,z,jump,!!use)
      record=saved.record
      acc=0;pause();draw()
    })
  }

  function renderEdit(fit=false) {
    const data=doc()
    harbor=data.theme==='harbor'
    document.title=$('name').textContent=data.name
    stage.reset(data,engine.layout(),fit)
    if(!stage.part(selected))selected=undefined
    stage.select(selected)
    creator.render(data,selected)
  }
  async function enterEditor(){
    if(editing())return reset()
    notify('')
    state='editing'; release(); collected=[];time=0
    engine.stop_play()
    $('dialog').hidden=true
    $('creator').hidden=false
    document.body.classList.add('editing')
    $('create').textContent='Play'
    stage.editing(true)
    if(!creator) {
      const module=await import('./creator.mjs')
      creator=module.createTools({
        host:$('creator'), stage, manifest, notify, saveKey, original,
        active:editing, engine:()=>engine,selected:()=>selected,
        refresh:renderEdit, select:id=>{selected=id;stage.select(id);creator.render(doc(),id)},
        replace(raw){
          const incoming=new SceneEditor(raw)
          engine.free()
          engine=incoming
          selected=undefined
          renderEdit(true)
        },
      })
    }
    renderEdit(!opened)
    opened=true
  }

  for(const b of document.querySelectorAll('[data-projection]'))b.onclick=()=>setCamera(b.dataset.projection)
  $('zoomOut').onclick=()=>stage.adjustZoom(.8)
  $('zoomIn').onclick=()=>stage.adjustZoom(1.25)
  $('center').onclick=()=>stage.adjustZoom(0)
  $('pause').onclick=$('continue').onclick=pause
  $('restart').onclick=reset
  $('create').onclick=()=>enterEditor().catch(e=>{notify(String(e),0);reset()})
  $('sound').onclick=()=>{
    $('sound').setAttribute('aria-pressed',String($('sound').getAttribute('aria-pressed')!=='true'))
    sound([660,880])
  }
  function keyDown(code){
    if(!active())return
    if(code==='Space' && !keyboard.has(code))queuedJump=true
    if(code==='KeyE' && !keyboard.has(code))queuedUse=true
    keyboard.add(code)
  }
  window.addEventListener('keydown',e=>{
    if(['INPUT','TEXTAREA','SELECT'].includes(e.target.tagName)||e.ctrlKey||e.metaKey||e.altKey)return
    if(e.code==='KeyF'&&!e.repeat){
      if(document.fullscreenElement)void document.exitFullscreen()
      else document.documentElement.requestFullscreen().catch(()=>notify('Full screen is unavailable.'))
    }
    if(editing())return
    if(e.code==='Escape'&&!e.repeat)pause()
    if(e.code==='KeyR'&&!e.repeat)reset()
    if(codes.includes(e.code)){
      if(!active() && e.target.closest('button'))return
      e.preventDefault();keyDown(e.code)
    }
  })
  window.addEventListener('keyup',e=>keyboard.delete(e.code))
  for(const button of document.querySelectorAll('[data-code]')){
    button.onpointerdown=e=>{button.setPointerCapture(e.pointerId);keyDown(button.dataset.code)}
    button.onlostpointercapture=()=>keyboard.delete(button.dataset.code)
  }
  window.addEventListener('blur',release)
  document.addEventListener('visibilitychange',()=>{if(document.hidden&&active())pause()})
  window.advanceTime=ms=>{if(Number.isFinite(ms)&&ms>0)advance(ms)}
  window.render_game_to_text=()=>JSON.stringify({
    state, projection:stage.mode(), renderer:stage.renderer, tick:engine.tick(),
    coordinates:'metres, X east, Y up, Z south. WASD or arrows, Space to jump.',
    player:stage.player()?.node.id, grounded:engine.grounded(),selected,prompt:engine.prompt(),events:engine.event_revision(),
    completed:collected, goals:goals(), objects:stage.positions(),handles:stage.handles(),
    undo:engine.can_undo(),redo:engine.can_redo(),
  })
  notify('')
  reset()
  setCamera(['map','iso','world'].includes(query.get('view'))?query.get('view'):'world')
  requestAnimationFrame(loop)
}
launch().catch(error=>{notify('Could not open this map. '+error,0);console.error(error)})
