# Architecture

## Overview

Tennos Path is a monorepo with the front end and the back-end services split into
folders at the root.

In development, **the application code runs directly on your machine** (`cargo` and
`npm`), and **Docker only holds the infrastructure** the application depends on
(database, test email server). `mise` defines the tool versions, the environment
variables and the everyday tasks.

```mermaid
flowchart LR
    subgraph local["Local machine"]
        web["web<br/>React + Vite<br/>(app/web) :5173"]
        back["back<br/>Rust + Axum<br/>(api/back) :8080"]
        data["data_warframe<br/>Rust + Axum<br/>(api/data_warframe) :8081"]
    end
    de["DE PublicExport<br/>(origin/content.warframe.com)"]
    subgraph docker["Docker"]
        pg[("Postgres<br/>:5432")]
        mail["Mailpit<br/>SMTP :1025 / UI :8025"]
    end
    browser[Browser] -->|:5173| web
    web -->|"/api/* (Vite proxy)"| back
    back --> pg
    back -->|SMTP| mail
    back -.->|"HTTP (game data)"| data
    data -->|"warframe schema"| pg
    data -->|"index + exports"| de
    browser -.->|":8025 (read emails)"| mail
```

The browser only talks to Vite. Every call to `/api/*` is forwarded to the back by the
Vite proxy. This way the front does not need to know the API address, and there are no
CORS problems in development.

**data_warframe** fetches the official game data from DE and stores it in the Postgres
`warframe` schema. The other services read that data **through its HTTP API**, never
straight from the database: each service owns its data.

The **back** reads the catalog (warframes, weapons, mods and drops) from data_warframe
over HTTP and serves it to the front. It also holds the optional **accounts** in the
Postgres `app` schema: signing in with an emailed magic link (when `AUTH_EMAIL=on`;
Mailpit in development) or an authenticator app code, either or both on the same
account, and keeping the player's progress the same on every device.

Production is described in [deploy.md](deploy.md).

## Folder layout

| Folder | Content |
|---|---|
| `api/` | Back-end services. Each service is an independent subfolder with its own `Cargo.toml`. |
| `api/back/` | Main API, in Rust with Axum. |
| `api/data_warframe/` | Microservice that fetches and normalizes DE's official data (see [data-warframe.md](data-warframe.md)). |
| `app/` | Front-end applications. |
| `app/web/` | React + TypeScript SPA, served by Vite. |
| `deploy/` | Production: compose file, deploy script and nginx template (see [deploy.md](deploy.md)). |
| `docs/` | Documentation (architecture, decisions, guides). |
| `scripts/` | Scripts called by the `mise.toml` tasks. `scripts/qa/` has the quality ones (see [quality.md](quality.md)). |
| `.github/` | GitHub Actions pipelines (CI, Audit, Coverage, Deploy) and the shared `setup` action. |
| `refs/` | Local references for AI assistants. Its content stays out of git (see below). |

`api/` sits at the root to hold future microservices side by side with `back` (e.g.
`api/accounts/`, `api/catalog/`).

### The `refs/` folder

Reference material for **AI assistants** (Claude Code, Cursor etc.) to read while they
work on the project. Examples:

