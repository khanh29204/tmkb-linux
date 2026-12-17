//! Feature-report transport. `HidTransport` talks to hidraw through hidapi;
//! `LogTransport` records every packet and never touches hardware (dry-run, tests).

use std::sync::Mutex;
use std::collections::VecDeque;

use crate::Error;

pub trait Transport: Send {
    /// `buf[0]` is the report ID.
    fn set_feature(&self, buf: &[u8]) -> Result<(), Error>;
    /// `buf[0]` must hold the report ID; returns bytes read (including the ID).
    fn get_feature(&self, buf: &mut [u8]) -> Result<usize, Error>;
}

pub struct HidTransport {
    dev: hidapi::HidDevice,
}

impl HidTransport {
    pub fn new(dev: hidapi::HidDevice) -> Self {
        Self { dev }
    }
}

impl Transport for HidTransport {
    fn set_feature(&self, buf: &[u8]) -> Result<(), Error> {
        Ok(self.dev.send_feature_report(buf)?)
    }
    fn get_feature(&self, buf: &mut [u8]) -> Result<usize, Error> {
        Ok(self.dev.get_feature_report(buf)?)
    }
}

/// Direction of a logged packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Set,
    Get,
}

/// Records packets instead of sending them. Reads answer with queued replies
/// (or zeros), so the protocol code can run without a keyboard.
#[derive(Default)]
pub struct LogTransport {
    pub log: Mutex<Vec<(Dir, Vec<u8>)>>,
    pub replies: Mutex<VecDeque<Vec<u8>>>,
}

impl LogTransport {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn push_reply(&self, r: Vec<u8>) {
        self.replies.lock().unwrap().push_back(r);
    }
    pub fn sets(&self) -> Vec<Vec<u8>> {
        self.log.lock().unwrap().iter().filter(|(d, _)| *d == Dir::Set).map(|(_, b)| b.clone()).collect()
    }
}

impl Transport for LogTransport {
    fn set_feature(&self, buf: &[u8]) -> Result<(), Error> {
        self.log.lock().unwrap().push((Dir::Set, buf.to_vec()));
        Ok(())
    }
    fn get_feature(&self, buf: &mut [u8]) -> Result<usize, Error> {
        let id = buf[0];
        buf.fill(0);
        buf[0] = id;
        if let Some(r) = self.replies.lock().unwrap().pop_front() {
            let n = r.len().min(buf.len());
            buf[..n].copy_from_slice(&r[..n]);
        }
        self.log.lock().unwrap().push((Dir::Get, buf.to_vec()));
        Ok(buf.len())
    }
}
