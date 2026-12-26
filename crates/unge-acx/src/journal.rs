//! Single-writer, fsynced, hash-chained replay journal. Not a Document/Undo store.
use crate::{AcxError, LogCheckpoint, Result, hash_bytes};
use crate::{
    LogEncoding,
    log_frames::{Frame, LogBudget, digest},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{File, OpenOptions},
    io::{BufReader, Seek, SeekFrom, Write},
    path::Path,
};
use unge_core::Id;
use unge_executor::RunSummary;

const MAX_PAYLOAD: usize = 4 * crate::MAX_MESSAGE_BYTES;
const MAX_LINE: usize = 2 * MAX_PAYLOAD + 4096;

#[derive(Debug, Clone, Copy)]
pub struct JournalOptions {
    pub max_bytes: u64,
}
impl Default for JournalOptions {
    fn default() -> Self {
        Self {
            max_bytes: 256 * 1024 * 1024,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JournalUsage {
    /// Bytes confirmed by sync, or validated and synced when reopening.
    pub bytes: u64,
    pub max_bytes: u64,
    /// Original frame bytes (including newlines) and cumulative replay bound.
    pub decoded_bytes: u64,
    pub max_decoded_bytes: u64,
    pub commits: usize,
    pub receipts: usize,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Event {
    HostBound {
        checkpoint: LogCheckpoint,
    },
    Opened {
        version: u32,
        document: Id,
        provider: String,
    },
    Rotated {
        provider: String,
    },
    Started {
        commit: String,
        provider: String,
        request_hash: String,
        authorization_hash: String,
        job: bool,
        recovery: bool,
    },
    Finished {
        commit: String,
        execution: Value,
        receipt: Value,
        job: Option<RunSummary>,
        recovery: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        host_checkpoint: Option<LogCheckpoint>,
    },
}
#[derive(Default)]
pub(super) struct Replay {
    pub execution: Option<Value>,
    pub recovery: Option<Value>,
    pub recovery_started: bool,
    pub job: Option<RunSummary>,
    pub is_job: bool,
    pub authorization_hash: String,
    provider: String,
    request_hash: String,
}
pub(super) struct Journal {
    file: File,
    pub document: Id,
    pub provider: String,
    pub records: BTreeMap<String, Replay>,
    pub receipts: BTreeMap<String, Value>,
    budget: LogBudget,
    sequence: u64,
    previous: String,
    poisoned: bool,
    reserved: BTreeSet<(String, bool)>,
    prefixes: Vec<String>,
    pub host_checkpoint: Option<LogCheckpoint>,
}
fn corrupt(message: impl ToString) -> AcxError {
    AcxError::new("storage_corrupt", message)
}
fn unavailable(message: impl ToString) -> AcxError {
    AcxError::new("storage_unavailable", message)
}
impl Journal {
    pub fn open(
        path: &Path,
        document: Id,
        provider: String,
        options: JournalOptions,
        encoding: LogEncoding,
    ) -> Result<Self> {
        if options.max_bytes < 1024 {
            return Err(AcxError::new(
                "invalid_policy",
                "journal capacity must be at least 1024 bytes",
            ));
        }
        let mut create_options = OpenOptions::new();
        create_options.read(true).write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            create_options.mode(0o600);
        }
        let (file, created) = match create_options.open(path) {
            Ok(file) => (file, true),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (
                OpenOptions::new()
                    .read(true)
                    .write(true)
                    .open(path)
                    .map_err(unavailable)?,
                false,
            ),
            Err(e) => return Err(unavailable(e)),
        };
        file.try_lock().map_err(|e| match e {
            std::fs::TryLockError::WouldBlock => {
                AcxError::new("storage_locked", "another writer owns this journal")
            }
            std::fs::TryLockError::Error(error) => unavailable(error),
        })?;
        let bytes = file.metadata().map_err(unavailable)?.len();
        if bytes > options.max_bytes {
            return Err(AcxError::new(
                "storage_full",
                "journal exceeds configured size",
            ));
        }
        let mut journal = Self {
            file,
            document,
            provider,
            records: BTreeMap::new(),
            receipts: BTreeMap::new(),
            budget: LogBudget::new(options.max_bytes, MAX_LINE, encoding),
            sequence: 0,
            previous: String::new(),
            poisoned: false,
            reserved: BTreeSet::new(),
            prefixes: Vec::new(),
            host_checkpoint: None,
        };
        if created {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                journal
                    .file
                    .set_permissions(std::fs::Permissions::from_mode(0o600))
                    .map_err(unavailable)?;
            }
            journal.append(
                Event::Opened {
                    version: 1,
                    document,
                    provider: journal.provider.clone(),
                },
                None,
                None,
            )?;
            let parent = path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."));
            #[cfg(unix)]
            File::open(parent)
                .and_then(|f| f.sync_all())
                .map_err(unavailable)?;
            #[cfg(not(unix))]
            let _ = parent;
        } else {
            if bytes == 0 {
                return Err(corrupt("existing journal is empty"));
            }
            let mut reader = BufReader::new(journal.file.try_clone().map_err(unavailable)?);
            while let Some(frame) =
                journal
                    .budget
                    .read(&mut reader, journal.sequence, &journal.previous)?
            {
                if frame.payload.len() > MAX_PAYLOAD {
                    return Err(corrupt("oversized journal payload"));
                }
                let event: Event = serde_json::from_str(&frame.payload).map_err(corrupt)?;
                journal.validate(&event)?;
                journal.apply(event);
                journal.sequence += 1;
                journal.prefixes.push(frame.hash.clone());
                journal.previous = frame.hash;
            }
            if journal.document != document {
                return Err(AcxError::new(
                    "document_mismatch",
                    "journal belongs to another Document",
                ));
            }
        }
        journal.file.seek(SeekFrom::End(0)).map_err(unavailable)?;
        // A previous writer may have written a valid frame but failed to sync it.
        // Confirm the validated prefix before serving any restored result.
        journal.file.sync_all().map_err(unavailable)?;
        Ok(journal)
    }
    pub fn checkpoint(&self) -> LogCheckpoint {
        LogCheckpoint {
            identity: self.prefixes[0].clone(),
            sequence: self.sequence,
            hash: self.previous.clone(),
        }
    }
    pub fn verify_prefix(&self, checkpoint: &LogCheckpoint) -> Result<()> {
        self.check()?;
        let index = checkpoint
            .sequence
            .checked_sub(1)
            .and_then(|i| usize::try_from(i).ok());
        if checkpoint.identity != self.prefixes[0]
            || index.and_then(|i| self.prefixes.get(i)) != Some(&checkpoint.hash)
        {
            return Err(corrupt(
                "replay log is from another generation or was rolled back",
            ));
        }
        Ok(())
    }
    pub fn bind_host(&mut self, checkpoint: LogCheckpoint) -> Result<()> {
        self.append(Event::HostBound { checkpoint }, None, None)
    }
    pub fn check(&self) -> Result<()> {
        if self.poisoned {
            Err(unavailable(
                "journal write failed; stop effects and inspect storage",
            ))
        } else {
            Ok(())
        }
    }
    pub fn usage(&self) -> JournalUsage {
        JournalUsage {
            bytes: self.budget.bytes,
            max_bytes: self.budget.max_bytes,
            decoded_bytes: self.budget.decoded_bytes,
            max_decoded_bytes: self.budget.max_decoded_bytes,
            commits: self.records.len(),
            receipts: self.receipts.len(),
        }
    }
    fn validate(&self, event: &Event) -> Result<()> {
        if self.sequence == 0 {
            return match event {
                Event::Opened { version: 1, .. } => Ok(()),
                _ => Err(corrupt("missing or unsupported journal header")),
            };
        }
        match event {
            Event::HostBound { checkpoint } => {
                if self.host_checkpoint.is_some()
                    || !self.records.is_empty()
                    || checkpoint.sequence == 0
                    || checkpoint.identity.is_empty()
                    || checkpoint.hash.is_empty()
                {
                    Err(corrupt(
                        "invalid state pairing or legacy records require migration",
                    ))
                } else {
                    Ok(())
                }
            }
            Event::Opened { .. } => Err(corrupt("duplicate header")),
            Event::Rotated { provider } if provider.is_empty() || !self.reserved.is_empty() => {
                Err(corrupt("invalid rotation"))
            }
            Event::Rotated { .. } => Ok(()),
            Event::Started {
                commit,
                provider,
                authorization_hash,
                recovery,
                request_hash,
                job,
            } => {
                if provider != &self.provider || authorization_hash.is_empty() {
                    return Err(corrupt("invalid operation identity"));
                }
                match self.records.get(commit) {
                    None if !recovery => Ok(()),
                    Some(r)
                        if *recovery
                            && r.execution.is_some()
                            && !r.recovery_started
                            && !r.is_job
                            && !job
                            && authorization_hash == &r.authorization_hash
                            && request_hash == &r.request_hash =>
                    {
                        Ok(())
                    }
                    _ => Err(corrupt("duplicate or out-of-order start")),
                }
            }
            Event::Finished {
                commit,
                execution,
                receipt,
                recovery,
                job,
                host_checkpoint,
            } => {
                if self.host_checkpoint.is_some() != host_checkpoint.is_some()
                    || self
                        .host_checkpoint
                        .as_ref()
                        .zip(host_checkpoint.as_ref())
                        .is_some_and(|(old, next)| {
                            old.identity != next.identity
                                || old.sequence > next.sequence
                                || (old.sequence == next.sequence && old.hash != next.hash)
                        })
                {
                    return Err(corrupt("state pairing changed in completion"));
                }
                let r = self
                    .records
                    .get(commit)
                    .ok_or_else(|| corrupt("finish without start"))?;
                if (*recovery && (!r.recovery_started || r.recovery.is_some()))
                    || (!recovery && r.execution.is_some())
                {
                    return Err(corrupt("duplicate finish"));
                }
                let raw = execution["resultJson"]
                    .as_str()
                    .ok_or_else(|| corrupt("missing result bytes"))?;
                let result: Value = serde_json::from_str(raw).map_err(corrupt)?;
                let id = receipt["receiptId"]
                    .as_str()
                    .ok_or_else(|| corrupt("missing receipt ID"))?;
                if result != execution["result"]
                    || execution["receiptId"] != id
                    || self.receipts.contains_key(id)
                    || receipt["resultHash"] != hash_bytes(raw.as_bytes())
                    || receipt["requestHash"] != r.request_hash
                    || (!recovery && receipt["provider"] != r.provider)
                    || (*recovery && receipt["provider"] != self.provider)
                    || (!recovery && r.is_job != job.is_some())
                    || (*recovery && job.is_some())
                {
                    return Err(corrupt("invalid replay evidence"));
                }
                Ok(())
            }
        }
    }
    fn apply(&mut self, event: Event) {
        match event {
            Event::HostBound { checkpoint } => self.host_checkpoint = Some(checkpoint),
            Event::Opened {
                document, provider, ..
            } => {
                self.document = document;
                self.provider = provider;
            }
            Event::Rotated { provider } => self.provider = provider,
            Event::Started {
                commit,
                provider,
                request_hash,
                authorization_hash,
                job,
                recovery,
            } => {
                if recovery {
                    self.records.get_mut(&commit).unwrap().recovery_started = true;
                } else {
                    self.records.insert(
                        commit,
                        Replay {
                            provider,
                            request_hash,
                            authorization_hash,
                            is_job: job,
                            ..Replay::default()
                        },
                    );
                }
            }
            Event::Finished {
                commit,
                execution,
                receipt,
                job,
                recovery,
                host_checkpoint,
            } => {
                if let Some(checkpoint) = host_checkpoint {
                    self.host_checkpoint = Some(checkpoint);
                }
                let r = self.records.get_mut(&commit).unwrap();
                if recovery {
                    r.recovery = Some(execution);
                } else {
                    r.execution = Some(execution);
                    r.job = job;
                }
                self.receipts
                    .insert(receipt["receiptId"].as_str().unwrap().into(), receipt);
            }
        }
    }
    fn append(
        &mut self,
        event: Event,
        reserve: Option<(String, bool)>,
        release: Option<(String, bool)>,
    ) -> Result<()> {
        self.check()?;
        self.validate(&event)?;
        let payload = serde_json::to_string(&event).map_err(unavailable)?;
        if payload.len() > MAX_PAYLOAD {
            self.poisoned = true;
            return Err(unavailable("record exceeds journal frame limit"));
        }
        let hash = digest(self.sequence, &self.previous, &payload);
        let frame = Frame {
            sequence: self.sequence,
            previous: self.previous.clone(),
            payload,
            hash: hash.clone(),
        };
        let held = self.reserved.len() + usize::from(reserve.is_some())
            - usize::from(release.as_ref().is_some_and(|r| self.reserved.contains(r)));
        let (bytes, next_budget) = self
            .budget
            .prepare(&frame, (held as u64).saturating_mul(MAX_LINE as u64))?;
        if let Err(e) = self
            .file
            .write_all(&bytes)
            .and_then(|()| self.file.sync_all())
        {
            self.poisoned = true;
            return Err(unavailable(e));
        }
        self.budget = next_budget;
        self.sequence += 1;
        self.prefixes.push(hash.clone());
        self.previous = hash;
        if let Some(key) = reserve {
            self.reserved.insert(key);
        }
        if let Some(key) = release {
            self.reserved.remove(&key);
        }
        self.apply(event);
        Ok(())
    }
    pub fn begin(
        &mut self,
        commit: &str,
        request_hash: &str,
        authorization_hash: &str,
        job: bool,
        recovery: bool,
    ) -> Result<()> {
        self.append(
            Event::Started {
                commit: commit.into(),
                provider: self.provider.clone(),
                request_hash: request_hash.into(),
                authorization_hash: authorization_hash.into(),
                job,
                recovery,
            },
            Some((commit.into(), recovery)),
            None,
        )
    }
    pub fn finish(
        &mut self,
        commit: &str,
        execution: Value,
        receipt: Value,
        job: Option<RunSummary>,
        recovery: bool,
        host_checkpoint: Option<LogCheckpoint>,
    ) -> Result<()> {
        self.append(
            Event::Finished {
                commit: commit.into(),
                execution,
                receipt,
                job,
                recovery,
                host_checkpoint,
            },
            None,
            Some((commit.into(), recovery)),
        )
    }
    pub fn rotate(&mut self, provider: String) -> Result<()> {
        self.check()?;
        if !self.reserved.is_empty() {
            return Err(AcxError::new(
                "execution_busy",
                "durable operation is still pending",
            ));
        }
        self.append(Event::Rotated { provider }, None, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn path() -> std::path::PathBuf {
        std::env::temp_dir().join(format!("unge-log-{}", Id::new_v4()))
    }
    fn open_plain(path: &Path, doc: Id, provider: &str) -> Result<Journal> {
        Journal::open(
            path,
            doc,
            provider.into(),
            JournalOptions::default(),
            LogEncoding::Plain,
        )
    }
    fn start(j: &mut Journal, id: &str) -> Result<()> {
        j.begin(id, "request", "authorization", false, false)
    }
    #[test]
    fn compressed_journal_reserves_space_and_recovers_usage_across_modes() {
        let path = path();
        let doc = Id::new_v4();
        let options = JournalOptions {
            max_bytes: MAX_LINE as u64,
        };
        let mut j = Journal::open(
            &path,
            doc,
            "provider".repeat(1024),
            options,
            LogEncoding::Zlib,
        )
        .unwrap();
        let usage = j.usage();
        assert!(usage.bytes < usage.decoded_bytes);
        assert_eq!(usage.bytes, std::fs::metadata(&path).unwrap().len());
        assert_eq!(usage.max_decoded_bytes, options.max_bytes * 4);
        assert_eq!(start(&mut j, "commit").unwrap_err().code, "storage_full");
        assert_eq!(j.usage(), usage);
        drop(j);

        let mut j = open_plain(&path, doc, "unused").unwrap();
        assert_eq!(j.usage().decoded_bytes, usage.decoded_bytes);
        assert_eq!(j.usage().max_decoded_bytes, j.usage().max_bytes);
        j.rotate("next".into()).unwrap();
        let mixed = j.usage();
        assert_eq!(
            mixed.bytes - usage.bytes,
            mixed.decoded_bytes - usage.decoded_bytes
        );
        drop(j);
        assert_eq!(open_plain(&path, doc, "unused").unwrap().usage(), mixed);
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    #[cfg(unix)]
    fn failed_start_write_poison_stops_further_admission() {
        let path = path();
        let doc = Id::new_v4();
        let mut j = open_plain(&path, doc, "provider").unwrap();
        let before = std::fs::read(&path).unwrap();
        j.file = File::open(&path).unwrap();
        j.file.try_lock().unwrap();
        assert_eq!(
            start(&mut j, "first").unwrap_err().code,
            "storage_unavailable"
        );
        assert_eq!(
            start(&mut j, "next").unwrap_err().code,
            "storage_unavailable"
        );
        assert!(j.records.is_empty());
        assert_eq!(std::fs::read(&path).unwrap(), before);
        drop(j);
        let j = open_plain(&path, doc, "unused").unwrap();
        assert!(j.records.is_empty());
        drop(j);
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    #[cfg(unix)]
    fn failed_finish_write_retains_only_the_durable_start() {
        let path = path();
        let doc = Id::new_v4();
        let mut j = open_plain(&path, doc, "provider").unwrap();
        start(&mut j, "commit").unwrap();
        j.file = File::open(&path).unwrap();
        j.file.try_lock().unwrap();
        let execution = serde_json::json!({"result":{},"resultJson":"{}","receiptId":"receipt"});
        let receipt = serde_json::json!({"receiptId":"receipt","resultHash":hash_bytes(b"{}"),"requestHash":"request","provider":"provider"});
        assert_eq!(
            j.finish("commit", execution, receipt, None, false, None)
                .unwrap_err()
                .code,
            "storage_unavailable"
        );
        assert!(j.records["commit"].execution.is_none());
        assert!(j.receipts.is_empty());
        drop(j);
        let j = open_plain(&path, doc, "unused").unwrap();
        assert!(j.records["commit"].execution.is_none());
        assert!(j.receipts.is_empty());
        drop(j);
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn checksum_and_unknown_version_rejected_without_repairing_history() {
        let path = path();
        let doc = Id::new_v4();
        let j = open_plain(&path, doc, "provider").unwrap();
        drop(j);
        let before = std::fs::read(&path).unwrap();
        let mut frame: Frame = serde_json::from_slice(&before).unwrap();
        frame.payload = frame.payload.replace("provider", "changed");
        let mut bytes = serde_json::to_vec(&frame).unwrap();
        bytes.push(b'\n');
        std::fs::write(&path, &bytes).unwrap();
        assert_eq!(
            open_plain(&path, doc, "unused").err().unwrap().code,
            "storage_corrupt"
        );
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        let event = Event::Opened {
            version: 2,
            document: doc,
            provider: "provider".into(),
        };
        let payload = serde_json::to_string(&event).unwrap();
        let frame = Frame {
            sequence: 0,
            previous: String::new(),
            hash: digest(0, "", &payload),
            payload,
        };
        let mut bytes = serde_json::to_vec(&frame).unwrap();
        bytes.push(b'\n');
        std::fs::write(&path, &bytes).unwrap();
        assert_eq!(
            open_plain(&path, doc, "unused").err().unwrap().code,
            "storage_corrupt"
        );
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        std::fs::remove_file(path).unwrap();
    }
}
