//! Raw bindings to `libobs`, generated from the pinned OBS Studio release.
//!
//! Use the safe `obs` crate instead of calling these functions directly.

#![allow(
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    unsafe_op_in_unsafe_fn,
    clippy::all,
    clippy::undocumented_unsafe_blocks,
    reason = "generated code keeps the C names and layout"
)]

include!(concat!(env!("OUT_DIR"), "/obs.rs"));
