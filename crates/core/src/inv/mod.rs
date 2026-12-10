//! Inventory domain logic (Part II, §20–§29). Everything here is pure and deterministic, so
//! the Workspace Durable Object and the client derive the same answers (INV-03).

pub mod bom;
pub mod ipn;
pub mod part;
pub mod ledger;
pub mod qty;
pub mod serials;
pub mod stock;
pub mod units;
