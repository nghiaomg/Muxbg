use std::io::{Read, Write};

use muxbg_proto::geometry::Size;
use portable_pty::{native_pty_system, CommandBuilder};

pub use portable_pty::{Child, MasterPty};

use crate::command::CommandSpec;
use crate::size::pty_size;

#[derive(Debug, thiserror::Error)]
pub enum PtyError {
    #[error("pty error: {0}")]
    Pty(#[from] anyhow::Error),
}

pub struct PtyParts {
    pub master: Box<dyn MasterPty + Send>,
    pub reader: Box<dyn Read + Send>,
    pub writer: Box<dyn Write + Send>,
    pub child: Box<dyn Child + Send + Sync>,
}

pub struct PtyProcess {
    master: Option<Box<dyn MasterPty + Send>>,
    reader: Option<Box<dyn Read + Send>>,
    writer: Option<Box<dyn Write + Send>>,
    child: Option<Box<dyn Child + Send + Sync>>,
}

impl PtyProcess {
    pub fn spawn(spec: &CommandSpec, size: Size) -> Result<Self, PtyError> {
        let pty_system = native_pty_system();
        let pair = pty_system.openpty(pty_size(size))?;
        let mut command = CommandBuilder::new(&spec.program);
        command.args(&spec.args);
        if let Some(cwd) = &spec.cwd {
            command.cwd(cwd);
        }
        for (key, value) in &spec.env {
            command.env(key, value);
        }
        let child = pair.slave.spawn_command(command)?;
        drop(pair.slave);
        let master = pair.master;
        let reader = master.try_clone_reader()?;
        let writer = master.take_writer()?;
        Ok(Self {
            master: Some(master),
            reader: Some(reader),
            writer: Some(writer),
            child: Some(child),
        })
    }

    pub fn resize(&self, size: Size) -> Result<(), PtyError> {
        match &self.master {
            Some(master) => {
                master.resize(pty_size(size))?;
                Ok(())
            }
            None => Ok(()),
        }
    }

    pub fn process_id(&self) -> Option<u32> {
        self.child.as_ref().and_then(|child| child.process_id())
    }

    pub fn into_parts(mut self) -> Result<PtyParts, PtyError> {
        Ok(PtyParts {
            master: self.master.take().expect("master present"),
            reader: self.reader.take().expect("reader present"),
            writer: self.writer.take().expect("writer present"),
            child: self.child.take().expect("child present"),
        })
    }
}
