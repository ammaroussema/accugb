#[cfg(not(target_arch = "wasm32"))]
pub fn unix_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(all(target_arch = "wasm32", feature = "web"))]
pub fn unix_secs() -> u64 {
    (js_sys::Date::now() / 1000.0) as u64
}

#[cfg(all(target_arch = "wasm32", not(feature = "web")))]
pub fn unix_secs() -> u64 {
    0
}
