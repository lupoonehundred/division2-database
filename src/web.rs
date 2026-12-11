//! Local web UI. Server-rendered pages with a little JS for live filtering.

use anyhow::Result;
use axum::{
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::get,
    Router,
};
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

mod checklist;
mod style;
use style::{CSS, JS};

// ---------------------------------------------------------------- colours

const OFFENSE: &str = "#ef4b3c";
const DEFENSE: &str = "#3f8cff";
const SKILL: &str = "#f2c230";
const UTILITY: &str = "#8b97ad";
const EXOTIC: &str = "#ff6a1a";
const NAMED: &str = "#e3b341";

fn core_tone(s: &str) -> &'static str {
    let l = s.to_lowercase();
    let pos = |k: &str| l.find(k).unwrap_or(usize::MAX);
    let (w, a, k) = (pos("weapon damage"), pos("armor"), pos("skill tier"));
    if w == usize::MAX && a == usize::MAX && k == usize::MAX { UTILITY }
    else if w <= a && w <= k { OFFENSE }
    else if a <= k { DEFENSE }
    else { SKILL }
}

fn tone_name(t: &str) -> &'static str {
    match t { "offense" => OFFENSE, "defense" => DEFENSE, "skill" => SKILL, _ => UTILITY }
}

fn spec_tone(name: &str) -> &'static str {
    match name.to_lowercase().as_str() {
        "sharpshooter" => "#4aa3ff", "survivalist" => "#3fbf7f", "technician" => "#f2c230",
        "gunner" => "#ef4b3c", "demolitionist" => "#ff8a1f", "firewall" => "#ff4d8d", _ => UTILITY,
    }
}

fn weapon_class_tone(c: &str) -> &'static str {
    let l = c.to_lowercase();
    if l.contains("assault") { "#ff7a45" } else if l.contains("light") || l.contains("lmg") { "#ef4b3c" }
    else if l.contains("sub") || l.contains("smg") { "#3fb6e8" } else if l.contains("marksman") { "#7ad07a" }
    else if l.contains("rifle") { "#3fbf7f" } else if l.contains("shotgun") { "#e3b341" }
    else if l.contains("pistol") { "#b07cff" } else { UTILITY }
}

fn group_tone(g: &str) -> &'static str {
    let l = g.to_lowercase();
    if l.contains("sustain") || l.contains("armor") { DEFENSE }
    else if l.contains("skill") || l.contains("repair") { SKILL }
    else if l.contains("utility") { UTILITY } else { OFFENSE }
}

// ---------------------------------------------------------------- sections

struct Section {
    key: &'static str,
    title: &'static str,
    group: &'static str,
    intro: &'static str,
    table: &'static str,
    cols: &'static [(&'static str, &'static str)],
    /// column holding the item name (used for the link and the detail title)
    title_col: &'static str,
    /// whether rows get a detail page
    detail: bool,
    /// indexes of columns that become filter chips
    chips: &'static [usize],
}

const SECTIONS: &[Section] = &[
    Section { key: "weapons", title: "Weapons", group: "Weapons", table: "weapons", title_col: "name", detail: true, chips: &[0],
        intro: "Every base weapon and variant with level-40 stats.",
        cols: &[("category","Type"),("family","Family"),("name","Weapon"),("rpm","RPM"),("mag","Mag"),("modded_mag","Modded mag"),
                ("reload","Reload (s)"),("damage","Damage"),("optimal_range","Range (m)"),("mod_slots","Mod slots")] },
    Section { key: "named-weapons", title: "Named & Exotic Weapons", group: "Weapons", table: "named_weapons", title_col: "name", detail: true, chips: &[0, 4],
        intro: "Named and exotic weapons: talent, and where or how to get each one.",
        cols: &[("weapon_type","Type"),("variant","Base"),("name","Name"),("talent","Talent / attribute"),("rarity","Rarity"),
                ("source","How to get it"),("notes","Notes"),("status","Status")] },
    Section { key: "weapon-talents", title: "Weapon Talents", group: "Weapons", table: "weapon_talents", title_col: "name", detail: true, chips: &[0],
        intro: "Weapon talents, their perfect versions and which multiplier group they sit in.",
        cols: &[("scope","Applies to"),("name","Talent"),("perfect_name","Perfect talent"),("description","Description"),("mult_group","Multiplier group")] },
    Section { key: "mods", title: "Weapon Mods", group: "Weapons", table: "weapon_mods", title_col: "name", detail: false, chips: &[0],
        intro: "Weapon mods with bonuses, penalties and where to unlock them.",
        cols: &[("mod_type","Rail"),("slot","Slot"),("name","Mod"),("bonus","Bonus"),("penalty","Penalty"),("source","Source")] },
    Section { key: "gearsets", title: "Gear Sets", group: "Gear", table: "gearsets", title_col: "name", detail: true, chips: &[],
        intro: "Gear sets with 2/3/4-piece bonuses, chest and backpack talents and drop locations.",
        cols: &[("name","Set"),("cores","Core attribute"),("pc2","2pc"),("pc3","3pc"),("pc4","4pc"),("chest_talent","Chest talent"),
                ("backpack_talent","Backpack talent"),("source","Drop location"),("released","Released")] },
    Section { key: "brands", title: "Brand Sets", group: "Gear", table: "brands", title_col: "name", detail: true, chips: &[0],
        intro: "Brand sets with 1/2/3-piece bonuses and PvP values.",
        cols: &[("category","Category"),("name","Brand"),("core","Core"),("pc1","1pc"),("pc2","2pc"),("pc3","3pc"),("released","Released"),
                ("pvp_pc1","PvP 1pc"),("pvp_pc2","PvP 2pc"),("pvp_pc3","PvP 3pc")] },
    Section { key: "gear", title: "Named & Exotic Gear", group: "Gear", table: "gear_items", title_col: "name", detail: true, chips: &[0, 4],
        intro: "Named and exotic gear pieces with perks, attributes and sources.",
        cols: &[("slot","Slot"),("brand","Brand"),("name","Name"),("talent","Talent"),("rarity","Rarity"),("description","Talent / perk"),
                ("core","Core"),("minor1","Minor 1"),("minor2","Minor 2"),("minor3","Minor 3"),("source","How to get it")] },
    Section { key: "gear-talents", title: "Gear Talents", group: "Gear", table: "gear_talents", title_col: "name", detail: true, chips: &[0, 1],
        intro: "Chest and backpack talents, their perfect versions and what they multiply.",
        cols: &[("kind","Slot"),("category","Category"),("name","Talent"),("perfect_name","Perfect talent"),("description","Description"),
                ("mult_group","Multiplier group"),("pvp_modifier","PvP modifier")] },
    Section { key: "skills", title: "Skills", group: "Systems", table: "skills", title_col: "skill", detail: false, chips: &[],
        intro: "Skills and variants with stats per skill tier.",
        cols: &[("skill","Skill"),("variant","Variant"),("stat","Stat"),("t0","Base"),("t1","T1"),("t2","T2"),("t3","T3"),("t4","T4"),("t5","T5"),("t6","T6"),
                ("overcharge_stats","Overcharge"),("overcharge_effects","Overcharge effect")] },
    Section { key: "specializations", title: "Specializations", group: "Systems", table: "specializations", title_col: "name", detail: true, chips: &[],
        intro: "The six specializations plus universal perks.",
        cols: &[("name","Specialization"),("signature_weapon","Signature weapon"),("grenade","Grenade"),("released","Released"),("summary","Summary")] },
    Section { key: "attributes", title: "Attributes", group: "Systems", table: "attributes", title_col: "name", detail: false, chips: &[0],
        intro: "Every core, minor and mod attribute with its maximum roll. Red offense, blue defense, yellow skill.",
        cols: &[("grp","Group"),("subgroup","Kind"),("name","Attribute"),("max","Max"),("proto_max","Prototype max"),("tone","Type"),("note","Note")] },
    Section { key: "spec-perks", title: "Specialization Perks", group: "hidden", table: "spec_perks", title_col: "name", detail: false, chips: &[0],
        intro: "Every specialization perk.",
        cols: &[("spec","Specialization"),("kind","Kind"),("name","Perk"),("description","Description")] },
];

fn section(key: &str) -> Option<&'static Section> { SECTIONS.iter().find(|s| s.key == key) }

fn row_tone(s: &Section, get: &dyn Fn(&str) -> String) -> &'static str {
    match s.key {
        "weapons" => weapon_class_tone(&get("category")),
        "named-weapons" | "gear" => if get("rarity") == "exotic" { EXOTIC } else { NAMED },
        "weapon-talents" => group_tone(&get("mult_group")),
        "gearsets" => core_tone(&get("cores")),
        "brands" => core_tone(&get("core")),
        "gear-talents" => group_tone(&get("category")),
        "skills" => SKILL,
        "specializations" => spec_tone(&get("name")),
        "spec-perks" => spec_tone(&get("spec")),
        "attributes" => tone_name(&get("tone")),
        _ => UTILITY,
    }
}

// ---------------------------------------------------------------- state

struct App {
    db: Mutex<Connection>,
    builds_dir: PathBuf,
    /// normalised name -> (section key, id)
    index: HashMap<String, (&'static str, i64)>,
    /// (build_id, kind, normalised name)
    refs: Vec<(i64, String, String)>,
}
type St = State<Arc<App>>;

fn norm(s: &str) -> String { s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect() }

fn build_index(conn: &Connection) -> HashMap<String, (&'static str, i64)> {
    let mut idx = HashMap::new();
    let sources: &[(&str, &str, &[&str])] = &[
        ("gearsets", "gearsets", &["name"]), ("brands", "brands", &["name"]),
        ("named-weapons", "named_weapons", &["name"]), ("gear", "gear_items", &["name"]),
        ("weapon-talents", "weapon_talents", &["name", "perfect_name"]),
        ("gear-talents", "gear_talents", &["name", "perfect_name"]),
        ("weapons", "weapons", &["name"]), ("specializations", "specializations", &["name"]),
    ];
    for (key, table, cols) in sources {
        for col in *cols {
            if let Ok(mut st) = conn.prepare(&format!("SELECT id, {col} FROM {table}")) {
                let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)));
                if let Ok(rows) = rows {
                    for (id, name) in rows.flatten() {
                        let first = name.split('\n').next().unwrap_or("").to_string();
                        for n in [norm(&name), norm(&first), norm(&first.replace("Perfectly ", "").replace("Perfect ", ""))] {
                            if n.len() >= 3 { idx.entry(n).or_insert((*key, id)); }
                        }
                    }
                }
            }
        }
    }
    idx
}

