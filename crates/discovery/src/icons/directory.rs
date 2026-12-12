//! Exact sites with a non-root or separate official static icon endpoint.
//! Only the checked-in sites in the general directory can reach this table.
//! The publisher's front page or documentation declares the artwork. Never
//! follow a runtime favicon link, resolve a third-party favicon service or
//! transmit an account name, browsing context or marketplace listing.

// The publisher publicly identifies the same organization for these sites at
// https://discord.com/servers/93774835750014976. No server access is required.
pub(super) const RESOURCE: &str =
    "https://cdn.discordapp.com/icons/93774835750014976/b242d8d638e268717eb0ab9ef514ebbe.png";

pub(super) const ARTISTECH: &str = "https://images.squarespace-cdn.com/content/v1/5ac3c99f8ab7224b0beaa8be/1550618662923-MFUMP9KBLETTRMFVUXGV/favicon.ico";

/// Publisher-owned artwork identified by the organization's official profile.
/// The source ID, direct asset path and reviewed artwork digest must agree.
/// This also distinguishes legacy Freepik and Iconfinder on a shared host.
pub(super) fn publisher(id: &str) -> Option<(&'static str, &'static str)> {
    Some(match id {
        // The publisher's GraphicRiver profile explicitly links both
        // bevouliin.com and dribbble.com/bevouliin.
        "bevouliin" => (
            "https://cdn.dribbble.com/users/375867/avatars/normal/6a31b5789fb6fbc9fcde6aa13453f802.jpg",
            "8b5d300377b9dbd9b3ecc67f6e611b863a134a005481e1056bfe1a4dc213fcba",
        ),
        "cocos" => (
            "https://avatars.githubusercontent.com/u/6937061",
            "e9a9cb0f56983ab369b86f34c3d093e9f7198f222522e1517dab8cd60ad1de30",
        ),
        "ccmixter--publisher" => (
            ARTISTECH,
            "af1b7c8aadcd60169d36f0286c0cdd6584c9dd2d2964a22c509d192c2918bbc1",
        ),
        "cults3d" => (
            "https://avatars.githubusercontent.com/u/13114817",
            "99330bf3debcf7696d6950a48828346f3f5da8de80df3c3339ff770604531a07",
        ),
        "effekseer" => (
            "https://avatars.githubusercontent.com/u/5723431",
            "ae5e9843a3b8ed4a1f090133b94840339379f41c74f31a7e9db902a299cdefde",
        ),
        "freepik" | "flaticon" | "storyset" => (
            "https://avatars.githubusercontent.com/u/47106017",
            "8112169f5e61a455585bce92ba3c85709e36c91d51decfc208361670b7d05676",
        ),
        "iconfinder" => (
            "https://avatars.githubusercontent.com/u/1112957",
            "08d676018465387879efbf6517e2f719991bd540e2a9404ae769e27ca752fef9",
        ),
        "lpc-generator" => (
            "https://avatars.githubusercontent.com/u/193333141",
            "e2a2e432ec8aa332f47f5fc156f08f8048991542d2472aa7a0f5971baec64e34",
        ),
        "met" => (
            "https://avatars.githubusercontent.com/u/13870646",
            "1d6523c0c489ea9fa16af3be964b82f3d332570d7dd8d3d8021d340d0106af57",
        ),
        "minecraft-marketplace" => (
            "https://avatars.githubusercontent.com/u/1162641",
            "fc4a1e7c6329a9c3774dcb6e445df8b1770cf3f32e311365c66c50476e2f02f1",
        ),
        "models-resource" | "sounds-resource" | "textures-resource" => (
            RESOURCE,
            "83bf154c5f6cf020e891bbfcaf6901f33fbe4b24584589255a6853d194a785fd",
        ),
        // Public discovery icon on the official PlanetMinecraft community page.
        "planet-minecraft" => (
            "https://cdn.discordapp.com/icons/148918820801609728/4dc632697256f16afd4cf3d0cc46cbd1.png",
            "a544eaac585ff58c7666fd278f5066a639f78f5b135e3863b211f9171ff9f99d",
        ),
        "pixabay" => (
            "https://avatars.githubusercontent.com/u/7993082",
            "308c5d2a3968ce46bbb27584654d3a39c5ebc970bfaf0350ad5a54ede75ce6fe",
        ),
        "smithsonian" => (
            "https://avatars.githubusercontent.com/u/3631392",
            "28367c7e9ae538eafa68e396a52a26ce9c4cca8f5caa2ef367932bb8c05d9e77",
        ),
        "wwise" => (
            "https://avatars.githubusercontent.com/u/7315820",
            "9cf7af2610e492c2d323059e81943cbd97570fad77fc7fd4c5bc8650545d359f",
        ),
        _ => return None,
    })
}

