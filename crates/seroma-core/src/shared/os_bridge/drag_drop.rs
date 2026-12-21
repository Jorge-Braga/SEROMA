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

    use windows_core::{implement, Ref, BOOL, HRESULT};
    use windows::Win32::Foundation::{
        DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, DV_E_FORMATETC,
        E_NOTIMPL, POINT, S_FALSE, S_OK,
    };
    use windows::Win32::System::Com::{
        IAdviseSink, IDataObject, IDataObject_Impl, IEnumFORMATETC, IEnumSTATDATA,
        DVASPECT_CONTENT, FORMATETC, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL,
    };
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    use windows::Win32::System::Ole::{
        DoDragDrop, IDropSource, IDropSource_Impl, OleInitialize, OleUninitialize, CF_HDROP,
        DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE,
    };
    use windows::Win32::System::SystemServices::MK_LBUTTON;
    use windows::Win32::UI::Shell::DROPFILES;

    use super::DragOutcome;
    use crate::shared::error::{AppError, AppResult};

    #[implement(IDropSource)]
    struct SeromaDropSource;

    impl IDropSource_Impl for SeromaDropSource_Impl {
        fn QueryContinueDrag(
            &self,
            fescapepressed: BOOL,
            grfkeystate: windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS,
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

    #[implement(IDataObject)]
    struct FileDropDataObject {
        wide_path: Vec<u16>,
    }

    impl FileDropDataObject {
        fn build_hdrop_medium(&self) -> windows::core::Result<STGMEDIUM> {
            unsafe {
                let header_size = std::mem::size_of::<DROPFILES>();
                // Double null-terminated UTF-16 path list
                let path_bytes = (self.wide_path.len() + 2) * std::mem::size_of::<u16>();
                let total_size = header_size + path_bytes;

                let hglobal = GlobalAlloc(GMEM_MOVEABLE, total_size)?;
                let ptr = GlobalLock(hglobal);
                if ptr.is_null() {
                    return Err(windows::core::Error::from_hresult(E_NOTIMPL));
                }

                let dropfiles = ptr as *mut DROPFILES;
                (*dropfiles).pFiles = header_size as u32;
                (*dropfiles).pt = POINT { x: 0, y: 0 };
                (*dropfiles).fNC = BOOL(0);
                (*dropfiles).fWide = BOOL(1);

                let dst = (ptr as *mut u8).add(header_size) as *mut u16;
                std::ptr::copy_nonoverlapping(self.wide_path.as_ptr(), dst, self.wide_path.len());
                *dst.add(self.wide_path.len()) = 0;
                *dst.add(self.wide_path.len() + 1) = 0;

                let _ = GlobalUnlock(hglobal);

                Ok(STGMEDIUM {
                    tymed: TYMED_HGLOBAL.0 as u32,
                    u: STGMEDIUM_0 { hGlobal: hglobal },
                    pUnkForRelease: std::mem::ManuallyDrop::new(None),
                })
            }
        }

        fn matches_hdrop(format: *const FORMATETC) -> bool {
            if format.is_null() {
                return false;
            }
            unsafe {
                let f = &*format;
                f.cfFormat == CF_HDROP.0
                    && (f.tymed & (TYMED_HGLOBAL.0 as u32)) != 0
                    && f.dwAspect == DVASPECT_CONTENT.0
            }
        }
    }

    impl IDataObject_Impl for FileDropDataObject_Impl {
        fn GetData(&self, pformatetcin: *const FORMATETC) -> windows::core::Result<STGMEDIUM> {
            if !FileDropDataObject::matches_hdrop(pformatetcin) {
                return Err(windows::core::Error::from_hresult(DV_E_FORMATETC));
            }
            self.build_hdrop_medium()
        }

        fn GetDataHere(
            &self,
            _pformatetc: *const FORMATETC,
            _pmedium: *mut STGMEDIUM,
        ) -> windows::core::Result<()> {
            Err(windows::core::Error::from_hresult(E_NOTIMPL))
        }

        fn QueryGetData(&self, pformatetc: *const FORMATETC) -> HRESULT {
            if FileDropDataObject::matches_hdrop(pformatetc) {
                S_OK
            } else {
                DV_E_FORMATETC
            }
        }

        fn GetCanonicalFormatEtc(
            &self,
            _pformatectin: *const FORMATETC,
            pformatetcout: *mut FORMATETC,
        ) -> HRESULT {
            if !pformatetcout.is_null() {
                unsafe {
                    (*pformatetcout).ptd = std::ptr::null_mut();
                }
            }
            S_FALSE
        }

        fn SetData(
            &self,
            _pformatetc: *const FORMATETC,
            _pmedium: *const STGMEDIUM,
            _frelease: BOOL,
        ) -> windows::core::Result<()> {
            Err(windows::core::Error::from_hresult(E_NOTIMPL))
        }

        fn EnumFormatEtc(&self, _dwdirection: u32) -> windows::core::Result<IEnumFORMATETC> {
            Err(windows::core::Error::from_hresult(E_NOTIMPL))
        }

        fn DAdvise(
            &self,
            _pformatetc: *const FORMATETC,
            _advf: u32,
            _padvsink: Ref<'_, IAdviseSink>,
        ) -> windows::core::Result<u32> {
            Err(windows::core::Error::from_hresult(E_NOTIMPL))
        }

        fn DUnadvise(&self, _dwconnection: u32) -> windows::core::Result<()> {
            Err(windows::core::Error::from_hresult(E_NOTIMPL))
        }

        fn EnumDAdvise(&self) -> windows::core::Result<IEnumSTATDATA> {
            Err(windows::core::Error::from_hresult(E_NOTIMPL))
        }
    }

    pub fn start_drag_impl(path: &Path) -> AppResult<DragOutcome> {
        let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let raw_str = abs.to_string_lossy();
        // Remove prefixo extended-length \\?\ que algumas DAWs nao aceitam no CF_HDROP
        let clean_str = raw_str.strip_prefix(r"\\?\").unwrap_or(&raw_str);
        let wide_path: Vec<u16> = OsStr::new(clean_str).encode_wide().collect();

        unsafe {
            let ole_hr = OleInitialize(None);
            if ole_hr.is_err() {
                return Err(AppError::Internal(format!(
                    "OleInitialize falhou ({ole_hr:?}). Se a DAW roda como Administrador, execute no mesmo nivel de privilegio."
                )));
            }

            let data_obj: IDataObject = FileDropDataObject { wide_path }.into();
            let drop_src: IDropSource = SeromaDropSource.into();
            let mut effect = DROPEFFECT(0);

            let hr = DoDragDrop(
                &data_obj,
                &drop_src,
                DROPEFFECT_COPY | DROPEFFECT_LINK,
                &mut effect,
            );
            OleUninitialize();

            if hr == DRAGDROP_S_DROP {
                if (effect & DROPEFFECT_COPY).0 != 0 {
                    Ok(DragOutcome::Copied)
                } else if (effect & DROPEFFECT_MOVE).0 != 0 {
                    Ok(DragOutcome::Moved)
                } else if (effect & DROPEFFECT_LINK).0 != 0 {
                    Ok(DragOutcome::Linked)
                } else {
                    Ok(DragOutcome::Cancelled)
                }
            } else {
                Ok(DragOutcome::Cancelled)
            }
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
}