fn make_app(db_path: &std::path::Path) -> Result<Arc<App>> {
    if !db_path.exists() {
        anyhow::bail!("{} not found. Run `cargo run --release -- import` first.", db_path.display());
    }
    let conn = Connection::open(db_path)?;
    let index = build_index(&conn);
    let refs = {
        let mut st = conn.prepare("SELECT build_id, kind, name FROM build_refs")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, norm(&r.get::<_, String>(2)?))))?;
        rows.flatten().collect()
    };
    Ok(Arc::new(App { db: Mutex::new(conn), builds_dir: PathBuf::from("resources/Builds"), index, refs }))
}

fn make_router(app: Arc<App>) -> Router {
    Router::new()
        .route("/", get(home))
        .route("/search", get(search))
        .route("/t/{key}", get(list))
        .route("/i/{key}/{id}", get(detail))
        .route("/builds", get(builds))
        .route("/b/{id}", get(build_detail))
        .route("/guide", get(guide))
        .route("/rec-weapons", get(rec_weapons))
        .route("/game", get(game))
        .route("/checklist", get(checklist))
        .route("/img/{file}", get(image))
        .with_state(app)
}

pub async fn serve(db_path: &std::path::Path, port: u16) -> Result<()> {
    let router = make_router(make_app(db_path)?);
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    println!("Division 2 database running at http://127.0.0.1:{port}");
    axum::serve(listener, router).await?;
    Ok(())
}

// ---------------------------------------------------------------- static export (Cloudflare Workers static assets)

fn safe_slug(file: &str) -> String {
    file.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' }).collect()
}

const SEARCH_JS: &str = r#"
(async function(){
  const out=document.getElementById('results'),input=document.querySelector('header input[name=q]');
  const q=(new URLSearchParams(location.search).get('q')||'').trim();
  if(input)input.value=q;
  document.getElementById('qh').textContent=q?'Results for “'+q+'”':'Search';
  if(!q){out.innerHTML='<p class="intro">Type in the box above.</p>';return;}
  const idx=await (await fetch('/search-index.json')).json();
  const words=q.toLowerCase().split(/\s+/).filter(Boolean);
  const groups={},order=[];
  for(const e of idx){if(words.every(w=>e.x.includes(w))){(groups[e.s]||(groups[e.s]=[])).push(e);if(!order.includes(e.s))order.push(e.s);}}
  if(!order.length){out.innerHTML='<p class="intro">Nothing found.</p>';return;}
  const esc=s=>s.replace(/[&<>"]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
  out.innerHTML=order.map(s=>{const l=groups[s];return '<h2>'+esc(s)+' <small>'+l.length+(l.length>40?' (first 40 shown)':'')+'</small></h2><div class="wrap short"><table><tbody>'
    +l.slice(0,40).map(e=>'<tr data-href="'+e.u+'" style="--tone:'+e.c+'"><td class="key"><a href="'+e.u+'">'+esc(e.t)+'</a></td><td class="clip">'+esc(e.d)+'</td></tr>').join('')+'</tbody></table></div>';}).join('');
})();
"#;

/// Render every page in-process and write a static site that Cloudflare can serve as Workers Static Assets.
pub async fn export(db_path: &std::path::Path, out: &std::path::Path) -> Result<()> {
    use axum::{body::Body, http::Request};
    use tower::ServiceExt;

    let app = make_app(db_path)?;
    let router = make_router(app.clone());
    if out.exists() { std::fs::remove_dir_all(out)?; }
    std::fs::create_dir_all(out)?;

    // image names are replaced by URL-safe slugs
    let mut imgs: Vec<(String, String)> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&app.builds_dir) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n.to_lowercase().ends_with(".jpg") { imgs.push((n.clone(), safe_slug(&n))); }
        }
    }
    std::fs::create_dir_all(out.join("img"))?;
    for (n, slug) in &imgs { std::fs::copy(app.builds_dir.join(n), out.join("img").join(slug))?; }

    // route list
    let mut routes: Vec<String> = vec!["/".into(), "/game".into(), "/checklist".into(), "/builds".into(), "/guide".into(), "/rec-weapons".into()];
    let mut search_index: Vec<Value> = Vec::new();
    {
        let conn = app.db.lock().unwrap();
        for s in SECTIONS {
            routes.push(format!("/t/{}", s.key));
            let rows = query_section(&conn, s, "", None)?;
            let ti = s.cols.iter().position(|(c, _)| *c == s.title_col).unwrap_or(0);
            for (id, cells) in &rows {
                if s.detail { routes.push(format!("/i/{}/{}", s.key, id)); }
                let get = |name: &str| s.cols.iter().position(|(c, _)| *c == name).map(|i| cells[i].clone()).unwrap_or_default();
                let desc: Vec<String> = cells.iter().enumerate().filter(|(i, v)| *i != ti && !v.trim().is_empty()).map(|(_, v)| v.split('\n').next().unwrap_or("").trim().to_string()).take(4).collect();
                let url = if s.detail { format!("/i/{}/{}/", s.key, id) } else { format!("/t/{}/?q={}", s.key, urlenc(&cells[ti])) };
                search_index.push(serde_json::json!({
                    "s": s.title, "t": cells[ti], "u": url, "c": row_tone(s, &get), "d": desc.join(" · "),
                    "x": cells.join(" ").to_lowercase(),
                }));
            }
        }
        let mut st = conn.prepare("SELECT id, title, COALESCE(code,''), COALESCE(category,''), COALESCE(data,'') FROM builds ORDER BY code")?;
        let rows: Vec<(i64, String, String, String, String)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.flatten().collect();
        for (id, title, code, cat, data) in rows {
            routes.push(format!("/b/{id}"));
            let blob = serde_json::from_str::<Value>(&data).map(|v| flatten_text(&v)).unwrap_or_default();
            search_index.push(serde_json::json!({
                "s": "Builds", "t": title, "u": format!("/b/{id}/"), "c": EXOTIC, "d": format!("{code} {cat}").trim().to_string(),
                "x": format!("{title} {code} {cat} {blob}").to_lowercase(),
            }));
        }
    }

    let fix_imgs = |mut html: String| -> String {
        for (n, slug) in &imgs { html = html.replace(&format!("/img/{}", urlenc(n)), &format!("/img/{slug}")); }
        html
    };
    let write = |route: &str, html: String| -> Result<()> {
        let dir = if route == "/" { out.to_path_buf() } else { out.join(route.trim_start_matches('/')) };
        std::fs::create_dir_all(&dir)?;
        std::fs::write(dir.join("index.html"), html)?;
        Ok(())
    };

    let mut n = 0usize;
    for r in &routes {
        let resp = router.clone().oneshot(Request::get(r.as_str()).body(Body::empty())?).await?;
        if !resp.status().is_success() { eprintln!("skip {r}: {}", resp.status()); continue; }
        let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX).await?;
        write(r, fix_imgs(String::from_utf8_lossy(&bytes).into_owned()))?;
        n += 1;
    }

    // client-side search + 404 page
    let search_body = format!("<h1 id=\"qh\">Search</h1><div id=\"results\"></div><script>{SEARCH_JS}</script>");
    let Html(search_html) = layout("Search", "", "", &search_body);
    write("/search", search_html)?;
    std::fs::write(out.join("search-index.json"), serde_json::to_string(&search_index)?)?;
    let Html(nf) = layout("Not found", "", "", "<h1>Page not found</h1><p class=\"intro\">That page isn't in the database. <a class=\"il\" href=\"/\">Back to the home page</a>.</p>");
    std::fs::write(out.join("404.html"), nf)?;
    std::fs::write(out.join("_headers"), "/img/*\n  Cache-Control: public, max-age=604800\n/search-index.json\n  Cache-Control: public, max-age=3600\n")?;

    let size: u64 = walk_size(out);
    println!("exported {n} pages + {} images + search index to {} ({:.1} MB)", imgs.len(), out.display(), size as f64 / 1e6);
    Ok(())
}

fn walk_size(p: &std::path::Path) -> u64 {
    std::fs::read_dir(p).map(|rd| rd.flatten().map(|e| {
        let m = e.metadata().ok();
        if m.as_ref().is_some_and(|m| m.is_dir()) { walk_size(&e.path()) } else { m.map(|m| m.len()).unwrap_or(0) }
    }).sum()).unwrap_or(0)
}

// ---------------------------------------------------------------- html helpers

fn esc(s: &str) -> String {
    // "30%\nRifle Damage" reads better as one line; collapse blank-line runs.
    let s = s.replace("%\n", "% ").replace("%%", "%");
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        if c == '\n' && (o.ends_with("<br>") || o.is_empty()) { continue; }
        match c {
            '&' => o.push_str("&amp;"), '<' => o.push_str("&lt;"), '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"), '\'' => o.push_str("&#39;"), '\n' => o.push_str("<br>"),
            _ => o.push(c),
        }
    }
    o
}

fn attr(s: &str) -> String { esc(s).replace("<br>", " ") }

fn badge(text: &str, color: &str) -> String {
    format!("<span class=\"badge\" style=\"--tone:{color}\">{}</span>", esc(text))
}

/// Link the first line / segment of `text` if it names a known item.
fn link_text(app: &App, text: &str) -> String {
    let t = text.trim();
    if t.is_empty() { return String::new(); }
    let first = t.split('\n').next().unwrap_or("").trim().trim_end_matches(':').trim();
    let candidates = [t.to_string(), first.to_string(), first.split(':').next().unwrap_or("").trim().to_string(),
                      first.replace("Perfectly ", "").replace("Perfect ", "")];
    for c in candidates {
        if let Some((key, id)) = app.index.get(&norm(&c)) {
            if norm(&c).len() >= 3 {
                let rest = t.strip_prefix(&c).unwrap_or(&t[0..0]);
                let rest = if t.starts_with(&c) { rest } else { "" };
                let body = if t.starts_with(&c) {
                    format!("<a class=\"il\" href=\"/i/{key}/{id}\">{}</a>{}{}", esc(&c),
                        if rest.starts_with('\n') { "<br>" } else { "" }, esc(rest.trim_start_matches('\n')))
                } else {
                    format!("<a class=\"il\" href=\"/i/{key}/{id}\">{}</a><br>{}", esc(&c), esc(t.split_once('\n').map(|x| x.1).unwrap_or("")))
                };
                return body;
            }
        }
    }
    esc(t)
}

fn link_name(app: &App, name: &str) -> String {
    match app.index.get(&norm(name)) {
        Some((key, id)) if norm(name).len() >= 3 => format!("<a class=\"chip link\" href=\"/i/{key}/{id}\">{}</a>", esc(name)),
        _ => format!("<span class=\"chip\">{}</span>", esc(name)),
    }
}

