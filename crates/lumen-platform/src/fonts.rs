//! Font choices come from the installed font database, never document paths.
use std::sync::OnceLock;

fn database() -> &'static fontdb::Database {
    static DB: OnceLock<fontdb::Database> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        if let Some(root) = std::env::var_os("LUMEN_HOME") {
            db.load_fonts_dir(std::path::Path::new(&root).join("fonts"));
        }
        db
    })
}

/// Intern installed names once: Iced font families require a static lifetime.
pub fn chinese_families() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let db = database();
        let mut names = std::collections::BTreeSet::new();
        for face in db.faces() {
            let Some((name, _)) = face.families.first() else {
                continue;
            };
            if names.contains(name) {
                continue;
            }
            let chinese = db
                .with_face_data(face.id, |bytes, index| {
                    ttf_parser::Face::parse(bytes, index).is_ok_and(|f| {
                        f.glyph_index('中').is_some() && f.glyph_index('文').is_some()
                    })
                })
                .unwrap_or(false);
            if chinese {
                names.insert(name.clone());
            }
        }
        names
            .into_iter()
            .map(|name| &*Box::leak(name.into_boxed_str()))
            .collect()
    })
}

pub fn resolve(name: &str) -> Option<&'static str> {
    chinese_families().iter().copied().find(|n| *n == name)
}

pub fn bytes(name: &str) -> Vec<Vec<u8>> {
    if resolve(name).is_none() {
        return vec![];
    }
    let db = database();
    let mut sources = std::collections::BTreeSet::new();
    let mut result = vec![];
    let mut total = 0;
    for face in db
        .faces()
        .filter(|f| f.families.iter().any(|(n, _)| n == name))
    {
        let path = match &face.source {
            fontdb::Source::File(path) | fontdb::Source::SharedFile(path, _) => path,
            _ => continue,
        };
        if !sources.insert(path.clone()) || sources.len() > 4 {
            continue;
        }
        if std::fs::metadata(path).is_ok_and(|m| m.len() <= 32 * 1024 * 1024) {
            if let Ok(data) = std::fs::read(path) {
                total += data.len();
                if total <= 64 * 1024 * 1024 {
                    result.push(data);
                }
            }
        }
    }
    result
}
