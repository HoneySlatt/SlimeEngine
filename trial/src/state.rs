//! What a game holds beside its physics, in dense arrays, as large as a scene asks; its rules, a
//! stand-in for a game's; and a world of a million things, which has no physics.

use crate::phys::{Hash, Phys};

/// 40 bytes: where a thing is.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
#[repr(C)]
pub struct Place {
    pub p: [f64; 3],
    pub q: [f32; 4],
}

/// The state of a game's things, one entry of each array a thing.
#[derive(Clone, Default, PartialEq)]
pub struct State {
    pub places: Vec<Place>,
    pub speeds: Vec<[f32; 6]>,
    /// The rest of what a game keeps of a thing: life, belongings, timers.
    pub facts: Vec<[u32; 16]>,
    /// Facts of the story, of no thing.
    pub story: Vec<u64>,
}

impl State {
    /// `things`, and as many facts of the story as make up `bytes`.
    pub fn new(things: usize, bytes: usize) -> Self {
        let own = things * (40 + 24 + 64);
        Self {
            places: vec![Place::default(); things],
            speeds: vec![[0.0; 6]; things],
            facts: (0..things as u32).map(|n| std::array::from_fn(|k| n.wrapping_mul(2_654_435_761).rotate_left(k as u32))).collect(),
            story: (0..bytes.saturating_sub(own) / 8).map(|n| (n as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)).collect(),
        }
    }
    pub fn bytes(&self) -> usize {
        self.places.len() * 40 + self.speeds.len() * 24 + self.facts.len() * 64 + self.story.len() * 8
    }
    /// Into a former copy, whose memory is used again.
    pub fn copy_into(&self, copy: &mut Self) {
        copy.places.clone_from(&self.places);
        copy.speeds.clone_from(&self.speeds);
        copy.facts.clone_from(&self.facts);
        copy.story.clone_from(&self.story);
    }
    /// After the world's step: what moves is written back, and each thing's mind runs in turn, one in
    /// eight at each step.
    pub fn rules<P: Phys>(&mut self, world: &P, awake: &[u32], step: u64) {
        for (n, &id) in awake.iter().enumerate() {
            let Some(b) = world.get(id) else { continue };
            let thing = id as usize % self.places.len();
            self.places[thing] = Place { p: b.p.to_array(), q: b.q.to_array() };
            self.speeds[thing] = [b.lin.x, b.lin.y, b.lin.z, b.ang.x, b.ang.y, b.ang.z];
            if (n as u64 + step).is_multiple_of(8) {
                let facts = &mut self.facts[thing];
                let near = (self.places[thing].p[0] as i64 & 0xff) as u32;
                for k in 0..facts.len() {
                    facts[k] = facts[k].wrapping_mul(1_664_525).wrapping_add(1_013_904_223 ^ near);
                }
            }
        }
        let facts = self.story.len().max(1);
        if let Some(fact) = self.story.get_mut(step as usize % facts) {
            *fact = fact.wrapping_add(step);
        }
    }
    pub fn hash(&self) -> u64 {
        let mut h = Hash::new();
        for p in &self.places {
            p.p.iter().for_each(|x| h.word(x.to_bits()));
            p.q.iter().for_each(|x| h.word(u64::from(x.to_bits())));
        }
        self.speeds.iter().flatten().for_each(|x| h.word(u64::from(x.to_bits())));
        self.facts.iter().flatten().for_each(|&x| h.word(u64::from(x)));
        self.story.iter().for_each(|&x| h.word(x));
        h.0
    }
}

pub fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// A number from 0 to 1, from a seed, a step and a thing: the same whichever thread asks.
pub fn draw(seed: u64, step: u64, thing: u64) -> f32 {
    (mix(seed ^ mix(step ^ mix(thing))) >> 40) as f32 / (1u64 << 24) as f32
}
