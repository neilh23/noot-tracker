//! Sound in four bits a frame (IMA ADPCM). Each frame is a step up or down from the frame
//! before it, and the size of the step follows how fast the sound moves. `build.rs` packs
//! the sound with this, and the module unpacks it.

/// The sizes a step can have.
pub const STEPS: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107,
    118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963,
    1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894,
    6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794,
    32767,
];
/// How far along `STEPS` each size of move goes: a small move makes the next step smaller,
/// and a large one makes it larger.
const MOVES: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];

/// Where the sound is, as a whole number of 16 bits, and which step is in use.
#[derive(Default)]
pub struct State {
    pub at: i32,
    pub step: usize,
}

impl State {
    /// Moves by the four bits of a frame, and gives where the sound is then. The lowest
    /// three bits are the size of the move in quarters of the step, and the fourth says down.
    pub fn next(&mut self, bits: u8) -> i32 {
        let step = STEPS[self.step];
        let size = (step >> 3)
            + if bits & 1 != 0 { step >> 2 } else { 0 }
            + if bits & 2 != 0 { step >> 1 } else { 0 }
            + if bits & 4 != 0 { step } else { 0 };
        self.at = (self.at + if bits & 8 != 0 { -size } else { size }).clamp(-32768, 32767);
        self.step = (self.step as i32 + MOVES[(bits & 7) as usize]).clamp(0, 88) as usize;
        self.at
    }
}
