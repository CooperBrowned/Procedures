//! Google OpenID Connect helpers (AUTH-01, AUTH-04, AUTH-06).
//!
//! The Worker receives the ID token directly from Google's token endpoint over TLS during the
//! authorization-code exchange, so per OIDC Core §3.1.3.7 (6) the TLS server validation stands
//! in for JWS signature checking. Every other claim check is done here.

use crate::hash::sha256_tagged;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use thiserror::Error;

pub const GOOGLE_AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
pub const GOOGLE_TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const GOOGLE_ISSUERS: [&str; 2] = ["https://accounts.google.com", "accounts.google.com"];

/// AUTH-06 [ASSUMED]: 30-day sliding sessions.
pub const SESSION_TTL_MS: u64 = 30 * 24 * 60 * 60 * 1000;
/// Refresh the stored expiry at most this often, to save D1 writes.
pub const SESSION_TOUCH_INTERVAL_MS: u64 = 60 * 60 * 1000;
/// ID tokens are bounded before decoding (SEC-02).
const MAX_JWT_LEN: usize = 8 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct IdClaims {
    pub iss: String,
    pub aud: String,
    pub sub: String,
    pub exp: u64,
    pub email: Option<String>,
    #[serde(default, deserialize_with = "bool_or_string")]
    pub email_verified: bool,
    pub name: Option<String>,
    pub nonce: Option<String>,
}

fn bool_or_string<'de, D: serde::Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum B {
        B(bool),
        S(String),
    }
    Ok(match B::deserialize(d)? {
        B::B(b) => b,
        B::S(s) => s == "true",
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AuthError {
    #[error("malformed ID token")]
    Malformed,
    #[error("wrong issuer")]
    Issuer,
    #[error("wrong audience")]
    Audience,
    #[error("token expired")]
    Expired,
    #[error("nonce mismatch")]
    Nonce,
    #[error("Google account has no verified email")]
    EmailNotVerified,
}

/// Decode the claims segment of a compact JWT without verifying the signature (see module docs).
pub fn decode_id_token(jwt: &str) -> Result<IdClaims, AuthError> {
    if jwt.len() > MAX_JWT_LEN {
        return Err(AuthError::Malformed);
    }
    let mut parts = jwt.split('.');
    let (Some(_header), Some(payload), Some(_sig), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else {
        return Err(AuthError::Malformed);
    };
    let bytes = URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')).map_err(|_| AuthError::Malformed)?;
    serde_json::from_slice(&bytes).map_err(|_| AuthError::Malformed)
}

/// Verified identity extracted from valid claims.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoogleIdentity {
    pub sub: String,
    pub email: String,
    pub name: Option<String>,
}

/// AUTH-04: iss, aud, exp, nonce and `email_verified = true`.
pub fn validate_claims(c: IdClaims, client_id: &str, now_s: u64, expected_nonce: &str) -> Result<GoogleIdentity, AuthError> {
    if !GOOGLE_ISSUERS.contains(&c.iss.as_str()) {
        return Err(AuthError::Issuer);
    }
    if c.aud != client_id {
        return Err(AuthError::Audience);
    }
    if c.exp <= now_s {
        return Err(AuthError::Expired);
    }
    if c.nonce.as_deref() != Some(expected_nonce) {
        return Err(AuthError::Nonce);
    }
    let email = c.email.filter(|_| c.email_verified).ok_or(AuthError::EmailNotVerified)?;
    if c.sub.is_empty() || c.sub.len() > 255 {
        return Err(AuthError::Malformed);
    }
    Ok(GoogleIdentity { sub: c.sub, email, name: c.name })
}

/// RFC 7636 S256 code challenge.
pub fn pkce_challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// Encode random bytes as a URL-safe token (session tokens, PKCE verifiers, state, nonce).
pub fn token_from_bytes(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

/// What is stored in D1 for a session token (AUTH-06).
pub fn session_token_hash(token: &str) -> String {
    sha256_tagged(token.as_bytes())
}

/// Constant-time string comparison for state values.
pub fn ct_eq(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jwt(claims: serde_json::Value) -> String {
        format!("eyJhbGciOiJSUzI1NiJ9.{}.sig", URL_SAFE_NO_PAD.encode(claims.to_string()))
    }

    fn good() -> serde_json::Value {
        serde_json::json!({
            "iss": "https://accounts.google.com", "aud": "client", "sub": "1234", "exp": 2_000,
            "email": "a@umd.edu", "email_verified": true, "name": "A", "nonce": "n"
        })
    }

    fn check(v: serde_json::Value) -> Result<GoogleIdentity, AuthError> {
        validate_claims(decode_id_token(&jwt(v))?, "client", 1_000, "n")
    }

    #[test]
    fn auth_04_valid_token_accepted_keyed_by_sub() {
        let id = check(good()).unwrap();
        assert_eq!(id.sub, "1234");
        assert_eq!(id.email, "a@umd.edu");
    }

    #[test]
    fn auth_04_unverified_email_refused() {
        let mut c = good();
        c["email_verified"] = false.into();
        assert_eq!(check(c), Err(AuthError::EmailNotVerified));
        let mut c = good();
        c["email_verified"] = "true".into();
        assert!(check(c).is_ok());
        let mut c = good();
        c.as_object_mut().unwrap().remove("email_verified");
        assert_eq!(check(c), Err(AuthError::EmailNotVerified));
    }

    #[test]
    fn claim_checks() {
        let mut c = good();
        c["iss"] = "https://evil.example".into();
        assert_eq!(check(c), Err(AuthError::Issuer));
        let mut c = good();
        c["aud"] = "other".into();
        assert_eq!(check(c), Err(AuthError::Audience));
        let mut c = good();
        c["exp"] = 999.into();
        assert_eq!(check(c), Err(AuthError::Expired));
        let mut c = good();
        c["nonce"] = "x".into();
        assert_eq!(check(c), Err(AuthError::Nonce));
    }

    #[test]
    fn malformed_tokens() {
        assert_eq!(decode_id_token("a.b"), Err(AuthError::Malformed));
        assert_eq!(decode_id_token("a.!!!.c"), Err(AuthError::Malformed));
        assert_eq!(decode_id_token(&"a".repeat(MAX_JWT_LEN + 1)), Err(AuthError::Malformed));
    }

    #[test]
    fn pkce_rfc7636_appendix_b() {
        assert_eq!(pkce_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    }

    #[test]
    fn ct_eq_works() {
        assert!(ct_eq("abc", "abc"));
        assert!(!ct_eq("abc", "abd"));
        assert!(!ct_eq("abc", "ab"));
    }
}
