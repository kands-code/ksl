//! ksl 语言表面元数据.
//!
//! 名字, 签名, 类型与保留名集中在本层; 前端与运行时共同查询.

mod macros;

pub mod audio;
pub mod builtin;
pub mod capability;
pub mod data;
pub mod forms;
pub mod graphics;
pub mod names;
pub mod ops;
pub mod reserved;
