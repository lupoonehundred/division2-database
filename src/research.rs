//! Merges the JSON files in research/ (web research + build screenshot
//! transcriptions) into the database. Web values only ever FILL blank fields or
//! ADD missing items; they never overwrite what the spreadsheet says.

use anyhow::Result;
use rusqlite::{params, Connection};
use serde_json::Value;
use std::collections::HashSet;
use std::path::Path;

fn load(dir: &Path, name: &str) -> Option<Value> {
    let text = std::fs::read_to_string(dir.join(name)).ok()?;
    serde_json::from_str(&text).ok()
}

fn s(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or("").trim().to_string()
}

fn arr<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}

fn norm(x: &str) -> String {
    x.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

fn names(conn: &Connection, table: &str, col: &str) -> Result<HashSet<String>> {
    let mut st = conn.prepare(&format!("SELECT {col} FROM {table}"))?;
    let rows = st.query_map([], |r| r.get::<_, String>(0))?;
    Ok(rows.filter_map(|r| r.ok()).map(|n| norm(&n)).collect())
}

fn fill_blank(conn: &Connection, table: &str, field: &str, name: &str, value: &str, url: &str) -> Result<usize> {
    const TABLES: &[&str] = &["named_weapons", "gear_items", "gearsets", "brands", "weapons", "gear_talents", "weapon_talents"];
    const FIELDS: &[&str] = &["source", "released", "talent", "brand", "description", "notes", "pc2", "pc3", "pc4", "cores"];
    if value.is_empty() || !TABLES.contains(&table) || !FIELDS.contains(&field) { return Ok(0); }
    // A bare "LZ" / "DZ" tells you nothing, so a researched source may replace it.
    let vague = if field == "source" { format!("OR {field} IN ('LZ','DZ','LZ and DZ','Special Event Reward')") } else { String::new() };
    let sql = format!(
        "UPDATE {table} SET {field}=?1, source_url=CASE WHEN source_url='' THEN ?2 ELSE source_url END \
         WHERE lower(name)=lower(?3) AND ({field} IS NULL OR {field}='' {vague})");
    Ok(conn.execute(&sql, params![value, url, name]).unwrap_or(0))
}

/// Screenshots sometimes show every spec name as an overlay; only trust a single clear match.
fn clean_spec(raw: &str) -> String {
    let l = raw.to_lowercase();
    let hits: Vec<&str> = ["Sharpshooter", "Survivalist", "Technician", "Gunner", "Demolitionist", "Firewall"]
        .into_iter().filter(|n| l.contains(&n.to_lowercase())).collect();
    if hits.len() == 1 { hits[0].to_string() } else { String::new() }
}

pub fn apply(conn: &Connection, dir: &Path) -> Result<()> {
    if !dir.is_dir() { return Ok(()); }
    let (mut added, mut filled) = (0usize, 0usize);

    // ---- weapons.json
    if let Some(w) = load(dir, "weapons.json") {
        let have = names(conn, "named_weapons", "name")?;
        for n in arr(&w, "new_named_weapons") {
            if have.contains(&norm(&s(n, "name"))) { continue; }
            conn.execute(
                "INSERT INTO named_weapons (weapon_type,variant,name,talent,exotic_mods,minor,released,source,notes,status,origin,source_url,rarity) \
                 VALUES (?1,?2,?3,?4,?5,'',?6,?7,?8,'','web',?9,?10)",
                params![s(n, "weapon_type"), s(n, "variant"), s(n, "name"), s(n, "talent"), s(n, "exotic_mods"),
                        s(n, "released"), s(n, "source"), s(n, "notes"), s(n, "source_url"),
                        if s(n, "kind") == "exotic" { "exotic" } else { "named" }])?;
            added += 1;
        }
        for f in arr(&w, "fixes") {
            for field in ["source", "talent", "released"] {
                filled += fill_blank(conn, "named_weapons", field, &s(f, "name"), &s(f, field), &s(f, "source_url"))?;
            }
        }
        let have = names(conn, "weapon_talents", "name")?;
        for t in arr(&w, "new_weapon_talents") {
            if have.contains(&norm(&s(t, "name"))) { continue; }
            let scope = if s(t, "scope").is_empty() { "UNSPECIFIED".to_string() } else { s(t, "scope") };
            conn.execute(
                "INSERT INTO weapon_talents (scope,name,perfect_name,description,mult_group,origin,source_url) VALUES (?1,?2,?3,?4,?5,'web',?6)",
                params![scope, s(t, "name"), s(t, "perfect_name"), s(t, "description"), s(t, "mult_group"), s(t, "source_url")])?;
            added += 1;
        }
    }

    // ---- gear.json
    if let Some(x) = load(dir, "gear.json") {
        let have = names(conn, "gearsets", "name")?;
        for n in arr(&x, "new_gearsets") {
            if have.contains(&norm(&s(n, "name"))) { continue; }
            conn.execute(
                "INSERT INTO gearsets (name,cores,pc2,pc3,pc4,chest_talent,backpack_talent,multiplier,source,released,origin,source_url) \
                 VALUES (?1,?2,?3,?4,?5,?6,?7,'',?8,?9,'web',?10)",
                params![s(n, "name"), s(n, "cores"), s(n, "pc2"), s(n, "pc3"), s(n, "pc4"), s(n, "chest_talent"),
                        s(n, "backpack_talent"), s(n, "source"), s(n, "released"), s(n, "source_url")])?;
            added += 1;
        }
        let have = names(conn, "brands", "name")?;
        for n in arr(&x, "new_brands") {
            if have.contains(&norm(&s(n, "name"))) { continue; }
            conn.execute(
                "INSERT INTO brands (category,name,core,pc1,pc2,pc3,released,pvp_pc1,pvp_pc2,pvp_pc3,origin,source_url) \
                 VALUES (?1,?2,?3,?4,?5,?6,?7,'','','','web',?8)",
                params![s(n, "category"), s(n, "name"), s(n, "core"), s(n, "pc1"), s(n, "pc2"), s(n, "pc3"),
                        s(n, "released"), s(n, "source_url")])?;
            added += 1;
        }
        let have = names(conn, "gear_items", "name")?;
        for n in arr(&x, "new_gear_items") {
            if have.contains(&norm(&s(n, "name"))) { continue; }
            conn.execute(
                "INSERT INTO gear_items (slot,brand,name,talent,description,core,minor1,minor2,minor3,released,source,notes,origin,source_url,rarity) \
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,'web',?13,?14)",
                params![s(n, "slot"), s(n, "brand"), s(n, "name"), s(n, "talent"), s(n, "description"), s(n, "core"),
                        s(n, "minor1"), s(n, "minor2"), s(n, "minor3"), s(n, "released"), s(n, "source"), s(n, "notes"),
                        s(n, "source_url"), if s(n, "kind") == "exotic" { "exotic" } else { "named" }])?;
            added += 1;
        }
        let have = names(conn, "gear_talents", "name")?;
        for n in arr(&x, "new_gear_talents") {
            if have.contains(&norm(&s(n, "name"))) { continue; }
            conn.execute(
                "INSERT INTO gear_talents (kind,category,name,perfect_name,description,mult_group,pvp_modifier,pvp_description,origin,source_url) \
                 VALUES (?1,?2,?3,?4,?5,?6,'','','web',?7)",
                params![s(n, "kind"), s(n, "category"), s(n, "name"), s(n, "perfect_name"), s(n, "description"),
                        s(n, "mult_group"), s(n, "source_url")])?;
            added += 1;
        }
        for f in arr(&x, "fixes") {
            filled += fill_blank(conn, &s(f, "table"), &s(f, "field"), &s(f, "name"), &s(f, "value"), &s(f, "source_url"))?;
        }
    }

    // ---- game.json
    if let Some(g) = load(dir, "game.json") {
        for sp in arr(&g, "specializations") {
            conn.execute(
                "UPDATE specializations SET released=?2, summary=?3, source_url=?4, \
                 signature_weapon=CASE WHEN signature_weapon IS NULL OR signature_weapon='' THEN ?5 ELSE signature_weapon END, \
                 grenade=CASE WHEN grenade IS NULL OR grenade='' THEN ?6 ELSE grenade END WHERE lower(name)=lower(?1)",
                params![s(sp, "name"), s(sp, "released"), s(sp, "summary"), s(sp, "source_url"),
                        s(sp, "signature_weapon"), s(sp, "grenade")])?;
        }
        if let Some(cs) = g.get("current_state") {
            for k in ["year_season", "season_name", "title_update", "level_cap", "world_tier_cap", "gear_score_cap", "summary", "source_url"] {
                conn.execute("INSERT OR REPLACE INTO meta (key,value) VALUES (?1,?2)", params![format!("current_{k}"), s(cs, k)])?;
            }
        }
        for n in arr(&g, "seasons") {
            conn.execute("INSERT INTO seasons (label,name,released,highlights,source_url) VALUES (?1,?2,?3,?4,?5)",
                params![s(n, "label"), s(n, "name"), s(n, "released"), s(n, "highlights"), s(n, "source_url")])?;
        }
        for n in arr(&g, "activities") {
            conn.execute("INSERT INTO activities (name,kind,description,what_drops,source_url) VALUES (?1,?2,?3,?4,?5)",
                params![s(n, "name"), s(n, "kind"), s(n, "description"), s(n, "what_drops"), s(n, "source_url")])?;
        }
        for n in arr(&g, "new_skills") {
            conn.execute("INSERT INTO skills (skill,variant,stat,t0,t1,t2,t3,t4,t5,t6,overcharge_stats,overcharge_effects,expertise) \
                          VALUES (?1,?2,'Description (web)',?3,'','','','','','','','','')",
                params![s(n, "skill"), s(n, "variant"), s(n, "description")])?;
            added += 1;
        }
    }

    // ---- builds_*.json (vision transcriptions of the screenshots)
    let mut build_rows = 0;
    for suffix in ["a", "b", "c", "d", "e", "f"] {
        let Some(Value::Array(list)) = load(dir, &format!("builds_{suffix}.json")) else { continue };
        for b in &list {
            let file = s(b, "file");
            let id: Option<i64> = conn.query_row("SELECT id FROM builds WHERE file=?1", params![file], |r| r.get(0)).ok();
            let Some(id) = id else { continue };
            let spec = clean_spec(&s(b, "specialization"));
            conn.execute("UPDATE builds SET data=?1, specialization=?2 WHERE id=?3",
                params![serde_json::to_string(b)?, spec, id])?;
            build_rows += 1;
            let mut refs: Vec<(&str, String)> = Vec::new();
            let clean = |x: &str| x.split('(').next().unwrap_or("").trim().to_string();
            if !spec.is_empty() { refs.push(("specialization", spec.clone())); }
            for x in arr(b, "gear_sets_brands") { refs.push(("gearset", clean(&s(x, "name")))); }
            for x in arr(b, "weapons") { refs.push(("weapon", clean(&s(x, "name")))); }
            for x in arr(b, "weapon_talents") { refs.push(("talent", clean(x.as_str().unwrap_or("")))); }
            for x in arr(b, "gear_talents") { refs.push(("talent", clean(&s(x, "name")))); }
            for x in arr(b, "skills") { refs.push(("skill", clean(&s(x, "name")))); }
            for x in arr(b, "gear_pieces") { refs.push(("gear", clean(&s(x, "name_or_brand")))); }
            let mut seen = HashSet::new();
            for (kind, name) in refs {
                if name.len() < 3 || !seen.insert((kind, norm(&name))) { continue; }
                conn.execute("INSERT INTO build_refs (build_id,kind,name) VALUES (?1,?2,?3)", params![id, kind, name])?;
            }
        }
    }
    println!("research:       +{added} items added, {filled} blank fields filled, {build_rows} builds enriched");
    Ok(())
}
