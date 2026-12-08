//! Reads the community gear spreadsheet (xlsx) and loads it into SQLite.
//!
//! Every sheet is turned into a plain grid of trimmed strings first, then each
//! table has a small parser that knows that sheet's quirks (group labels that
//! only appear on the first row, set names that sit below their data, etc.).

use anyhow::{Context, Result};
use calamine::{open_workbook, Data, Reader, Xlsx};
use rusqlite::{params_from_iter, Connection};
use std::path::Path;

pub type Grid = Vec<Vec<String>>;

const SCHEMA: &str = "
DROP TABLE IF EXISTS weapons;
DROP TABLE IF EXISTS named_weapons;
DROP TABLE IF EXISTS weapon_talents;
DROP TABLE IF EXISTS gearsets;
DROP TABLE IF EXISTS brands;
DROP TABLE IF EXISTS gear_items;
DROP TABLE IF EXISTS gear_talents;
DROP TABLE IF EXISTS weapon_mods;
DROP TABLE IF EXISTS skills;

CREATE TABLE weapons (
  id INTEGER PRIMARY KEY, category TEXT, family TEXT, name TEXT,
  rpm TEXT, mag TEXT, modded_mag TEXT, reload TEXT, damage TEXT, dps TEXT,
  sustain_dps TEXT, total_mag TEXT, modded_sustain TEXT, optimal_range TEXT, mod_slots TEXT,
  origin TEXT DEFAULT 'sheet', source_url TEXT DEFAULT '');
CREATE TABLE named_weapons (
  id INTEGER PRIMARY KEY, weapon_type TEXT, variant TEXT, name TEXT, talent TEXT,
  exotic_mods TEXT, minor TEXT, released TEXT, source TEXT, notes TEXT, status TEXT,
  origin TEXT DEFAULT 'sheet', source_url TEXT DEFAULT '', rarity TEXT DEFAULT '');
CREATE TABLE weapon_talents (
  id INTEGER PRIMARY KEY, scope TEXT, name TEXT, perfect_name TEXT, description TEXT, mult_group TEXT,
  origin TEXT DEFAULT 'sheet', source_url TEXT DEFAULT '');
CREATE TABLE gearsets (
  id INTEGER PRIMARY KEY, name TEXT, cores TEXT, pc2 TEXT, pc3 TEXT, pc4 TEXT,
  chest_talent TEXT, backpack_talent TEXT, multiplier TEXT, source TEXT, released TEXT,
  origin TEXT DEFAULT 'sheet', source_url TEXT DEFAULT '');
CREATE TABLE brands (
  id INTEGER PRIMARY KEY, category TEXT, name TEXT, core TEXT, pc1 TEXT, pc2 TEXT, pc3 TEXT,
  released TEXT, pvp_pc1 TEXT, pvp_pc2 TEXT, pvp_pc3 TEXT,
  origin TEXT DEFAULT 'sheet', source_url TEXT DEFAULT '');
CREATE TABLE gear_items (
  id INTEGER PRIMARY KEY, slot TEXT, brand TEXT, name TEXT, talent TEXT, description TEXT,
  core TEXT, minor1 TEXT, minor2 TEXT, minor3 TEXT, released TEXT, source TEXT, notes TEXT,
  origin TEXT DEFAULT 'sheet', source_url TEXT DEFAULT '', rarity TEXT DEFAULT '');
CREATE TABLE gear_talents (
  id INTEGER PRIMARY KEY, kind TEXT, category TEXT, name TEXT, perfect_name TEXT,
  description TEXT, mult_group TEXT, pvp_modifier TEXT, pvp_description TEXT,
  origin TEXT DEFAULT 'sheet', source_url TEXT DEFAULT '');
CREATE TABLE weapon_mods (
  id INTEGER PRIMARY KEY, mod_type TEXT, slot TEXT, name TEXT, bonus TEXT, penalty TEXT, source TEXT);
CREATE TABLE skills (
  id INTEGER PRIMARY KEY, skill TEXT, variant TEXT, stat TEXT,
  t0 TEXT, t1 TEXT, t2 TEXT, t3 TEXT, t4 TEXT, t5 TEXT, t6 TEXT,
  overcharge_stats TEXT, overcharge_effects TEXT, expertise TEXT);
";

