//! Importers for the second wave of data: specializations, attributes, the
//! Builds folder (screenshots + iKia's recommendation docs).

use crate::docx;
use crate::import::{g, insert, is_blank, one_line, Grid};
use anyhow::Result;
use rusqlite::Connection;
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::path::Path;

pub const SCHEMA: &str = "
DROP TABLE IF EXISTS specializations; DROP TABLE IF EXISTS spec_perks;
DROP TABLE IF EXISTS attributes;      DROP TABLE IF EXISTS status_immunities;
DROP TABLE IF EXISTS builds;          DROP TABLE IF EXISTS guide_entries;
DROP TABLE IF EXISTS rec_weapons;     DROP TABLE IF EXISTS rec_talents;
DROP TABLE IF EXISTS articles;        DROP TABLE IF EXISTS build_refs;
DROP TABLE IF EXISTS meta;            DROP TABLE IF EXISTS seasons;
DROP TABLE IF EXISTS activities;

CREATE TABLE specializations (id INTEGER PRIMARY KEY, name TEXT, kind TEXT, released TEXT,
  signature_weapon TEXT, grenade TEXT, summary TEXT, source_url TEXT);
CREATE TABLE spec_perks (id INTEGER PRIMARY KEY, spec TEXT, kind TEXT, name TEXT, description TEXT);
CREATE TABLE attributes (id INTEGER PRIMARY KEY, grp TEXT, subgroup TEXT, name TEXT, max TEXT,
  proto_max TEXT, keener TEXT, note TEXT, tone TEXT);
CREATE TABLE status_immunities (id INTEGER PRIMARY KEY, status TEXT, pct_required TEXT);
CREATE TABLE builds (id INTEGER PRIMARY KEY, code TEXT, char_slot TEXT, file TEXT, title TEXT,
  gearset_code TEXT, gearset TEXT, variant TEXT, category TEXT, description TEXT,
  specialization TEXT, data TEXT);
CREATE TABLE guide_entries (id INTEGER PRIMARY KEY, category TEXT, description TEXT, title TEXT,
  link TEXT, build_id INTEGER);
CREATE TABLE rec_weapons (id INTEGER PRIMARY KEY, class TEXT, pos INTEGER, name TEXT, lines TEXT);
CREATE TABLE rec_talents (id INTEGER PRIMARY KEY, class TEXT, name TEXT, description TEXT);
CREATE TABLE articles (id INTEGER PRIMARY KEY, slug TEXT, title TEXT, body TEXT);
CREATE TABLE build_refs (id INTEGER PRIMARY KEY, build_id INTEGER, kind TEXT, name TEXT);
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT);
CREATE TABLE seasons (id INTEGER PRIMARY KEY, label TEXT, name TEXT, released TEXT,
  highlights TEXT, source_url TEXT);
CREATE TABLE activities (id INTEGER PRIMARY KEY, name TEXT, kind TEXT, description TEXT,
  what_drops TEXT, source_url TEXT);
";

// ---------------------------------------------------------------- specializations

