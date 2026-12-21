use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::shared::error::{AppError, AppResult};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DragOutcome {
    Copied,
    Moved,
    Linked,
    Cancelled,
}

/// Inicia operacao nativa de drag-and-drop de arquivo para DAWs (Ableton Live, FL Studio, etc.).
/// IMPORTANTE no Windows: deve ser invocado na Main UI Thread (STA) da janela que detem o mouse.
pub fn start_native_file_drag(path: &Path) -> AppResult<DragOutcome> {
    if !path.exists() {
        return Err(AppError::Validation(format!(
            "Arquivo para arraste nao encontrado: {}",
            path.display()
        )));
    }
    platform::start_drag_impl(path)
}

#[cfg(windows)]
mod platform {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    use windows_core::{implement, BOOL, HRESULT, PCWSTR};
    use windows::Win32::Foundation::{
        DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, HWND, S_OK,
    };
    use windows::Win32::System::Com::{CoTaskMemFree, IDataObject};
    use windows::Win32::System::Ole::{
        DoDragDrop, IDropSource, IDropSource_Impl, OleInitialize, OleUninitialize, DROPEFFECT,
        DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE,
    };
    use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
    use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
    use windows::Win32::UI::Shell::Common::ITEMIDLIST;
    use windows::Win32::UI::Shell::{IShellFolder, SHBindToParent, SHParseDisplayName};

    use super::DragOutcome;
    use crate::shared::error::{AppError, AppResult};

    #[implement(IDropSource)]
    struct SeromaDropSource;

    impl IDropSource_Impl for SeromaDropSource_Impl {
        fn QueryContinueDrag(
            &self,
            fescapepressed: BOOL,
            grfkeystate: MODIFIERKEYS_FLAGS,
        ) -> HRESULT {
            if fescapepressed.as_bool() {
                return DRAGDROP_S_CANCEL;
            }
            if (grfkeystate & MK_LBUTTON).0 == 0 {
                return DRAGDROP_S_DROP;
            }
            S_OK
        }

        fn GiveFeedback(&self, _dweffect: DROPEFFECT) -> HRESULT {
            DRAGDROP_S_USEDEFAULTCURSORS
        }
    }

