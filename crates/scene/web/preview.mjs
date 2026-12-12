// Optional development preview for a packaged game. A static HTTPS host can serve the same files.
import { createServer } from 'node:http'
import { createReadStream } from 'node:fs'
import { readFile, realpath, stat } from 'node:fs/promises'
import { extname, dirname, resolve, sep } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = await realpath(dirname(fileURLToPath(import.meta.url)))
const data = async name => JSON.parse(await readFile(resolve(root,name),'utf8'))
const runtime = await data('runtime.json')
const manifest = await data('assets.json')
const allowed = new Set(['scene.json','assets.json','CREDITS.txt','runtime.json',...Object.keys(runtime.files)])
for (const asset of manifest.assets) {
  if (!asset.path?.startsWith('assets/')) throw new Error('Preview needs a packaged asset folder')
  allowed.add(asset.path)
  for (const dep of asset.dependencies) allowed.add(asset.path.slice(0,asset.path.lastIndexOf('/')+1)+dep.path)
}
const mime={'.mjs':'text/javascript','.js':'text/javascript','.wasm':'application/wasm',
  '.html':'text/html; charset=utf-8','.css':'text/css','.json':'application/json',
  '.jpg':'image/jpeg','.jpeg':'image/jpeg','.png':'image/png','.webp':'image/webp',
  '.glb':'model/gltf-binary','.gltf':'model/gltf+json','.txt':'text/plain; charset=utf-8'}
const server=createServer(async (req,res)=>{
  try {
    if (req.headers.host!=='127.0.0.1:'+server.address().port || !['GET','HEAD'].includes(req.method)) throw Error()
    const name=decodeURIComponent(new URL(req.url,'http://127.0.0.1').pathname.slice(1))||'index.html'
    if (!allowed.has(name) || name.includes('\\') || name.includes(':') || name.split('/').some(x=>!x||x==='.'||x==='..')) throw Error()
    const file=resolve(root,name)
    if (!file.startsWith(root+sep) || await realpath(file)!==file) throw Error()
    const info=await stat(file)
    if (!info.isFile()) throw Error()
    res.writeHead(200,{'Content-Type':mime[extname(file).toLowerCase()]||'application/octet-stream',
        'Cache-Control':'no-store','Content-Length':info.size,'X-Content-Type-Options':'nosniff',
        'Cross-Origin-Resource-Policy':'same-origin'})
    if (req.method==='HEAD') res.end()
    else createReadStream(file).on('error',()=>res.destroy()).pipe(res)
  } catch {
    res.writeHead(404)
    res.end('File is outside the project or missing')
  }
})
const port=Number(process.argv[2] || '0')
server.listen(port,'127.0.0.1',()=>console.log('http://127.0.0.1:'+server.address().port+'/'))
