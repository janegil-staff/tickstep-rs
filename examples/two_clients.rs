// examples/two_clients.rs
//! Two clients over a fake laggy network, using Lockstep for scheduling
//! and StateHasher for desync checks.
//! Run with: cargo run --example two_clients
use std::collections::VecDeque;
use tickstep::{Fx, HashCheck, Lockstep, PlayerId, Rng, StateHasher, Tick};

#[derive(Clone, Copy, Debug)]
enum Cmd {
    Push(i32),
}

struct Sim {
    pos: [Fx; 2],
    rng: Rng,
}

impl Sim {
    fn step(&mut self, commands: &[Vec<Cmd>]) {
        for (p, cmds) in commands.iter().enumerate() {
            for Cmd::Push(n) in cmds {
                self.pos[p] += Fx::from_ratio(*n, 10);
            }
        }
        // shared randomness must come from the seeded Rng
        let wind = self.rng.next_fx() - Fx::HALF;
        for x in &mut self.pos {
            *x += wind;
        }
    }

    fn hash(&self) -> u64 {
        let mut h = StateHasher::new();
        h.write_fx(self.pos[0]).write_fx(self.pos[1]);
        for s in self.rng.state() {
            h.write_u32(s);
        }
        h.finish()
    }
}

enum Msg {
    Input(PlayerId, Tick, Vec<Cmd>),
    Hash(PlayerId, Tick, u64),
}

struct Client {
    me: PlayerId,
    ls: Lockstep<Cmd>,
    sim: Sim,
    inbox: VecDeque<(u32, Msg)>, // (deliver_at_frame, msg)
    local_rng: Rng,              // non-shared: only decides what "I" press
}

fn main() {
    let seed = 2026;
    let mut clients: Vec<Client> = (0..2)
        .map(|me| Client {
            me,
            ls: Lockstep::new(2, 3),
            sim: Sim {
                pos: [Fx::ZERO; 2],
                rng: Rng::new(seed),
            },
            inbox: VecDeque::new(),
            local_rng: Rng::new(100 + me as u32),
        })
        .collect();
    let mut net = Rng::new(7); // decides latency per message

    let mut stalls = 0;
    for frame in 0..400u32 {
        let mut outgoing: Vec<(usize, u32, Msg)> = Vec::new();
        for (ci, c) in clients.iter_mut().enumerate() {
            // 1. deliver arrived messages
            while c.inbox.front().is_some_and(|(at, _)| *at <= frame) {
                match c.inbox.pop_front().unwrap().1 {
                    Msg::Input(p, t, cmds) => c.ls.submit(p, t, cmds).unwrap(),
                    Msg::Hash(p, t, h) => {
                        if let HashCheck::Desync { tick, .. } = c.ls.record_hash(p, t, h).unwrap() {
                            panic!("desync at tick {tick}");
                        }
                    }
                }
            }
            // 2. schedule local input (one per frame, while the window has room)
            if c.ls.needs_input(c.me).unwrap() {
                let t = c.ls.next_input_tick(c.me).unwrap();
                let cmds = if c.local_rng.chance(1, 3) {
                    vec![Cmd::Push(c.local_rng.range_i32(-5, 5))]
                } else {
                    vec![]
                };
                c.ls.submit(c.me, t, cmds.clone()).unwrap();
                outgoing.push((1 - ci, 0, Msg::Input(c.me, t, cmds)));
            }
            // 3. run every ready tick
            if !c.ls.can_advance() {
                stalls += 1;
            }
            while let Some(inputs) = c.ls.advance() {
                c.sim.step(&inputs.commands);
                let h = c.sim.hash();
                if let HashCheck::Desync { tick, .. } =
                    c.ls.record_hash(c.me, inputs.tick, h).unwrap()
                {
                    panic!("desync at tick {tick}");
                }
                outgoing.push((1 - ci, 0, Msg::Hash(c.me, inputs.tick, h)));
            }
        }
        // 4. "send": 0-4 frames of latency, delivered in order per client
        for (to, _, msg) in outgoing {
            let at = frame + 1 + net.below(4);
            let inbox = &mut clients[to].inbox;
            let at = inbox.back().map_or(at, |(last, _)| at.max(*last));
            inbox.push_back((at, msg));
        }
    }

    let (a, b) = (&clients[0], &clients[1]);
    println!(
        "client 0 at tick {}, client 1 at tick {}, {} stalled frames, no desync",
        a.ls.current_tick(),
        b.ls.current_tick(),
        stalls
    );
    println!("final positions: {} / {}", a.sim.pos[0], a.sim.pos[1]);
}
