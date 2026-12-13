//! Pure domain logic for Procedures. No I/O and no Cloudflare dependencies, so everything
//! here is deterministic and testable natively. The Worker (and later the client, via wasm)
//! call into this crate for every validation and state derivation (SEC-04, RT-01).
#![forbid(unsafe_code)]

pub mod access;
pub mod auth;
pub mod decimal;
pub mod event;
pub mod hash;
pub mod hlc;
pub mod ids;
pub mod inv;
pub mod markdown;
pub mod order;
pub mod revision;
pub mod revletter;
pub mod run;
pub mod sort;
pub mod text;
pub mod workspace;