pub fn specializations(conn: &Connection, grid: &Grid) -> Result<(usize, usize)> {
    // Header rows hold two spec names side by side (cols 6 and 10).
    let headers: Vec<usize> = (0..grid.len())
        .filter(|&i| !g(&grid[i], 6).is_empty() && !g(&grid[i], 10).is_empty() && g(&grid[i], 7).is_empty()
            && g(&grid[i], 4).is_empty() && g(&grid[i], 8).is_empty())
        .collect();
    let (mut specs, mut perks) = (0, 0);
    let add_spec = |name: &str, kind: &str| -> Result<()> {
        insert(conn, "specializations", &["name", "kind", "released", "signature_weapon", "grenade", "summary", "source_url"],
            vec![name.into(), kind.into(), "".into(), "".into(), "".into(), "".into(), "".into()])
    };
    add_spec("Universal", "universal")?;
    specs += 1;

    // Universal perks: first block, columns 0 (label) / 2 (name) / 3 (description).
    if let Some(&first) = headers.first() {
        let end = headers.get(1).copied().unwrap_or(grid.len());
        let mut label = String::new();
        for row in &grid[first + 1..end] {
            if !g(row, 0).is_empty() { label = one_line(&g(row, 0)); }
            let name = one_line(&g(row, 2));
            if name.is_empty() { continue; }
            insert(conn, "spec_perks", &["spec", "kind", "name", "description"],
                vec!["Universal".into(), label.clone(), name, g(row, 3)])?;
            perks += 1;
        }
    }
    for (bi, &h) in headers.iter().enumerate() {
        let end = headers.get(bi + 1).copied().unwrap_or(grid.len());
        for (name_col, label_col) in [(6usize, 4usize), (10, 8)] {
            let spec = one_line(&g(&grid[h], name_col));
            add_spec(&spec, "specialization")?;
            specs += 1;
            let mut label = String::new();
            for row in &grid[h + 1..end] {
                if !g(row, label_col).is_empty() { label = one_line(&g(row, label_col)); }
                let name = one_line(&g(row, name_col));
                if name.is_empty() { continue; }
                insert(conn, "spec_perks", &["spec", "kind", "name", "description"],
                    vec![spec.clone(), label.clone(), name, g(row, name_col + 1)])?;
                perks += 1;
            }
            // Derive the headline fields from the perks.
            for (kind, col) in [("Specialization Weapon", "signature_weapon"), ("Grenade", "grenade")] {
                conn.execute(
                    &format!("UPDATE specializations SET {col} = (SELECT group_concat(name, ', ') FROM spec_perks WHERE spec=?1 AND kind=?2) WHERE name=?1"),
                    rusqlite::params![spec, kind])?;
            }
        }
    }
    Ok((specs, perks))
}

// ---------------------------------------------------------------- attributes

fn attribute_tone(group: &str, sub: &str, name: &str) -> &'static str {
    let (s, n) = (sub.to_lowercase(), name.to_lowercase());
    for (needle, tone) in [("offensive", "offense"), ("defensive", "defense"), ("skill", "skill"), ("utility", "utility")] {
        if s.contains(needle) && !s.contains("core") { return tone; }
    }
    if n.contains("incoming") { return "defense"; }
    if n.contains("skill") || n.contains("repair") || n.contains("status effect") { return "skill"; }
    if ["damage", "crit", "headshot", "rate of fire", "handling"].iter().any(|k| n.contains(k)) { return "offense"; }
    if ["armor", "armour", "health", "resist", "hazard", "protection", "regen", "elite"].iter().any(|k| n.contains(k)) {
        return "defense";
    }
    if group.starts_with("Weapon") { "utility" } else { "utility" }
}

pub fn attributes(conn: &Connection, grid: &Grid) -> Result<(usize, usize)> {
    let (mut grp, mut sub, mut n, mut imm) = (String::new(), String::new(), 0, 0);
    for row in grid.iter().skip(1) {
        if !g(row, 0).is_empty() { grp = one_line(&g(row, 0)); }
        if !g(row, 1).is_empty() { sub = one_line(&g(row, 1)); }
        let status = one_line(&g(row, 7));
        if !status.is_empty() && !g(row, 8).is_empty() {
            insert(conn, "status_immunities", &["status", "pct_required"], vec![status, g(row, 8)])?;
            imm += 1;
        }
        let expertise = grp == "EXPERTISE";
        let name = if expertise { one_line(&g(row, 1)) } else { one_line(&g(row, 2)) };
        if name.is_empty() || name.starts_with("Note:") { continue; }
        if grp.starts_with("Note") { continue; }
        let note = if expertise { g(row, 2) } else { g(row, 6) };
        let tone = if expertise { "utility" } else { attribute_tone(&grp, &sub, &name) };
        insert(conn, "attributes", &["grp", "subgroup", "name", "max", "proto_max", "keener", "note", "tone"],
            vec![grp.clone(), sub.clone(), name, g(row, 4), g(row, 5), g(row, 3), note, tone.into()])?;
        n += 1;
    }
    Ok((n, imm))
}

// ---------------------------------------------------------------- builds

const GEARSETS: &[(&str, &str)] = &[
    ("SB", "Striker's Battlegear"), ("TS", "Tipping Scales"), ("COCO", "Concentrated Company"),
    ("ND", "Negotiator's Dilemma"), ("OD", "Ongoing Directive"), ("HF", "Hunter's Fury"),
    ("UI", "Umbra Initiative"), ("HB", "Heartbreaker"), ("CS", "Core Strength"), ("HS", "Hotshot"),
    ("AE", "Aces & Eights"), ("EP", "Eclipse Protocol"), ("FI", "Future Initiative"),
    ("MA", "Measured Assembly"), ("HW", "Hard Wired"), ("TP", "True Patriot"), ("RF", "Refactor"),
    ("BP", "Breaking Point"), ("EE", "Ember Engine"), ("FG", "Field General"), ("HE", "High-End (no set)"),
];