const NAV: &[(&str, &[(&str, &str)])] = &[
    ("Weapons", &[("/t/weapons", "Weapons"), ("/t/named-weapons", "Named & Exotic"), ("/t/weapon-talents", "Talents"), ("/t/mods", "Mods")]),
    ("Gear", &[("/t/gearsets", "Gear Sets"), ("/t/brands", "Brand Sets"), ("/t/gear", "Named & Exotic"), ("/t/gear-talents", "Talents")]),
    ("Systems", &[("/t/skills", "Skills"), ("/t/specializations", "Specializations"), ("/t/attributes", "Attributes")]),
    ("Builds", &[("/builds", "Build Gallery"), ("/guide", "Recommended Builds"), ("/rec-weapons", "Recommended Weapons")]),
];

fn layout(title: &str, active: &str, q: &str, body: &str) -> Html<String> {
    let mut nav = String::new();
    for (g, links) in NAV {
        let on = links.iter().any(|(h, _)| *h == active);
        let mut items = String::new();
        for (h, l) in *links {
            items.push_str(&format!("<a href=\"{h}\"{}>{l}</a>", if *h == active { " class=\"on\"" } else { "" }));
        }
        nav.push_str(&format!("<div class=\"grp{}\"><span>{g} ▾</span><div class=\"menu\">{items}</div></div>", if on { " on" } else { "" }));
    }
    nav.push_str(&format!("<a class=\"solo{}\" href=\"/checklist\">Checklist</a>", if active == "/checklist" { " on" } else { "" }));
    nav.push_str(&format!("<a class=\"solo{}\" href=\"/game\">Game Status</a>", if active == "/game" { " on" } else { "" }));
    Html(format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{t} · Division 2 Database</title><style>{CSS}</style></head><body>
<header><a class="brand" href="/"><span class="logo">◈</span> DIVISION 2 <b>DATABASE</b></a><nav>{nav}</nav>
<form action="/search" method="get"><input name="q" value="{q}" placeholder="Search everything   ( / )" autocomplete="off"></form></header>
<main>{body}</main><div id="zoom"></div><script>{JS}</script></body></html>"#,
        t = esc(title), q = attr(q)
    ))
}

async fn checklist(State(app): St) -> Result<Html<String>, (StatusCode, String)> {
    let conn = app.db.lock().unwrap();
    let col = |sql: &str| -> Vec<String> {
        conn.prepare(sql).and_then(|mut st| st.query_map([], |r| r.get::<_, String>(0)).map(|r| r.flatten().collect())).unwrap_or_default()
    };
    let classes = col("SELECT DISTINCT category FROM weapons WHERE category<>'' ORDER BY category");
    let skills = col("SELECT DISTINCT skill FROM skills WHERE skill<>'' AND skill NOT LIKE 'Unknown%' ORDER BY skill");
    let row = |id: &str, name: &str, href: &str, tone: &str| format!(
        "<div class=\"cl-row\" data-id=\"{}\" style=\"--tone:{tone}\"><a class=\"nm\" href=\"{}\">{}</a>\
         <label>Level <span class=\"cl-step\"><button data-d=\"-1\">−</button><input type=\"number\" class=\"lvl\" min=\"0\"><button data-d=\"1\">+</button></span></label>\
         <label>Target <input type=\"number\" class=\"tgt\" min=\"0\"></label><div class=\"cl-bar\"><i></i></div><div class=\"cl-left\"></div>\
         <input class=\"note\" placeholder=\"Note (e.g. needs 2 more weapon kills)\"><span></span></div>",
        attr(id), attr(href), esc(name));
    let group = |title: &str, tone: &str, rows: String| format!(
        "<div class=\"cl-grp\" style=\"--tone:{tone}\"><h2>{title}</h2><small></small></div><div>{rows}</div>");
    let weapons: String = classes.iter().map(|c| row(&format!("w:{c}"), c, &format!("/t/weapons?q={}", urlenc(c)), OFFENSE)).collect();
    let skill_rows: String = skills.iter().map(|k| row(&format!("s:{k}"), k, "/t/skills", SKILL)).collect();
    let body = format!(
        "<style>{}</style><h1>Proficiency Checklist</h1>\
         <p class=\"intro\">Track what still needs levelling: weapon classes, skills and armor. Set a level and a target for each row; the bar and the “to go” count update as you play. Progress is saved in <b>this browser</b> only. Use Export to back it up or move it to another device.</p>\
         <div class=\"cl-top\"><div class=\"cl-sum\"><div><b id=\"s-done\">0</b><span>at target</span></div><div><b id=\"s-left\">0</b><span>levels still to go</span></div><div><b id=\"s-next\">—</b><span>closest to done</span></div></div><span class=\"cl-sp\"></span>\
         <button class=\"cl-btn\" data-f=\"all\">All</button><button class=\"cl-btn\" data-f=\"todo\">Needs levelling</button><button class=\"cl-btn\" data-f=\"done\">Done</button>\
         <button class=\"cl-btn\" id=\"cl-alltgt\">Set all targets…</button><button class=\"cl-btn\" id=\"cl-export\">Export</button><button class=\"cl-btn\" id=\"cl-import\">Import</button><button class=\"cl-btn danger\" id=\"cl-reset\">Reset</button>\
         <input type=\"file\" id=\"cl-file\" accept=\"application/json\" hidden></div>\
         {}{}{}\
         <div class=\"cl-grp\" id=\"cl-custom-grp\" style=\"--tone:#8b97ad;display:none\"><h2>Your own</h2><small></small></div><div id=\"cl-custom\"></div>\
         <div class=\"cl-add\"><input id=\"cl-name\" placeholder=\"Add your own row (e.g. Specialization, Season Pass, a weapon)\"><button class=\"cl-btn\" id=\"cl-addbtn\">Add row</button></div>\
         <p class=\"cl-hint\">Levels are free numbers, so use whatever grade or rank the game shows you. The default target is 30, the Expertise cap; change it per row or with “Set all targets…”.</p>\
         <script>{}</script>",
        checklist::CSS,
        group("Weapon classes", OFFENSE, weapons), group("Skills", SKILL, skill_rows),
        group("Armor", DEFENSE, row("a:armor", "Armor", "/t/attributes", DEFENSE)),
        checklist::JS);
    Ok(layout("Checklist", "/checklist", "", &body))
}

fn err500(e: impl std::fmt::Display) -> (StatusCode, String) { (StatusCode::INTERNAL_SERVER_ERROR, format!("error: {e}")) }

// ---------------------------------------------------------------- queries

type Rows = Vec<(i64, Vec<String>)>;

