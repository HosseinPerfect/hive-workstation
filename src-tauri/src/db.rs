//! لایه‌ی دیتابیس SQLite — مستقل از Tauri تا بتوان جداگانه تست کرد.
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::path::Path;

pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    let c = Connection::open(path)?;
    init(&c)?;
    Ok(c)
}

pub fn init(c: &Connection) -> rusqlite::Result<()> {
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS meta(key TEXT PRIMARY KEY, value TEXT);
         CREATE TABLE IF NOT EXISTS hives(
            id TEXT PRIMARY KEY, name TEXT, x REAL, y REAL, color TEXT,
            boxes INTEGER, frames INTEGER, brood INTEGER, honey INTEGER,
            queen TEXT, strength INTEGER, descr TEXT, notes TEXT, pos INTEGER);
         CREATE TABLE IF NOT EXISTS hive_logs(
            id INTEGER PRIMARY KEY AUTOINCREMENT, hive_id TEXT, d TEXT, t TEXT, pos INTEGER);
         CREATE TABLE IF NOT EXISTS groups(
            id TEXT PRIMARY KEY, name TEXT, x REAL, y REAL, w REAL, h REAL,
            color TEXT, collapsed INTEGER, pos INTEGER);
         CREATE TABLE IF NOT EXISTS harvests(
            id TEXT PRIMARY KEY, name TEXT, date TEXT, type TEXT, unit TEXT,
            hk REAL, total REAL, packed REAL, descr TEXT, pos INTEGER);
         CREATE TABLE IF NOT EXISTS harvest_hives(harvest_id TEXT, hive_id TEXT);
         CREATE TABLE IF NOT EXISTS sales(
            id INTEGER PRIMARY KEY AUTOINCREMENT, harvest_id TEXT, d TEXT, q REAL, n TEXT, pos INTEGER);
         CREATE TABLE IF NOT EXISTS todo_lists(id TEXT PRIMARY KEY, name TEXT, pos INTEGER);
         CREATE TABLE IF NOT EXISTS todo_items(
            id TEXT PRIMARY KEY, list_id TEXT, parent_id TEXT, text TEXT,
            done INTEGER, due TEXT, prio INTEGER, pos INTEGER);
         CREATE TABLE IF NOT EXISTS equipment(
            id TEXT PRIMARY KEY, name TEXT, cat TEXT, qty REAL, unit TEXT,
            min REAL, note TEXT, pos INTEGER);",
    )
}

// ---- کمکی‌ها برای خواندن JSON (فرانت‌اند گاهی عدد را به‌صورت رشته می‌فرستد) ----
fn s(v: &Value, k: &str) -> String {
    match v.get(k) {
        Some(Value::String(x)) => x.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}
fn f(v: &Value, k: &str) -> f64 {
    match v.get(k) {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(Value::String(x)) => x.trim().parse().unwrap_or(0.0),
        _ => 0.0,
    }
}
fn i(v: &Value, k: &str) -> i64 {
    f(v, k).round() as i64
}
fn b(v: &Value, k: &str) -> bool {
    match v.get(k) {
        Some(Value::Bool(x)) => *x,
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0) != 0.0,
        _ => false,
    }
}
fn arr<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k).and_then(|x| x.as_array()).map(|a| a.as_slice()).unwrap_or(&[])
}

