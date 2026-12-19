use crate::Figure;
use libc::c_char;
use std::ffi::CStr;

#[no_mangle]
pub extern "C" fn sakz_figure_new() -> *mut Figure {
    Box::into_raw(Box::new(Figure::new()))
}

/// # Safety
///
/// `figure` must come from `sakz_figure_new`, and not be used afterward.
#[no_mangle]
pub unsafe extern "C" fn sakz_figure_free(figure: *mut Figure) {
    if !figure.is_null() {
        drop(unsafe { Box::from_raw(figure) });
    }
}

/// # Safety
///
/// `figure` must come from `sakz_figure_new`, and `filename` must be a valid
/// C string.
#[no_mangle]
pub unsafe extern "C" fn sakz_figure_save(figure: *mut Figure, filename: *const c_char) -> i8 {
    let filename = unsafe { CStr::from_ptr(filename) };
    let Ok(filename) = filename.to_str() else {
        return 1;
    };
    let figure = unsafe { &mut *figure };
    match figure.save(filename) {
        Ok(_) => 0,
        Err(_) => 1,
    }
}
