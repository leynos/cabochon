//! Every call uses a fresh process and the same durable directory.
pub mod imported;
use std::{
    io::Write,
    process::{Command, Output, Stdio},
};

use pretty_assertions::assert_eq;
use serde_json::{Value, json};
use tempfile::TempDir;

pub type Failure = Box<dyn std::error::Error>;
pub struct Project(pub TempDir);

impl Project {
    pub fn new() -> Result<Self, Failure> { Ok(Self(tempfile::tempdir()?)) }

    fn request(&self, mode: &str, input: &[u8]) -> Result<Output, Failure> {
        let binary = env!("CARGO_BIN_EXE_cabochon-workspace");
        let mut command = if mode == "hosted" {
            let mut wrapper = Command::new("bash");
            wrapper.arg("../../scripts/test-hosted.sh").arg(binary);
            wrapper
        } else {
            Command::new(binary)
        };
        let mut child = command
            .arg(self.0.path())
            .arg(mode)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        child.stdin.take().ok_or("pipe")?.write_all(input)?;
        Ok(child.wait_with_output()?)
    }

    pub fn bytes(&self, mode: &str, input: &[u8]) -> Result<Vec<u8>, Failure> {
        let output = self.request(mode, input)?;
        if !output.status.success() {
            return Err(String::from_utf8(output.stderr)?.into());
        }
        Ok(output.stdout)
    }

    pub fn run(&self, input: impl serde::Serialize) -> Result<Value, Failure> {
        Ok(serde_json::from_slice(
            &self.bytes("", &serde_json::to_vec(&input)?)?,
        )?)
    }

    pub fn archive(&self) -> Result<Vec<u8>, Failure> { self.bytes("export", &[]) }

    pub fn reject(
        &self,
        mode: &str,
        request: impl serde::Serialize + std::fmt::Debug,
        reason: &str,
    ) -> Result<(), Failure> {
        let before = self.archive()?;
        let output = self.request(mode, &serde_json::to_vec(&request)?)?;
        let message = String::from_utf8(output.stderr)?;
        assert_eq!(output.status.success(), false, "accepted {request:?}");
        assert_eq!(message.contains(reason), true, "{message}");
        assert_eq!(
            self.archive()?,
            before,
            "rejected operation changed content"
        );
        Ok(())
    }

    pub fn create(&self, title: &str) -> Result<Value, Failure> {
        self.run(json!({"op":"create","folder":"","title":title,"text":"initial"}))
    }

    pub fn edit(&self, note: &Value, change: impl serde::Serialize) -> Result<Value, Failure> {
        self.run(edit(note, change))
    }
}
pub fn edit(note: &Value, change: impl serde::Serialize) -> Value {
    json!({"op":"edit","id":note.get("id"),"expected":note.get("revision"),"change":change})
}
