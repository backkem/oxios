//! Mathematics: musl's. A phone's may differ in the last bit of a result.

use super::{Entry, answers};
use crate::linux;

pub const ANSWERS: &[Entry] = answers! {
    "_acos" => linux::acos,
    "_acosf" => linux::acosf,
    "_acosh" => linux::acosh,
    "_asin" => linux::asin,
    "_asinf" => linux::asinf,
    "_asinh" => linux::asinh,
    "_atan" => linux::atan,
    "_atan2" => linux::atan2,
    "_atan2f" => linux::atan2f,
    "_atanf" => linux::atanf,
    "_cbrt" => linux::cbrt,
    "_cbrtf" => linux::cbrtf,
    "_cos" => linux::cos,
    "_cosf" => linux::cosf,
    "_cosh" => linux::cosh,
    "_coshf" => linux::coshf,
    "_exp" => linux::exp,
    "_exp2" => linux::exp2,
    "_exp2f" => linux::exp2f,
    "_expf" => linux::expf,
    "_fmod" => linux::fmod,
    "_fmodf" => linux::fmodf,
    "_hypot" => linux::hypot,
    "_hypotf" => linux::hypotf,
    "_log" => linux::log,
    "_log1p" => linux::log1p,
    "_log1pf" => linux::log1pf,
    "_log2" => linux::log2,
    "_log2f" => linux::log2f,
    "_logf" => linux::logf,
    "_pow" => linux::pow,
    "_powf" => linux::powf,
    "_sin" => linux::sin,
    "_sinf" => linux::sinf,
    "_sinh" => linux::sinh,
    "_sinhf" => linux::sinhf,
    "_tan" => linux::tan,
    "_tanf" => linux::tanf,
    "_tanh" => linux::tanh,
    "_tanhf" => linux::tanhf,
    "___sincos_stret" => sine_and_cosine,
    "___sincosf_stret" => sine_and_cosine_f,
};

/// Both, each in a register of its own, the sine first.
#[repr(C)]
struct Both<T>(T, T);

extern "C" fn sine_and_cosine(of: f64) -> Both<f64> {
    // SAFETY: both take any number.
    unsafe { Both(linux::sin(of), linux::cos(of)) }
}

extern "C" fn sine_and_cosine_f(of: f32) -> Both<f32> {
    // SAFETY: both take any number.
    unsafe { Both(linux::sinf(of), linux::cosf(of)) }
}
