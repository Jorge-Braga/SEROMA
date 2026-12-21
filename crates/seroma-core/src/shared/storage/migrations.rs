use rusqlite::Connection;

use crate::shared::error::AppResult;

pub const LATEST_SCHEMA_VERSION: i64 = 5;

pub fn run_migrations(conn: &mut Connection) -> AppResult<i64> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            applied_at TEXT NOT NULL
        );
        ",
    )?;

    let current: i64 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;

    if current < 1 {
        let tx = conn.transaction()?;
        tx.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS app_session (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS library_roots (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                env_type TEXT NOT NULL CHECK (env_type IN ('sample_browser', 'midi_explorer')),
                path TEXT NOT NULL UNIQUE,
                added_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS virtual_categories (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                parent_id INTEGER NULL REFERENCES virtual_categories(id) ON DELETE CASCADE,
                name TEXT NOT NULL,
                kind TEXT NOT NULL CHECK (kind IN ('category', 'genre', 'subgenre', 'instrument', 'sample_type'))
            );

            CREATE TABLE IF NOT EXISTS favorites (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                env_type TEXT NOT NULL CHECK (env_type IN ('sample_browser', 'midi_explorer')),
                item_path TEXT NOT NULL UNIQUE,
                created_at TEXT NOT NULL
            );

            INSERT INTO schema_migrations (version, applied_at)
            VALUES (1, datetime('now'));
            ",
        )?;
        tx.commit()?;
    }

    if current < 2 {
        let tx = conn.transaction()?;
        tx.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS samples (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                path TEXT NOT NULL UNIQUE,
                folder TEXT NOT NULL,
                file_name TEXT NOT NULL,
                format TEXT NOT NULL,
                size_bytes INTEGER NOT NULL,
                mtime_secs INTEGER NOT NULL,
                fingerprint TEXT NOT NULL,
                duration_ms INTEGER NOT NULL DEFAULT 0,
                sample_rate INTEGER NOT NULL DEFAULT 0,
                channels INTEGER NOT NULL DEFAULT 0,
                bpm REAL NULL,
                musical_key TEXT NULL,
                genre TEXT NULL,
                subgenre TEXT NULL,
                instrument TEXT NULL,
                sample_type TEXT NULL,
                bpm_override REAL NULL,
                key_override TEXT NULL,
                genre_override TEXT NULL,
                subgenre_override TEXT NULL,
                instrument_override TEXT NULL,
                sample_type_override TEXT NULL,
                indexed_at TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_samples_folder ON samples(folder);
            CREATE INDEX IF NOT EXISTS idx_samples_fingerprint ON samples(fingerprint);
            CREATE INDEX IF NOT EXISTS idx_samples_bpm ON samples(bpm, bpm_override);

            CREATE TABLE IF NOT EXISTS waveform_cache (
                sample_id INTEGER NOT NULL REFERENCES samples(id) ON DELETE CASCADE,
                buckets INTEGER NOT NULL,
                fingerprint TEXT NOT NULL,
                peaks_blob BLOB NOT NULL,
                updated_at TEXT NOT NULL,
                PRIMARY KEY (sample_id, buckets)
            );

            CREATE TABLE IF NOT EXISTS sample_categories (
                sample_id INTEGER NOT NULL REFERENCES samples(id) ON DELETE CASCADE,
                category_id INTEGER NOT NULL REFERENCES virtual_categories(id) ON DELETE CASCADE,
                PRIMARY KEY (sample_id, category_id)
            );

            CREATE VIRTUAL TABLE IF NOT EXISTS samples_fts USING fts5(
                file_name,
                folder,
                genre,
                subgenre,
                instrument,
                sample_type,
                musical_key,
                content='samples',
                content_rowid='id'
            );

            CREATE TRIGGER IF NOT EXISTS samples_ai AFTER INSERT ON samples BEGIN
                INSERT INTO samples_fts(rowid, file_name, folder, genre, subgenre, instrument, sample_type, musical_key)
                VALUES (
                    new.id,
                    new.file_name,
                    new.folder,
                    COALESCE(new.genre_override, new.genre, ''),
                    COALESCE(new.subgenre_override, new.subgenre, ''),
                    COALESCE(new.instrument_override, new.instrument, ''),
                    COALESCE(new.sample_type_override, new.sample_type, ''),
                    COALESCE(new.key_override, new.musical_key, '')
                );
            END;

            CREATE TRIGGER IF NOT EXISTS samples_ad AFTER DELETE ON samples BEGIN
                INSERT INTO samples_fts(samples_fts, rowid, file_name, folder, genre, subgenre, instrument, sample_type, musical_key)
                VALUES (
                    'delete',
                    old.id,
                    old.file_name,
                    old.folder,
                    COALESCE(old.genre_override, old.genre, ''),
                    COALESCE(old.subgenre_override, old.subgenre, ''),
                    COALESCE(old.instrument_override, old.instrument, ''),
                    COALESCE(old.sample_type_override, old.sample_type, ''),
                    COALESCE(old.key_override, old.musical_key, '')
                );
            END;

            CREATE TRIGGER IF NOT EXISTS samples_au AFTER UPDATE ON samples BEGIN
                INSERT INTO samples_fts(samples_fts, rowid, file_name, folder, genre, subgenre, instrument, sample_type, musical_key)
                VALUES (
                    'delete',
                    old.id,
                    old.file_name,
                    old.folder,
                    COALESCE(old.genre_override, old.genre, ''),
                    COALESCE(old.subgenre_override, old.subgenre, ''),
                    COALESCE(old.instrument_override, old.instrument, ''),
                    COALESCE(old.sample_type_override, old.sample_type, ''),
                    COALESCE(old.key_override, old.musical_key, '')
                );
                INSERT INTO samples_fts(rowid, file_name, folder, genre, subgenre, instrument, sample_type, musical_key)
                VALUES (
                    new.id,
                    new.file_name,
                    new.folder,
                    COALESCE(new.genre_override, new.genre, ''),
                    COALESCE(new.subgenre_override, new.subgenre, ''),
                    COALESCE(new.instrument_override, new.instrument, ''),
                    COALESCE(new.sample_type_override, new.sample_type, ''),
                    COALESCE(new.key_override, new.musical_key, '')
                );
            END;

            CREATE TABLE IF NOT EXISTS midi_drafts (
                source_path TEXT PRIMARY KEY,
                draft_json TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            INSERT INTO schema_migrations (version, applied_at)
            VALUES (2, datetime('now'));
            ",
        )?;
        tx.commit()?;
    }

    if current < 3 {
        let tx = conn.transaction()?;
        let existing_count: i64 = tx.query_row(
            "SELECT COUNT(*) FROM virtual_categories",
            [],
            |row| row.get(0),
        )?;

        if existing_count == 0 {
            tx.execute(
                "INSERT INTO virtual_categories (parent_id, name, kind) VALUES (NULL, 'Drums', 'instrument')",
                [],
            )?;
            let drums_id = tx.last_insert_rowid();

            for sub in ["Kick", "Snare", "Hi-Hat", "Clap", "Perc", "Drum Loops"] {
                tx.execute(
                    "INSERT INTO virtual_categories (parent_id, name, kind) VALUES (?1, ?2, 'instrument')",
                    rusqlite::params![drums_id, sub],
                )?;
            }

            let top_instruments = [
                ("Bass", "instrument"),
                ("Guitar", "instrument"),
                ("Piano / Keys", "instrument"),
                ("Synth", "instrument"),
                ("Brass / Horns", "instrument"),
                ("Vocals", "instrument"),
                ("FX", "sample_type"),
            ];
            for (name, kind) in top_instruments {
                tx.execute(
                    "INSERT INTO virtual_categories (parent_id, name, kind) VALUES (NULL, ?1, ?2)",
                    rusqlite::params![name, kind],
                )?;
            }
        }

        tx.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (3, datetime('now'))",
            [],
        )?;
        tx.commit()?;
    }

    if current < 4 {
        let tx = conn.transaction()?;
        let has_manual_assignments: i64 = tx.query_row(
            "SELECT COUNT(*) FROM sample_categories",
            [],
            |row| row.get(0),
        )?;

        if has_manual_assignments == 0 {
            tx.execute("DELETE FROM virtual_categories", [])?;

            type CategoryEntry = (&'static str, &'static str);
            type FamilySeed = (&'static str, &'static str, &'static [CategoryEntry]);

            let families: &[FamilySeed] = &[
                (
                    "Drums",
                    "instrument",
                    &[
                        ("Kick", "instrument"),
                        ("Snare", "instrument"),
                        ("Hi-Hat", "instrument"),
                        ("Clap", "instrument"),
                        ("Perc", "instrument"),
                        ("Drum Loops", "sample_type"),
                    ],
                ),
                (
                    "Cordas",
                    "instrument",
                    &[
                        ("Bass", "instrument"),
                        ("Guitar", "instrument"),
                        ("Violão", "instrument"),
                        ("Strings", "instrument"),
                    ],
                ),
                (
                    "Teclas & Synth",
                    "instrument",
                    &[
                        ("Piano / Rhodes", "instrument"),
                        ("Synth", "instrument"),
                        ("Organ", "instrument"),
                    ],
                ),
                (
                    "Metais & Sopros",
                    "instrument",
                    &[
                        ("Brass / Horns", "instrument"),
                        ("Sax / Flute", "instrument"),
                    ],
                ),
                (
                    "Vocais & FX",
                    "sample_type",
                    &[("Vocals", "instrument"), ("FX", "sample_type")],
                ),
            ];

            for (family_name, family_kind, children) in families {
                tx.execute(
                    "INSERT INTO virtual_categories (parent_id, name, kind) VALUES (NULL, ?1, ?2)",
                    rusqlite::params![family_name, family_kind],
                )?;
                let parent_id = tx.last_insert_rowid();
                for (child_name, child_kind) in *children {
                    tx.execute(
                        "INSERT INTO virtual_categories (parent_id, name, kind) VALUES (?1, ?2, ?3)",
                        rusqlite::params![parent_id, child_name, child_kind],
                    )?;
                }
            }
        }

        tx.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (4, datetime('now'))",
            [],
        )?;
        tx.commit()?;
    }

    if current < 5 {
        let tx = conn.transaction()?;
        tx.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS midi_files (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                path TEXT NOT NULL UNIQUE,
                folder TEXT NOT NULL,
                file_name TEXT NOT NULL,
                root_name TEXT NOT NULL,
                bpm REAL NULL,
                musical_key TEXT NULL,
                mtime_secs INTEGER NOT NULL DEFAULT 0,
                indexed_at TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_midi_files_folder ON midi_files(folder);
            CREATE INDEX IF NOT EXISTS idx_midi_files_bpm ON midi_files(bpm);
            CREATE INDEX IF NOT EXISTS idx_midi_files_key ON midi_files(musical_key);

            CREATE VIRTUAL TABLE IF NOT EXISTS midi_files_fts USING fts5(
                file_name,
                folder,
                musical_key,
                content='midi_files',
                content_rowid='id'
            );

            CREATE TRIGGER IF NOT EXISTS midi_files_ai AFTER INSERT ON midi_files BEGIN
                INSERT INTO midi_files_fts(rowid, file_name, folder, musical_key)
                VALUES (
                    new.id,
                    new.file_name,
                    new.folder,
                    COALESCE(new.musical_key, '')
                );
            END;

            CREATE TRIGGER IF NOT EXISTS midi_files_ad AFTER DELETE ON midi_files BEGIN
                INSERT INTO midi_files_fts(midi_files_fts, rowid, file_name, folder, musical_key)
                VALUES (
                    'delete',
                    old.id,
                    old.file_name,
                    old.folder,
                    COALESCE(old.musical_key, '')
                );
            END;

            CREATE TRIGGER IF NOT EXISTS midi_files_au AFTER UPDATE ON midi_files BEGIN
                INSERT INTO midi_files_fts(midi_files_fts, rowid, file_name, folder, musical_key)
                VALUES (
                    'delete',
                    old.id,
                    old.file_name,
                    old.folder,
                    COALESCE(old.musical_key, '')
                );
                INSERT INTO midi_files_fts(rowid, file_name, folder, musical_key)
                VALUES (
                    new.id,
                    new.file_name,
                    new.folder,
                    COALESCE(new.musical_key, '')
                );
            END;

            INSERT INTO schema_migrations (version, applied_at)
            VALUES (5, datetime('now'));
            ",
        )?;
        tx.commit()?;
    }

    let updated: i64 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;
    Ok(updated)
}
