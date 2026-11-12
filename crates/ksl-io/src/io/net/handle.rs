//! 套接字句柄.
//!
//! 语言层只持有身份与共享关闭标志; 字节流由网络引擎持有.
//! 句柄关闭时置位标志并通知引擎, 由引擎唤醒等待中的操作.

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use arcstr::ArcStr;

use super::engine::EngineHandle;

/// 已连接字节流的语言层句柄.
pub struct SocketHandle {
    engine: EngineHandle,
    id: u64,
    peer: ArcStr,
    closed: Arc<AtomicBool>,
}

impl SocketHandle {
    pub(super) fn new(
        engine: EngineHandle,
        id: u64,
        peer: String,
        closed: Arc<AtomicBool>,
    ) -> Self {
        Self {
            engine,
            id,
            peer: ArcStr::from(peer),
            closed,
        }
    }

    /// 运行时内的套接字编号.
    #[must_use]
    pub fn id(&self) -> u64 {
        self.id
    }

    /// 对端地址.
    #[must_use]
    pub fn peer(&self) -> ArcStr {
        self.peer.clone()
    }

    /// 句柄是否已关闭.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }

    /// 关闭套接字并通知网络引擎.
    pub fn close(&self) {
        if !self.closed.swap(true, Ordering::AcqRel) {
            self.engine.close_socket(self.id);
        }
    }
}

impl Drop for SocketHandle {
    fn drop(&mut self) {
        self.close();
    }
}

impl fmt::Debug for SocketHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<socket>")
    }
}

/// TCP 监听器的语言层句柄.
pub struct TcpListenerHandle {
    engine: EngineHandle,
    id: u64,
    port: u16,
    closed: Arc<AtomicBool>,
}

impl TcpListenerHandle {
    pub(super) fn new(
        engine: EngineHandle,
        id: u64,
        port: u16,
        closed: Arc<AtomicBool>,
    ) -> Self {
        Self {
            engine,
            id,
            port,
            closed,
        }
    }

    /// 运行时内的监听器编号.
    #[must_use]
    pub fn id(&self) -> u64 {
        self.id
    }

    /// 实际监听端口.
    #[must_use]
    pub fn local_port(&self) -> u16 {
        self.port
    }

    /// 句柄是否已关闭.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }

    /// 关闭监听器并通知网络引擎.
    pub fn close(&self) {
        if !self.closed.swap(true, Ordering::AcqRel) {
            self.engine.close_listener(self.id);
        }
    }
}

impl Drop for TcpListenerHandle {
    fn drop(&mut self) {
        self.close();
    }
}

impl fmt::Debug for TcpListenerHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<tcp-listener>")
    }
}
