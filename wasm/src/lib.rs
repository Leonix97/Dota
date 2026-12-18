//! Lee una repetición de Dota 2 (.dem) y devuelve un JSON compacto:
//! héroes (con jugador y SteamID), posición de cada héroe cada segundo,
//! muertes, compras, uso de ítems y wards.
use serde_json::{json, Value};
use source2_demo::prelude::*;
use source2_demo::proto::*;
use std::collections::HashMap;
use std::io::Cursor;

#[derive(Default)]
struct App {
    start: f32,
    end: f32,
    next: i32,
    now: f32,
    winner: i32,
    idx: HashMap<String, usize>,
    heroes: Vec<Value>,
    pos: Vec<Value>,
    deaths: Vec<Value>,
    buys: Vec<Value>,
    items: Vec<Value>,
    wards: Vec<Value>,
    ri: HashMap<String, u32>,
    mins: Vec<Value>,
    next_min: i32,
    start_items: serde_json::Map<String, Value>,
}

fn pos_of(e: &Entity) -> Option<(f32, f32)> {
    let cx: f32 = try_property!(e, u16, "CBodyComponent.m_cellX").map(|v| v as f32)
        .or_else(|| try_property!(e, u8, "CBodyComponent.m_cellX").map(|v| v as f32))?;
    let cy: f32 = try_property!(e, u16, "CBodyComponent.m_cellY").map(|v| v as f32)
        .or_else(|| try_property!(e, u8, "CBodyComponent.m_cellY").map(|v| v as f32))?;
    let vx: f32 = try_property!(e, f32, "CBodyComponent.m_vecX").unwrap_or(0.0);
    let vy: f32 = try_property!(e, f32, "CBodyComponent.m_vecY").unwrap_or(0.0);
    Some((cx * 128.0 + vx - 16384.0, cy * 128.0 + vy - 16384.0))
}

fn game_time(ctx: &Context, gr: &Entity) -> f32 {
    if let Some(v) = try_property!(gr, f32, "m_pGameRules.m_fGameTime") { return v; }
    let paused: bool = try_property!(gr, "m_pGameRules.m_bGamePaused").unwrap_or(false);
    let tk: i32 = if paused { try_property!(gr, "m_pGameRules.m_nPauseStartTick").unwrap_or(0) } else { ctx.net_tick() as i32 };
    let pt: i32 = try_property!(gr, "m_pGameRules.m_nTotalPausedTicks").unwrap_or(0);
    (tk - pt) as f32 / 30.0
}

