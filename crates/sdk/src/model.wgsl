struct Camera {
 lens: vec4f,
 settings: vec4f,
 selection: vec4f,
 environment: array<vec4f,9>,
}
@group(0) @binding(0) var<uniform> camera: Camera;
@group(0) @binding(1) var colors: texture_2d_array<f32>;
@group(0) @binding(2) var materialSampler: sampler;
struct Map {
 layer: vec4f, // texture index, coordinate set, rotation sine and cosine
 transform: vec4f, // offset and scale
}
struct Surface {
 maps: array<Map,5>,
 factors: vec4f, // metalness, roughness, normal scale and ambient occlusion strength
 emission: vec4f, // linear emissive color and unlit flag
}
@group(0) @binding(3) var<storage,read> surfaces: array<Surface>;
struct V {
 @builtin(position) pos: vec4f,
 @location(0) color: vec3f,
 @location(1) bary: vec3f,
 @location(2) uv: vec3f,
 @location(3) material: vec4f,
 @location(4) normal: vec3f,
 @location(5) view: vec3f,
}
fn irradiance(n:vec3f)->vec3f {
 let a=camera.environment;
 let l0=a[0].rgb;
 let l1=a[1].rgb*n.x+a[2].rgb*n.y+a[3].rgb*n.z;
 let l2=a[4].rgb*(n.x*n.y)+a[5].rgb*(n.y*n.z)+a[6].rgb*(3.*n.z*n.z-1.)+
        a[7].rgb*(n.x*n.z)+a[8].rgb*(n.x*n.x-n.y*n.y);
 return max(vec3f(0.),l0+l1+l2);
}
fn orbit(p: vec3f) -> vec3f {
 let cam=camera.lens;
 let x = cos(cam.x)*p.x + sin(cam.x)*p.z;
 let z = cos(cam.x)*p.z - sin(cam.x)*p.x;
 return vec3f(x,cos(cam.y)*p.y-sin(cam.y)*z,sin(cam.y)*p.y+cos(cam.y)*z);
}
@vertex fn vs(@location(0) p: vec3f, @location(1) n: vec3f, @location(2) c: vec3f, @location(3) uv:vec3f, @location(4) material:vec4f, @builtin(vertex_index) i:u32) -> V {
 var o:V;
 let cam=camera.lens;
 let r=orbit(p);
 o.pos=vec4f(r.xy*cam.z+camera.settings.xy,0.5-r.z*0.53,1.0);
 let t=camera.settings.z;
 let base=orbit(n);
 var norm=base;
 if t!=0. {
   norm=vec3f(base.x*cos(t)+base.z*sin(t),base.y,base.z*cos(t)-base.x*sin(t));
 }
 let key=max(0.0,dot(norm,normalize(vec3f(-0.5,0.9,0.6))));
 let fill=max(0.0,dot(norm,normalize(vec3f(0.7,0.3,-0.6))));
 o.color=c*(vec3f(0.26,0.29,0.34)+key*vec3f(0.84,0.81,0.73)+fill*vec3f(0.4,0.5,0.65));
 o.uv=uv;
 o.material=material;
 if camera.selection.y>0. {o.color=c*irradiance(norm);}
 if material.w>=0. {o.color=c;}
 o.normal=base;
 o.view=r;
 let corner=i%3u; o.bary=select(vec3f(0.),vec3f(1.),vec3u(corner)==vec3u(0u,1u,2u));
 return o;
}

fn edges(i:V) -> f32 {
 let s=smoothstep(vec3f(0.0),max(fwidth(i.bary),vec3f(0.000001))*0.85,i.bary);
 return 1.0-min(s.x,min(s.y,s.z));
}
fn display(color:vec3f,edge:f32)->vec4f {
 var lit=color*camera.settings.w;
 if camera.selection.y>0. {lit=lit/(1.+lit);}
 return vec4f(mix(lit,vec3f(0.025,0.03,0.04),edge*camera.lens.w),1.);
}
@fragment fn plain(i:V) -> @location(0) vec4f {
 return display(i.color,edges(i));
}