/// کل وضعیت برنامه را در یک تراکنش در جدول‌ها می‌نویسد.
pub fn save(c: &mut Connection, st: &Value) -> rusqlite::Result<()> {
    let tx = c.transaction()?;
    for t in [
        "hive_logs", "harvest_hives", "sales", "hives", "groups", "harvests",
        "todo_items", "todo_lists", "equipment",
    ] {
        tx.execute(&format!("DELETE FROM {t}"), [])?;
    }
    let view = st.get("view").cloned().unwrap_or(json!({"x":0,"y":0,"z":1}));
    tx.execute(
        "INSERT OR REPLACE INTO meta(key,value) VALUES('view',?1)",
        [view.to_string()],
    )?;

    for (p, h) in arr(st, "hives").iter().enumerate() {
        let id = s(h, "id");
        tx.execute(
            "INSERT INTO hives VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)",
            params![id, s(h, "name"), f(h, "x"), f(h, "y"), s(h, "color"), i(h, "boxes"),
                    i(h, "frames"), i(h, "brood"), i(h, "honey"), s(h, "queen"),
                    i(h, "strength"), s(h, "desc"), s(h, "notes"), p as i64],
        )?;
        for (j, l) in arr(h, "log").iter().enumerate() {
            tx.execute(
                "INSERT INTO hive_logs(hive_id,d,t,pos) VALUES(?1,?2,?3,?4)",
                params![id, s(l, "d"), s(l, "t"), j as i64],
            )?;
        }
    }
    for (p, g) in arr(st, "groups").iter().enumerate() {
        tx.execute(
            "INSERT INTO groups VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![s(g, "id"), s(g, "name"), f(g, "x"), f(g, "y"), f(g, "w"), f(g, "h"),
                    s(g, "color"), b(g, "collapsed") as i64, p as i64],
        )?;
    }
    for (p, x) in arr(st, "honey").iter().enumerate() {
        let id = s(x, "id");
        tx.execute(
            "INSERT INTO harvests VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
            params![id, s(x, "name"), s(x, "date"), s(x, "type"), s(x, "unit"), f(x, "hk"),
                    f(x, "total"), f(x, "packed"), s(x, "desc"), p as i64],
        )?;
        for hv in arr(x, "hives") {
            if let Some(hid) = hv.as_str() {
                tx.execute("INSERT INTO harvest_hives VALUES(?1,?2)", params![id, hid])?;
            }
        }
        for (j, sl) in arr(x, "sales").iter().enumerate() {
            tx.execute(
                "INSERT INTO sales(harvest_id,d,q,n,pos) VALUES(?1,?2,?3,?4,?5)",
                params![id, s(sl, "d"), f(sl, "q"), s(sl, "n"), j as i64],
            )?;
        }
    }
    let todo = st.get("todo").cloned().unwrap_or(json!({}));
    for (p, l) in arr(&todo, "lists").iter().enumerate() {
        tx.execute(
            "INSERT INTO todo_lists VALUES(?1,?2,?3)",
            params![s(l, "id"), s(l, "name"), p as i64],
        )?;
    }
    for (p, it) in arr(&todo, "items").iter().enumerate() {
        let parent: Option<String> = it.get("parent").and_then(|x| x.as_str()).map(String::from);
        tx.execute(
            "INSERT INTO todo_items VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
            params![s(it, "id"), s(it, "list"), parent, s(it, "text"),
                    b(it, "done") as i64, s(it, "due"), i(it, "prio"), p as i64],
        )?;
    }
    for (p, g) in arr(st, "gear").iter().enumerate() {
        tx.execute(
            "INSERT INTO equipment VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
            params![s(g, "id"), s(g, "name"), s(g, "cat"), f(g, "qty"), s(g, "unit"),
                    f(g, "min"), s(g, "note"), p as i64],
        )?;
    }
    tx.commit()
}

