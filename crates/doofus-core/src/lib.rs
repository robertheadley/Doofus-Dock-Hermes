#![forbid(unsafe_code)]
//! Backend-independent Doofus contracts and deterministic planning.
//! Transport, credentials, persistence and UI belong to adapters and hosts.

pub mod agent;
pub mod albers;
pub mod governance;
pub mod memory_journal;
pub mod memory_legacy;
pub mod memory_urne;
pub mod planning;
pub mod provenance_gate;
pub mod session_owner;
pub mod ui_grammar;
pub mod ui_patch;