fn query_section(conn: &Connection, s: &Section, q: &str, limit: Option<usize>) -> Result<Rows> {
    let cols: Vec<&str> = s.cols.iter().map(|(c, _)| *c).collect();
    let hay = cols.iter().map(|c| format!("COALESCE({c},'')")).collect::<Vec<_>>().join(" || ' ' || ");
    let sql = format!("SELECT id, {} FROM {} WHERE ({}) LIKE ?1 ORDER BY id {}", cols.join(", "), s.table, hay,
        limit.map(|l| format!("LIMIT {l}")).unwrap_or_default());
    let mut st = conn.prepare(&sql)?;
    let pat = format!("%{}%", q.replace(['%', '_'], ""));
    let rows = st.query_map(params![pat], |r| {
        let id: i64 = r.get(0)?;
        let cells = (0..cols.len()).map(|i| r.get::<_, Option<String>>(i + 1).map(|v| v.unwrap_or_default())).collect::<rusqlite::Result<Vec<_>>>()?;
        Ok((id, cells))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn count(conn: &Connection, table: &str) -> i64 {
    conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0)).unwrap_or(0)
}

fn meta(conn: &Connection, key: &str) -> String {
    conn.query_row("SELECT value FROM meta WHERE key=?1", params![key], |r| r.get(0)).unwrap_or_default()
}

fn render_table(app: &App, s: &Section, rows: &Rows, with_chips: bool) -> String {
    let chips = if with_chips && !s.chips.is_empty() {
        s.chips.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(",")
    } else { String::new() };
    let mut h = format!("<div class=\"wrap\"><table class=\"sortable t-{}\" data-chips=\"{chips}\"><thead><tr>", s.key);
    for (col, head) in s.cols { h.push_str(&format!("<th{}>{}</th>", if is_num_col(col) { " class=\"num\"" } else { "" }, esc(head))); }
    h.push_str("</tr></thead><tbody>");
    let title_idx = s.cols.iter().position(|(c, _)| *c == s.title_col).unwrap_or(0);
    for (id, cells) in rows {
        let get = |name: &str| s.cols.iter().position(|(c, _)| *c == name).map(|i| cells[i].clone()).unwrap_or_default();
        let tone = row_tone(s, &get);
        let href = if s.detail { format!(" data-href=\"/i/{}/{}\"", s.key, id) } else { String::new() };
        h.push_str(&format!("<tr style=\"--tone:{tone}\"{href}>"));
        for (i, ((col, _), v)) in s.cols.iter().zip(cells).enumerate() {
            let inner = match *col {
                "rarity" => if v.is_empty() { String::new() } else { badge(v, if v == "exotic" { EXOTIC } else { NAMED }) },
                "tone" => if v.is_empty() { String::new() } else { badge(v, tone_name(v)) },
                "talent" | "chest_talent" | "backpack_talent" | "brand" | "variant" | "perfect_name" => link_text(app, v),
                _ if i == title_idx && s.detail => format!("<a href=\"/i/{}/{}\">{}</a>", s.key, id, esc(v)),
                c if is_num_col(c) => esc(&fmt_num(v)),
                "pc2" | "pc3" | "cores" if s.key == "gearsets" => gs_cell(v, false),
                "pc4" if s.key == "gearsets" => gs_cell(v, true),
                _ => esc(v),
            };
            let long = v.len() > 90;
            let cls = if i == title_idx { "key" } else if is_num_col(col) { "num" } else if long { "clip" } else { "" };
            let data = if i < 2 || chips.contains(&i.to_string()) { format!(" data-v=\"{}\"", attr(v)) } else { String::new() };
            h.push_str(&format!("<td class=\"{cls}\"{data}>{inner}</td>"));
        }
        h.push_str("</tr>");
    }
    h.push_str("</tbody></table></div>");
    h
}

// ---------------------------------------------------------------- handlers: home / lists / search

async fn home(State(app): St) -> Html<String> {
    let conn = app.db.lock().unwrap();
    let season = meta(&conn, "current_season_name");
    let ys = meta(&conn, "current_year_season");
    let pill = if season.is_empty() { String::new() } else {
        format!("<a class=\"pill\" href=\"/game\"><i></i>{} · {}</a>", esc(&ys), esc(&season))
    };
    let stat = |n: i64, l: &str, href: &str| format!("<a href=\"{href}\"><b>{n}</b><span>{l}</span></a>");
    let stats = format!("<div class=\"statstrip\">{}{}{}{}{}</div>",
        stat(count(&conn, "weapons"), "weapons", "/t/weapons"),
        stat(count(&conn, "named_weapons") + count(&conn, "gear_items"), "named &amp; exotic items", "/t/named-weapons"),
        stat(count(&conn, "gearsets") + count(&conn, "brands"), "gear &amp; brand sets", "/t/gearsets"),
        stat(count(&conn, "skills"), "skills", "/t/skills"),
        stat(count(&conn, "builds"), "builds", "/builds"));
    let hero = format!(
        "<section class=\"landing\"><div class=\"glow\"></div>{pill}<h1>Every item. Every build.<br><em>One database.</em></h1>\
         <p class=\"lead\">A local, searchable reference for The Division 2: weapons, gear sets, talents, skills and specializations, \
         where to get them, and builds that use them.</p>\
         <form class=\"herosearch\" action=\"/search\" method=\"get\"><input name=\"q\" placeholder=\"Search an item, talent, gear set or build…\" autocomplete=\"off\"><button>Search</button></form>\
         <div class=\"tryrow\">Try <a href=\"/search?q=Striker\">Striker</a><a href=\"/search?q=Eagle+Bearer\">Eagle Bearer</a><a href=\"/search?q=Coyote\">Coyote</a><a href=\"/search?q=Perfect+Glass+Cannon\">Perfect Glass Cannon</a></div>{stats}</section>");

    // quick-start paths
    let paths = format!(
        "<div class=\"paths\"><a style=\"--tone:{OFFENSE}\" href=\"/t/weapons\"><small>Find gear</small><h3>What should I shoot?</h3><p>Browse every weapon, named and exotic version, talent and mod.</p></a>\
         <a style=\"--tone:{EXOTIC}\" href=\"/builds\"><small>Plan a build</small><h3>Show me working builds</h3><p>Screenshot builds and the curated guide, linked back to every item they use.</p></a>\
         <a style=\"--tone:{SKILL}\" href=\"/t/specializations\"><small>Learn the systems</small><h3>How do the pieces fit?</h3><p>Specializations, attributes and skill tiers, colour-coded by role.</p></a></div>");

    // latest web-researched additions (exotics first)
    let mut fresh: Vec<(bool, String, String, String, String)> = Vec::new();
    for (key, sql) in [
        ("named-weapons", "SELECT id, name, rarity, weapon_type, COALESCE(released,'') FROM named_weapons WHERE origin='web' AND released LIKE 'Y8%' ORDER BY id DESC LIMIT 12"),
        ("gear", "SELECT id, name, rarity, slot, COALESCE(released,'') FROM gear_items WHERE origin='web' AND released LIKE 'Y8%' ORDER BY id DESC LIMIT 12"),
        ("gearsets", "SELECT id, name, 'set', 'Gear set', COALESCE(released,'') FROM gearsets WHERE origin='web' ORDER BY id DESC LIMIT 4"),
    ] {
        if let Ok(mut st) = conn.prepare(sql) {
            let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?)));
            if let Ok(rows) = rows { for (id, n, rar, kind, rel) in rows.flatten() {
                fresh.push((rar == "exotic", format!("/i/{key}/{id}"), n, if rar == "set" { "Gear set".into() } else { format!("{rar} {kind}") }, rel));
            } }
        }
    }
    fresh.sort_by_key(|f| !f.0);
    let fresh_html: String = fresh.iter().take(6).map(|(ex, href, n, kind, rel)| {
        let tone = if *ex { EXOTIC } else { NAMED };
        format!("<a class=\"fresh\" style=\"--tone:{tone}\" href=\"{href}\"><small>{}</small><b>{}</b><em>{}</em></a>", esc(kind), esc(n), esc(rel))
    }).collect();

    // featured builds: one per gearset, with a description
    let mut feat = String::new();
    if let Ok(mut st) = conn.prepare("SELECT id, title, file, code, gearset, COALESCE(specialization,'') FROM builds WHERE gearset<>'' AND COALESCE(description,'')<>'' GROUP BY gearset ORDER BY code LIMIT 4") {
        let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?, r.get::<_, String>(5)?)));
        if let Ok(rows) = rows { for r in rows.flatten() { feat.push_str(&build_card(r.0, &r.1, &r.2, &r.3, &r.4, &r.5)); } }
    }

    // browse by area
    let mut browse = String::new();
    for (g, tone) in [("Weapons", OFFENSE), ("Gear", DEFENSE), ("Systems", SKILL)] {
        let mut items = String::new();
        for s in SECTIONS.iter().filter(|s| s.group == g) {
            items.push_str(&format!("<a href=\"/t/{}\"><span>{}</span><b>{}</b></a>", s.key, esc(s.title), count(&conn, s.table)));
        }
        browse.push_str(&format!("<div class=\"area\" style=\"--tone:{tone}\"><h3>{g}</h3>{items}</div>"));
    }
    let mut items = String::new();
    for (href, t, n) in [("/builds", "Build Gallery", count(&conn, "builds")), ("/guide", "Recommended Builds", count(&conn, "guide_entries")), ("/rec-weapons", "Recommended Weapons", count(&conn, "rec_weapons"))] {
        items.push_str(&format!("<a href=\"{href}\"><span>{t}</span><b>{n}</b></a>"));
    }
    browse.push_str(&format!("<div class=\"area\" style=\"--tone:{EXOTIC}\"><h3>Builds</h3>{items}</div>"));

    let legend = format!("<div class=\"legend\"><span><i style=\"background:{OFFENSE}\"></i>Offense / weapon</span><span><i style=\"background:{DEFENSE}\"></i>Defense / armor</span><span><i style=\"background:{SKILL}\"></i>Skill</span><span><i style=\"background:{UTILITY}\"></i>Utility</span><span><i style=\"background:{EXOTIC}\"></i>Exotic</span><span><i style=\"background:{NAMED}\"></i>Named</span></div>");
    let body = format!(
        "{hero}{paths}\
         <h2 class=\"sec\">New this season <a href=\"/game\">Game status →</a></h2><div class=\"freshrow\">{fresh_html}</div>\
         <h2 class=\"sec\">Featured builds <a href=\"/builds\">All builds →</a></h2><div class=\"gallery\">{feat}</div>\
         <h2 class=\"sec\">Browse the database</h2><div class=\"areas\">{browse}</div>\
         <footer class=\"foot\">{legend}<p>Data from your gear spreadsheet and build guides, plus web research (marked “from web research” with a source link). Build details were read from screenshots by AI, so check the image.</p></footer>");
    layout("Home", "", "", &body)
}

#[derive(Deserialize)]
struct Q { q: Option<String> }

async fn list(State(app): St, Path(key): Path<String>, Query(p): Query<Q>) -> Result<Html<String>, (StatusCode, String)> {
    let s = section(&key).ok_or((StatusCode::NOT_FOUND, "no such section".into()))?;
    let q = p.q.unwrap_or_default();
    let conn = app.db.lock().unwrap();
    let nav_href = format!("/t/{}", s.key);
    match s.key {
        "specializations" => return Ok(layout(s.title, &nav_href, "", &specs_page(&app, &conn).map_err(err500)?)),
        "skills" => return Ok(layout(s.title, &nav_href, "", &skills_page(&conn).map_err(err500)?)),
        "attributes" => return Ok(layout(s.title, &nav_href, "", &attributes_page(&conn).map_err(err500)?)),
        _ => {}
    }
    let rows = query_section(&conn, s, &q, None).map_err(err500)?;
    let body = format!(
        "<h1>{}</h1><p class=\"intro\">{}</p><div class=\"toolbar\"><input id=\"live\" placeholder=\"Filter {}…\" value=\"{}\" autocomplete=\"off\"><span class=\"count\"><b id=\"cnt\">{}</b> rows</span></div><div id=\"chips\"></div>{}",
        esc(s.title), esc(s.intro), attr(&s.title.to_lowercase()), attr(&q), rows.len(), render_table(&app, s, &rows, true));
    Ok(layout(s.title, &nav_href, "", &body))
}

async fn search(State(app): St, Query(p): Query<Q>) -> Result<Html<String>, (StatusCode, String)> {
    let q = p.q.unwrap_or_default();
    let q = q.trim();
    if q.is_empty() { return Ok(layout("Search", "", "", "<h1>Search</h1><p class=\"intro\">Type in the box above.</p>")); }
    let conn = app.db.lock().unwrap();
    let mut body = format!("<h1>Results for “{}”</h1>", esc(q));
    let mut total = 0;
    // builds first
    {
        let like = format!("%{}%", q.replace(['%', '_'], ""));
        let mut st = conn.prepare("SELECT id, title, file, code FROM builds WHERE title||' '||COALESCE(data,'')||' '||category LIKE ?1 ORDER BY code LIMIT 60").map_err(err500)?;
        let rows: Vec<(i64, String, String, String)> = st.query_map(params![like], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).map_err(err500)?.flatten().collect();
        if !rows.is_empty() {
            total += rows.len();
            body.push_str(&format!("<h2>Builds <small>{}</small></h2><div class=\"gallery\">", rows.len()));
            for (id, title, file, code) in rows { body.push_str(&build_card(id, &title, &file, &code, "", "")); }
            body.push_str("</div>");
        }
    }
    for s in SECTIONS {
        let rows = query_section(&conn, s, q, Some(40)).map_err(err500)?;
        if rows.is_empty() { continue; }
        total += rows.len();
        body.push_str(&format!("<h2><a href=\"/t/{}?q={}\">{}</a> <small>{} shown</small></h2>{}", s.key, attr(q), esc(s.title), rows.len(), render_table(&app, s, &rows, false)));
    }
    if total == 0 { body.push_str("<p class=\"intro\">Nothing found.</p>"); }
    Ok(layout("Search", "", q, &body))
}

// ---------------------------------------------------------------- custom list pages