/// جدول‌ها را به همان ساختار JSON که فرانت‌اند انتظار دارد برمی‌گرداند.
pub fn load(c: &Connection) -> rusqlite::Result<Value> {
    let view: Value = c
        .query_row("SELECT value FROM meta WHERE key='view'", [], |r| r.get::<_, String>(0))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(json!({"x":0,"y":0,"z":1}));

    let mut hives = vec![];
    let mut q = c.prepare(
        "SELECT id,name,x,y,color,boxes,frames,brood,honey,queen,strength,descr,notes FROM hives ORDER BY pos",
    )?;
    let rows = q.query_map([], |r| {
        Ok((r.get::<_, String>(0)?, json!({
            "id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?,
            "x": r.get::<_, f64>(2)?, "y": r.get::<_, f64>(3)?, "color": r.get::<_, String>(4)?,
            "boxes": r.get::<_, i64>(5)?, "frames": r.get::<_, i64>(6)?,
            "brood": r.get::<_, i64>(7)?, "honey": r.get::<_, i64>(8)?,
            "queen": r.get::<_, String>(9)?, "strength": r.get::<_, i64>(10)?,
            "desc": r.get::<_, String>(11)?, "notes": r.get::<_, String>(12)?,
        })))
    })?;
    for row in rows {
        let (id, mut h) = row?;
        let mut lq = c.prepare("SELECT d,t FROM hive_logs WHERE hive_id=?1 ORDER BY pos")?;
        let logs: Vec<Value> = lq
            .query_map([&id], |r| Ok(json!({"d": r.get::<_, String>(0)?, "t": r.get::<_, String>(1)?})))?
            .collect::<Result<_, _>>()?;
        h["log"] = Value::Array(logs);
        hives.push(h);
    }

    let groups: Vec<Value> = c
        .prepare("SELECT id,name,x,y,w,h,color,collapsed FROM groups ORDER BY pos")?
        .query_map([], |r| {
            Ok(json!({"id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?,
                "x": r.get::<_, f64>(2)?, "y": r.get::<_, f64>(3)?, "w": r.get::<_, f64>(4)?,
                "h": r.get::<_, f64>(5)?, "color": r.get::<_, String>(6)?,
                "collapsed": r.get::<_, i64>(7)? != 0}))
        })?
        .collect::<Result<_, _>>()?;

    let mut honey = vec![];
    let mut hq = c.prepare(
        "SELECT id,name,date,type,unit,hk,total,packed,descr FROM harvests ORDER BY pos",
    )?;
    let hrows = hq.query_map([], |r| {
        Ok((r.get::<_, String>(0)?, json!({
            "id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?,
            "date": r.get::<_, String>(2)?, "type": r.get::<_, String>(3)?,
            "unit": r.get::<_, String>(4)?, "hk": r.get::<_, f64>(5)?,
            "total": r.get::<_, f64>(6)?, "packed": r.get::<_, f64>(7)?,
            "desc": r.get::<_, String>(8)?,
        })))
    })?;
    for row in hrows {
        let (id, mut x) = row?;
        let hv: Vec<String> = c
            .prepare("SELECT hive_id FROM harvest_hives WHERE harvest_id=?1")?
            .query_map([&id], |r| r.get::<_, String>(0))?
            .collect::<Result<_, _>>()?;
        let sales: Vec<Value> = c
            .prepare("SELECT d,q,n FROM sales WHERE harvest_id=?1 ORDER BY pos")?
            .query_map([&id], |r| {
                Ok(json!({"d": r.get::<_, String>(0)?, "q": r.get::<_, f64>(1)?, "n": r.get::<_, String>(2)?}))
            })?
            .collect::<Result<_, _>>()?;
        x["hives"] = json!(hv);
        x["sales"] = Value::Array(sales);
        honey.push(x);
    }

    let lists: Vec<Value> = c
        .prepare("SELECT id,name FROM todo_lists ORDER BY pos")?
        .query_map([], |r| Ok(json!({"id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?})))?
        .collect::<Result<_, _>>()?;
    let items: Vec<Value> = c
        .prepare("SELECT id,list_id,parent_id,text,done,due,prio FROM todo_items ORDER BY pos")?
        .query_map([], |r| {
            Ok(json!({"id": r.get::<_, String>(0)?, "list": r.get::<_, String>(1)?,
                "parent": r.get::<_, Option<String>>(2)?, "text": r.get::<_, String>(3)?,
                "done": r.get::<_, i64>(4)? != 0, "due": r.get::<_, String>(5)?,
                "prio": r.get::<_, i64>(6)?}))
        })?
        .collect::<Result<_, _>>()?;
    let gear: Vec<Value> = c
        .prepare("SELECT id,name,cat,qty,unit,min,note FROM equipment ORDER BY pos")?
        .query_map([], |r| {
            Ok(json!({"id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?,
                "cat": r.get::<_, String>(2)?, "qty": r.get::<_, f64>(3)?,
                "unit": r.get::<_, String>(4)?, "min": r.get::<_, f64>(5)?,
                "note": r.get::<_, String>(6)?}))
        })?
        .collect::<Result<_, _>>()?;

    Ok(json!({"hives": hives, "groups": groups, "honey": honey,
              "todo": {"lists": lists, "items": items}, "gear": gear, "view": view}))
}

/// هر روز یک نسخه‌ی پشتیبان (VACUUM INTO = اسنپ‌شات سالم) و نگه‌داشتن ۱۴ نسخه‌ی آخر.
pub fn backup_daily(c: &Connection, dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let name = format!("hive-backup-{}.db", chrono::Local::now().format("%Y-%m-%d"));
    let target = dir.join(name);
    if !target.exists() {
        c.execute("VACUUM INTO ?1", [target.to_string_lossy().to_string()])
            .map_err(|e| e.to_string())?;
    }
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().starts_with("hive-backup-"))
        .collect();
    files.sort_by_key(|e| e.file_name());
    while files.len() > 14 {
        let old = files.remove(0);
        let _ = std::fs::remove_file(old.path());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Value {
        json!({
          "view": {"x": 10.5, "y": -3, "z": 1.2},
          "hives": [{"id":"h1","name":"کندوی ۱","x":10.0,"y":20.5,"color":"#e0a526","boxes":3,"frames":10,
                     "brood":4,"honey":2,"queen":"q","strength":4,"desc":"توضیح","notes":"یادداشت",
                     "log":[{"d":"2026-11-01","t":"تغذیه شد"},{"d":"2026-11-02","t":"بازدید"}]},
                    {"id":"h2","name":"Hive 2","x":300,"y":40,"color":"#57ab5a","boxes":1,"frames":8,
                     "brood":0,"honey":0,"queen":"u","strength":3,"desc":"","notes":"","log":[]}],
          "groups": [{"id":"g1","name":"گروه ۱","x":0,"y":0,"w":520,"h":380,"color":"#539bf5","collapsed":true}],
          "honey": [{"id":"b1","name":"برداشت ۱","date":"2026-10-01","type":"گون","unit":"halab","hk":"16",
                     "total":"5","packed":"2.5","hives":["h1","h2"],
                     "sales":[{"d":"2026-10-05","q":1.5,"n":"آقای نعمت"}],"desc":"عالی"}],
          "todo": {"lists":[{"id":"l1","name":"کارهای من"}],
                   "items":[{"id":"t1","list":"l1","parent":null,"text":"شکر بخر","done":false,"due":"2026-11-10","prio":2},
                            {"id":"t2","list":"l1","parent":"t1","text":"۱۰ کیلو","done":true,"due":"","prio":0}]},
          "gear": [{"id":"e1","name":"شکر","cat":"شکر و خوراک","qty":20,"unit":"کیلو","min":5,"note":""}]
        })
    }

    #[test]
    fn roundtrip() {
        let mut c = Connection::open_in_memory().unwrap();
        init(&c).unwrap();
        save(&mut c, &sample()).unwrap();
        let out = load(&c).unwrap();
        assert_eq!(out["hives"].as_array().unwrap().len(), 2);
        assert_eq!(out["hives"][0]["name"], "کندوی ۱");
        assert_eq!(out["hives"][0]["log"][1]["t"], "بازدید");
        assert_eq!(out["groups"][0]["collapsed"], true);
        assert_eq!(out["honey"][0]["total"], 5.0);          // رشته → عدد
        assert_eq!(out["honey"][0]["hives"][1], "h2");
        assert_eq!(out["honey"][0]["sales"][0]["n"], "آقای نعمت");
        assert_eq!(out["todo"]["items"][1]["parent"], "t1");
        assert!(out["todo"]["items"][0]["parent"].is_null());
        assert_eq!(out["todo"]["items"][1]["done"], true);
        assert_eq!(out["gear"][0]["qty"], 20.0);
        assert_eq!(out["view"]["z"], 1.2);
        // ذخیره‌ی دوباره نباید تکرار ایجاد کند
        save(&mut c, &out).unwrap();
        let out2 = load(&c).unwrap();
        assert_eq!(out, out2);
    }

    #[test]
    fn empty_state() {
        let mut c = Connection::open_in_memory().unwrap();
        init(&c).unwrap();
        save(&mut c, &json!({})).unwrap();
        let out = load(&c).unwrap();
        assert_eq!(out["hives"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn backup_works() {
        let dir = std::env::temp_dir().join(format!("hive-bk-{}", std::process::id()));
        let mut c = Connection::open_in_memory().unwrap();
        init(&c).unwrap();
        save(&mut c, &sample()).unwrap();
        backup_daily(&c, &dir).unwrap();
        let n = std::fs::read_dir(&dir).unwrap().count();
        assert_eq!(n, 1);
        let f = std::fs::read_dir(&dir).unwrap().next().unwrap().unwrap().path();
        let c2 = Connection::open(f).unwrap();
        assert_eq!(load(&c2).unwrap()["hives"].as_array().unwrap().len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
