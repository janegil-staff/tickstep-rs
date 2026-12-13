// examples/determinism.rs
//! Two "clients" run the same seed and inputs and compare state hashes.
//! Run with: cargo run --example determinism
use tickstep::{Fx, Rng, StateHasher};

#[derive(Clone)]
struct Unit {
    x: Fx,
    y: Fx,
    hp: i32,
}

struct World {
    rng: Rng,
    units: Vec<Unit>,
}

impl World {
    fn new(seed: u32) -> World {
        let mut rng = Rng::new(seed);
        let units = (0..50)
            .map(|_| Unit {
                x: Fx::from_int(rng.range_i32(0, 100)),
                y: Fx::from_int(rng.range_i32(0, 100)),
                hp: 100,
            })
            .collect();
        World { rng, units }
    }

    fn tick(&mut self) {
        let speed = Fx::from_ratio(3, 10);
        for u in &mut self.units {
            let dx = Fx::from_int(50) - u.x;
            let dy = Fx::from_int(50) - u.y;
            let dist = (dx * dx + dy * dy).sqrt();
            if let Some(step) = speed.checked_div(dist.max(Fx::ONE)) {
                u.x += dx * step;
                u.y += dy * step;
            }
            if self.rng.chance(1, 20) {
                u.hp -= self.rng.range_i32(1, 6);
            }
        }
    }

    fn hash(&self) -> u64 {
        let mut h = StateHasher::new();
        for s in self.rng.state() {
            h.write_u32(s);
        }
        for u in &self.units {
            h.write_fx(u.x).write_fx(u.y).write_i32(u.hp);
        }
        h.finish()
    }
}

fn main() {
    let mut a = World::new(2026);
    let mut b = World::new(2026);
    for tick in 0..1_000 {
        a.tick();
        b.tick();
        assert_eq!(a.hash(), b.hash(), "desync at tick {tick}");
    }
    println!("1000 ticks, no desync. final hash = {:016x}", a.hash());
}