fn specs_page(app: &App, conn: &Connection) -> Result<String> {
    let mut h = String::from("<h1>Specializations</h1><p class=\"intro\">Pick one to see its perks, signature weapon and the builds that use it.</p><div class=\"cards big\">");
    let mut st = conn.prepare("SELECT CAST(id AS TEXT), name, signature_weapon, grenade, released, summary FROM specializations ORDER BY id")?;
    let rows: Vec<Vec<String>> = st.query_map([], |r| (0..6).map(|i| r.get::<_, Option<String>>(i).map(|v| v.unwrap_or_default())).collect())?.flatten().collect();
    for r in rows {
        let tone = spec_tone(&r[1]);
        let n: i64 = conn.query_row("SELECT COUNT(*) FROM spec_perks WHERE spec=?1", params![r[1]], |x| x.get(0)).unwrap_or(0);
        let used = builds_for(app, "specialization", &r[1]).len();
        h.push_str(&format!(
            "<a class=\"card\" style=\"--tone:{tone}\" href=\"/i/specializations/{}\"><span class=\"n\">{n}</span><small>perks</small><h3>{}</h3><p>{}</p><div class=\"meta\">{}{}{}</div></a>",
            r[0], esc(&r[1]), esc(&r[5]),
            if r[2].is_empty() { String::new() } else { format!("<span>⌖ {}</span>", esc(&r[2])) },
            if r[3].is_empty() { String::new() } else { format!("<span>✹ {}</span>", esc(&r[3])) },
            if used > 0 { format!("<span>{used} builds</span>") } else { String::new() }));
    }
    h.push_str("</div>");
    Ok(h)
}

fn skills_page(conn: &Connection) -> Result<String> {
    let mut st = conn.prepare("SELECT skill, variant, stat, t0,t1,t2,t3,t4,t5,t6, overcharge_stats FROM skills ORDER BY id")?;
    let rows: Vec<Vec<String>> = st.query_map([], |r| (0..11).map(|i| r.get::<_, Option<String>>(i).map(|v| v.unwrap_or_default())).collect())?.flatten().collect();
    let mut h = String::from("<h1>Skills</h1><p class=\"intro\">Expand a variant to see its stats per skill tier.</p><div class=\"toolbar\"><input id=\"live-details\" placeholder=\"Filter skills…\" autocomplete=\"off\"></div>");
    let (mut cur_skill, mut cur_var) = (String::new(), String::new());
    let mut open = false;
    for r in &rows {
        if r[0] != cur_skill {
            if open { h.push_str("</tbody></table></div></details></div>"); open = false; }
            if !cur_skill.is_empty() { h.push_str("</section>"); }
            h.push_str(&format!("<section class=\"skillgrp\"><h2 style=\"--tone:{SKILL}\">{}</h2>", esc(&r[0])));
            cur_skill = r[0].clone(); cur_var.clear();
        }
        if r[1] != cur_var {
            if open { h.push_str("</tbody></table></div></details></div>"); }
            h.push_str(&format!("<div class=\"fold\" data-text=\"{} {}\"><details><summary>{}</summary><div class=\"wrap\"><table><thead><tr><th>Stat</th><th>Base</th><th>T1</th><th>T2</th><th>T3</th><th>T4</th><th>T5</th><th>T6</th><th>Overcharge</th></tr></thead><tbody>", attr(&r[0]), attr(&r[1]), esc(&r[1])));
            cur_var = r[1].clone(); open = true;
        }
        h.push_str("<tr>");
        h.push_str(&format!("<td class=\"key\">{}</td>", esc(&r[2])));
        for i in 3..11 { h.push_str(&format!("<td>{}</td>", esc(&r[i]))); }
        h.push_str("</tr>");
    }
    if open { h.push_str("</tbody></table></div></details></div>"); }
    if !cur_skill.is_empty() { h.push_str("</section>"); }
    Ok(h)
}

fn attributes_page(conn: &Connection) -> Result<String> {
    let mut h = format!("<h1>Attributes</h1><p class=\"intro\">Maximum rolls for every attribute. <span class=\"inl\" style=\"--tone:{OFFENSE}\">Offense</span> <span class=\"inl\" style=\"--tone:{DEFENSE}\">Defense</span> <span class=\"inl\" style=\"--tone:{SKILL}\">Skill</span> <span class=\"inl\" style=\"--tone:{UTILITY}\">Utility</span></p>");
    let mut st = conn.prepare("SELECT grp, subgroup, name, max, proto_max, keener, note, tone FROM attributes ORDER BY id")?;
    let rows: Vec<Vec<String>> = st.query_map([], |r| (0..8).map(|i| r.get::<_, Option<String>>(i).map(|v| v.unwrap_or_default())).collect())?.flatten().collect();
    let (mut grp, mut sub) = (String::new(), String::new());
    let mut open = false;
    for r in &rows {
        if r[0] != grp || r[1] != sub {
            if open { h.push_str("</tbody></table></div>"); }
            if r[0] != grp { h.push_str(&format!("<h2>{}</h2>", esc(&r[0]))); }
            let keener = r[0].to_lowercase().contains("keener");
            h.push_str(&format!("<h3 class=\"sub\">{}</h3><div class=\"wrap short\"><table><thead><tr><th>Attribute</th><th>{}</th><th>Prototype max</th><th>Note</th></tr></thead><tbody>",
                esc(&r[1]), if keener { "Value" } else { "Max" }));
            grp = r[0].clone(); sub = r[1].clone(); open = true;
        }
        let max = if r[3].is_empty() { &r[5] } else { &r[3] };
        h.push_str(&format!("<tr style=\"--tone:{}\"><td class=\"key\">{}</td><td>{}</td><td>{}</td><td class=\"clip\">{}</td></tr>",
            tone_name(&r[7]), esc(&r[2]), esc(max), esc(&r[4]), esc(&r[6])));
    }
    if open { h.push_str("</tbody></table></div>"); }
    let mut st = conn.prepare("SELECT status, pct_required FROM status_immunities ORDER BY id")?;
    let imm: Vec<(String, String)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.flatten().collect();
    if !imm.is_empty() {
        h.push_str("<h2>Status effect immunity</h2><p class=\"intro\">Resistance needed to be immune to each status effect.</p><div class=\"wrap short\"><table><thead><tr><th>Status</th><th>% required</th></tr></thead><tbody>");
        for (s, p) in imm { h.push_str(&format!("<tr style=\"--tone:{SKILL}\"><td class=\"key\">{}</td><td>{}%</td></tr>", esc(&s), esc(&p))); }
        h.push_str("</tbody></table></div>");
    }
    Ok(h)
}

// ---------------------------------------------------------------- detail pages

fn builds_for(app: &App, kind: &str, name: &str) -> Vec<i64> {
    let n = norm(name);
    if n.len() < 3 { return vec![]; }
    let mut ids: Vec<i64> = app.refs.iter()
        .filter(|(_, k, rn)| (k == kind || (kind == "talent" && k == "talent")) && (rn == &n || (n.len() >= 6 && rn.contains(&n))))
        .map(|(b, _, _)| *b).collect();
    ids.sort(); ids.dedup();
    ids
}

fn builds_block(app: &App, conn: &Connection, title: &str, ids: &[i64]) -> String {
    if ids.is_empty() { return String::new(); }
    let mut h = format!("<h2>{} <small>{}</small></h2><div class=\"gallery\">", esc(title), ids.len());
    for id in ids {
        if let Ok((t, f, c, gs, sp)) = conn.query_row("SELECT title, file, code, gearset, specialization FROM builds WHERE id=?1", params![id],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?))) {
            h.push_str(&build_card(*id, &t, &f, &c, &gs, &sp));
        }
    }
    let _ = app;
    h.push_str("</div>");
    h
}

/// Gear-set cells: wrapped sentence fragments are rejoined and, for talent cells, the first line (the talent name) is bolded.
fn gs_cell(v: &str, title: bool) -> String {
    let mut lines: Vec<String> = Vec::new();
    for l in v.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let cont = l.chars().next().is_some_and(|c| c.is_lowercase()) || lines.last().is_some_and(|p| p.ends_with('%') || p.ends_with(','));
        match lines.last_mut() { Some(p) if cont => { p.push(' '); p.push_str(l); } _ => lines.push(l.to_string()) }
    }
    let mut out = String::new();
    for (i, l) in lines.iter().enumerate() {
        if i == 0 && title && lines.len() > 1 { out.push_str(&format!("<b class=\"tn\">{}</b>", esc(l))); }
        else { out.push_str(&format!("<div>{}</div>", esc(l))); }
    }
    out
}

struct WRow { id: i64, name: String, family: String, category: String, rpm: String, mag: String, damage: String, reload: String, range: String, named: Option<String>, base: String }

/// Weapon rows; sheet rows for named versions are called "Name (Base weapon)" (some with a trailing "(PTS)").
fn load_weapons(conn: &Connection) -> Vec<WRow> {
    let Ok(mut st) = conn.prepare("SELECT id, name, family, category, rpm, mag, damage, reload, optimal_range FROM weapons ORDER BY id") else { return vec![] };
    let t = |r: &rusqlite::Row, i: usize| r.get::<_, Option<String>>(i).ok().flatten().unwrap_or_default();
    st.query_map([], |r| {
        let name = t(r, 1);
        let clean = name.replace("(PTS)", "");
        let clean = clean.trim();
        let (named, base) = match clean.split_once(" (") {
            Some((n, b)) => (Some(n.trim().to_string()), b.trim_end_matches(')').trim().to_string()),
            None => (None, String::new()),
        };
        Ok(WRow { id: r.get(0)?, name: clean.to_string(), family: t(r, 2), category: t(r, 3), rpm: t(r, 4), mag: t(r, 5), damage: t(r, 6), reload: t(r, 7), range: t(r, 8), named, base })
    }).map(|x| x.flatten().collect()).unwrap_or_default()
}

fn is_num_col(c: &str) -> bool {
    matches!(c, "rpm" | "mag" | "modded_mag" | "reload" | "damage" | "total_mag" | "optimal_range" | "t0" | "t1" | "t2" | "t3" | "t4" | "t5" | "t6")
}

/// 58896.5 -> "58,897"; 2.30 -> "2.3"; non-numbers pass through unchanged.
fn fmt_num(v: &str) -> String {
    let t = v.trim();
    let Ok(x) = t.replace(',', "").parse::<f64>() else { return v.to_string() };
    if !x.is_finite() || t.ends_with('%') { return v.to_string() }
    let dp: i32 = if x.abs() >= 100.0 { 0 } else { 2 };
    let k = 10f64.powi(dp);
    let s = format!("{:.*}", dp as usize, (x * k).round() / k);
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    let (neg, s) = match s.strip_prefix('-') { Some(r) => (true, r.to_string()), None => (false, s) };
    let (int, frac) = match s.split_once('.') { Some((a, b)) => (a.to_string(), format!(".{b}")), None => (s.clone(), String::new()) };
    let mut out = String::new();
    for (i, c) in int.chars().enumerate() { if i > 0 && (int.len() - i) % 3 == 0 { out.push(','); } out.push(c); }
    format!("{}{out}{frac}", if neg { "-" } else { "" })
}

