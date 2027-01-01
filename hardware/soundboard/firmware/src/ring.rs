use core::cell::Cell;

pub const RING: usize = 512;
pub const LEAD: usize = 144;
pub const PACKET: usize = 4 * 49;

pub trait Wire {
    fn at(&self) -> usize;
    fn get(&self, index: usize) -> u32;
    fn put(&self, index: usize, frame: u32);
}

const NOMINAL: i32 = 48 << 16;
const GENTLY: i32 = 512;
const AT_MOST: i32 = 1 << 15;
const FRAME: usize = 4;
const FULLEST: usize = 2 * LEAD + PACKET / FRAME;
const PAUSE: usize = RING - FULLEST;
const TOO_MUCH_WAITING: usize = 4 * 48;

fn ahead(of: usize, by: usize) -> usize {
    (of + RING - by) % RING
}

pub struct Speaker<W> {
    wire: W,
    write: Cell<usize>,
    clean: Cell<usize>,
    since: Cell<usize>,
    pub gaps: Cell<u32>,
}

impl<W: Wire> Speaker<W> {
    pub fn new(wire: W) -> Self {
        Self { wire, write: Cell::new(0), clean: Cell::new(0), since: Cell::new(0), gaps: Cell::new(0) }
    }

    pub fn lead(&self) -> usize {
        ahead(self.write.get(), self.wire.at())
    }

    pub fn begin(&self) {
        self.write.set((self.wire.at() + LEAD) % RING);
        self.since.set(0);
    }

    pub fn push(&self, frame: u32) {
        self.wire.put(self.write.get(), frame);
        self.write.set((self.write.get() + 1) % RING);
    }

    pub fn play(&self, packet: &[u8]) {
        let paused = self.since.replace(0) >= PAUSE;
        if paused || !(1..=2 * LEAD).contains(&self.lead()) {
            self.gaps.set(self.gaps.get().saturating_add(1));
            self.begin();
        }
        for [left_low, left_high, right_low, right_high] in packet.as_chunks::<FRAME>().0 {
            let left = i16::from_le_bytes([*left_low, *left_high]);
            let right = i16::from_le_bytes([*right_low, *right_high]);
            self.push(u32::from(left.midpoint(right).cast_unsigned()) * 0x1_0001);
        }
    }

    pub fn wipe(&self) -> usize {
        let (now, before) = (self.wire.at(), self.clean.get());
        let passed = ahead(now, before);
        for step in 0..passed {
            self.wire.put((before + step) % RING, 0);
        }
        self.clean.set(now);
        self.since.set(self.since.get().saturating_add(passed));
        passed
    }

    pub fn wanted(&self) -> u32 {
        let lead = self.lead();
        if !(1..=FULLEST).contains(&lead) {
            return NOMINAL as u32;
        }
        let short = (LEAD as i32 - lead as i32) * (1 << 16) / GENTLY;
        (NOMINAL + short.clamp(-AT_MOST, AT_MOST)) as u32
    }
}

pub struct Microphone<W> {
    wire: W,
    read: Cell<usize>,
    pub skips: Cell<u32>,
}

impl<W: Wire> Microphone<W> {
    pub fn new(wire: W) -> Self {
        Self { wire, read: Cell::new(0), skips: Cell::new(0) }
    }

    pub fn open(&self) {
        self.read.set(self.wire.at());
    }

    pub fn take(&self, packet: &mut [u8; PACKET]) -> usize {
        let now = self.wire.at();
        if ahead(now, self.read.get()) > TOO_MUCH_WAITING {
            self.skips.set(self.skips.get().saturating_add(1));
            self.read.set(ahead(now, 48));
        }
        let count = ahead(now, self.read.get()).min(PACKET / FRAME);
        for frame in packet.as_chunks_mut::<FRAME>().0.iter_mut().take(count) {
            let [left_high, left_low, right_high, right_low] = self.wire.get(self.read.get()).to_be_bytes();
            *frame = [left_low, left_high, right_low, right_high];
            self.read.set((self.read.get() + 1) % RING);
        }
        FRAME * count
    }
}

#[cfg(test)]
#[path = "ring_tests.rs"]
mod tests;
