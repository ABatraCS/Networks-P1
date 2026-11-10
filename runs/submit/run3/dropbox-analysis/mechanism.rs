//! Small mechanism control using the actual public FlowEngine, not hidden worlds.
//! rustc --edition=2021 -Awarnings mechanism.rs -o /tmp/dropbox-mechanism
//! /tmp/dropbox-mechanism > mechanism.csv
mod types { pub type SimTime = std::time::Duration; }
#[path = "../../../../src/flow.rs"]
mod flow;
use flow::{Demand, FlowEngine, Law};
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::time::Duration;

fn draw(state: &mut u64) -> f64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    (*state >> 11) as f64 / ((1u64 << 53) as f64)
}

fn main() {
    println!("source,one_way_loss,start_s,end_s,attempts,retransmissions,new_sequences");
    for (name, bps, start) in [("p100", 2_100_000., 0), ("p102", 2_625_000., 0), ("dropbox2", 840_000., 2)] {
        for loss in [0., 0.05, 0.20] {
            let mut engine = FlowEngine::new(Demand::OnOff {
                bps, on: Duration::from_secs(2), off: Duration::from_secs(4),
                start: Duration::from_secs(start),
            }, Law::Fixed { bps }, 1000);
            let mut now = Duration::ZERO;
            let mut acks = BinaryHeap::new();
            let mut counts = [[0u64; 2]; 9];
            let mut rng = 1729u64;
            while now < Duration::from_secs(36) {
                while acks.peek().is_some_and(|Reverse((time, _))| *time <= now) {
                    let Reverse((time, seq)) = acks.pop().unwrap();
                    engine.on_ack(seq, time);
                }
                let tick = engine.tick(now);
                if let Some(send) = tick.send {
                    let row = &mut counts[(now.as_secs() / 4) as usize];
                    row[0] += 1;
                    row[1] += u64::from(send.retransmit);
                    // Independent data and ACK loss; 4 ms successful RTT.
                    if draw(&mut rng) >= loss && draw(&mut rng) >= loss {
                        acks.push(Reverse((now + Duration::from_millis(4), send.seq)));
                    }
                }
                match tick.next { Some(dt) => now += dt, None => break }
            }
            for (i, [total, repeats]) in counts.into_iter().enumerate() {
                println!("{name},{loss},{},{},{total},{repeats},{}",i*4,(i+1)*4,total-repeats);
            }
        }
    }
}