fn linear(rgb:vec3f)->vec3f {
 return select(pow((rgb+0.055)/1.055,vec3f(2.4)),rgb/12.92,rgb<=vec3f(0.04045));
}
fn available(slot:Map,i:V)->bool {
 return slot.layer.x>=0. && (u32(round(i.uv.z)) & (1u<<u32(slot.layer.y)))!=0u;
}
fn transform(slot:Map,uv0:vec2f,uv1:vec2f)->vec2f {
 let p=select(uv0,uv1,slot.layer.y>0.)*slot.transform.zw;
 return vec2f(p.x*slot.layer.w-p.y*slot.layer.z,p.y*slot.layer.w+p.x*slot.layer.z);
}
fn sampleMap(slot:Map,i:V)->vec4f {
 if !available(slot,i) {return vec4f(1.);}
 let uv=transform(slot,i.uv.xy,i.material.xy)+slot.transform.xy;
 return textureSampleLevel(colors,materialSampler,uv,i32(slot.layer.x),0.);
}
fn unit(v:vec3f)->vec3f {
 return v*inverseSqrt(max(1.e-14,dot(v,v)));
}
// Cook-Torrance direct illumination with GGX distribution, Smith masking and Schlick Fresnel.
fn illuminate(n:vec3f,l:vec3f,albedo:vec3f,metal:f32,roughness:f32)->vec3f {
 let v=vec3f(0.,0.,1.);
 let h=unit(l+v);
 let nl=max(0.,dot(n,l));
 let nv=max(0.001,dot(n,v));
 let nh=max(0.,dot(n,h));
 let vh=max(0.,dot(v,h));
 let a=roughness*roughness;
 let a2=a*a;
 let b=nh*nh*(a2-1.)+1.;
 let ggx=a2/max(1.e-7,3.14159265*b*b);
 let maskL=nv*sqrt(nl*nl*(1.-a2)+a2);
 let maskV=nl*sqrt(nv*nv*(1.-a2)+a2);
 let visibility=0.5/max(1.e-6,maskL+maskV);
 let f0=mix(vec3f(0.04),albedo,metal);
 let fresnel=f0+(1.-f0)*pow(1.-vh,5.);
 let diffuse=albedo*(1.-metal)/3.14159265;
 return nl*((1.-fresnel)*diffuse+fresnel*(visibility*ggx));
}
@fragment fn fs(i:V) -> @location(0) vec4f {
 let edge=edges(i);
 let dx=dpdx(i.view);
 let dy=dpdy(i.view);
 let uvDx=dpdx(vec4f(i.uv.xy,i.material.xy));
 let uvDy=dpdy(vec4f(i.uv.xy,i.material.xy));
 if camera.selection.x>=0. && abs(camera.selection.x-i.material.w)>0.5 {discard;}
 if i.material.w<0. {return display(i.color,edge);}
 let surface=surfaces[u32(round(i.material.w))];
 let base=sampleMap(surface.maps[0],i);
 if base.a<i.material.z {discard;}
 let albedo=i.color*linear(base.rgb);
 if surface.emission.w>0. {return display(albedo,edge);}
 let packed=sampleMap(surface.maps[1],i);
 let metal=surface.factors.x*packed.b;
 let rough=clamp(surface.factors.y*packed.g,0.065,1.);
 var n=unit(i.normal);
 let detail=surface.maps[2];
 if available(detail,i) {
   let du=transform(detail,uvDx.xy,uvDx.zw);
   let dv=transform(detail,uvDy.xy,uvDy.zw);
   let det=du.x*dv.y-du.y*dv.x;
   if abs(det)>1.e-12 {
     let tangent=unit((dx*dv.y-dy*du.y)*sign(det));
     let bitangent=unit((dy*du.x-dx*dv.x)*sign(det));
     let local=sampleMap(detail,i).xyz*2.-1.;
     n=unit((tangent*local.x+bitangent*local.y)*surface.factors.z+n*local.z);
   }
 }
 let theta=camera.settings.z;
 let c=cos(theta);
 let s=sin(theta);
 let key=unit(vec3f(-0.5*c-0.6*s,0.9,0.6*c-0.5*s));
 let fill=unit(vec3f(0.7*c+0.6*s,0.3,-0.6*c+0.7*s));
 let occlusion=mix(1.,sampleMap(surface.maps[3],i).r,surface.factors.w);
 let glow=linear(sampleMap(surface.maps[4],i).rgb)*surface.emission.rgb;
 if camera.selection.y>0. {
   let world=vec3f(n.x*c+n.z*s,n.y,n.z*c-n.x*s);
   let diffuse=irradiance(world)*(1.-metal)*albedo;
   let reflected=reflect(vec3f(-s,0.,-c),world);
   let broad=mix(irradiance(reflected),camera.environment[0].rgb,rough*rough);
   let specular=mix(vec3f(0.04),albedo,metal)*broad;
   return display((diffuse+specular)*occlusion+glow,edge);
 }
 let sky=mix(vec3f(0.21,0.17,0.15),vec3f(0.32,0.39,0.49),0.5+0.5*n.y);
 var color=albedo*sky*occlusion;
 color+=illuminate(n,key,albedo,metal,rough)*vec3f(3.0,2.86,2.64);
 color+=illuminate(n,fill,albedo,metal,rough)*vec3f(1.2,1.55,2.2);
 return display(color+glow,edge);
}
