//! MacLisp's RANDOM (ARITH.93): an additive generator over a 71-word
//! table, x[n] = x[n-71] + x[n-35] mod 2^36, started from the state that
//! was saved in the HAUNT.EXE core image.

use crate::rng_state;

const MASK36: u64 = (1u64 << 36) - 1;
const LRBLOCK: usize = 71;

#[derive(Clone)]
pub struct Random {
    rnows: usize,
    rback: usize,
    block: [u64; LRBLOCK],
}

impl Random {
    pub fn from_image() -> Random {
        Random { rnows: rng_state::RNOWS, rback: rng_state::RBACK, block: rng_state::RBLOCK }
    }

    /// (RANDOM) -- one raw 36-bit word.
    pub fn next_word(&mut self) -> u64 {
        // RNDM0: SOSGE T,RBACK / JRST RNDM1
        let t = if self.rback == 0 { LRBLOCK - 1 } else { self.rback - 1 };
        self.rback = t;
        // RNDM1A: SOSGE D,RNOWS / JRST RNDM2
        let d = if self.rnows == 0 { LRBLOCK - 1 } else { self.rnows - 1 };
        self.rnows = d;
        let tt = (self.block[t] + self.block[d]) & MASK36;
        self.block[d] = tt;
        tt
    }

    /// (RANDOM n) -- a fixnum in 0..n-1 (0 for n <= 0).
    pub fn random(&mut self, n: i64) -> i64 {
        let w = self.next_word();
        if n <= 0 {
            return 0;
        }
        let d = w & !(1u64 << 35); // TLZ D,400000
        (d % n as u64) as i64
    }
}
