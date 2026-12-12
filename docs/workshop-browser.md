# Browser and site sign-in

## Return to a site

Open **Accounts → Websites**. The list groups sites by login destination. For example, **itch.io** has one sign-in and one purchases link for 17 creator and pack pages, and **GitHub** has one sign-in for 21 repositories. Expand the count to show related links or search for the page directly. Choose a profile on the right, select **Sign in**, and finish the site's own form in the native window. Use **Visit** on the same row and profile to return. Check the site's account menu to confirm the active account or sign out. Only the site can set a remembered session and decide when it expires. Closing the window preserves eligible sessions. Switching profiles leaves the original profile intact.

An external-link icon opens the normal system browser. That browser has its own sessions. Use it for identity checks, passkeys, popups, downloads or other behavior the preview cannot complete. The two browsers do not exchange account data. The source directory includes reviewed entry points. It does not certify compatibility with each website.

## Open3DLab network

**Accounts → Websites** includes one Open3DLab Network row, even with **Sign-ins only** enabled. Type `smut`, `smutba.se`, `sfmlab` or `open3dlab` to select the matching site. **Accounts → Private sources** also offers this sign-in and manages individual site access and files. Select Open3DLab, SmutBase or SFMLab in the site selector. Changing the selection alone leaves each site's access settings intact. Selecting **Sign in** enables only the chosen site. Use your case-sensitive network **username** and the site's **Remember Me** checkbox on each domain that asks. Return using **Visit**. [Open3DLab](https://open3dlab.com/accounts/login/), [SmutBase](https://smutba.se/accounts/login/) and [SFMLab](https://sfmlab.com/accounts/login/) use the same network account. SFMLab has separate instructions for linking a legacy account. Follow the age, license and account rules displayed by the site. Use the provider's own recovery page if you only have an email address.

Disable a source to remove it from private results. This leaves the original files and site profile untouched. Sign out on the site before disabling it if you want to end its session. To index an authorized file, use the project permalink and choose **Import** for a managed copy or **Link file** to retain it in place. Personal intake is separate from the public gallery and agent library.

## Network filtering

The **Ad block** switch controls Noxviola's native [Brave network blocker](https://github.com/brave/adblock-rust). It checks requests against six pinned network lists. The browser loads the compiled snapshot locally. Workshop adds no list of permitted scripts, stylesheets, fonts, images or CDNs. The native host does not install Chrome or Firefox extensions.

In **Accounts**, change the switch next to the address. The setting belongs to the current site profile. In **Browser**, the toolbar switch applies to public panes. Changes affect new requests. Reload a page to try again before entering any data. Workshop never replays a form automatically. The account address shows the current HTTPS origin, including a change of provider. Check the domain before entering a password.

The 12 December 2026 test rendered the empty official sign-in pages for all three Open3DLab network sites, including username, password, Remember Me and submit. The network's logo can overlap the heading in this renderer. The site decides whether to accept an account and how long it persists.

## Windows preview limits

The account pane uses the Noxviola host as a native child of the GPUI workspace. It opens an encrypted Workshop-owned profile per HTTPS sign-in origin and selected profile. Browser input goes straight to the child. The parent receives window and navigation states only. The pane has no agent input, screenshot or document interface. It starts from the chosen official site every time. It discards page titles and private navigation history on close. There is no session transfer from another browser.

This native preview uses the pinned Hermes multiprocess Servo build. Its OS-level content sandbox is disabled upstream. Treat the embedded browser as experimental. **External** remains available for use with your regular browser. An unsupported challenge, insecure redirect or absence of Windows file encryption requires that route. Workshop will not infer successful authentication from a page loading. It never overrides server expiry or automatically changes your account settings.

## Public references

**Browser** opens public pages in separate profiles. Use the address field and the tab and split controls to compare sources. Pins, history and bookmarks stay with the profile. A public listing that a native source adapter recognizes can be sent to discovery. Public profiles fall back to temporary storage on systems without Windows profile encryption. Account forms use the separate account pane.

The GitHub CLI and Hugging Face libraries have their own [sync rules](account-sync.md). A site login does not automatically grant their permissions.
