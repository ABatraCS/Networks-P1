//! Local mechanism check: the actual FlowEngine, without a network or logger.
#![allow(dead_code)]
mod types { pub type SimTime = std::time::Duration; }
#[path = "../../../../src/flow.rs"] mod flow;
use flow::{Demand, FlowEngine, Law};
use std::time::Duration as T;
fn main() {
    for label in ["constant", "ordinary_4on_1off", "periodic_pause"] {
        let rate=47.0*200.0*8.0;
        let demand=if label=="ordinary_4on_1off" {Demand::OnOff {bps:rate,on:T::from_secs(4),off:T::from_secs(1),start:T::from_secs(1)}} else {Demand::Constant {bps:rate}};
        let mut e=FlowEngine::new(demand,Law::Fixed{bps:rate},200);
        e.reliable=false; // Fortnite is UDP.
        let mut now=T::ZERO;let mut bins=[0u32;35];
        while now<T::from_secs(35) {
            if label=="periodic_pause" && now.as_secs()%5==0 {e.paused_until=Some(T::from_secs(now.as_secs()/5*5+1));}
            let o=e.tick(now);
            if o.send.is_some(){bins[now.as_secs() as usize]+=1;}
            if let Some(dt)=o.next {now+=dt;} else {break;}
        }
        println!("{label}: {bins:?}; first cycle={} total={}",bins[..5].iter().sum::<u32>(),bins.iter().sum::<u32>());
    }
}