#[observer]
#[uses_entities]
#[uses_combat_log]
impl App {
    #[on_tick_start]
    fn tick(&mut self, ctx: &Context) -> ObserverResult {
        let Ok(gr) = ctx.entities().get_by_class_name("CDOTAGamerulesProxy") else { return Ok(()) };
        if let Some(w) = try_property!(gr, i32, "m_pGameRules.m_nGameWinner") { if w > 0 { self.winner = w; } }
        let st: f32 = try_property!(gr, f32, "m_pGameRules.m_flGameStartTime").unwrap_or(0.0);
        if st > 0.0 && self.start == 0.0 { self.start = st; self.next = 0; }
        if self.start == 0.0 { return Ok(()) }
        let t = game_time(ctx, gr) - self.start;
        self.now = t;
        if self.end > 0.0 && t > self.end { return Ok(()) }
        if (t as i32) < self.next { return Ok(()) }
        self.next = t as i32 + 1;
        let pr = ctx.entities().get_by_class_name("CDOTA_PlayerResource").ok();
        let mut row: Vec<Value> = vec![json!(t as i32)];
        let mut cur: Vec<(usize, Value)> = vec![];
        for e in ctx.entities().iter() {
            let c = e.class().name();
            if !c.starts_with("CDOTA_Unit_Hero_") { continue }
            if let Some(r) = try_property!(e, u32, "m_hReplicatingOtherHeroModel") { if r != 0xFFFFFF { continue } }
            let Some((x, y)) = pos_of(e) else { continue };
            let name = c["CDOTA_Unit_Hero_".len()..].to_string();
            let i = match self.idx.get(&name) { Some(i) => *i, None => {
                let tm: u8 = try_property!(e, "m_iTeamNum").unwrap_or(0);
                let pid: u32 = try_property!(e, "m_iPlayerID").unwrap_or(0);
                let mut sid: u64 = 0; let mut pname = String::new();
                if let Some(pr) = pr {
                    for k in [pid >> 1, pid] {
                        if let Some(s) = try_property!(pr, u64, "m_vecPlayerData.{:04}.m_iPlayerSteamID", k) { if s > 0 { sid = s; self.ri.insert(name.clone(), k);
                            pname = try_property!(pr, String, "m_vecPlayerData.{:04}.m_iszPlayerName", k).unwrap_or_default(); break; } }
                    }
                }
                let i = self.heroes.len();
                self.heroes.push(json!({"c": name, "tm": tm, "pid": pid, "sid": sid.to_string(), "name": pname}));
                self.idx.insert(name, i); i } };
            if t >= 0.0 && !self.start_items.contains_key(&self.heroes[i]["c"].as_str().unwrap_or("").to_string()) {
                let mut inv: Vec<Value> = vec![];
                if let Ok(names) = ctx.string_tables().get_by_name("EntityNames") {
                    for slot in 0..9u32 {
                        let Some(hd) = try_property!(e, u32, "m_hItems.{:04}", slot) else { continue };
                        if hd == 0xFFFFFF { continue }
                        let Ok(it) = ctx.entities().get_by_handle(hd as usize) else { continue };
                        let ni: Option<u32> = try_property!(it, u32, "m_pEntity.m_nameStringTableIndex").or_else(|| try_property!(it, u32, "m_pEntity.m_nameStringableIndex"));
                        if let Some(ni) = ni { if let Ok(row) = names.get_row(ni as usize) { inv.push(json!(row.key())); } }
                    }
                }
                self.start_items.insert(self.heroes[i]["c"].as_str().unwrap_or("").to_string(), Value::Array(inv));
            }
            let l: u8 = try_property!(e, "m_lifeState").unwrap_or(0);
            let hp: i32 = try_property!(e, "m_iHealth").unwrap_or(0);
            cur.push((i, json!([x.round() as i32, y.round() as i32, l, hp])));
        }
        if t as i32 >= self.next_min && t >= 0.0 {
            self.next_min = (t as i32 / 60 + 1) * 60;
            let mut mrow: Vec<Value> = vec![json!(t as i32 / 60)];
            for h in self.heroes.iter() {
                let c = h["c"].as_str().unwrap_or("");
                let tm = h["tm"].as_u64().unwrap_or(0);
                let mut v = Value::Null;
                if let (Some(pr), Some(k)) = (pr, self.ri.get(c)) {
                    let k = *k;
                    let slot: i32 = try_property!(pr, i32, "m_vecPlayerTeamData.{:04}.m_iTeamSlot", k).unwrap_or(-1);
                    let dt = ctx.entities().get_by_class_name(if tm == 2 { "CDOTA_DataRadiant" } else { "CDOTA_DataDire" }).ok();
                    let (mut nw, mut lh, mut dn) = (0i32, 0i32, 0i32);
                    if let (Some(dt), true) = (dt, slot >= 0) {
                        nw = try_property!(dt, i32, "m_vecDataTeam.{:04}.m_iNetWorth", slot).unwrap_or(0);
                        lh = try_property!(dt, i32, "m_vecDataTeam.{:04}.m_iLastHitCount", slot).unwrap_or(0);
                        dn = try_property!(dt, i32, "m_vecDataTeam.{:04}.m_iDenyCount", slot).unwrap_or(0);
                    }
                    let lv: i32 = try_property!(pr, i32, "m_vecPlayerTeamData.{:04}.m_iLevel", k).unwrap_or(0);
                    let kk: i32 = try_property!(pr, i32, "m_vecPlayerTeamData.{:04}.m_iKills", k).unwrap_or(0);
                    let dd: i32 = try_property!(pr, i32, "m_vecPlayerTeamData.{:04}.m_iDeaths", k).unwrap_or(0);
                    let aa: i32 = try_property!(pr, i32, "m_vecPlayerTeamData.{:04}.m_iAssists", k).unwrap_or(0);
                    v = json!([nw, lh, dn, lv, kk, dd, aa]);
                }
                mrow.push(v);
            }
            self.mins.push(Value::Array(mrow));
        }
        if cur.is_empty() { return Ok(()) }
        let n = self.heroes.len();
        let mut slots = vec![Value::Null; n];
        for (i, v) in cur { slots[i] = v; }
        row.extend(slots);
        self.pos.push(Value::Array(row));
        Ok(())
    }