const ABBR: &[(&str, &str)] = &[
    ("obli", "Obliterate"), ("overd", "Overdogs"), ("tink", "Tinkerer"), ("coy", "Coyote's"),
    ("vigi", "Vigilance"), ("btsu", "BTSU"), ("pglass", "Perfect Glass Cannon"), ("p.glass", "Perfect Glass Cannon"),
    ("pesti", "Pestilence"), ("explo", "Explosive"), ("tur", "Turret"), ("dro", "Drone"), ("surv", "Survivalist"),
    ("inti", "Intimidate"), ("adren", "Adrenaline"), ("pfe", "Protection from Elites"),
];

fn gearset_name(code: &str) -> Option<&'static str> {
    GEARSETS.iter().find(|(c, _)| c.eq_ignore_ascii_case(code)).map(|(_, n)| *n)
}

fn tokens(s: &str) -> Vec<String> {
    let mut s = s.to_lowercase().replace(['’', '\''], "");
    for (long, short) in [
        ("strikers battlegear", "sb"), ("tipping scales", "ts"), ("concentrated company", "coco"),
        ("negotiators dilemma", "nd"), ("ongoing directive", "od"), ("hunters fury", "hf"),
        ("umbra initiative", "ui"), ("core strength", "cs"), ("aces & eights", "ae"), ("aces eights", "ae"),
        ("eclipse protocol", "ep"), ("future initiative", "fi"), ("measured assembly", "ma"),
        ("hard wired", "hw"), ("true patriot", "tp"), ("breaking point", "bp"), ("ember engine", "ee"),
        ("highend", "he"), ("high end", "he"), ("heartbreaker", "hb"), ("hotshot", "hs"), ("refactor", "rf"),
    ] { s = s.replace(long, short); }
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(|t| match t {
            "overdogs" => "overd", "tinkerer" => "tink", "coyotes" | "coyote" => "coy",
            "vigilance" => "vigi", "obliterate" => "obli", "shotty" => "shotgun", "intimidate" => "inti",
            "adrenaline" => "adren", other => other,
        }.to_string())
        .collect()
}

fn pretty_title(rest: &str) -> String {
    let words: Vec<String> = rest
        .split(' ')
        .filter(|w| !w.is_empty())
        .map(|w| {
            w.split('_')
                .map(|p| {
                    let key = p.to_lowercase();
                    ABBR.iter().find(|(a, _)| *a == key).map(|(_, f)| f.to_string()).unwrap_or_else(|| p.to_string())
                })
                .collect::<Vec<_>>()
                .join(" / ")
        })
        .collect();
    words.join(" ")
}

pub fn builds(conn: &Connection, dir: &Path) -> Result<usize> {
    let mut files: Vec<String> = std::fs::read_dir(dir)?
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.to_lowercase().ends_with(".jpg") && !n.starts_with("1.00"))
        .collect();
    files.sort();
    for f in &files {
        let stem = f.trim_end_matches(".jpg").trim_end_matches(".JPG");
        let (code, rest) = stem.split_once(' ').unwrap_or((stem, ""));
        let char_slot = match code.chars().next() {
            Some(c) if c.is_ascii_digit() => format!("Char {c}"),
            _ => "Specials".to_string(),
        };
        let variant = code.rsplit_once('-').map(|(_, v)| v.to_string()).unwrap_or_default();
        let first = rest.split(' ').next().unwrap_or("");
        let (gs_code, gs_name, body) = match gearset_name(first) {
            Some(name) => (first.to_uppercase(), name, rest[first.len()..].trim()),
            None => (String::new(), "", rest),
        };
        let title = if gs_name.is_empty() { pretty_title(rest) } else { format!("{gs_name} · {}", pretty_title(body)) };
        insert(conn, "builds", &["code", "char_slot", "file", "title", "gearset_code", "gearset", "variant", "category", "description", "specialization", "data"],
            vec![code.into(), char_slot, f.clone(), title, gs_code, gs_name.into(), variant, "".into(), "".into(), "".into(), "".into()])?;
    }
    Ok(files.len())
}

