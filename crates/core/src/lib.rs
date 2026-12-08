//! 디시콘 다운로더 핵심 로직.

pub mod arca;
pub mod cache;
pub mod clipboard;
pub mod config;
pub mod dccon;
pub mod downloader;
pub mod error;
pub mod favorites;
pub mod http;
pub mod models;
pub mod updater;
pub mod naming;

pub use error::{Error, Result};