    #[on_entity]
    fn ent(&mut self, _ctx: &Context, ev: EntityEvents, e: &Entity) -> ObserverResult {
        if !matches!(ev, EntityEvents::Created) || self.start == 0.0 { return Ok(()) }
        let c = e.class().name();
        if c == "CDOTA_NPC_Observer_Ward" || c == "CDOTA_NPC_Observer_Ward_TrueSight" {
            if let Some((x, y)) = pos_of(e) {
                let tm: u8 = try_property!(e, "m_iTeamNum").unwrap_or(0);
                self.wards.push(json!([self.now as i32, tm, c == "CDOTA_NPC_Observer_Ward", x.round() as i32, y.round() as i32]));
            }
        }
        Ok(())
    }

    #[on_combat_log]
    fn cl(&mut self, cle: &CombatLogEntry) -> ObserverResult {
        let raw = cle.timestamp().unwrap_or(0.0);
        let t = if self.start == 0.0 { -100000.0 - raw } else { ((raw - self.start) * 10.0).round() / 10.0 };
        match cle.r#type() {
            DotaCombatlogTypes::DotaCombatlogDeath => {
                if cle.is_target_hero().unwrap_or(false) && !cle.is_target_illusion().unwrap_or(false) {
                    self.deaths.push(json!([t, cle.attacker_name().unwrap_or(""), cle.target_name().unwrap_or(""), cle.assist_players().to_vec()]));
                }
            }
            DotaCombatlogTypes::DotaCombatlogPurchase => {
                self.buys.push(json!([t, cle.target_name().unwrap_or(""), cle.value_name().unwrap_or("")]));
            }
            DotaCombatlogTypes::DotaCombatlogItem => {
                self.items.push(json!([t, cle.attacker_name().unwrap_or(""), cle.inflictor_name().unwrap_or("")]));
            }
            DotaCombatlogTypes::DotaCombatlogGameState => {
                if cle.value().unwrap_or(0) == 6 && self.end == 0.0 { self.end = t; }
            }
            _ => {}
        }
        Ok(())
    }
}

/// Lee la repetición completa y devuelve el JSON como texto.
pub fn parse_bytes(bytes: &[u8]) -> Result<String, String> {
    let mut parser = Parser::from_reader(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let app = parser.register_observer::<App>();
    parser.run_to_end().map_err(|e| e.to_string())?;
    let a = app.borrow();
    let n = a.heroes.len();
    // Completa filas antiguas que se grabaron antes de ver a los 10 héroes.
    let pos: Vec<Value> = a.pos.iter().map(|r| { let mut v = r.as_array().cloned().unwrap_or_default(); while v.len() < n + 1 { v.push(Value::Null); } Value::Array(v) }).collect();
    // Eventos anteriores al cuerno: se guardaron como -100000 - tiempo crudo.
    let fix = |v: &Vec<Value>| -> Vec<Value> { v.iter().map(|r| { let mut r = r.as_array().cloned().unwrap_or_default();
        if let Some(t) = r.first().and_then(|x| x.as_f64()) { if t <= -100000.0 { let raw = -(t + 100000.0) as f32; r[0] = json!(((raw - a.start) * 10.0).round() / 10.0); } }
        Value::Array(r) }).collect() };
    let (deaths, buys, items) = (fix(&a.deaths), fix(&a.buys), fix(&a.items));
    let last = a.pos.last().and_then(|r| r.get(0)).and_then(|v| v.as_i64()).unwrap_or(0);
    let dur = if a.end > 0.0 { a.end.round() as i64 } else { last };
    Ok(json!({"v": 2, "dur": dur, "winner": a.winner, "heroes": a.heroes, "pos": pos,
        "deaths": deaths, "buys": buys, "items": items, "wards": a.wards, "mins": a.mins, "start": a.start_items}).to_string())
}

#[cfg(target_arch = "wasm32")]
mod web {
    use wasm_bindgen::prelude::*;
    #[wasm_bindgen]
    pub fn parse(bytes: &[u8]) -> Result<String, JsValue> {
        super::parse_bytes(bytes).map_err(|e| JsValue::from_str(&e))
    }
}
