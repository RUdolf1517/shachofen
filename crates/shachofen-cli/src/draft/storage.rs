//! Compact ciphertext spool. The index contains one end offset per slot.
//! Consecutive equal offsets represent missing records.
use shachofen_v2::encrypted::ecc::Records;
use std::{
    cell::RefCell,
    fs::File,
    io::{self, Read, Seek, SeekFrom, Write},
};
/// Check the open descriptor before writing any archive or plaintext bytes.
pub(super) fn private_file() -> io::Result<File> {
    let file = tempfile::tempfile()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        let meta = file.metadata()?;
        if meta.nlink() != 0 || meta.mode() & 0o077 != 0 {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
    }
    Ok(file)
}

pub(super) struct Spool {
    file: RefCell<File>,
    ends: Vec<u64>,
}

impl Spool {
    pub fn new() -> io::Result<Self> {
        Ok(Self {
            file: RefCell::new(private_file()?),
            ends: vec![0],
        })
    }
}
impl Records for Spool {
    fn count(&self) -> usize {
        self.ends.len() - 1
    }
    fn append(&mut self, record: Option<Vec<u8>>) -> io::Result<()> {
        let mut end = self.ends[self.count()];
        if let Some(record) = record {
            if record.is_empty() || record.len() > shachofen_carrier::MAX_SEGMENT {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let next = end
                .checked_add(record.len() as u64)
                .ok_or(io::ErrorKind::InvalidData)?;
            let file = self.file.get_mut();
            file.seek(SeekFrom::Start(end))?;
            file.write_all(&record)?;
            end = next;
        }
        self.ends.push(end);
        Ok(())
    }
    fn load(&self, i: usize) -> io::Result<Option<Vec<u8>>> {
        if i >= self.count() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let start = self.ends[i];
        let len = self.ends[i + 1]
            .checked_sub(start)
            .and_then(|n| usize::try_from(n).ok())
            .filter(|&n| n <= shachofen_carrier::MAX_SEGMENT)
            .ok_or(io::ErrorKind::InvalidData)?;
        if len == 0 {
            return Ok(None);
        }
        let mut file = self.file.borrow_mut();
        file.seek(SeekFrom::Start(start))?;
        let mut record = vec![0; len];
        file.read_exact(&mut record)?;
        Ok(Some(record))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shachofen_v2::{
        Header,
        encrypted::{
            Credential, Suite,
            ecc::{Archive, Encoder, Layout},
        },
    };
    #[cfg(unix)]
    #[test]
    fn scratch_is_unlinked_and_private() {
        use std::os::unix::fs::MetadataExt;
        let meta = private_file().unwrap().metadata().unwrap();
        assert_eq!(meta.nlink(), 0);
        assert_eq!(meta.mode() & 0o777, 0o600);
    }

    #[test]
    fn invalid_spool_offsets_fail_without_writing() {
        let mut spool = Spool::new().unwrap();
        spool.ends = vec![0, u64::MAX];
        assert!(spool.append(Some(vec![1])).is_err());
        assert_eq!(spool.file.get_mut().metadata().unwrap().len(), 0);
        assert!(spool.load(0).is_err());
        spool.ends.push(0);
        assert!(spool.load(1).is_err());
        assert!(spool.load(usize::MAX).is_err());
    }

    #[test]
    fn multiple_groups_and_short_tail() {
        let key = Credential::read_key(&[4; 32][..]).unwrap();
        let mut archive = Archive {
            global: [0; 64],
            records: Spool::new().unwrap(),
        };
        let input: Vec<_> = (0..(4096 * 17 + 13)).map(|i| (i % 251) as u8).collect();
        let encoder = Encoder {
            header: Header::new(input.len() as u64, 4096).unwrap(),
            suite: Suite::default(),
            layout: Layout::default(),
            compressed: false,
        };
        encoder
            .write(&input[..], &key, Spool::new().unwrap(), |id, bytes| {
                if id == 0 {
                    archive.global.copy_from_slice(bytes)
                } else {
                    archive
                        .records
                        .append((!matches!(id, 1 | 2 | 10 | 18)).then(|| bytes.to_vec()))?
                }
                Ok(())
            })
            .unwrap();
        let mut out = Vec::new();
        let repairs = archive
            .decrypt_with_repairs(&mut out, input.len() as u64, &key, Spool::new().unwrap())
            .unwrap();
        assert_eq!(repairs, [0, 1, 9, 17]);
        assert_eq!(out, input);
    }
}
