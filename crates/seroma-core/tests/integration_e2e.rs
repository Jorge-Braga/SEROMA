use std::time::Instant;

use seroma_core::midi_explorer::editor::{
    load_midi_draft, save_midi_draft, MidiEditorSession, QuantizeGrid, QuantizeTransform,
    TransposeTransform,
};
use seroma_core::midi_explorer::model::{InternalInstrument, MidiDocument, MidiNote, MidiTrack};
use seroma_core::midi_explorer::parser::write_smf;
use seroma_core::midi_explorer::synth::render_midi_document_to_stereo;
use seroma_core::midi_explorer::versioning::group_midi_versions;
use seroma_core::sample_browser::catalog::{
    assign_categories_batch, create_virtual_category, query_samples, toggle_sample_favorite,
    update_metadata_overrides_batch, SampleMetadataPatch, SampleQueryFilter,
};
use seroma_core::sample_browser::player::SampleBrowserPlayer;
use seroma_core::sample_browser::scanner::scan_sample_folder;
use seroma_core::sample_browser::waveform::{
    get_or_compute_waveform, DETAIL_WAVEFORM_BUCKETS, MINI_WAVEFORM_BUCKETS,
};
use seroma_core::shared::audio_engine::decoder::encode_wav_pcm16;
use seroma_core::shared::audio_engine::AudioEngine;
use seroma_core::shared::contracts::{EnvironmentId, SessionState};
use seroma_core::shared::os_bridge::temp_manager::SessionTempManager;
use seroma_core::shared::storage::Storage;
use sha2::{Digest, Sha256};
use tempfile::tempdir;

fn sha256_file(path: &std::path::Path) -> String {
    let data = std::fs::read(path).expect("read for sha256");
    hex::encode(Sha256::digest(&data))
}

