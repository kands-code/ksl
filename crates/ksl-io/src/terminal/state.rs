//! 终端原始模式的持有状态.
//!
//! 输入线程负责修改持有者与标记; 标记由同一运行时的临时守卫与宿主读取.
//! 宿主在恢复终端超时时也会直接清除标记.

use std::sync::atomic::{AtomicBool, Ordering};

/// 原始模式持有者.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RawModeHolder {
    /// 顶层语句或 Prelude.
    Entry,
    /// 普通任务.
    Task(u64),
    /// 交互编辑器会话.
    Session,
}

impl RawModeHolder {
    /// 把任务编号归一为持有者; Prelude 与顶层语句同为入口.
    #[must_use]
    pub fn from_owner(owner: Option<u64>, root: Option<u64>) -> Self {
        match owner {
            None => Self::Entry,
            Some(id) if Some(id) == root => Self::Entry,
            Some(id) => Self::Task(id),
        }
    }
}

/// 输入线程持有的逻辑状态.
#[derive(Default)]
pub struct TerminalState {
    holder: Option<RawModeHolder>,
    /// 同一持有者的嵌套租约层数; 持有者存在时至少为 1.
    depth: u32,
}

impl TerminalState {
    /// 当前原始模式持有者.
    #[must_use]
    pub fn holder(&self) -> Option<RawModeHolder> {
        self.holder
    }

    /// 登记原始模式持有者; 租约层数重置为 1.
    pub fn set_holder(&mut self, holder: RawModeHolder) {
        self.holder = Some(holder);
        self.depth = 1;
    }

    /// 同一持有者再次获取时增加租约层数.
    pub fn incref(&mut self) {
        self.depth = self.depth.saturating_add(1);
    }

    /// 释放一层租约; 返回释放后剩余层数.
    pub fn decref(&mut self) -> u32 {
        self.depth = self.depth.saturating_sub(1);
        self.depth
    }

    /// 清空持有者与租约层数, 返回被清除的持有者.
    pub fn clear(&mut self) -> Option<RawModeHolder> {
        self.depth = 0;
        self.holder.take()
    }
}

/// 终端模式标记; 由输入线程维护, 供临时守卫与宿主读取.
#[derive(Default)]
pub struct TerminalFlags {
    /// 终端是否可能仍处于原始模式.
    raw: AtomicBool,
    /// 是否存在原始模式持有者.
    held: AtomicBool,
}

impl TerminalFlags {
    /// 建立未进入原始模式且无持有者的标记.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 终端是否可能仍处于原始模式.
    #[must_use]
    pub fn raw_active(&self) -> bool {
        self.raw.load(Ordering::Relaxed)
    }

    /// 标记终端可能处于原始模式.
    pub fn mark_raw(&self) {
        self.raw.store(true, Ordering::Relaxed);
    }

    /// 清除原始模式标记.
    pub fn clear_raw(&self) {
        self.raw.store(false, Ordering::Relaxed);
    }

    /// 是否存在原始模式持有者.
    #[must_use]
    pub fn held(&self) -> bool {
        self.held.load(Ordering::Relaxed)
    }

    /// 设置持有者标记.
    pub fn set_held(&self, value: bool) {
        self.held.store(value, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::RawModeHolder;

    #[test]
    fn root_task_normalizes_to_entry_holder() {
        assert_eq!(RawModeHolder::from_owner(None, None), RawModeHolder::Entry);
        assert_eq!(
            RawModeHolder::from_owner(Some(7), Some(7)),
            RawModeHolder::Entry
        );
        assert_eq!(
            RawModeHolder::from_owner(Some(8), Some(7)),
            RawModeHolder::Task(8)
        );
    }
}
