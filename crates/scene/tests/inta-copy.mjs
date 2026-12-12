// Materialize exactly the reviewed runtime into the ignored test area. No recursion.
// Supply the locally authorized, read-only runtime directory. No source paths are persisted.
import {createHash} from 'node:crypto'
import {readFile,writeFile,mkdir,realpath,lstat} from 'node:fs/promises'
import {resolve,join,dirname,relative,isAbsolute} from 'node:path'
const pin='20958b32eb1b0e4e2392c8adb7af7287ddd22f707db93a4f4320bfd340f0875c'
const digest=b=>createHash('sha256').update(b).digest('hex')
const destination=resolve('target/mw-scene-tests/private-game')
const source=process.argv[2]&&resolve(process.argv[2])
if(!source||source===destination||await realpath(source)!==source)throw Error('Pass the authorized direct Free Roam runtime folder.')
async function checked(root,name){
  const path=join(root,name)
  const rel=relative(root,path)
  if(!rel||isAbsolute(rel)||rel.startsWith('..')||await realpath(path)!==path)throw Error('Expected a direct file')
  const info=await lstat(path)
  if(!info.isFile()||info.isSymbolicLink()||info.size>128*1024*1024)throw Error('Unrecognized source entry')
  return readFile(path)
}
async function put(name,data){
  const path=join(destination,name)
  const rel=relative(destination,path)
  if(isAbsolute(rel)||rel.startsWith('..'))throw Error('Unexpected entry')
  await mkdir(dirname(path),{recursive:true})
  if(await realpath(dirname(path))!==dirname(path))throw Error('Redirected test directory')
  try{await writeFile(path,data,{flag:'wx'})}
  catch(error){if(error.code!=='EEXIST')throw error}
  if(digest(await checked(destination,name))!==digest(data))throw Error('Changed test file '+name)
}
const raw=await checked(source,'manifest.json')
if(digest(raw)!==pin)throw Error('Requalify the runtime before copying it.')
const manifest=JSON.parse(raw)
let total=0
for(const row of manifest.files){
  const data=await checked(source,row.path)
  if(data.length!==row.bytes||digest(data)!==row.sha256)throw Error('Changed source file '+row.path)
  await put(row.path,data)
  total+=data.length
}
await put('manifest.json',raw)
console.log({schema:'mw-test-copy/1',revision:manifest.revision,files:manifest.files.length,bytes:total,receipt:pin})
