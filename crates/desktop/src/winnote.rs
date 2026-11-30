//! Janela de edição do widget de notas: abre por cima do widget com um clique duplo, grava a
//! cada alteração (o widget atualiza na hora) e fecha pelo X ou com Esc.

use std::cell::RefCell;
use std::os::windows::ffi::OsStrExt;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateFontW, DeleteObject, GetDC, GetDeviceCaps, HFONT, LOGPIXELSY, ReleaseDC,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA, GWLP_WNDPROC,
    GetClientRect, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, MoveWindow,
    RegisterClassExW, SW_SHOW, SendMessageW, SetForegroundWindow, SetWindowLongPtrW,
    SetWindowTextW, ShowWindow, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_KEYDOWN, WM_SETFOCUS, WM_SIZE,
    WNDCLASSEXW, WNDPROC, WS_CHILD, WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW, WS_VISIBLE, WS_VSCROLL,
};

const CLASS: &str = "WONNoteEditor";
const ES_MULTILINE: u32 = 0x4;
const ES_AUTOVSCROLL: u32 = 0x40;
const ES_WANTRETURN: u32 = 0x1000;
const EN_CHANGE: usize = 0x300;
const WM_SETFONT: u32 = 0x30;
const EM_SETSEL: u32 = 0xB1;
const VK_ESCAPE: usize = 0x1B;
const VK_A: usize = 0x41;

struct Editor {
    frame: HWND,
    edit: HWND,
    id: String,
    font: HFONT,
    old_proc: isize,
}

thread_local! {
    static OPEN: RefCell<Vec<Editor>> = const { RefCell::new(Vec::new()) };
}

fn wide(s: &str) -> Vec<u16> {
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// Abre (ou traz para frente) o editor da nota `id`, por cima do retângulo do widget.
pub fn open(id: &str, near: RECT) {
    if let Some(f) = OPEN.with(|o| o.borrow().iter().find(|e| e.id == id).map(|e| e.edit)) {
        unsafe {
            SetForegroundWindow(f);
            SetFocus(f);
        }
        return;
    }
    unsafe {
        let hinst = GetModuleHandleW(std::ptr::null());
        let class = wide(CLASS);
        let mut wc: WNDCLASSEXW = std::mem::zeroed();
        wc.cbSize = std::mem::size_of::<WNDCLASSEXW>() as u32;
        wc.lpfnWndProc = Some(frame_proc);
        wc.hInstance = hinst;
        wc.hCursor = windows_sys::Win32::UI::WindowsAndMessaging::LoadCursorW(
            std::ptr::null_mut(),
            windows_sys::Win32::UI::WindowsAndMessaging::IDC_ARROW,
        );
        wc.hbrBackground = (5 + 1) as _; // COLOR_WINDOW + 1
        wc.lpszClassName = class.as_ptr();
        RegisterClassExW(&wc); // falha sem problema se já existe
        let w = (near.right - near.left).max(340);
        let h = (near.bottom - near.top).max(240);
        let frame = CreateWindowExW(
            WS_EX_TOPMOST,
            class.as_ptr(),
            wide("Nota (WON) · fecha com Esc, grava sozinho").as_ptr(),
            WS_OVERLAPPEDWINDOW,
            near.left,
            near.top,
            w,
            h,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );
        if frame.is_null() {
            return;
        }
        let edit = CreateWindowExW(
            0,
            wide("EDIT").as_ptr(),
            std::ptr::null(),
            WS_CHILD | WS_VISIBLE | WS_VSCROLL | ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN,
            0,
            0,
            w,
            h,
            frame,
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );
        if edit.is_null() {
            DestroyWindow(frame);
            return;
        }
        let dc = GetDC(std::ptr::null_mut());
        let dpi = GetDeviceCaps(dc, LOGPIXELSY as i32);
        ReleaseDC(std::ptr::null_mut(), dc);
        let font = CreateFontW(
            -(11 * dpi / 72),
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            wide("Segoe UI").as_ptr(),
        );
        SendMessageW(edit, WM_SETFONT, font as WPARAM, 1);
        let text = crate::notes::read(id)
            .replace("\r\n", "\n")
            .replace('\n', "\r\n");
        SetWindowTextW(edit, wide(&text).as_ptr());
        // Subclasse do campo: Esc fecha e Ctrl+A seleciona tudo.
        let old_proc = SetWindowLongPtrW(edit, GWLP_WNDPROC, edit_proc as *const () as isize);
        SetWindowLongPtrW(edit, GWLP_USERDATA, old_proc);
        OPEN.with(|o| {
            o.borrow_mut().push(Editor {
                frame,
                edit,
                id: id.to_string(),
                font,
                old_proc,
            })
        });
        resize(frame);
        ShowWindow(frame, SW_SHOW);
        SetForegroundWindow(frame);
        SetFocus(edit);
    }
}

fn resize(frame: HWND) {
    if let Some(edit) = OPEN.with(|o| o.borrow().iter().find(|e| e.frame == frame).map(|e| e.edit))
    {
        unsafe {
            let mut rc: RECT = std::mem::zeroed();
            GetClientRect(frame, &mut rc);
            MoveWindow(edit, 6, 6, rc.right - 12, rc.bottom - 12, 1);
        }
    }
}

fn save(frame: HWND) {
    let Some((edit, id)) = OPEN.with(|o| {
        o.borrow()
            .iter()
            .find(|e| e.frame == frame)
            .map(|e| (e.edit, e.id.clone()))
    }) else {
        return;
    };
    let text = unsafe {
        let n = GetWindowTextLengthW(edit).max(0) as usize;
        let mut buf = vec![0u16; n + 1];
        let got = GetWindowTextW(edit, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
        String::from_utf16_lossy(&buf[..got])
    };
    if let Err(e) = crate::notes::write(&id, &text.replace("\r\n", "\n")) {
        crate::dlog::log(&format!("nota {id}: não gravou: {e}"));
    }
    crate::winwidget::refresh();
}

unsafe extern "system" fn edit_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if msg == WM_KEYDOWN {
            if wp == VK_ESCAPE {
                let frame = windows_sys::Win32::UI::WindowsAndMessaging::GetParent(hwnd);
                SendMessageW(frame, WM_CLOSE, 0, 0);
                return 0;
            }
            let ctrl = windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyState(0x11) < 0;
            if ctrl && wp == VK_A {
                SendMessageW(hwnd, EM_SETSEL, 0, -1);
                return 0;
            }
        }
        let old = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
        let prev: WNDPROC = std::mem::transmute::<isize, WNDPROC>(old);
        CallWindowProcW(prev, hwnd, msg, wp, lp)
    }
}

unsafe extern "system" fn frame_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_SIZE => {
            resize(hwnd);
            0
        }
        WM_SETFOCUS => {
            if let Some(e) =
                OPEN.with(|o| o.borrow().iter().find(|e| e.frame == hwnd).map(|e| e.edit))
            {
                unsafe { SetFocus(e) };
            }
            0
        }
        WM_COMMAND if (wp >> 16) & 0xFFFF == EN_CHANGE => {
            save(hwnd);
            0
        }
        WM_CLOSE => {
            save(hwnd);
            unsafe { DestroyWindow(hwnd) };
            0
        }
        WM_DESTROY => {
            let gone = OPEN.with(|o| {
                let mut v = o.borrow_mut();
                v.iter().position(|e| e.frame == hwnd).map(|i| v.remove(i))
            });
            if let Some(e) = gone {
                unsafe {
                    SetWindowLongPtrW(e.edit, GWLP_WNDPROC, e.old_proc);
                    DeleteObject(e.font);
                }
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}
