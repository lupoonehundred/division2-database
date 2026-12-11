# Division 2 Database

A searchable, colour-coded reference for **The Division 2** (current as of Year 8 Season 4, "Spearfall"), written in Rust. Think "Destiny 2 item database", but for the Division.

- **Items:** 315 weapons, 160+ named and exotic weapons, 100+ named and exotic gear pieces, weapon mods, weapon and gear talents, gear sets, brand sets
- **Systems:** specializations (with perks), attributes, skills and skill-tier stats
- **Builds:** a gallery of 88 screenshot builds, an iKia-style recommended-builds guide, and rated recommended weapons. Every build links back to the items it uses
- **Where and how to get things:** each item carries a source or drop location, release, and, where researched, a source link
- **Proficiency checklist** (`/checklist`): set a level and target for each weapon class, skill and armor, with progress bars, a "needs levelling" filter, notes, your own extra rows, and JSON export/import. Progress is stored in your browser (localStorage), so it works locally and on the deployed site, but **is not shared between browsers or devices** — use Export/Import to move it
- Click any row for a detail page; everything cross-links (weapon ↔ talent ↔ named version ↔ builds)

It runs two ways:

| Mode | Command | Use |
|---|---|---|
| **Local server** | `cargo run --release -- serve` | Fast, private, on your own machine |
| **Static site** | `cargo run --release -- export` | A folder of plain HTML you can host on Cloudflare Workers (or anywhere) |

---

## 1. Quick start (local)

### Prerequisites

