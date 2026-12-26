use std::alloc::{Layout, alloc_zeroed, handle_alloc_error};

use crate::eval::nnue::{ACC_SIZE, INPUT_SIZE};

#[repr(C, align(64))]
#[derive(Clone, Debug)]
pub struct Network {
    pub transformer_weights: [i16; INPUT_SIZE * ACC_SIZE],
    pub transformer_biases: [i16; ACC_SIZE],
    pub output_weights: [i16; ACC_SIZE * 2],
    pub output_bias: i16,
}

const EMBEDDED_NETWORK_BYTES: &[u8; std::mem::size_of::<Network>()] =
    include_bytes!("../../../resources/nnue.bin");

// Ensure embedded output weights stay within [-128, 128] so that
// val.clamp(0, 255) * weight fits in signed i16 (255 * 128 = 32640 <= 32767)
// for the AVX2 mullo_epi16 + madd_epi16 SCReLU path.
const _: () = {
    let base = std::mem::offset_of!(Network, output_weights);
    let mut i = 0;
    while i < ACC_SIZE * 2 {
        let off = base + i * 2;
        let w = i16::from_le_bytes([EMBEDDED_NETWORK_BYTES[off], EMBEDDED_NETWORK_BYTES[off + 1]]);
        assert!(
            w >= -128 && w <= 128,
            "nnue.bin output_weights must be in [-128, 128] for i16 SCReLU"
        );
        i += 1;
    }
};

static EMBEDDED_NETWORK: Network = unsafe { std::mem::transmute(*EMBEDDED_NETWORK_BYTES) };

impl Network {
    pub fn get_embedded() -> &'static Self {
        &EMBEDDED_NETWORK
    }

    // TODO: for tests, refactor
    pub fn new_boxed() -> Box<Self> {
        unsafe {
            let layout = Layout::new::<Self>();
            let ptr = alloc_zeroed(layout) as *mut Self;
            if ptr.is_null() {
                handle_alloc_error(layout);
            }
            Box::from_raw(ptr)
        }
    }

    pub fn randomize(&mut self) {
        use crate::common::random;
        for val in self.transformer_weights.iter_mut() {
            *val = random::next_i16_range(-10, 10);
        }
        for val in self.transformer_biases.iter_mut() {
            *val = random::next_i16_range(-10, 10);
        }
        for val in self.output_weights.iter_mut() {
            *val = random::next_i16_range(-10, 10);
        }
        self.output_bias = random::next_i16_range(-10, 10);
    }

    pub fn save_to_file(&self, path: &str) -> std::io::Result<()> {
        use std::fs::File;
        use std::io::Write;
        use std::slice::from_raw_parts;

        let mut file = File::create(path)?;
        let bytes = unsafe {
            from_raw_parts(
                self as *const Self as *const u8,
                std::mem::size_of::<Self>(),
            )
        };
        file.write_all(bytes)?;
        Ok(())
    }
}
