//! Distribution policy contains only approved ID/digest pairs and shell names.
//! This is the composition root, not part of the generic plugin runtime.
include!(concat!(env!("OUT_DIR"), "/policy.rs"));
