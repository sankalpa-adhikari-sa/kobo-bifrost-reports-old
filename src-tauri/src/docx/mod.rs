//! Filling a Word template: its blanks are text in square brackets, `[name]`, or content
//! controls nobody filled in yet. Everything else in the file stays as it was made.

pub mod fill;
pub mod make;
pub mod template;
pub mod view;

pub use fill::{Answers, Copies, Place, Value, fill};
pub use template::{Blank, Part, Template};
