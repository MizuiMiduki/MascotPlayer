use std::fs::File;
use std::io::BufWriter;
use std::path::Path;
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, ReleaseDC, SRCCOPY, SelectObject,
};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};

const CF_DIB: u32 = 8;

/// Captures a screen rectangle as top-down 32-bit BGRA pixels (including layered/topmost windows like Desktop Mate).
pub fn capture_screen_bgra(rect: RECT) -> Option<(u32, u32, Vec<u8>)> {
    let width = (rect.right - rect.left).max(1);
    let height = (rect.bottom - rect.top).max(1);

    unsafe {
        let screen_dc = GetDC(std::ptr::null_mut());
        if screen_dc.is_null() {
            return None;
        }
        let mem_dc = CreateCompatibleDC(screen_dc);
        if mem_dc.is_null() {
            ReleaseDC(std::ptr::null_mut(), screen_dc);
            return None;
        }

        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        };

        let mut bits_ptr: *mut std::ffi::c_void = std::ptr::null_mut();
        let hbitmap = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, std::ptr::null_mut(), 0);
        if hbitmap.is_null() || bits_ptr.is_null() {
            DeleteDC(mem_dc);
            ReleaseDC(std::ptr::null_mut(), screen_dc);
            return None;
        }

        let old_obj = SelectObject(mem_dc, hbitmap as _);
        let ok = BitBlt(
            mem_dc,
            0,
            0,
            width,
            height,
            screen_dc,
            rect.left,
            rect.top,
            SRCCOPY | CAPTUREBLT,
        );

        let byte_len = (width as usize) * (height as usize) * 4;
        let result = if ok != 0 {
            let slice = std::slice::from_raw_parts(bits_ptr as *const u8, byte_len);
            Some((width as u32, height as u32, slice.to_vec()))
        } else {
            None
        };

        SelectObject(mem_dc, old_obj);
        DeleteObject(hbitmap as _);
        DeleteDC(mem_dc);
        ReleaseDC(std::ptr::null_mut(), screen_dc);
        result
    }
}

/// Copies a top-down BGRA image to the Windows Clipboard as `CF_DIB` (pasting works in Discord, X, Paint, etc.).
pub fn copy_bgra_to_clipboard(width: u32, height: u32, bgra: &[u8]) -> bool {
    let row_bytes = (width as usize) * 4;
    let pixel_bytes = row_bytes * (height as usize);
    let header_size = std::mem::size_of::<BITMAPINFOHEADER>();
    let total_size = header_size + pixel_bytes;

    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return false;
        }
        EmptyClipboard();

        let hmem = GlobalAlloc(GMEM_MOVEABLE, total_size);
        if hmem.is_null() {
            CloseClipboard();
            return false;
        }

        let dst_ptr = GlobalLock(hmem) as *mut u8;
        if dst_ptr.is_null() {
            CloseClipboard();
            return false;
        }

        let header = BITMAPINFOHEADER {
            biSize: header_size as u32,
            biWidth: width as i32,
            biHeight: height as i32, // bottom-up for CF_DIB compatibility
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: pixel_bytes as u32,
            ..std::mem::zeroed()
        };
        std::ptr::copy_nonoverlapping(&header as *const _ as *const u8, dst_ptr, header_size);

        // Flip top-down BGRA to bottom-up for CF_DIB
        let dst_pixels = dst_ptr.add(header_size);
        for y in 0..(height as usize) {
            let src_row = &bgra[y * row_bytes..(y + 1) * row_bytes];
            let dst_y = (height as usize) - 1 - y;
            std::ptr::copy_nonoverlapping(src_row.as_ptr(), dst_pixels.add(dst_y * row_bytes), row_bytes);
        }

        GlobalUnlock(hmem);
        let set_ok = !SetClipboardData(CF_DIB, hmem as _).is_null();
        CloseClipboard();
        set_ok
    }
}

/// Saves top-down BGRA pixels as a PNG file.
pub fn save_bgra_as_png(path: &Path, width: u32, height: u32, bgra: &[u8]) -> Result<(), String> {
    let file = File::create(path).map_err(|e| e.to_string())?;
    let w = BufWriter::new(file);

    let mut encoder = png::Encoder::new(w, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;

    let mut rgba = Vec::with_capacity(bgra.len());
    for px in bgra.chunks_exact(4) {
        rgba.push(px[2]); // R
        rgba.push(px[1]); // G
        rgba.push(px[0]); // B
        rgba.push(255);   // A (opaque screen capture)
    }

    writer.write_image_data(&rgba).map_err(|e| e.to_string())
}
