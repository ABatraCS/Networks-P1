//! Mechanism controls using the public sender engine, not recovered truth worlds.
#![allow(dead_code)]
mod types {pub type SimTime=std::time::Duration;}
#[path="../../../../src/flow.rs"] mod flow;
use flow::{Demand,FlowEngine,Law};
use std::{cmp::Reverse,collections::{BinaryHeap,BTreeSet},time::Duration as T};
#[derive(Default,Clone)]struct Bin{attempts:u64,repeats:u64,dropped:u64,delivered:u64,unique:u64,equal:u64,below:u64}
fn ms(v:u64)->T{T::from_millis(v)}
fn main(){
 println!("case,start_s,end_s,attempts,true_retransmits,forward_drops,delivered,first_deliveries,equal,below");
 for case in ["fixed_clean","fixed_loss20","fixed_delay80","fixed_delay80_loss20","aimd_loss20","aimd_high_ceiling_loss20","fixed_delay80_rto200","aimd_loss20_rtt20","fixed_delay80_base20","fixed_constant80"]{
  let rate=840000.0;
  let law=if case=="aimd_loss20"||case=="aimd_loss20_rtt20" {Law::Aimd{initial_bps:rate,increment_bps:rate/10.0,epoch:ms(100)}}else if case=="aimd_high_ceiling_loss20"{Law::Aimd{initial_bps:100_000_000.0,increment_bps:10_000_000.0,epoch:ms(100)}}else{Law::Fixed{bps:rate}};
  let mut e=FlowEngine::new(Demand::OnOff{bps:rate,on:ms(2000),off:ms(4000),start:ms(2000)},law,1000);
  if case.ends_with("rto200"){e.rto_min=ms(200);e.initial_rto=ms(200);}
  let mut events=BinaryHeap::<Reverse<(T,u8,u64)>>::new();let mut next=Some(T::ZERO);let mut seen=BTreeSet::new();let mut highest=0;let mut bins=vec![Bin::default();9];let mut attempt=0;
  loop{
   let t=match(next,events.peek().map(|x|x.0.0)){(Some(a),Some(b))=>a.min(b),(Some(a),None)=>a,(None,Some(b))=>b,(None,None)=>break};if t>=ms(36000){break;}
   // Delivery and ACKs precede a same-time pacing tick.
   while events.peek().is_some_and(|x|x.0.0<=t){let Reverse((at,kind,seq))=events.pop().unwrap();if kind==0{let b=&mut bins[(at.as_secs()/4)as usize];b.delivered+=1;if seen.insert(seq){b.unique+=1;}events.push(Reverse((at+ms(1),1,seq)));}else{e.on_ack(seq,at);}}
   if next==Some(t){let tick=e.tick(t);next=tick.next.map(|dt|t+dt);if let Some(s)=tick.send{
    attempt+=1;let b=&mut bins[(t.as_secs()/4)as usize];b.attempts+=1;b.repeats+=u64::from(s.retransmit);
    if s.seq!=0{b.equal+=u64::from(s.seq==highest);b.below+=u64::from(s.seq<highest);highest=highest.max(s.seq);}
    let loss=case.contains("loss20")&&attempt%5==0;
    if loss{b.dropped+=1;}else{let delay=if case.contains("delay80")&&t.as_millis()%8000>=3000&&t.as_millis()%8000<7000{ms(80)}else if case=="fixed_constant80"{ms(80)}else if case.ends_with("rtt20")||case.ends_with("base20"){ms(19)}else{ms(1)};events.push(Reverse((t+delay,0,s.seq)));}
   }}
  }
  for(i,b)in bins.iter().enumerate(){println!("{case},{},{},{},{},{},{},{},{},{}",i*4,i*4+4,b.attempts,b.repeats,b.dropped,b.delivered,b.unique,b.equal,b.below);}
 }
}