- library and API documentation (Axum, sqlx, Warframe's public API...);
- game data (lists of mods, warframes, damage formulas);
- build examples, screenshots, PDFs, notes.

Rules:

- **The content is not versioned.** The root `.gitignore` ignores `refs/*`, except
  `refs/.gitkeep`, which keeps the folder in the repository. Each person fills their own
  `refs/` locally.
- **It is not project documentation.** Decisions and knowledge about the system go to
  `docs/`, which is versioned.
- **Do not store secrets** (tokens, production `.env`): even out of git, an AI assistant
  can read and repeat that content.

### `.gitignore` files

| File | Ignores |
|---|---|
| `.gitignore` (root) | `.env` (local overrides and secrets) and the content of `refs/` |
| `app/web/.gitignore` | `node_modules/`, `dist/`, `*.tsbuildinfo`, Vite cache, logs |
| `api/back/.gitignore`, `api/data_warframe/.gitignore` | `target/` (cargo output) |

Each project takes care of its own artifacts. A new service in `api/` must bring its own
`.gitignore`.

## Components

### Front end: `app/web`

- **Stack:** React 19, TypeScript, Vite, React Router, Rajdhani and Inter fonts
  (`@fontsource`, no CDN).
- **Screens:**

  | Route | Screen |
  |---|---|
  | `/` | Landing page, with a demo. Anyone who has marked something goes straight to `/arsenal` |
  | `/about` | The same landing page, without the redirect |
  | `/mastery` | How to earn mastery, summarized from the wiki, and where to mark each thing |
  | `/arsenal` | Arsenal: what the player owns and has mastered, the XP and matching MR, and where each item drops |
  | `/planets` | Planets: missions and Junctions by planet, on the normal star chart and on the Steel Path (`?v=steel`), and Intrinsics (`?v=intrinsics`) |
  | `/regions` | By region: everything that gives mastery in each region (`?g=tau`) |
  | `/updates` | By update: everything that gives mastery in each update (`?g=38`) |
  | `/rotation` | Rotation: what each vendor has now and what the player already bought |
  | `/item?u=<uniqueName>` | Item: image, base stats, where to get it, damage by type or abilities, and the wiki link |

- **Menu:** Mastery (with Arsenal and Planets in its submenu), By region, By update and
  Rotation, in
  `src/components/Nav.tsx`. `/mods` left the site and redirects to `/mastery`; the back's
  `/api/mods` and `/api/arsenal` routes are still there. Mods that players had already
  marked stay in their saved progress.
- **Footer:** every page shows the fan project notice and the GitHub link (`src/App.tsx`).
  - **Feedback:** `src/components/Feedback.tsx` opens a dialog to report a problem or
    suggest something. It leads to GitHub's new issue page, already filled in: the player
    confirms there, with their own account. The site sends nothing itself and needs no
    token. GitHub takes no images through a link, so the images added in the dialog are
    copied to the clipboard and the player pastes them there (`src/lib/images.ts`).
- **Mastery:** designed for people coming back to the game.
  - **Marking:** each item has the "Owned" and "Mastered" buttons. The filters show what
    is left. Venari and Laika come with their warframes, so owning Khora or Brysko marks
    them as owned too. Mastering is separate, since each one ranks up on its own.
  - **Mastery breakdown:** every page of the menu has one line with the items mastered,
    the matching MR and the XP left. Clicking it opens the player's points by source, with the lines and order of the game's profile
    (`src/lib/breakdown.ts`, `src/components/MasteryBreakdown.tsx`). Each line leads to its
    section: `/arsenal?c=<category>` or `/planets`. Zaws and Plexus have their own lines
    here, and the game's profile does not list them.
  - **Progress bars:** in Arsenal, By region and By update, gold is what is mastered and
    blue is what is owned but not mastered. The number counts only mastered items, and
    hovering a row shows both counts (`src/components/GroupButton.tsx`).
  - **XP and MR:** each item's XP comes from the service (`mastery_xp`). The total
    includes the star chart, the Steel Path and Intrinsics (`src/lib/starChart.ts`), and
    `src/lib/mastery.ts` converts it to the matching MR. Items that need a higher MR
    than that are flagged, and the flags go away as the player marks more. Players do not
    type their MR.
  - **Where to get it:** `src/components/Drops.tsx` groups the drops by part and merges
    the refinements of each relic. Each part shows its best source, and an arrow opens the
    others. It also warns when a relic is vaulted and shows where it drops. Items with a
    part that no longer drops get a **Vaulted** badge on their image. For items that are not in the table, it shows the acquisition text from the
    official wiki, with credit and the CC BY-NC-SA 3.0 license.
- **Vendor rotation:** `src/pages/Rotation.tsx` has a card for each of Teshin, Palladino,
  Acrithis, Bird 3, Archimedean Yonta, The Circuit, Natahgasa, Baro Ki'Teer and Varzia. On mobile it is under *More*.
  - **Marks that expire:** a purchase is stored with its date (`bought` in the saved
    progress), and it only counts while the vendor is in the cycle it was made in
    (`src/lib/rotation.ts`). Nothing has to clear the marks, so it works with the site
    closed and on every device. Weekly stocks renew on Mondays at 00:00 UTC, daily ones at
    00:00 UTC, and Baro's and Varzia's when they come or change. One-time purchases stay
    marked.
  - **Fixed lists:** Teshin's 8-week rotation, Bird 3's 3-week Archon Shard (Azure, Amber,
    Crimson, from Monday 2022-09-12), Palladino's, Yonta's and Acrithis's possible items are
    in `src/lib/rotation.ts`, taken from the wiki and kept by hand, with DE's names. Items with no
    purchase limit are left out.
  - **Current stock:** Baro, Varzia, The Circuit, and Acrithis's and Natahgasa's draws come
    from `/api/vendors`. A wiki report only counts in the week it was made. Without it, the fixed lists still work.
  - **Alerts:** the *Avisos* panel (`src/components/Alerts.tsx`, `src/lib/alerts.ts`) lets
    the player pick, per vendor, a notification on this device (Web Push, no account
    needed) and/or an email (accounts with an email). Push needs the service worker, so
    it only works in the production build; on iPhone and iPad only with the app on the
    Home Screen. `sw.js` shows the notification and opens `/rotation` when it is tapped.
    The email's "stop" link opens `/alerts/off?token=`, which turns them off with one click.
- **Missions without XP:** each planet panel has a short notice naming the missions that
  give no mastery XP, from `NO_XP` in `src/lib/starChart.ts`. It is kept by hand, because
  the service only stores the missions that give XP.
- **Parts:** the side panel of each item lists its blueprint and components
  (`src/components/PartsList.tsx`), with one checkbox each. Checking the last one marks the
  item as owned, and an owned item counts as having them all. Progress only stores the parts
  of unfinished items (`parts`), and those items show as **Farming**, with the count.
  Clicking Owned on an item built from parts opens a dialog with the same list and an
  "I have them all" button (`src/components/PartsDialog.tsx`). A mastered item keeps its list locked, so nobody loses the
  mastery by mistake.
- **Regions and updates:** `src/lib/regions.ts` has the names and order of the regions;
  the ids come from `api/data_warframe/src/regions.rs`. A region that is new in the
  service shows up by its id until it gets a name here.
- **Progress without login:** `src/lib/progress.ts` keeps everything in the browser's
  `localStorage`, under the `tennospath:progress:v1` key. The old
  `buildsframe:progress:v1` key is migrated on the first read. Progress syncs between
  tabs and can be exported and imported as a JSON backup. Without an account, none of it
  goes to the server.
- **Optional account:** `src/lib/account.ts` follows the session and syncs progress with
  the back. The account is never the Warframe one, and the sign-in dialog says so.
  - **Sign in:** *Sign in* at the top opens on *Email* when the back reports email as on
    (`/api/auth/methods`), with *Authenticator app* as the other tab; with email off, only
    the app is offered. The email link leads to `/login` (`src/pages/Login.tsx`). That
    page only signs in on a click, because email scanners open links on their own and
    would use up the token. It also removes the token from the address. Under
    *Authenticator app*, *Create account* picks a username, shows the QR code (and the
    key, to type in) and creates the account with the first 6-digit code; *Sign in*
    takes the username and the code the app shows.
  - **Ways to sign in:** the *Your account* dialog lists email and the authenticator app.
    The missing one can be added: an email only joins the account once its confirmation
    link is opened (the same `/login` page says *Email confirmed*, or that the email
    already belongs to another account), and the app is turned on with a username and
    the first code. With both on, either can be removed.
  - **Sync:** the server keeps the same JSON as `localStorage`, with a `revision`.
    Creating an account (`created: true` from the back) takes what this browser has marked
    into it. Signing in to an account that already exists never does: its progress
    replaces this browser's, even when the account has nothing saved. After that, with no
    local change since the last sync (`tennospath:sync:v1`), the server's copy replaces
    the local one, so unmarking on one device unmarks on the others. With local changes
    made while signed in (marks made offline) both are joined by
    `mergeProgress`: mastered beats owned, sets are joined, the highest intrinsic rank and
    MR stay. Changes are saved one second later. If another device saved first, the back
    answers `409` with its copy, and the site joins them and tries again.
  - **Privacy:** `/privacy` lists what is stored and how to delete it. *Account → Delete
    account* deletes the username or email, the app key, the stored progress and every
    session. What is in the browser stays.
- **Official wiki:** `src/lib/wiki.ts` builds the
  `https://wiki.warframe.com/w/<English_name>` link, and relics go to the page without
  "Relic" (`Lith_V20`). For that, the back returns the `name_en` of each item and mod.
  The link appears on the cards, in the side panel, on the item page and on each relic.
- **Founders pack:** Excalibur, Lato and Skana Prime only came in the 2012–2013 Founders
  packs. data_warframe flags them (`founder`), and the Arsenal hides them by default, also
  from the counts and the XP left, since nobody can get them anymore. *Show Founders pack
  items* in the toolbar reveals them. The choice is part of the progress (`founders`), so
  it goes into backups and syncs with the account: whoever has these items keeps mastery
  others cannot get, on every device. When two copies are joined, revealed wins. A founder
  item the player already marked always shows and counts.
- **warframe.market:** tradeable items, parts and relics come with a `market` slug from
  data_warframe (see [data-warframe.md](data-warframe.md)). `src/components/MarketLink.tsx`
  shows the trade icon with a "Market ↗" link to `https://warframe.market/items/<slug>`
  (`src/lib/market.ts` checks the slug's format), next to the wiki link: on the cards, in
  the side panel (plus a *Tradeable* chip), on each part, on each relic and on the item
  page. With no slug, nothing shows.
- **Language:** the EN / PT buttons at the top switch the site's texts and the ones that
  come from DE (names, descriptions, abilities). `src/lib/i18n.ts` keeps the choice in
  `localStorage` (`tennospath:lang`, English by default), and the texts live in the
  component itself, as the Portuguese and English arguments of `t()`. `src/lib/names.ts`
  picks the item name in the current language. With the site in Portuguese, search also
  accepts the English name. Wiki links always use `name_en`.
- `src/lib/stats.ts`: base stats and game texts without DE's markup.
- `src/api.ts` holds the HTTP calls, and `src/types.ts` the response types. Components do
  not use `fetch` directly.
- **Look:** inspired by the game's screens, in `src/index.css`. The catalog screens use
  the full width, with the summary on the left and the lists on the right. The theme is
  dark with golden details.
  - **Logo and icons:** see `app/web/public/brand/README.md`.
  - **Polarity icons:** DE does not publish them in PublicExport, so the repository
    carries the game's icons downloaded from the official WARFRAME Wiki, in
    `app/web/public/polarities/`. See the `README.md` in that folder.
- **Phone:** at 760 px and below (`MOBILE` in `src/lib/media.ts`) the site works like an app.
  - **Tabs:** the top menu becomes a bar at the bottom of the screen (`src/components/TabBar.tsx`):
    Arsenal, Planets, Regions, Updates and *More*. *More* opens a sheet with the mastery
    guide, About, Privacy, the language, *Install app* and *Save progress*. The top keeps
    only the logo and *Sign in*.
  - **Side lists:** the summary and category column of Arsenal, Planets, Regions and
    Updates would push the items far down. `src/components/SidePicker.tsx` turns it into a
    button with the current choice and its progress, which opens the list in a sheet
    (`Modal` with `variant="sheet"`). Picking a row closes it.
  - **Back button:** the item panel and the sheets add a history entry while open
    (`src/lib/backClose.ts`), so Android's back gesture closes them instead of leaving the
    page. Closing with the X or Esc removes that entry again.
  - **Layout:** two cards per row, the item panel full screen, filters in a row that
    scrolls sideways, fields at 16 px (iOS zooms into smaller ones), 44 px touch targets
    on touch screens, and room for the notch and the gesture bar (`viewport-fit=cover`
    with `env(safe-area-inset-*)`).
- **App (PWA):** the site can be installed and opens offline.
  - **Manifest:** `public/manifest.webmanifest`, with the icons in `public/brand/`.
  - **Service worker:** `sw.js` is written by hand, with no library. The `pwa` plugin in
    `vite.config.ts` publishes it as `/sw.js` at build time, with the list of files to
    keep and a version taken from the build's content. It keeps:
    - the screens (HTML, JS, CSS, the Latin fonts and `public/`). Pages come from the
      network, or from the cache when offline or after 3.5 s;
    - the game data (`/api/mastery`, `/api/items/…`, `/api/drops`, `/api/arsenal`,
      `/api/mods`), served from the cache at once and refreshed in the background. It
      goes away with the version that stored it;
    - DE's item images, up to 1,500, fetched with CORS so they take normal space in the
      browser's quota.
    Account, sign-in and progress (`/api/auth/*`, `/api/progress`, `/api/account`) and
    anything other than GET never go through it. It only runs in the production build.
  - **Install and update:** `src/lib/pwa.ts` registers it and follows the state, and
    `src/components/Install.tsx` shows it. *Install app* opens the browser's prompt
    (`beforeinstallprompt`, on Chrome, Edge and Android). On iPhone and iPad, which have no
    prompt, it explains Share → Add to Home Screen. On phones a banner offers the
    install, and once closed it stays closed (`tennospath:install-dismissed`). When a new
    version has downloaded, *New version of the site → Update* switches to it and reloads.
    The open app also checks for one every hour.
  - **nginx:** `/sw.js` and the manifest are served with `no-cache`, so the browser always
    checks for a new version, and the manifest with its own content type.
- `vite.config.ts` defines the `/api` → `API_PROXY_TARGET` proxy
  (default `http://localhost:8080`) and the `pwa` plugin above.

### Back end: `api/back`

- **Stack:** Rust (2024 edition), Axum, Tokio, tower-http (trace), tracing,
  `reqwest` (data_warframe), `sqlx` (Postgres, `app` schema), `lettre` (SMTP).
- **No CORS:** the site calls the API from the same origin (the Vite proxy in development,
  nginx in production), so the session cookie only works for the site itself.
- `src/catalog.rs`: fetches warframes, weapons and mods from data_warframe and keeps a
  copy in memory for 10 minutes, per language.
- `src/collection.rs`: the mod collection, with one mod per English name and without the
  beginner, PvP or riven versions.
- `src/routes.rs`: the routes, all under the `/api` prefix. The old editor's `builds`
  table is dropped by the `0002_remove_builds.sql` migration.
- `src/report.rs`: usage counts and the daily report (`0006_daily_usage.sql`). Only
  numbers, never who: `daily_usage` keeps, per day in Brasília time, how many times the
  site was opened (each open asks `/api/auth/me`, signed in or not, so it is the flow of
  use, not the number of people) and how many accounts used it (counted once per account
  per day through `accounts.last_active_on`, set by `/me` and by signing in). With
  `REPORT_EMAIL`, a task in the back emails at midnight in Brasília the day that ended:
  opens, active accounts that day and in the last 7 and 30 days, total and new
  accounts, how many sign in by email, app or both, and the last 7 days. Each day is
  sent once (`daily_usage.reported_at`); on start it sends yesterday's if it was not
  sent, and if SMTP fails it tries again every 15 minutes.
- `src/alerts.rs`: rotation alerts (`0007_alerts.sql`). Every 2 minutes the back reads
  `/vendors` from the data_warframe and compares each vendor's mark with the last one
  seen (`vendor_seen`): the week for Teshin and Bird 3, the activation for The Circuit,
  Baro (only while he is here) and Varzia, and the reported week for Acrithis and
  Natahgasa. A changed mark becomes a row in `vendor_news`; the first read of a vendor
  only stores it. Once no news has come for 10 minutes, every subscriber gets one
  alert with the news of the vendors they picked (so Monday's reset goes together), and
  `last_news` keeps it from going twice; news older than a day is not sent.
  - **Push:** `push_alerts` keeps the browser's endpoint, its keys and the vendors, with
    no account. The message is encrypted for the browser (RFC 8291) and signed with
    VAPID (`VAPID_PRIVATE_KEY`, through `web-push-native`, pure Rust). Only endpoints of
    the browsers' push services are accepted (Google, Mozilla, Apple, Microsoft); one
    that answers `404`/`410` is deleted. Without the key, push is off.
  - **Email:** `email_alerts` goes to the account's email (already confirmed by the
    sign-in link), with `List-Unsubscribe` for the one-click button of Gmail and others.
    Removing the email from the account or deleting it removes the alerts.
- `src/account.rs`: accounts, sessions and the saved progress (`0003_accounts.sql`,
  `0004_totp.sql`, `0005_link_methods.sql`).
  - **Both ways on one account:** an account has an email, a username with a TOTP
    secret, or both (a `CHECK` in the database). Adding an email sends a link whose
    token carries the account's id (`login_tokens.account_id`); opening it sets the
    email, unless another account already has it (`409`, decided only then, so asking
    does not reveal whether an email has an account). Removing a way only works while
    the other one is on.
  - **Authenticator app (TOTP):** `src/totp.rs` follows RFC 6238 (HMAC-SHA1, 6 digits,
    30 seconds, one step of clock drift either way), the format every authenticator app
    reads. The setup route generates a random 20-byte secret and the QR code (SVG) but
    stores nothing; the account is only created when the first code for that secret
    checks out. The last accepted step is stored, so a code never works twice, not even
    on another device. Limits: 5 wrong codes per username every 15 minutes, 20 per IP
    every hour, and 5 new accounts per IP every hour (`auth_attempts`, cleaned after a
    day). The secret has to stay readable in the database, since the server computes
    the same code; there is no password to recover, so losing the phone and the key
    means losing the account (the progress stays in the browser).
  - **Magic link:** a random 32-byte token, valid once for 15 minutes. The database only
    keeps its SHA-256 hash, and the same goes for sessions.
  - **Session:** an `HttpOnly`, `SameSite=Lax` cookie (`tp_session`, `Path=/api`), `Secure`
    when `PUBLIC_URL` is `https`. It lasts 180 days and renews itself at most once a day
    of use.
  - **Limits:** 3 link requests per email every 15 minutes and 10 per IP every hour (IP
    from nginx's `X-Real-IP`; with no header, as in development, there is no IP limit).
    Progress is at most 1 MiB.
  - **Same answer:** asking for a link answers the same whether the account exists or
    not. The account is created on the first sign-in.
- `src/mail.rs`: sends the link over SMTP (`lettre`). Tests use `MemoryMailer`.
  The email's HTML is `src/templates/login.html`, with the site's look in tables and inline
  styles (email clients ignore modern CSS); the texts in both languages are in `account.rs`.

| Method | Route | Description |
|---|---|---|
| GET | `/api/health` | API status and version |
| GET | `/api/arsenal?category=` | Warframes and weapons (light list, with `max_rank` for mastery XP and `name_en` for the wiki) |
| GET | `/api/items/{unique_name}` | A warframe or weapon, with stats and abilities |
| GET | `/api/mods` | Every collectible mod, one per name (no PvP, beginner or riven mods) |
| GET | `/api/drops?for=<unique_name>` | Where the item (with its parts) or the mod drops, from the official table |
| GET | `/api/drops?name=<name>` | Where something drops, by its English name, such as a relic |
| GET | `/api/mastery` | The items that give mastery, with parts, update and regions, and the star chart missions (`nodes`) |
| GET | `/api/vendors` | What Baro, Varzia, The Circuit, Acrithis and Natahgasa have now (`null` = not read yet) |
| GET | `/api/alerts` | `{push_key, email}`: the VAPID public key (`null` = push off) and, for an account with an email, `{address, vendors}` |
| PUT | `/api/alerts/push` | `{endpoint, keys: {p256dh, auth}, vendors, lang}`: subscribes this browser to the vendors (empty list cancels; `400` unknown push service or vendor; `404` push off) |
| PUT | `/api/alerts/email` | `{vendors, lang}`: email alerts for the signed-in account (empty list turns off; `409` no email) |
| POST | `/api/alerts/unsubscribe` | `{token}` or `?token=`: the email's stop link, no sign-in needed (`204`) |
| GET | `/api/auth/methods` | `{email, totp}`: which ways to sign in are on |
| POST | `/api/auth/totp/setup` | `{username}`: checks the name is free and returns `{username, secret, uri, qr}` (`409` taken) |
| POST | `/api/auth/totp/register` | `{username, secret, code}`: creates the account if the code matches, and signs in (`{name}` + `created: true` + cookie) |
| POST | `/api/auth/totp/login` | `{username, code}`: signs in (`{name}` + cookie; `400` wrong or reused code; `429` too many wrong codes) |
| POST | `/api/auth/login` | `{email, lang}`: emails the sign-in link (`204`; `429` too many requests; `502` SMTP down; `404` with `AUTH_EMAIL=off`) |
| POST | `/api/auth/verify` | `{token}`: exchanges the link's token for the session cookie, returns the account like `/me` (plus `created: true` when the link made a new account, or `added: true` when it confirmed an email for an existing account; `409` when that email is another account's) |
| GET | `/api/auth/me` | `{name, email, username, totp}` of the session (`name`: the email, or else the username), or `401`. Counts one site open for the daily report |
| POST | `/api/auth/logout` | Ends this session |
| DELETE | `/api/account` | Deletes the account, its progress and every session |
| POST | `/api/account/email` | `{email, lang}`: emails a link that adds this email to the signed-in account (`204`; `404` with `AUTH_EMAIL=off`) |
| DELETE | `/api/account/email` | Removes the email, if the account also has the app (`409` otherwise); returns the account |
| POST | `/api/account/totp/setup` | `{username}`: like `/api/auth/totp/setup`, for the signed-in account (`409` taken, or the app is already on) |
| POST | `/api/account/totp` | `{username, secret, code}`: turns the app on if the code matches; returns the account |
| DELETE | `/api/account/totp` | Removes the app and the username, if the account also has an email (`409` otherwise); returns the account |
| GET | `/api/progress` | `{data, revision}`; nothing saved yet = `{data: null, revision: 0}` |
| PUT | `/api/progress` | `{data, revision}`: saves if `revision` is still the latest, otherwise `409` with the server's copy |

All catalog routes accept `locale` (default `pt`). If data_warframe is down, they answer
`502`. Drop and mastery queries also stay in memory for 10 minutes.

Logs are controlled by `RUST_LOG` (default in `mise.toml`:
`info,buildsframe_api=debug,data_warframe=debug`).

### Game data: `api/data_warframe`

- **Stack:** Rust, Axum, Tokio, `reqwest` (download), `lzma-rs` (index), `sqlx`
  (Postgres, with migrations).
- **Sources:** DE's official endpoints (PublicExport). It syncs mods
  (`ExportUpgrades`), warframes (`ExportWarframes`), weapons (`ExportWeapons`) and
  companions (`ExportSentinels`) in `en` and `pt`, plus the parts of each item
  (`ExportRecipes`, `ExportResources`), images (`ExportManifest`) and the drop table (`warframe.com/droptables`). The official WARFRAME Wiki fills in what DE does
  not publish: how to get items that do not drop, the update of each item and the star
  chart.
- **Sync:** on startup and every `DATA_WF_SYNC_INTERVAL` (3h). It only downloads an
  export when its hash changes in the index.
- **Effects as numbers:** each effect becomes a template (`+{0}% Damage`) with the numbers
  for each rank and, when recognized, fields such as `stat`, `unit`, `trigger`,
  `duration_s` and `max_stacks`.

| Method | Route | Description |
|---|---|---|
| GET | `/health` | Status and version |
| GET | `/mods` | List of mods with filters (`q`, `type`, `compat`, `locale`...) |
| GET | `/mods/{unique_name}` | One mod |
| GET | `/items` | Warframes, weapons and companions (`kind`, `category`, `q`, `buildable`, `locale`...) |
| GET | `/items/{unique_name}` | One item |
| GET | `/drops?for=` / `?name=` | Where an item, part, mod or relic drops |
| GET | `/mastery` | The items that give mastery, with parts, update and regions, and the star chart missions |
| GET | `/vendors` | What the vendors with a rotating stock have now |
| GET | `/sync/status` | Last sync and hashes |
| POST | `/sync` | Syncs now |

Details, effect format and data model in [data-warframe.md](data-warframe.md).

### Infrastructure: `docker-compose.yml`

| Service | Image | Ports | What for |
|---|---|---|---|
| `postgres` | `postgres:18-alpine` | 5432 | Database. Data persists in the `postgres-data` volume. |
| `mailpit` | `axllent/mailpit:v1.35` | 1025 (SMTP), 8025 (UI) | Captures every email the application sends, without really delivering it. |

Both services have a healthcheck. `docker compose up --wait` only returns when they are
ready, so no service starts before the database.

Postgres is shared in development, but each service uses its **own schema**
(data_warframe uses `warframe`). This way one service's migrations do not get in the way
of another's.

## Development environment

### Tools and variables: `mise.toml`

- `[tools]`: Node 24, Rust 1.100, `watchexec` (restarts the back on save), `cocogitto`
  (validates commit messages), `cargo-audit` and `cargo-llvm-cov` (audit and coverage of
  the Rust services) and `actionlint` (validates the workflows). `mise install` installs
  them all, and CI uses the same versions.
- `[env]`: development defaults (Postgres credentials, `DATABASE_URL`, SMTP, API port,
  `RUST_LOG`). They apply to every task and are also read by `docker-compose.yml`.
- **`.env` in the root (optional, out of git)**: loaded by the `_.file = ".env"` line at
  the end of `[env]`. Its variables **override** the defaults in `mise.toml`. It is where
  each person puts their own settings and secrets. Docker Compose reads this file too.

The reference for every variable, with the order of priority, is in
[environment-variables.md](environment-variables.md).

### The `mise run dev` flow

```mermaid
sequenceDiagram
    actor Dev
    participant script as scripts/dev.sh
    participant docker as docker compose
    participant back as back (cargo)
    participant data as data_warframe (cargo)
    participant web as web (npm)
    Dev->>script: mise run dev
    script->>docker: up -d --wait
    docker-->>script: Postgres and Mailpit ready
    script->>back: watchexec -- cargo run
    script->>data: watchexec -- cargo run
    script->>web: npm install && npm run dev
    Dev->>script: Ctrl+C
    script->>back: stop
    script->>data: stop
    script->>web: stop
    script->>docker: down
```

Details of `scripts/dev.sh`:

- **Isolated processes:** back, data_warframe and front each run in their own process
  group (`setsid`). On shutdown, the script kills the whole group (watchexec, cargo, API
  binary, npm, vite), so nothing is left holding a port.
- **Guaranteed shutdown:** a `trap` stops the processes and runs `docker compose down` on
  Ctrl+C, or when one of the processes ends by itself.
- **Ctrl+C straight from the terminal:** the task has `raw = true` in `mise.toml`, so the
  script gets the signal without going through mise.
- **Prefixed output:** the output of each process shows up with `[back]`, `[data]` or
  `[web]`, keeping its colors.

## Adding a new back-end service

1. Create `api/<name>/` with `Cargo.toml`, `src/` and `.gitignore`, using `api/back`
   (simple) or `api/data_warframe` (with a database, HTTP client and integration tests)
   as a model.
2. Pick a free port and create its variables in the `[env]` of `mise.toml`.
3. Add a `<name>:dev` task to `mise.toml` and a `start <name> <color> api/<name> "..."`
   line to `scripts/dev.sh`.
4. If the front will use the service, add a proxy entry to `app/web/vite.config.ts`.
5. If the service has a database, use its **own schema** in Postgres. If it needs new
   infrastructure (Redis, a queue etc.), add it to `docker-compose.yml`, with a
   healthcheck.
6. Add the service name as a commit scope in `cog.toml`.
7. Nothing to do in the PR pipelines: the scripts in `scripts/qa/` find every folder in
   `api/` that has a `Cargo.toml` and run check, tests, audit and coverage on it.
8. To take it to production, add the service to `deploy.yml`,
   `deploy/docker-compose.prod.yml` and `deploy/deploy.sh` ([deploy.md](deploy.md)).
9. Document its routes in the service's section in this file.

## Next steps

- Accounts: sign in with Discord as a second option to the email link.
