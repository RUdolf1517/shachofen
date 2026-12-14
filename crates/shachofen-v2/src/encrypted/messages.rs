//! Bounded raw-key draft 0x87 messages for synthetic data only.
//! The caller owns and must protect the input buffers, including the key.
use super::{Credential, Header, Profile, Suite, auth, decrypt, encrypt};
use crate::{DEFAULT_SIZE, GLOBAL, LOCAL};
use std::io;
use zeroize::Zeroizing;

pub const MAX_MESSAGE: usize = 8 * 1024 * 1024;
pub const MAX_WIRE: usize =
    GLOBAL + MAX_MESSAGE + MAX_MESSAGE.div_ceil(DEFAULT_SIZE as usize) * (LOCAL + super::TAG);

/// Encrypt a single message with a 32-byte random key.
pub fn seal(key: &[u8; 32], data: &[u8]) -> io::Result<Vec<u8>> {
    if data.len() > MAX_MESSAGE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "message too large",
        ));
    }
    let header = Header::new(data.len() as u64, DEFAULT_SIZE)?;
    let mut wire = Vec::new();
    encrypt(
        data,
        &mut wire,
        header,
        Suite::default(),
        &Credential::read_key(&key[..])?,
    )?;
    Ok(wire)
}

/// Accept only this API's raw-key, fixed-size chunk profile.
pub fn open(key: &[u8; 32], wire: &[u8]) -> io::Result<Zeroizing<Vec<u8>>> {
    if wire.len() > MAX_WIRE {
        return Err(auth());
    }
    let profile = Profile::parse(wire, MAX_MESSAGE as u64, 0)?;
    if profile.header.chunk_size() != DEFAULT_SIZE
        || !matches!(profile.suite, Suite::ChaCha20Poly1305)
    {
        return Err(auth());
    }
    let mut data = Zeroizing::new(Vec::with_capacity(profile.header.payload_len() as usize));
    decrypt(
        wire,
        &mut *data,
        MAX_MESSAGE as u64,
        &Credential::read_key(&key[..])?,
    )?;
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boundaries_and_rejections() -> io::Result<()> {
        let key = [1; 32];
        for size in [0, 1, DEFAULT_SIZE as usize + 1] {
            let input = vec![3; size];
            let mut wire = seal(&key, &input)?;
            assert_eq!(*open(&key, &wire)?, input);
            assert_ne!(wire, seal(&key, &input)?);
            assert!(open(&[2; 32], &wire).is_err());
            assert!(open(&key, &wire[1..]).is_err());
            *wire.last_mut().unwrap() ^= 1;
            assert!(open(&key, &wire).is_err());
        }
        assert!(seal(&key, &vec![0; MAX_MESSAGE + 1]).is_err());
        assert!(open(&key, &vec![0; MAX_WIRE + 1]).is_err());
        Ok(())
    }
}
