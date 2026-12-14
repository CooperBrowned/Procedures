//! Inventory domain logic (Part II, §20–§29). Everything here is pure and deterministic, so
//! the Workspace Durable Object and the client derive the same answers (INV-03).

pub mod bom;
pub mod bundle;
pub mod csv;
pub mod export;
pub mod import;
pub mod ipn;
pub mod kicad;
pub mod ledger;
pub mod location;
pub mod make;
pub mod order;
pub mod part;
pub mod qty;
pub mod raw;
pub mod schedule;
pub mod serials;
pub mod similar;
pub mod stock;
pub mod units;
