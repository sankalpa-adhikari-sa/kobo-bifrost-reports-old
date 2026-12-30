//! Filling an Excel template without rebuilding it: only the cells, rows and references that
//! have to change are touched, everything else in the file stays as it was made.

pub mod across;
pub mod columns;
pub mod dom;
pub mod fill;
pub mod package;
pub mod pictures;
pub mod refs;
pub mod styles;
pub mod view;

pub use fill::{CellOut, CellValue, GroupRows, ListFill, SheetFill, fill_sheet, recalculate};
pub use package::Package;
pub use refs::Block;
