# GitHub accounts and public saves

GitHub CLI owns the sign-in. Workshop binds one trusted installation and checks its identity before each operation. Use a private interactive terminal on the computer where you want to work. Keep sign-in codes, email, account output and local library records out of chats, recordings and shared logs.

## In the desktop app

**Accounts → Saved** shows bookmarks and creators saved in Workshop. Open **Collections** beside a saved item to add a name or remove a membership. The **Collections** filter opens the matching saved entries. Filing a record from **Agent picks**, **GitHub** or **Hugging Face** creates an independent Workshop bookmark.

**Accounts → GitHub** uses the active GitHub CLI account. Use **Sync from GitHub** to pull public stars and follows. Enter a username or owner/repository to request a read-only review, or choose the review button on an existing row. Check the proposed action, public page, account name, expiry and review identifier. Only the separate confirmation submits a requested change. A review expires in five minutes. If a result is uncertain, inspect the provider before starting a new review.

## Check the connection

In PowerShell, check that the path belongs to the [official GitHub CLI](https://cli.github.com/). If the executable changes after an update, review the new installation and bind it again.

~~~powershell
(Get-Command gh.exe).Source
mw account github bind (Get-Command gh.exe).Source
mw account status
~~~

The coarse check returns only `provider`, `ready`, `state` and `next_step`. It can contact GitHub through the client. It cannot select a profile. `unbound` means the client needs to be linked. `signed_out` and `reauthenticate` direct the user to GitHub CLI. `keyring_required` means this profile uses unsupported storage. `unavailable` also covers ambiguous results, connectivity problems, a changed executable and unsupported client versions.

Use `mw account github status` in a private terminal to see [known profiles](https://cli.github.com/manual/gh_auth_status). Workshop considers the active profile ready only when GitHub CLI reports successful authentication using the OS keyring. It does not accept environment credentials or file-based storage. The official client can fall back to a file if the native keyring is unavailable. Review that setting directly with the client.

| Human action | Command | Effect |
|---|---|---|
| [Sign in](https://cli.github.com/manual/gh_auth_login) | `mw account github login` | Opens the official web flow for github.com and skips SSH key upload. Complete any consent or device verification directly with GitHub. |
| [Switch](https://cli.github.com/manual/gh_auth_switch) | `mw account github switch LOGIN --confirm-global` | Activates a known authenticated keyring profile. Other local GitHub CLI clients share this choice. |
| [Sign out](https://cli.github.com/manual/gh_auth_logout) | `mw account github logout LOGIN --confirm-global` | Removes the selected profile locally. Workshop uses the client's explicit local-only flag when available. It declines to proceed if local-only behavior cannot be established from the installed client's help. |

All three commands require a human terminal and recheck status afterward. Switching or signing out affects other GitHub CLI sessions. Check for work in progress first. To revoke website access separately, use GitHub's own account settings.

## Read public records

~~~powershell
mw account github packs
mw account github check maki
mw saved pull-github
mw saved list --provider github
mw saved review --provider github
~~~

A check compares the reviewed repository revision and the account's star state with GitHub. For the KayKit releases, `godot-2129` and `godot-2566` identify the publisher repositories. The Godot website account remains independent. A pull fetches public starred repositories and followed creators. It stores observations under the active library, provider and lowercase login. Check pending differences before accepting remote removals. A local save, a starred project and a right to use an individual asset are separate decisions. Keep [the original license](source-integrations.md) with each download.

## Review one public change

The following preview reads GitHub. Substitute the exact active login and a public repository you want to inspect. Supported actions are `star` and `unstar` for `OWNER/REPO`, plus `follow` and `unfollow` for one other person's GitHub login.

~~~powershell
$login = Read-Host 'Active GitHub login'
$review = mw account sync preview $login star mapbox/maki | ConvertFrom-Json
$review | Format-List login, action, target, url, current, desired, expires_at, fingerprint
~~~

Stop here to leave the account unchanged. Stars and follows may be visible to others. Following a creator may notify them. Inspect the profile, URL, current state and proposed state. The review expires after five minutes. Times use Unix seconds. Keep the shared GitHub CLI profile unchanged until the command finishes.

Only run this command if you personally approve that one change. Use PowerShell 7.3 or newer with native argument passing. Add `--root PATH` to select a different existing Workshop library.

~~~powershell
mw account sync apply ($review | ConvertTo-Json -Compress) --confirm $review.fingerprint
~~~

Read the final prompt in the terminal. Type the exact phrase shown to submit, or press Enter to cancel. The SHA-256 fingerprint identifies the review. It does not convey permission. Application code must obtain the human decision separately.

The SDK rechecks the plan, time, active viewer, target identity and public state. It rejects a renamed, private or replaced repository. An already matching state skips the mutation. It checks the selected account again immediately before submission and queries the result afterward. A shared CLI cannot atomically exclude an external profile switch during submission.

| Receipt field | How to use it |
|---|---|
| `submitted` | Workshop attempted a single mutation. There are no automatic retries. |
| `acknowledged` | GitHub returned the matching request, target and expected state. |
| `verified` | A fresh observation matches the reviewed account, target and requested state. If false, check GitHub directly before doing anything else. |
| `changed` | Workshop saw a different initial state and subsequently verified the requested one. Another client may have acted concurrently. |
| `local_updated` | The account partition accepted the observation. If false after successful verification, refresh local saves without repeating the remote action. |

A per-library attempt record prevents overlapping clients from submitting the same fingerprint twice. Before dispatch the SDK records the digest and expiry only in `.modworkshop/follows/github-attempts-v1.json`. Each new submission removes expired records. An unreadable record or a busy lock prevents submission. After an interrupted request, check GitHub and obtain a fresh preview if needed. A different library or another client outside Workshop has its own state.

Review `note` for retained local conflicts. The SDK stores a single delta for that profile. Existing private annotations stay local. No collection edits, payments, account-wide bulk actions or private repositories are supported by this command.

## Agent boundary and integration

`mw library call account_status --allow-account-status` exposes the four-field readiness signal. The same explicit opt-in on `mw library mcp` enables `account_status` with an empty argument object. The agent cannot list profiles, start a login, switch accounts, sign out, pull personal records, approve or submit changes. Edit and [bookmark](library-sdk.md#agent-bookmarks) grants do not unlock account status.

Desktop integrations call [`account_sync::preview`](../crates/sdk/src/account_sync.rs) on a worker and show the entire plan for a fresh human choice. After explicit confirmation, pass the original plan and matching fingerprint to `account_sync::apply`. The official [client API command](https://cli.github.com/manual/gh_api) runs fixed queries for [repositories](https://docs.github.com/en/graphql/reference/repos), [stars](https://docs.github.com/en/graphql/reference/activity) and [users](https://docs.github.com/en/graphql/reference/users).

An existing keyring profile passed read-only readiness, pack and preview checks. The [fixture tests](../crates/sdk/src/account_sync/tests.rs) exercised the four writes and failure paths locally. No production writes, login, switch or logout were performed for this qualification.

## Other providers

[Directory links](account-sources.md) lead to the provider's own flow. The [native site pane](workshop-browser.md) passed a synthetic restart and isolation test. An entry link does not demonstrate a persistent sign-in. `mw account hf-status` reads the official Hugging Face client's public status. `mw saved pull-hf --profile HANDLE` retrieves publicly visible information anonymously. Hugging Face's documented [credential storage](https://huggingface.co/docs/huggingface_hub/en/package_reference/environment_variables) and [OAuth registration](https://huggingface.co/docs/hub/en/oauth) require separate handling before authenticated writes. No new account or additional CLI is required for public downloads.
