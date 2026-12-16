use crate::wide;
use serde_json::{json, Value};
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use windows_sys::Win32::Storage::FileSystem::{
    MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
};

#[derive(Clone, Debug)]
pub struct Sticker {
    pub id: String,
    pub path: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Sticker {
    pub fn empty(x: i32, y: i32) -> Self {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::time::{SystemTime, UNIX_EPOCH};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let id = format!("{stamp:x}-{:x}", NEXT.fetch_add(1, Ordering::Relaxed));
        Self {
            id,
            path: String::new(),
            x,
            y,
            width: 0,
            height: 0,
        }
    }
    pub fn json(&self) -> Value {
        json!({"id":self.id,"image_path":self.path,"x":self.x,"y":self.y,
            "width":self.width,"height":self.height})
    }
    fn parse(v: &Value) -> Result<Self, String> {
        if !v.is_object() || (!v["image_path"].is_string() && v.get("x").is_none()) {
            return Err("贴图配置格式不正确，原文件已保留。".into());
        }
        let number = |key: &str, default: i32| {
            v[key]
                .as_i64()
                .and_then(|n| i32::try_from(n).ok())
                .unwrap_or(default)
        };
        let mut item = Self::empty(
            number("x", 200).clamp(-100000, 100000),
            number("y", 200).clamp(-100000, 100000),
        );
        if let Some(id) = v["id"].as_str() {
            item.id = id.into();
        }
        item.path = v["image_path"].as_str().unwrap_or_default().into();
        item.width = number("width", 0).clamp(0, 8192);
        item.height = number("height", 0).clamp(0, 8192);
        Ok(item)
    }
}

pub fn file() -> PathBuf {
    std::env::current_exe()
        .expect("找不到可执行文件")
        .with_file_name("config.json")
}

fn parse(bytes: &[u8]) -> Result<Vec<Sticker>, String> {
    let v: Value = serde_json::from_slice(bytes.strip_prefix(&[239, 187, 191]).unwrap_or(bytes))
        .map_err(|_| "config.json 无法读取，原文件已保留。")?;
    // 兼容 Python 版的单张和多张记录。
    match v.get("stickers") {
        Some(Value::Array(items)) => items.iter().map(Sticker::parse).collect(),
        None => Ok(vec![Sticker::parse(&v)?]),
        _ => Err("贴图列表无效，未覆盖原配置。".into()),
    }
}

pub fn load() -> Result<Vec<Sticker>, String> {
    match fs::read(file()) {
        Ok(data) => parse(&data),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e.to_string()),
    }
}

// 完整写入临时文件后再替换，避免保存途中退出损坏原始配置。
pub fn save_to(path: &Path, items: Vec<Value>) -> io::Result<()> {
    use std::io::Write;
    let data = serde_json::to_vec_pretty(&json!({"stickers":items}))?;
    let tmp = path.with_extension("json.tmp");
    let mut file = fs::File::create(&tmp)?;
    file.write_all(&data)?;
    file.sync_all()?;
    drop(file);
    if unsafe {
        MoveFileExW(
            wide(&tmp.to_string_lossy()).as_ptr(),
            wide(&path.to_string_lossy()).as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy() {
        let v = parse(br#"{"x":-300,"image_path":"a.jpg","width":250}"#).unwrap();
        assert_eq!((v[0].x, v[0].width), (-300, 250));
    }
    #[test]
    fn corrupt() {
        assert!(parse(b"{}").is_err());
        assert!(parse(b"{").is_err());
    }
    #[test]
    fn roundtrip() {
        let tmp = std::env::temp_dir().join(format!("贴图测试-{}.json", std::process::id()));
        let mut a = Sticker::empty(-20, 60);
        a.path = "D:\\测试 图.png".into();
        save_to(&tmp, vec![a.json()]).unwrap();
        save_to(&tmp, vec![a.json(), Sticker::empty(8, 9).json()]).unwrap();
        let b = parse(&fs::read(&tmp).unwrap()).unwrap();
        assert_eq!(b.len(), 2);
        assert_eq!(b[0].path, a.path);
        assert_eq!(b[0].id, a.id);
        fs::remove_file(tmp).unwrap();
    }
}
