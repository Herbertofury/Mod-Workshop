use serde::{Deserialize, Serialize};
use std::{fmt, str::FromStr};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Profile { SkyrimSe, SkyrimVr, Fallout4, Fallout4Vr, Starfield, Sims4, Oblivion, OblivionRemastered, Standalone, MinecraftJava, MinecraftBedrock, Hytale }
impl Profile {
    pub const ALL: [Self; 12] = [Self::SkyrimSe, Self::SkyrimVr, Self::Fallout4, Self::Fallout4Vr, Self::Starfield, Self::Sims4, Self::Oblivion, Self::OblivionRemastered, Self::Standalone, Self::MinecraftJava, Self::MinecraftBedrock, Self::Hytale];
    pub fn id(self) -> &'static str { match self { Self::SkyrimSe=>"skyrim-se", Self::SkyrimVr=>"skyrim-vr", Self::Fallout4=>"fallout4", Self::Fallout4Vr=>"fallout4-vr", Self::Starfield=>"starfield", Self::Sims4=>"sims4", Self::Oblivion=>"oblivion", Self::OblivionRemastered=>"oblivion-remastered", Self::Standalone=>"standalone", Self::MinecraftJava=>"minecraft-java", Self::MinecraftBedrock=>"minecraft-bedrock", Self::Hytale=>"hytale" } }
}
impl fmt::Display for Profile { fn fmt(&self, f:&mut fmt::Formatter<'_>)->fmt::Result { f.write_str(self.id()) } }
impl FromStr for Profile { type Err=String; fn from_str(s:&str)->Result<Self,Self::Err>{Self::ALL.into_iter().find(|p|p.id()==s).ok_or_else(||format!("unknown profile: {s}"))} }
#[cfg(test)] mod tests { use super::*; #[test] fn roundtrip(){ for p in Profile::ALL { assert_eq!(p.id().parse::<Profile>().unwrap(),p); assert_eq!(serde_json::to_string(&p).unwrap(),format!("\"{}\"",p.id())); } assert!("../bad".parse::<Profile>().is_err()); } }
