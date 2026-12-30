//! Everything that talks to Windows. No safety decisions are made here.
#![cfg(windows)]

#[cfg(not(target_pointer_width = "64"))]
compile_error!("Zalix needs a 64-bit build to see both registry views");

pub mod apps;
pub mod folders;
pub mod registry;
pub mod run;
pub mod scan;
