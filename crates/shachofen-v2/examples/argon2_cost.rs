//! Release-mode cost comparison on public inputs. Does not select a wire profile.
use argon2::{Algorithm, Argon2, Block, Params, Version};
use std::{hint::black_box, time::Instant};
use zeroize::Zeroizing;

fn main() {
    println!("lanes,sample,elapsed_us");
    for sample in 0..=7 {
        let lanes = if sample % 2 == 0 { [1, 4] } else { [4, 1] };
        for p in lanes {
            let start = Instant::now();
            {
                let params = Params::new(65536, 3, p, Some(32)).unwrap();
                let mut blocks = Zeroizing::new(vec![Block::default(); params.block_count()]);
                let mut out = Zeroizing::new([0u8; 32]);
                Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
                    .hash_password_into_with_memory(
                        b"synthetic",
                        &[sample; 16],
                        &mut *out,
                        &mut blocks[..],
                    )
                    .unwrap();
                black_box(&*out);
            }
            if sample != 0 {
                println!("{p},{sample},{}", start.elapsed().as_micros());
            }
        }
    }
}