// ---------------------------------------------------------------- recommendation docs

fn is_url(s: &str) -> bool { s.starts_with("http://") || s.starts_with("https://") }

/// Curated labels for the guide's playstyle sections (the doc only has prose).
fn friendly_category(desc: &str) -> Option<&'static str> {
    let d = desc.to_lowercase();
    const MAP: &[(&str, &str)] = &[
        ("obliterate/glass chest strikers", "Striker's Battlegear · general play"),
        ("strikers chest variants", "Striker's Battlegear · chest variants (150+ stacks)"),
        ("ts stacks by firing", "Tipping Scales"), ("coco stacks", "Concentrated Company"),
        ("nd marks multiple", "Negotiator's Dilemma"), ("od buff itself", "Ongoing Directive"),
        ("hf marks enemies", "Hunter's Fury"), ("ui stacking", "Umbra Initiative"),
        ("techtanks are good bruisers", "TechTanks"), ("pistol/tempest techtanks", "Tempest TechTanks"),
        ("headhunter techtanks", "Headhunter TechTanks"), ("core strength synergises", "Core Strength · Fafnir"),
        ("sniper builds", "Snipers (Iron Will)"), ("pistol and shotgun based headhunter", "Headhunter pistol & shotgun"),
        ("fire status effect", "Fire status"), ("foam status effect", "Foam / crowd control"),
        ("oxidizer build", "Oxidizer"), ("red cored support", "Red-core support"),
        ("turret drone refactor", "Refactor Turret/Drone"), ("turdro hybrid", "Turret/Drone hybrids"),
        ("explosive builds", "Explosives"), ("protection from elite", "Protection from Elites"),
        ("full healers", "Full healers"), ("combat medic", "Combat medics"),
        ("superior purple", "Purple & joke builds"),
    ];
    MAP.iter().find(|(n, _)| d.contains(n)).map(|(_, l)| *l)
}

fn category_label(desc: &str) -> String {
    if let Some(l) = friendly_category(desc) { return l.to_string(); }
    let cut = [" are ", " is ", " stacks", " stack ", " marks ", " buff", ",", ":", " - ", " for "]
        .iter()
        .filter_map(|p| desc.find(p))
        .filter(|&i| i >= 4)
        .min()
        .unwrap_or(desc.len().min(40));
    let s: String = desc[..cut].trim().chars().take(42).collect();
    s.trim_end_matches(['.', ' ']).to_string()
}

pub fn guide(conn: &Connection, path: &Path) -> Result<usize> {
    let doc = docx::read(path)?;
    let p = &doc.paras;
    let (mut cat, mut desc, mut n) = (String::from("Overview"), String::new(), 0);
    let mut intro: Vec<String> = Vec::new();
    let mut i = 0;
    while i < p.len() {
        let t = p[i].trim();
        let next_url = p.get(i + 1).map(|x| is_url(x.trim())).unwrap_or(false);
        if is_url(t) { i += 1; continue; }
        if next_url {
            let title = t.trim_end_matches([':', '.', ' ']).trim().to_string();
            if !title.ends_with("Collection") && !title.starts_with("Recommended") && !title.contains("Collection") && !title.starts_with("Build") {
                insert(conn, "guide_entries", &["category", "description", "title", "link"],
                    vec![cat.clone(), desc.clone(), title, p[i + 1].trim().to_string()])?;
                n += 1;
            }
            i += 2;
        } else if t.ends_with(':') && t.chars().count() < 60 && t.to_lowercase().contains("build") && !t.to_lowercase().contains("collection") {
            // short section headers such as "6-Piece brand based Builds :"
            cat = t.trim_end_matches([':', ' ']).to_string();
            desc = String::new();
            i += 1;
        } else if t.chars().count() > 70 {
            if n == 0 { intro.push(t.to_string()); }
            cat = category_label(t);
            desc = t.to_string();
            i += 1;
        } else {
            i += 1;
        }
    }
    insert(conn, "articles", &["slug", "title", "body"],
        vec!["builds-overview".into(), "Recommended builds — overview".into(), intro.join("\n\n")])?;

    // Match each guide entry to a screenshot (greedy best score).
    let builds: Vec<(i64, Vec<String>, String)> = {
        let mut st = conn.prepare("SELECT id, code || ' ' || title, gearset_code FROM builds")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, tokens(&r.get::<_, String>(1)?), r.get::<_, String>(2)?)))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    let _ = &builds;
    let entries: Vec<(i64, String)> = {
        let mut st = conn.prepare("SELECT id, title FROM guide_entries")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    // Rebuild token sets from the raw file name (abbreviations survive there).
    let files: HashMap<i64, Vec<String>> = {
        let mut st = conn.prepare("SELECT id, file FROM builds")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?.into_iter().map(|(id, f)| (id, tokens(&f))).collect()
    };
    let mut scored: Vec<(f32, i64, i64)> = Vec::new();
    for (eid, title) in &entries {
        let tt: HashSet<String> = tokens(title).into_iter().collect();
        for (bid, ft) in &files {
            let fts: HashSet<&String> = ft.iter().filter(|t| t.chars().any(|c| !c.is_ascii_digit())).collect();
            let hit = tt.iter().filter(|t| fts.contains(t)).count() as f32;
            let extra = fts.iter().filter(|t| !tt.contains(**t) && t.len() > 1).count() as f32;
            if hit >= 2.0 { scored.push((hit - 0.3 * extra, *eid, *bid)); }
        }
    }
    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    let (mut used_e, mut used_b) = (HashSet::new(), HashSet::new());
    for (_, eid, bid) in scored {
        if used_e.contains(&eid) || used_b.contains(&bid) { continue; }
        used_e.insert(eid);
        used_b.insert(bid);
        conn.execute("UPDATE guide_entries SET build_id=?1 WHERE id=?2", rusqlite::params![bid, eid])?;
        conn.execute(
            "UPDATE builds SET category=(SELECT category FROM guide_entries WHERE id=?2), description=(SELECT description FROM guide_entries WHERE id=?2) WHERE id=?1",
            rusqlite::params![bid, eid])?;
    }
    Ok(n)
}