fn pretty_label(col: &str) -> String {
    let mut s = col.replace('_', " ");
    if let Some(f) = s.get(0..1) { s = f.to_uppercase() + &s[1..]; }
    s
}

async fn detail(State(app): St, Path((key, id)): Path<(String, i64)>) -> Result<Html<String>, (StatusCode, String)> {
    let s = section(&key).ok_or((StatusCode::NOT_FOUND, "no such section".into()))?;
    let conn = app.db.lock().unwrap();
    let mut st = conn.prepare(&format!("SELECT * FROM {} WHERE id=?1", s.table)).map_err(err500)?;
    let names: Vec<String> = st.column_names().into_iter().map(|c| c.to_string()).collect();
    let vals: Vec<String> = st.query_row(params![id], |r| (0..names.len()).map(|i| r.get::<_, Option<String>>(i).or_else(|_| r.get::<_, i64>(i).map(|v| Some(v.to_string()))).map(|v| v.unwrap_or_default())).collect())
        .map_err(|_| (StatusCode::NOT_FOUND, "no such item".to_string()))?;
    let get = |c: &str| names.iter().position(|n| n == c).map(|i| vals[i].clone()).unwrap_or_default();
    let title = get(s.title_col);
    let tone = row_tone(s, &get);
    let mut badges = String::new();
    badges.push_str(&badge(s.title, tone));
    if get("rarity") == "exotic" { badges.push_str(&badge("Exotic", EXOTIC)); } else if get("rarity") == "named" { badges.push_str(&badge("Named", NAMED)); }
    let origin = get("origin");
    if origin == "web" {
        let url = get("source_url");
        badges.push_str(&format!("<span class=\"badge web\">from web research{}</span>", if url.is_empty() { String::new() } else { format!(" · <a href=\"{}\" target=\"_blank\" rel=\"noopener\">source</a>", attr(&url)) }));
    }
    // fields
    let hide = ["id", "origin", "source_url", "rarity", "tone", "dps", "sustain_dps", "modded_sustain"];
    let mut fields = String::new();
    let short_first: Vec<usize> = (0..names.len()).collect();
    for i in short_first {
        let n = names[i].as_str();
        if hide.contains(&n) || (n == "kind" && s.key == "specializations") || vals[i].trim().is_empty() || n == s.title_col { continue; }
        let label = s.cols.iter().find(|(c, _)| *c == n).map(|(_, h)| h.to_string()).unwrap_or_else(|| pretty_label(n));
        let v = &vals[i];
        let rendered = match n {
            "talent" | "chest_talent" | "backpack_talent" | "brand" | "variant" | "perfect_name" => link_text(&app, v),
            c if is_num_col(c) => esc(&fmt_num(v)),
            _ => esc(v),
        };
        let wide = if v.len() > 70 || v.contains('\n') { " wide" } else { "" };
        fields.push_str(&format!("<div class=\"field{wide}\"><label>{}</label><div>{}</div></div>", esc(&label), rendered));
    }
    let mut extra = String::new();
    match s.key {
        "named-weapons" => {
            let ws = load_weapons(&conn);
            let own = ws.iter().find(|w| w.named.as_deref().map(norm) == Some(norm(&title))).or_else(|| ws.iter().find(|w| norm(&w.name) == norm(&title)));
            let variant = get("variant");
            let base = ws.iter().find(|w| w.named.is_none() && norm(&w.name) == norm(&variant))
                .or_else(|| ws.iter().find(|w| w.named.is_none() && norm(&w.family) == norm(&variant)))
                .or_else(|| own.and_then(|o| ws.iter().find(|w| w.named.is_none() && norm(&w.name) == norm(&o.base))));
            let card = |w: &WRow| format!("<div class=\"stats\"><a class=\"statcard\" href=\"/i/weapons/{}\"><b>{}</b><small>{}</small></a><div class=\"statcard\"><b>{}</b><small>RPM</small></div><div class=\"statcard\"><b>{}</b><small>Mag</small></div><div class=\"statcard\"><b>{}</b><small>Damage</small></div><div class=\"statcard\"><b>{}</b><small>Reload (s)</small></div><div class=\"statcard\"><b>{}</b><small>Range (m)</small></div></div>",
                w.id, esc(&w.name), esc(&w.category), esc(&fmt_num(&w.rpm)), esc(&fmt_num(&w.mag)), esc(&fmt_num(&w.damage)), esc(&fmt_num(&w.reload)), esc(&fmt_num(&w.range)));
            if let Some(o) = own { extra.push_str(&format!("<h2>This weapon's stats</h2>{}", card(o))); }
            if let Some(w) = base { if own.map(|o| o.id) != Some(w.id) { extra.push_str(&format!("<h2>Base weapon</h2>{}", card(w))); } }
            extra.push_str(&builds_block(&app, &conn, "Used in builds", &builds_for(&app, "weapon", &title)));
        }
        "weapons" => {
            let ws = load_weapons(&conn);
            let me = ws.iter().find(|w| w.id == id);
            let mut st = conn.prepare("SELECT id, name, variant, talent, source FROM named_weapons ORDER BY id").map_err(err500)?;
            let all: Vec<(i64, String, String, String, String)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, String>(2).unwrap_or_default(), r.get::<_, String>(3).unwrap_or_default(), r.get::<_, String>(4).unwrap_or_default()))).map_err(err500)?.flatten().collect();
            let rows: Vec<&(i64, String, String, String, String)> = match me {
                Some(w) if w.named.is_some() => all.iter().filter(|n| norm(&n.1) == norm(w.named.as_deref().unwrap())).collect(),
                Some(w) => all.iter().filter(|n| norm(&n.1) == norm(&w.name) || norm(&n.2) == norm(&w.name) || (w.name == w.family && norm(&n.2) == norm(&w.family) && !ws.iter().any(|o| o.id != w.id && o.named.is_none() && norm(&o.name) == norm(&n.2)))).collect(),
                None => vec![],
            };
            if !rows.is_empty() {
                extra.push_str("<h2>Named &amp; exotic versions</h2><div class=\"wrap short\"><table><thead><tr><th>Name</th><th>Talent</th><th>How to get it</th></tr></thead><tbody>");
                for (i, n, _, t, so) in rows { extra.push_str(&format!("<tr style=\"--tone:{NAMED}\" data-href=\"/i/named-weapons/{i}\"><td class=\"key\"><a href=\"/i/named-weapons/{i}\">{}</a></td><td class=\"clip\">{}</td><td class=\"clip\">{}</td></tr>", esc(n), esc(t), esc(so))); }
                extra.push_str("</tbody></table></div>");
            }
            extra.push_str(&builds_block(&app, &conn, "Used in builds", &builds_for(&app, "weapon", &title)));
        }
        "gearsets" => {
            let mut ids = builds_for(&app, "gearset", &title);
            if let Ok(mut st) = conn.prepare("SELECT id FROM builds WHERE gearset=?1") {
                ids.extend(st.query_map(params![title], |r| r.get::<_, i64>(0)).map(|x| x.flatten().collect::<Vec<_>>()).unwrap_or_default());
            }
            ids.sort(); ids.dedup();
            extra.push_str(&builds_block(&app, &conn, &format!("Builds using {title}"), &ids));
        }
        "brands" => {
            let mut st = conn.prepare("SELECT id, name, slot, source FROM gear_items WHERE lower(brand) LIKE lower(?1) ORDER BY id").map_err(err500)?;
            let rows: Vec<(i64, String, String, String)> = st.query_map(params![format!("{}%", title.trim())], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).map_err(err500)?.flatten().collect();
            if !rows.is_empty() {
                extra.push_str("<h2>Named gear from this brand</h2><div class=\"wrap short\"><table><thead><tr><th>Name</th><th>Slot</th><th>How to get it</th></tr></thead><tbody>");
                for (i, n, sl, so) in rows { extra.push_str(&format!("<tr style=\"--tone:{NAMED}\" data-href=\"/i/gear/{i}\"><td class=\"key\"><a href=\"/i/gear/{i}\">{}</a></td><td>{}</td><td class=\"clip\">{}</td></tr>", esc(&n), esc(&sl), esc(&so))); }
                extra.push_str("</tbody></table></div>");
            }
            extra.push_str(&builds_block(&app, &conn, "Builds using this brand", &builds_for(&app, "gearset", &title)));
        }
        "gear" => {
            extra.push_str(&builds_block(&app, &conn, "Used in builds", &builds_for(&app, "gear", &title)));
        }
        "weapon-talents" | "gear-talents" => {
            let pn = get("perfect_name");
            let mut ids = builds_for(&app, "talent", &title);
            if !pn.is_empty() { ids.extend(builds_for(&app, "talent", &pn)); }
            ids.sort(); ids.dedup();
            let mut items = String::new();
            for (tbl, route, extra_cols) in [("named_weapons", "named-weapons", "talent"), ("gear_items", "gear", "talent || ' ' || description")] {
                let sql = format!("SELECT id, name FROM {tbl} WHERE ({extra_cols}) LIKE ?1 ORDER BY id LIMIT 40");
                if let Ok(mut st) = conn.prepare(&sql) {
                    let hits: Vec<(i64, String)> = st.query_map(params![format!("%{}%", title)], |r| Ok((r.get(0)?, r.get(1)?))).map(|x| x.flatten().collect()).unwrap_or_default();
                    if title.len() >= 4 { for (i, n) in hits { items.push_str(&format!("<a class=\"chip link\" href=\"/i/{route}/{i}\">{}</a>", esc(&n))); } }
                }
            }
            if !items.is_empty() { extra.push_str(&format!("<h2>Items with this talent</h2><div class=\"chips\">{items}</div>")); }
            extra.push_str(&builds_block(&app, &conn, "Used in builds", &ids));
        }
        "specializations" => {
            let mut st = conn.prepare("SELECT kind, name, description FROM spec_perks WHERE spec=?1 ORDER BY id").map_err(err500)?;
            let perks: Vec<(String, String, String)> = st.query_map(params![title], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map_err(err500)?.flatten().collect();
            let mut kind = String::new();
            for (k, n, d) in perks {
                if k != kind { if !kind.is_empty() { extra.push_str("</div>"); } extra.push_str(&format!("<h2>{}</h2><div class=\"perks\">", esc(&k))); kind = k; }
                extra.push_str(&format!("<div class=\"perk\"><b>{}</b><p>{}</p></div>", esc(&n), esc(&d)));
            }
            if !kind.is_empty() { extra.push_str("</div>"); }
            extra.push_str(&builds_block(&app, &conn, "Builds using this specialization", &builds_for(&app, "specialization", &title)));
        }
        _ => {}
    }
    let body = format!("<div class=\"crumb\"><a href=\"/\">Home</a> / <a href=\"/t/{}\">{}</a></div><section class=\"detail\" style=\"--tone:{tone}\"><div class=\"dhead\"><h1>{}</h1><div class=\"badges\">{badges}</div></div><div class=\"fields\">{fields}</div></section>{extra}",
        s.key, esc(s.title), esc(&title));
    Ok(layout(&title, &format!("/t/{}", s.key), "", &body))
}

