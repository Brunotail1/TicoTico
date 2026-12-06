//! TicoTico core library.

pub mod error;
pub mod fsrs;
pub mod template;
pub mod model;
pub mod package;
pub mod profiles;
pub mod proto;
pub mod reader;
pub mod stock;
pub mod store;

pub use error::{Error, Result};