#[test]
fn end_to_end_preserves_originals_meets_latency_and_recovers_session_with_backup() {
    let workspace = tempdir().expect("workspace");
    let db_path = workspace.path().join("data").join("seroma.db");
    let backup_dir = workspace.path().join("backups");
    let storage = Storage::open(&db_path).expect("open db");

    // 1. Cria biblioteca com 120 samples WAV sinteticos em subpastas (benchmark + integridade)
    let samples_root = workspace.path().join("Library").join("Samples");
    let drums_dir = samples_root.join("Funk").join("Drums");
    let bass_dir = samples_root.join("Soul").join("Bass");
    std::fs::create_dir_all(&drums_dir).expect("drums");
    std::fs::create_dir_all(&bass_dir).expect("bass");

    let wav_payload = encode_wav_pcm16(&vec![0.35f32; 4410], 44_100, 1);
    let mut tracked_hashes = Vec::new();
    for i in 0..60 {
        let p_drum = drums_dir.join(format!("Kick_{i:03}_124bpm_OneShot.wav"));
        let p_bass = bass_dir.join(format!("TimBass_{i:03}_118bpm_Fm_Loop.wav"));
        std::fs::write(&p_drum, &wav_payload).expect("write drum");
        std::fs::write(&p_bass, &wav_payload).expect("write bass");
        if i < 5 {
            tracked_hashes.push((p_drum.clone(), sha256_file(&p_drum)));
            tracked_hashes.push((p_bass.clone(), sha256_file(&p_bass)));
        }
    }

    let scan_start = Instant::now();
    let report = scan_sample_folder(&storage, &samples_root).expect("scan 120 samples");
    let scan_elapsed = scan_start.elapsed();
    assert_eq!(report.total_found, 120);
    assert_eq!(report.inserted, 120);
    assert!(
        scan_elapsed.as_secs() < 10,
        "Scan de 120 samples demorou demais: {:?}",
        scan_elapsed
    );

    // 2. Busca FTS5, favoritos, categorias virtuais em lote, cache de waveform e Modo A + BPM stretch
    let bass_results = query_samples(
        &storage,
        &SampleQueryFilter {
            search: Some("TimBass".into()),
            genre: Some("Soul".into()),
            ..Default::default()
        },
    )
    .expect("query bass");
    assert_eq!(bass_results.len(), 60);

    let first_sample = &bass_results[0];
    assert!(toggle_sample_favorite(&storage, &first_sample.path).expect("fav"));
    let cat = create_virtual_category(&storage, "Sessao Tim Maia", "category", None).expect("cat");
    assign_categories_batch(&storage, &[first_sample.id], &[cat.id]).expect("assign");
    update_metadata_overrides_batch(
        &storage,
        &[first_sample.id],
        &SampleMetadataPatch {
            bpm: Some(116.0),
            ..Default::default()
        },
    )
    .expect("override");

    let mini = get_or_compute_waveform(
        &storage,
        first_sample.id,
        std::path::Path::new(&first_sample.path),
        &first_sample.fingerprint,
        MINI_WAVEFORM_BUCKETS,
    )
    .expect("mini wf");
    let detail = get_or_compute_waveform(
        &storage,
        first_sample.id,
        std::path::Path::new(&first_sample.path),
        &first_sample.fingerprint,
        DETAIL_WAVEFORM_BUCKETS,
    )
    .expect("detail wf");
    assert_eq!(mini.peaks.len(), MINI_WAVEFORM_BUCKETS);
    assert_eq!(detail.peaks.len(), DETAIL_WAVEFORM_BUCKETS);

    let engine = AudioEngine::new_headless(48_000);
    let mut player = SampleBrowserPlayer::default();
    player
        .play_with_manual_bpm(
            &engine,
            0,
            std::path::Path::new(&first_sample.path),
            116.0,
            124.0,
        )
        .expect("play with bpm stretch");
    let metrics = engine.metrics().expect("metrics");
    assert!(metrics.is_playing);
    assert!(metrics.last_trigger_latency_ms < 100.0);

    // 3. Fluxo completo MIDI Explorer: multipista, 5 instrumentos, edicao, staging DAW, versionamento
    let midi_dir = workspace.path().join("Library").join("MIDI");
    std::fs::create_dir_all(&midi_dir).expect("midi dir");
    let midi_orig = midi_dir.join("Progressao.mid");
    let doc = MidiDocument {
        source_path: Some(midi_orig.to_string_lossy().to_string()),
        ppqn: 480,
        bpm: 112.0,
        time_sig_num: 4,
        time_sig_den: 4,
        tracks: vec![MidiTrack {
            index: 0,
            name: "Piano Soul".into(),
            channel: 0,
            instrument: InternalInstrument::Piano,
            muted: false,
            solo: false,
            notes: vec![MidiNote {
                id: 1,
                pitch: 60,
                start_tick: 10,
                duration_ticks: 480,
                velocity: 100,
                channel: 0,
            }],
        }],
    };
    std::fs::write(&midi_orig, write_smf(&doc)).expect("write orig midi");
    let orig_midi_hash = sha256_file(&midi_orig);

    let mut editor = MidiEditorSession::open_file(&midi_orig).expect("open midi");
    editor
        .apply_transform(
            Some(0),
            None,
            &QuantizeTransform {
                grid: QuantizeGrid::Sixteenth,
                strength: 1.0,
            },
        )
        .expect("quantize");
    editor
        .apply_transform(Some(0), None, &TransposeTransform { semitones: 5 })
        .expect("transpose");

    let rendered = render_midi_document_to_stereo(editor.document(), 48_000);
    assert!(rendered.iter().any(|&v| v.abs() > 0.05));

    let temp_mgr = SessionTempManager::new_in(workspace.path()).expect("temp mgr");
    let staged = editor.stage_export_for_daw(&temp_mgr).expect("stage");
    assert!(staged.exists());
    assert!(editor.snapshot().offer_save_after_export);

    save_midi_draft(&storage, editor.document()).expect("save draft");
    let saved_v0 = editor.save_new_version().expect("save v0");
    let saved_v1 = editor.save_new_version().expect("save v1");
    assert_eq!(
        saved_v0.file_name().and_then(|n| n.to_str()),
        Some("Progressao edit.mid")
    );
    assert_eq!(
        saved_v1.file_name().and_then(|n| n.to_str()),
        Some("Progressao edit 01.mid")
    );

    let grouped = group_midi_versions(&[midi_orig.clone(), saved_v0, saved_v1]);
    assert_eq!(grouped.len(), 1);
    assert_eq!(grouped[0].total_versions, 3);

    // 4. Backup rotativo consistente + recuperacao de sessao e rascunho
    let sess = SessionState {
        active_environment: EnvironmentId::MidiExplorer,
        sample_sidebar_width: 300,
        sample_inspector_height: 210,
        midi_sidebar_width: 290,
        last_sample_folder: Some(samples_root.to_string_lossy().to_string()),
        last_midi_folder: Some(midi_dir.to_string_lossy().to_string()),
        midi_group_versions: true,
        language: "pt".to_string(),
    };
    storage.save_session(&sess).expect("save session");
    let backup_path = storage.create_safe_backup(&backup_dir, 3).expect("backup");
    assert!(backup_path.exists());

    let reopened_backup = Storage::open(&backup_path).expect("open backup");
    let restored_sess = reopened_backup.load_session().expect("load from backup");
    assert_eq!(restored_sess.active_environment, EnvironmentId::MidiExplorer);
    assert!(restored_sess.midi_group_versions);
    let restored_draft = load_midi_draft(&reopened_backup, &midi_orig.to_string_lossy())
        .expect("load draft from backup");
    assert!(restored_draft.is_some());

    // 5. Prova absoluta SHA-256: NENHUM arquivo original (sample ou MIDI) foi modificado
    for (p, expected_hash) in tracked_hashes {
        assert_eq!(sha256_file(&p), expected_hash, "Sample original alterado!");
    }
    assert_eq!(
        sha256_file(&midi_orig),
        orig_midi_hash,
        "MIDI original alterado!"
    );

    temp_mgr.cleanup().expect("cleanup temp");
}
