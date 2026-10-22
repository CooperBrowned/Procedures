//! Randomness, IDs and time.

use crate::http::ApiError;

pub fn now_ms() -> u64 {
    worker::Date::now().as_millis()
}

pub fn random_bytes<const N: usize>() -> Result<[u8; N], ApiError> {
    let mut buf = [0u8; N];
    getrandom::getrandom(&mut buf).map_err(|e| ApiError::new(500, format!("rng: {e}")))?;
    Ok(buf)
}

/// 256-bit URL-safe random token.
pub fn random_token() -> Result<String, ApiError> {
    Ok(procedures_core::auth::token_from_bytes(&random_bytes::<32>()?))
}

/// OFF-04: server-created IDs are UUIDv7 like client-created ones.
pub fn new_id() -> Result<String, ApiError> {
    Ok(procedures_core::ids::uuid_v7(now_ms(), &random_bytes::<10>()?).to_string())
}