fn cell_to_string(c: &Data) -> String {
    match c {
        Data::Empty => String::new(),
        Data::String(s) => s.trim().to_string(),
        Data::Float(f) => {
            if f.fract() == 0.0 && f.abs() < 1e15 {
                format!("{}", *f as i64)
            } else {
                // Trim float noise like 647165.0000001
                let s = format!("{:.4}", f);
                s.trim_end_matches('0').trim_end_matches('.').to_string()
            }
        }
        Data::Int(i) => i.to_string(),
        Data::Bool(b) => b.to_string(),
        Data::Error(_) => String::new(),
        other => other.to_string().trim().to_string(),
    }
}

/// Load a sheet as a grid aligned to absolute column 0 / row 0.
fn load_grid(wb: &mut Xlsx<std::io::BufReader<std::fs::File>>, sheet: &str) -> Result<Grid> {
    let range = wb
        .worksheet_range(sheet)
        .with_context(|| format!("sheet '{sheet}' not found"))?;
    let (r0, c0) = range.start().unwrap_or((0, 0));
    let mut grid: Grid = vec![Vec::new(); r0 as usize];
    for row in range.rows() {
        let mut out = vec![String::new(); c0 as usize];
        out.extend(row.iter().map(cell_to_string));
        grid.push(out);
    }
    Ok(grid)
}

pub fn g(row: &[String], i: usize) -> String {
    row.get(i).cloned().unwrap_or_default()
}

/// A cell is "junk" if it is empty or only placeholder dashes.
fn clean(s: &str) -> String {
    let t = s.trim();
    if t.chars().all(|c| c == '-' || c == '—' || c.is_whitespace()) {
        String::new()
    } else {
        t.to_string()
    }
}