pub fn rec_weapons(conn: &Connection, path: &Path) -> Result<(usize, usize)> {
    let doc = docx::read(path)?;
    let (mut nw, mut nt) = (0, 0);
    if let Some(t) = doc.tables.first() {
        let classes: Vec<String> = t.first().map(|r| {
            r.iter().map(|c| {
                let name = c.first().map(|l| l.text.clone()).unwrap_or_default();
                match name.to_lowercase().as_str() {
                    "marksman rifles" => "Marksman Rifles".to_string(),
                    "sub machine guns" => "Submachine Guns".to_string(),
                    _ => name,
                }
            }).collect()
        }).unwrap_or_default();
        for (ri, row) in t.iter().enumerate().skip(1) {
            for (ci, cell) in row.iter().enumerate() {
                let class = classes.get(ci).cloned().unwrap_or_default();
                let lines: Vec<&docx::Line> = cell.iter().filter(|l| !l.text.is_empty()).collect();
                let Some(first) = lines.first() else { continue };
                if first.text.starts_with("Recommended Talents") {
                    for l in lines.iter().skip(1) {
                        if let Some((name, desc)) = l.text.split_once(" : ").or_else(|| l.text.split_once(':')) {
                            insert(conn, "rec_talents", &["class", "name", "description"],
                                vec![class.clone(), name.trim().into(), desc.trim().into()])?;
                            nt += 1;
                        }
                    }
                } else if classes.get(ci).map(|c| c.to_lowercase().replace(' ', "") == first.text.to_lowercase().replace(' ', "")).unwrap_or(false) {
                    continue; // repeated header row
                } else {
                    let ls: Vec<_> = lines.iter().skip(1).map(|l| json!({
                        "t": l.text.trim_start_matches('-').trim(),
                        "r": l.fill.as_deref().map(docx::rating_for_fill).unwrap_or(""),
                    })).collect();
                    insert(conn, "rec_weapons", &["class", "pos", "name", "lines"],
                        vec![class, ri.to_string(), first.text.clone(), serde_json::to_string(&ls)?])?;
                    nw += 1;
                }
            }
        }
    }
    let body: Vec<String> = doc.paras.iter().filter(|p| !is_url(p) && p.chars().count() > 60).cloned().collect();
    insert(conn, "articles", &["slug", "title", "body"],
        vec!["weapons-advice".into(), "Weapons & talents — advice".into(), body.join("\n\n")])?;
    Ok((nw, nt))
}

#[allow(dead_code)]
fn _unused(r: &[String]) -> bool { is_blank(r, 0, 1) }
