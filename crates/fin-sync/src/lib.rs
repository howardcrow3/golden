//! Couples household sync: the operations two copies of Golden exchange, the clock that orders
//! them and the rules that merge them. Pure logic with no database or files, so every merge rule
//! can be tested on its own.
//!
//! Each change is one operation on one field of one row, named by the row's household-wide id
//! (gid). Operations are ordered by a hybrid logical clock (wall time, a counter and the device),
//! so a machine whose clock runs behind can't reorder edits. Merging is last-writer-wins per
//! field; a delete leaves a tombstone and wins unless an edit is newer than it. Applying the
//! same operations in any order, any number of times, gives the same result on every device.
pub mod clock;
pub mod folder;
pub mod op;
pub mod pair;
pub mod replica;
pub mod seal;
pub mod settings;

pub use clock::{Clock, Hlc};
pub use folder::Folder;
pub use op::{Op, OpKind, SCHEMA};
pub use replica::{Applied, Replica};
pub use seal::{Batch, HouseholdKey, SealError};
