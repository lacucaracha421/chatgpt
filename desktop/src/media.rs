// Give the embedded demo images one owner across incremental codegen units.
pub static PAIRS: &[(&[u8], &[u8])] = include!(concat!(env!("OUT_DIR"), "/samples.rs"));