pub(super) fn artwork(host: &str) -> Option<&'static str> {
    Some(match host {
        "00gamedevs.com" => "https://00gamedevs.com/favicon-profile-v2.png",
        "3dtextures.me" => "https://3dtextures.me/wp-content/uploads/2019/01/3dtextures.png",
        "accad.osu.edu" => "https://accad.osu.edu/themes/custom/asc_bux/favicon.ico",
        "addon.devs.beer" => "https://addon.devs.beer/favicon.svg",
        "ansimuz.com" => "https://public-files.gumroad.com/350y0c7wwy30nqq766d1ksogrj2m",
        "app.gazebosim.org" => "https://app.gazebosim.org/assets/icon/favicon.ico",
        "bigsoundbank.com" => "https://bigsoundbank.com/images/favicon_192.png",
        "blackspire.gumroad.com" => "https://public-files.gumroad.com/vw5c45ye9ob3gqtgng155axt3cl6",
        "ccmixter.org" => "https://dig.ccmixter.org/favicon.ico",
        "cesium.com" => "https://cesium.com/cesium-logomark-192.png",
        "chunkfactory.com" => "https://chunkfactory.com/favicon.png",
        "dev.bukkit.org" => "https://media.forgecdn.net/avatars/97/684/636293448268093543.png",
        "elitecreatures.com" => "https://elitecreatures.com/images/elite_creatures_logo.svg",
        "flippednormals.com" => "https://flippednormals.com/cdn/shop/files/icon_transparent.png",
        "fonts.google.com" => {
            "https://www.gstatic.com/images/branding/product/2x/google_fonts_64dp.png"
        }
        "freemusicarchive.org" => "https://freemusicarchive.org/img/favicon.svg",
        "freepbr.com" => {
            "https://freepbr.com/wp-content/uploads/2023/03/cropped-freepbrlogo3-512x512-1-32x32.jpg"
        }
        "gitlab.com" => "https://about.gitlab.com/images/ico/favicon-32x32.png",
        "godotshaders.com" => "https://godotshaders.com/wp-content/uploads/2021/01/favicon.png",
        "graphicburger.com" => {
            "https://graphicburger.com/wp-content/uploads/2026/10/cropped-site-icon-512-pixel-32x32.png"
        }
        "hangar.papermc.io" => "https://hangar.papermc.io/favicon/apple-touch-icon.png",
        "iconify.design" => "https://iconify.design/apple-touch-icon.png",
        "iconmonstr.com" => {
            "https://iconmonstr.com/wp-content/themes/iconmonstr/assets/ico/2.0.0/favicon.ico"
        }
        "jinxxy.com" => "https://jinxxy.com/icon.png",
        "mocap.cs.cmu.edu" => "https://www.cs.cmu.edu/favicon.ico",
        "mocaponline.com" => "https://mocaponline.com/cdn/shop/files/Logo_for_info_card.png",
        "mod.io" => "https://docs.mod.io/img/favicon.ico",
        "mythiccraft.io" => {
            "https://mythiccraft.io/data/assets/logo/MythicCraft-Colored-ALT1-Icon.png"
        }
        "openpixelproject.com" => "https://www.openpixelproject.com/wp-content/uploads/o-1.png",
        "opentopography.org" => {
            "https://opentopography.org/sites/opentopography.org/files/favicon.ico"
        }
        "resourcepack.net" => "https://resourcepack.net/wp-content/themes/rp/favicon.ico",
        "scanthe.world" => "https://scanthe.world/icon.png",
        "science.nasa.gov" => {
            "https://science.nasa.gov/wp-content/plugins/nasa-hds-core-setup/assets/favicons/apple-touch-icon-57x57.png"
        }
        "simpleicons.org" => "https://simpleicons.org/simpleicons-icon.png",
        "sonniss.com" => {
            "https://cdn.sonniss.com/storage/2026/08/cropped-ORIG-favicon-C-blackcircle-512-1-32x32.png"
        }
        "splice.com" => "https://splicedotcom-static-staging.splice.com/images/webclip.png",
        "substance3d.adobe.com" => {
            "https://source-prod.ethos551-prod-va6.ethos.adobe.net/assets/favicon-32x32.png"
        }
        "superhivemarket.com" => {
            "https://assets.superhivemarket.com/site_assets/images/favicon/favicon-32x32.png"
        }
        "syntystore.com" => {
            "https://syntystore.com/cdn/shop/files/Black_Synty_logo_4x_Square_128x128.png"
        }
        "velvetyne.fr" => "https://velvetyne.fr/greve/css/images/favicon.svg",
        "voxel.shop" => "https://r2-shop-icon.voxel.shop/default/1",
        "vrchat.com" => {
            "https://images.squarespace-cdn.com/content/v1/5f0770791aaf57311515b23d/ceb65abe-afdd-480b-a285-bb066bc44239/favicon.ico"
        }
        "www.asoundeffect.com" => "https://www.asoundeffect.com/favicon.ico/",
        "www.blockbench.net" => "https://blockbench.net/favicon.png",
        "www.buymeacoffee.com" => "https://help.buymeacoffee.com/assets/favicon",
        "www.cgbookcase.com" => "https://www.cgbookcase.com/favicon.png",
        "www.curseforge.com" => "https://docs.curseforge.com/img/favicon.ico",
        "www.drawkit.com" => {
            "https://cdn.prod.website-files.com/682d1c6b3c16bb956eafd69b/682d1c6b3c16bb956eafd83c_DrawKit-favicon.png"
        }
        "www.epidemicsound.com" => {
            "https://www.epidemicsound.com/staticfiles/public-pages/icon.ico"
        }
        "www.fontshare.com" => "https://www.fontshare.com/static/favicon.png",
        "www.framer.com" => "https://www.framer.com/creators/seo/favicon-light.png",
        "www.gamedevmarket.net" => "https://www.gamedevmarket.net/favicon.png",
        "www.grabcraft.com" => "https://www.grabcraft.com/favicon-96.png",
        "www.humaaans.com" => {
            "https://cdn.prod.website-files.com/5bff8886c3964a992e90d465/5c00a0ccd86e9656ff7c748a_favicon-32.png"
        }
        "www.lemonsqueezy.com" => {
            "https://cdn.prod.website-files.com/6347244ba8d63489ba51c08e/6347244ba8d6341f3f51c0da_63071714fb42aa33dd948e49_favixon.webp"
        }
        "www.loc.gov" => "https://www.loc.gov/static/images/favicons/favicon.ico",
        "www.littleroom.dev" => {
            "https://static.wixstatic.com/media/838de1_56cbe43881fb45858f3c184dbdf87ea0~mv2.png/v1/fill/w_426,h_146,al_c/logowithtext.png"
        }
        "www.minemev.com" => "https://cdn.minemev.com/static/base_images/favicon.336129eb691a.ico",
        "www.myfonts.com" => "https://www.myfonts.com/cdn/shop/files/MyFonts_Favicon_small.png",
        "www.naturalearthdata.com" => {
            "https://www.naturalearthdata.com/wp-content/themes/NEV/images/nev_logo.png"
        }
        "www.printables.com" => "https://www.prusa3d.com/apple-touch-icon.png",
        "www.openpeeps.com" => {
            "https://cdn.prod.website-files.com/5e51b3b0337309d672efd94c/5e51ce488c34f8b713499e29_icon32w.png"
        }
        "www.patreon.com" => "https://c5.patreon.com/external/favicon/rebrand/favicon-32.png",
        "www.radix-ui.com" => "https://www.radix-ui.com/favicon.png",
        "www.rokoko.com" => {
            "https://cdn.prod.website-files.com/5e6b63ac3b6e253f11889f39/637b5253cdac98ae8b3159d5_rokoko.com_logo.png"
        }
        "www.shapefest.com" => "https://framerusercontent.com/images/SRrYd5zBzBzS5v5dFnqVgjUbQ.png",
        "www.subscribestar.com" => {
            "https://assets.subscribestar.com/assets/public/images/favicons/apple-icon-57x57-8ae105b0252e7c32ebae49ab28dd8fa7.png"
        }
        "www.tebex.io" => "https://www.tebex.io/favicon.png",
        "www.tipeee.com" => "https://en.tipeee.com/img/favicons/apple-touch-icon.png",
        "www.untitledui.com" => {
            "https://cdn.prod.website-files.com/636496d3f0ebfdaba9784655/6708848510bc3d367ad6d289_favicon-32px.png"
        }

        _ => return None,
    })
}
