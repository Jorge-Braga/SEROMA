use rusqlite::{params, types::Value};
use serde::{Deserialize, Serialize};

use crate::shared::error::{AppError, AppResult};
use crate::shared::storage::Storage;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SampleItem {
    pub id: i64,
    pub path: String,
    pub folder: String,
    pub file_name: String,
    pub format: String,
    pub size_bytes: i64,
    pub duration_ms: i64,
    pub sample_rate: i64,
    pub channels: i64,
    pub fingerprint: String,
    pub bpm: Option<f64>,
    pub musical_key: Option<String>,
    pub genre: Option<String>,
    pub subgenre: Option<String>,
    pub instrument: Option<String>,
    pub sample_type: Option<String>,
    pub is_favorite: bool,
    pub category_ids: Vec<i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SampleQueryFilter {
    pub search: Option<String>,
    pub folder_prefix: Option<String>,
    pub genre: Option<String>,
    pub subgenre: Option<String>,
    pub instrument: Option<String>,
    pub sample_type: Option<String>,
    pub musical_key: Option<String>,
    pub bpm_min: Option<f64>,
    pub bpm_max: Option<f64>,
    pub favorites_only: bool,
    pub category_id: Option<i64>,
    pub limit: Option<usize>,
    pub offset: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VirtualCategory {
    pub id: i64,
    pub parent_id: Option<i64>,
    pub name: String,
    pub kind: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SampleMetadataPatch {
    pub bpm: Option<f64>,
    pub musical_key: Option<String>,
    pub genre: Option<String>,
    pub subgenre: Option<String>,
    pub instrument: Option<String>,
    pub sample_type: Option<String>,
}

pub fn query_samples(storage: &Storage, filter: &SampleQueryFilter) -> AppResult<Vec<SampleItem>> {
    let conn = storage.lock_conn()?;

    let mut sql = String::from(
        "
        SELECT
            s.id, s.path, s.folder, s.file_name, s.format, s.size_bytes,
            s.duration_ms, s.sample_rate, s.channels, s.fingerprint,
            COALESCE(s.bpm_override, s.bpm) AS eff_bpm,
            COALESCE(s.key_override, s.musical_key) AS eff_key,
            COALESCE(s.genre_override, s.genre) AS eff_genre,
            COALESCE(s.subgenre_override, s.subgenre) AS eff_subgenre,
            COALESCE(s.instrument_override, s.instrument) AS eff_instrument,
            COALESCE(s.sample_type_override, s.sample_type) AS eff_type,
            CASE WHEN f.id IS NOT NULL THEN 1 ELSE 0 END AS is_fav
        FROM samples s
        LEFT JOIN favorites f ON f.env_type = 'sample_browser' AND f.item_path = s.path
        ",
    );

    let mut conditions: Vec<String> = Vec::new();
    let mut values: Vec<Value> = Vec::new();

    if let Some(q) = filter.search.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(fts_query) = build_fts_query(q) {
            conditions.push("s.id IN (SELECT rowid FROM samples_fts WHERE samples_fts MATCH ?)".into());
            values.push(Value::Text(fts_query));
        } else {
            conditions.push("LOWER(s.file_name) LIKE LOWER(?)".into());
            values.push(Value::Text(format!("%{q}%")));
        }
    }

    if let Some(folder) = filter.folder_prefix.as_deref().filter(|s| !s.is_empty()) {
        conditions.push("(s.folder = ? OR s.folder LIKE ?)".into());
        values.push(Value::Text(folder.to_string()));
        let sep = if folder.ends_with('\\') || folder.ends_with('/') {
            ""
        } else {
            "\\"
        };
        values.push(Value::Text(format!("{folder}{sep}%")));
    }

    if let Some(genre) = filter.genre.as_deref().filter(|s| !s.is_empty()) {
        conditions.push("LOWER(COALESCE(s.genre_override, s.genre, '')) = LOWER(?)".into());
        values.push(Value::Text(genre.to_string()));
    }

    if let Some(subgenre) = filter.subgenre.as_deref().filter(|s| !s.is_empty()) {
        conditions.push("LOWER(COALESCE(s.subgenre_override, s.subgenre, '')) = LOWER(?)".into());
        values.push(Value::Text(subgenre.to_string()));
    }

    if let Some(instrument) = filter.instrument.as_deref().filter(|s| !s.is_empty()) {
        conditions
            .push("LOWER(COALESCE(s.instrument_override, s.instrument, '')) = LOWER(?)".into());
        values.push(Value::Text(instrument.to_string()));
    }

    if let Some(stype) = filter.sample_type.as_deref().filter(|s| !s.is_empty()) {
        let lower_t = stype.to_ascii_lowercase();
        if lower_t == "loop" || lower_t == "loops" {
            conditions.push(
                "(LOWER(COALESCE(s.sample_type_override, s.sample_type, '')) IN ('loop', 'top loop') \
                 OR (COALESCE(s.sample_type_override, s.sample_type, '') = '' \
                     AND (s.duration_ms >= 3500 OR COALESCE(s.bpm_override, s.bpm) IS NOT NULL)))"
                    .into(),
            );
        } else if lower_t == "one-shot" || lower_t == "oneshot" || lower_t == "one-shots" {
            conditions.push(
                "(LOWER(COALESCE(s.sample_type_override, s.sample_type, '')) IN ('one-shot', 'oneshot') \
                 OR (COALESCE(s.sample_type_override, s.sample_type, '') = '' \
                     AND s.duration_ms > 0 AND s.duration_ms < 3500 \
                     AND COALESCE(s.bpm_override, s.bpm) IS NULL))"
                    .into(),
            );
        } else {
            conditions.push(
                "LOWER(COALESCE(s.sample_type_override, s.sample_type, '')) = LOWER(?)".into(),
            );
            values.push(Value::Text(stype.to_string()));
        }
    }

    if let Some(key) = filter.musical_key.as_deref().filter(|s| !s.is_empty()) {
        let variants = key_match_variants(key);
        let placeholders = vec!["?"; variants.len()].join(", ");
        conditions.push(format!(
            "REPLACE(LOWER(COALESCE(s.key_override, s.musical_key, '')), ' ', '') IN ({placeholders})"
        ));
        for v in variants {
            values.push(Value::Text(v));
        }
    }

    if let Some(min_bpm) = filter.bpm_min {
        conditions.push("COALESCE(s.bpm_override, s.bpm) >= ?".into());
        values.push(Value::Real(min_bpm));
    }

    if let Some(max_bpm) = filter.bpm_max {
        conditions.push("COALESCE(s.bpm_override, s.bpm) <= ?".into());
        values.push(Value::Real(max_bpm));
    }

    if filter.favorites_only {
        conditions.push("f.id IS NOT NULL".into());
    }

    if let Some(cat_id) = filter.category_id {
        // CTE recursiva: inclui a categoria selecionada e todos os seus descendentes
        // (ex.: Genero -> Cordas -> Bass) permitindo multipla alocacao sem copia fisica.
        conditions.push(
            "(
                EXISTS (
                    SELECT 1 FROM sample_categories sc
                    WHERE sc.sample_id = s.id
                      AND sc.category_id IN (
                          WITH RECURSIVE cat_tree(id) AS (
                              SELECT ?
                              UNION ALL
                              SELECT vc.id FROM virtual_categories vc
                              JOIN cat_tree ct ON vc.parent_id = ct.id
                          )
                          SELECT id FROM cat_tree
                      )
                )
                OR (
                    (SELECT kind FROM virtual_categories WHERE id = ?) IN ('instrument', 'sample_type')
                    AND (
                        LOWER(COALESCE(s.instrument_override, s.instrument, '')) IN (
                            WITH RECURSIVE cat_tree(id, name) AS (
                                SELECT id, name FROM virtual_categories WHERE id = ?
                                UNION ALL
                                SELECT vc.id, vc.name FROM virtual_categories vc
                                JOIN cat_tree ct ON vc.parent_id = ct.id
                            )
                            SELECT LOWER(name) FROM cat_tree
                        )
                        OR LOWER(COALESCE(s.sample_type_override, s.sample_type, '')) IN (
                            WITH RECURSIVE cat_tree(id, name) AS (
                                SELECT id, name FROM virtual_categories WHERE id = ?
                                UNION ALL
                                SELECT vc.id, vc.name FROM virtual_categories vc
                                JOIN cat_tree ct ON vc.parent_id = ct.id
                            )
                            SELECT LOWER(name) FROM cat_tree
                        )
                    )
                )
                OR (
                    (SELECT kind FROM virtual_categories WHERE id = ?) = 'genre'
                    AND LOWER(COALESCE(s.genre_override, s.genre, '')) = LOWER((SELECT name FROM virtual_categories WHERE id = ?))
                    AND (
                        (SELECT parent_id FROM virtual_categories WHERE id = ?) IS NULL
                        OR LOWER(COALESCE(s.instrument_override, s.instrument, '')) = LOWER(
                            COALESCE((SELECT p.name FROM virtual_categories p WHERE p.id = (SELECT parent_id FROM virtual_categories WHERE id = ?)), '')
                        )
                    )
                )
            )".into(),
        );
        for _ in 0..8 {
            values.push(Value::Integer(cat_id));
        }
    }

    if !conditions.is_empty() {
        sql.push_str(" WHERE ");
        sql.push_str(&conditions.join(" AND "));
    }

    sql.push_str(" ORDER BY s.file_name ASC");
    let limit = filter.limit.unwrap_or(500).min(5000) as i64;
    let offset = filter.offset.unwrap_or(0) as i64;
    sql.push_str(" LIMIT ? OFFSET ?");
    values.push(Value::Integer(limit));
    values.push(Value::Integer(offset));

    let mut stmt = conn.prepare(&sql)?;
    let mut items = stmt
        .query_map(rusqlite::params_from_iter(values.iter()), |row| {
            Ok(SampleItem {
                id: row.get(0)?,
                path: row.get(1)?,
                folder: row.get(2)?,
                file_name: row.get(3)?,
                format: row.get(4)?,
                size_bytes: row.get(5)?,
                duration_ms: row.get(6)?,
                sample_rate: row.get(7)?,
                channels: row.get(8)?,
                fingerprint: row.get(9)?,
                bpm: row.get(10)?,
                musical_key: row.get(11)?,
                genre: row.get(12)?,
                subgenre: row.get(13)?,
                instrument: row.get(14)?,
                sample_type: row.get(15)?,
                is_favorite: row.get::<_, i64>(16)? != 0,
                category_ids: Vec::new(),
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut cat_stmt =
        conn.prepare("SELECT category_id FROM sample_categories WHERE sample_id = ?1")?;
    for item in &mut items {
        let cats = cat_stmt
            .query_map(params![item.id], |r| r.get::<_, i64>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        item.category_ids = cats;
    }

    Ok(items)
}

fn build_fts_query(raw: &str) -> Option<String> {
    let tokens: Vec<String> = raw
        .split_whitespace()
        .map(|t| {
            t.chars()
                .filter(|c| c.is_alphanumeric() || *c == '_')
                .collect::<String>()
        })
        .filter(|t| !t.is_empty())
        .map(|t| format!("{t}*"))
        .collect();
    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" AND "))
    }
}

pub fn toggle_sample_favorite(storage: &Storage, sample_path: &str) -> AppResult<bool> {
    let conn = storage.lock_conn()?;
    let deleted = conn.execute(
        "DELETE FROM favorites WHERE env_type = 'sample_browser' AND item_path = ?1",
        params![sample_path],
    )?;
    if deleted > 0 {
        return Ok(false);
    }
    conn.execute(
        "INSERT INTO favorites (env_type, item_path, created_at) VALUES ('sample_browser', ?1, datetime('now'))",
        params![sample_path],
    )?;
    Ok(true)
}

pub fn create_virtual_category(
    storage: &Storage,
    name: &str,
    kind: &str,
    parent_id: Option<i64>,
) -> AppResult<VirtualCategory> {
    let clean = name.trim();
    if clean.is_empty() {
        return Err(AppError::Validation("Nome da categoria nao pode ser vazio".into()));
    }
    let valid_kinds = ["category", "genre", "subgenre", "instrument", "sample_type"];
    if !valid_kinds.contains(&kind) {
        return Err(AppError::Validation(format!("Tipo de categoria invalido: {kind}")));
    }

    let conn = storage.lock_conn()?;
    conn.execute(
        "INSERT INTO virtual_categories (parent_id, name, kind) VALUES (?1, ?2, ?3)",
        params![parent_id, clean, kind],
    )?;
    let id = conn.last_insert_rowid();
    Ok(VirtualCategory {
        id,
        parent_id,
        name: clean.to_string(),
        kind: kind.to_string(),
    })
}

pub fn rename_virtual_category(storage: &Storage, category_id: i64, new_name: &str) -> AppResult<()> {
    let clean = new_name.trim();
    if clean.is_empty() {
        return Err(AppError::Validation("Novo nome nao pode ser vazio".into()));
    }
    let conn = storage.lock_conn()?;
    conn.execute(
        "UPDATE virtual_categories SET name = ?2 WHERE id = ?1",
        params![category_id, clean],
    )?;
    Ok(())
}

pub fn delete_virtual_category(storage: &Storage, category_id: i64) -> AppResult<()> {
    let conn = storage.lock_conn()?;
    conn.execute(
        "DELETE FROM virtual_categories WHERE id = ?1",
        params![category_id],
    )?;
    Ok(())
}

pub fn list_virtual_categories(storage: &Storage) -> AppResult<Vec<VirtualCategory>> {
    let conn = storage.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT id, parent_id, name, kind FROM virtual_categories ORDER BY parent_id ASC NULLS FIRST, id ASC",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok(VirtualCategory {
                id: r.get(0)?,
                parent_id: r.get(1)?,
                name: r.get(2)?,
                kind: r.get(3)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Cria um genero virtual ja populado com subpastas musicais editaveis
/// (Drums -> Kick/Snare/Hi-Hat, Cordas -> Bass/Guitar/Violao, Teclas & Synth, Vocais & FX).
pub fn create_genre_with_subfolders(
    storage: &Storage,
    genre_name: &str,
) -> AppResult<VirtualCategory> {
    let clean = genre_name.trim();
    if clean.is_empty() {
        return Err(AppError::Validation("Nome do genero nao pode ser vazio".into()));
    }

    let mut conn = storage.lock_conn()?;
    let tx = conn.transaction()?;

    tx.execute(
        "INSERT INTO virtual_categories (parent_id, name, kind) VALUES (NULL, ?1, 'genre')",
        params![clean],
    )?;
    let genre_id = tx.last_insert_rowid();

    type SubGroup = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
    let template: &[SubGroup] = &[
        (
            "Drums",
            "category",
            &[
                ("Kick", "category"),
                ("Snare", "category"),
                ("Hi-Hat", "category"),
                ("Perc", "category"),
            ],
        ),
        (
            "Cordas",
            "category",
            &[
                ("Bass", "category"),
                ("Guitar", "category"),
                ("Violão", "category"),
            ],
        ),
        ("Teclas & Synth", "category", &[]),
        ("Vocais & FX", "category", &[]),
    ];

    for (grp_name, grp_kind, leaves) in template {
        tx.execute(
            "INSERT INTO virtual_categories (parent_id, name, kind) VALUES (?1, ?2, ?3)",
            params![genre_id, grp_name, grp_kind],
        )?;
        let grp_id = tx.last_insert_rowid();
        for (leaf_name, leaf_kind) in *leaves {
            tx.execute(
                "INSERT INTO virtual_categories (parent_id, name, kind) VALUES (?1, ?2, ?3)",
                params![grp_id, leaf_name, leaf_kind],
            )?;
        }
    }

    tx.commit()?;

    Ok(VirtualCategory {
        id: genre_id,
        parent_id: None,
        name: clean.to_string(),
        kind: "genre".to_string(),
    })
}

/// Remove um sample de uma categoria virtual especifica (sem alterar o arquivo original nem outras categorias).
pub fn unassign_category_from_sample(
    storage: &Storage,
    sample_id: i64,
    category_id: i64,
) -> AppResult<usize> {
    let conn = storage.lock_conn()?;
    let deleted = conn.execute(
        "DELETE FROM sample_categories WHERE sample_id = ?1 AND category_id = ?2",
        params![sample_id, category_id],
    )?;
    Ok(deleted)
}

/// Classificacao individual ou em lote em multiplas categorias virtuais (nao destrutivo).
pub fn assign_categories_batch(
    storage: &Storage,
    sample_ids: &[i64],
    category_ids: &[i64],
) -> AppResult<usize> {
    let mut conn = storage.lock_conn()?;
    let tx = conn.transaction()?;
    let mut count = 0usize;
    for &sid in sample_ids {
        for &cid in category_ids {
            count += tx.execute(
                "INSERT OR IGNORE INTO sample_categories (sample_id, category_id) VALUES (?1, ?2)",
                params![sid, cid],
            )?;
        }
    }
    tx.commit()?;
    Ok(count)
}

/// Correcao manual individual ou em lote de metadados (salva somente no SQLite, originais intocados).
pub fn update_metadata_overrides_batch(
    storage: &Storage,
    sample_ids: &[i64],
    patch: &SampleMetadataPatch,
) -> AppResult<usize> {
    let mut conn = storage.lock_conn()?;
    let tx = conn.transaction()?;
    let mut updated = 0usize;

    for &sid in sample_ids {
        if let Some(bpm) = patch.bpm {
            tx.execute(
                "UPDATE samples SET bpm_override = ?2 WHERE id = ?1",
                params![sid, bpm],
            )?;
        }
        if let Some(ref key) = patch.musical_key {
            tx.execute(
                "UPDATE samples SET key_override = ?2 WHERE id = ?1",
                params![sid, key],
            )?;
        }
        if let Some(ref genre) = patch.genre {
            tx.execute(
                "UPDATE samples SET genre_override = ?2 WHERE id = ?1",
                params![sid, genre],
            )?;
        }
        if let Some(ref subgenre) = patch.subgenre {
            tx.execute(
                "UPDATE samples SET subgenre_override = ?2 WHERE id = ?1",
                params![sid, subgenre],
            )?;
        }
        if let Some(ref instrument) = patch.instrument {
            tx.execute(
                "UPDATE samples SET instrument_override = ?2 WHERE id = ?1",
                params![sid, instrument],
            )?;
        }
        if let Some(ref sample_type) = patch.sample_type {
            tx.execute(
                "UPDATE samples SET sample_type_override = ?2 WHERE id = ?1",
                params![sid, sample_type],
            )?;
        }
        updated += 1;
    }

    tx.commit()?;
    Ok(updated)
}

fn key_match_variants(raw: &str) -> Vec<String> {
    let cleaned = raw.trim().replace(' ', "").to_ascii_lowercase();
    let (root, is_minor) = if let Some(r) = cleaned.strip_suffix("min") {
        (r.to_string(), true)
    } else if let Some(r) = cleaned.strip_suffix("minor") {
        (r.to_string(), true)
    } else if let Some(r) = cleaned.strip_suffix('m') {
        (r.to_string(), true)
    } else if let Some(r) = cleaned.strip_suffix("maj") {
        (r.to_string(), false)
    } else if let Some(r) = cleaned.strip_suffix("major") {
        (r.to_string(), false)
    } else {
        (cleaned.clone(), false)
    };

    let enharmonic = match root.as_str() {
        "c#" => Some("db"),
        "db" => Some("c#"),
        "d#" => Some("eb"),
        "eb" => Some("d#"),
        "f#" => Some("gb"),
        "gb" => Some("f#"),
        "g#" => Some("ab"),
        "ab" => Some("g#"),
        "a#" => Some("bb"),
        "bb" => Some("a#"),
        _ => None,
    };

    let mut out = Vec::new();
    let mut push_root = |r: &str| {
        if is_minor {
            out.push(format!("{r}m"));
            out.push(format!("{r}min"));
            out.push(format!("{r}minor"));
        } else {
            out.push(r.to_string());
            out.push(format!("{r}maj"));
            out.push(format!("{r}major"));
        }
    };

    push_root(&root);
    if let Some(alt) = enharmonic {
        push_root(alt);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample_browser::scanner::scan_sample_folder;
    use crate::shared::audio_engine::decoder::encode_wav_pcm16;
    use tempfile::tempdir;

    #[test]
    fn fts_search_filters_favorites_virtual_categories_and_batch_overrides() {
        let dir = tempdir().expect("tempdir");
        let storage = Storage::open(&dir.path().join("seroma.db")).expect("db");

        let lib = dir.path().join("SoulPack");
        std::fs::create_dir_all(&lib).expect("dir");
        let p1 = lib.join("Groove_Bass_118bpm_Fm_Loop.wav");
        let p2 = lib.join("Punchy_Kick_124bpm_OneShot.wav");
        let bytes1 = encode_wav_pcm16(&vec![0.2; 4410], 44_100, 1);
        let bytes2 = encode_wav_pcm16(&vec![0.3; 4410], 44_100, 1);
        std::fs::write(&p1, &bytes1).expect("p1");
        std::fs::write(&p2, &bytes2).expect("p2");

        scan_sample_folder(&storage, &lib).expect("scan");

        // Busca FTS5
        let found = query_samples(
            &storage,
            &SampleQueryFilter {
                search: Some("Groove".into()),
                ..Default::default()
            },
        )
        .expect("search");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].bpm, Some(118.0));
        assert_eq!(found[0].musical_key.as_deref(), Some("Fm"));

        // Favorito
        let fav = toggle_sample_favorite(&storage, &found[0].path).expect("fav");
        assert!(fav);
        let favs = query_samples(
            &storage,
            &SampleQueryFilter {
                favorites_only: true,
                ..Default::default()
            },
        )
        .expect("favs");
        assert_eq!(favs.len(), 1);

        // Categorias virtuais hierarquicas e classificacao em lote
        let parent = create_virtual_category(&storage, "Favoritos de Palco", "category", None)
            .expect("parent cat");
        let sub = create_virtual_category(&storage, "Tim Maia Vibes", "category", Some(parent.id))
            .expect("sub cat");

        let all = query_samples(&storage, &SampleQueryFilter::default()).expect("all");
        let ids: Vec<i64> = all.iter().map(|s| s.id).collect();
        assign_categories_batch(&storage, &ids, &[parent.id, sub.id]).expect("batch assign");

        update_metadata_overrides_batch(
            &storage,
            &[ids[0]],
            &SampleMetadataPatch {
                genre: Some("MPB".into()),
                bpm: Some(120.0),
                ..Default::default()
            },
        )
        .expect("override");

        let by_cat = query_samples(
            &storage,
            &SampleQueryFilter {
                category_id: Some(sub.id),
                genre: Some("MPB".into()),
                ..Default::default()
            },
        )
        .expect("by cat");
        assert_eq!(by_cat.len(), 1);
        assert_eq!(by_cat[0].bpm, Some(120.0));
        assert_eq!(by_cat[0].category_ids.len(), 2);

        // Originais 100% intactos
        assert_eq!(std::fs::read(&p1).expect("read p1"), bytes1);
        assert_eq!(std::fs::read(&p2).expect("read p2"), bytes2);
    }

    #[test]
    fn default_musical_folders_v004_filter_drums_and_cordas_families() {
        let dir = tempdir().expect("tempdir");
        let storage = Storage::open(&dir.path().join("seroma.db")).expect("db");

        let cats = list_virtual_categories(&storage).expect("seed cats");
        let drums = cats.iter().find(|c| c.name == "Drums").expect("Drums seed");
        let kick = cats.iter().find(|c| c.name == "Kick").expect("Kick seed");
        let snare = cats.iter().find(|c| c.name == "Snare").expect("Snare seed");
        let cordas = cats.iter().find(|c| c.name == "Cordas").expect("Cordas seed");
        let guitar = cats.iter().find(|c| c.name == "Guitar").expect("Guitar seed");
        let bass = cats.iter().find(|c| c.name == "Bass").expect("Bass seed");
        let violao = cats.iter().find(|c| c.name == "Violão").expect("Violão seed");
        assert_eq!(kick.parent_id, Some(drums.id));
        assert_eq!(snare.parent_id, Some(drums.id));
        assert_eq!(guitar.parent_id, Some(cordas.id));
        assert_eq!(bass.parent_id, Some(cordas.id));
        assert_eq!(violao.parent_id, Some(cordas.id));

        let lib = dir.path().join("Kit");
        std::fs::create_dir_all(&lib).expect("kit dir");
        std::fs::write(
            lib.join("808_Kick_Punch.wav"),
            encode_wav_pcm16(&vec![0.3; 2205], 44_100, 1),
        )
        .expect("kick");
        std::fs::write(
            lib.join("Funk_Snare_Dry.wav"),
            encode_wav_pcm16(&vec![0.3; 2205], 44_100, 1),
        )
        .expect("snare");
        std::fs::write(
            lib.join("Soul_Guitar_Chords.wav"),
            encode_wav_pcm16(&vec![0.3; 2205], 44_100, 1),
        )
        .expect("guitar");
        std::fs::write(
            lib.join("Bossa_Violao_Nylon.wav"),
            encode_wav_pcm16(&vec![0.3; 2205], 44_100, 1),
        )
        .expect("violao");
        scan_sample_folder(&storage, &lib).expect("scan");

        let kicks = query_samples(
            &storage,
            &SampleQueryFilter {
                category_id: Some(kick.id),
                ..Default::default()
            },
        )
        .expect("kicks");
        assert_eq!(kicks.len(), 1);

        let all_drums = query_samples(
            &storage,
            &SampleQueryFilter {
                category_id: Some(drums.id),
                ..Default::default()
            },
        )
        .expect("drums");
        assert_eq!(all_drums.len(), 2);

        let all_cordas = query_samples(
            &storage,
            &SampleQueryFilter {
                category_id: Some(cordas.id),
                ..Default::default()
            },
        )
        .expect("cordas");
        assert_eq!(all_cordas.len(), 2);

        let violoes = query_samples(
            &storage,
            &SampleQueryFilter {
                category_id: Some(violao.id),
                ..Default::default()
            },
        )
        .expect("violao");
        assert_eq!(violoes.len(), 1);

        // Genero com subpastas + mesmo sample presente em multiplos lugares sem copia fisica
        let soul_genre = create_genre_with_subfolders(&storage, "Soul").expect("genre pack");
        let funk_genre = create_genre_with_subfolders(&storage, "Funk").expect("funk pack");
        let all_cats = list_virtual_categories(&storage).expect("all cats");
        let soul_cordas = all_cats
            .iter()
            .find(|c| c.parent_id == Some(soul_genre.id) && c.name == "Cordas")
            .expect("soul cordas");
        let soul_guitar = all_cats
            .iter()
            .find(|c| c.parent_id == Some(soul_cordas.id) && c.name == "Guitar")
            .expect("soul guitar");
        let funk_cordas = all_cats
            .iter()
            .find(|c| c.parent_id == Some(funk_genre.id) && c.name == "Cordas")
            .expect("funk cordas");
        let funk_guitar = all_cats
            .iter()
            .find(|c| c.parent_id == Some(funk_cordas.id) && c.name == "Guitar")
            .expect("funk guitar");

        let g_id = violoes[0].id;
        assign_categories_batch(&storage, &[g_id], &[soul_guitar.id, funk_guitar.id])
            .expect("multi-place assign");

        // Aparece tanto em Soul quanto em Funk (via CTE recursiva!) sem duplicar arquivo
        let in_soul = query_samples(
            &storage,
            &SampleQueryFilter {
                category_id: Some(soul_genre.id),
                ..Default::default()
            },
        )
        .expect("in soul");
        assert!(in_soul.iter().any(|s| s.id == g_id));

        let in_funk = query_samples(
            &storage,
            &SampleQueryFilter {
                category_id: Some(funk_genre.id),
                ..Default::default()
            },
        )
        .expect("in funk");
        assert!(in_funk.iter().any(|s| s.id == g_id));

        // Remover apenas de Funk preserva em Soul
        unassign_category_from_sample(&storage, g_id, funk_guitar.id).expect("unassign funk");
        let in_funk_after = query_samples(
            &storage,
            &SampleQueryFilter {
                category_id: Some(funk_guitar.id),
                ..Default::default()
            },
        )
        .expect("in funk after");
        assert!(in_funk_after.is_empty());

        // Subpasta de genero dentro de um elemento (ex.: Kick -> Funk) filtra combinando ambos
        let kick_funk =
            create_virtual_category(&storage, "Funk", "genre", Some(kick.id)).expect("kick funk");
        std::fs::write(
            lib.join("Funk_Kick_118.wav"),
            encode_wav_pcm16(&vec![0.3; 2205], 44_100, 1),
        )
        .expect("funk kick");
        scan_sample_folder(&storage, &lib).expect("rescan");
        let only_funk_kicks = query_samples(
            &storage,
            &SampleQueryFilter {
                category_id: Some(kick_funk.id),
                ..Default::default()
            },
        )
        .expect("kick funk query");
        assert_eq!(only_funk_kicks.len(), 1);
        assert_eq!(only_funk_kicks[0].file_name, "Funk_Kick_118.wav");

        // Filtro por tipo (Loop vs One-Shot), faixa de BPM e grade de tonalidades (com enarmonicos)
        std::fs::write(
            lib.join("Pad_Retro_104_Dbm_Loop.wav"),
            encode_wav_pcm16(&vec![0.2; 44_100 * 4], 44_100, 1),
        )
        .expect("loop pad");
        std::fs::write(
            lib.join("Hit_Short_C.wav"),
            encode_wav_pcm16(&vec![0.5; 4410], 44_100, 1),
        )
        .expect("short hit");
        scan_sample_folder(&storage, &lib).expect("rescan 2");

        let csharp_minor = query_samples(
            &storage,
            &SampleQueryFilter {
                musical_key: Some("C#m".into()),
                bpm_min: Some(100.0),
                bpm_max: Some(110.0),
                sample_type: Some("Loop".into()),
                ..Default::default()
            },
        )
        .expect("c#m loop");
        assert_eq!(csharp_minor.len(), 1);
        assert_eq!(csharp_minor[0].file_name, "Pad_Retro_104_Dbm_Loop.wav");

        let one_shots = query_samples(
            &storage,
            &SampleQueryFilter {
                sample_type: Some("One-Shot".into()),
                musical_key: Some("C".into()),
                ..Default::default()
            },
        )
        .expect("one shots C");
        assert!(one_shots.iter().any(|s| s.file_name == "Hit_Short_C.wav"));
    }
}
