//! Particle animations, for example a spray of blood. Follows `particle.cpp`.

use std::rc::Rc;

use crate::assets::AssetId;
use crate::engine::Engine;
use crate::spe;

/// A running animation.
#[derive(Clone, Debug)]
pub struct ParticleAnim {
    pub frames: Rc<Vec<AssetId>>,
    pub frame: usize,
    pub x: i32,
    pub y: i32,
    pub direction: i32,
}

impl Engine {
    /// Every particle picture of a file is one frame.
    pub fn define_particles(&mut self, path: &str) -> i32 {
        let names: Vec<String> = match self.assets.spe(&self.files, path) {
            Some(s) => s.entries.iter().filter(|e| e.kind == spe::PARTICLE).map(|e| e.name.clone()).collect(),
            None => {
                self.script_error(&format!("cannot read the particles in {path}"));
                Vec::new()
            }
        };
        let frames = names.iter().map(|n| self.register(path, n, spe::PARTICLE)).collect();
        self.particle_seqs.push(Rc::new(frames));
        self.particle_seqs.len() as i32 - 1
    }

    pub fn add_particles(&mut self, number: i32, x: i32, y: i32, direction: i32) {
        match self.particle_seqs.get(number as usize) {
            Some(frames) => {
                let frames = frames.clone();
                self.particles.push(ParticleAnim { frames, frame: 0, x, y, direction });
            }
            None => self.script_error(&format!("there is no particle animation {number}")),
        }
    }

    pub fn tick_panims(&mut self) {
        self.particles.retain_mut(|p| {
            p.frame += 1;
            p.frame < p.frames.len()
        });
    }
}
