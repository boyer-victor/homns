use wasm_bindgen::JsValue;

pub fn query_seed() -> Result<[u8; 32], JsValue> {
    let crypto = web_sys::window()
        .ok_or_else(|| JsValue::from_str("no window"))?
        .crypto()?;
    let mut seed = [0u8; 32];
    crypto.get_random_values_with_u8_array(&mut seed)?;
    Ok(seed)
}