// ---------------------------------------------------------------- builds

fn build_card(id: i64, title: &str, file: &str, code: &str, gearset: &str, spec: &str) -> String {
    let tags = format!("{}{}", if gearset.is_empty() { String::new() } else { badge(gearset, SKILL) },
        if spec.is_empty() { String::new() } else { badge(spec, spec_tone(spec)) });
    format!("<a class=\"bcard\" href=\"/b/{id}\" data-text=\"{} {} {} {}\"><div class=\"thumb\"><img loading=\"lazy\" src=\"/img/{}\" alt=\"{}\"><span class=\"code\">{}</span></div><div class=\"bt\"><b>{}</b><div class=\"tags\">{tags}</div></div></a>",
        attr(title), attr(code), attr(gearset), attr(spec), urlenc(file), attr(title), esc(code), esc(title))
}

fn urlenc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

async fn builds(State(app): St) -> Result<Html<String>, (StatusCode, String)> {
    let conn = app.db.lock().unwrap();
    let mut st = conn.prepare("SELECT id, title, file, code, gearset, specialization, char_slot, category FROM builds ORDER BY code").map_err(err500)?;
    let rows: Vec<Vec<String>> = st.query_map([], |r| (0..8).map(|i| r.get::<_, Option<String>>(i).or_else(|_| r.get::<_, i64>(i).map(|v| Some(v.to_string()))).map(|v| v.unwrap_or_default())).collect()).map_err(err500)?.flatten().collect();
    let mut h = format!("<h1>Build Gallery</h1><p class=\"intro\">{} builds. Click one for the full-size screenshot, the items it uses and links back into the database.</p><div class=\"toolbar\"><input id=\"live-cards\" placeholder=\"Filter builds: gearset, weapon, talent, skill…\" autocomplete=\"off\"><span class=\"count\"><b id=\"cnt\">{}</b> builds</span></div><div id=\"cardchips\" data-attrs=\"gearset,spec,char\"></div><div class=\"gallery big\">", rows.len(), rows.len());
    for r in &rows {
        let data = r[0].parse::<i64>().ok().and_then(|id| conn.query_row("SELECT COALESCE(data,'') FROM builds WHERE id=?1", params![id], |x| x.get::<_, String>(0)).ok()).unwrap_or_default();
        let blob = serde_json::from_str::<Value>(&data).map(|v| flatten_text(&v)).unwrap_or_default();
        let mut card = build_card(r[0].parse().unwrap_or(0), &r[1], &r[2], &r[3], &r[4], &r[5]);
        card = card.replacen("<a class=\"bcard\"", &format!("<a class=\"bcard\" data-gearset=\"{}\" data-spec=\"{}\" data-char=\"{}\" data-blob=\"{}\"", attr(&r[4]), attr(&r[5]), attr(&r[6]), attr(&blob)), 1);
        h.push_str(&card);
    }
    h.push_str("</div>");
    Ok(layout("Build Gallery", "/builds", "", &h))
}

fn flatten_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().map(flatten_text).collect::<Vec<_>>().join(" "),
        Value::Object(o) => o.iter().filter(|(k, _)| k.as_str() != "file").map(|(_, v)| flatten_text(v)).collect::<Vec<_>>().join(" "),
        _ => String::new(),
    }
}

fn v_str(v: &Value, k: &str) -> String { v.get(k).and_then(Value::as_str).unwrap_or("").to_string() }
fn v_arr<'a>(v: &'a Value, k: &str) -> &'a [Value] { v.get(k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]) }

async fn build_detail(State(app): St, Path(id): Path<i64>) -> Result<Html<String>, (StatusCode, String)> {
    let conn = app.db.lock().unwrap();
    let (code, char_slot, file, title, gearset, category, description, spec, data): (String, String, String, String, String, String, String, String, String) =
        conn.query_row("SELECT code, char_slot, file, title, gearset, category, description, specialization, COALESCE(data,'') FROM builds WHERE id=?1", params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?)))
            .map_err(|_| (StatusCode::NOT_FOUND, "no such build".to_string()))?;
    let prev: Option<i64> = conn.query_row("SELECT id FROM builds WHERE code < ?1 ORDER BY code DESC LIMIT 1", params![code], |r| r.get(0)).ok();
    let next: Option<i64> = conn.query_row("SELECT id FROM builds WHERE code > ?1 ORDER BY code ASC LIMIT 1", params![code], |r| r.get(0)).ok();
    let guide_link: Option<String> = conn.query_row("SELECT link FROM guide_entries WHERE build_id=?1", params![id], |r| r.get(0)).ok();
    let json: Value = serde_json::from_str(&data).unwrap_or(Value::Null);

    let mut tags = badge(&char_slot, UTILITY);
    if !gearset.is_empty() { tags.push_str(&badge(&gearset, SKILL)); }
    if !spec.is_empty() { tags.push_str(&badge(&spec, spec_tone(&spec))); }
    if !category.is_empty() { tags.push_str(&badge(&category, EXOTIC)); }

    let mut side = String::new();
    if !description.is_empty() { side.push_str(&format!("<div class=\"note\"><b>Why it's recommended</b><p>{}</p></div>", esc(&description))); }
    if let Some(l) = guide_link { side.push_str(&format!("<p><a class=\"btn\" href=\"{}\" target=\"_blank\" rel=\"noopener\">Open original drawing ↗</a></p>", attr(&l))); }

    if !json.is_null() {
        if !spec.is_empty() { side.push_str(&format!("<h3>Specialization</h3><div class=\"chips\">{}</div>", link_name(&app, &spec))); }
        let sets: Vec<String> = v_arr(&json, "gear_sets_brands").iter().map(|x| {
            let n = v_str(x, "name"); let p = x.get("pieces").and_then(Value::as_i64).unwrap_or(0);
            let clean = n.split('(').next().unwrap_or("").trim().to_string();
            format!("{}{}", link_name(&app, &clean), if p > 0 { format!("<em class=\"x\">×{p}</em>") } else { String::new() })
        }).collect();
        if !sets.is_empty() { side.push_str(&format!("<h3>Gear sets &amp; brands</h3><div class=\"chips\">{}</div>", sets.join(""))); }
        let weapons: Vec<String> = v_arr(&json, "weapons").iter().filter(|w| !v_str(w, "name").is_empty()).map(|w| {
            format!("<div class=\"line\"><span class=\"slot\">{}</span>{}<small>{}</small></div>", esc(&v_str(w, "slot")), link_name(&app, v_str(w, "name").split('(').next().unwrap_or("").trim()), esc(&v_str(w, "talent_or_notes")))
        }).collect();
        if !weapons.is_empty() { side.push_str(&format!("<h3>Weapons</h3>{}", weapons.join(""))); }
        let wt: Vec<String> = v_arr(&json, "weapon_talents").iter().filter_map(Value::as_str).map(|t| link_name(&app, t)).collect();
        if !wt.is_empty() { side.push_str(&format!("<h3>Weapon talents</h3><div class=\"chips\">{}</div>", wt.join(""))); }
        let gt: Vec<String> = v_arr(&json, "gear_talents").iter().map(|t| format!("{}{}", link_name(&app, &v_str(t, "name")), if v_str(t, "slot").is_empty() { String::new() } else { format!("<em class=\"x\">{}</em>", esc(&v_str(t, "slot"))) })).collect();
        if !gt.is_empty() { side.push_str(&format!("<h3>Gear talents</h3><div class=\"chips\">{}</div>", gt.join(""))); }
        let sk: Vec<String> = v_arr(&json, "skills").iter().filter(|s| !v_str(s, "name").is_empty()).map(|s| format!("<span class=\"chip\">{} <em class=\"x\">{}</em></span>", esc(&v_str(s, "name")), esc(&v_str(s, "variant")))).collect();
        if !sk.is_empty() { side.push_str(&format!("<h3>Skills</h3><div class=\"chips\">{}</div>", sk.join(""))); }
        if let Some(st) = json.get("stats").and_then(Value::as_object) {
            let cards: Vec<String> = [("weapon_damage", "Weapon dmg"), ("crit_hit_chance", "CHC"), ("crit_hit_damage", "CHD"), ("headshot_damage", "HSD"), ("armor", "Armor"), ("skill_tier", "Skill tier")]
                .iter().filter_map(|(k, l)| st.get(*k).and_then(Value::as_str).filter(|v| !v.is_empty()).map(|v| format!("<div class=\"statcard\"><b>{}</b><small>{l}</small></div>", esc(v)))).collect();
            if !cards.is_empty() { side.push_str(&format!("<h3>Stats</h3><div class=\"stats\">{}</div>", cards.join(""))); }
        }
        let pieces = v_arr(&json, "gear_pieces");
        if !pieces.is_empty() {
            let mut t = String::from("<h3>Gear pieces</h3><div class=\"wrap short\"><table><tbody>");
            for p in pieces {
                let attrs: Vec<String> = p.get("attributes").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(|x| {
                    let l = x.to_lowercase();
                    let c = if l.contains("armor") || l.contains("health") || l.contains("resist") { DEFENSE } else if l.contains("skill") || l.contains("repair") || l.contains("status") { SKILL } else { OFFENSE };
                    format!("<span class=\"attr\" style=\"--tone:{c}\">{}</span>", esc(x))
                }).collect()).unwrap_or_default();
                let name = v_str(p, "name_or_brand");
                t.push_str(&format!("<tr><td class=\"key\">{}</td><td>{}</td><td>{}</td></tr>", esc(&v_str(p, "slot")), if name.is_empty() { String::new() } else { link_name(&app, &name) }, attrs.join("")));
            }
            t.push_str("</tbody></table></div>");
            side.push_str(&t);
        }
        let notes = v_str(&json, "notes");
        if !notes.is_empty() { side.push_str(&format!("<p class=\"fine\">Screenshot notes: {}</p>", esc(&notes))); }
        side.push_str("<p class=\"fine\">Item details above were transcribed from the screenshot by an AI vision pass. Names or numbers can be wrong or missing; the image is the source of truth.</p>");
    }
    let nav = format!("<div class=\"pn\">{}{}</div>",
        prev.map(|p| format!("<a href=\"/b/{p}\">← Previous</a>")).unwrap_or_default(),
        next.map(|n| format!("<a href=\"/b/{n}\">Next →</a>")).unwrap_or_default());
    let body = format!("<div class=\"crumb\"><a href=\"/\">Home</a> / <a href=\"/builds\">Builds</a> / {}</div><h1>{}</h1><div class=\"badges\">{tags}</div>{nav}<div class=\"bsplit\"><div class=\"bimg\"><img src=\"/img/{}\" alt=\"{}\" class=\"zoomable\"><small>Click the image to enlarge</small></div><div class=\"bside\">{side}</div></div>",
        esc(&code), esc(&title), urlenc(&file), attr(&title));
    Ok(layout(&title, "/builds", "", &body))
}

