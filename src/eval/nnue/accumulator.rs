use super::ACC_SIZE;
use super::loader::Network;

#[repr(C, align(64))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Accumulator {
    pub state: [i16; ACC_SIZE],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Accumulators {
    pub white: Accumulator,
    pub black: Accumulator,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct AccumulatorDelta {
    pub adds_w: [u16; 2],
    pub dels_w: [u16; 2],
    pub adds_b: [u16; 2],
    pub dels_b: [u16; 2],
    pub num_adds: u8,
    pub num_dels: u8,
    pub computed: bool,
}

impl AccumulatorDelta {
    #[inline(always)]
    pub fn reset(&mut self) {
        self.num_adds = 0;
        self.num_dels = 0;
        self.computed = false;
    }

    #[inline(always)]
    pub fn push_add(&mut self, w_idx: u16, b_idx: u16) {
        let idx = self.num_adds as usize;
        self.adds_w[idx] = w_idx;
        self.adds_b[idx] = b_idx;
        self.num_adds += 1;
    }

    #[inline(always)]
    pub fn push_del(&mut self, w_idx: u16, b_idx: u16) {
        let idx = self.num_dels as usize;
        self.dels_w[idx] = w_idx;
        self.dels_b[idx] = b_idx;
        self.num_dels += 1;
    }
}

impl Accumulator {
    pub fn new() -> Self {
        Self {
            state: [0; ACC_SIZE],
        }
    }

    #[inline(always)]
    pub fn init_with_biases(&mut self, network: &Network) {
        self.state.copy_from_slice(&network.transformer_biases);
    }

    #[inline(always)]
    pub fn copy_from(&mut self, prev: &Accumulator) {
        self.state.copy_from_slice(&prev.state);
    }

    #[inline(always)]
    pub fn add_feature(&mut self, feature_idx: usize, network: &Network) {
        let start = feature_idx * ACC_SIZE;
        let weights = &network.transformer_weights[start..start + ACC_SIZE];
        for (i, item) in weights.iter().enumerate().take(ACC_SIZE) {
            self.state[i] += *item;
        }
    }

    #[inline(always)]
    pub fn add_feature_from(&mut self, prev: &Accumulator, feature_idx: usize, network: &Network) {
        let start = feature_idx * ACC_SIZE;
        let weights = &network.transformer_weights[start..start + ACC_SIZE];
        for (i, item) in weights.iter().enumerate().take(ACC_SIZE) {
            self.state[i] = prev.state[i] + *item;
        }
    }

    #[inline(always)]
    pub fn remove_feature(&mut self, feature_idx: usize, network: &Network) {
        let start = feature_idx * ACC_SIZE;
        let weights = &network.transformer_weights[start..start + ACC_SIZE];
        for (i, item) in weights.iter().enumerate().take(ACC_SIZE) {
            self.state[i] -= *item;
        }
    }

    #[inline(always)]
    pub fn add_1_sub_1(&mut self, add_idx: usize, remove_idx: usize, network: &Network) {
        let add_start = add_idx * ACC_SIZE;
        let remove_start = remove_idx * ACC_SIZE;
        let add_weights = &network.transformer_weights[add_start..add_start + ACC_SIZE];
        let remove_weights = &network.transformer_weights[remove_start..remove_start + ACC_SIZE];
        for i in 0..ACC_SIZE {
            self.state[i] += add_weights[i] - remove_weights[i];
        }
    }

    #[inline(always)]
    pub fn add_1_sub_1_from(
        &mut self,
        prev: &Accumulator,
        add_idx: usize,
        remove_idx: usize,
        network: &Network,
    ) {
        let add_start = add_idx * ACC_SIZE;
        let remove_start = remove_idx * ACC_SIZE;
        let add_weights = &network.transformer_weights[add_start..add_start + ACC_SIZE];
        let remove_weights = &network.transformer_weights[remove_start..remove_start + ACC_SIZE];
        for i in 0..ACC_SIZE {
            self.state[i] = prev.state[i] + add_weights[i] - remove_weights[i];
        }
    }

    #[inline(always)]
    pub fn add_1_sub_2(
        &mut self,
        add_idx: usize,
        remove_idx1: usize,
        remove_idx2: usize,
        network: &Network,
    ) {
        let add_start = add_idx * ACC_SIZE;
        let remove1_start = remove_idx1 * ACC_SIZE;
        let remove2_start = remove_idx2 * ACC_SIZE;
        let add_weights = &network.transformer_weights[add_start..add_start + ACC_SIZE];
        let remove1_weights = &network.transformer_weights[remove1_start..remove1_start + ACC_SIZE];
        let remove2_weights = &network.transformer_weights[remove2_start..remove2_start + ACC_SIZE];
        for i in 0..ACC_SIZE {
            self.state[i] += add_weights[i] - remove1_weights[i] - remove2_weights[i];
        }
    }

    #[inline(always)]
    pub fn add_1_sub_2_from(
        &mut self,
        prev: &Accumulator,
        add_idx: usize,
        remove_idx1: usize,
        remove_idx2: usize,
        network: &Network,
    ) {
        let add_start = add_idx * ACC_SIZE;
        let remove1_start = remove_idx1 * ACC_SIZE;
        let remove2_start = remove_idx2 * ACC_SIZE;
        let add_weights = &network.transformer_weights[add_start..add_start + ACC_SIZE];
        let remove1_weights = &network.transformer_weights[remove1_start..remove1_start + ACC_SIZE];
        let remove2_weights = &network.transformer_weights[remove2_start..remove2_start + ACC_SIZE];
        for i in 0..ACC_SIZE {
            self.state[i] =
                prev.state[i] + add_weights[i] - remove1_weights[i] - remove2_weights[i];
        }
    }

    #[inline(always)]
    pub fn add_2_sub_2(
        &mut self,
        add_idx1: usize,
        add_idx2: usize,
        remove_idx1: usize,
        remove_idx2: usize,
        network: &Network,
    ) {
        let add1_start = add_idx1 * ACC_SIZE;
        let add2_start = add_idx2 * ACC_SIZE;
        let remove1_start = remove_idx1 * ACC_SIZE;
        let remove2_start = remove_idx2 * ACC_SIZE;
        let a1 = &network.transformer_weights[add1_start..add1_start + ACC_SIZE];
        let a2 = &network.transformer_weights[add2_start..add2_start + ACC_SIZE];
        let r1 = &network.transformer_weights[remove1_start..remove1_start + ACC_SIZE];
        let r2 = &network.transformer_weights[remove2_start..remove2_start + ACC_SIZE];
        for i in 0..ACC_SIZE {
            self.state[i] += a1[i] + a2[i] - r1[i] - r2[i];
        }
    }

    #[inline(always)]
    pub fn add_2_sub_2_from(
        &mut self,
        prev: &Accumulator,
        add_idx1: usize,
        add_idx2: usize,
        remove_idx1: usize,
        remove_idx2: usize,
        network: &Network,
    ) {
        let add1_start = add_idx1 * ACC_SIZE;
        let add2_start = add_idx2 * ACC_SIZE;
        let remove1_start = remove_idx1 * ACC_SIZE;
        let remove2_start = remove_idx2 * ACC_SIZE;
        let a1 = &network.transformer_weights[add1_start..add1_start + ACC_SIZE];
        let a2 = &network.transformer_weights[add2_start..add2_start + ACC_SIZE];
        let r1 = &network.transformer_weights[remove1_start..remove1_start + ACC_SIZE];
        let r2 = &network.transformer_weights[remove2_start..remove2_start + ACC_SIZE];
        for i in 0..ACC_SIZE {
            self.state[i] = prev.state[i] + a1[i] + a2[i] - r1[i] - r2[i];
        }
    }
}

impl Default for Accumulator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::state::BoardState;
    use crate::common::side::Side;

    #[test]
    fn test_accumulator_new() {
        let acc = Accumulator::new();
        assert_eq!(acc.state, [0i16; ACC_SIZE]);
    }

    #[test]
    fn test_accumulator_incremental_updates() {
        // Construct mock network in memory
        let mut network = Network::new_boxed();
        network.transformer_biases.fill(10);
        // Fill row 5 with 1s
        for i in 0..ACC_SIZE {
            network.transformer_weights[5 * ACC_SIZE + i] = 1;
        }

        let mut acc = Accumulator::new();
        acc.init_with_biases(&network);
        assert_eq!(acc.state, [10i16; ACC_SIZE]);

        acc.add_feature(5, &network);
        assert_eq!(acc.state, [11i16; ACC_SIZE]);

        acc.remove_feature(5, &network);
        assert_eq!(acc.state, [10i16; ACC_SIZE]);
    }

    #[test]
    fn test_accumulator_refresh_starting_position() {
        let mut network = Network::new_boxed();
        network.transformer_biases.fill(5);
        network.transformer_weights.fill(1);

        let mut board = BoardState::default();
        board.refresh_accumulator(Side::White, &network);

        let idx = board.history.index;
        assert_ne!(board.history.accumulators[idx].white.state[0], 5);
        assert_ne!(board.history.accumulators[idx].white.state[0], 0);
    }

    #[test]
    fn test_accumulator_add_2_sub_2() {
        let mut network = Network::new_boxed();
        network.transformer_biases.fill(100);
        // Fill some weight rows with arbitrary numbers
        for i in 0..ACC_SIZE {
            network.transformer_weights[ACC_SIZE + i] = 5;
            network.transformer_weights[2 * ACC_SIZE + i] = 12;
            network.transformer_weights[3 * ACC_SIZE + i] = -3;
            network.transformer_weights[4 * ACC_SIZE + i] = 8;
        }

        let mut acc_expected = Accumulator::new();
        acc_expected.init_with_biases(&network);
        acc_expected.add_feature(1, &network);
        acc_expected.add_feature(2, &network);
        acc_expected.remove_feature(3, &network);
        acc_expected.remove_feature(4, &network);

        let mut acc_actual = Accumulator::new();
        acc_actual.init_with_biases(&network);
        acc_actual.add_2_sub_2(1, 2, 3, 4, &network);

        assert_eq!(acc_expected.state, acc_actual.state);
    }

    #[test]
    fn test_accumulator_fused_from_updates() {
        let mut network = Network::new_boxed();
        network.transformer_biases.fill(42);
        for i in 0..ACC_SIZE {
            network.transformer_weights[ACC_SIZE + i] = 5;
            network.transformer_weights[2 * ACC_SIZE + i] = 12;
            network.transformer_weights[3 * ACC_SIZE + i] = -3;
            network.transformer_weights[4 * ACC_SIZE + i] = 8;
        }

        let mut base = Accumulator::new();
        base.init_with_biases(&network);

        let mut copied = Accumulator::new();
        copied.copy_from(&base);
        assert_eq!(copied.state, base.state);

        let mut exp_add1 = base;
        exp_add1.add_feature(1, &network);
        let mut act_add1 = Accumulator::new();
        act_add1.add_feature_from(&base, 1, &network);
        assert_eq!(act_add1.state, exp_add1.state);

        let mut exp_1_1 = base;
        exp_1_1.add_feature(1, &network);
        exp_1_1.remove_feature(3, &network);
        let mut act_1_1 = Accumulator::new();
        act_1_1.add_1_sub_1_from(&base, 1, 3, &network);
        assert_eq!(act_1_1.state, exp_1_1.state);

        let mut exp_1_2 = base;
        exp_1_2.add_feature(1, &network);
        exp_1_2.remove_feature(3, &network);
        exp_1_2.remove_feature(4, &network);
        let mut act_1_2 = Accumulator::new();
        act_1_2.add_1_sub_2_from(&base, 1, 3, 4, &network);
        assert_eq!(act_1_2.state, exp_1_2.state);

        let mut exp_2_2 = base;
        exp_2_2.add_feature(1, &network);
        exp_2_2.add_feature(2, &network);
        exp_2_2.remove_feature(3, &network);
        exp_2_2.remove_feature(4, &network);
        let mut act_2_2 = Accumulator::new();
        act_2_2.add_2_sub_2_from(&base, 1, 2, 3, 4, &network);
        assert_eq!(act_2_2.state, exp_2_2.state);
    }
}
