@group(0) @binding(0) var<uniform> cam: vec4f;
struct V {
 @builtin(position) pos: vec4f,
 @location(0) color: vec3f,
 @location(1) bary: vec3f,
}
fn orbit(p: vec3f) -> vec3f {
 let x = cos(cam.x)*p.x + sin(cam.x)*p.z;
 let z = cos(cam.x)*p.z - sin(cam.x)*p.x;
 return vec3f(x,cos(cam.y)*p.y-sin(cam.y)*z,sin(cam.y)*p.y+cos(cam.y)*z);
}
@vertex fn vs(@location(0) p: vec3f, @location(1) n: vec3f, @location(2) c: vec3f, @builtin(vertex_index) i:u32) -> V {
 var o:V;
 let r=orbit(p);
 o.pos=vec4f(r.xy*cam.z,0.5-r.z*0.53,1.0);
 let norm=orbit(n);
 let key=max(0.0,dot(norm,normalize(vec3f(-0.5,0.9,0.6))));
 let fill=max(0.0,dot(norm,normalize(vec3f(0.7,0.3,-0.6))));
 o.color=c*(vec3f(0.26,0.29,0.34)+key*vec3f(0.84,0.81,0.73)+fill*vec3f(0.4,0.5,0.65));
 let corner=i%3u; o.bary=select(vec3f(0.),vec3f(1.),vec3u(corner)==vec3u(0u,1u,2u));
 return o;
}
@fragment fn fs(i:V) -> @location(0) vec4f {
 let s=smoothstep(vec3f(0.0),max(fwidth(i.bary),vec3f(0.000001))*0.85,i.bary);
 let edge=1.0-min(s.x,min(s.y,s.z));
 return vec4f(mix(i.color,vec3f(0.025,0.03,0.04),edge*cam.w),1.0);
}