- [Rust](https://rustup.rs) (edition 2024, so Rust 1.85 or newer)

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

No system SQLite is needed; it is bundled.

### Build the database and run

```bash
git clone <your-repo-url> division2-database
cd division2-database

cargo run --release -- import     # builds d2.db from resources/ and research/
cargo run --release -- serve      # http://127.0.0.1:3000
```

Use another port with `cargo run --release -- serve 8080`.

> **Port 3000 already in use?** Another dev server may be on it. Browsers may resolve `localhost` to IPv6 and reach that server instead. Open **http://127.0.0.1:3000** explicitly, or pick another port.

---

## 2. Deploy to Cloudflare Workers (your own copy)

Workers cannot run a native Rust server or read a SQLite file, so the app **pre-renders every page to static HTML** and Cloudflare serves it with [Workers Static Assets](https://developers.cloudflare.com/workers/static-assets/). Search runs in the browser against a generated `search-index.json`.

### One-time setup

1. A free [Cloudflare account](https://dash.cloudflare.com/sign-up).
2. [Node.js](https://nodejs.org) 18+ and Wrangler:
   ```bash
   npm install -g wrangler
   wrangler login          # opens a browser to authorise
   ```

### Deploy

```bash
cargo run --release -- import    # skip if d2.db is current
cargo run --release -- export    # writes ./dist  (about 900 pages, 89 images, about 48 MB)
wrangler deploy
```

Wrangler prints your URL, for example `https://d2-database.<your-subdomain>.workers.dev`.

The configuration is [`wrangler.jsonc`](wrangler.jsonc):

```jsonc
{
  "name": "d2-database",            // change this to rename your Worker / URL
  "compatibility_date": "2026-12-01",
  "assets": {
    "directory": "./dist",
    "html_handling": "auto-trailing-slash",
    "not_found_handling": "404-page"
  }
}
```

> **Error: "The directory specified by assets.directory does not exist"?** You haven't run `export` yet. Run `cargo run --release -- export` first.

### Preview before deploying

```bash
wrangler dev                      # serves ./dist locally, mimicking Cloudflare
wrangler deploy --dry-run         # validates config and asset count without uploading
```

### Updating the site

Any time the data changes (new spreadsheet, new research, new builds):

```bash
cargo run --release -- import && cargo run --release -- export && wrangler deploy
```

`dist/` and `d2.db` are generated and git-ignored. Never edit them by hand.

### Custom domain

Dashboard → **Workers & Pages** → your Worker → **Settings → Domains & Routes → Add → Custom domain**. The domain's DNS must be on Cloudflare. Or add to `wrangler.jsonc`:

```jsonc
"routes": [{ "pattern": "d2.example.com", "custom_domain": true }]
```

### Keeping it private

A `workers.dev` URL is **public to anyone who has the link**. To restrict it to yourself:

- Dashboard → **Zero Trust → Access → Applications → Add → Self-hosted**, point it at your Worker's hostname, and add a policy such as "emails ending in …" or "your email" (free for small teams)
- or turn off the public `workers.dev` route (`"workers_dev": false`) and use only an Access-protected custom domain

### Limits (free plan)

Static assets allow up to 20,000 files and 25 MiB per file. This site uses about 1,900 files and nothing over 1 MB, so there is plenty of headroom.

### Optional: auto-deploy from GitHub

Add `.github/workflows/deploy.yml` with a Rust toolchain step, then `cargo run --release -- import && cargo run --release -- export`, then `npx wrangler deploy`. Provide a `CLOUDFLARE_API_TOKEN` (the "Edit Cloudflare Workers" template) as a repository secret. Note `d2.db` is generated, so CI must run `import` first.

---

## 3. Where the data comes from

`import` rebuilds `d2.db` from scratch each time (it is safe to re-run), in this order:

| Source | Folder / file | What it provides |
|---|---|---|
| Community gear spreadsheet | `resources/Division 2 Gear Spreadsheet.xlsx` | Weapons, named and exotic weapons and gear, talents, gear and brand sets, mods, skills, specializations, attributes. **This is the trusted base.** |
| Build screenshots and guides | `resources/Builds/` | `.jpg` build images (the code in the filename identifies set, class and variant), the Recommended Builds `.docx`, the Recommended Weapons `.docx` (colour shading is read as ratings) |
| Web research | `research/*.json` | Items and fixes found online, plus the vision transcription of every build screenshot (`builds_*.json`) |

**Merge rules for web research:** it only **fills blank fields or adds missing items**; it never overwrites the spreadsheet. The one exception is a bare "LZ"/"DZ" source, which a researched source may replace. Rows added from the web are tagged *from web research* with a source link on their detail page. After merging, a final tidy pass normalises capitalisation, rounds numbers, decodes mod-slot codes and fixes known name variants.

### Updating the data

- **New spreadsheet version:** replace the `.xlsx` in `resources/` and re-run `import`
- **More builds:** drop screenshots into `resources/Builds/` following the existing filename pattern, then re-run `import`. Screenshot details (items, talents, stats) live in `research/builds_*.json`; new images show without item details until transcribed
- **Corrections:** add entries to `research/weapons.json`, `gear.json` or `game.json` (see the existing files for the shape)

### Known limitations

- **Build item details were transcribed from screenshots by an AI vision model** and can contain misreads. The image on each build page is the source of truth
- Year 5 to 7 content was only partly verified online. Some talent texts are paraphrases of guide sites
- A few gear sets still have no release date (Striker's Battlegear, Umbra Initiative, Tipping Scales, Concentrated Company, System Corruption)
- The Echoes of Central Park gear set (Apex Protocol) comes from guide and boosting sites and its numbers conflict between sources
- The 43 DPS-calculator `.xlsx` files in `resources/Builds/` are not imported

---

## 4. Project layout

```
src/
  main.rs        CLI: import | serve | export
  import.rs      spreadsheet -> SQLite, plus the final tidy pass
  extra.rs       specializations, attributes, builds, guide, recommended weapons
  docx.rs        minimal .docx reader (text + cell shading)
  research.rs    conservative merge of research/*.json
  web.rs         routes, page rendering, static export
  web/style.rs   inline CSS and JS (sorting, live filter, zoom)
research/        web-research and build-transcription JSON
resources/       your source files (spreadsheet, build screenshots, docx)
wrangler.jsonc   Cloudflare deployment config
d2.db, dist/     generated; git-ignored
```

Built with [axum](https://github.com/tokio-rs/axum), [rusqlite](https://github.com/rusqlite/rusqlite) (bundled SQLite), [calamine](https://github.com/tafia/calamine) (xlsx), [zip](https://github.com/zip-rs/zip2) and [quick-xml](https://github.com/tafia/quick-xml) (docx).

---

## 5. Troubleshooting

| Symptom | Fix |
|---|---|
| `d2.db not found` | Run `cargo run --release -- import` first |
| `assets.directory ... does not exist` | Run `cargo run --release -- export` before `wrangler deploy` |
| Browser shows a different app on `localhost:3000` | Use `http://127.0.0.1:3000` or another port |
| Pages look empty after editing spreadsheet | Re-run `import` (the server reads `d2.db` at startup, so restart `serve` too) |
| Build screenshot missing | Filename in `resources/Builds/` must end in `.jpg` |
| Slow first compile | Normal: SQLite is compiled from source. Later builds are fast |

---

## 6. Legal and sharing notes

This is a fan project and is not affiliated with Ubisoft or Massive Entertainment. *Tom Clancy's The Division 2* and related names are trademarks of Ubisoft.

The spreadsheet, guide documents and build screenshots in `resources/` were made by community creators and are included here for **personal use only**. **Keep this repository and any deployed site private** (use Cloudflare Access) unless you have the creators' permission to redistribute their work. If you publish publicly, remove `resources/` and `research/builds_*.json` first, or get permission.