    /// Cria um `IDataObject` oficial atraves do Windows Shell (identico ao Windows Explorer),
    /// garantindo suporte completo a CF_HDROP, Shell IDList Array, FileNameW e EnumFormatEtc
    /// exigidos por Ableton Live, FL Studio, Cubase, Reaper e Studio One.
    pub(super) fn create_shell_file_data_object(path: &Path) -> AppResult<IDataObject> {
        let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let raw_str = abs.to_string_lossy();
        let clean_str = raw_str.strip_prefix(r"\\?\").unwrap_or(&raw_str);
        let mut wide: Vec<u16> = OsStr::new(clean_str).encode_wide().collect();
        wide.push(0);

        unsafe {
            let mut pidl_full: *mut ITEMIDLIST = std::ptr::null_mut();
            SHParseDisplayName(PCWSTR(wide.as_ptr()), None, &mut pidl_full, 0, None).map_err(
                |e| AppError::Internal(format!("SHParseDisplayName falhou para {clean_str}: {e}")),
            )?;

            if pidl_full.is_null() {
                return Err(AppError::Internal("PIDL nulo retornado pelo Shell".into()));
            }

            let mut pidl_child: *mut ITEMIDLIST = std::ptr::null_mut();
            let folder_res: windows_core::Result<IShellFolder> =
                SHBindToParent(pidl_full, Some(&mut pidl_child));

            let data_obj_res: AppResult<IDataObject> = match folder_res {
                Ok(folder) => {
                    let children = [pidl_child as *const ITEMIDLIST];
                    folder
                        .GetUIObjectOf::<IDataObject>(HWND::default(), &children, None)
                        .map_err(|e| {
                            AppError::Internal(format!("IShellFolder::GetUIObjectOf falhou: {e}"))
                        })
                }
                Err(e) => Err(AppError::Internal(format!("SHBindToParent falhou: {e}"))),
            };

            CoTaskMemFree(Some(pidl_full.cast()));
            data_obj_res
        }
    }

    pub fn start_drag_impl(path: &Path) -> AppResult<DragOutcome> {
        unsafe {
            let ole_res = OleInitialize(None);
            let should_uninit = ole_res.is_ok();
            if let Err(err) = &ole_res {
                // Em STA ja inicializado com modo diferente (RPC_E_CHANGED_MODE = 0x80010106),
                // ainda tentamos prosseguir caso o WebView2 ja tenha OLE ativo.
                if err.code().0 as u32 != 0x8001_0106 {
                    return Err(AppError::Internal(format!(
                        "OleInitialize falhou ({err}). Verifique se a DAW esta no mesmo nivel de privilegio."
                    )));
                }
            }

            let result = (|| -> AppResult<DragOutcome> {
                let data_obj = create_shell_file_data_object(path)?;
                let drop_src: IDropSource = SeromaDropSource.into();
                let mut effect = DROPEFFECT(0);

                // Libera captura do mouse do WebView2 para o OLE assumir o arraste imediatamente
                let _ = ReleaseCapture();

                let hr = DoDragDrop(
                    &data_obj,
                    &drop_src,
                    DROPEFFECT_COPY | DROPEFFECT_LINK,
                    &mut effect,
                );

                if hr == DRAGDROP_S_DROP {
                    if (effect & DROPEFFECT_COPY).0 != 0 {
                        Ok(DragOutcome::Copied)
                    } else if (effect & DROPEFFECT_MOVE).0 != 0 {
                        Ok(DragOutcome::Moved)
                    } else if (effect & DROPEFFECT_LINK).0 != 0 {
                        Ok(DragOutcome::Linked)
                    } else {
                        Ok(DragOutcome::Copied)
                    }
                } else {
                    Ok(DragOutcome::Cancelled)
                }
            })();

            if should_uninit {
                OleUninitialize();
            }

            result
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use std::path::Path;
    use super::DragOutcome;
    use crate::shared::error::AppResult;

    pub fn start_drag_impl(_path: &Path) -> AppResult<DragOutcome> {
        Ok(DragOutcome::Cancelled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_nonexistent_file_before_starting_drag() {
        let err = start_native_file_drag(Path::new("C:\\nao_existe_seroma_12345.wav"))
            .expect_err("should fail for missing file");
        assert!(err.to_string().contains("nao encontrado"));
    }

    #[cfg(windows)]
    #[test]
    fn creates_official_windows_shell_data_object_with_cf_hdrop() {
        use tempfile::tempdir;
        use windows::Win32::System::Com::{
            DATADIR_GET, DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL,
        };
        use windows::Win32::System::Ole::{OleInitialize, OleUninitialize, CF_HDROP};

        let dir = tempdir().expect("tempdir");
        let wav = dir.path().join("Groove_Test.wav");
        std::fs::write(&wav, b"RIFF0000WAVE").expect("write wav");

        unsafe {
            let hr = OleInitialize(None);
            let data_obj = platform::create_shell_file_data_object(&wav)
                .expect("Shell IDataObject deve ser criado para arquivo real");

            // Confirma suporte a CF_HDROP e EnumFormatEtc (exigidos por Ableton e FL Studio)
            let fmt = FORMATETC {
                cfFormat: CF_HDROP.0,
                ptd: std::ptr::null_mut(),
                dwAspect: DVASPECT_CONTENT.0,
                lindex: -1,
                tymed: TYMED_HGLOBAL.0 as u32,
            };
            assert!(data_obj.QueryGetData(&fmt).is_ok());
            assert!(data_obj.EnumFormatEtc(DATADIR_GET.0 as u32).is_ok());

            if hr.is_ok() {
                OleUninitialize();
            }
        }
    }
}
