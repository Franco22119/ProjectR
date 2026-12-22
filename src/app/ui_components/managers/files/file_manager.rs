use crate::app::ui_components::managers::files::errors::FileManagerError;
use std::{
    collections::HashMap,
    fs::File,
    io::{Read, Write},
    path::PathBuf,
};

/// 1KiB chunks
const CHUNK_SIZE: usize = 1024;

pub struct FileManager {
    sending: HashMap<u16, FileSendState>,
    receiving: HashMap<u16, FileReceiveState>,
}

struct FileSendState {
    file: File,
    done: bool,
    pending: Option<Vec<u8>>,
}

struct FileReceiveState {
    file: File,
    received: usize,
    expected_size: usize,
    done: bool,
}

impl Default for FileManager {
    fn default() -> Self {
        Self::new()
    }
}

impl FileManager {
    pub fn new() -> Self {
        Self {
            sending: HashMap::new(),
            receiving: HashMap::new(),
        }
    }

    pub fn begin_send(&mut self, path: PathBuf, sid: u16) -> Result<(), FileManagerError> {
        let file = File::open(path).map_err(FileManagerError::IoError)?;
        self.sending.insert(
            sid,
            FileSendState {
                file,
                done: false,
                pending: None,
            },
        );
        Ok(())
    }

    pub fn begin_receive(
        &mut self,
        path: PathBuf,
        sid: u16,
        size: usize,
    ) -> Result<(), FileManagerError> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .map_err(|e| FileManagerError::FileCreateError(e.to_string()))?;
        }
        let file =
            File::create(path).map_err(|e| FileManagerError::FileCreateError(e.to_string()))?;
        self.receiving.insert(
            sid,
            FileReceiveState {
                file,
                received: 0,
                expected_size: size,
                done: false,
            },
        );
        Ok(())
    }

    pub fn finish_send(&mut self, sid: u16) {
        self.sending.remove(&sid);
    }

    pub fn finish_receive(&mut self, sid: u16) {
        self.receiving.remove(&sid);
    }

    pub fn is_sending_done(&self, sid: u16) -> bool {
        if let Some(state) = self.sending.get(&sid) {
            state.done
        } else {
            true
        }
    }

    pub fn is_receiving_done(&self, sid: u16) -> bool {
        if let Some(state) = self.receiving.get(&sid) {
            state.done
        } else {
            true
        }
    }

    pub fn peek_send_chunk(&mut self) -> Result<Option<(u16, &[u8])>, FileManagerError> {
        for (sid, state) in self.sending.iter_mut() {
            if state.done {
                continue;
            }

            if state.pending.is_none() {
                let mut buf = vec![0; CHUNK_SIZE];
                let n = state.file.read(&mut buf)?;

                if n == 0 {
                    // No marcar done todavía: dejar pending=Some([]) para que SCTP haga stream.finish()
                    state.pending = Some(vec![]); // EOF
                } else {
                    buf.truncate(n);
                    state.pending = Some(buf);
                }
            }

            if let Some(ref bytes) = state.pending {
                return Ok(Some((*sid, bytes.as_slice())));
            }
        }
        Ok(None)
    }

    pub fn commit_sent_chunk(&mut self, sid: u16) {
        if let Some(state) = self.sending.get_mut(&sid) {
            state.pending = None;
        }
    }

    pub fn write_received_chunk(&mut self, sid: u16, data: &[u8]) -> Result<(), FileManagerError> {
        if let Some(state) = self.receiving.get_mut(&sid)
            && !state.done
        {
            if data.is_empty() {
                state.done = true;
            } else {
                let remaining = state.expected_size.saturating_sub(state.received);
                let to_write = data.len().min(remaining);
                if to_write > 0 {
                    state.file.write_all(&data[..to_write])?;
                    state.received += to_write;
                }
                if state.received >= state.expected_size {
                    state.done = true;
                }
            }
        }
        Ok(())
    }
}