/// Collapse multi-line label cells like "Foundry Bulwark / " into one line.
pub fn one_line(s: &str) -> String {
    s.split('\n')
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn insert(conn: &Connection, table: &str, cols: &[&str], vals: Vec<String>) -> Result<()> {
    let placeholders = vec!["?"; cols.len()].join(",");
    let sql = format!("INSERT INTO {table} ({}) VALUES ({placeholders})", cols.join(","));
    conn.execute(&sql, params_from_iter(vals.iter()))?;
    Ok(())
}

pub fn is_blank(row: &[String], from: usize, to: usize) -> bool {
    (from..to).all(|i| g(row, i).is_empty())
}

pub fn run(xlsx: &Path, db: &Path) -> Result<()> {
    let mut wb: Xlsx<_> = open_workbook(xlsx).with_context(|| format!("opening {}", xlsx.display()))?;
    let conn = Connection::open(db)?;
    conn.execute_batch(SCHEMA)?;
    conn.execute_batch("BEGIN")?;

    let n = weapons(&conn, &load_grid(&mut wb, "Weapons")?)?;
    println!("weapons:        {n}");
    let n = named_weapons(&conn, &load_grid(&mut wb, "Weapons Named + Exotics")?)?;
    println!("named_weapons:  {n}");
    let n = weapon_talents(&conn, &load_grid(&mut wb, "Weapon Talents")?)?;
    println!("weapon_talents: {n}");
    let n = gearsets(&conn, &load_grid(&mut wb, "Gearsets")?)?;
    println!("gearsets:       {n}");
    let n = brands(&conn, &load_grid(&mut wb, "Brandsets")?)?;
    println!("brands:         {n}");
    let n = gear_items(&conn, &load_grid(&mut wb, "Gear Named + Exotics")?)?;
    println!("gear_items:     {n}");
    let n = gear_talents(&conn, &load_grid(&mut wb, "Gear Talents")?)?;
    println!("gear_talents:   {n}");
    let n = weapon_mods(&conn, &load_grid(&mut wb, "Weapon Mods")?)?;
    println!("weapon_mods:    {n}");
    let n = skills(&conn, &load_grid(&mut wb, "Skill List")?)?;
    println!("skills:         {n}");

    // Rarity heuristics for the sheet's mixed named/exotic tables.
    conn.execute_batch(
        "UPDATE named_weapons SET rarity = CASE WHEN exotic_mods <> '' THEN 'exotic' ELSE 'named' END;
         UPDATE gear_items SET rarity = CASE WHEN brand = '' THEN 'exotic' ELSE 'named' END;")?;

    conn.execute_batch(crate::extra::SCHEMA)?;
    let (s, p) = crate::extra::specializations(&conn, &load_grid(&mut wb, "Specializations")?)?;
    println!("specializations:{s} ({p} perks)");
    let (a, i) = crate::extra::attributes(&conn, &load_grid(&mut wb, "Attribute Info")?)?;
    println!("attributes:     {a} (+{i} status immunities)");
    let builds_dir = xlsx.parent().unwrap_or(Path::new(".")).join("Builds");
    if builds_dir.is_dir() {
        let n = crate::extra::builds(&conn, &builds_dir)?;
        println!("builds:         {n}");
        for entry in std::fs::read_dir(&builds_dir)?.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with(".docx") && name.contains("Recommended Builds") {
                println!("guide entries:  {}", crate::extra::guide(&conn, &entry.path())?);
            } else if name.ends_with(".docx") && name.contains("Weapons") {
                let (w, t) = crate::extra::rec_weapons(&conn, &entry.path())?;
                println!("rec weapons:    {w} (+{t} talents)");
            }
        }
    }
    let research_dir = xlsx.parent().and_then(|p| p.parent()).unwrap_or(Path::new(".")).join("research");
    crate::research::apply(&conn, &research_dir)?;
    tidy(&conn)?;

    conn.execute_batch("COMMIT")?;
    Ok(())
}

fn title_case(s: &str) -> String {
    s.split(' ').map(|w| {
        let mut c = w.chars();
        match c.next() { Some(f) => f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase(), None => String::new() }
    }).collect::<Vec<_>>().join(" ")
}

/// Round a numeric string to `dp` decimals, dropping trailing zeros. Non-numbers pass through.
fn round_num(s: &str, dp: usize) -> String {
    match s.trim().parse::<f64>() {
        Ok(v) if v.is_finite() => {
            let k = 10f64.powi(dp as i32);
            let t = format!("{:.*}", dp, (v * k).round() / k);
            if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.').to_string() } else { t }
        }
        _ => s.trim().to_string(),
    }
}

/// "4\" / "3!" / "2$#" style codes from the sheet -> "4 · long rail", "3 · no muzzle".
fn decode_slots(s: &str) -> String {
    let s = s.trim();
    let digits: String = s.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    if digits.is_empty() { return String::new(); } // "N/A" etc.
    let n = round_num(&digits, 0);
    let mut notes = Vec::new();
    for c in s[digits.len()..].chars() {
        let note = match c { '!' => "no muzzle", '#' => "no underbarrel", '$' => "no magazine", '&' => "no optics", '\\' => "long rail", _ => continue };
        if !notes.contains(&note) { notes.push(note); }
    }
    if notes.is_empty() { n } else { format!("{n} · {}", notes.join(", ")) }
}

/// Final clean-up of the sheet's formatting quirks: ALL-CAPS labels, unrounded numbers, slot codes, case variants.
fn tidy(conn: &Connection) -> Result<()> {
    // Title-case ALL CAPS labels.
    for (table, col) in [("weapons", "category"), ("weapon_talents", "scope"), ("weapon_mods", "mod_type"), ("attributes", "grp")] {
        let mut st = conn.prepare(&format!("SELECT DISTINCT {col} FROM {table}"))?;
        let vals: Vec<String> = st.query_map([], |r| r.get::<_, Option<String>>(0))?.flatten().flatten().collect();
        for v in vals {
            if v.len() > 3 && v == v.to_uppercase() && v.chars().any(|c| c.is_alphabetic()) {
                conn.execute(&format!("UPDATE {table} SET {col}=?1 WHERE {col}=?2"), rusqlite::params![title_case(&v), v])?;
            }
        }
    }
    conn.execute_batch("UPDATE weapon_talents SET scope='All Weapons' WHERE lower(scope)='all weapons';")?;

    // Weapons: consistent family names, rounded numbers, readable mod slots.
    conn.execute_batch(
        "UPDATE weapons SET family='SCAR' WHERE lower(family)='scar';
         UPDATE weapons SET family='Negev' WHERE family='NEGEV';
         UPDATE weapons SET name='Negev' WHERE name='NEGEV';
         UPDATE weapons SET name='IWI Negev' WHERE name='IWI NEGEV';
         UPDATE weapons SET name='IWI Negev Replica' WHERE name='IWI NEGEV Replica';")?;
    let rows: Vec<(i64, String, String, String, String, String, String, String, String)> = {
        let mut st = conn.prepare("SELECT id, rpm, mag, modded_mag, reload, damage, total_mag, optimal_range, mod_slots FROM weapons")?;
        st.query_map([], |r| {
            let t = |i: usize| r.get::<_, Option<String>>(i).ok().flatten().unwrap_or_default();
            Ok((r.get::<_, i64>(0)?, t(1), t(2), t(3), t(4), t(5), t(6), t(7), t(8)))
        })?
            .flatten().collect()
    };
    for (id, rpm, mag, mm, reload, dmg, tm, range, slots) in rows {
        conn.execute("UPDATE weapons SET rpm=?1, mag=?2, modded_mag=?3, reload=?4, damage=?5, total_mag=?6, optimal_range=?7, mod_slots=?8 WHERE id=?9",
            rusqlite::params![round_num(&rpm, 0), round_num(&mag, 0), round_num(&mm, 0), round_num(&reload, 2), round_num(&dmg, 0),
                round_num(&tm, 0), round_num(&range, 0), decode_slots(&slots), id])?;
    }

    // Named weapons: base-weapon names use the same casing as the weapons table.
    let mut known: std::collections::HashMap<String, String> = Default::default();
    {
        let mut st = conn.prepare("SELECT family FROM weapons UNION SELECT name FROM weapons")?;
        for n in st.query_map([], |r| r.get::<_, String>(0))?.flatten() { known.entry(n.to_lowercase()).or_insert(n); }
    }
    let variants: Vec<(i64, String)> = {
        let mut st = conn.prepare("SELECT id, variant FROM named_weapons")?;
        st.query_map([], |r| Ok((r.get(0)?, r.get::<_, Option<String>>(1)?.unwrap_or_default())))?.flatten().collect()
    };
    for (id, v) in variants {
        let t = v.trim();
        if let Some(k) = known.get(&t.to_lowercase()) {
            if k != &v { conn.execute("UPDATE named_weapons SET variant=?1 WHERE id=?2", rusqlite::params![k, id])?; }
        } else if t != v {
            conn.execute("UPDATE named_weapons SET variant=?1 WHERE id=?2", rusqlite::params![t, id])?;
        }
    }
    conn.execute_batch(
        "UPDATE named_weapons SET variant='Sawed-Off' WHERE variant='Sawed Off';
         UPDATE named_weapons SET name=trim(replace(name,'(PTS)','')) WHERE name LIKE '%(PTS)%';
         UPDATE weapons SET name=trim(replace(name,'(PTS)','')) WHERE name LIKE '%(PTS)%';
         UPDATE build_refs SET name=trim(replace(name,'(PTS)','')) WHERE name LIKE '%(PTS)%';
         UPDATE named_weapons SET released='Y8S2' WHERE name='Caduceus' AND released LIKE 'TU 28%';
         UPDATE named_weapons SET variant='SR-1' WHERE name='Adrestia' AND variant='DSR-1';
         UPDATE gear_items SET brand='Richter & Kaiser' WHERE brand LIKE 'Richter & Kaiser%';
         UPDATE gear_items SET core=replace(core,'170.000','170,000'), minor1=replace(minor1,'170.000','170,000'),
                               minor2=replace(minor2,'170.000','170,000'), minor3=replace(minor3,'170.000','170,000');")?;
    Ok(())
}

fn weapons(conn: &Connection, grid: &Grid) -> Result<usize> {
    let (mut cat, mut fam, mut n) = (String::new(), String::new(), 0);
    for row in grid.iter().skip(1) {
        let name = g(row, 2);
        if !g(row, 0).is_empty() { cat = one_line(&g(row, 0)); }
        if !g(row, 1).is_empty() { fam = one_line(&g(row, 1)); }
        if name.is_empty() || name == "Weapon" || g(row, 3).is_empty() { continue; }
        let mut v = vec![cat.clone(), fam.clone(), one_line(&name)];
        v.extend((3..=13).map(|i| g(row, i)));
        insert(conn, "weapons",
            &["category","family","name","rpm","mag","modded_mag","reload","damage","dps",
              "sustain_dps","total_mag","modded_sustain","optimal_range","mod_slots"], v)?;
        n += 1;
    }
    Ok(n)
}

fn norm_weapon_type(s: &str) -> String {
    match s {
        "LMG" => "Light Machine Gun",
        "SMG" | "Submachine Guns" => "Submachine Gun",
        "Shotgun" | "Shotguns" => "Shotgun",
        "Rifle" | "Rifles" => "Rifle",
        "Marksman Rifle" => "Marksman Rifle",
        other => other,
    }
    .to_string()
}

/// Some entries (mostly exotics) put the item's name on the row *below* its data.
/// Merge each name-only row up into the nameless data row that precedes it.
fn attach_names(grid: &Grid, name_col: usize, data_from: usize, data_to: usize) -> Grid {
    let mut out: Grid = Vec::new();
    let mut pending: Option<Vec<String>> = None;
    for row in grid {
        let has_name = !g(row, name_col).is_empty();
        let has_data = !is_blank(row, data_from, data_to);
        if has_name && !has_data && pending.is_some() {
            let mut p = pending.take().unwrap();
            p[name_col] = g(row, name_col);
            if p[0].is_empty() { p[0] = g(row, 0); }
            out.push(p);
            continue;
        }
        if let Some(p) = pending.take() { out.push(p); }
        if !has_name && has_data {
            let mut r = row.clone();
            r.resize(r.len().max(data_to), String::new());
            pending = Some(r);
        } else {
            out.push(row.clone());
        }
    }
    if let Some(p) = pending { out.push(p); }
    out
}

fn named_weapons(conn: &Connection, grid: &Grid) -> Result<usize> {
    let grid = &attach_names(grid, 2, 4, 10);
    let (mut ty, mut n) = (String::new(), 0);
    for row in grid.iter().skip(1) {
        if !g(row, 0).is_empty() { ty = one_line(&g(row, 0)); }
        let name = one_line(&g(row, 2));
        if name.is_empty() { continue; }
        let status = [10, 11, 12, 13].iter().map(|&i| g(row, i)).filter(|s| !s.is_empty())
            .collect::<Vec<_>>().join(" | ");
        insert(conn, "named_weapons",
            &["weapon_type","variant","name","talent","exotic_mods","minor","released","source","notes","status"],
            vec![norm_weapon_type(&ty), one_line(&g(row, 1)), name, clean(&g(row, 4)), clean(&g(row, 5)),
                 clean(&g(row, 6)), clean(&g(row, 7)), g(row, 8), g(row, 9), status])?;
        n += 1;
    }
    Ok(n)
}

fn weapon_talents(conn: &Connection, grid: &Grid) -> Result<usize> {
    let (mut scope, mut n) = ("ALL WEAPONS".to_string(), 0);
    for row in grid.iter() {
        let name = one_line(&g(row, 1));
        if name.is_empty() { continue; }
        // Section header rows ("RIFLES", "PISTOLS", ...) have a name but no description.
        if g(row, 2).starts_with("Perfect Talent") || (g(row, 2).is_empty() && g(row, 3).is_empty()) {
            scope = name;
            continue;
        }
        if g(row, 3).is_empty() { continue; }
        insert(conn, "weapon_talents", &["scope","name","perfect_name","description","mult_group"],
            vec![scope.clone(), name, one_line(&g(row, 2)), g(row, 3), one_line(&g(row, 4))])?;
        n += 1;
    }
    Ok(n)
}

/// Each set is a block of rows; the set's name sits on the block's last row
/// (first column), below its data. Sets with several core attributes span
/// several rows.
fn gearsets(conn: &Connection, grid: &Grid) -> Result<usize> {
    let (mut block, mut n): (Vec<&Vec<String>>, usize) = (Vec::new(), 0);
    for row in grid.iter().skip(1) {
        if is_blank(row, 0, 12) { continue; }
        block.push(row);
        let name = one_line(&g(row, 0)).trim_end_matches('/').trim().to_string();
        if name.is_empty() { continue; }
        let cores = block.iter().map(|r| one_line(&g(r, 1))).filter(|s| !s.is_empty())
            .collect::<Vec<_>>().join(" + ");
        let first = |i: usize| block.iter().map(|r| g(r, i)).find(|s| !s.is_empty()).unwrap_or_default();
        insert(conn, "gearsets",
            &["name","cores","pc2","pc3","pc4","chest_talent","backpack_talent","multiplier","source","released"],
            vec![name, cores, first(2), first(3), first(4), first(5), first(6),
                 one_line(&first(7)), one_line(&first(8)), one_line(&first(9))])?;
        n += 1;
        block.clear();
    }
    Ok(n)
}

fn brands(conn: &Connection, grid: &Grid) -> Result<usize> {
    let (mut cat, mut n) = (String::new(), 0);
    for row in grid.iter().skip(1) {
        if !g(row, 0).is_empty() { cat = one_line(&g(row, 0)); }
        let name = one_line(&g(row, 2));
        if name.is_empty() || name == "Brand" { continue; }
        let mut v = vec![cat.clone(), name];
        v.extend([3, 4, 5, 6, 7, 10, 11, 12].iter().map(|&i| g(row, i)));
        insert(conn, "brands",
            &["category","name","core","pc1","pc2","pc3","released","pvp_pc1","pvp_pc2","pvp_pc3"], v)?;
        n += 1;
    }
    Ok(n)
}

fn gear_items(conn: &Connection, grid: &Grid) -> Result<usize> {
    let grid = &attach_names(grid, 3, 5, 14);
    let (mut slot, mut n) = (String::new(), 0);
    for row in grid.iter().skip(1) {
        if !g(row, 0).is_empty() { slot = one_line(&g(row, 0)); }
        let name = one_line(&g(row, 3));
        if name.is_empty() { continue; }
        insert(conn, "gear_items",
            &["slot","brand","name","talent","description","core","minor1","minor2","minor3","released","source","notes"],
            vec![slot.clone(), one_line(&g(row, 2)), name, clean(&g(row, 5)), g(row, 6),
                 one_line(&g(row, 7)), clean(&one_line(&g(row, 8))), clean(&one_line(&g(row, 9))),
                 clean(&one_line(&g(row, 10))), g(row, 11), one_line(&g(row, 12)), g(row, 13)])?;
        n += 1;
    }
    Ok(n)
}

fn gear_talents(conn: &Connection, grid: &Grid) -> Result<usize> {
    let (mut kind, mut cat, mut n) = (String::new(), String::new(), 0);
    for row in grid.iter().skip(1) {
        if !g(row, 0).is_empty() { kind = one_line(&g(row, 0)).trim_end_matches('-').trim().to_string(); }
        if !g(row, 1).is_empty() { cat = one_line(&g(row, 1)); }
        let name = one_line(&g(row, 3));
        if name.is_empty() || name == "Talent" { continue; }
        insert(conn, "gear_talents",
            &["kind","category","name","perfect_name","description","mult_group","pvp_modifier","pvp_description"],
            vec![kind.clone(), cat.clone(), name, one_line(&g(row, 4)), g(row, 5),
                 one_line(&g(row, 6)), g(row, 7), g(row, 10)])?;
        n += 1;
    }
    Ok(n)
}

fn weapon_mods(conn: &Connection, grid: &Grid) -> Result<usize> {
    // Group labels sit on the first row of a merged block, so a few leading rows
    // come before any label: give them the first label that appears.
    let first_label = |col: usize| {
        grid.iter().skip(1).map(|r| one_line(&g(r, col))).find(|s| !s.is_empty()).unwrap_or_default()
    };
    let (mut ty, mut slot, mut n) = (first_label(0), first_label(1), 0);
    for row in grid.iter().skip(1) {
        if !g(row, 0).is_empty() { ty = one_line(&g(row, 0)); }
        if !g(row, 1).is_empty() { slot = one_line(&g(row, 1)); }
        let name = one_line(&g(row, 2));
        if name.is_empty() { continue; }
        insert(conn, "weapon_mods", &["mod_type","slot","name","bonus","penalty","source"],
            vec![ty.clone(), slot.clone(), name, g(row, 3), g(row, 4), g(row, 5)])?;
        n += 1;
    }
    Ok(n)
}

fn skills(conn: &Connection, grid: &Grid) -> Result<usize> {
    let (mut skill, mut variant, mut n) = (String::new(), String::new(), 0);
    for row in grid.iter().skip(1) {
        let stat = one_line(&g(row, 2));
        if stat.is_empty() || stat == "Quick Links" || stat.starts_with('▶') { continue; }
        if !g(row, 0).is_empty() { skill = one_line(&g(row, 0)); }
        if !g(row, 1).is_empty() { variant = one_line(&g(row, 1)); }
        if skill == "Skill" { continue; } // repeated header row
        let skill_name = if skill == "Seeker" { "Seeker Mine".to_string() } else { skill.clone() };
        let mut v = vec![skill_name, variant.clone(), stat];
        v.extend((3..=12).map(|i| g(row, i)));
        insert(conn, "skills",
            &["skill","variant","stat","t0","t1","t2","t3","t4","t5","t6",
              "overcharge_stats","overcharge_effects","expertise"], v)?;
        n += 1;
    }
    Ok(n)
}
