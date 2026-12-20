//! Winit handles file drops. A small, dedicated child over the drop label
//! accepts browser text without replacing the parent window's file handler.
use super::{valid, LinkVault, Trial};
use slint::{
    ComponentHandle, Weak,
    winit_030::{
        WinitWindowAccessor,
        winit::raw_window_handle::{HasWindowHandle, RawWindowHandle},
    },
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use windows::{
    core::{implement, w, Ref, Result},
    Win32::{
        Foundation::{HWND, POINTL},
        System::{
            Com::{IDataObject, DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL},
            Memory::{GlobalLock, GlobalSize, GlobalUnlock},
            Ole::{
                CF_UNICODETEXT, IDropTarget, IDropTarget_Impl, DROPEFFECT, DROPEFFECT_COPY,
                DROPEFFECT_NONE, RegisterDragDrop, RevokeDragDrop, ReleaseStgMedium,
            },
            SystemServices::{MODIFIERKEYS_FLAGS, SS_OWNERDRAW, SS_NOTIFY},
        },
        UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, SetWindowPos, WINDOW_STYLE, SWP_NOACTIVATE,
            SWP_SHOWWINDOW, WS_CHILD, WS_EX_TRANSPARENT, WS_EX_NOACTIVATE,
        },
    },
};

fn text_format() -> FORMATETC {
    FORMATETC {
        cfFormat: CF_UNICODETEXT.0,
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
        ..Default::default()
    }
}

fn dropped(data: &IDataObject) -> Option<String> {
    // SAFETY: OLE provides this object for the duration of Drop. Bound reads by
    // GlobalSize, copy UTF-16 before unlock, and release the medium on every path.
    let mut medium = unsafe { data.GetData(&text_format()).ok()? };
    let mut value = None;
    if medium.tymed == TYMED_HGLOBAL.0 as u32 {
        unsafe {
            let mem = medium.u.hGlobal;
            let count = GlobalSize(mem) / 2;
            if (1..=32768).contains(&count) {
                let p = GlobalLock(mem).cast::<u16>();
                if !p.is_null() {
                    let buf = std::slice::from_raw_parts(p, count);
                    let end = buf.iter().position(|c| *c == 0).unwrap_or(count);
                    value = String::from_utf16(&buf[..end]).ok();
                    let _ = GlobalUnlock(mem);
                }
            }
        }
    }
    unsafe { ReleaseStgMedium(&mut medium) };
    let text = value?;
    if text.trim().lines().count() != 1 {
        return None;
    }
    valid(&text)
}

#[implement(IDropTarget)]
struct BrowserDrop {
    app: Weak<Trial>,
    supported: Cell<bool>,
}

fn effect(out: *mut DROPEFFECT, ok: bool) {
    // SAFETY: OLE passes the caller's writable effect for this callback.
    if let Some(value) = unsafe { out.as_mut() } {
        *value = if ok && value.0 & DROPEFFECT_COPY.0 != 0 {
            DROPEFFECT_COPY
        } else {
            DROPEFFECT_NONE
        };
    }
}

#[allow(non_snake_case)]
impl IDropTarget_Impl for BrowserDrop_Impl {
    fn DragEnter(
        &self,
        data: Ref<'_, IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        _: &POINTL,
        out: *mut DROPEFFECT,
    ) -> Result<()> {
        // SAFETY: query only the format until the user actually releases.
        self.supported.set(
            data.as_ref()
                .is_some_and(|d| unsafe { d.QueryGetData(&text_format()).is_ok() }),
        );
        effect(out, self.supported.get());
        Ok(())
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, _: &POINTL, out: *mut DROPEFFECT) -> Result<()> {
        effect(out, self.supported.get());
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        self.supported.set(false);
        Ok(())
    }
    fn Drop(
        &self,
        data: Ref<'_, IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        _: &POINTL,
        out: *mut DROPEFFECT,
    ) -> Result<()> {
        let link = data.as_ref().and_then(dropped);
        effect(out, link.is_some());
        let _ = self.app.upgrade_in_event_loop(move |app| {
            if let Some(link) = link {
                app.global::<LinkVault>()
                    .invoke_act("add".into(), link.into());
            } else if super::active(&app) {
                app.global::<LinkVault>()
                    .set_status("웹 주소 확인 필요".into());
            }
        });
        Ok(())
    }
}

pub(super) struct Zone(HWND);
impl Drop for Zone {
    fn drop(&mut self) {
        // SAFETY: release this child only, on the creating UI thread.
        unsafe {
            let _ = RevokeDragDrop(self.0);
            let _ = DestroyWindow(self.0);
        }
    }
}
impl Zone {
    fn new(app: &Trial) -> Option<Self> {
        let hwnd = app.window().with_winit_window(|w| {
            let RawWindowHandle::Win32(h) = w.window_handle().ok()?.as_raw() else {
                return None;
            };
            Some(HWND(h.hwnd.get() as _))
        })??;
        let target: IDropTarget = BrowserDrop {
            app: app.as_weak(),
            supported: Cell::new(false),
        }
        .into();
        // SAFETY: Winit owns the parent and OLE apartment. This non-activating
        // child handles hit testing over a label painted entirely by Slint.
        unsafe {
            let zone = Self(
                CreateWindowExW(
                    WS_EX_TRANSPARENT | WS_EX_NOACTIVATE,
                    w!("STATIC"),
                    w!(""),
                    WS_CHILD | WINDOW_STYLE(SS_NOTIFY.0 | SS_OWNERDRAW.0),
                    0,
                    0,
                    1,
                    1,
                    Some(hwnd),
                    None,
                    None,
                    None,
                )
                .ok()?,
            );
            RegisterDragDrop(zone.0, &target).ok()?;
            Some(zone)
        }
    }
}

pub(super) fn attach(app: &Trial) -> Rc<RefCell<Option<Zone>>> {
    let holder = Rc::new(RefCell::new(None));
    let (state, weak) = (holder.clone(), app.as_weak());
    app.global::<LinkVault>().on_drop_zone(move |x, y, w, h| {
        let Some(app) = weak.upgrade() else { return };
        if !super::active(&app) {
            return;
        }
        let mut zone = state.borrow_mut();
        if zone.is_none() {
            *zone = Zone::new(&app);
        }
        let px = |n: f32| (n * app.window().scale_factor()).round() as i32;
        // SAFETY: position the owned child in its parent's client coordinates.
        let ok = zone.as_ref().is_some_and(|z| unsafe {
            SetWindowPos(
                z.0,
                None,
                px(x),
                px(y),
                px(w),
                px(h),
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            )
            .is_ok()
        });
        app.global::<LinkVault>().set_accepts_url(ok);
    });
    holder
}