async fn image(State(app): St, Path(file): Path<String>) -> Response {
    if file.contains('/') || file.contains('\\') || file.contains("..") || !file.to_lowercase().ends_with(".jpg") {
        return StatusCode::BAD_REQUEST.into_response();
    }
    match std::fs::read(app.builds_dir.join(&file)) {
        Ok(bytes) => ([(header::CONTENT_TYPE, "image/jpeg"), (header::CACHE_CONTROL, "max-age=86400")], bytes).into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

// ---------------------------------------------------------------- guide pages

async fn guide(State(app): St) -> Result<Html<String>, (StatusCode, String)> {
    let conn = app.db.lock().unwrap();
    let intro: String = conn.query_row("SELECT body FROM articles WHERE slug='builds-overview'", [], |r| r.get(0)).unwrap_or_default();
    let mut st = conn.prepare("SELECT g.category, g.description, g.title, g.link, g.build_id, b.file, b.code FROM guide_entries g LEFT JOIN builds b ON b.id=g.build_id ORDER BY g.id").map_err(err500)?;
    let rows: Vec<(String, String, String, String, Option<i64>, Option<String>, Option<String>)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?))).map_err(err500)?.flatten().collect();
    let mut h = String::from("<h1>Recommended Builds</h1><p class=\"intro\">iKia's curated list, grouped by playstyle. Entries with a screenshot open the full build here; the rest link to the original drawing.</p>");
    if !intro.is_empty() { h.push_str(&format!("<div class=\"note\">{}</div>", esc(&intro))); }
    let mut cat = String::new();
    let mut open = false;
    for (c, d, title, link, bid, file, code) in rows {
        if c != cat {
            if open { h.push_str("</div></section>"); }
            h.push_str(&format!("<section class=\"cat\"><h2>{}</h2><p class=\"intro\">{}</p><div class=\"gallery\">", esc(&c), esc(&d)));
            cat = c; open = true;
        }
        match (bid, file, code) {
            (Some(id), Some(f), Some(cd)) => h.push_str(&build_card(id, &title, &f, &cd, "", "")),
            _ => h.push_str(&format!("<a class=\"bcard nopic\" href=\"{}\" target=\"_blank\" rel=\"noopener\"><div class=\"thumb\"><span>↗</span></div><div class=\"bt\"><b>{}</b><small>original drawing</small></div></a>", attr(&link), esc(&title))),
        }
    }
    if open { h.push_str("</div></section>"); }
    Ok(layout("Recommended Builds", "/guide", "", &h))
}

async fn rec_weapons(State(app): St) -> Result<Html<String>, (StatusCode, String)> {
    let conn = app.db.lock().unwrap();
    let advice: String = conn.query_row("SELECT body FROM articles WHERE slug='weapons-advice'", [], |r| r.get(0)).unwrap_or_default();
    let mut classes: Vec<String> = Vec::new();
    {
        let mut st = conn.prepare("SELECT DISTINCT class FROM rec_weapons ORDER BY id").map_err(err500)?;
        classes.extend(st.query_map([], |r| r.get::<_, String>(0)).map_err(err500)?.flatten());
    }
    let mut h = String::from("<h1>Recommended Weapons</h1><p class=\"intro\">Per class, best first (not a strict ranking). Rating colours: <span class=\"r great\">great</span> <span class=\"r good\">above average</span> <span class=\"r avg\">average</span> <span class=\"r bad\">below average</span> <span class=\"r note\">note</span></p>");
    if !advice.is_empty() { h.push_str(&format!("<details class=\"note\"><summary>Author's advice on third stats, crit balance and more</summary><p>{}</p></details>", esc(&advice))); }
    h.push_str("<div id=\"classchips\" class=\"chips big\">");
    for c in &classes { h.push_str(&format!("<button class=\"chip btnchip\" data-class=\"{}\" style=\"--tone:{}\">{}</button>", attr(c), weapon_class_tone(c), esc(c))); }
    h.push_str("</div>");
    for c in &classes {
        let tone = weapon_class_tone(c);
        h.push_str(&format!("<section class=\"rclass\" data-class=\"{}\" style=\"--tone:{tone}\"><h2>{}</h2>", attr(c), esc(c)));
        let mut st = conn.prepare("SELECT name, description FROM rec_talents WHERE class=?1 ORDER BY id").map_err(err500)?;
        let talents: Vec<(String, String)> = st.query_map(params![c], |r| Ok((r.get(0)?, r.get(1)?))).map_err(err500)?.flatten().collect();
        if !talents.is_empty() {
            h.push_str("<div class=\"perks\">");
            for (n, d) in talents { h.push_str(&format!("<div class=\"perk\"><b>{}</b><p>{}</p></div>", link_name(&app, &n), esc(&d))); }
            h.push_str("</div>");
        }
        let mut st = conn.prepare("SELECT name, lines FROM rec_weapons WHERE class=?1 ORDER BY pos").map_err(err500)?;
        let ws: Vec<(String, String)> = st.query_map(params![c], |r| Ok((r.get(0)?, r.get(1)?))).map_err(err500)?.flatten().collect();
        h.push_str("<div class=\"wcards\">");
        for (name, lines) in ws {
            let arr: Vec<Value> = serde_json::from_str(&lines).unwrap_or_default();
            let hh = name.contains("[HH]");
            let clean = name.replace("[HH]", "").trim().to_string();
            h.push_str(&format!("<div class=\"wcard\"><h4>{}{}</h4>", link_name_plain(&app, &clean), if hh { " <em class=\"x\">Headhunter</em>" } else { "" }));
            for l in arr { h.push_str(&format!("<div class=\"r {}\">{}</div>", v_str(&l, "r"), esc(&v_str(&l, "t")))); }
            h.push_str("</div>");
        }
        h.push_str("</div></section>");
    }
    Ok(layout("Recommended Weapons", "/rec-weapons", "", &h))
}

fn link_name_plain(app: &App, name: &str) -> String {
    let n = norm(name);
    let found = app.index.get(&n).or_else(|| name.split(['/', '(']).map(|p| norm(p)).find_map(|p| app.index.get(&p)));
    match found {
        Some((key, id)) if n.len() >= 3 => format!("<a href=\"/i/{key}/{id}\">{}</a>", esc(name)),
        _ => esc(name),
    }
}

// ---------------------------------------------------------------- game status

async fn game(State(app): St) -> Result<Html<String>, (StatusCode, String)> {
    let conn = app.db.lock().unwrap();
    let mut h = String::from("<h1>Game Status</h1><p class=\"intro\">Gathered from public web sources. Treat as a snapshot: items marked unconfirmed could not be verified.</p>");
    let rows = [("Season", "current_year_season"), ("Name", "current_season_name"), ("Title update", "current_title_update"), ("Level cap", "current_level_cap"), ("World tier cap", "current_world_tier_cap"), ("Gear score cap", "current_gear_score_cap")];
    h.push_str("<div class=\"fields\">");
    for (l, k) in rows { let v = meta(&conn, k); if !v.is_empty() { h.push_str(&format!("<div class=\"field wide\"><label>{l}</label><div>{}</div></div>", esc(&v))); } }
    let s = meta(&conn, "current_summary");
    if !s.is_empty() { h.push_str(&format!("<div class=\"field wide\"><label>What's in it</label><div>{}</div></div>", esc(&s))); }
    h.push_str("</div>");
    let mut st = conn.prepare("SELECT label, name, released, highlights, source_url FROM seasons ORDER BY id").map_err(err500)?;
    let seasons: Vec<Vec<String>> = st.query_map([], |r| (0..5).map(|i| r.get::<_, Option<String>>(i).map(|v| v.unwrap_or_default())).collect()).map_err(err500)?.flatten().collect();
    if !seasons.is_empty() {
        h.push_str("<h2>Seasons</h2><div class=\"wrap short\"><table><thead><tr><th>Season</th><th>Name</th><th>Released</th><th>Highlights</th><th></th></tr></thead><tbody>");
        for r in seasons { h.push_str(&format!("<tr style=\"--tone:{EXOTIC}\"><td class=\"key\">{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>", esc(&r[0]), esc(&r[1]), esc(&r[2]), esc(&r[3]), if r[4].is_empty() { String::new() } else { format!("<a href=\"{}\" target=\"_blank\" rel=\"noopener\">source ↗</a>", attr(&r[4])) })); }
        h.push_str("</tbody></table></div>");
    }
    let mut st = conn.prepare("SELECT name, kind, description, what_drops, source_url FROM activities ORDER BY id").map_err(err500)?;
    let acts: Vec<Vec<String>> = st.query_map([], |r| (0..5).map(|i| r.get::<_, Option<String>>(i).map(|v| v.unwrap_or_default())).collect()).map_err(err500)?.flatten().collect();
    if !acts.is_empty() {
        h.push_str("<h2>Activities &amp; where items come from</h2><div class=\"wrap short\"><table><thead><tr><th>Activity</th><th>Kind</th><th>Description</th><th>What drops</th><th></th></tr></thead><tbody>");
        for r in acts { h.push_str(&format!("<tr style=\"--tone:{SKILL}\"><td class=\"key\">{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>", esc(&r[0]), esc(&r[1]), esc(&r[2]), esc(&r[3]), if r[4].is_empty() { String::new() } else { format!("<a href=\"{}\" target=\"_blank\" rel=\"noopener\">source ↗</a>", attr(&r[4])) })); }
        h.push_str("</tbody></table></div>");
    }
    Ok(layout("Game Status", "/game", "", &h))
}
